mod audio_proxy;
mod autostart;
mod discord_ipc;
mod integrations;
mod media_sources;
mod phone_pairing;
mod secrets;
mod device_connect;
mod state;
mod tray;
mod updater;
mod webview_opt;
#[cfg(windows)]
mod native_audio;
#[cfg(windows)]
mod smtc;
mod win32_taskbar;

use audio_proxy::{StreamProxyState, spawn_stream_proxy};
use discord_ipc::DiscordIpc;
use serde::{Deserialize, Serialize};
use sonora_config::AppConfig;
use sonora_core::SonoraCore;
use sonora_db::{PlayEntry, PlaylistFolder, PlaylistSummary, SpotifySyncLink};
use sonora_model::Track;
use sonora_wasapi::WasapiEngine;
use sonora_ytm::BrowsePage;
use state::{AppState, err_str, now_ms, sync_proxy_settings};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::oneshot;

#[derive(Debug, Serialize)]
struct BootstrapPayload {
    config: AppConfig,
    playlists: Vec<PlaylistSummary>,
    liked_ids: Vec<String>,
    recent: Vec<PlayEntry>,
    spotify_syncs: Vec<SpotifySyncLink>,
    ytm_signed_in: bool,
    proxy_port: u16,
}

#[derive(Debug, Serialize)]
struct HistorySyncResult {
    added_count: usize,
    recent: Vec<PlayEntry>,
}

#[derive(Debug, Serialize)]
struct SpotifySyncResult {
    link: SpotifySyncLink,
    matched_tracks: Vec<Track>,
    unmatched_count: usize,
    source_count: usize,
}

#[derive(Debug, Deserialize)]
struct UpdatePlaybackArgs {
    title: Option<String>,
    artist: Option<String>,
    #[serde(default)]
    artwork_url: Option<String>,
    playing: bool,
    liked: bool,
}

fn data_dir() -> PathBuf {
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        PathBuf::from(home).join(".sonora")
    } else {
        std::env::temp_dir().join("sonora")
    }
}

#[tauri::command]
fn get_core_contract() -> sonora_core::ContractDescriptor {
    sonora_core::ContractDescriptor::current()
}

#[tauri::command]
fn get_eq_presets() -> std::collections::BTreeMap<String, [f32; 10]> {
    sonora_dsp::eq::GRAPHIC_EQ_PRESETS
        .iter()
        .map(|(name, bands)| ((*name).to_string(), *bands))
        .collect()
}

#[derive(serde::Deserialize)]
struct TrackDurationPatch {
    duration_ms: Option<u64>,
    duration_text: Option<String>,
}

#[tauri::command]
async fn core_playback_snapshot(state: State<'_, AppState>) -> Result<sonora_core::CoreSnapshot, String> {
    state.core.snapshot_async().await.map_err(err_str)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn core_play_tracks(
    state: State<'_, AppState>,
    tracks: Vec<Track>,
    start_index: Option<usize>,
    origin_playlist_id: Option<String>,
    smart_available: Option<bool>,
    preserve_shuffle: Option<bool>,
    start_shuffled: Option<bool>,
    seed: Option<u64>,
) -> Result<serde_json::Value, String> {
    let s = seed.unwrap_or_else(|| now_ms().unsigned_abs());
    let (active, queue, player) = state
        .core
        .play_tracks_with_options(
            tracks,
            start_index.unwrap_or(0),
            origin_playlist_id,
            smart_available.unwrap_or(false),
            preserve_shuffle.unwrap_or(false),
            start_shuffled.unwrap_or(false),
            s,
        )
        .map_err(err_str)?;
    Ok(serde_json::json!({ "active": active, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_enqueue_next(
    state: State<'_, AppState>,
    tracks: Vec<Track>,
) -> Result<serde_json::Value, String> {
    let queue = state.core.enqueue_next(tracks).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "queue": queue, "player": player }))
}

#[tauri::command]
fn core_enqueue_last(
    state: State<'_, AppState>,
    tracks: Vec<Track>,
) -> Result<serde_json::Value, String> {
    let queue = state.core.enqueue_last(tracks).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "queue": queue, "player": player }))
}

#[tauri::command]
fn core_append_autoplay(
    state: State<'_, AppState>,
    tracks: Vec<Track>,
    seed: Option<u64>,
) -> Result<serde_json::Value, String> {
    let s = seed.unwrap_or_else(|| now_ms().unsigned_abs());
    let (added, queue) = state.core.append_autoplay(tracks, s).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "added": added, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_replace_upcoming(
    state: State<'_, AppState>,
    tracks: Vec<Track>,
) -> Result<serde_json::Value, String> {
    let queue = state.core.replace_upcoming(tracks).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "queue": queue, "player": player }))
}

#[tauri::command]
fn core_patch_queue_tracks(
    state: State<'_, AppState>,
    patches: std::collections::HashMap<String, TrackDurationPatch>,
) -> Result<serde_json::Value, String> {
    let converted = patches
        .into_iter()
        .map(|(k, v)| (k, (v.duration_ms, v.duration_text)))
        .collect();
    let queue = state.core.patch_queue_tracks(converted).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "queue": queue, "player": player }))
}

#[tauri::command]
fn core_next_track(
    state: State<'_, AppState>,
    auto_advance: Option<bool>,
) -> Result<serde_json::Value, String> {
    let (track, queue) = state
        .core
        .next_track(auto_advance.unwrap_or(false))
        .map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "track": track, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_previous_track(
    state: State<'_, AppState>,
    position_ms: u64,
) -> Result<serde_json::Value, String> {
    let (outcome, queue) = state.core.previous_track(position_ms).map_err(err_str)?;
    let restarted = matches!(outcome, sonora_core::StepPreviousOutcome::RestartCurrent(_));
    let track = match outcome {
        sonora_core::StepPreviousOutcome::RestartCurrent(t)
        | sonora_core::StepPreviousOutcome::Switched(_, t) => Some(t),
        sonora_core::StepPreviousOutcome::Empty => None,
    };
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "restarted": restarted, "track": track, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_jump_to_index(
    state: State<'_, AppState>,
    index: usize,
) -> Result<serde_json::Value, String> {
    let (track, queue) = state.core.jump_to_index(index).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "track": track, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_cycle_repeat(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let (repeat, queue) = state.core.cycle_repeat().map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "repeat": repeat, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_set_repeat(
    state: State<'_, AppState>,
    repeat: sonora_model::RepeatMode,
) -> Result<serde_json::Value, String> {
    let (repeat, queue) = state.core.set_repeat(repeat).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "repeat": repeat, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_toggle_shuffle(
    state: State<'_, AppState>,
    seed: Option<u64>,
) -> Result<serde_json::Value, String> {
    let s = seed.unwrap_or_else(|| now_ms().unsigned_abs());
    let (shuffle_mode, queue) = state.core.toggle_shuffle(s).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "shuffle_mode": shuffle_mode, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_set_shuffle_mode(
    state: State<'_, AppState>,
    mode: sonora_core::ShuffleMode,
    seed: Option<u64>,
) -> Result<serde_json::Value, String> {
    let s = seed.unwrap_or_else(|| now_ms().unsigned_abs());
    let (shuffle_mode, queue) = state.core.set_shuffle_mode(mode, s).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "shuffle_mode": shuffle_mode, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_remove_queue_item(
    state: State<'_, AppState>,
    index: usize,
) -> Result<serde_json::Value, String> {
    let (changed, queue) = state.core.remove_queue_item(index).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "changed": changed, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_move_queue_item(
    state: State<'_, AppState>,
    from: usize,
    to: usize,
) -> Result<serde_json::Value, String> {
    let (moved, queue) = state.core.move_queue_item(from, to).map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "moved": moved, "queue": queue, "player": player }))
}

#[tauri::command]
fn core_set_playback_status(
    state: State<'_, AppState>,
    status: sonora_core::PlaybackStatus,
    position_ms: Option<u64>,
) -> Result<sonora_core::PlayerSessionState, String> {
    state
        .core
        .set_playback_status(status, position_ms)
        .map_err(err_str)
}

#[tauri::command]
fn core_set_sleep_timer(
    state: State<'_, AppState>,
    mode: String,
    minutes: Option<u32>,
) -> Result<sonora_core::PlayerSessionState, String> {
    let timer = match mode.as_str() {
        "off" => sonora_core::SleepTimerState::Off,
        "end_of_track" => sonora_core::SleepTimerState::EndOfTrack,
        "minutes" => sonora_core::SleepTimerState::start_minutes(minutes.unwrap_or(15), now_ms()),
        other => return Err(format!("unknown sleep timer mode: {other}")),
    };
    state.core.set_sleep_timer(timer).map_err(err_str)?;
    state.core.player_state().map_err(err_str)
}

#[tauri::command]
fn core_clear_upcoming(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let (removed, queue) = state.core.clear_upcoming().map_err(err_str)?;
    let player = state.core.player_state().map_err(err_str)?;
    Ok(serde_json::json!({ "removed": removed, "queue": queue, "player": player }))
}

#[tauri::command]
async fn get_bootstrap(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let config = state.config.read().await.clone();
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    let playlists = db.list_playlists().map_err(err_str)?;
    let liked_ids: Vec<String> = db.liked_ids().map_err(err_str)?.into_iter().collect();
    let recent = db.list_recent(40).map_err(err_str)?;
    let spotify_syncs = db.list_spotify_syncs().map_err(err_str)?;
    let ytm_signed_in = secrets::get_secret(&db, "ytm_cookie").is_some();
    Ok(BootstrapPayload {
        config,
        playlists,
        liked_ids,
        recent,
        spotify_syncs,
        ytm_signed_in,
        proxy_port: state.proxy_port,
    })
}

#[tauri::command]
fn get_updater_state() -> updater::UpdaterSnapshot {
    updater::current_snapshot()
}

#[tauri::command]
async fn install_available_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let endpoint = {
        let cfg = state.config.read().await;
        cfg.endpoints.update_check_url.clone()
    }
    .filter(|u| u.starts_with("https://"))
    .unwrap_or_else(|| updater::DEFAULT_RELEASE_API.to_string());
    let client = state.ytm.http_client().clone();
    let res = updater::check_and_maybe_install(&app, &client, &endpoint, true).await?;
    Ok(res.is_some())
}

#[tauri::command]
fn cancel_update_download() {
    updater::cancel_download();
}

#[tauri::command]
fn get_autostart_enabled() -> bool {
    autostart::is_enabled()
}

#[tauri::command]
async fn set_autostart_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    let actual = autostart::set_enabled(enabled)?;
    let mut cfg = state.config.write().await;
    cfg.launch_at_login = actual;
    let _ = cfg.save(&state.config_path);
    Ok(actual)
}

#[tauri::command]
async fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    config.save(&state.config_path).map_err(err_str)?;
    state.ytm.set_country_code(&config.country_code);
    *state.config.write().await = config.clone();
    sync_proxy_settings(&state);
    apply_window_material(&app, &config);
    Ok(config)
}

pub fn apply_window_material(app: &AppHandle, _config: &AppConfig) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    // Finalized Matt Brushed Metal aesthetic uses an opaque machined graphite chassis
    // with zero OS Acrylic/Mica wallpaper bleed.
    let _ = win.set_effects(None);
}

#[tauri::command]
async fn set_ytm_cookie(state: State<'_, AppState>, cookie: String) -> Result<bool, String> {
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        secrets::set_secret(&db, "ytm_cookie", cookie.trim())?;
    }
    let _ = state.core.set_ytm_session_cookie(Some(cookie.trim()));
    state.ytm.clear_session_cache().await;
    sync_proxy_settings(&state);
    Ok(!cookie.trim().is_empty())
}

#[tauri::command]
async fn browse_ytm(state: State<'_, AppState>, browse_id: String) -> Result<BrowsePage, String> {
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| secrets::get_secret(&db, "ytm_cookie"));
    let mut page = state
        .ytm
        .browse(&browse_id, cookie.as_deref())
        .await
        .map_err(err_str)?;
    integrations::fill_missing_track_durations(&state, &mut page.tracks).await;
    Ok(page)
}

#[tauri::command]
async fn search_songs(state: State<'_, AppState>, query: String) -> Result<Vec<Track>, String> {
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| secrets::get_secret(&db, "ytm_cookie"));
    state
        .ytm
        .search_songs(&query, cookie.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
async fn fetch_next_up(
    state: State<'_, AppState>,
    video_id: String,
    playlist_id: Option<String>,
) -> Result<Vec<Track>, String> {
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| secrets::get_secret(&db, "ytm_cookie"));
    let mut tracks = state
        .ytm
        .next_up(&video_id, playlist_id.as_deref(), cookie.as_deref())
        .await
        .map_err(err_str)?;
    integrations::fill_missing_track_durations(&state, &mut tracks).await;
    Ok(tracks)
}

#[tauri::command]
async fn toggle_like(
    state: State<'_, AppState>,
    track: Track,
    liked: bool,
) -> Result<Vec<String>, String> {
    state.core.set_liked(&track, liked).map_err(err_str)?;
    let (cookie, sp_dc) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        (
            secrets::get_secret(&db, "ytm_cookie").unwrap_or_default(),
            secrets::get_secret(&db, "spotify_sp_dc").unwrap_or_default(),
        )
    };
    if !cookie.trim().is_empty() {
        let ytm = state.ytm.clone();
        let vid = track.id.clone();
        tauri::async_runtime::spawn(async move {
            let _ = ytm.rate_ytm_track(&vid, liked, &cookie).await;
        });
    }
    let save_spotify_likes = state.config.read().await.spotify_save_likes;
    if save_spotify_likes && !sp_dc.trim().is_empty() {
        let ytm = state.ytm.clone();
        let tr = track.clone();
        tauri::async_runtime::spawn(async move {
            let _ = ytm.sync_spotify_like(&sp_dc, &tr, liked).await;
        });
    }
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    Ok(db.liked_ids().map_err(err_str)?.into_iter().collect())
}

#[tauri::command]
async fn list_liked(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.core.list_liked().map_err(err_str)
}

#[tauri::command]
async fn record_play(
    state: State<'_, AppState>,
    track: Track,
    heard_ms: Option<i64>,
    played_at_ms: Option<i64>,
) -> Result<Vec<PlayEntry>, String> {
    state.core.record_play_entry(&track, played_at_ms, heard_ms).map_err(err_str)?;
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.list_recent(40).map_err(err_str)
}

#[tauri::command]
async fn get_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    state.core.playlist_tracks(&playlist_id).map_err(err_str)
}

#[tauri::command]
async fn list_playlists_for_track(
    state: State<'_, AppState>,
    track_id: String,
) -> Result<Vec<String>, String> {
    state.core.playlist_ids_for_track(&track_id).map_err(err_str)
}

#[tauri::command]
async fn create_playlist(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<PlaylistSummary>, String> {
    state.core.create_local_playlist(&name).map_err(err_str)
}

#[tauri::command]
async fn delete_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<PlaylistSummary>, String> {
    state.core.delete_local_playlist(&playlist_id).map_err(err_str)
}

#[tauri::command]
async fn list_playlist_folders(state: State<'_, AppState>) -> Result<Vec<PlaylistFolder>, String> {
    state.core.list_playlist_folders().map_err(err_str)
}

#[tauri::command]
async fn create_playlist_folder(
    state: State<'_, AppState>,
    name: String,
    parent_id: Option<String>,
) -> Result<Vec<PlaylistFolder>, String> {
    state
        .core
        .create_playlist_folder(&name, parent_id.as_deref())
        .map_err(err_str)
}

#[tauri::command]
async fn rename_playlist_folder(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<Vec<PlaylistFolder>, String> {
    state.core.rename_playlist_folder(&id, &name).map_err(err_str)
}

#[tauri::command]
async fn delete_playlist_folder(
    state: State<'_, AppState>,
    id: String,
) -> Result<(Vec<PlaylistFolder>, Vec<PlaylistSummary>), String> {
    state.core.delete_playlist_folder(&id).map_err(err_str)
}

#[tauri::command]
async fn reorder_playlist_folders(
    state: State<'_, AppState>,
    folder_ids: Vec<String>,
) -> Result<Vec<PlaylistFolder>, String> {
    state
        .core
        .reorder_playlist_folders(&folder_ids)
        .map_err(err_str)
}

#[tauri::command]
async fn move_playlist_to_folder(
    state: State<'_, AppState>,
    playlist_id: String,
    folder_id: Option<String>,
) -> Result<Vec<PlaylistSummary>, String> {
    state
        .core
        .move_playlist_to_folder(&playlist_id, folder_id.as_deref())
        .map_err(err_str)
}

#[tauri::command]
async fn set_playlist_pinned(
    state: State<'_, AppState>,
    playlist_id: String,
    pinned: bool,
) -> Result<Vec<PlaylistSummary>, String> {
    state
        .core
        .set_playlist_pinned(&playlist_id, pinned)
        .map_err(err_str)
}

#[tauri::command]
async fn reorder_playlists(
    state: State<'_, AppState>,
    playlist_ids: Vec<String>,
) -> Result<Vec<PlaylistSummary>, String> {
    state.core.reorder_playlists(&playlist_ids).map_err(err_str)
}

#[tauri::command]
async fn update_playlist_details(
    state: State<'_, AppState>,
    playlist_id: String,
    name: Option<String>,
    description: Option<String>,
    cover_url: Option<String>,
) -> Result<Vec<PlaylistSummary>, String> {
    state
        .core
        .update_playlist_details(
            &playlist_id,
            name.as_deref(),
            description.as_deref(),
            cover_url.as_deref(),
        )
        .map_err(err_str)
}

#[tauri::command]
async fn reorder_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: String,
    from_index: usize,
    to_index: usize,
) -> Result<Vec<Track>, String> {
    state
        .core
        .reorder_playlist_tracks(&playlist_id, from_index, to_index)
        .map_err(err_str)
}

#[tauri::command]
async fn add_tracks_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    tracks: Vec<Track>,
    skip_duplicates: Option<bool>,
) -> Result<(usize, Vec<PlaylistSummary>), String> {
    state
        .core
        .add_tracks_to_playlist(&playlist_id, &tracks, skip_duplicates.unwrap_or(true))
        .map_err(err_str)
}

#[tauri::command]
async fn remove_tracks_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    positions: Vec<usize>,
) -> Result<(usize, Vec<Track>), String> {
    state
        .core
        .remove_tracks_from_playlist(&playlist_id, &positions)
        .map_err(err_str)
}

#[tauri::command]
async fn duplicate_playlist(
    state: State<'_, AppState>,
    source_id: String,
    new_name: Option<String>,
) -> Result<Vec<PlaylistSummary>, String> {
    state
        .core
        .duplicate_local_playlist(&source_id, new_name.as_deref())
        .map_err(err_str)
}

#[tauri::command]
async fn sync_ytm_history(state: State<'_, AppState>, today_ms: Option<i64>) -> Result<HistorySyncResult, String> {
    let cookie = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        secrets::get_secret(&db, "ytm_cookie").unwrap_or_default()
    };
    if cookie.trim().is_empty() {
        return Err("Link your phone in Account Settings to sync history.".into());
    }
    let page = state.ytm.browse("FEmusic_history", Some(&cookie)).await.map_err(err_str)?;
    let mut remote = page.tracks;
    integrations::fill_missing_track_durations(&state, &mut remote).await;
    let mut by_id = HashMap::new();
    for track in &remote {
        by_id.entry(track.id.clone()).or_insert_with(|| track.clone());
    }
    let mut sections: Vec<_> = page
        .sections
        .into_iter()
        .map(|section| {
            let mut seen = std::collections::HashSet::new();
            let tracks: Vec<Track> = section
                .items
                .into_iter()
                .filter_map(|item| item.video_id)
                .filter(|id| seen.insert(id.clone()))
                .filter_map(|id| by_id.get(&id).cloned())
                .collect();
            sonora_core::account_history::HistorySection {
                title: section.title,
                tracks,
            }
        })
        .filter(|s| !s.tracks.is_empty())
        .collect();
    if sections.is_empty() && !remote.is_empty() {
        sections.push(sonora_core::account_history::HistorySection {
            title: "Today".to_string(),
            tracks: remote,
        });
    }
    let base_time = now_ms();
    let today = today_ms.unwrap_or(base_time - base_time.rem_euclid(86_400_000));
    let (added_count, recent) = state
        .core
        .merge_account_history(&sections, today, base_time, &cookie)
        .map_err(err_str)?;
    Ok(HistorySyncResult { added_count, recent })
}

#[tauri::command]
async fn sync_spotify_playlist(
    state: State<'_, AppState>,
    source_url: String,
    auto_sync: bool,
) -> Result<SpotifySyncResult, String> {
    let _sync_guard = state.spotify_sync_lock.try_lock().map_err(|_| "Spotify sync is already running".to_string())?;
    let sp_dc = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        secrets::get_secret(&db, "spotify_sp_dc")
    };
    let sp = state
        .ytm
        .fetch_spotify_playlist_smart(&source_url, sp_dc.as_deref())
        .await
        .map_err(err_str)?;
    let normalized_url = if sp.id == "liked" {
        "liked".to_string()
    } else if source_url.contains("open.spotify.com/album/") || source_url.starts_with("spotify:album:") {
        format!("https://open.spotify.com/album/{}", sp.id)
    } else {
        format!("https://open.spotify.com/playlist/{}", sp.id)
    };
    let (link, matched_tracks, unmatched_count) = integrations::match_and_persist_spotify_playlist(
        &state,
        &sp,
        &normalized_url,
        auto_sync,
    )
    .await?;

    Ok(SpotifySyncResult {
        link,
        matched_tracks,
        unmatched_count,
        source_count: sp.source_count.unwrap_or(sp.tracks.len()).max(sp.tracks.len()),
    })
}

#[tauri::command]
async fn remove_spotify_sync(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<SpotifySyncLink>, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.remove_spotify_sync(&id).map_err(err_str)?;
    db.list_spotify_syncs().map_err(err_str)
}

#[tauri::command]
async fn update_playback_metadata(
    app: AppHandle,
    state: State<'_, AppState>,
    args: UpdatePlaybackArgs,
) -> Result<(), String> {
    let title_ref = args.title.as_deref();
    let artist_ref = args.artist.as_deref();
    let win_title = tray::format_window_title(title_ref, artist_ref);
    let tooltip = tray::format_tray_tooltip(title_ref, artist_ref);
    let menu_header = tray::format_menu_now_playing(title_ref, artist_ref);

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_title(&win_title);
    }

    if let Some(tray_icon) = app.tray_by_id("sonora-tray") {
        let _ = tray_icon.set_tooltip(Some(tooltip));
    }
    if let Ok(guard) = state.tray.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.now_playing.set_text(&menu_header);
            let _ = items
                .toggle
                .set_text(if args.playing { "Pause" } else { "Play" });
            let icon = if args.playing {
                items.pause_icon.clone()
            } else {
                items.play_icon.clone()
            };
            let _ = items.toggle.set_icon(Some(icon));
        }
    }

    #[cfg(windows)]
    {
        win32_taskbar::sync_buttons(args.playing, args.liked);
        smtc::update(
            title_ref,
            artist_ref,
            args.artwork_url.as_deref(),
            args.playing,
        );
    }

    Ok(())
}

#[tauri::command]
fn update_media_position(position_ms: i64, duration_ms: i64) {
    #[cfg(windows)]
    smtc::update_position(position_ms, duration_ms);
    #[cfg(not(windows))]
    let _ = (position_ms, duration_ms);
}

pub fn shutdown_cleanly(app: &tauri::AppHandle) {
    let st = app.state::<AppState>();
    let saved_pos_ms = if let Ok(mut eng) = st.audio_engine.lock() {
        let info = eng.state();
        let pos = if info.active && info.position_ms > 0 {
            Some(info.position_ms)
        } else {
            None
        };
        eng.stop();
        pos
    } else {
        None
    };
    let _ = st
        .core
        .set_playback_status(sonora_core::PlaybackStatus::Paused, saved_pos_ms);
    #[cfg(windows)]
    win32_taskbar::cleanup();
    app.exit(0);
}

pub fn run() {
    let dir = data_dir();
    let downloads_dir = dir.join("downloads");
    let core = Arc::new(SonoraCore::open(&dir).expect("failed to initialize sonora-core"));
    if std::env::args().any(|arg| arg == "--include-earlier-history") {
        if let Err(error) = device_connect::include_earlier_history(&core) {
            eprintln!("Couldn't include earlier listening history: {error}");
        }
    }
    secrets::migrate_plaintext_credentials(&core);
    secrets::load_session_credentials_into_core(&core);
    let ytm_warm = core.ytm.clone();
    std::thread::spawn(move || {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
            rt.block_on(ytm_warm.warm_up());
        }
    });

    let mut download_map = HashMap::new();
    let mut cookie_init = None;
    let mut subsonic_init = None;
    if let Ok(db) = core.db.lock() {
        if let Ok(list) = db.list_downloads() {
            for item in list {
                let mime = if item.file_path.ends_with(".flac") {
                    "audio/flac"
                } else if item.file_path.ends_with(".m4a") {
                    "audio/mp4"
                } else {
                    "audio/webm"
                };
                download_map.insert(item.track.id, (PathBuf::from(item.file_path), mime.to_string()));
            }
        }
        cookie_init = secrets::get_secret(&db, "ytm_cookie");
        subsonic_init = secrets::get_subsonic_server(&db);
    }

    let (lossless_url, prefer_lossless, jiosaavn_enabled, init_vol, init_muted) = {
        let cfg = core.config.blocking_read();
        (
            cfg.endpoints.lossless_addon_url.clone(),
            cfg.audio_quality.eq_ignore_ascii_case("lossless"),
            cfg.endpoints.jiosaavn_direct_enabled,
            (cfg.volume_pct.min(100) as f32) / 100.0,
            cfg.muted,
        )
    };

    let proxy = StreamProxyState {
        ytm: core.ytm.clone(),
        cache: Arc::new(Mutex::new(HashMap::new())),
        downloads: Arc::new(Mutex::new(download_map)),
        cookie: Arc::new(Mutex::new(cookie_init)),
        lossless_url: Arc::new(Mutex::new(lossless_url)),
        prefer_lossless: Arc::new(Mutex::new(prefer_lossless)),
        jiosaavn_enabled: Arc::new(Mutex::new(jiosaavn_enabled)),
        subsonic_cfg: Arc::new(Mutex::new(subsonic_init)),
    };
    let proxy_port = spawn_stream_proxy(proxy.clone()).unwrap_or(0);

    let worker_pending: Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let worker_seq = Arc::new(AtomicU64::new(1));

    tauri::Builder::default()
        .manage(AppState {
            core,
            downloads_dir,
            proxy,
            proxy_port,
            tray: Mutex::new(None),
            discord: Mutex::new(DiscordIpc::default()),
            pairing_cancel: Mutex::new(None),
            connect_changed: tokio::sync::Notify::new(),
            connect_control: Mutex::new(None),
            ctx_track_json: Mutex::new(None),
            worker_pending: worker_pending.clone(),
            worker_seq: worker_seq.clone(),
            audio_engine: Mutex::new(WasapiEngine::new_with_volume(init_vol, init_muted)),
            audio_epoch: AtomicU64::new(0),
            audio_queue_epoch: AtomicU64::new(0),
            spotify_sync_lock: tokio::sync::Mutex::new(()),
        })
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            if let Some(action) = id.strip_prefix("ctx:") {
                let st = app.state::<AppState>();
                let track_json = st.ctx_track_json.lock().ok().and_then(|g| g.clone());
                if let Some(tj) = track_json {
                    let _ = app.emit(
                        "sonora://ctx-action",
                        serde_json::json!({ "action": action, "track_json": tj }),
                    );
                }
            }
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        let st = window.app_handle().state::<AppState>();
                        let hide_to_tray = st.config.try_read().map(|c| c.close_to_tray).unwrap_or(true);
                        if hide_to_tray {
                            api.prevent_close();
                            let _ = window.hide();
                            std::thread::spawn(webview_opt::trim_process_tree);
                        } else {
                            shutdown_cleanly(window.app_handle());
                        }
                    }
                    tauri::WindowEvent::Resized(_) => {
                        if window.is_minimized().unwrap_or(false) {
                            std::thread::spawn(webview_opt::trim_process_tree);
                        }
                    }
                    _ => {}
                }
            }
        })
        .setup(|app| {
            tray::build_tray(app)?;
            device_connect::start(app.handle().clone());
            updater::start_background_updater(app.handle().clone());

            if let Ok(cfg) = app.state::<AppState>().config.try_read() {
                let first_run = !app.state::<AppState>().config_path.exists();
                if first_run && cfg.launch_at_login {
                    let _ = autostart::set_enabled(true);
                }
            }
            if autostart::was_started_with_autostart() {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            #[cfg(windows)]
            {
                win32_taskbar::set_wry_handle(app.handle().clone());
                win32_taskbar::install(app.handle());
                smtc::install(app.handle());
            }

            if let Ok(cfg) = app.state::<AppState>().config.try_read() {
                apply_window_material(app.handle(), &cfg);
            }

            {
                let app_for_prep = app.handle().clone();
                let pending_for_prep = app.state::<AppState>().worker_pending.clone();
                let seq_for_prep = app.state::<AppState>().worker_seq.clone();

                let prep_fn: sonora_ytm::stream::YtPrepFn = Arc::new(move |video_id, visitor_data| {
                    let handle = app_for_prep.clone();
                    let pending = pending_for_prep.clone();
                    let seq = seq_for_prep.clone();
                    Box::pin(async move {
                        let id = format!("jw-{}", seq.fetch_add(1, Ordering::Relaxed));
                        let (tx, rx) = oneshot::channel();
                        if let Ok(mut g) = pending.lock() {
                            g.insert(id.clone(), tx);
                        }
                        let _ = handle.emit(
                            "sonora://yt-worker",
                            serde_json::json!({
                                "id": id,
                                "action": "prep",
                                "video_id": video_id,
                                "visitor_data": visitor_data,
                            }),
                        );
                        let val = tokio::time::timeout(
                            std::time::Duration::from_millis(3200),
                            rx,
                        )
                        .await
                        .ok()?
                        .ok()?;
                        serde_json::from_value::<sonora_ytm::stream::YtPrepResult>(val).ok()
                    })
                });

                let app_for_dec = app.handle().clone();
                let pending_for_dec = app.state::<AppState>().worker_pending.clone();
                let seq_for_dec = app.state::<AppState>().worker_seq.clone();

                let dec_fn: sonora_ytm::stream::YtDecipherFn = Arc::new(move |inputs| {
                    let handle = app_for_dec.clone();
                    let pending = pending_for_dec.clone();
                    let seq = seq_for_dec.clone();
                    Box::pin(async move {
                        let id = format!("jw-{}", seq.fetch_add(1, Ordering::Relaxed));
                        let (tx, rx) = oneshot::channel();
                        if let Ok(mut g) = pending.lock() {
                            g.insert(id.clone(), tx);
                        }
                        let _ = handle.emit(
                            "sonora://yt-worker",
                            serde_json::json!({
                                "id": id,
                                "action": "decipher",
                                "inputs": inputs,
                            }),
                        );
                        let val = tokio::time::timeout(
                            std::time::Duration::from_millis(2200),
                            rx,
                        )
                        .await
                        .ok()?
                        .ok()?;
                        val.get("urls")
                            .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                    })
                });

                app.state::<AppState>().ytm.set_js_bridge(prep_fn, dec_fn);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_core_contract,
            get_eq_presets,
            core_playback_snapshot,
            core_play_tracks,
            core_enqueue_next,
            core_enqueue_last,
            core_append_autoplay,
            core_replace_upcoming,
            core_patch_queue_tracks,
            core_next_track,
            core_previous_track,
            core_jump_to_index,
            core_cycle_repeat,
            core_set_repeat,
            core_toggle_shuffle,
            core_set_shuffle_mode,
            core_remove_queue_item,
            core_move_queue_item,
            core_set_playback_status,
            core_set_sleep_timer,
            core_clear_upcoming,
            get_bootstrap,
            save_config,
            set_ytm_cookie,
            browse_ytm,
            search_songs,
            fetch_next_up,
            toggle_like,
            list_liked,
            record_play,
            get_playlist_tracks,
            list_playlists_for_track,
            create_playlist,
            delete_playlist,
            sync_ytm_history,
            sync_spotify_playlist,
            remove_spotify_sync,
            update_playback_metadata,
            update_media_position,
            integrations::resolve_stream_info,
            integrations::open_ytm_login,
            integrations::sign_out_ytm,
            integrations::open_spotify_login,
            integrations::sign_out_spotify,
            integrations::sync_spotify_account,
            integrations::sync_due_spotify_playlists,
            integrations::search_all,
            integrations::fetch_lyrics,
            integrations::translate_lyrics,
            integrations::fetch_sponsorblock,
            integrations::fetch_song_bio,
            integrations::fetch_radio_stations,
            integrations::download_track,
            integrations::list_downloads,
            integrations::remove_download,
            integrations::get_replay_stats,
            integrations::get_artist_genre,
            integrations::get_smart_song_facts,
            integrations::get_smart_playlists,
            integrations::save_smart_playlists,
            integrations::get_integrations_status,
            integrations::unlink_connect_history,
            integrations::include_earlier_history,
            integrations::set_listenbrainz_token,
            integrations::set_lastfm_keys,
            integrations::open_external_url,
            integrations::start_lastfm_auth,
            integrations::finish_lastfm_auth,
            integrations::sign_out_lastfm,
            integrations::scrobble_event,
            integrations::update_discord_presence,
            integrations::add_track_to_playlist,
            integrations::remove_playlist_track,
            integrations::rename_playlist,
            integrations::check_app_update,
            get_updater_state,
            install_available_update,
            cancel_update_download,
            get_autostart_enabled,
            set_autostart_enabled,
            integrations::get_account_profile,
            integrations::get_spotify_mixes,
            integrations::start_phone_pairing,
            integrations::cancel_phone_pairing,
            integrations::show_track_context_menu,
            integrations::prefetch_stream,
            integrations::get_artist_hero_art,
            integrations::resolve_fallback_cover,
            integrations::browse_ytm_params,
            integrations::browse_ytm_continuation,
            integrations::fetch_ytm_charts,
            integrations::fetch_mix_queue,
            integrations::search_suggestions,
            integrations::hydrate_track_durations,
            integrations::list_listening_timestamps,
            integrations::resolve_track_album,
            integrations::update_track_duration,
            integrations::fetch_ytm_library,
            integrations::sync_ytm_liked,
            integrations::toggle_subscribe_artist,
            integrations::toggle_save_collection,
            integrations::report_ytm_play,
            integrations::get_ytm_channels,
            integrations::select_ytm_channel,
            integrations::resolve_artist,
            integrations::resolve_video_info,
            integrations::submit_yt_worker_result,
            integrations::fetch_recommended_up_next,
            integrations::record_listen_outcome,
            integrations::fetch_home_recommendations,
            native_audio::audio_list_devices,
            native_audio::audio_probe_device,
            native_audio::audio_start_track,
            native_audio::audio_queue_next,
            native_audio::audio_control,
            native_audio::audio_sync_processing,
            native_audio::audio_get_signal_path,
            integrations::list_local_library,
            integrations::pick_local_folder,
            integrations::add_local_folder,
            integrations::remove_local_folder,
            integrations::scan_local_folders,
            integrations::evaluate_queue_preload,
            integrations::plan_automix,
            integrations::evaluate_smart_downloads,
            integrations::autoeq_search,
            integrations::autoeq_load,
            media_sources::browse_podcast_show,
            media_sources::search_rss_podcasts,
            media_sources::open_comment_thread,
            media_sources::fetch_comment_page,
            media_sources::mutate_comment,
            media_sources::room_sign,
            media_sources::room_shared_secret,
            media_sources::room_verify,
            media_sources::follow_artist,
            media_sources::unfollow_artist,
            media_sources::list_followed_artists,
            media_sources::check_followed_releases,
            media_sources::subsonic_connect,
            media_sources::subsonic_disconnect,
            media_sources::subsonic_status,
            media_sources::subsonic_search,
            media_sources::subsonic_albums,
            media_sources::subsonic_album,
            media_sources::subsonic_artists,
            media_sources::subsonic_artist,
            media_sources::subsonic_playlist,
            media_sources::subsonic_random_songs,
            media_sources::subsonic_playlists,
            media_sources::subsonic_stream_url,
            media_sources::subsonic_resolve_cover_url,
            media_sources::subsonic_scrobble,
            media_sources::search_audiobooks,
            media_sources::fetch_audiobook,
            media_sources::audiobook_chapter_url,
            device_connect::connect_get_view,
            device_connect::connect_report_local_state,
            device_connect::connect_ack_command,
            device_connect::connect_send_command,
            device_connect::connect_transfer_to,
            device_connect::get_sync_status,
            device_connect::trigger_device_sync,
            device_connect::sync_full_history,
            device_connect::default_backup_path,
            device_connect::export_backup_file,
            device_connect::preview_backup_file,
            device_connect::import_backup_file,
            device_connect::preview_backup_json,
            device_connect::import_backup_json,
            list_playlist_folders,
            create_playlist_folder,
            rename_playlist_folder,
            delete_playlist_folder,
            reorder_playlist_folders,
            move_playlist_to_folder,
            set_playlist_pinned,
            reorder_playlists,
            update_playlist_details,
            reorder_playlist_tracks,
            add_tracks_to_playlist,
            remove_tracks_from_playlist,
            duplicate_playlist,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sonora");
}
