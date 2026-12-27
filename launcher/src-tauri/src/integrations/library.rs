use super::{fill_missing_track_durations, read_ytm_cookie};
use crate::state::{AppState, err_str, now_ms};
use serde::Serialize;
use sonora_model::{ChannelOption, Track, format_duration_sec};
use std::collections::HashMap;
use tauri::State;

#[tauri::command]
pub fn list_listening_timestamps(state: State<'_, AppState>) -> Result<Vec<i64>, String> {
    state.db.lock().map_err(err_str)?.list_listening_timestamps().map_err(err_str)
}

#[tauri::command]
pub async fn resolve_track_album(state: State<'_, AppState>, mut track: Track) -> Result<Option<Track>, String> {
    if track.album_id.as_ref().is_some_and(|id| !id.is_empty()) && track.album_name.as_ref().is_some_and(|name| !name.is_empty()) {
        return Ok(Some(track));
    }
    if track.id.len() != 11 { return Ok(None); }
    if let Some((name, id)) = state.db.lock().map_err(err_str)?.cached_track_album(&track.id).map_err(err_str)? {
        track.album_name = Some(name);
        track.album_id = Some(id);
        return Ok(Some(track));
    }
    let cookie = read_ytm_cookie(&state);
    if let Some(id) = track.album_id.clone().filter(|id| !id.is_empty()) {
        if let Ok(page) = state.ytm.browse(&id, cookie.as_deref()).await {
            if let Some(title) = page.title.filter(|title| !title.is_empty()) { track.album_name = Some(title); }
        }
    }
    if track.album_id.is_none() || track.album_name.is_none() {
        let query = format!("{} {}", track.title, track.artist);
        let songs = state.ytm.search_songs(&query, cookie.as_deref()).await.unwrap_or_default();
        let mut found = songs.into_iter().find(|found| found.id == track.id && found.album_id.is_some() && found.album_name.is_some());
        if found.is_none() {
            if let Ok(queue) = state.ytm.next_up(&track.id, None, cookie.as_deref()).await {
                found = queue.into_iter().find(|found| found.id == track.id && found.album_id.is_some() && found.album_name.is_some());
            }
        }
        if let Some(found) = found {
            track.album_id = found.album_id;
            track.album_name = found.album_name;
        }
    }
    if track.album_id.is_some() && track.album_name.is_some() {
        state.db.lock().map_err(err_str)?.upsert_song(&track).map_err(err_str)?;
        Ok(Some(track))
    } else { Ok(None) }
}

#[tauri::command]
pub async fn hydrate_track_durations(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    let mut out: HashMap<String, String> = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.cached_durations(&ids).ok())
        .unwrap_or_default();
    let missing: Vec<String> = ids
        .into_iter()
        .filter(|id| id.len() == 11 && !out.contains_key(id))
        .collect();
    if !missing.is_empty() {
        let fetched = state.ytm.hydrate_durations_batch(&missing, 18).await;
        if let Ok(db) = state.db.lock() {
            for (id, sec) in fetched {
                if sec > 0 {
                    let txt = format_duration_sec(sec);
                    let _ = db.fill_track_duration(&id, &txt);
                    out.insert(id, txt);
                }
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn update_track_duration(
    state: State<'_, AppState>,
    id: String,
    duration_sec: u32,
) -> Result<(), String> {
    if duration_sec == 0 || id.trim().is_empty() {
        return Ok(());
    }
    let txt = format_duration_sec(duration_sec);
    if let Ok(db) = state.db.lock() {
        let _ = db.fill_track_duration(&id, &txt);
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct YtmLibraryBundle {
    pub playlists: Vec<sonora_model::ShelfItem>,
    pub albums: Vec<sonora_model::ShelfItem>,
    pub artists: Vec<sonora_model::ShelfItem>,
}

#[tauri::command]
pub async fn fetch_ytm_library(state: State<'_, AppState>) -> Result<YtmLibraryBundle, String> {
    let Some(cookie) = read_ytm_cookie(&state) else {
        return Ok(YtmLibraryBundle {
            playlists: Vec::new(),
            albums: Vec::new(),
            artists: Vec::new(),
        });
    };
    let (pl, al, ar) = tokio::join!(
        state.ytm.fetch_ytm_library_items("FEmusic_liked_playlists", &cookie),
        state.ytm.fetch_ytm_library_items("FEmusic_liked_albums", &cookie),
        state.ytm.fetch_ytm_library_items("FEmusic_library_corpus_artists", &cookie),
    );
    Ok(YtmLibraryBundle {
        playlists: pl.unwrap_or_default(),
        albums: al.unwrap_or_default(),
        artists: ar.unwrap_or_default(),
    })
}

#[derive(Debug, Serialize)]
pub struct YtmLikedSyncResult {
    pub added_count: usize,
    pub liked_ids: Vec<String>,
    pub liked_tracks: Vec<Track>,
}

#[tauri::command]
pub async fn sync_ytm_liked(state: State<'_, AppState>) -> Result<YtmLikedSyncResult, String> {
    let Some(cookie) = read_ytm_cookie(&state) else {
        return Err("Sign in to YouTube Music to sync liked songs.".into());
    };
    let mut remote = state.ytm.fetch_ytm_liked_songs(&cookie).await.map_err(err_str)?;
    fill_missing_track_durations(&state, &mut remote).await;
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    let added_count = db.merge_remote_likes(&remote, now_ms()).map_err(err_str)?;
    let liked_ids: Vec<String> = db.liked_ids().map_err(err_str)?.into_iter().collect();
    let liked_tracks = db.list_liked().map_err(err_str)?;
    Ok(YtmLikedSyncResult {
        added_count,
        liked_ids,
        liked_tracks,
    })
}

#[tauri::command]
pub async fn toggle_subscribe_artist(
    state: State<'_, AppState>,
    channel_id: String,
    subscribed: bool,
) -> Result<bool, String> {
    let Some(cookie) = read_ytm_cookie(&state) else {
        return Err("Sign in to YouTube Music to subscribe to artists.".into());
    };
    state
        .ytm
        .set_ytm_subscribed(&channel_id, subscribed, &cookie)
        .await
        .map_err(err_str)?;
    Ok(subscribed)
}

#[tauri::command]
pub async fn toggle_save_collection(
    state: State<'_, AppState>,
    playlist_id: String,
    saved: bool,
) -> Result<bool, String> {
    let Some(cookie) = read_ytm_cookie(&state) else {
        return Err("Sign in to YouTube Music to save albums or playlists.".into());
    };
    state
        .ytm
        .rate_ytm_playlist(&playlist_id, saved, &cookie)
        .await
        .map_err(err_str)?;
    Ok(saved)
}

#[tauri::command]
pub async fn report_ytm_play(
    state: State<'_, AppState>,
    video_id: String,
    watched_sec: u32,
) -> Result<(), String> {
    let enabled = state.config.read().await.yt_history_two_way_sync;
    if !enabled {
        return Ok(());
    }
    let Some(cookie) = read_ytm_cookie(&state) else {
        return Ok(());
    };
    state.ytm.report_ytm_playback(&video_id, &cookie, watched_sec).await.map_err(err_str)
}

#[tauri::command]
pub async fn get_ytm_channels(state: State<'_, AppState>) -> Result<Vec<ChannelOption>, String> {
    let Some(cookie) = read_ytm_cookie(&state) else {
        return Ok(Vec::new());
    };
    state.ytm.account_channels(&cookie).await.map_err(err_str)
}

#[tauri::command]
pub async fn select_ytm_channel(
    state: State<'_, AppState>,
    page_id: Option<String>,
    data_sync_id: Option<String>,
    auth_user: Option<String>,
) -> Result<(), String> {
    state.db.lock().map_err(|_| "db lock poisoned".to_string())?
        .set_setting(crate::device_connect::ENROLLMENT_KEY, "").map_err(err_str)?;
    state.connect_changed.notify_one();
    state.ytm.select_channel(page_id, data_sync_id, auth_user);
    Ok(())
}
