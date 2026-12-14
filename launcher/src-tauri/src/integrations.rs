use crate::state::{AppState, err_str, now_ms, save_taste_state, sync_proxy_settings};
use serde::{Deserialize, Serialize};
use sonora_db::{PlayEntry, PlaylistSummary, SpotifySyncLink};
use sonora_model::{
    AccountProfile, ChannelOption, DownloadedTrack, LyricsBundle, PhonePairingOffer, RadioStation,
    ReplayStats, SearchBundle, SkipSegment, SongBio, SpotifyMix, Track, format_duration_sec,
    parse_duration_ms,
};
use sonora_ytm::BrowsePage;
use sonora_ytm::crypto::extract_sapisid;
use sonora_ytm::reco::{
    GeneratedMix, ListenerTasteProfile, PlaySignal, SessionContext, TasteModelState, artist_key,
    blend_radios, build_daily_mixes, distinct_song_identities, sequence_up_next,
};
use sonora_ytm::social::LastFmTokenInit;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tokio::io::AsyncWriteExt;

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
    let k = option_env!("LASTFM_API_KEY").unwrap_or("").trim();
    let s = option_env!("LASTFM_API_SECRET").unwrap_or("").trim();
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
        let k = db.get_setting("lastfm_key").ok().flatten().unwrap_or_default();
        let s = db.get_setting("lastfm_secret").ok().flatten().unwrap_or_default();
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

    let resolved = match state.proxy.get_cached(&video_id) {
        Some(s) => s,
        None => {
            let cookie = state
                .db
                .lock()
                .ok()
                .and_then(|db| db.get_setting("ytm_cookie").ok().flatten());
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
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.get_setting("ytm_cookie").ok().flatten());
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
                            let _ = db.set_setting("ytm_cookie", &header);
                        }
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
        db.set_setting("ytm_cookie", "").map_err(err_str)?;
    }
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
                            let _ = db.set_setting("spotify_sp_dc", &val);
                        }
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
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.set_setting("spotify_sp_dc", "").map_err(err_str)?;
        let _ = db.set_setting("spotify_mixes_cache", "");
    }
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

    let (mut matched, newly_cached, unmatched_count) = state
        .ytm
        .match_spotify_tracks_concurrent(&sp.tracks, &cached, false)
        .await;
    fill_missing_track_durations(state, &mut matched).await;

    let cover_fallback = sp
        .cover_url
        .clone()
        .or_else(|| matched.first().and_then(|t| t.thumbnail_url.clone()));

    let versioned_rev = sp.revision_id.as_deref().map(|r| {
        if r.starts_with("v2:") {
            r.to_string()
        } else {
            format!("v2:{r}")
        }
    });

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
    };

    {
        let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let _ = db.put_spotify_track_matches(&newly_cached, now_ms());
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
    let sp_dc = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.get_setting("spotify_sp_dc")
            .map_err(err_str)?
            .unwrap_or_default()
    };
    if sp_dc.trim().is_empty() {
        return Err("Connect your Spotify account first.".into());
    }

    let entries = match state.ytm.fetch_spotify_library_index(&sp_dc).await {
        Ok(list) => list,
        Err(err) => {
            let links = {
                let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
                db.list_spotify_syncs().map_err(err_str)?
            };
            if links.is_empty() {
                return Err(format!(
                    "{err}. Paste any public Spotify playlist URL below to sync directly."
                ));
            }
            for link in links {
                if let Ok(sp) = state
                    .ytm
                    .fetch_spotify_playlist_smart(&link.source_url, Some(&sp_dc))
                    .await
                {
                    let _ = match_and_persist_spotify_playlist(
                        &state,
                        &sp,
                        &link.source_url,
                        link.auto_sync,
                    )
                    .await;
                }
            }
            let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
            return Ok((
                db.list_playlists().map_err(err_str)?,
                db.list_spotify_syncs().map_err(err_str)?,
            ));
        }
    };

    let existing_by_id: HashMap<String, SpotifySyncLink> = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.list_spotify_syncs()
            .unwrap_or_default()
            .into_iter()
            .map(|l| (l.id.clone(), l))
            .collect()
    };

    let mut keep_ids = HashSet::new();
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
            let v2_rev = if rev.starts_with("v2:") {
                rev.clone()
            } else {
                format!("v2:{rev}")
            };
            if prev.revision.as_deref() == Some(v2_rev.as_str()) && prev.track_count > 0 {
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
                    Some(v2_rev.as_str()),
                )
                .map_err(err_str)?;
                db.upsert_spotify_sync(&updated).map_err(err_str)?;
                continue;
            }
        }

        if let Ok(mut sp) = state
            .ytm
            .fetch_spotify_pathfinder_playlist(&sp_dc, &entry.id)
            .await
        {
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
            let _ = match_and_persist_spotify_playlist(&state, &sp, &source_url, true).await;
        }
    }

    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        if !keep_ids.is_empty() {
            let _ = db.prune_spotify_syncs(&keep_ids);
        }
        Ok((
            db.list_playlists().map_err(err_str)?,
            db.list_spotify_syncs().map_err(err_str)?,
        ))
    }
}

#[tauri::command]
pub async fn sync_due_spotify_playlists(
    state: State<'_, AppState>,
) -> Result<(Vec<PlaylistSummary>, Vec<SpotifySyncLink>), String> {
    let (sp_dc, links) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let dc = db
            .get_setting("spotify_sp_dc")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty());
        let l = db.list_spotify_syncs().map_err(err_str)?;
        (dc, l)
    };
    let cutoff = now_ms() - 6 * 60 * 60 * 1000;
    for link in links {
        if !link.auto_sync || link.last_synced_at_ms > cutoff {
            continue;
        }
        if let Some(ref dc) = sp_dc {
            if let Some(sp_id) = link.local_playlist_id.strip_prefix("sp-") {
                if let Ok(Some(rev)) = state.ytm.fetch_spotify_revision(dc, sp_id).await {
                    let v2_rev = if rev.starts_with("v2:") {
                        rev
                    } else {
                        format!("v2:{rev}")
                    };
                    if link.revision.as_deref() == Some(v2_rev.as_str()) && link.track_count > 0 {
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
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.get_setting("ytm_cookie").ok().flatten());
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
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.get_setting("ytm_cookie").ok().flatten());
    let cfg = state.config.read().await.clone();
    let stream = state
        .ytm
        .resolve_stream_with_quality(
            &track.id,
            cookie.as_deref(),
            cfg.endpoints.lossless_addon_url.as_deref(),
            cfg.audio_quality.eq_ignore_ascii_case("lossless"),
            cfg.endpoints.jiosaavn_direct_enabled,
            Some((&track.title, &track.artist)),
        )
        .await
        .map_err(err_str)?;

    tokio::fs::create_dir_all(&state.downloads_dir)
        .await
        .map_err(err_str)?;
    let ext = if stream.mime_type.contains("flac") {
        "flac"
    } else if stream.mime_type.contains("mp4") {
        "m4a"
    } else {
        "webm"
    };
    let safe_id: String = track
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let dest = state.downloads_dir.join(format!("{safe_id}.{ext}"));

    let mut dl_req = state
        .ytm
        .http_client()
        .get(&stream.url)
        .header("User-Agent", &stream.user_agent);
    if let Some(ref orig) = stream.origin {
        dl_req = dl_req.header("Origin", orig).header("Referer", format!("{orig}/"));
    }
    let mut resp = dl_req
        .send()
        .await
        .map_err(err_str)?
        .error_for_status()
        .map_err(err_str)?;

    let mut file = tokio::fs::File::create(&dest).await.map_err(err_str)?;
    let mut size_bytes = 0u64;
    while let Some(chunk) = resp.chunk().await.map_err(err_str)? {
        file.write_all(&chunk).await.map_err(err_str)?;
        size_bytes += chunk.len() as u64;
    }
    file.flush().await.map_err(err_str)?;

    let entry = DownloadedTrack {
        track: track.clone(),
        file_path: dest.to_string_lossy().to_string(),
        size_bytes,
        format_label: stream.source_label,
        downloaded_at_ms: now_ms(),
    };
    if let Ok(mut map) = state.proxy.downloads.lock() {
        map.insert(track.id.clone(), (dest, stream.mime_type));
    }
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.upsert_download(&entry).map_err(err_str)?;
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
) -> Result<ReplayStats, String> {
    let since_ms = if days <= 0 {
        0
    } else {
        now_ms().saturating_sub(days * 86_400_000)
    };
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.replay_stats(since_ms).map_err(err_str)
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
    let ytm_signed_in = db
        .get_setting("ytm_cookie")
        .map_err(err_str)?
        .is_some_and(|s| !s.trim().is_empty());
    let spotify_connected = db
        .get_setting("spotify_sp_dc")
        .map_err(err_str)?
        .is_some_and(|s| !s.trim().is_empty());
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
        spotify_connected,
        listenbrainz_user,
        lastfm_user,
        lastfm_has_keys: has_keys,
        discord_app_id_configured: has_discord,
    })
}

#[tauri::command]
pub async fn set_listenbrainz_token(
    state: State<'_, AppState>,
    token: String,
) -> Result<Option<String>, String> {
    let clean = token.trim();
    if clean.is_empty() {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.set_setting("listenbrainz_token", "").map_err(err_str)?;
        db.set_setting("listenbrainz_user", "").map_err(err_str)?;
        return Ok(None);
    }
    let user = state.ytm.listenbrainz_validate(clean).await.map_err(err_str)?;
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.set_setting("listenbrainz_token", clean).map_err(err_str)?;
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
    db.set_setting("lastfm_key", api_key.trim()).map_err(err_str)?;
    db.set_setting("lastfm_secret", secret.trim()).map_err(err_str)?;
    Ok(!api_key.trim().is_empty() && !secret.trim().is_empty())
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
    db.set_setting("lastfm_session", &sess.session_key).map_err(err_str)?;
    db.set_setting("lastfm_user", &sess.username).map_err(err_str)?;
    Ok(sess.username)
}

#[tauri::command]
pub async fn sign_out_lastfm(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.set_setting("lastfm_session", "").map_err(err_str)?;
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
        let lb = db
            .get_setting("listenbrainz_token")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty());
        let lfm = db
            .get_setting("lastfm_session")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty());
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
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.add_to_playlist(&playlist_id, &track).map_err(err_str)?;
    db.list_playlists().map_err(err_str)
}

#[tauri::command]
pub async fn remove_playlist_track(
    state: State<'_, AppState>,
    playlist_id: String,
    position: usize,
) -> Result<Vec<Track>, String> {
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.remove_from_playlist(&playlist_id, position).map_err(err_str)?;
    db.list_playlist_tracks(&playlist_id).map_err(err_str)
}

#[tauri::command]
pub async fn rename_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    name: String,
) -> Result<Vec<PlaylistSummary>, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.rename_playlist(&playlist_id, name.trim()).map_err(err_str)?;
    db.list_playlists().map_err(err_str)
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
    let cookie = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.get_setting("ytm_cookie")
            .map_err(err_str)?
            .unwrap_or_default()
    };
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
        let dc = db
            .get_setting("spotify_sp_dc")
            .map_err(err_str)?
            .unwrap_or_default();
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
        .and_then(|db| db.get_setting("ytm_cookie").ok().flatten())
        .filter(|s| !s.trim().is_empty())
}

/// Fills missing track durations from SQLite cache first, then fast bounded parallel `/player` lookups.
pub async fn fill_missing_track_durations(state: &AppState, tracks: &mut [Track]) {
    let missing_ids: Vec<String> = tracks
        .iter()
        .filter(|t| {
            t.duration_text.as_deref().is_none_or(|s| s.trim().is_empty())
                && !t.id.is_empty()
                && t.id.len() == 11
        })
        .map(|t| t.id.clone())
        .collect();
    if missing_ids.is_empty() {
        return;
    }

    let cached: HashMap<String, String> = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.cached_durations(&missing_ids).ok())
        .unwrap_or_default();

    let mut still_missing = Vec::new();
    for t in tracks.iter_mut() {
        if t.duration_text.as_deref().is_some_and(|s| !s.trim().is_empty()) {
            if t.duration_ms.is_none() {
                t.duration_ms = t.duration_text.as_deref().and_then(parse_duration_ms);
            }
            continue;
        }
        if let Some(len) = cached.get(&t.id) {
            t.duration_text = Some(len.clone());
            t.duration_ms = parse_duration_ms(len);
        } else if t.id.len() == 11 && !still_missing.contains(&t.id) {
            still_missing.push(t.id.clone());
        }
    }

    if still_missing.is_empty() {
        return;
    }

    let fetched = state.ytm.hydrate_durations_batch(&still_missing, 15).await;
    if fetched.is_empty() {
        return;
    }
    if let Ok(db) = state.db.lock() {
        for (id, sec) in &fetched {
            let txt = format_duration_sec(*sec);
            let _ = db.fill_track_duration(id, &txt);
        }
    }
    for t in tracks.iter_mut() {
        if t.duration_text.as_deref().is_none_or(|s| s.trim().is_empty()) {
            if let Some(&sec) = fetched.get(&t.id) {
                t.duration_text = Some(format_duration_sec(sec));
                t.duration_ms = Some((sec as u64) * 1000);
            }
        }
    }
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
    let ytm = state.ytm.clone();
    tauri::async_runtime::spawn(async move {
        let _ = ytm.report_ytm_playback(&video_id, &cookie, watched_sec).await;
    });
    Ok(())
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

#[derive(Debug, Serialize)]
pub struct HomeRecommendationsBundle {
    pub daily_mixes: Vec<GeneratedMix>,
    pub taste_picks: Vec<Track>,
}

fn build_profile_snapshot(
    state: &AppState,
    history_entries: &[PlayEntry],
    liked_tracks: &[Track],
    liked_ids: &HashSet<String>,
) -> (ListenerTasteProfile, SessionContext, TasteModelState) {
    let signals: Vec<PlaySignal<'_>> = history_entries
        .iter()
        .map(|p| PlaySignal {
            track: &p.track,
            played_at_ms: p.played_at_ms,
            heard_ms: p.heard_ms,
        })
        .collect();
    let profile = ListenerTasteProfile::build(&signals, liked_tracks, liked_ids, now_ms());
    let sess = state
        .taste_session
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_default();
    let model = state
        .taste_state
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_default();
    (profile, sess, model)
}

pub(crate) async fn recommend_up_next_internal(
    state: &AppState,
    seed: &Track,
    queue_context: &[Track],
) -> Result<Vec<Track>, String> {
    let (cookie, sp_dc, history_entries, liked_tracks, liked_ids) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        (
            db.get_setting("ytm_cookie").ok().flatten(),
            db.get_setting("spotify_sp_dc")
                .ok()
                .flatten()
                .filter(|s| !s.trim().is_empty()),
            db.list_play_history(600).unwrap_or_default(),
            db.list_liked().unwrap_or_default(),
            db.liked_ids().unwrap_or_default(),
        )
    };
    let (profile, session, model_state) =
        build_profile_snapshot(state, &history_entries, &liked_tracks, &liked_ids);

    // Choose up to 3 diverse seeds (primary seed + recent distinct non-skipped artists from queue)
    let mut seeds = vec![seed.clone()];
    let mut used_artists = HashSet::from([artist_key(&seed.artist)]);
    for q in queue_context.iter().rev().take(12) {
        if seeds.len() >= 3 {
            break;
        }
        if session.skipped_ids.contains(&q.id) || q.id == seed.id {
            continue;
        }
        let ak = artist_key(&q.artist);
        if !ak.is_empty() && used_artists.insert(ak) {
            seeds.push(q.clone());
        }
    }

    // Fetch YTM radios in parallel + Spotify radio picks for the primary seed
    let dur_ms = seed
        .duration_ms
        .or_else(|| seed.duration_text.as_deref().and_then(parse_duration_ms))
        .unwrap_or(0);
    let sp_fut = state.ytm.spotify_song_radio(
        &seed.title,
        &seed.artist,
        seed.album_name.as_deref(),
        dur_ms,
        sp_dc.as_deref(),
    );
    let primary_fut = state.ytm.next_up(&seeds[0].id, None, cookie.as_deref());
    let extra1_fut = async {
        if seeds.len() > 1 {
            state.ytm.next_up(&seeds[1].id, None, cookie.as_deref()).await.ok()
        } else {
            None
        }
    };
    let extra2_fut = async {
        if seeds.len() > 2 {
            state.ytm.next_up(&seeds[2].id, None, cookie.as_deref()).await.ok()
        } else {
            None
        }
    };

    let (primary_res, sp_picks, extra1, extra2) =
        tokio::join!(primary_fut, sp_fut, extra1_fut, extra2_fut);

    let mut radios: Vec<Vec<Track>> = Vec::new();
    if let Ok(primary) = primary_res {
        radios.push(primary);
    }

    if !sp_picks.is_empty() {
        let top_sp: Vec<_> = sp_picks.into_iter().take(10).collect();
        let uris: Vec<String> = top_sp.iter().map(|i| i.uri.clone()).collect();
        let sp_cache = state
            .db
            .lock()
            .ok()
            .and_then(|db| db.get_spotify_track_matches(&uris).ok())
            .unwrap_or_default();
        let (matched_sp, newly_cached, _) = state
            .ytm
            .match_spotify_tracks_concurrent(&top_sp, &sp_cache, dur_ms > 0)
            .await;
        if !newly_cached.is_empty() {
            if let Ok(mut db) = state.db.lock() {
                let _ = db.put_spotify_track_matches(&newly_cached, now_ms());
            }
        }
        if !matched_sp.is_empty() {
            radios.push(matched_sp);
        }
    }

    if let Some(e1) = extra1 {
        radios.push(e1);
    }
    if let Some(e2) = extra2 {
        radios.push(e2);
    }

    let blended = blend_radios(radios, queue_context);
    let mut before: Vec<Track> = queue_context.to_vec();
    if !before.iter().any(|t| t.id == seed.id) {
        before.push(seed.clone());
    }
    let mut ordered = sequence_up_next(blended, &before, &profile, &session, &model_state);
    fill_missing_track_durations(state, &mut ordered).await;
    Ok(ordered)
}

#[tauri::command]
pub async fn fetch_recommended_up_next(
    state: State<'_, AppState>,
    seed: Track,
    queue_context: Vec<Track>,
) -> Result<Vec<Track>, String> {
    recommend_up_next_internal(&state, &seed, &queue_context).await
}

#[tauri::command]
pub async fn record_listen_outcome(
    state: State<'_, AppState>,
    track: Track,
    heard_ms: i64,
    length_ms: Option<i64>,
    from_autoplay: bool,
    upcoming_autoplay: Vec<Track>,
) -> Result<Option<Vec<Track>>, String> {
    if heard_ms < 1_000 {
        return Ok(None);
    }
    let dur = length_ms
        .filter(|&d| d > 0)
        .or_else(|| {
            track
                .duration_ms
                .or_else(|| track.duration_text.as_deref().and_then(parse_duration_ms))
                .map(|d| d as i64)
        });
    let skipped = heard_ms < 30_000;
    let played_through = match dur {
        Some(len) if len > 0 => heard_ms >= (len * 6 / 10).min(120_000),
        _ => !skipped && heard_ms >= 60_000,
    };

    let (history_entries, liked_tracks, liked_ids) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let _ = db.update_latest_play_heard(&track.id, heard_ms);
        (
            db.list_play_history(600).unwrap_or_default(),
            db.list_liked().unwrap_or_default(),
            db.liked_ids().unwrap_or_default(),
        )
    };

    let signals: Vec<PlaySignal<'_>> = history_entries
        .iter()
        .map(|p| PlaySignal {
            track: &p.track,
            played_at_ms: p.played_at_ms,
            heard_ms: p.heard_ms,
        })
        .collect();
    let profile = ListenerTasteProfile::build(&signals, &liked_tracks, &liked_ids, now_ms());
    let familiar = profile.knows_artist(&track.artist);

    {
        if let Ok(mut sess) = state.taste_session.lock() {
            let ak = artist_key(&track.artist);
            if skipped {
                sess.skipped_ids.insert(track.id.clone());
                if !ak.is_empty() {
                    *sess.skipped_artists.entry(ak).or_insert(0) += 1;
                }
            } else if played_through && !ak.is_empty() {
                sess.played_through_artists.insert(ak);
            }
        }
    }

    if skipped || played_through {
        let sess_snap = state
            .taste_session
            .lock()
            .ok()
            .map(|s| s.clone())
            .unwrap_or_default();
        if let Ok(mut model) = state.taste_state.lock() {
            let step = if from_autoplay { 1.0 } else { 0.4 };
            profile.learn(&mut model, &track, played_through, &sess_snap, 0.5, step);
            if from_autoplay {
                model.observe_habit(familiar, played_through);
            }
            if let Ok(db) = state.db.lock() {
                save_taste_state(&db, &model);
            }
        }
    }

    if skipped && upcoming_autoplay.len() >= 2 {
        let sess_snap = state
            .taste_session
            .lock()
            .ok()
            .map(|s| s.clone())
            .unwrap_or_default();
        let model_snap = state
            .taste_state
            .lock()
            .ok()
            .map(|m| m.clone())
            .unwrap_or_default();
        let ordered =
            sequence_up_next(upcoming_autoplay, &[track], &profile, &sess_snap, &model_snap);
        return Ok(Some(ordered));
    }

    Ok(None)
}

#[tauri::command]
pub async fn fetch_home_recommendations(
    state: State<'_, AppState>,
) -> Result<HomeRecommendationsBundle, String> {
    let (cookie, history_entries, liked_tracks, liked_ids) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        (
            db.get_setting("ytm_cookie").ok().flatten(),
            db.list_play_history(800).unwrap_or_default(),
            db.list_liked().unwrap_or_default(),
            db.liked_ids().unwrap_or_default(),
        )
    };
    let cfg = state.config.read().await.clone();

    let signals: Vec<PlaySignal<'_>> = history_entries
        .iter()
        .map(|p| PlaySignal {
            track: &p.track,
            played_at_ms: p.played_at_ms,
            heard_ms: p.heard_ms,
        })
        .collect();
    let daily_mixes = build_daily_mixes(&signals, now_ms());
    let (profile, session, model_state) =
        build_profile_snapshot(&state, &history_entries, &liked_tracks, &liked_ids);

    // Pick top history seed tracks or onboarding taste artists/genres to generate fresh recommendations
    let mut seed_tracks: Vec<Track> = Vec::new();
    let mut seed_artists = HashSet::new();
    for mix in daily_mixes.iter().take(2) {
        if let Some(t) = mix.tracks.first() {
            let ak = artist_key(&t.artist);
            if seed_artists.insert(ak) {
                seed_tracks.push(t.clone());
            }
        }
    }
    for p in history_entries.iter().take(25) {
        if seed_tracks.len() >= 3 {
            break;
        }
        if p.heard_ms.is_some_and(|h| h > 0 && h < 30_000) {
            continue;
        }
        let ak = artist_key(&p.track.artist);
        if !ak.is_empty() && seed_artists.insert(ak) {
            seed_tracks.push(p.track.clone());
        }
    }
    for t in &liked_tracks {
        if seed_tracks.len() >= 3 {
            break;
        }
        let ak = artist_key(&t.artist);
        if !ak.is_empty() && seed_artists.insert(ak) {
            seed_tracks.push(t.clone());
        }
    }

    let mut radios = Vec::new();
    if !seed_tracks.is_empty() {
        let mut set = tokio::task::JoinSet::new();
        for st in seed_tracks.iter().take(3).cloned() {
            let ytm = state.ytm.clone();
            let ck = cookie.clone();
            set.spawn(async move { ytm.next_up(&st.id, None, ck.as_deref()).await.ok() });
        }
        while let Some(res) = set.join_next().await {
            if let Ok(Some(list)) = res {
                radios.push(list);
            }
        }
    }

    // Supplement with onboarding taste seeds so cold-start & explicit taste always contribute
    let taste_queries: Vec<String> = cfg
        .taste_artists
        .iter()
        .take(2)
        .chain(cfg.taste_genres.iter().take(1))
        .cloned()
        .collect();
    if !taste_queries.is_empty() {
        let mut set = tokio::task::JoinSet::new();
        for q in taste_queries {
            let ytm = state.ytm.clone();
            let ck = cookie.clone();
            set.spawn(async move { ytm.search_songs(&q, ck.as_deref()).await.ok() });
        }
        while let Some(res) = set.join_next().await {
            if let Ok(Some(list)) = res {
                radios.push(list.into_iter().take(8).collect());
            }
        }
    }

    let known_recent: Vec<Track> = history_entries
        .iter()
        .take(8)
        .map(|p| p.track.clone())
        .collect();
    let blended = blend_radios(radios, &known_recent);
    let mut ranked = sequence_up_next(blended, &[], &profile, &session, &model_state);
    // Deprioritize tracks played in the last 3 hours unless list gets too short
    let recent_ids: HashSet<String> = history_entries
        .iter()
        .take_while(|p| now_ms() - p.played_at_ms < 3 * 60 * 60 * 1000)
        .map(|p| p.track.id.clone())
        .collect();
    let fresh_only: Vec<Track> = ranked
        .iter()
        .filter(|t| !recent_ids.contains(&t.id))
        .cloned()
        .collect();
    if fresh_only.len() >= 6 {
        ranked = fresh_only;
    }
    ranked.truncate(15);
    ranked = distinct_song_identities(ranked, &[]);
    fill_missing_track_durations(&state, &mut ranked).await;

    Ok(HomeRecommendationsBundle {
        daily_mixes,
        taste_picks: ranked,
    })
}

#[allow(dead_code)]
pub type _UnusedRecent = Vec<PlayEntry>;
