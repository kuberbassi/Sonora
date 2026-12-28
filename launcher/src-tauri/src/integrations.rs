mod browse;
mod library;
mod local;
mod social;
mod spotify;
pub use self::browse::*;
pub use self::library::*;
pub use self::local::*;
pub use self::social::*;
pub use self::spotify::*;

use crate::state::{AppState, err_str, now_ms, sync_proxy_settings};
use serde::Serialize;
use sonora_core::HomeRecommendationsBundle;
use sonora_db::PlaylistSummary;
use sonora_model::{
    AccountProfile, DownloadedTrack, LyricsBundle, PhonePairingOffer,
    RadioStation, ReplayStats, SearchBundle, SkipSegment, SongBio, SpotifyMix, Track,
    format_duration_sec,
};
use sonora_ytm::crypto::extract_sapisid;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[derive(Debug, Serialize)]
pub struct StreamPlaybackInfo {
    pub stream_url: String,
    pub mime_type: String,
    pub bitrate_kbps: u32,
    pub source_label: String,
    pub lossless: bool,
    pub offline: bool,
    pub loudness_db: Option<f64>,
    pub duration_sec: Option<u32>,
    pub sample_rate_hz: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct IntegrationsStatus {
    pub ytm_signed_in: bool,
    pub connect_history_linked: bool,
    pub connect_history_last_contact: Option<i64>,
    pub spotify_connected: bool,
    pub listenbrainz_user: Option<String>,
    pub lastfm_user: Option<String>,
    pub lastfm_has_keys: bool,
    pub discord_app_id_configured: bool,
}

#[derive(Debug, Serialize)]
pub struct UpdateCheckResult {
    pub tag_name: String,
    pub html_url: String,
    pub notes: String,
}

#[tauri::command]
pub async fn resolve_stream_info(
    state: State<'_, AppState>,
    video_id: String,
    title: Option<String>,
    artist: Option<String>,
    force_refresh: Option<bool>,
) -> Result<StreamPlaybackInfo, String> {
    sync_proxy_settings(&state);
    if force_refresh.unwrap_or(false) {
        state.proxy.evict_cached(&video_id);
    }

    // Offline downloaded fast-path
    let offline_item = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.get_download(&video_id).map_err(err_str)?
    };
    if let Some(dl) = offline_item {
        let p = std::path::PathBuf::from(&dl.file_path);
        if p.exists() {
            let mime = if dl.file_path.ends_with(".flac") {
                "audio/flac"
            } else if dl.file_path.ends_with(".m4a") {
                "audio/mp4"
            } else {
                "audio/webm"
            };
            if let Ok(mut map) = state.proxy.downloads.lock() {
                map.insert(video_id.clone(), (p, mime.to_string()));
            }
            let clean_fmt = dl
                .format_label
                .trim_start_matches("Lossless · ")
                .trim_start_matches("Hi-Fi · ");
            return Ok(StreamPlaybackInfo {
                stream_url: format!("http://127.0.0.1:{}/stream/{}", state.proxy_port, video_id),
                mime_type: mime.to_string(),
                bitrate_kbps: 0,
                source_label: format!("Offline · {clean_fmt}"),
                lossless: mime == "audio/flac",
                offline: true,
                loudness_db: None,
                duration_sec: None,
                sample_rate_hz: None,
            });
        }
    }

    let local_item = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.get_local_track(&video_id).map_err(err_str)?
    };
    if let Some(lt) = local_item {
        let p = std::path::PathBuf::from(&lt.file_path);
        if p.exists() {
            if let Ok(mut map) = state.proxy.downloads.lock() {
                map.insert(video_id.clone(), (p, lt.mime_type.clone()));
            }
            let lossless = lt.mime_type == "audio/flac"
                || lt.mime_type == "audio/wav"
                || lt.mime_type == "audio/aiff"
                || lt.format_label.contains("ALAC");
            let dur_s = lt.track.duration_ms.map(|m| (m / 1000) as u32);
            return Ok(StreamPlaybackInfo {
                stream_url: format!("http://127.0.0.1:{}/stream/{}", state.proxy_port, video_id),
                mime_type: lt.mime_type,
                bitrate_kbps: 0,
                source_label: format!("Local · {}", lt.format_label),
                lossless,
                offline: true,
                loudness_db: lt.replaygain_db.map(|rg| f64::from(-14.0 - rg)),
                duration_sec: dur_s,
                sample_rate_hz: None,
            });
        }
    }

    let resolved = match state.proxy.get_cached(&video_id) {
        Some(s) => s,
        None => {
            let subsonic_cfg = state
                .db
                .lock()
                .ok()
                .and_then(|db| crate::secrets::get_subsonic_server(&db));
            if let Some(direct) =
                crate::audio_proxy::resolve_direct_non_ytm_stream(&video_id, subsonic_cfg.as_ref())
            {
                state.proxy.put_cached(&video_id, direct.clone());
                direct
            } else {
                if sonora_ytm::subsonic::is_subsonic_track_id(&video_id) {
                    return Err("Subsonic server is not connected or the track ID is invalid".into());
                }
                let cookie = read_ytm_cookie(&state);
                let cfg = state.config.read().await.clone();
                let hint = match (title.as_deref(), artist.as_deref()) {
                    (Some(t), Some(a)) if !t.is_empty() => Some((t, a)),
                    _ => None,
                };
                let s = state
                    .ytm
                    .resolve_stream_with_quality(
                        &video_id,
                        cookie.as_deref(),
                        cfg.endpoints.lossless_addon_url.as_deref(),
                        cfg.audio_quality.eq_ignore_ascii_case("lossless"),
                        cfg.endpoints.jiosaavn_direct_enabled,
                        hint,
                    )
                    .await
                    .map_err(err_str)?;
                state.proxy.put_cached(&video_id, s.clone());
                s
            }
        }
    };

    if let Some(sec) = resolved.duration_sec.filter(|&d| d > 0) {
        let dur_text = format_duration_sec(sec);
        if let Ok(db) = state.db.lock() {
            let _ = db.fill_track_duration(&video_id, &dur_text);
        }
    }

    let mut stream_url = format!("http://127.0.0.1:{}/stream/{}", state.proxy_port, video_id);
    if let (Some(t), Some(a)) = (title.as_deref(), artist.as_deref()) {
        let mut params = url::form_urlencoded::Serializer::new(String::new());
        params.append_pair("title", t);
        params.append_pair("artist", a);
        stream_url.push('?');
        stream_url.push_str(&params.finish());
    }

    Ok(StreamPlaybackInfo {
        stream_url,
        mime_type: resolved.mime_type,
        bitrate_kbps: resolved.bitrate_kbps,
        source_label: resolved.source_label,
        lossless: resolved.lossless,
        offline: false,
        loudness_db: resolved.loudness_db,
        duration_sec: resolved.duration_sec,
        sample_rate_hz: resolved.sample_rate_hz,
    })
}

#[tauri::command]
pub async fn prefetch_stream(
    state: State<'_, AppState>,
    video_id: String,
    title: Option<String>,
    artist: Option<String>,
) -> Result<(), String> {
    if state.proxy.get_cached(&video_id).is_some() {
        return Ok(());
    }
    let cookie = read_ytm_cookie(&state);
    let cfg = state.config.read().await.clone();
    let hint = match (title.as_deref(), artist.as_deref()) {
        (Some(t), Some(a)) if !t.is_empty() => Some((t, a)),
        _ => None,
    };
    if let Ok(resolved) = state
        .ytm
        .resolve_stream_with_quality(
            &video_id,
            cookie.as_deref(),
            cfg.endpoints.lossless_addon_url.as_deref(),
            cfg.audio_quality.eq_ignore_ascii_case("lossless"),
            cfg.endpoints.jiosaavn_direct_enabled,
            hint,
        )
        .await
    {
        state.proxy.put_cached(&video_id, resolved);
    }
    Ok(())
}

#[tauri::command]
pub async fn open_ytm_login(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("ytm-login") {
        let _ = existing.set_focus();
        return Ok(());
    }
    let login_url: url::Url = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&passive=true&continue=https%3A%2F%2Fmusic.youtube.com%2F"
        .parse()
        .map_err(err_str)?;
    let music_origin: url::Url = "https://music.youtube.com".parse().map_err(err_str)?;

    let win = WebviewWindowBuilder::new(&app, "ytm-login", WebviewUrl::External(login_url))
        .title("Sign in to YouTube Music - Sonora")
        .inner_size(520.0, 720.0)
        .center()
        .build()
        .map_err(err_str)?;

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        for _ in 0..400 {
            tokio::time::sleep(Duration::from_millis(600)).await;
            let Some(popup) = app_clone.get_webview_window("ytm-login") else {
                break;
            };
            let current_host = popup
                .url()
                .ok()
                .and_then(|u| u.host_str().map(ToString::to_string))
                .unwrap_or_default();
            if current_host == "music.youtube.com" {
                if let Ok(cookies) = popup.cookies_for_url(music_origin.clone()) {
                    let header = cookies
                        .iter()
                        .map(|c| format!("{}={}", c.name(), c.value()))
                        .collect::<Vec<_>>()
                        .join("; ");
                    if extract_sapisid(&header).is_some() {
                        let st = app_clone.state::<AppState>();
                        if let Ok(db) = st.db.lock() {
                            let _ = crate::secrets::set_secret(&db, "ytm_cookie", &header);
                        }
                        let _ = st.core.set_ytm_session_cookie(Some(&header));
                        st.ytm.clear_session_cache().await;
                        sync_proxy_settings(&st);
                        let _ = popup.close();
                        let _ = app_clone.emit("sonora://ytm-signed-in", true);
                        break;
                    }
                }
            }
        }
        let _ = win;
    });

    Ok(())
}

#[tauri::command]
pub async fn sign_out_ytm(state: State<'_, AppState>) -> Result<bool, String> {
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.set_setting(crate::device_connect::ENROLLMENT_KEY, "").map_err(err_str)?;
        crate::secrets::set_secret(&db, "ytm_cookie", "")?;
    }
    let _ = state.core.set_ytm_session_cookie(None);
    state.connect_changed.notify_one();
    state.ytm.clear_session_cache().await;
    state.ytm.select_channel(None, None, None);
    sync_proxy_settings(&state);
    Ok(false)
}

#[tauri::command]
pub async fn search_all(state: State<'_, AppState>, query: String) -> Result<SearchBundle, String> {
    let cookie = read_ytm_cookie(&state);
    state
        .ytm
        .search_all(&query, cookie.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn fetch_lyrics(
    state: State<'_, AppState>,
    video_id: Option<String>,
    title: String,
    artist: String,
    album: Option<String>,
    duration_s: Option<u64>,
) -> Result<Option<LyricsBundle>, String> {
    state
        .ytm
        .fetch_lyrics_with_id(video_id.as_deref(), &title, &artist, album.as_deref(), duration_s)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn translate_lyrics(state: State<'_, AppState>, lines: Vec<String>, target: String) -> Result<Vec<Option<String>>, String> {
    state.ytm.translate_lyric_lines(&lines, &target).await.map_err(err_str)
}

#[tauri::command]
pub async fn fetch_sponsorblock(
    state: State<'_, AppState>,
    video_id: String,
) -> Result<Vec<SkipSegment>, String> {
    let cfg = state.config.read().await;
    if !cfg.endpoints.sponsorblock_enabled {
        return Ok(Vec::new());
    }
    drop(cfg);
    let prefix = sonora_core::sponsorblock_hash_prefix(&video_id);
    let categories = vec![
        "music_offtopic".to_string(),
        "intro".to_string(),
        "outro".to_string(),
    ];
    state
        .ytm
        .fetch_sponsorblock_by_prefix(&prefix, &video_id, &categories)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn fetch_song_bio(
    state: State<'_, AppState>,
    title: String,
    artist: String,
) -> Result<Option<SongBio>, String> {
    let primary = sonora_model::split_artists(&artist)
        .into_iter()
        .next()
        .unwrap_or(&artist);
    if let Ok(Some(bio)) = state.ytm.fetch_wikipedia_bio(&format!("{title} song")).await {
        return Ok(Some(bio));
    }
    state
        .ytm
        .fetch_wikipedia_bio(primary)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn fetch_radio_stations(
    state: State<'_, AppState>,
    query: Option<String>,
) -> Result<Vec<RadioStation>, String> {
    state
        .ytm
        .fetch_radio_stations(query.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn download_track(
    state: State<'_, AppState>,
    track: Track,
) -> Result<Vec<DownloadedTrack>, String> {
    let entry = state
        .core
        .download_track_to_dir(&track, &state.downloads_dir)
        .await
        .map_err(err_str)?;
    let mime = if entry.file_path.ends_with(".flac") {
        "audio/flac".to_string()
    } else if entry.file_path.ends_with(".m4a") {
        "audio/mp4".to_string()
    } else {
        "audio/webm".to_string()
    };
    if let Ok(mut map) = state.proxy.downloads.lock() {
        map.insert(track.id.clone(), (PathBuf::from(&entry.file_path), mime));
    }
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.list_downloads().map_err(err_str)
}

#[tauri::command]
pub async fn list_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadedTrack>, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.list_downloads().map_err(err_str)
}

#[tauri::command]
pub async fn remove_download(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<DownloadedTrack>, String> {
    let item = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let found = db.get_download(&id).map_err(err_str)?;
        db.remove_download(&id).map_err(err_str)?;
        found
    };
    if let Some(dl) = item {
        let _ = tokio::fs::remove_file(&dl.file_path).await;
    }
    if let Ok(mut map) = state.proxy.downloads.lock() {
        map.remove(&id);
    }
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.list_downloads().map_err(err_str)
}

#[tauri::command]
pub async fn get_replay_stats(
    state: State<'_, AppState>,
    days: i64,
    since_ms: Option<i64>,
    estimate_missing: Option<bool>,
) -> Result<ReplayStats, String> {
    let since_ms = if let Some(since) = since_ms {
        since.max(0)
    } else if days <= 0 {
        0
    } else {
        now_ms().saturating_sub(days * 86_400_000)
    };
    state.core.replay_stats_with_estimates(since_ms, estimate_missing.unwrap_or(false)).map_err(err_str)
}

#[tauri::command]
pub async fn get_artist_genre(state: State<'_, AppState>, artist: String) -> Result<Option<String>, String> {
    const DAY_MS: i64 = 86_400_000;
    static GENRE_REQUEST: tokio::sync::Mutex<Option<std::time::Instant>> = tokio::sync::Mutex::const_new(None);
    let normalized = sonora_ytm::covers::artist_genre_key(&artist);
    if normalized.is_empty() { return Ok(None); }
    let key = format!("artist_genre:{normalized}");
    let mut last_request = GENRE_REQUEST.lock().await;
    let cached = state.db.lock().map_err(err_str)?.get_setting(&key).map_err(err_str)?;
    if let Some(cached) = cached {
        if let Some((timestamp, genre)) = cached.split_once('|') {
            if let Ok(timestamp) = timestamp.parse::<i64>() {
                let ttl = if genre.is_empty() { 14 } else { 120 } * DAY_MS;
                if now_ms().saturating_sub(timestamp) < ttl {
                    return Ok((!genre.is_empty()).then(|| genre.to_string()));
                }
            }
        }
    }
    if let Some(last) = *last_request {
        let gap = Duration::from_millis(3100);
        tokio::time::sleep(gap.saturating_sub(last.elapsed())).await;
    }
    let genre = state.ytm.resolve_artist_genre(&artist).await;
    *last_request = Some(std::time::Instant::now());
    let genre = genre.map_err(err_str)?;
    let value = format!("{}|{}", now_ms(), genre.as_deref().unwrap_or_default());
    state.db.lock().map_err(err_str)?.set_setting(&key, &value).map_err(err_str)?;
    Ok(genre)
}

#[derive(Serialize)]
pub struct SmartSongFact {
    track: Track,
    played_at_ms: Vec<i64>,
    liked: bool,
    downloaded_at_ms: Option<i64>,
    lossless: bool,
}

#[tauri::command]
pub async fn get_smart_song_facts(state: State<'_, AppState>) -> Result<Vec<SmartSongFact>, String> {
    let db = state.db.lock().map_err(err_str)?;
    let mut facts = HashMap::new();
    fn know<'a>(facts: &'a mut HashMap<String, SmartSongFact>, track: Track) -> &'a mut SmartSongFact {
        facts.entry(track.id.clone()).or_insert(SmartSongFact { track, played_at_ms: Vec::new(), liked: false, downloaded_at_ms: None, lossless: false })
    }
    for play in db.list_play_history(i64::MAX as usize).map_err(err_str)? {
        know(&mut facts, play.track).played_at_ms.push(play.played_at_ms);
    }
    for track in db.list_liked().map_err(err_str)? { know(&mut facts, track).liked = true; }
    for download in db.list_downloads().map_err(err_str)? {
        let format = download.format_label.to_uppercase();
        let fact = know(&mut facts, download.track);
        fact.downloaded_at_ms = Some(download.downloaded_at_ms);
        fact.lossless = ["FLAC", "ALAC", "WAV", "LOSSLESS"].iter().any(|label| format.contains(label));
    }
    for playlist in db.list_playlists().map_err(err_str)? {
        for track in db.list_playlist_tracks(&playlist.id).map_err(err_str)? { know(&mut facts, track); }
    }
    Ok(facts.into_values().collect())
}

#[tauri::command]
pub async fn get_smart_playlists(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let db = state.db.lock().map_err(err_str)?;
    let value = db.get_setting("smart_playlists").map_err(err_str)?;
    value.map(|json| serde_json::from_str(&json).map_err(err_str)).unwrap_or_else(|| Ok(serde_json::json!([])))
}

#[tauri::command]
pub async fn save_smart_playlists(state: State<'_, AppState>, playlists: serde_json::Value) -> Result<(), String> {
    if !playlists.is_array() { return Err("Invalid smart playlists".into()); }
    state.db.lock().map_err(err_str)?.set_setting("smart_playlists", &playlists.to_string()).map_err(err_str)
}

#[tauri::command]
pub async fn get_integrations_status(
    state: State<'_, AppState>,
) -> Result<IntegrationsStatus, String> {
    let cfg = state.config.read().await;
    let has_discord = cfg
        .discord_app_id
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || bundled_discord_app_id().is_some();
    drop(cfg);

    let has_keys = effective_lastfm_keys(&state).is_some();
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    let ytm_signed_in = crate::secrets::get_secret(&db, "ytm_cookie").is_some();
    let spotify_connected = crate::secrets::get_secret(&db, "spotify_sp_dc").is_some();
    let listenbrainz_user = db
        .get_setting("listenbrainz_user")
        .map_err(err_str)?
        .filter(|s| !s.trim().is_empty());
    let lastfm_user = db
        .get_setting("lastfm_user")
        .map_err(err_str)?
        .filter(|s| !s.trim().is_empty());

    Ok(IntegrationsStatus {
        ytm_signed_in,
        connect_history_linked: db.get_setting(crate::device_connect::ENROLLMENT_KEY).map_err(err_str)?.is_some_and(|s| !s.is_empty()),
        connect_history_last_contact: db.get_setting("connect_history_last_contact").map_err(err_str)?.and_then(|s| s.parse().ok()),
        spotify_connected,
        listenbrainz_user,
        lastfm_user,
        lastfm_has_keys: has_keys,
        discord_app_id_configured: has_discord,
    })
}

#[tauri::command]
pub async fn include_earlier_history(state: State<'_, AppState>) -> Result<(), String> {
    crate::device_connect::include_earlier_history(&state.core)?;
    state.connect_changed.notify_one();
    Ok(())
}

#[tauri::command]
pub async fn unlink_connect_history(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.set_setting(crate::device_connect::ENROLLMENT_KEY, "").map_err(err_str)?;
    db.set_setting("connect_history_last_contact", "").map_err(err_str)?;
    state.connect_changed.notify_one();
    Ok(())
}

/// Opens an http/https URL in the user's default system browser.
#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Only http and https links can be opened externally.".into());
    }
    #[cfg(windows)]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", trimmed])
            .spawn()
            .map_err(|e| format!("Could not open browser: {e}"))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = trimmed;
        Err("External browser launch is only supported on Windows.".into())
    }
}

#[tauri::command]
pub async fn add_track_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track: Track,
) -> Result<Vec<PlaylistSummary>, String> {
    state.core.add_playlist_track(&playlist_id, &track).map_err(err_str)
}

#[tauri::command]
pub async fn remove_playlist_track(
    state: State<'_, AppState>,
    playlist_id: String,
    position: usize,
) -> Result<Vec<Track>, String> {
    state.core.remove_playlist_track(&playlist_id, position).map_err(err_str)
}

#[tauri::command]
pub async fn rename_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    name: String,
) -> Result<Vec<PlaylistSummary>, String> {
    state.core.rename_local_playlist(&playlist_id, &name).map_err(err_str)
}

#[tauri::command]
pub async fn check_app_update(state: State<'_, AppState>) -> Result<Option<UpdateCheckResult>, String> {
    let url = {
        let cfg = state.config.read().await;
        cfg.endpoints.update_check_url.clone()
    };
    let Some(endpoint) = url.filter(|u| u.starts_with("https://")) else {
        return Ok(None);
    };
    let Some(release) = crate::updater::fetch_latest_release(state.ytm.http_client(), &endpoint).await? else {
        return Ok(None);
    };
    if !crate::updater::is_newer(&release.version, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    Ok(Some(UpdateCheckResult {
        tag_name: release.tag_name,
        html_url: release.html_url,
        notes: release.notes,
    }))
}

#[tauri::command]
pub async fn get_account_profile(
    state: State<'_, AppState>,
) -> Result<Option<AccountProfile>, String> {
    let cookie = read_ytm_cookie(&state).unwrap_or_default();
    if cookie.trim().is_empty() {
        return Ok(None);
    }
    state
        .ytm
        .fetch_account_profile(&cookie)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn get_spotify_mixes(state: State<'_, AppState>) -> Result<Vec<SpotifyMix>, String> {
    let (sp_dc, cached) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let dc = crate::secrets::get_secret(&db, "spotify_sp_dc").unwrap_or_default();
        let c: Vec<SpotifyMix> = db
            .get_setting("spotify_mixes_cache")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        (dc, c)
    };
    if sp_dc.trim().is_empty() {
        return Ok(Vec::new());
    }
    match state.ytm.fetch_spotify_personal_mixes(&sp_dc).await {
        Ok(list) if !list.is_empty() => {
            if let (Ok(db), Ok(raw)) = (state.db.lock(), serde_json::to_string(&list)) {
                let _ = db.set_setting("spotify_mixes_cache", &raw);
            }
            Ok(list)
        }
        _ => Ok(cached),
    }
}

#[tauri::command]
pub async fn resolve_artist(
    state: State<'_, AppState>,
    name: String,
) -> Result<Option<sonora_model::ShelfItem>, String> {
    let cookie = read_ytm_cookie(&state);
    state
        .ytm
        .resolve_artist_by_name(&name, cookie.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn start_phone_pairing(app: AppHandle) -> Result<PhonePairingOffer, String> {
    crate::phone_pairing::begin_pairing(app).await
}

#[tauri::command]
pub async fn show_track_context_menu(
    app: AppHandle,
    track: Track,
    liked: bool,
    downloaded: bool,
    can_remove: bool,
) -> Result<(), String> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    let Some(win) = app.get_webview_window("main") else {
        return Ok(());
    };
    let payload = serde_json::to_string(&track).map_err(err_str)?;
    let st = app.state::<AppState>();
    if let Ok(mut pending) = st.ctx_track_json.lock() {
        *pending = Some(payload);
    }

    let play_now = MenuItemBuilder::with_id("ctx:play", "Play now").build(&app).map_err(err_str)?;
    let play_next = MenuItemBuilder::with_id("ctx:next", "Play next").build(&app).map_err(err_str)?;
    let add_queue = MenuItemBuilder::with_id("ctx:queue", "Add to queue").build(&app).map_err(err_str)?;
    let radio = MenuItemBuilder::with_id("ctx:radio", "Start song radio").build(&app).map_err(err_str)?;
    let artist = MenuItemBuilder::with_id("ctx:artist", "Go to artist").build(&app).map_err(err_str)?;
    let add_pl = MenuItemBuilder::with_id("ctx:playlist", "Add to playlist...").build(&app).map_err(err_str)?;
    let like_item = MenuItemBuilder::with_id(
        "ctx:like",
        if liked { "Remove from Liked songs" } else { "Add to Liked songs" },
    )
    .build(&app)
    .map_err(err_str)?;
    let dl_item = MenuItemBuilder::with_id(
        "ctx:download",
        if downloaded { "Downloaded offline" } else { "Download offline" },
    )
    .enabled(!downloaded)
    .build(&app)
    .map_err(err_str)?;
    let copy = MenuItemBuilder::with_id("ctx:copy", "Copy YouTube Music link").build(&app).map_err(err_str)?;

    let mut builder = MenuBuilder::new(&app)
        .items(&[&play_now, &play_next, &add_queue, &radio])
        .separator()
        .items(&[&artist]);

    if track.album_id.is_some() {
        let album = MenuItemBuilder::with_id("ctx:album", "Go to album").build(&app).map_err(err_str)?;
        builder = builder.item(&album);
    }

    builder = builder.items(&[&add_pl, &like_item, &dl_item]).separator().item(&copy);

    if can_remove {
        let rem = MenuItemBuilder::with_id("ctx:remove", "Remove").build(&app).map_err(err_str)?;
        builder = builder.separator().item(&rem);
    }

    let menu = builder.build().map_err(err_str)?;
    win.popup_menu(&menu).map_err(err_str)?;
    Ok(())
}

#[tauri::command]
pub async fn cancel_phone_pairing(state: State<'_, AppState>) -> Result<(), String> {
    if let Ok(mut guard) = state.pairing_cancel.lock() {
        if let Some(tx) = guard.take() {
            let _ = tx.send(true);
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn resolve_video_info(
    state: State<'_, AppState>,
    video_id: String,
    force_refresh: Option<bool>,
) -> Result<StreamPlaybackInfo, String> {
    let cache_key = format!("video:{video_id}");
    if force_refresh.unwrap_or(false) {
        state.proxy.evict_cached(&cache_key);
    }
    let resolved = match state.proxy.get_cached(&cache_key) {
        Some(s) => s,
        None => {
            let cookie = read_ytm_cookie(&state);
            let s = state
                .ytm
                .resolve_video_stream(&video_id, cookie.as_deref())
                .await
                .map_err(err_str)?;
            state.proxy.put_cached(&cache_key, s.clone());
            s
        }
    };
    Ok(StreamPlaybackInfo {
        stream_url: format!("http://127.0.0.1:{}/video/{}", state.proxy_port, video_id),
        mime_type: resolved.mime_type,
        bitrate_kbps: resolved.bitrate_kbps,
        source_label: resolved.source_label,
        lossless: false,
        offline: false,
        loudness_db: resolved.loudness_db,
        duration_sec: resolved.duration_sec,
        sample_rate_hz: resolved.sample_rate_hz,
    })
}

#[tauri::command]
pub async fn submit_yt_worker_result(
    state: State<'_, AppState>,
    id: String,
    result: serde_json::Value,
) -> Result<(), String> {
    let sender = state
        .worker_pending
        .lock()
        .ok()
        .and_then(|mut m| m.remove(&id));
    if let Some(tx) = sender {
        let _ = tx.send(result);
    }
    Ok(())
}

#[tauri::command]
pub async fn fetch_recommended_up_next(
    state: State<'_, AppState>,
    seed: Track,
    queue_context: Vec<Track>,
) -> Result<Vec<Track>, String> {
    state
        .core
        .recommend_up_next(&seed, &queue_context)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn record_listen_outcome(
    state: State<'_, AppState>,
    track: Track,
    heard_ms: i64,
    length_ms: Option<i64>,
    from_autoplay: bool,
    upcoming_autoplay: Vec<Track>,
    played_at_ms: Option<i64>,
) -> Result<Option<Vec<Track>>, String> {
    state
        .core
        .record_listen_outcome(&track, heard_ms, length_ms, from_autoplay, upcoming_autoplay, played_at_ms)
        .map_err(err_str)
}

#[tauri::command]
pub async fn fetch_home_recommendations(
    state: State<'_, AppState>,
) -> Result<HomeRecommendationsBundle, String> {
    state.core.fetch_home_recommendations().await.map_err(err_str)
}
