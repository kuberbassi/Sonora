//! Windows credential storage and lifecycle for the shared Rust Connect backend.

use crate::state::{AppState, err_str, now_ms};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use sonora_core::connect_session::{
    CTrack, ConnectMsg, ConnectSessionCore, ConnectSessionView, ControlEventSink, LocalSnapshot,
    run_control_relay_loop,
};
use sonora_core::backup::{
    BackupPreviewReport, BackupRestoreReport, BackupValidationSummary, write_file_atomic,
};
use sonora_core::sync::{SyncReport, SyncStatus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{Mutex as AsyncMutex, mpsc, oneshot, watch};

pub const ENROLLMENT_KEY: &str = "connect_enrollment";

#[derive(Clone)]
pub struct ConnectControlHandle {
    pub secret: String,
    pub session: Arc<AsyncMutex<ConnectSessionCore>>,
    pub outbox: mpsc::Sender<ConnectMsg>,
    pub stop: watch::Sender<bool>,
    transfer_acks: Arc<Mutex<HashMap<String, oneshot::Sender<Result<(), String>>>>>,
}

struct TauriControlSink {
    app: AppHandle,
    transfer_acks: Arc<Mutex<HashMap<String, oneshot::Sender<Result<(), String>>>>>,
}

impl ControlEventSink for TauriControlSink {
    fn on_view(&self, view: ConnectSessionView) {
        let _ = self.app.emit("sonora://connect-view", view);
    }

    fn on_command(&self, cmd: ConnectMsg) {
        let _ = self.app.emit("sonora://connect-command", cmd);
    }

    fn on_transfer(&self, transfer: ConnectMsg, adjusted_pos_ms: i64) {
        let _ = self.app.emit(
            "sonora://connect-transfer",
            serde_json::json!({ "transfer": transfer, "adjusted_pos_ms": adjusted_pos_ms }),
        );
    }

    fn on_ack(&self, ack: ConnectMsg) {
        if let ConnectMsg::Ack { id, ok, reason, .. } = ack {
            if let Some(sender) = self.transfer_acks.lock().ok().and_then(|mut pending| pending.remove(&id)) {
                let result = if ok { Ok(()) } else { Err(reason.unwrap_or_else(|| "Device declined playback".into())) };
                let _ = sender.send(result);
            }
        }
    }

    fn on_yield(&self) {
        let _ = self.app.emit("sonora://connect-yield", serde_json::json!({}));
    }

    fn on_leave_next(&self, _next_secret: String) {
        // Explicit re-pairing is required to switch Connect groups on desktop.
    }
}

fn desktop_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Windows PC".to_string())
}

fn sync_control_handle(app: &AppHandle, state: &AppState, enrollment: Option<&Enrollment>) {
    let mut slot = match state.connect_control.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    let same = match (slot.as_ref(), enrollment) {
        (Some(active), Some(e)) => active.secret == e.secret,
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    if let Some(old) = slot.take() {
        let _ = old.stop.send(true);
    }
    let Some(e) = enrollment else {
        let _ = app.emit("sonora://connect-view", Option::<ConnectSessionView>::None);
        return;
    };
    let session = Arc::new(AsyncMutex::new(ConnectSessionCore::new(
        e.device.clone(),
        desktop_device_name(),
        "desktop".to_string(),
        now_ms(),
    )));
    let (outbox_tx, outbox_rx) = mpsc::channel(64);
    let (stop_tx, stop_rx) = watch::channel(false);
    let transfer_acks = Arc::new(Mutex::new(HashMap::new()));
    let handle = ConnectControlHandle {
        secret: e.secret.clone(),
        session: session.clone(),
        outbox: outbox_tx,
        stop: stop_tx,
        transfer_acks: transfer_acks.clone(),
    };
    *slot = Some(handle);
    let sink = Arc::new(TauriControlSink { app: app.clone(), transfer_acks });
    let secret = e.secret.clone();
    tauri::async_runtime::spawn(async move {
        let _ = run_control_relay_loop(secret, session, outbox_rx, stop_rx, sink).await;
    });
}

#[derive(Serialize, Deserialize)]
struct Enrollment {
    secret: String,
    device: String,
    since_ms: i64,
}

fn open(value: &str) -> Result<Enrollment, String> {
    let encrypted = STANDARD
        .decode(value)
        .map_err(|_| "Invalid Connect enrollment".to_string())?;
    let mut bytes = crate::secrets::protect_bytes(&encrypted, true)?;
    let decoded =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid Connect enrollment".to_string());
    bytes.fill(0);
    decoded
}

pub fn seal_enrollment(secret: &str, previous: Option<&str>) -> Result<String, String> {
    sonora_core::connect::PlayMail::from_encoded_secret(secret).map_err(err_str)?;
    let enrollment = if let Some(old) = previous
        .and_then(|s| open(s).ok())
        .filter(|e| e.secret == secret)
    {
        old
    } else {
        let mut bytes = [0u8; 12];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| "Connect random source unavailable".to_string())?;
        let device = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        Enrollment {
            secret: secret.to_owned(),
            device,
            since_ms: now_ms(),
        }
    };
    let mut bytes = serde_json::to_vec(&enrollment).map_err(err_str)?;
    let encrypted = crate::secrets::protect_bytes(&bytes, false);
    bytes.fill(0);
    Ok(STANDARD.encode(encrypted?))
}

/// Expand an already paired group's upload window after explicit local authorization.
pub fn include_earlier_history(core: &sonora_core::SonoraCore) -> Result<(), String> {
    let db = core.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    let sealed = db.get_setting(ENROLLMENT_KEY).map_err(err_str)?
        .filter(|value| !value.is_empty()).ok_or_else(|| "Pair this computer before expanding history sync".to_string())?;
    let mut enrollment = open(&sealed)?;
    if enrollment.since_ms == 0 { return Ok(()); }
    enrollment.since_ms = 0;
    let mut bytes = serde_json::to_vec(&enrollment).map_err(err_str)?;
    let encrypted = crate::secrets::protect_bytes(&bytes, false);
    bytes.fill(0);
    db.set_setting(ENROLLMENT_KEY, &STANDARD.encode(encrypted?)).map_err(err_str)?;
    Ok(())
}

/// One serial background loop. A linked desktop only publishes listens created
/// after the user authorizes history sharing in the phone pairing dialog, unless
/// they explicitly opt in to including earlier local listens.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let state = app.state::<AppState>();
            let sealed = state
                .db
                .lock()
                .ok()
                .and_then(|db| db.get_setting(ENROLLMENT_KEY).ok().flatten());
            let mut interval = 20;
            if let Some(sealed) = sealed.filter(|s| !s.is_empty()) {
                interval = 300;
                if let Ok(enrollment) = open(&sealed) {
                    sync_control_handle(&app, &state, Some(&enrollment));
                    let result = tokio::select! {
                        biased;
                        _ = state.connect_changed.notified() => continue,
                        result = state.core.sync_connect_history(
                            &enrollment.secret,
                            &enrollment.device,
                            enrollment.since_ms,
                            &sealed,
                        ) => result,
                    };
                    if result.is_ok() {
                        if let Some(recent) = state.db.lock().ok().and_then(|db| {
                            if db.get_setting(ENROLLMENT_KEY).ok().flatten().as_deref()
                                != Some(sealed.as_str())
                            {
                                return None;
                            }
                            let _ = db
                                .set_setting("connect_history_last_contact", &now_ms().to_string());
                            db.list_recent(40).ok()
                        }) {
                            let _ = app.emit("sonora://connect-history-updated", recent);
                        }
                    }
                    match state
                        .core
                        .sync_library_and_settings(&enrollment.secret, &enrollment.device)
                        .await
                    {
                        Ok(sync_report) => {
                            let _ = app.emit("sonora://sync-updated", sync_report);
                        }
                        Err(err) => {
                            let _ = app.emit("sonora://sync-error", err.to_string());
                        }
                    }
                } else {
                    sync_control_handle(&app, &state, None);
                }
            } else {
                sync_control_handle(&app, &state, None);
            }
            tokio::select! {
                _ = state.connect_changed.notified() => {},
                _ = tokio::time::sleep(std::time::Duration::from_secs(interval)) => {},
            }
        }
    });
}

fn active_control(state: &AppState) -> Option<ConnectControlHandle> {
    state.connect_control.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
pub async fn connect_get_view(state: State<'_, AppState>) -> Result<Option<ConnectSessionView>, String> {
    let Some(ctrl) = active_control(&state) else {
        return Ok(None);
    };
    Ok(Some(ctrl.session.lock().await.view()))
}

#[tauri::command]
pub async fn connect_report_local_state(
    state: State<'_, AppState>,
    snapshot: Option<LocalSnapshot>,
) -> Result<(), String> {
    let Some(ctrl) = active_control(&state) else {
        return Ok(());
    };
    let msgs = ctrl
        .session
        .lock()
        .await
        .set_local_snapshot(snapshot, now_ms());
    for msg in msgs {
        let _ = ctrl.outbox.try_send(msg);
    }
    Ok(())
}

#[tauri::command]
pub async fn connect_ack_command(
    state: State<'_, AppState>,
    to: String,
    id: String,
    ok: bool,
    reason: Option<String>,
) -> Result<(), String> {
    let Some(ctrl) = active_control(&state) else {
        return Err("Connect is not linked".into());
    };
    let ack = ctrl
        .session
        .lock()
        .await
        .make_ack(&to, &id, ok, reason, now_ms());
    ctrl.outbox
        .try_send(ack)
        .map_err(|_| "Connect relay outbox full".to_string())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn connect_send_command(
    state: State<'_, AppState>,
    to: String,
    action: String,
    pos: Option<i64>,
    value: Option<f32>,
    track: Option<CTrack>,
    tracks: Option<Vec<CTrack>>,
    mode: Option<String>,
    index: Option<i32>,
) -> Result<String, String> {
    let Some(ctrl) = active_control(&state) else {
        return Err("Connect is not linked".into());
    };
    let msg = ctrl.session.lock().await.make_command(
        &to,
        &action,
        pos.unwrap_or(0),
        value.unwrap_or(0.0),
        track,
        tracks.unwrap_or_default(),
        mode,
        index,
        now_ms(),
    );
    let id = match &msg {
        ConnectMsg::Command { id, .. } => id.clone(),
        _ => String::new(),
    };
    let (sender, receiver) = oneshot::channel();
    ctrl.transfer_acks.lock().map_err(err_str)?.insert(id.clone(), sender);
    if ctrl.outbox.try_send(msg).is_err() {
        ctrl.transfer_acks.lock().map_err(err_str)?.remove(&id);
        return Err("Connect relay outbox full".into());
    }
    let result = tokio::time::timeout(std::time::Duration::from_millis(sonora_core::connect_session::COMMAND_TIMEOUT_MS as u64), receiver).await;
    ctrl.transfer_acks.lock().map_err(err_str)?.remove(&id);
    match result {
        Ok(Ok(Ok(()))) => Ok(id),
        Ok(Ok(Err(reason))) => Err(reason),
        _ => Err("The target device did not confirm the command".into()),
    }
}

#[tauri::command]
pub async fn connect_transfer_to(
    state: State<'_, AppState>,
    to: String,
    queue: Vec<CTrack>,
    index: usize,
    pos: i64,
    playing: bool,
) -> Result<String, String> {
    let Some(ctrl) = active_control(&state) else {
        return Err("Connect is not linked".into());
    };
    if queue.get(index).is_none_or(|track| track.id.len() != 11) {
        return Err("This track cannot be transferred to another device".into());
    }
    let msg = ctrl
        .session
        .lock()
        .await
        .make_transfer(&to, queue, index, pos, playing, now_ms());
    let id = match &msg {
        ConnectMsg::Transfer { id, .. } => id.clone(),
        _ => String::new(),
    };
    let (sender, receiver) = oneshot::channel();
    ctrl.transfer_acks.lock().map_err(err_str)?.insert(id.clone(), sender);
    if ctrl.outbox.try_send(msg).is_err() {
        ctrl.transfer_acks.lock().map_err(err_str)?.remove(&id);
        return Err("Connect relay outbox full".into());
    }
    let result = tokio::time::timeout(std::time::Duration::from_millis(sonora_core::connect_session::TRANSFER_TIMEOUT_MS as u64), receiver).await;
    ctrl.transfer_acks.lock().map_err(err_str)?.remove(&id);
    match result {
        Ok(Ok(Ok(()))) => Ok(id),
        Ok(Ok(Err(reason))) => Err(reason),
        _ => Err("The target device did not confirm the transfer".into()),
    }
}

#[tauri::command]
pub fn get_sync_status(state: State<'_, AppState>) -> Result<SyncStatus, String> {
    state.core.get_sync_status().map_err(err_str)
}

#[tauri::command]
pub async fn trigger_device_sync(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncReport, String> {
    let sealed = state
        .db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?
        .get_setting(ENROLLMENT_KEY)
        .map_err(err_str)?
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Pair your phone first to enable device sync".to_string())?;
    let enrollment = open(&sealed)?;
    let report = state
        .core
        .sync_library_and_settings(&enrollment.secret, &enrollment.device)
        .await
        .map_err(err_str)?;
    let _ = app.emit("sonora://sync-updated", &report);
    state.connect_changed.notify_one();
    Ok(report)
}

/// Expands pairing enrollment to include all historical plays (lifting the 400-day cutoff)
/// and immediately runs a full history sync with linked devices.
#[tauri::command]
pub async fn sync_full_history(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    include_earlier_history(&state.core)?;
    let sealed = state
        .db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?
        .get_setting(ENROLLMENT_KEY)
        .map_err(err_str)?
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Pair your phone first to sync full history".to_string())?;
    let enrollment = open(&sealed)?;
    let received = state
        .core
        .sync_connect_history(&enrollment.secret, &enrollment.device, 0, &sealed)
        .await
        .map_err(err_str)?;
    if let Ok(db) = state.db.lock() {
        let _ = db.set_setting("connect_history_last_contact", &now_ms().to_string());
        if let Ok(recent) = db.list_recent(40) {
            let _ = app.emit("sonora://connect-history-updated", recent);
        }
    }
    state.connect_changed.notify_one();
    Ok(received)
}

/// Exports a validated, SHA-256-checksummed BackupDocument v2 atomically to `path`.
#[tauri::command]
pub async fn export_backup_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<BackupValidationSummary, String> {
    let target = std::path::PathBuf::from(path.trim());
    if target.as_os_str().is_empty() {
        return Err("Backup destination path is empty".into());
    }
    let json = state.core.export_backup_json().await.map_err(err_str)?;
    let doc = sonora_core::backup::parse_and_validate_backup(&json)?;
    let summary = sonora_core::backup::validate_backup_document(&doc)?;
    write_file_atomic(&target, json.as_bytes())?;
    Ok(summary)
}

/// Reads and validates a backup file without modifying the database.
#[tauri::command]
pub fn preview_backup_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<BackupPreviewReport, String> {
    let target = std::path::PathBuf::from(path.trim());
    let raw = std::fs::read_to_string(&target)
        .map_err(|e| format!("Could not read backup file: {e}"))?;
    state.core.preview_backup_import(&raw).map_err(err_str)
}

/// Builds a non-overwriting timestamped backup path inside `dir`.
fn unique_backup_path(dir: &std::path::Path, ts_ms: i64) -> std::path::PathBuf {
    let secs = (ts_ms / 1_000).max(0);
    let day = secs / 86_400;
    let sec_of_day = secs % 86_400;
    let base = format!("Sonora-backup-v2-{day}-{sec_of_day:05}");
    let first = dir.join(format!("{base}.json"));
    if !first.exists() {
        return first;
    }
    for n in 2..10_000u32 {
        let candidate = dir.join(format!("{base}-{n}.json"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{base}-{ts_ms}.json"))
}

/// Returns a unique, non-overwriting path for exporting a BackupDocument v2 JSON file.
#[tauri::command]
pub fn default_backup_path(state: State<'_, AppState>) -> String {
    let ts = now_ms();
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let downloads = std::path::PathBuf::from(profile).join("Downloads");
        if downloads.is_dir() {
            return unique_backup_path(&downloads, ts).to_string_lossy().to_string();
        }
    }
    unique_backup_path(&state.core.data_dir.join("backups"), ts)
        .to_string_lossy()
        .to_string()
}

/// Validates and previews a raw backup JSON string (e.g. from the native file picker)
/// without modifying the database.
#[tauri::command]
pub fn preview_backup_json(
    state: State<'_, AppState>,
    raw_json: String,
) -> Result<BackupPreviewReport, String> {
    state.core.preview_backup_import(&raw_json).map_err(err_str)
}

/// Verifies SQLite integrity, saves a pre-restore snapshot, and restores a raw backup JSON string
/// transactionally in merge or replace mode.
#[tauri::command]
pub async fn import_backup_json(
    app: AppHandle,
    state: State<'_, AppState>,
    raw_json: String,
    replace_existing: bool,
) -> Result<BackupRestoreReport, String> {
    let report = state
        .core
        .restore_backup_json(&raw_json, replace_existing)
        .await
        .map_err(err_str)?;
    let _ = app.emit("sonora://backup-restored", &report);
    state.connect_changed.notify_one();
    Ok(report)
}

/// Verifies SQLite integrity, saves a pre-restore snapshot, and restores a backup
/// transactionally in merge or replace mode.
#[tauri::command]
pub async fn import_backup_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    replace_existing: bool,
) -> Result<BackupRestoreReport, String> {
    let target = std::path::PathBuf::from(path.trim());
    let raw = std::fs::read_to_string(&target)
        .map_err(|e| format!("Could not read backup file: {e}"))?;
    let report = state
        .core
        .restore_backup_json(&raw, replace_existing)
        .await
        .map_err(err_str)?;
    let _ = app.emit("sonora://backup-restored", &report);
    state.connect_changed.notify_one();
    Ok(report)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn enrollment_is_protected_and_repair_retains_device_identity() {
        let secret = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE";
        let sealed = seal_enrollment(secret, None).unwrap();
        assert!(!sealed.contains(secret));
        let first = open(&sealed).unwrap();
        let second = open(&seal_enrollment(secret, Some(&sealed)).unwrap()).unwrap();
        assert_eq!(first.secret, secret);
        assert_eq!(first.device, second.device);
        assert_eq!(first.since_ms, second.since_ms);
        assert!(open("bad").is_err());
    }

    #[test]
    fn default_backup_path_avoids_overwriting_existing_file() {
        let dir = std::env::temp_dir().join(format!("sonora_backup_name_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ts = 1_800_000_000_000_i64;
        let first = unique_backup_path(&dir, ts);
        std::fs::write(&first, b"{}").unwrap();
        let second = unique_backup_path(&dir, ts);
        assert_ne!(first, second);
        assert!(second.file_name().unwrap().to_string_lossy().ends_with("-2.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
