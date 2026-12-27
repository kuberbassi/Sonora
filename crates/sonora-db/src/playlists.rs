use super::*;

impl SonoraDb {
    pub fn create_playlist(&mut self, id: &str, name: &str) -> DbResult<()> {
        let next_pos: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlists",
            [],
            |row| row.get(0),
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO playlists(id, name, position) VALUES (?1, ?2, ?3)",
            params![id, name, next_pos],
        )?;
        Ok(())
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> DbResult<()> {
        self.conn.execute(
            "UPDATE playlists SET name = ?2 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&mut self, id: &str) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM playlist_songs WHERE playlist = ?1", params![id])?;
        tx.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn replace_playlist_tracks(&mut self, playlist_id: &str, tracks: &[Track]) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM playlist_songs WHERE playlist = ?1",
            params![playlist_id],
        )?;
        for (pos, track) in tracks.iter().enumerate() {
            Self::upsert_song_on(&tx, track)?;
            tx.execute(
                "INSERT INTO playlist_songs(playlist, position, id) VALUES (?1, ?2, ?3)",
                params![playlist_id, pos as i64, track.id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn add_to_playlist(&mut self, playlist_id: &str, track: &Track) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        let exists = tx.query_row("SELECT EXISTS(SELECT 1 FROM playlists WHERE id = ?1)", [playlist_id], |r| r.get::<_, bool>(0))?;
        if !exists { return Ok(()); }
        let exists = tx.query_row("SELECT EXISTS(SELECT 1 FROM playlist_songs WHERE playlist = ?1 AND id = ?2)", params![playlist_id, track.id], |r| r.get::<_, bool>(0))?;
        if exists { return Ok(()); }
        Self::upsert_song_on(&tx, track)?;
        let next_pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_songs WHERE playlist = ?1",
            params![playlist_id],
            |row| row.get(0),
        )?;
        tx.execute(
            "INSERT INTO playlist_songs(playlist, position, id) VALUES (?1, ?2, ?3)",
            params![playlist_id, next_pos, track.id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Keep Android-owned local playlists and likes available in the shared store.
    /// Native-only records are preserved. A projection must come from a valid
    /// Android document, never from a failed or missing file read.
    pub fn project_android_library(&mut self, projection: &AndroidLibraryProjection) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        let wanted: HashSet<&str> = projection.playlists.iter().map(|p| p.id.as_str()).collect();
        let owned: Vec<String> = {
            let mut stmt = tx.prepare("SELECT id FROM playlists WHERE source = 'android-local'")?;
            stmt.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?
        };
        for id in owned.iter().filter(|id| !wanted.contains(id.as_str())) {
            tx.execute("DELETE FROM playlist_songs WHERE playlist = ?1", [id])?;
            tx.execute("DELETE FROM playlists WHERE id = ?1 AND source = 'android-local'", [id])?;
        }
        for (position, playlist) in projection.playlists.iter().enumerate() {
            let created = tx.execute("INSERT OR IGNORE INTO playlists(id, name, position, source) VALUES (?1, ?2, ?3, 'android-local')", params![playlist.id, playlist.name, position as i64])?;
            if created == 0 && tx.execute("UPDATE playlists SET name = ?2, position = ?3 WHERE id = ?1 AND source = 'android-local'", params![playlist.id, playlist.name, position as i64])? == 0 {
                return Err(DbError::LibraryIdentityConflict);
            }
            tx.execute("DELETE FROM playlist_songs WHERE playlist = ?1", [&playlist.id])?;
            for (index, track) in playlist.tracks.iter().enumerate() {
                Self::upsert_song_on(&tx, track)?;
                tx.execute("INSERT INTO playlist_songs(playlist, position, id) VALUES (?1, ?2, ?3)", params![playlist.id, index as i64, track.id])?;
            }
        }
        let likes: HashSet<&str> = projection.likes.iter().map(|l| l.track.id.as_str()).collect();
        let previous: Vec<String> = {
            let mut stmt = tx.prepare("SELECT id FROM android_library_likes")?;
            stmt.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?
        };
        for id in previous.iter().filter(|id| !likes.contains(id.as_str())) {
            tx.execute("DELETE FROM liked WHERE id = ?1", [id])?;
            tx.execute("DELETE FROM android_library_likes WHERE id = ?1", [id])?;
        }
        for like in &projection.likes {
            Self::upsert_song_on(&tx, &like.track)?;
            tx.execute("INSERT INTO liked(id, at) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET at = excluded.at", params![like.track.id, like.liked_at_ms])?;
            tx.execute("INSERT OR IGNORE INTO android_library_likes(id) VALUES (?1)", [&like.track.id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_playlists(&self) -> DbResult<Vec<PlaylistSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.name, p.position,
                    (SELECT COUNT(*) FROM playlist_songs ps WHERE ps.playlist = p.id) AS cnt,
                    COALESCE(NULLIF(p.cover_url, ''),
                        (SELECT s.cover FROM playlist_songs ps JOIN songs s ON ps.id = s.id
                         WHERE ps.playlist = p.id ORDER BY ps.position ASC LIMIT 1)
                    ) AS cover_url,
                    p.source,
                    COALESCE(
                        (SELECT f.name FROM playlist_folders f WHERE f.id = p.folder_id),
                        p.folder_name
                    ) AS folder_name,
                    p.owner_name,
                    p.spotify_revision,
                    p.description,
                    p.folder_id,
                    COALESCE(p.pinned, 0) AS pinned,
                    COALESCE(p.pin_position, 0) AS pin_position,
                    COALESCE(p.updated_at_ms, 0) AS updated_at_ms
             FROM playlists p
             ORDER BY COALESCE(p.pinned, 0) DESC, COALESCE(p.pin_position, 0) ASC, p.position ASC",
        )?;
        let mut summaries: Vec<PlaylistSummary> = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let is_editable = is_editable_playlist_id(&id);
                Ok(PlaylistSummary {
                    id,
                    name: row.get(1)?,
                    position: row.get(2)?,
                    track_count: row.get::<_, i64>(3)?.max(0) as usize,
                    cover_url: row.get(4)?,
                    collage_urls: Vec::new(),
                    source: row.get(5)?,
                    folder_name: row.get(6)?,
                    owner_name: row.get(7)?,
                    spotify_revision: row.get(8)?,
                    description: row.get(9)?,
                    folder_id: row.get(10)?,
                    pinned: row.get::<_, i64>(11)? != 0,
                    pin_position: row.get(12)?,
                    updated_at_ms: row.get(13)?,
                    is_editable,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut cover_stmt = self.conn.prepare(
            "SELECT DISTINCT s.cover
             FROM playlist_songs ps JOIN songs s ON ps.id = s.id
             WHERE ps.playlist = ?1 AND s.cover IS NOT NULL AND s.cover != ''
             ORDER BY ps.position ASC
             LIMIT 4",
        )?;
        for pl in &mut summaries {
            if let Ok(rows) = cover_stmt.query_map(params![pl.id], |r| r.get::<_, String>(0)) {
                pl.collage_urls = rows.filter_map(Result::ok).collect();
            }
        }
        Ok(summaries)
    }

    pub fn set_playlist_spotify_meta(
        &self,
        id: &str,
        cover_url: Option<&str>,
        source: Option<&str>,
        folder_name: Option<&str>,
        owner_name: Option<&str>,
        spotify_revision: Option<&str>,
    ) -> DbResult<()> {
        self.conn.execute(
            "UPDATE playlists SET
               cover_url = COALESCE(?2, cover_url),
               source = COALESCE(?3, source),
               folder_name = ?4,
               owner_name = COALESCE(?5, owner_name),
               spotify_revision = ?6
             WHERE id = ?1",
            params![id, cover_url, source, folder_name, owner_name, spotify_revision],
        )?;
        Ok(())
    }

    pub fn get_spotify_track_matches(&self, uris: &[String]) -> DbResult<HashMap<String, Track>> {
        let mut out = HashMap::new();
        if uris.is_empty() {
            return Ok(out);
        }
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    COALESCE(s.is_video, 0) AS is_video
             FROM spotify_track_cache c JOIN songs s ON c.track_id = s.id
             WHERE c.spotify_uri = ?1",
        )?;
        for uri in uris {
            if let Some(track) = stmt.query_row(params![uri], row_to_track).optional()? {
                out.insert(uri.clone(), track);
            }
        }
        Ok(out)
    }

    pub fn put_spotify_track_matches(
        &mut self,
        pairs: &[(String, Track)],
        now_ms: i64,
    ) -> DbResult<()> {
        if pairs.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        for (uri, track) in pairs {
            Self::upsert_song_on(&tx, track)?;
            tx.execute(
                "INSERT INTO spotify_track_cache(spotify_uri, track_id, updated_at_ms)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(spotify_uri) DO UPDATE SET
                   track_id = excluded.track_id,
                   updated_at_ms = excluded.updated_at_ms",
                params![uri, track.id, now_ms],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_playlist_tracks(&self, playlist_id: &str) -> DbResult<Vec<Track>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    COALESCE(s.is_video, 0) AS is_video
             FROM playlist_songs ps JOIN songs s ON ps.id = s.id
             WHERE ps.playlist = ?1
             ORDER BY ps.position ASC",
        )?;
        let rows = stmt.query_map(params![playlist_id], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Single indexed lookup returning every playlist ID that already contains `track_id`.
    pub fn list_playlist_ids_containing_track(&self, track_id: &str) -> DbResult<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT playlist FROM playlist_songs WHERE id = ?1",
        )?;
        let rows = stmt.query_map(params![track_id], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_setting(&self, key: &str) -> DbResult<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> DbResult<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO settings(key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn upsert_spotify_sync(&self, link: &SpotifySyncLink) -> DbResult<()> {
        self.conn.execute(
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
               last_synced_at_ms = excluded.last_synced_at_ms,
               track_count = excluded.track_count,
               cover_url = COALESCE(excluded.cover_url, spotify_sync_links.cover_url),
               folder_name = excluded.folder_name,
               owner_name = COALESCE(excluded.owner_name, spotify_sync_links.owner_name),
               revision = COALESCE(excluded.revision, spotify_sync_links.revision),
               source_count = excluded.source_count,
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
                link.unmatched_tracks.iter().map(|name| name.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n"),
            ],
        )?;
        Ok(())
    }

    pub fn list_spotify_syncs(&self) -> DbResult<Vec<SpotifySyncLink>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source_url, title, local_playlist_id, auto_sync, last_synced_at_ms, track_count,
                    cover_url, folder_name, owner_name, revision, source_count, unmatched_tracks
             FROM spotify_sync_links
             ORDER BY folder_name IS NULL, folder_name ASC, title ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SpotifySyncLink {
                id: row.get(0)?,
                source_url: row.get(1)?,
                title: row.get(2)?,
                local_playlist_id: row.get(3)?,
                auto_sync: row.get::<_, i64>(4)? != 0,
                last_synced_at_ms: row.get(5)?,
                track_count: row.get(6)?,
                cover_url: row.get(7)?,
                folder_name: row.get(8)?,
                owner_name: row.get(9)?,
                revision: row.get(10)?,
                source_count: row.get(11)?,
                unmatched_tracks: row.get::<_, Option<String>>(12)?.map(|value| value.lines().map(str::to_string).collect()).unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn remove_spotify_sync(&self, id: &str) -> DbResult<()> {
        self.conn.execute("DELETE FROM spotify_sync_links WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn prune_spotify_syncs(&self, keep_ids: &HashSet<String>) -> DbResult<()> {
        let existing = self.list_spotify_syncs()?;
        for link in existing {
            if !keep_ids.contains(&link.id) && !link.source_url.contains("open.spotify.com/album/") {
                self.conn.execute("DELETE FROM spotify_sync_links WHERE id = ?1", params![link.id])?;
                self.conn.execute("DELETE FROM playlist_songs WHERE playlist = ?1", params![link.local_playlist_id])?;
                self.conn.execute("DELETE FROM playlists WHERE id = ?1", params![link.local_playlist_id])?;
            }
        }
        Ok(())
    }

    pub fn remove_from_playlist(&mut self, playlist_id: &str, position: usize) -> DbResult<()> {
        let mut tracks = self.list_playlist_tracks(playlist_id)?;
        if position < tracks.len() {
            tracks.remove(position);
            self.replace_playlist_tracks(playlist_id, &tracks)?;
        }
        Ok(())
    }

    // ---- Spotify-style playlist folders, pinning, reordering & metadata ----

    pub fn create_playlist_folder(
        &self,
        id: &str,
        name: &str,
        parent_id: Option<&str>,
        now_ms: i64,
    ) -> DbResult<()> {
        let next_pos: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_folders",
            [],
            |row| row.get(0),
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO playlist_folders(id, name, parent_id, position, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, parent_id, next_pos, now_ms],
        )?;
        Ok(())
    }

    pub fn rename_playlist_folder(&self, id: &str, name: &str) -> DbResult<()> {
        let tx_name = name.trim();
        if tx_name.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE playlist_folders SET name = ?2 WHERE id = ?1",
            params![id, tx_name],
        )?;
        self.conn.execute(
            "UPDATE playlists SET folder_name = ?2 WHERE folder_id = ?1",
            params![id, tx_name],
        )?;
        Ok(())
    }

    /// Deletes a folder while promoting its child folders and playlists up to its
    /// parent so no playlists are ever lost.
    pub fn delete_playlist_folder(&mut self, id: &str) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        let parent_id: Option<String> = tx
            .query_row(
                "SELECT parent_id FROM playlist_folders WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let parent_name: Option<String> = match parent_id.as_deref() {
            Some(pid) => tx
                .query_row(
                    "SELECT name FROM playlist_folders WHERE id = ?1",
                    params![pid],
                    |r| r.get(0),
                )
                .optional()?,
            None => None,
        };
        tx.execute(
            "UPDATE playlist_folders SET parent_id = ?2 WHERE parent_id = ?1",
            params![id, parent_id],
        )?;
        tx.execute(
            "UPDATE playlists SET folder_id = ?2, folder_name = ?3 WHERE folder_id = ?1",
            params![id, parent_id, parent_name],
        )?;
        tx.execute("DELETE FROM playlist_folders WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_playlist_folders(&self) -> DbResult<Vec<PlaylistFolder>> {
        let mut stmt = self.conn.prepare(
            "SELECT f.id, f.name, f.parent_id, f.position, f.created_at_ms,
                    (SELECT COUNT(*) FROM playlists p WHERE p.folder_id = f.id) AS cnt
             FROM playlist_folders f
             ORDER BY f.position ASC, f.name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(PlaylistFolder {
                id: row.get(0)?,
                name: row.get(1)?,
                parent_id: row.get(2)?,
                position: row.get(3)?,
                created_at_ms: row.get(4)?,
                playlist_count: row.get::<_, i64>(5)?.max(0) as usize,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn reorder_playlist_folders(&mut self, folder_ids: &[String]) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        for (pos, fid) in folder_ids.iter().enumerate() {
            tx.execute(
                "UPDATE playlist_folders SET position = ?2 WHERE id = ?1",
                params![fid, pos as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn move_playlist_to_folder(
        &self,
        playlist_id: &str,
        folder_id: Option<&str>,
        now_ms: i64,
    ) -> DbResult<()> {
        let folder_name: Option<String> = match folder_id {
            Some(fid) if !fid.trim().is_empty() => Some(self.conn.query_row(
                "SELECT name FROM playlist_folders WHERE id = ?1",
                params![fid.trim()],
                |r| r.get(0),
            )?),
            _ => None,
        };
        let fid_clean = folder_id.map(str::trim).filter(|s| !s.is_empty());
        self.conn.execute(
            "UPDATE playlists SET folder_id = ?2, folder_name = ?3, updated_at_ms = ?4 WHERE id = ?1",
            params![playlist_id, fid_clean, folder_name, now_ms],
        )?;
        Ok(())
    }

    pub fn set_playlist_pinned(
        &self,
        playlist_id: &str,
        pinned: bool,
        now_ms: i64,
    ) -> DbResult<()> {
        if pinned {
            let next_pin: i64 = self.conn.query_row(
                "SELECT COALESCE(MAX(pin_position) + 1, 0) FROM playlists WHERE COALESCE(pinned, 0) = 1",
                [],
                |r| r.get(0),
            )?;
            self.conn.execute(
                "UPDATE playlists SET pinned = 1, pin_position = ?2, updated_at_ms = ?3 WHERE id = ?1",
                params![playlist_id, next_pin, now_ms],
            )?;
        } else {
            self.conn.execute(
                "UPDATE playlists SET pinned = 0, pin_position = 0, updated_at_ms = ?2 WHERE id = ?1",
                params![playlist_id, now_ms],
            )?;
        }
        Ok(())
    }

    pub fn reorder_playlists(&mut self, playlist_ids: &[String], now_ms: i64) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        for (pos, pid) in playlist_ids.iter().enumerate() {
            tx.execute(
                "UPDATE playlists SET position = ?2, updated_at_ms = ?3 WHERE id = ?1",
                params![pid, pos as i64, now_ms],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_playlist_details(
        &self,
        playlist_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        cover_url: Option<&str>,
        now_ms: i64,
    ) -> DbResult<()> {
        let clean_name = name.map(str::trim).filter(|s| !s.is_empty());
        self.conn.execute(
            "UPDATE playlists SET
               name = COALESCE(?2, name),
               description = COALESCE(?3, description),
               cover_url = COALESCE(?4, cover_url),
               updated_at_ms = ?5
             WHERE id = ?1",
            params![playlist_id, clean_name, description, cover_url, now_ms],
        )?;
        Ok(())
    }

    pub fn reorder_playlist_tracks(
        &mut self,
        playlist_id: &str,
        from_index: usize,
        to_index: usize,
        now_ms: i64,
    ) -> DbResult<()> {
        let mut tracks = self.list_playlist_tracks(playlist_id)?;
        if from_index >= tracks.len() || to_index >= tracks.len() || from_index == to_index {
            return Ok(());
        }
        let item = tracks.remove(from_index);
        tracks.insert(to_index, item);
        self.replace_playlist_tracks(playlist_id, &tracks)?;
        self.conn.execute(
            "UPDATE playlists SET updated_at_ms = ?2 WHERE id = ?1",
            params![playlist_id, now_ms],
        )?;
        Ok(())
    }

    pub fn add_tracks_to_playlist(
        &mut self,
        playlist_id: &str,
        tracks: &[Track],
        skip_duplicates: bool,
        now_ms: i64,
    ) -> DbResult<usize> {
        if tracks.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        let exists = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM playlists WHERE id = ?1)",
            [playlist_id],
            |r| r.get::<_, bool>(0),
        )?;
        if !exists {
            return Ok(0);
        }
        let existing_ids: Vec<String> = {
            let mut stmt = tx.prepare("SELECT id FROM playlist_songs WHERE playlist = ?1")?;
            stmt.query_map([playlist_id], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        let mut next_pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_songs WHERE playlist = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        let indices: Vec<usize> = if skip_duplicates {
            let incoming_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
            unique_append_indices(&existing_ids, &incoming_ids)
        } else {
            (0..tracks.len()).collect()
        };
        let mut added = 0usize;
        for idx in indices {
            let track = &tracks[idx];
            Self::upsert_song_on(&tx, track)?;
            tx.execute(
                "INSERT INTO playlist_songs(playlist, position, id) VALUES (?1, ?2, ?3)",
                params![playlist_id, next_pos, track.id],
            )?;
            next_pos += 1;
            added += 1;
        }
        if added > 0 {
            tx.execute(
                "UPDATE playlists SET updated_at_ms = ?2 WHERE id = ?1",
                params![playlist_id, now_ms],
            )?;
        }
        tx.commit()?;
        Ok(added)
    }

    pub fn remove_tracks_from_playlist(
        &mut self,
        playlist_id: &str,
        positions: &[usize],
        now_ms: i64,
    ) -> DbResult<usize> {
        if positions.is_empty() {
            return Ok(0);
        }
        let mut tracks = self.list_playlist_tracks(playlist_id)?;
        let mut unique_desc: Vec<usize> = positions
            .iter()
            .copied()
            .filter(|&p| p < tracks.len())
            .collect();
        unique_desc.sort_unstable_by(|a, b| b.cmp(a));
        unique_desc.dedup();
        if unique_desc.is_empty() {
            return Ok(0);
        }
        for pos in &unique_desc {
            tracks.remove(*pos);
        }
        self.replace_playlist_tracks(playlist_id, &tracks)?;
        self.conn.execute(
            "UPDATE playlists SET updated_at_ms = ?2 WHERE id = ?1",
            params![playlist_id, now_ms],
        )?;
        Ok(unique_desc.len())
    }

    pub fn duplicate_playlist(
        &mut self,
        source_id: &str,
        new_id: &str,
        new_name: &str,
        now_ms: i64,
    ) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        let src: Option<(Option<String>, Option<String>, Option<String>, Option<String>)> = tx
            .query_row(
                "SELECT description, cover_url, folder_id, folder_name FROM playlists WHERE id = ?1",
                params![source_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((desc, cover, fid, fname)) = src else {
            return Ok(());
        };
        let next_pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlists",
            [],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO playlists(id, name, position, description, cover_url, folder_id, folder_name, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![new_id, new_name.trim(), next_pos, desc, cover, fid, fname, now_ms],
        )?;
        let ids: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM playlist_songs WHERE playlist = ?1 ORDER BY position ASC",
            )?;
            stmt.query_map(params![source_id], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        for (pos, tid) in ids.iter().enumerate() {
            tx.execute(
                "INSERT INTO playlist_songs(playlist, position, id) VALUES (?1, ?2, ?3)",
                params![new_id, pos as i64, tid],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
