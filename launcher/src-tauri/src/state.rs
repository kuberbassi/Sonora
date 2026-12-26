use crate::audio_proxy::StreamProxyState;
use crate::discord_ipc::DiscordIpc;
use sonora_core::SonoraCore;
use sonora_wasapi::WasapiEngine;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{IconMenuItem, MenuItem};
use tokio::sync::{oneshot, watch};

pub struct TrayItems {
    pub now_playing: MenuItem<tauri::Wry>,
    pub toggle: IconMenuItem<tauri::Wry>,
    pub play_icon: Image<'static>,
    pub pause_icon: Image<'static>,
}

pub struct AppState {
    pub core: Arc<SonoraCore>,
    pub downloads_dir: PathBuf,
    pub proxy: StreamProxyState,
    pub proxy_port: u16,
    pub tray: Mutex<Option<TrayItems>>,
    pub discord: Mutex<DiscordIpc>,
    pub pairing_cancel: Mutex<Option<watch::Sender<bool>>>,
    pub connect_changed: tokio::sync::Notify,
    pub connect_control: Mutex<Option<crate::device_connect::ConnectControlHandle>>,
    pub ctx_track_json: Mutex<Option<String>>,
    pub worker_pending: Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>>,
    pub worker_seq: Arc<AtomicU64>,
    pub audio_engine: Mutex<WasapiEngine>,
    pub audio_epoch: AtomicU64,
    pub audio_queue_epoch: AtomicU64,
    pub spotify_sync_lock: tokio::sync::Mutex<()>,
}

impl Deref for AppState {
    type Target = SonoraCore;

    fn deref(&self) -> &Self::Target {
        &self.core
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn err_str(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Converts a `CoreError` into the canonical contract error DTO for structured callers.
#[allow(dead_code)]
pub fn map_core_error(e: &sonora_core::CoreError) -> sonora_core::ContractError {
    sonora_core::ContractError::from_core_error(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonora_core::{CONTRACT_VERSION, ContractDescriptor, CoreError, CoreErrorCode};

    #[test]
    fn tauri_shares_canonical_core_contract_descriptor() {
        let d = ContractDescriptor::current();
        assert_eq!(d.version, CONTRACT_VERSION);
        assert_eq!(d.error_codes.len(), CoreErrorCode::ALL.len());
        assert!(d.supports_epoch);
        assert!(d.supports_cancel);
        let mapped = map_core_error(&CoreError::InvalidInput("bad id".into()));
        assert_eq!(mapped.code, CoreErrorCode::InvalidInput);
        assert!(!mapped.retryable);
    }

    #[test]
    fn core_playback_queue_contract_matrix() {
        let dir = std::env::temp_dir().join(format!("sonora_tauri_matrix_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let core = sonora_core::SonoraCore::open(&dir).expect("open core");

        let mk = |id: &str| -> sonora_model::Track {
            serde_json::from_value(serde_json::json!({
                "id": id,
                "title": format!("Track {id}"),
                "artist": "Artist",
                "duration_ms": 180_000,
                "is_explicit": false,
            }))
            .expect("valid track")
        };

        let (active, snap) = core.play_tracks(vec![mk("a"), mk("b"), mk("c")], 0, None, false).unwrap();
        assert_eq!(active.unwrap().id, "a");
        assert_eq!(snap.items.len(), 3);

        let (outcome, _) = core.previous_track(12_000).unwrap();
        assert!(matches!(outcome, sonora_core::StepPreviousOutcome::RestartCurrent(_)));

        let (r1, _) = core.cycle_repeat().unwrap();
        let (r2, _) = core.cycle_repeat().unwrap();
        let (r3, _) = core.cycle_repeat().unwrap();
        assert_ne!(r1, r2);
        assert_ne!(r2, r3);

        let (s1, _) = core.toggle_shuffle(42).unwrap();
        let (s2, _) = core.toggle_shuffle(42).unwrap();
        assert_ne!(s1, s2);

        let st = core.set_playback_status(sonora_core::PlaybackStatus::Paused, Some(12_000)).unwrap();
        assert_eq!(st.status, sonora_core::PlaybackStatus::Paused);
        assert_eq!(st.position_ms, 12_000);

        let (removed, _) = core.clear_upcoming().unwrap();
        assert_eq!(removed, 2);

        // Full desktop playback/queue matrix: enqueue, reorder, jump, autoplay, patch, repeat/shuffle, sleep timer.
        let (_, snap2, pl2) = core
            .play_tracks_with_options(vec![mk("x1"), mk("x2"), mk("x3")], 0, Some("PL".into()), false, false, false, 7)
            .unwrap();
        assert_eq!(pl2.epoch, snap2.epoch);
        let enq_next = core.enqueue_next(vec![mk("xn")]).unwrap();
        assert!(enq_next.revision > snap2.revision);
        assert_eq!(enq_next.items[1].track.id, "xn");
        let enq_last = core.enqueue_last(vec![mk("xl")]).unwrap();
        assert_eq!(enq_last.items.last().unwrap().track.id, "xl");
        let (moved, moved_snap) = core.move_queue_item(1, 3).unwrap();
        assert!(moved);
        assert!(moved_snap.revision > enq_last.revision);
        let (_, rem_snap) = core.remove_queue_item(3).unwrap();
        assert_eq!(rem_snap.items.len(), 4);
        let (jumped, jump_snap) = core.jump_to_index(2).unwrap();
        assert_eq!(jumped.unwrap().id, "x3");
        assert!(jump_snap.epoch > moved_snap.epoch);
        let (added_auto, auto_snap) = core.append_autoplay(vec![mk("ap1"), mk("ap2")], 19).unwrap();
        assert_eq!(added_auto, 2);
        assert_eq!(auto_snap.items.last().unwrap().tier, sonora_core::QueueTier::Autoplay);
        let rep_up = core.replace_upcoming(vec![mk("room1")]).unwrap();
        assert_eq!(rep_up.items.len(), 4);
        let (rep_mode, _) = core.set_repeat(sonora_model::RepeatMode::One).unwrap();
        assert_eq!(rep_mode, sonora_model::RepeatMode::One);
        let (next_auto, _) = core.next_track(true).unwrap();
        assert_eq!(next_auto.unwrap().id, "x3");
        let (next_manual, _) = core.next_track(false).unwrap();
        assert_eq!(next_manual.unwrap().id, "room1");
        let timer = core
            .set_sleep_timer(sonora_core::SleepTimerState::start_minutes(15, 1_000_000))
            .unwrap();
        assert!(matches!(timer, sonora_core::SleepTimerState::UntilEpochMs { .. }));
        let (shuf_mode, shuf_snap) = core
            .set_shuffle_mode(sonora_core::ShuffleMode::On, 99)
            .unwrap();
        assert_eq!(shuf_mode, sonora_core::ShuffleMode::On);
        assert!(shuf_snap.revision > rep_up.revision);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub fn sync_proxy_settings(state: &AppState) {
    if let Ok(db) = state.db.lock() {
        let cookie = crate::secrets::get_secret(&db, "ytm_cookie");
        if let Ok(mut g) = state.proxy.cookie.lock() {
            *g = cookie;
        }
        let subsonic_cfg = crate::secrets::get_subsonic_server(&db);
        if let Ok(mut g) = state.proxy.subsonic_cfg.lock() {
            *g = subsonic_cfg;
        }
    }
    if let Ok(cfg) = state.config.try_read() {
        if let Ok(mut g) = state.proxy.lossless_url.lock() {
            *g = cfg.endpoints.lossless_addon_url.clone();
        }
        let want_lossless = cfg.audio_quality.eq_ignore_ascii_case("lossless");
        if let Ok(mut g) = state.proxy.prefer_lossless.lock() {
            if *g != want_lossless {
                *g = want_lossless;
                if let Ok(mut cache) = state.proxy.cache.lock() {
                    cache.clear();
                }
            }
        }
        if let Ok(mut g) = state.proxy.jiosaavn_enabled.lock() {
            *g = cfg.endpoints.jiosaavn_direct_enabled;
        }
    }
}
