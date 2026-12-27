use super::*;

impl SonoraCore {
    pub fn get_sync_status(&self) -> CoreResult<crate::sync::SyncStatus> {
        let row = self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .load_sync_state()?;
        let Some(row) = row else {
            return Ok(crate::sync::SyncStatus::default());
        };
        let doc: crate::sync::SyncDocument =
            serde_json::from_str(&row.doc_json).unwrap_or_default();
        let conflict_count = doc.records.iter().filter(|r| r.versions.len() > 1).count();
        Ok(crate::sync::SyncStatus {
            linked: true,
            device_id: Some(row.device_id),
            counter: row.counter,
            last_sync_ms: row.last_sync_ms,
            record_count: doc.records.len(),
            conflict_count,
        })
    }

    fn record_if_changed(
        doc: &mut crate::sync::SyncDocument,
        device_id: &str,
        counter: &mut u64,
        collection: &str,
        key: &str,
        new_value: crate::sync::SyncValue,
    ) {
        let unchanged = doc
            .records
            .iter()
            .find(|r| r.collection == collection && r.key == key)
            .and_then(crate::sync::resolve_winning_value)
            .is_some_and(|existing| existing == &new_value);
        if !unchanged {
            crate::sync::record_local_change(doc, device_id, counter, collection, key, new_value);
        }
    }

    pub async fn sync_library_and_settings(
        &self,
        secret: &str,
        device_id: &str,
    ) -> CoreResult<crate::sync::SyncReport> {
        let mail = crate::sync::SyncMail::from_encoded_secret(secret)
            .map_err(|e| CoreError::InvalidInput(e.to_string()))?;
        let cfg = self.config.read().await.clone();

        let (mut doc, counter, was_empty) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            let row = db.load_sync_state()?;
            let (mut doc, mut counter) = match row {
                Some(r) => (
                    serde_json::from_str::<crate::sync::SyncDocument>(&r.doc_json)
                        .unwrap_or_default(),
                    r.counter,
                ),
                None => (crate::sync::SyncDocument::default(), 0u64),
            };
            let was_empty = doc.records.is_empty();

            // 1. Export liked tracks with their real liked_at_ms timestamps
            let liked = db.list_liked_with_timestamps().unwrap_or_default();
            let liked_keys: HashSet<String> = liked.iter().map(|(t, _)| t.id.clone()).collect();
            for (t, liked_at_ms) in &liked {
                if let Ok(mut val) = serde_json::to_value(t) {
                    if let Some(obj) = val.as_object_mut() {
                        obj.insert("liked_at_ms".to_string(), serde_json::json!(*liked_at_ms));
                    }
                    Self::record_if_changed(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "likes",
                        &t.id,
                        crate::sync::SyncValue::Present(val),
                    );
                }
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "likes"
                            && !liked_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "likes",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 2a. Export playlist folders (with tombstones on local deletion after first sync)
            let folders = db.list_playlist_folders().unwrap_or_default();
            let folder_keys: HashSet<String> = folders.iter().map(|f| f.id.clone()).collect();
            for fld in &folders {
                if let Ok(val) = serde_json::to_value(fld) {
                    Self::record_if_changed(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "playlist_folders",
                        &fld.id,
                        crate::sync::SyncValue::Present(val),
                    );
                }
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "playlist_folders"
                            && !folder_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "playlist_folders",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 2b. Export local playlists with full Spotify-style metadata (skip Spotify-linked mirrors)
            let playlists = db.list_playlists().unwrap_or_default();
            let playlist_keys: HashSet<String> = playlists
                .iter()
                .filter(|p| p.source.is_none())
                .map(|p| p.id.clone())
                .collect();
            for pl in playlists.iter().filter(|p| p.source.is_none()) {
                let tracks = db.list_playlist_tracks(&pl.id).unwrap_or_default();
                let val = serde_json::json!({
                    "id": pl.id,
                    "name": pl.name,
                    "position": pl.position,
                    "description": pl.description,
                    "cover_url": pl.cover_url,
                    "folder_id": pl.folder_id,
                    "pinned": pl.pinned,
                    "pin_position": pl.pin_position,
                    "tracks": tracks,
                });
                Self::record_if_changed(
                    &mut doc,
                    device_id,
                    &mut counter,
                    "playlists",
                    &pl.id,
                    crate::sync::SyncValue::Present(val),
                );
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "playlists"
                            && !playlist_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "playlists",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 3. Export followed artists (with tombstones on unfollow after first sync)
            let followed = db.list_followed_artists().unwrap_or_default();
            let followed_keys: HashSet<String> =
                followed.iter().map(|a| a.browse_id.clone()).collect();
            for artist in &followed {
                if let Ok(val) = serde_json::to_value(artist) {
                    Self::record_if_changed(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "followed",
                        &artist.browse_id,
                        crate::sync::SyncValue::Present(val),
                    );
                }
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "followed"
                            && !followed_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "followed",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 4. Export allowlisted non-device-specific settings only
            if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(&cfg) {
                for (k, v) in map {
                    if crate::sync::is_syncable_setting(&k) {
                        Self::record_if_changed(
                            &mut doc,
                            device_id,
                            &mut counter,
                            "settings",
                            &k,
                            crate::sync::SyncValue::Present(v),
                        );
                    }
                }
            }

            (doc, counter, was_empty)
        };

        let _ = was_empty;
        let chunks = crate::sync::chunk_document(&doc, crate::sync::SYNC_MAX_CHUNK_BYTES);
        let created_at = (now_ms() / 1000).max(0) as u64;
        let mut outgoing = Vec::with_capacity(chunks.len());
        for (idx, chunk) in chunks.iter().enumerate() {
            if let Ok(ev) = mail.seal_chunk(device_id, idx as u32, chunk, created_at) {
                outgoing.push(ev);
            }
        }

        let mut received_chunks = 0usize;
        let mut pushed_events = 0usize;
        let mut relays_reachable = 0usize;
        for &relay in crate::connect_session::DEFAULT_CONTROL_RELAYS {
            if let Ok((remote_docs, accepted)) =
                crate::sync::exchange_sync_chunks(relay, &mail, &outgoing).await
            {
                relays_reachable += 1;
                pushed_events = pushed_events.max(accepted.len());
                received_chunks += remote_docs.len();
                for remote in remote_docs {
                    if let Ok(merged) = crate::sync::merge_documents(&doc, &remote) {
                        doc = merged;
                    }
                }
            }
        }
        if relays_reachable == 0 {
            return Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "No sync relays reachable; local changes preserved",
            )));
        }

        // Apply winning remote records conservatively into SQLite/config.
        let mut config_changed = false;
        let mut next_cfg = cfg.clone();
        {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            // First pass: ensure playlist_folders exist before assigning playlists to folders
            for rec in &doc.records {
                if rec.collection != "playlist_folders" {
                    continue;
                }
                if let Some(crate::sync::SyncValue::Present(v)) =
                    crate::sync::resolve_winning_value(rec)
                {
                    if let Ok(fld) = serde_json::from_value::<PlaylistFolder>(v.clone()) {
                        let _ = db.create_playlist_folder(
                            &fld.id,
                            &fld.name,
                            fld.parent_id.as_deref(),
                            fld.created_at_ms,
                        );
                        let _ = db.rename_playlist_folder(&fld.id, &fld.name);
                    }
                }
            }
            for rec in &doc.records {
                let Some(val) = crate::sync::resolve_winning_value(rec) else {
                    continue;
                };
                match (rec.collection.as_str(), val) {
                    ("likes", crate::sync::SyncValue::Present(v)) => {
                        if let Ok(track) = serde_json::from_value::<Track>(v.clone()) {
                            let remote_at = v
                                .get("liked_at_ms")
                                .and_then(serde_json::Value::as_i64)
                                .filter(|&ts| ts > 0);
                            if let Some(ts) = remote_at {
                                // Only insert if missing so local newest-liked chronological order is NEVER scrambled!
                                let _ = db.ensure_liked(&track, ts);
                            } else {
                                let _ = db.ensure_liked(&track, now_ms());
                            }
                        }
                    }
                    ("likes", crate::sync::SyncValue::Deleted) => {
                        if let Ok(Some(t)) = db.list_liked().map(|ls| {
                            ls.into_iter().find(|item| item.id == rec.key)
                        }) {
                            let _ = db.set_liked(&t, false, now_ms());
                        }
                    }
                    ("playlists", crate::sync::SyncValue::Present(v)) => {
                        if let (Some(id), Some(name)) = (
                            v.get("id").and_then(serde_json::Value::as_str),
                            v.get("name").and_then(serde_json::Value::as_str),
                        ) {
                            let existing = db.list_playlists().ok().and_then(|list| {
                                list.into_iter().find(|p| p.id == id)
                            });
                            if existing.is_none() {
                                let _ = db.create_playlist(id, name);
                            }
                            let desc = v.get("description").and_then(serde_json::Value::as_str);
                            let cover = v.get("cover_url").and_then(serde_json::Value::as_str);
                            let meta_changed = existing.as_ref().is_none_or(|p| {
                                p.name != name
                                    || (desc.is_some() && p.description.as_deref() != desc)
                                    || (cover.is_some() && p.cover_url.as_deref() != cover)
                            });
                            if meta_changed {
                                let _ = db.update_playlist_details(id, Some(name), desc, cover, now_ms());
                            }
                            if let Some(folder_val) = v.get("folder_id") {
                                let target_folder = folder_val.as_str();
                                if existing.as_ref().is_none_or(|p| p.folder_id.as_deref() != target_folder) {
                                    let _ = db.move_playlist_to_folder(
                                        id,
                                        target_folder,
                                        now_ms(),
                                    );
                                }
                            }
                            if let Some(pinned) = v.get("pinned").and_then(serde_json::Value::as_bool) {
                                if existing.as_ref().is_none_or(|p| p.pinned != pinned) {
                                    let _ = db.set_playlist_pinned(id, pinned, now_ms());
                                }
                            }
                            if let Some(tracks_val) = v.get("tracks") {
                                if let Ok(tracks) =
                                    serde_json::from_value::<Vec<Track>>(tracks_val.clone())
                                {
                                    if !tracks.is_empty() {
                                        let _ = db.replace_playlist_tracks(id, &tracks);
                                    }
                                }
                            }
                        }
                    }
                    ("playlists", crate::sync::SyncValue::Deleted) => {
                        let _ = db.delete_playlist(&rec.key);
                    }
                    ("playlist_folders", crate::sync::SyncValue::Deleted) => {
                        let _ = db.delete_playlist_folder(&rec.key);
                    }
                    ("followed", crate::sync::SyncValue::Present(v)) => {
                        if let Ok(artist) = serde_json::from_value::<FollowedArtist>(v.clone()) {
                            let _ = db.upsert_followed_artist(&artist);
                        }
                    }
                    ("followed", crate::sync::SyncValue::Deleted) => {
                        let _ = db.remove_followed_artist(&rec.key);
                    }
                    ("settings", crate::sync::SyncValue::Present(v)) => {
                        if crate::sync::is_syncable_setting(&rec.key) {
                            if let Ok(serde_json::Value::Object(mut obj)) =
                                serde_json::to_value(&next_cfg)
                            {
                                if obj.get(&rec.key) != Some(v) {
                                    obj.insert(rec.key.clone(), v.clone());
                                    if let Ok(updated) = serde_json::from_value::<AppConfig>(
                                        serde_json::Value::Object(obj),
                                    ) {
                                        next_cfg = updated;
                                        config_changed = true;
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            let last_sync_ms = now_ms();
            let doc_json = serde_json::to_string(&doc).unwrap_or_default();
            let _ = db.save_sync_state(&sonora_db::SyncStateRow {
                device_id: device_id.to_string(),
                counter,
                doc_json,
                last_sync_ms,
                acked_fingerprints: String::new(),
            });
        }

        if config_changed {
            let _ = self.save_config(next_cfg).await;
        }

        let conflicts = doc.records.iter().filter(|r| r.versions.len() > 1).count();
        Ok(crate::sync::SyncReport {
            pushed_events,
            received_chunks,
            merged_records: doc.records.len(),
            conflicts,
            last_sync_ms: now_ms(),
        })
    }

    /// Builds a complete BackupDocument v2 including liked timestamps, folders,
    /// full playlist metadata and ordering, followed artists, multi-year play history
    /// (for exact Wrapped/Replay restoration), Spotify sync mappings, and allowlisted settings.
    pub async fn export_backup_document(&self) -> CoreResult<crate::backup::BackupDocument> {
        let cfg = self.config.read().await.clone();
        let raw_cfg = serde_json::to_value(&cfg).unwrap_or(serde_json::Value::Null);
        let settings = crate::backup::sanitize_backup_settings(&raw_cfg);

        let (liked, liked_timestamps, folders, playlists, followed_artists, play_history, spotify_syncs) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            let liked_with_ts = db.list_liked_with_timestamps()?;
            let mut liked = Vec::with_capacity(liked_with_ts.len());
            let mut liked_timestamps = std::collections::BTreeMap::new();
            for (track, ts) in liked_with_ts {
                liked_timestamps.insert(track.id.clone(), ts);
                liked.push(track);
            }
            let folders = db.list_playlist_folders()?;
            let summaries = db.list_playlists()?;
            let mut playlists = Vec::with_capacity(summaries.len());
            for pl in summaries {
                let tracks = db.list_playlist_tracks(&pl.id)?;
                playlists.push(crate::backup::BackupPlaylist {
                    id: pl.id,
                    name: pl.name,
                    position: pl.position,
                    description: pl.description,
                    cover_url: pl.cover_url,
                    folder_id: pl.folder_id,
                    folder_name: pl.folder_name,
                    source: pl.source,
                    owner_name: pl.owner_name,
                    spotify_revision: pl.spotify_revision,
                    pinned: pl.pinned,
                    pin_position: pl.pin_position,
                    updated_at_ms: pl.updated_at_ms,
                    tracks,
                });
            }
            let followed_artists = db.list_followed_artists()?;
            let play_history = db.list_all_play_history()?;
            let spotify_syncs = db.list_spotify_syncs()?;
            (liked, liked_timestamps, folders, playlists, followed_artists, play_history, spotify_syncs)
        };

        Ok(crate::backup::BackupDocument {
            format: crate::backup::BACKUP_FORMAT_MARKER.into(),
            schema_version: crate::backup::BACKUP_SCHEMA_VERSION,
            exported_at_ms: now_ms(),
            liked,
            liked_timestamps,
            folders,
            playlists,
            followed_artists,
            play_history,
            spotify_syncs,
            settings,
            checksum_sha256: None,
        })
    }

    pub async fn export_backup_json(&self) -> CoreResult<String> {
        let doc = self.export_backup_document().await?;
        crate::backup::serialize_backup(&doc).map_err(CoreError::InvalidInput)
    }

    /// Validates an incoming backup JSON file and compares counts and Wrapped minutes
    /// against the current database without mutating anything.
    pub fn preview_backup_import(
        &self,
        raw_json: &str,
    ) -> CoreResult<crate::backup::BackupPreviewReport> {
        let doc = crate::backup::parse_and_validate_backup(raw_json)
            .map_err(CoreError::InvalidInput)?;
        let incoming = crate::backup::validate_backup_document(&doc)
            .map_err(CoreError::InvalidInput)?;
        let incoming_wrapped_minutes = crate::backup::estimate_wrapped_minutes(&doc.play_history);

        let (
            current_liked_count,
            current_folder_count,
            current_playlist_count,
            current_followed_count,
            current_play_history_count,
            current_spotify_sync_count,
            current_wrapped_minutes,
        ) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            let liked = db.liked_ids()?.len();
            let folders = db.list_playlist_folders()?.len();
            let playlists = db.list_playlists()?.len();
            let followed = db.list_followed_artists()?.len();
            let history = db.list_all_play_history()?;
            let syncs = db.list_spotify_syncs()?.len();
            let mins = crate::backup::estimate_wrapped_minutes(&history);
            (liked, folders, playlists, followed, history.len(), syncs, mins)
        };

        Ok(crate::backup::BackupPreviewReport {
            incoming,
            current_liked_count,
            current_folder_count,
            current_playlist_count,
            current_followed_count,
            current_play_history_count,
            current_spotify_sync_count,
            current_wrapped_minutes,
            incoming_wrapped_minutes,
        })
    }

    /// Validates, snapshots the current SQLite DB (after integrity check), and restores
    /// a backup atomically in either merge or replace mode.
    pub async fn restore_backup_json(
        &self,
        raw_json: &str,
        replace_existing: bool,
    ) -> CoreResult<crate::backup::BackupRestoreReport> {
        let doc = crate::backup::parse_and_validate_backup(raw_json)
            .map_err(CoreError::InvalidInput)?;
        let summary = crate::backup::validate_backup_document(&doc)
            .map_err(CoreError::InvalidInput)?;

        let liked_rows: Vec<(Track, i64)> = doc
            .liked
            .iter()
            .enumerate()
            .map(|(idx, track)| {
                let fallback = doc.exported_at_ms.saturating_sub(idx as i64);
                let ts = doc.liked_timestamps.get(&track.id).copied().unwrap_or(fallback);
                (track.clone(), ts)
            })
            .collect();

        let all_positions_zero = doc.playlists.iter().all(|p| p.position == 0);
        let playlist_rows: Vec<sonora_db::RestorePlaylistRecord> = doc
            .playlists
            .iter()
            .enumerate()
            .map(|(idx, pl)| sonora_db::RestorePlaylistRecord {
                id: pl.id.clone(),
                name: pl.name.clone(),
                position: if all_positions_zero { idx as i64 } else { pl.position },
                description: pl.description.clone(),
                cover_url: pl.cover_url.clone(),
                folder_id: pl.folder_id.clone(),
                folder_name: pl.folder_name.clone(),
                source: pl.source.clone(),
                owner_name: pl.owner_name.clone(),
                spotify_revision: pl.spotify_revision.clone(),
                pinned: pl.pinned,
                pin_position: pl.pin_position,
                updated_at_ms: pl.updated_at_ms,
                tracks: pl.tracks.clone(),
            })
            .collect();

        let backup_dir = self.data_dir.join("backups");
        let snapshot_path = backup_dir.join(format!("pre-restore-{}.db", now_ms()));

        let (counts, pre_restore_snapshot, wrapped_minutes_before, wrapped_minutes_after) = {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.verify_integrity()?;
            let before_history = db.list_all_play_history()?;
            let wrapped_before = crate::backup::estimate_wrapped_minutes(&before_history);
            db.create_snapshot(&snapshot_path)?;
            crate::backup::prune_old_snapshots(&backup_dir, 5);

            let counts = db.restore_backup_atomic(
                &liked_rows,
                &doc.folders,
                &playlist_rows,
                &doc.followed_artists,
                &doc.play_history,
                &doc.spotify_syncs,
                replace_existing,
            )?;

            let after_history = db.list_all_play_history()?;
            let wrapped_after = crate::backup::estimate_wrapped_minutes(&after_history);
            (
                counts,
                Some(snapshot_path.to_string_lossy().to_string()),
                wrapped_before,
                wrapped_after,
            )
        };

        let mut warnings = summary.warnings;
        let mut settings_applied = 0usize;
        if !doc.settings.is_empty() {
            let current_cfg = self.config.read().await.clone();
            if let Ok(mut val) = serde_json::to_value(&current_cfg)
                && let Some(obj) = val.as_object_mut()
            {
                let mut candidate_count = 0usize;
                for (k, v) in &doc.settings {
                    if crate::sync::is_syncable_setting(k) {
                        obj.insert(k.clone(), v.clone());
                        candidate_count += 1;
                    }
                }
                if candidate_count > 0 {
                    match serde_json::from_value::<AppConfig>(val) {
                        Ok(updated) => match self.save_config(updated).await {
                            Ok(_) => settings_applied = candidate_count,
                            Err(e) => warnings.push(format!("Library restored, but settings could not be saved: {e}")),
                        },
                        Err(e) => warnings.push(format!("Library restored, but imported settings were incompatible: {e}")),
                    }
                }
            }
        }

        Ok(crate::backup::BackupRestoreReport {
            replace_existing,
            liked_applied: counts.liked,
            folders_applied: counts.folders,
            playlists_applied: counts.playlists,
            playlist_tracks_applied: counts.playlist_tracks,
            followed_applied: counts.followed_artists,
            play_history_applied: counts.play_history,
            spotify_syncs_applied: counts.spotify_syncs,
            settings_applied,
            skipped_duplicates: counts.skipped_duplicates,
            pre_restore_snapshot,
            wrapped_minutes_before,
            wrapped_minutes_after,
            warnings,
        })
    }
}
