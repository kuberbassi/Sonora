use super::fill_missing_track_durations;
use crate::state::{AppState, err_str, now_ms};
use sonora_db::{PlaylistSummary, SpotifySyncLink};
use sonora_model::Track;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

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
    let _sync_guard = state
        .spotify_sync_lock
        .try_lock()
        .map_err(|_| "Wait for the current Spotify sync to finish".to_string())?;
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
    let unmatched_tracks = unmatched_indices
        .iter()
        .filter_map(|index| sp.tracks.get(*index))
        .map(|track| format!("{} - {}", track.title, track.artist))
        .collect();

    let cover_fallback = sp
        .cover_url
        .clone()
        .or_else(|| matched.first().and_then(|t| t.thumbnail_url.clone()));

    let versioned_rev = sp
        .revision_id
        .as_deref()
        .map(|r| {
            if unmatched_count > 0 {
                return "incomplete".to_string();
            }
            if r.starts_with("v4:") {
                r.to_string()
            } else {
                format!("v4:{r}")
            }
        })
        .or_else(|| (unmatched_count > 0).then(|| "incomplete".to_string()));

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
        let previous_count = db
            .list_playlist_tracks(&local_playlist_id)
            .map_err(err_str)?
            .len();
        if unmatched_count > 0 && matched.len() < previous_count && source_count >= previous_count {
            return Err(format!(
                "Only {} of {} Spotify songs matched this time. The existing {} song playlist was kept. Sync again to retry.",
                matched.len(),
                source_count,
                previous_count
            ));
        }
        db.create_playlist(&local_playlist_id, &sp.title)
            .map_err(err_str)?;
        db.rename_playlist(&local_playlist_id, &sp.title)
            .map_err(err_str)?;
        db.replace_playlist_tracks(&local_playlist_id, &matched)
            .map_err(err_str)?;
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
    let _sync_guard = state
        .spotify_sync_lock
        .try_lock()
        .map_err(|_| "Spotify sync is already running".to_string())?;
    let sp_dc = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        crate::secrets::get_secret(&db, "spotify_sp_dc").unwrap_or_default()
    };
    if sp_dc.trim().is_empty() {
        return Err("Connect your Spotify account first.".into());
    }

    let entries = state
        .ytm
        .fetch_spotify_library_index(&sp_dc)
        .await
        .map_err(err_str)?;

    let (existing_by_id, local_counts): (HashMap<String, SpotifySyncLink>, HashMap<String, usize>) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let links = db
            .list_spotify_syncs()
            .map_err(err_str)?
            .into_iter()
            .map(|link| (link.id.clone(), link))
            .collect();
        let counts = db
            .list_playlists()
            .map_err(err_str)?
            .into_iter()
            .map(|playlist| (playlist.id, playlist.track_count))
            .collect();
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

        // Revision unchanged: update metadata only without re-searching tracks.
        if let (Some(prev), Some(rev)) = (existing, remote_rev.as_ref()) {
            let v4_rev = if rev.starts_with("v4:") {
                rev.clone()
            } else {
                format!("v4:{rev}")
            };
            if prev.revision.as_deref() == Some(v4_rev.as_str())
                && prev.track_count > 0
                && prev.unmatched_tracks.is_empty()
                && local_counts.get(&prev.local_playlist_id).copied()
                    == usize::try_from(prev.track_count).ok()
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
                if let Err(error) =
                    match_and_persist_spotify_playlist(&state, &sp, &source_url, true).await
                {
                    failures.push(format!("{}: {error}", sp.title));
                }
            }
            Err(error) => failures.push(format!("{}: {error}", entry.title)),
        }
    }

    for link in existing_by_id.values().filter(|link| !keep_ids.contains(&link.id)) {
        match state
            .ytm
            .fetch_spotify_playlist_smart(&link.source_url, Some(&sp_dc))
            .await
        {
            Ok(mut playlist) => {
                playlist.folder_name = link.folder_name.clone();
                if let Err(error) = match_and_persist_spotify_playlist(
                    &state,
                    &playlist,
                    &link.source_url,
                    link.auto_sync,
                )
                .await
                {
                    failures.push(format!("{}: {error}", link.title));
                }
            }
            Err(error) => failures.push(format!("{}: {error}", link.title)),
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "Spotify sync completed with {} incomplete playlists. {}",
            failures.len(),
            failures[0]
        ));
    }
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    Ok((
        db.list_playlists().map_err(err_str)?,
        db.list_spotify_syncs().map_err(err_str)?,
    ))
}

#[tauri::command]
pub async fn sync_due_spotify_playlists(
    state: State<'_, AppState>,
) -> Result<(Vec<PlaylistSummary>, Vec<SpotifySyncLink>), String> {
    let _sync_guard = match state.spotify_sync_lock.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
            return Ok((
                db.list_playlists().map_err(err_str)?,
                db.list_spotify_syncs().map_err(err_str)?,
            ));
        }
    };
    let (sp_dc, links, local_counts) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let dc = crate::secrets::get_secret(&db, "spotify_sp_dc");
        let l = db.list_spotify_syncs().map_err(err_str)?;
        let counts: HashMap<_, _> = db
            .list_playlists()
            .map_err(err_str)?
            .into_iter()
            .map(|p| (p.id, p.track_count))
            .collect();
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
                        && local_counts.get(&link.local_playlist_id).copied()
                            == usize::try_from(link.track_count).ok()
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
