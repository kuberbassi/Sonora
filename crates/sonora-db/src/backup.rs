use super::*;

impl SonoraDb {
    pub fn verify_integrity(&self) -> DbResult<()> {
        let mut stmt = self.conn.prepare("PRAGMA integrity_check")?;
        let messages: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        if messages.len() == 1 && messages[0].eq_ignore_ascii_case("ok") {
            Ok(())
        } else {
            Err(DbError::IntegrityFailed(messages.join("; ")))
        }
    }

    /// Writes a consistent standalone SQLite snapshot atomically via VACUUM INTO + rename.
    pub fn create_snapshot(&self, dest: &Path) -> DbResult<()> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = dest.with_extension(format!("tmp-{}", std::process::id()));
        if tmp.exists() {
            let _ = std::fs::remove_file(&tmp);
        }
        let res = self
            .conn
            .execute("VACUUM INTO ?1", params![tmp.to_string_lossy().as_ref()]);
        if let Err(e) = res {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        let bak = dest.with_extension(format!("bak-{}", std::process::id()));
        let had_existing = dest.exists();
        if had_existing {
            if bak.exists() {
                let _ = std::fs::remove_file(&bak);
            }
            std::fs::rename(dest, &bak).inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })?;
        }
        if let Err(e) = std::fs::rename(&tmp, dest) {
            if had_existing {
                let _ = std::fs::rename(&bak, dest);
            }
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        if had_existing {
            let _ = std::fs::remove_file(&bak);
        }
        Ok(())
    }

    /// Exports every persisted listen row (all years, all origins) in chronological order.
    pub fn list_all_play_history(&self) -> DbResult<Vec<PlayHistoryRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    COALESCE(s.is_video, 0) AS is_video, p.at, p.heard, p.origin_device,
                    COALESCE(p.from_account, 0)
             FROM plays p JOIN songs s ON p.id = s.id
             ORDER BY p.at ASC, p.rowid ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(PlayHistoryRow {
                track: row_to_track(row)?,
                played_at_ms: row.get(9)?,
                heard_ms: row.get(10)?,
                origin_device: row.get(11)?,
                from_account: row.get::<_, i64>(12)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Applies a full or merged backup inside a single SQLite transaction.
    /// Credentials and device-local tables (downloads, local_tracks, sync_state) are untouched.
    #[allow(clippy::too_many_arguments)]
    pub fn restore_backup_atomic(
        &mut self,
        liked: &[(Track, i64)],
        folders: &[PlaylistFolder],
        playlists: &[RestorePlaylistRecord],
        followed_artists: &[FollowedArtist],
        play_history: &[PlayHistoryRow],
        spotify_syncs: &[SpotifySyncLink],
        replace_existing: bool,
    ) -> DbResult<RestoreDbCounts> {
        let tx = self.conn.transaction()?;
        let mut counts = RestoreDbCounts::default();

        if replace_existing {
            tx.execute_batch(
                "DELETE FROM playlist_songs;
                 DELETE FROM playlists;
                 DELETE FROM playlist_folders;
                 DELETE FROM liked;
                 DELETE FROM followed_artists;
                 DELETE FROM plays;
                 DELETE FROM spotify_sync_links;",
            )?;
        }

        // 1. Liked tracks (preserve existing timestamps on merge)
        for (track, at_ms) in liked {
            Self::upsert_song_on(&tx, track)?;
            let changed = tx.execute(
                "INSERT INTO liked(id, at) VALUES (?1, ?2) ON CONFLICT(id) DO NOTHING",
                params![track.id, at_ms],
            )?;
            if changed > 0 {
                counts.liked += 1;
            } else {
                counts.skipped_duplicates += 1;
            }
        }

        // 2. Playlist folders (preserve parent linkage and position)
        for folder in folders {
            let changed = tx.execute(
                "INSERT INTO playlist_folders(id, name, parent_id, position, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    parent_id = excluded.parent_id,
                    position = excluded.position",
                params![
                    folder.id,
                    folder.name,
                    folder.parent_id,
                    folder.position,
                    folder.created_at_ms
                ],
            )?;
            if changed > 0 {
                counts.folders += 1;
            }
        }

        // 3. Playlists and tracks (preserve order, metadata, pinning, and folder assignment)
        for pl in playlists {
            tx.execute(
                "INSERT INTO playlists(
                    id, name, position, cover_url, source, folder_name, owner_name,
                    spotify_revision, description, folder_id, pinned, pin_position, updated_at_ms
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    position = excluded.position,
                    cover_url = COALESCE(excluded.cover_url, playlists.cover_url),
                    source = COALESCE(excluded.source, playlists.source),
                    folder_name = COALESCE(excluded.folder_name, playlists.folder_name),
                    owner_name = COALESCE(excluded.owner_name, playlists.owner_name),
                    spotify_revision = COALESCE(excluded.spotify_revision, playlists.spotify_revision),
                    description = COALESCE(excluded.description, playlists.description),
                    folder_id = COALESCE(excluded.folder_id, playlists.folder_id),
                    pinned = excluded.pinned,
                    pin_position = excluded.pin_position,
                    updated_at_ms = MAX(COALESCE(playlists.updated_at_ms, 0), excluded.updated_at_ms)",
                params![
                    pl.id,
                    pl.name,
                    pl.position,
                    pl.cover_url,
                    pl.source,
                    pl.folder_name,
                    pl.owner_name,
                    pl.spotify_revision,
                    pl.description,
                    pl.folder_id,
                    if pl.pinned { 1i64 } else { 0i64 },
                    pl.pin_position,
                    pl.updated_at_ms
                ],
            )?;
            counts.playlists += 1;

            if replace_existing {
                tx.execute("DELETE FROM playlist_songs WHERE playlist = ?1", params![pl.id])?;
                for (pos, track) in pl.tracks.iter().enumerate() {
                    Self::upsert_song_on(&tx, track)?;
                    tx.execute(
                        "INSERT INTO playlist_songs(playlist, position, id) VALUES (?1, ?2, ?3)",
                        params![pl.id, pos as i64, track.id],
                    )?;
                    counts.playlist_tracks += 1;
                }
            } else {
                let mut existing_ids: HashSet<String> = {
                    let mut stmt = tx.prepare("SELECT id FROM playlist_songs WHERE playlist = ?1")?;
                    let rows = stmt.query_map(params![pl.id], |r| r.get::<_, String>(0))?;
                    rows.collect::<Result<HashSet<_>, _>>()?
                };
                let mut next_pos: i64 = tx.query_row(
                    "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_songs WHERE playlist = ?1",
                    params![pl.id],
                    |r| r.get(0),
                )?;
                for track in &pl.tracks {
                    if existing_ids.insert(track.id.clone()) {
                        Self::upsert_song_on(&tx, track)?;
                        tx.execute(
                            "INSERT INTO playlist_songs(playlist, position, id) VALUES (?1, ?2, ?3)",
                            params![pl.id, next_pos, track.id],
                        )?;
                        next_pos += 1;
                        counts.playlist_tracks += 1;
                    } else {
                        counts.skipped_duplicates += 1;
                    }
                }
            }
        }

        // 4. Followed artists
        for artist in followed_artists {
            let encoded = encode_release_ids(&artist.known_release_ids);
            tx.execute(
                "INSERT INTO followed_artists(browse_id, name, thumbnail_url, known_release_ids, followed_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(browse_id) DO UPDATE SET
                    name = excluded.name,
                    thumbnail_url = COALESCE(excluded.thumbnail_url, followed_artists.thumbnail_url),
                    known_release_ids = CASE
                        WHEN length(excluded.known_release_ids) >= length(COALESCE(followed_artists.known_release_ids, ''))
                        THEN excluded.known_release_ids
                        ELSE followed_artists.known_release_ids
                    END,
                    followed_at_ms = MAX(followed_artists.followed_at_ms, excluded.followed_at_ms)",
                params![
                    artist.browse_id,
                    artist.name,
                    artist.thumbnail_url,
                    encoded,
                    artist.followed_at_ms
                ],
            )?;
            counts.followed_artists += 1;
        }

        // 5. Spotify playlist sync mappings
        for link in spotify_syncs {
            let unmatched = link
                .unmatched_tracks
                .iter()
                .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("\n");
            tx.execute(
                "INSERT INTO spotify_sync_links(
                    id, source_url, title, local_playlist_id, auto_sync, last_synced_at_ms, track_count,
                    cover_url, folder_name, owner_name, revision, source_count, unmatched_tracks
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(id) DO UPDATE SET
                    source_url = excluded.source_url,
                    title = excluded.title,
                    local_playlist_id = excluded.local_playlist_id,
                    auto_sync = excluded.auto_sync,
                    last_synced_at_ms = MAX(spotify_sync_links.last_synced_at_ms, excluded.last_synced_at_ms),
                    track_count = excluded.track_count,
                    cover_url = COALESCE(excluded.cover_url, spotify_sync_links.cover_url),
                    folder_name = COALESCE(excluded.folder_name, spotify_sync_links.folder_name),
                    owner_name = COALESCE(excluded.owner_name, spotify_sync_links.owner_name),
                    revision = COALESCE(excluded.revision, spotify_sync_links.revision),
                    source_count = COALESCE(excluded.source_count, spotify_sync_links.source_count),
                    unmatched_tracks = excluded.unmatched_tracks",
                params![
                    link.id,
                    link.source_url,
                    link.title,
                    link.local_playlist_id,
                    if link.auto_sync { 1i64 } else { 0i64 },
                    link.last_synced_at_ms,
                    link.track_count,
                    link.cover_url,
                    link.folder_name,
                    link.owner_name,
                    link.revision,
                    link.source_count,
                    unmatched
                ],
            )?;
            counts.spotify_syncs += 1;
        }

        // 6. Full play history (idempotent merge keyed by id + timestamp + origin + from_account)
        for row in play_history {
            Self::upsert_song_on(&tx, &row.track)?;
            let origin = row.origin_device.as_deref().unwrap_or("");
            let from_account_i64 = if row.from_account { 1i64 } else { 0i64 };
            let heard_norm = row.heard_ms.map(|ms| ms.max(0));
            let existing: Option<(i64, Option<i64>)> = tx
                .query_row(
                    "SELECT rowid, heard FROM plays
                     WHERE id = ?1 AND at = ?2 AND COALESCE(origin_device, '') = ?3 AND COALESCE(from_account, 0) = ?4
                     LIMIT 1",
                    params![row.track.id, row.played_at_ms, origin, from_account_i64],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((rowid, prev_heard)) = existing {
                let merged_heard = match (prev_heard, heard_norm) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => None,
                };
                if merged_heard != prev_heard {
                    tx.execute(
                        "UPDATE plays SET heard = ?2 WHERE rowid = ?1",
                        params![rowid, merged_heard],
                    )?;
                }
                counts.skipped_duplicates += 1;
            } else {
                tx.execute(
                    "INSERT INTO plays(id, at, heard, origin_device, from_account)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        row.track.id,
                        row.played_at_ms,
                        heard_norm,
                        row.origin_device,
                        from_account_i64
                    ],
                )?;
                counts.play_history += 1;
            }
        }

        tx.commit()?;
        Ok(counts)
    }
}
