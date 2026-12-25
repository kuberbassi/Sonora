use crate::state::{AppState, err_str, now_ms, sync_proxy_settings};
use serde::{Deserialize, Serialize};
use sonora_core::{
    sonora_mix::{AutomixOptions, Ending, MixPlan, Opening},
    HomeRecommendationsBundle, LocalLibraryBundle, QueuePreloadPlan, SubsonicAlbumPage, SubsonicArtistPage, SubsonicPlaylistPage,
    SubsonicStatus,
};
use sonora_db::{PlaylistSummary, SpotifySyncLink};
use sonora_dsp::{AutoEqEntry, AutoEqProfile};
use sonora_model::{
    AccountProfile, ArtistReleaseAlert, AudiobookItem, AudiobookPage, ChannelOption,
    CommentPage, CommentThread, DownloadedTrack, FollowedArtist, LyricsBundle, PhonePairingOffer,
    PodcastShow, PodcastShowPage, RadioStation, ReplayStats, SearchBundle, SkipSegment, SongBio,
    SpotifyMix, SubsonicAlbum, SubsonicArtist, SubsonicPlaylist, SubsonicSearchResults, Track,
    format_duration_sec,
};
use sonora_ytm::BrowsePage;
use sonora_ytm::crypto::extract_sapisid;
use sonora_ytm::social::LastFmTokenInit;
use std::collections::{HashMap, HashSet};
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

#[derive(Debug, Deserialize)]
pub struct DiscordPresenceArgs {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub artwork_url: Option<String>,
    pub playing: bool,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
    pub video_id: Option<String>,
}

fn bundled_lastfm_keys() -> Option<(String, String)> {
    let k = option_env!("LASTFM_API_KEY")
        .map(str::to_string)
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("LASTFM_API_KEY").ok())
        .unwrap_or_default();
    let s = option_env!("LASTFM_API_SECRET")
        .map(str::to_string)
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("LASTFM_API_SECRET").ok())
        .unwrap_or_default();
    let k = k.trim();
    let s = s.trim();
    (!k.is_empty() && !s.is_empty()).then(|| (k.to_string(), s.to_string()))
}

fn bundled_discord_app_id() -> Option<String> {
    let compiled = option_env!("DISCORD_APP_ID").unwrap_or("").trim();
    if !compiled.is_empty() {
        return Some(compiled.to_string());
    }
    std::env::var("DISCORD_APP_ID")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn effective_lastfm_keys(state: &AppState) -> Option<(String, String)> {
    if let Ok(db) = state.db.lock() {
        let k = crate::secrets::get_secret(&db, "lastfm_key").unwrap_or_default();
        let s = crate::secrets::get_secret(&db, "lastfm_secret").unwrap_or_default();
        if !k.trim().is_empty() && !s.trim().is_empty() {
            return Some((k.trim().to_string(), s.trim().to_string()));
        }
    }
    bundled_lastfm_keys()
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
pub async fn open_spotify_login(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("spotify-login") {
        let _ = existing.set_focus();
        return Ok(());
    }
    let spotify_url: url::Url = "https://open.spotify.com/".parse().map_err(err_str)?;

    let win = WebviewWindowBuilder::new(&app, "spotify-login", WebviewUrl::External(spotify_url.clone()))
        .title("Connect Spotify - Sonora")
        .incognito(true)
        .inner_size(520.0, 720.0)
        .center()
        .build()
        .map_err(err_str)?;

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        for _ in 0..400 {
            tokio::time::sleep(Duration::from_millis(650)).await;
            let Some(popup) = app_clone.get_webview_window("spotify-login") else {
                break;
            };
            if let Ok(cookies) = popup.cookies_for_url(spotify_url.clone()) {
                if let Some(sp_dc) = cookies.iter().find(|c| c.name() == "sp_dc") {
                    let val = sp_dc.value().trim().to_string();
                    if !val.is_empty() {
                        let st = app_clone.state::<AppState>();
                        if let Ok(db) = st.db.lock() {
                            let _ = crate::secrets::set_secret(&db, "spotify_sp_dc", &val);
                        }
                        let _ = st.core.set_spotify_session_cookie(Some(&val));
                        st.ytm.clear_spotify_session_cache().await;
                        let _ = popup.close();
                        let _ = app_clone.emit("sonora://spotify-connected", true);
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
pub async fn sign_out_spotify(state: State<'_, AppState>) -> Result<bool, String> {
    let _sync_guard = state.spotify_sync_lock.try_lock().map_err(|_| "Wait for the current Spotify sync to finish".to_string())?;
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        crate::secrets::set_secret(&db, "spotify_sp_dc", "")?;
        let _ = db.set_setting("spotify_mixes_cache", "");
    }
    let _ = state.core.set_spotify_session_cookie(None);
    state.ytm.clear_spotify_session_cache().await;
    Ok(false)
}

pub(crate) async fn match_and_persist_spotify_playlist(
    state: &AppState,
    sp: &sonora_ytm::SpotifyPlaylist,
    source_url: &str,
    auto_sync: bool,
) -> Result<(SpotifySyncLink, Vec<Track>, usize), String> {
    let local_playlist_id = format!("sp-{}", sp.id);
    let uris: Vec<String> = sp
        .tracks
        .iter()
        .map(|t| t.uri.clone())
        .filter(|u| !u.is_empty())
        .collect();
    let cached = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.get_spotify_track_matches(&uris).unwrap_or_default()
    };

    let (mut matched, newly_cached, unmatched_indices) = state
        .ytm
        .match_spotify_tracks_concurrent(&sp.tracks, &cached, false)
        .await;
    fill_missing_track_durations(state, &mut matched).await;
    let source_count = sp.source_count.unwrap_or(sp.tracks.len()).max(sp.tracks.len());
    let unmatched_count = unmatched_indices.len().max(source_count.saturating_sub(matched.len()));
    let unmatched_tracks = unmatched_indices.iter().filter_map(|index| sp.tracks.get(*index))
        .map(|track| format!("{} - {}", track.title, track.artist)).collect();

    let cover_fallback = sp
        .cover_url
        .clone()
        .or_else(|| matched.first().and_then(|t| t.thumbnail_url.clone()));

    let versioned_rev = sp.revision_id.as_deref().map(|r| {
        if unmatched_count > 0 { return "incomplete".to_string(); }
        if r.starts_with("v4:") {
            r.to_string()
        } else {
            format!("v4:{r}")
        }
    }).or_else(|| (unmatched_count > 0).then(|| "incomplete".to_string()));

    let link = SpotifySyncLink {
        id: format!("sync-{}", sp.id),
        source_url: source_url.to_string(),
        title: sp.title.clone(),
        local_playlist_id: local_playlist_id.clone(),
        auto_sync,
        last_synced_at_ms: now_ms(),
        track_count: matched.len() as i64,
        cover_url: cover_fallback.clone(),
        folder_name: sp.folder_name.clone(),
        owner_name: sp.owner_name.clone(),
        revision: versioned_rev.clone(),
        source_count: Some(source_count as i64),
        unmatched_tracks,
    };

    {
        let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let _ = db.put_spotify_track_matches(&newly_cached, now_ms());
        let previous_count = db.list_playlist_tracks(&local_playlist_id).map_err(err_str)?.len();
        if unmatched_count > 0 && matched.len() < previous_count && source_count >= previous_count {
            return Err(format!("Only {} of {} Spotify songs matched this time. The existing {} song playlist was kept. Sync again to retry.", matched.len(), source_count, previous_count));
        }
        db.create_playlist(&local_playlist_id, &sp.title).map_err(err_str)?;
        db.rename_playlist(&local_playlist_id, &sp.title).map_err(err_str)?;
        db.replace_playlist_tracks(&local_playlist_id, &matched).map_err(err_str)?;
        db.set_playlist_spotify_meta(
            &local_playlist_id,
            cover_fallback.as_deref(),
            Some("spotify"),
            sp.folder_name.as_deref(),
            sp.owner_name.as_deref(),
            versioned_rev.as_deref(),
        )
        .map_err(err_str)?;
        db.upsert_spotify_sync(&link).map_err(err_str)?;
    }

    Ok((link, matched, unmatched_count))
}

#[tauri::command]
pub async fn sync_spotify_account(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(Vec<PlaylistSummary>, Vec<SpotifySyncLink>), String> {
    let _sync_guard = state.spotify_sync_lock.try_lock().map_err(|_| "Spotify sync is already running".to_string())?;
    let sp_dc = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        crate::secrets::get_secret(&db, "spotify_sp_dc").unwrap_or_default()
    };
    if sp_dc.trim().is_empty() {
        return Err("Connect your Spotify account first.".into());
    }

    let entries = state.ytm.fetch_spotify_library_index(&sp_dc).await.map_err(err_str)?;

    let (existing_by_id, local_counts): (HashMap<String, SpotifySyncLink>, HashMap<String, usize>) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let links = db.list_spotify_syncs().map_err(err_str)?
            .into_iter().map(|link| (link.id.clone(), link)).collect();
        let counts = db.list_playlists().map_err(err_str)?
            .into_iter().map(|playlist| (playlist.id, playlist.track_count)).collect();
        (links, counts)
    };

    let mut keep_ids = HashSet::new();
    let mut failures = Vec::new();
    let total_entries = entries.len();

    for (idx, entry) in entries.into_iter().enumerate() {
        let sync_id = format!("sync-{}", entry.id);
        keep_ids.insert(sync_id.clone());
        let source_url = if entry.id == "liked" {
            "liked".to_string()
        } else {
            format!("https://open.spotify.com/playlist/{}", entry.id)
        };
        let local_playlist_id = format!("sp-{}", entry.id);

        let _ = app.emit(
            "sonora://spotify-sync-progress",
            serde_json::json!({
                "current": entry.title,
                "index": idx + 1,
                "count": total_entries,
            }),
        );

        let existing = existing_by_id.get(&sync_id);
        let remote_rev = state
            .ytm
            .fetch_spotify_revision(&sp_dc, &entry.id)
            .await
            .ok()
            .flatten();

        // Revision unchanged -> only update metadata/folder/title cleanly without re-searching tracks!
        if let (Some(prev), Some(rev)) = (existing, remote_rev.as_ref()) {
            let v4_rev = if rev.starts_with("v4:") {
                rev.clone()
            } else {
                format!("v4:{rev}")
            };
            if prev.revision.as_deref() == Some(v4_rev.as_str())
                && prev.track_count > 0
                && prev.unmatched_tracks.is_empty()
                && local_counts.get(&prev.local_playlist_id).copied() == usize::try_from(prev.track_count).ok()
            {
                let updated = SpotifySyncLink {
                    title: entry.title.clone(),
                    cover_url: entry.cover_url.clone().or_else(|| prev.cover_url.clone()),
                    folder_name: entry.folder_name.clone(),
                    owner_name: entry.owner_name.clone().or_else(|| prev.owner_name.clone()),
                    last_synced_at_ms: now_ms(),
                    ..prev.clone()
                };
                let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
                db.rename_playlist(&local_playlist_id, &entry.title)
                    .map_err(err_str)?;
                db.set_playlist_spotify_meta(
                    &local_playlist_id,
                    updated.cover_url.as_deref(),
                    Some("spotify"),
                    updated.folder_name.as_deref(),
                    updated.owner_name.as_deref(),
                    Some(v4_rev.as_str()),
                )
                .map_err(err_str)?;
                db.upsert_spotify_sync(&updated).map_err(err_str)?;
                continue;
            }
        }

        match state
            .ytm
            .fetch_spotify_pathfinder_playlist(&sp_dc, &entry.id)
            .await
        {
            Ok(mut sp) => {
            sp.title = entry.title;
            if sp.cover_url.is_none() {
                sp.cover_url = entry.cover_url;
            }
            sp.folder_name = entry.folder_name;
            sp.owner_name = sp.owner_name.or(entry.owner_name);
            sp.is_owned = entry.is_owned;
            if sp.revision_id.is_none() {
                sp.revision_id = remote_rev;
            }
            if let Err(error) = match_and_persist_spotify_playlist(&state, &sp, &source_url, true).await { failures.push(format!("{}: {error}", sp.title)); }
            }
            Err(error) => failures.push(format!("{}: {error}", entry.title)),
        }
    }

    for link in existing_by_id.values().filter(|link| !keep_ids.contains(&link.id)) {
        match state.ytm.fetch_spotify_playlist_smart(&link.source_url, Some(&sp_dc)).await {
            Ok(mut playlist) => {
                playlist.folder_name = link.folder_name.clone();
                if let Err(error) = match_and_persist_spotify_playlist(&state, &playlist, &link.source_url, link.auto_sync).await {
                    failures.push(format!("{}: {error}", link.title));
                }
            }
            Err(error) => failures.push(format!("{}: {error}", link.title)),
        }
    }
    if !failures.is_empty() {
        return Err(format!("Spotify sync completed with {} incomplete playlists. {}", failures.len(), failures[0]));
    }
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    Ok((db.list_playlists().map_err(err_str)?, db.list_spotify_syncs().map_err(err_str)?))
}

#[tauri::command]
pub async fn sync_due_spotify_playlists(
    state: State<'_, AppState>,
 ) -> Result<(Vec<PlaylistSummary>, Vec<SpotifySyncLink>), String> {
    let _sync_guard = match state.spotify_sync_lock.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
            return Ok((db.list_playlists().map_err(err_str)?, db.list_spotify_syncs().map_err(err_str)?));
        }
    };
    let (sp_dc, links, local_counts) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let dc = crate::secrets::get_secret(&db, "spotify_sp_dc");
        let l = db.list_spotify_syncs().map_err(err_str)?;
        let counts: HashMap<_, _> = db.list_playlists().map_err(err_str)?.into_iter().map(|p| (p.id, p.track_count)).collect();
        (dc, l, counts)
    };
    let cutoff = now_ms() - 6 * 60 * 60 * 1000;
    for link in links {
        if !link.auto_sync || link.last_synced_at_ms > cutoff {
            continue;
        }
        if let Some(ref dc) = sp_dc {
            if let Some(sp_id) = link.local_playlist_id.strip_prefix("sp-") {
                if let Ok(Some(rev)) = state.ytm.fetch_spotify_revision(dc, sp_id).await {
                    let v4_rev = if rev.starts_with("v4:") {
                        rev
                    } else {
                        format!("v4:{rev}")
                    };
                    if link.revision.as_deref() == Some(v4_rev.as_str())
                        && link.track_count > 0
                        && link.unmatched_tracks.is_empty()
                        && local_counts.get(&link.local_playlist_id).copied() == usize::try_from(link.track_count).ok()
                    {
                        let updated = SpotifySyncLink {
                            last_synced_at_ms: now_ms(),
                            ..link
                        };
                        if let Ok(db) = state.db.lock() {
                            let _ = db.upsert_spotify_sync(&updated);
                        }
                        continue;
                    }
                }
            }
        }
        if let Ok(mut sp) = state
            .ytm
            .fetch_spotify_playlist_smart(&link.source_url, sp_dc.as_deref())
            .await
        {
            sp.folder_name = link.folder_name.clone();
            let _ = match_and_persist_spotify_playlist(&state, &sp, &link.source_url, true).await;
        }
    }
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    Ok((
        db.list_playlists().map_err(err_str)?,
        db.list_spotify_syncs().map_err(err_str)?,
    ))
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
    state.ytm.fetch_sponsorblock(&video_id).await.map_err(err_str)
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

#[tauri::command]
pub async fn set_listenbrainz_token(
    state: State<'_, AppState>,
    token: String,
) -> Result<Option<String>, String> {
    let clean = token.trim();
    if clean.is_empty() {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        crate::secrets::set_secret(&db, "listenbrainz_token", "")?;
        db.set_setting("listenbrainz_user", "").map_err(err_str)?;
        return Ok(None);
    }
    let user = state.ytm.listenbrainz_validate(clean).await.map_err(err_str)?;
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "listenbrainz_token", clean)?;
    db.set_setting("listenbrainz_user", &user).map_err(err_str)?;
    Ok(Some(user))
}

#[tauri::command]
pub async fn set_lastfm_keys(
    state: State<'_, AppState>,
    api_key: String,
    secret: String,
) -> Result<bool, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "lastfm_key", api_key.trim())?;
    crate::secrets::set_secret(&db, "lastfm_secret", secret.trim())?;
    Ok(!api_key.trim().is_empty() && !secret.trim().is_empty())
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
pub async fn start_lastfm_auth(state: State<'_, AppState>) -> Result<LastFmTokenInit, String> {
    let (key, secret) = effective_lastfm_keys(&state)
        .ok_or_else(|| "Enter your Last.fm API key and secret first.".to_string())?;
    state
        .ytm
        .lastfm_start_auth(&key, &secret)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn finish_lastfm_auth(
    state: State<'_, AppState>,
    token: String,
) -> Result<String, String> {
    let (key, secret) = effective_lastfm_keys(&state)
        .ok_or_else(|| "Missing Last.fm API key/secret.".to_string())?;
    let sess = state
        .ytm
        .lastfm_finish_auth(&key, &secret, &token)
        .await
        .map_err(err_str)?;
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "lastfm_session", &sess.session_key)?;
    db.set_setting("lastfm_user", &sess.username).map_err(err_str)?;
    Ok(sess.username)
}

#[tauri::command]
pub async fn sign_out_lastfm(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "lastfm_session", "")?;
    db.set_setting("lastfm_user", "").map_err(err_str)?;
    Ok(())
}

#[tauri::command]
pub async fn scrobble_event(
    state: State<'_, AppState>,
    track: Track,
    scrobble: bool,
    started_at_ms: Option<i64>,
    duration_ms: Option<u64>,
) -> Result<(), String> {
    let (lb_token, lfm_sess) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let lb = crate::secrets::get_secret(&db, "listenbrainz_token");
        let lfm = crate::secrets::get_secret(&db, "lastfm_session");
        (lb, lfm)
    };

    if let Some(tok) = lb_token {
        let ts = scrobble.then(|| (started_at_ms.unwrap_or_else(now_ms) / 1000).max(0) as u64);
        let _ = state
            .ytm
            .listenbrainz_submit(&tok, &track, ts, duration_ms)
            .await;
    }

    if let (Some(sk), Some((key, secret))) = (lfm_sess, effective_lastfm_keys(&state)) {
        let dur_s = duration_ms.map(|d| d / 1000);
        if scrobble {
            let ts = (started_at_ms.unwrap_or_else(now_ms) / 1000).max(0) as u64;
            let _ = state
                .ytm
                .lastfm_scrobble(&key, &secret, &sk, &track, ts, dur_s)
                .await;
        } else {
            let _ = state
                .ytm
                .lastfm_now_playing(&key, &secret, &sk, &track, dur_s)
                .await;
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn update_discord_presence(
    state: State<'_, AppState>,
    args: DiscordPresenceArgs,
) -> Result<(), String> {
    let cfg = state.config.read().await;
    if !cfg.discord_rpc_enabled {
        if let Ok(mut ipc) = state.discord.lock() {
            ipc.disconnect();
        }
        return Ok(());
    }
    let app_id = cfg
        .discord_app_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(bundled_discord_app_id);
    drop(cfg);

    let Some(id) = app_id else {
        return Ok(());
    };
    if let Ok(mut ipc) = state.discord.lock() {
        ipc.update_presence(
            &id,
            args.title.as_deref(),
            args.artist.as_deref(),
            args.artwork_url.as_deref(),
            args.playing,
            args.elapsed_ms,
            args.duration_ms,
            args.video_id.as_deref(),
        );
    }
    Ok(())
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
    let resp = state
        .ytm
        .http_client()
        .get(&endpoint)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(err_str)?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let body: serde_json::Value = resp.json().await.map_err(err_str)?;
    let tag_name = body
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("v0.0.1")
        .to_string();
    let html_url = body
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/kuberbassi/Sonora/releases")
        .to_string();
    let notes = body
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok(Some(UpdateCheckResult {
        tag_name,
        html_url,
        notes,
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
pub async fn get_artist_hero_art(
    state: State<'_, AppState>,
    artist_name: String,
    browse_id: String,
    titles: Vec<String>,
) -> Result<Option<sonora_ytm::covers::AppleArtistHero>, String> {
    Ok(state
        .ytm
        .fetch_apple_artist_hero(&artist_name, &browse_id, &titles)
        .await)
}

#[tauri::command]
pub async fn resolve_fallback_cover(
    state: State<'_, AppState>,
    title: String,
    artist: String,
) -> Result<Option<String>, String> {
    Ok(state.ytm.resolve_itunes_cover(&title, &artist).await)
}

fn read_ytm_cookie(state: &AppState) -> Option<String> {
    state
        .db
        .lock()
        .ok()
        .and_then(|db| crate::secrets::get_secret(&db, "ytm_cookie"))
}

/// Fills missing track durations from SQLite cache first, then fast bounded parallel `/player` lookups.
pub async fn fill_missing_track_durations(state: &AppState, tracks: &mut [Track]) {
    state.core.fill_missing_track_durations(tracks).await;
}

#[tauri::command]
pub async fn browse_ytm_params(
    state: State<'_, AppState>,
    browse_id: String,
    params: Option<String>,
) -> Result<BrowsePage, String> {
    let cookie = read_ytm_cookie(&state);
    let mut page = state
        .ytm
        .browse_with_params(&browse_id, params.as_deref(), cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut page.tracks).await;
    Ok(page)
}

#[tauri::command]
pub async fn browse_ytm_continuation(
    state: State<'_, AppState>,
    token: String,
) -> Result<BrowsePage, String> {
    let cookie = read_ytm_cookie(&state);
    let mut page = state
        .ytm
        .browse_continuation(&token, cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut page.tracks).await;
    Ok(page)
}

#[tauri::command]
pub async fn fetch_ytm_charts(
    state: State<'_, AppState>,
    country: Option<String>,
) -> Result<BrowsePage, String> {
    let cookie = read_ytm_cookie(&state);
    let mut page = state
        .ytm
        .charts(country.as_deref(), cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut page.tracks).await;
    Ok(page)
}

#[tauri::command]
pub async fn fetch_mix_queue(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    let cookie = read_ytm_cookie(&state);
    let mut tracks = state
        .ytm
        .mix_queue(&playlist_id, cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut tracks).await;
    Ok(tracks)
}

#[tauri::command]
pub async fn search_suggestions(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<String>, String> {
    state.ytm.search_suggestions(&query).await.map_err(err_str)
}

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

#[tauri::command]
pub async fn list_local_library(state: State<'_, AppState>) -> Result<LocalLibraryBundle, String> {
    state.core.list_local_library().map_err(err_str)
}

#[tauri::command]
pub async fn pick_local_folder() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        let res = tokio::task::spawn_blocking(|| -> Option<String> {
            use windows::Win32::System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            };
            use windows::Win32::UI::Shell::{
                FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
                SIGDN_FILESYSPATH,
            };
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let init_ok = hr.is_ok();
                let picked = (|| -> windows::core::Result<Option<String>> {
                    let dialog: IFileOpenDialog =
                        CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                    let opts = dialog.GetOptions()?;
                    dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
                    if dialog.Show(None).is_err() {
                        return Ok(None);
                    }
                    let item = dialog.GetResult()?;
                    let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH)?;
                    let s = pwstr.to_string().ok();
                    CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
                    Ok(s)
                })()
                .ok()
                .flatten();
                if init_ok {
                    CoUninitialize();
                }
                picked
            }
        })
        .await
        .map_err(err_str)?;
        Ok(res)
    }
    #[cfg(not(windows))]
    {
        Ok(None)
    }
}

#[tauri::command]
pub async fn add_local_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<LocalLibraryBundle, String> {
    state.core.add_local_folder(&path).await.map_err(err_str)
}

#[tauri::command]
pub async fn remove_local_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<LocalLibraryBundle, String> {
    state.core.remove_local_folder(&path).map_err(err_str)
}

#[tauri::command]
pub async fn scan_local_folders(state: State<'_, AppState>) -> Result<LocalLibraryBundle, String> {
    state.core.scan_local_folders().await.map_err(err_str)
}

#[tauri::command]
pub fn evaluate_queue_preload(
    state: State<'_, AppState>,
    unmetered: bool,
    boost: bool,
) -> Result<QueuePreloadPlan, String> {
    state
        .core
        .evaluate_queue_preload(unmetered, boost)
        .map_err(err_str)
}

#[tauri::command]
pub fn plan_automix(
    state: State<'_, AppState>,
    duration_ms: i64,
    ending: Option<Ending>,
    opening: Option<Opening>,
    options: Option<AutomixOptions>,
) -> MixPlan {
    state.core.plan_automix(
        duration_ms,
        ending.as_ref(),
        opening.as_ref(),
        &options.unwrap_or_default(),
    )
}

#[tauri::command]
pub fn evaluate_smart_downloads(
    state: State<'_, AppState>,
    mix_tracks: Vec<Vec<Track>>,
    limit: usize,
    hide_explicit: bool,
) -> Result<Vec<Track>, String> {
    state
        .core
        .evaluate_smart_download_candidates(&mix_tracks, limit, hide_explicit)
        .map_err(err_str)
}

#[tauri::command]
pub async fn autoeq_search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<AutoEqEntry>, String> {
    state
        .core
        .search_autoeq(&query, limit.unwrap_or(60))
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn autoeq_load(
    state: State<'_, AppState>,
    entry: AutoEqEntry,
) -> Result<AutoEqProfile, String> {
    state.core.load_autoeq_profile(&entry).await.map_err(err_str)
}

#[tauri::command]
pub async fn browse_podcast_show(
    state: State<'_, AppState>,
    show_id: String,
) -> Result<PodcastShowPage, String> {
    state.core.browse_podcast_show(&show_id).await.map_err(err_str)
}

#[tauri::command]
pub async fn search_rss_podcasts(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<PodcastShow>, String> {
    state.core.search_rss_podcasts(&query).await.map_err(err_str)
}

#[tauri::command]
pub async fn open_comment_thread(
    state: State<'_, AppState>,
    video_id: String,
) -> Result<CommentThread, String> {
    state.core.open_comment_thread(&video_id).await.map_err(err_str)
}

#[tauri::command]
pub async fn fetch_comment_page(
    state: State<'_, AppState>,
    continuation_token: String,
) -> Result<CommentPage, String> {
    state
        .core
        .fetch_comment_page(&continuation_token)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn mutate_comment(state: State<'_, AppState>, kind: String, params: String, text: Option<String>) -> Result<CommentPage, String> {
    state.core.mutate_comment(&kind, &params, text.as_deref()).await.map_err(err_str)
}

#[tauri::command]
pub fn follow_artist(
    state: State<'_, AppState>,
    browse_id: String,
    name: String,
    thumbnail_url: Option<String>,
    known_release_ids: Option<Vec<String>>,
) -> Result<Vec<FollowedArtist>, String> {
    state
        .core
        .follow_artist(
            &browse_id,
            &name,
            thumbnail_url,
            known_release_ids.unwrap_or_default(),
        )
        .map_err(err_str)
}

#[tauri::command]
pub fn unfollow_artist(
    state: State<'_, AppState>,
    browse_id: String,
) -> Result<Vec<FollowedArtist>, String> {
    state.core.unfollow_artist(&browse_id).map_err(err_str)
}

#[tauri::command]
pub fn list_followed_artists(state: State<'_, AppState>) -> Result<Vec<FollowedArtist>, String> {
    state.core.list_followed_artists().map_err(err_str)
}

#[tauri::command]
pub async fn check_followed_releases(
    state: State<'_, AppState>,
) -> Result<Vec<ArtistReleaseAlert>, String> {
    state.core.check_followed_releases().await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_connect(
    state: State<'_, AppState>,
    address: String,
    user: String,
    password: String,
) -> Result<SubsonicStatus, String> {
    let cfg = state
        .ytm
        .subsonic_connect(&address, &user, &password)
        .await
        .map_err(err_str)?;
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        crate::secrets::save_subsonic_server(&db, &cfg)?;
    }
    let status = state
        .core
        .sync_subsonic_session_config(Some(&cfg))
        .map_err(err_str)?;
    sync_proxy_settings(&state);
    Ok(status)
}

#[tauri::command]
pub fn subsonic_disconnect(state: State<'_, AppState>) -> Result<SubsonicStatus, String> {
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.clear_subsonic_server().map_err(err_str)?;
    }
    let status = state
        .core
        .sync_subsonic_session_config(None)
        .map_err(err_str)?;
    sync_proxy_settings(&state);
    Ok(status)
}

#[tauri::command]
pub fn subsonic_status(state: State<'_, AppState>) -> Result<SubsonicStatus, String> {
    state.core.subsonic_status().map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<SubsonicSearchResults, String> {
    state.core.subsonic_search(&query).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_albums(
    state: State<'_, AppState>,
    list_type: Option<String>,
    size: Option<usize>,
) -> Result<Vec<SubsonicAlbum>, String> {
    state
        .core
        .subsonic_albums(list_type.as_deref().unwrap_or("newest"), size.unwrap_or(40))
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_album(
    state: State<'_, AppState>,
    album_id: String,
) -> Result<SubsonicAlbumPage, String> {
    state.core.subsonic_album(&album_id).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_artists(state: State<'_, AppState>) -> Result<Vec<SubsonicArtist>, String> {
    state.core.subsonic_artists().await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_artist(state: State<'_, AppState>, id: String) -> Result<SubsonicArtistPage, String> {
    state.core.subsonic_artist(&id).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_playlist(state: State<'_, AppState>, id: String) -> Result<SubsonicPlaylistPage, String> {
    state.core.subsonic_playlist(&id).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_random_songs(state: State<'_, AppState>, size: Option<usize>) -> Result<Vec<Track>, String> {
    state.core.subsonic_random_songs(size.unwrap_or(50)).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_playlists(
    state: State<'_, AppState>,
) -> Result<Vec<SubsonicPlaylist>, String> {
    state.core.subsonic_playlists().await.map_err(err_str)
}

#[tauri::command]
pub fn subsonic_stream_url(
    state: State<'_, AppState>,
    song_id: String,
) -> Result<String, String> {
    state.core.subsonic_stream_url(&song_id).map_err(err_str)
}

#[tauri::command]
pub fn subsonic_resolve_cover_url(
    state: State<'_, AppState>,
    cover_ref: String,
    size: Option<u32>,
) -> Result<String, String> {
    state
        .core
        .subsonic_resolve_cover_url(&cover_ref, size.unwrap_or(600))
        .map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_scrobble(
    state: State<'_, AppState>,
    song_id: String,
    time_ms: i64,
    submission: bool,
) -> Result<(), String> {
    state
        .core
        .subsonic_scrobble(&song_id, time_ms, submission)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn search_audiobooks(
    state: State<'_, AppState>,
    query: Option<String>,
    page: Option<usize>,
) -> Result<Vec<AudiobookItem>, String> {
    state
        .core
        .search_audiobooks(query.as_deref(), page.unwrap_or(1))
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn fetch_audiobook(
    state: State<'_, AppState>,
    id: String,
) -> Result<AudiobookPage, String> {
    state.core.fetch_audiobook(&id).await.map_err(err_str)
}

#[tauri::command]
pub fn audiobook_chapter_url(state: State<'_, AppState>, chapter_id: String) -> Option<String> {
    state.core.audiobook_chapter_url(&chapter_id)
}

#[tauri::command]
pub fn room_sign(private_key: Vec<u8>, tags: Vec<Vec<String>>, content: String, created_at: u64) -> Result<sonora_core::connect::NostrEvent, String> {
    sonora_core::together::sign_room_event(&private_key, tags, content, created_at)
}

#[tauri::command]
pub fn room_shared_secret(private_key: Vec<u8>, public_key: Vec<u8>) -> Result<Vec<u8>, String> {
    sonora_core::together::room_shared_secret(&private_key, &public_key)
}

#[tauri::command]
pub fn room_verify(event: sonora_core::connect::NostrEvent) -> bool {
    event.kind == 21420 && event.verify().is_ok()
}
