pub mod types;
pub use types::*;
mod backup;
mod history;
mod playlists;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sonora_model::{
    DownloadedTrack, FollowedArtist, LocalFolderEntry, LocalTrackEntry, ReplayArtistCount,
    ReplayStats, ReplayTrackCount, SubsonicServerConfig, Track,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Persistent SQLite store binary-compatible with `~/.sonora/library.db`.
pub struct SonoraDb {
    conn: Connection,
}

impl SonoraDb {
    pub fn open(path: &Path) -> DbResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> DbResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> DbResult<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS songs(
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                cover TEXT,
                length TEXT
            );
            CREATE TABLE IF NOT EXISTS liked(
                id TEXT PRIMARY KEY,
                at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS android_library_likes(id TEXT PRIMARY KEY);
            CREATE TABLE IF NOT EXISTS plays(
                id TEXT NOT NULL,
                at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS plays_by_id ON plays(id);
            CREATE INDEX IF NOT EXISTS plays_by_at ON plays(at DESC);
            CREATE TABLE IF NOT EXISTS playlists(
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                position INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS playlist_songs(
                playlist TEXT NOT NULL,
                position INTEGER NOT NULL,
                id TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS playlist_songs_by_playlist ON playlist_songs(playlist, position);
            CREATE TABLE IF NOT EXISTS settings(
                key TEXT PRIMARY KEY,
                value TEXT
            );
            CREATE TABLE IF NOT EXISTS spotify_sync_links(
                id TEXT PRIMARY KEY,
                source_url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                local_playlist_id TEXT NOT NULL,
                auto_sync INTEGER NOT NULL DEFAULT 1,
                last_synced_at_ms INTEGER NOT NULL DEFAULT 0,
                track_count INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS spotify_track_cache(
                spotify_uri TEXT PRIMARY KEY,
                track_id TEXT NOT NULL,
                updated_at_ms INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS downloads(
                id TEXT PRIMARY KEY,
                file_path TEXT NOT NULL,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                format_label TEXT NOT NULL DEFAULT 'Audio',
                downloaded_at_ms INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS local_folders(
                path TEXT PRIMARY KEY,
                added_at_ms INTEGER NOT NULL,
                last_scan_ms INTEGER NOT NULL DEFAULT 0,
                track_count INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS local_tracks(
                id TEXT PRIMARY KEY,
                folder_path TEXT NOT NULL,
                file_path TEXT NOT NULL UNIQUE,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                modified_ms INTEGER NOT NULL DEFAULT 0,
                format_label TEXT NOT NULL DEFAULT 'Audio',
                mime_type TEXT NOT NULL DEFAULT 'audio/flac',
                track_number INTEGER NOT NULL DEFAULT 0,
                replaygain_db REAL
            );
            CREATE TABLE IF NOT EXISTS followed_artists (
                browse_id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                thumbnail_url TEXT,
                known_release_ids TEXT NOT NULL DEFAULT '',
                followed_at_ms INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS subsonic_servers (
                slot INTEGER PRIMARY KEY CHECK(slot = 1),
                url TEXT NOT NULL,
                username TEXT NOT NULL,
                token TEXT NOT NULL,
                salt TEXT NOT NULL,
                server_type TEXT
            );
            CREATE TABLE IF NOT EXISTS sync_state (
                slot INTEGER PRIMARY KEY CHECK(slot = 1),
                device_id TEXT NOT NULL,
                counter INTEGER NOT NULL DEFAULT 0,
                doc_json TEXT NOT NULL,
                last_sync_ms INTEGER NOT NULL DEFAULT 0,
                acked_fingerprints TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS playlist_folders (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                parent_id TEXT,
                position INTEGER NOT NULL DEFAULT 0,
                created_at_ms INTEGER NOT NULL DEFAULT 0
            );
            ",
        )?;

        Self::ensure_columns(&conn, "songs", &["album", "album_id", "artist_id"], "TEXT")?;
        Self::ensure_columns(&conn, "songs", &["is_video"], "INTEGER DEFAULT 0")?;
        Self::ensure_columns(&conn, "plays", &["heard"], "INTEGER")?;
        Self::ensure_columns(&conn, "plays", &["origin_device"], "TEXT")?;
        Self::ensure_columns(&conn, "plays", &["from_account"], "INTEGER DEFAULT 0")?;
        Self::ensure_columns(
            &conn,
            "playlists",
            &["cover_url", "source", "folder_name", "owner_name", "spotify_revision", "description", "folder_id"],
            "TEXT",
        )?;
        Self::ensure_columns(
            &conn,
            "playlists",
            &["pinned", "pin_position", "updated_at_ms"],
            "INTEGER DEFAULT 0",
        )?;
        Self::ensure_columns(
            &conn,
            "spotify_sync_links",
            &["cover_url", "folder_name", "owner_name", "revision", "unmatched_tracks"],
            "TEXT",
        )?;
        Self::ensure_columns(&conn, "spotify_sync_links", &["source_count"], "INTEGER")?;
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS plays_by_record ON plays(id, at DESC, origin_device);
             CREATE INDEX IF NOT EXISTS playlist_songs_by_track ON playlist_songs(playlist, id);
             CREATE INDEX IF NOT EXISTS playlist_songs_by_id ON playlist_songs(id);"
        )?;

        {
            let mut stmt = conn.prepare("SELECT p.rowid, s.length FROM plays p LEFT JOIN songs s ON s.id = p.id WHERE COALESCE(p.from_account,0) = 1 AND COALESCE(p.heard,0) <= 0")?;
            let pending = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
            drop(stmt);
            for (rowid, length) in pending {
                let ms = length.as_deref().and_then(sonora_model::parse_duration_ms).filter(|ms| *ms > 0).unwrap_or(180_000);
                conn.execute("UPDATE plays SET heard = ?2 WHERE rowid = ?1 AND from_account = 1", params![rowid, ms as i64])?;
            }
        }
        // Keep raw starts and skips available to recommendations, while Replay counts
        // the same qualified listens as Android's PlaybackService.
        conn.execute_batch(
            "CREATE TEMP VIEW replay_plays AS
             SELECT p.id, p.at, p.heard, p.origin_device, p.from_account
             FROM plays p LEFT JOIN songs s ON s.id = p.id
             WHERE COALESCE(p.from_account, 0) = 1 OR p.origin_device IS NOT NULL
                OR COALESCE(p.heard, 0) >= CASE
                    WHEN instr(s.length, ':') > 0
                         AND instr(substr(s.length, instr(s.length, ':') + 1), ':') = 0
                         AND CAST(substr(s.length, 1, instr(s.length, ':') - 1) AS INTEGER) = 0
                         AND CAST(substr(s.length, instr(s.length, ':') + 1) AS INTEGER) BETWEEN 1 AND 59
                    THEN 500 * CAST(substr(s.length, instr(s.length, ':') + 1) AS INTEGER)
                    ELSE 30000 END;"
        )?;
        Ok(Self { conn })
    }

    fn ensure_columns(conn: &Connection, table: &str, cols: &[&str], ty: &str) -> DbResult<()> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let existing: HashSet<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<_, _>>()?;
        for col in cols {
            if !existing.contains(*col) {
                conn.execute(&format!("ALTER TABLE {table} ADD COLUMN {col} {ty}"), [])?;
            }
        }
        Ok(())
    }

    pub fn upsert_song(&self, track: &Track) -> DbResult<()> {
        Self::upsert_song_on(&self.conn, track)
    }

    fn upsert_song_on(conn: &Connection, track: &Track) -> DbResult<()> {
        conn.execute(
            "INSERT INTO songs(id, title, artist, cover, length, album, album_id, artist_id, is_video)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               artist = excluded.artist,
               cover = COALESCE(excluded.cover, songs.cover),
               length = COALESCE(excluded.length, songs.length),
               album = COALESCE(excluded.album, songs.album),
               album_id = COALESCE(excluded.album_id, songs.album_id),
               artist_id = COALESCE(excluded.artist_id, songs.artist_id),
               is_video = excluded.is_video",
            params![
                track.id,
                track.title,
                track.artist,
                track.thumbnail_url,
                track.duration_text,
                track.album_name,
                track.album_id,
                track.artist_id,
                if track.is_video { 1i64 } else { 0i64 },
            ],
        )?;
        Ok(())
    }

    pub fn set_liked(&mut self, track: &Track, liked: bool, at_ms: i64) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        Self::upsert_song_on(&tx, track)?;
        if liked {
            tx.execute(
                "INSERT OR REPLACE INTO liked(id, at) VALUES (?1, ?2)",
                params![track.id, at_ms],
            )?;
        } else {
            tx.execute("DELETE FROM liked WHERE id = ?1", params![track.id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn liked_ids(&self) -> DbResult<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT id FROM liked")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<HashSet<_>, _>>()?)
    }

    pub fn list_liked(&self) -> DbResult<Vec<Track>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    COALESCE(s.is_video, 0) AS is_video
             FROM liked l JOIN songs s ON l.id = s.id
             ORDER BY l.at DESC, l.rowid DESC",
        )?;
        let rows = stmt.query_map([], row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_liked_with_timestamps(&self) -> DbResult<Vec<(Track, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    COALESCE(s.is_video, 0) AS is_video, l.at
             FROM liked l JOIN songs s ON l.id = s.id
             ORDER BY l.at DESC, l.rowid DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let track = row_to_track(row)?;
            let at: i64 = row.get(9)?;
            Ok((track, at))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Inserts or preserves a liked song without clobbering an existing `liked.at` timestamp
    /// when `preserve_existing_timestamp` is true (used by remote/CRDT sync).
    pub fn ensure_liked(&mut self, track: &Track, fallback_at_ms: i64) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        Self::upsert_song_on(&tx, track)?;
        tx.execute(
            "INSERT INTO liked(id, at) VALUES (?1, ?2)
             ON CONFLICT(id) DO NOTHING",
            params![track.id, fallback_at_ms],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Persists resolved track duration only if none is currently saved.
    pub fn fill_track_duration(&self, id: &str, duration_text: &str) -> DbResult<()> {
        let clean = duration_text.trim();
        if clean.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE songs SET length = ?2 WHERE id = ?1 AND (length IS NULL OR TRIM(length) = '')",
            params![id, clean],
        )?;
        Ok(())
    }

    /// Reads previously known track durations from local storage in bulk.
    pub fn cached_durations(&self, ids: &[String]) -> DbResult<HashMap<String, String>> {
        let mut out = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let mut stmt = self.conn.prepare(
            "SELECT length FROM songs WHERE id = ?1 AND length IS NOT NULL AND TRIM(length) != ''",
        )?;
        for id in ids {
            if let Some(len) = stmt.query_row(params![id], |r| r.get::<_, String>(0)).optional()? {
                out.insert(id.clone(), len);
            }
        }
        Ok(out)
    }

    /// Merges remote YouTube Music liked tracks (ordered newest-liked first by YT Music `VLLM`)
    /// so newly synced likes preserve YT Music's newest-first ordering without clobbering local likes
    /// added more recently on this device.
    pub fn merge_remote_likes(&mut self, tracks: &[Track], at_ms: i64) -> DbResult<usize> {
        let tx = self.conn.transaction()?;
        let mut inserted = 0usize;
        let total = tracks.len() as i64;
        for (idx, track) in tracks.iter().enumerate() {
            Self::upsert_song_on(&tx, track)?;
            let remote_order_ts = at_ms - (idx as i64) * 1000;
            let existing_at: Option<i64> = tx
                .query_row("SELECT at FROM liked WHERE id = ?1 LIMIT 1", params![track.id], |r| {
                    r.get(0)
                })
                .optional()?;
            match existing_at {
                None => {
                    tx.execute(
                        "INSERT INTO liked(id, at) VALUES (?1, ?2)",
                        params![track.id, remote_order_ts],
                    )?;
                    inserted += 1;
                }
                Some(cur_at) => {
                    // Repair flat/shuffled timestamps created by earlier sync passes (where multiple rows
                    // received identical `now_ms()` timestamps within the same second) while keeping
                    // genuine newer local likes (`cur_at > at_ms`) untouched at the top.
                    let looks_clobbered = cur_at <= at_ms && total > 1;
                    if looks_clobbered {
                        tx.execute(
                            "UPDATE liked SET at = ?2 WHERE id = ?1 AND at <= ?3",
                            params![track.id, remote_order_ts, at_ms],
                        )?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(inserted)
    }


    pub fn upsert_download(&mut self, item: &DownloadedTrack) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        Self::upsert_song_on(&tx, &item.track)?;
        tx.execute(
            "INSERT INTO downloads(id, file_path, size_bytes, format_label, downloaded_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
               file_path = excluded.file_path,
               size_bytes = excluded.size_bytes,
               format_label = excluded.format_label,
               downloaded_at_ms = excluded.downloaded_at_ms",
            params![
                item.track.id,
                item.file_path,
                item.size_bytes as i64,
                item.format_label,
                item.downloaded_at_ms
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_downloads(&self) -> DbResult<Vec<DownloadedTrack>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    d.file_path, d.size_bytes, d.format_label, d.downloaded_at_ms
             FROM downloads d JOIN songs s ON d.id = s.id
             ORDER BY d.downloaded_at_ms DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(DownloadedTrack {
                track: row_to_track(row)?,
                file_path: row.get(8)?,
                size_bytes: row.get::<_, i64>(9)?.max(0) as u64,
                format_label: row.get(10)?,
                downloaded_at_ms: row.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_download(&self, id: &str) -> DbResult<Option<DownloadedTrack>> {
        Ok(self
            .conn
            .query_row(
                "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                        d.file_path, d.size_bytes, d.format_label, d.downloaded_at_ms
                 FROM downloads d JOIN songs s ON d.id = s.id
                 WHERE d.id = ?1",
                params![id],
                |row| {
                    Ok(DownloadedTrack {
                        track: row_to_track(row)?,
                        file_path: row.get(8)?,
                        size_bytes: row.get::<_, i64>(9)?.max(0) as u64,
                        format_label: row.get(10)?,
                        downloaded_at_ms: row.get(11)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn remove_download(&self, id: &str) -> DbResult<()> {
        self.conn.execute("DELETE FROM downloads WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn add_local_folder(&self, path: &str, now_ms: i64) -> DbResult<()> {
        self.conn.execute(
            "INSERT INTO local_folders(path, added_at_ms, last_scan_ms, track_count)
             VALUES (?1, ?2, 0, 0)
             ON CONFLICT(path) DO NOTHING",
            params![path, now_ms],
        )?;
        Ok(())
    }

    pub fn remove_local_folder(&mut self, path: &str) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM local_tracks WHERE folder_path = ?1", params![path])?;
        tx.execute("DELETE FROM local_folders WHERE path = ?1", params![path])?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_local_folders(&self) -> DbResult<Vec<LocalFolderEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT path, added_at_ms, last_scan_ms, track_count
             FROM local_folders ORDER BY added_at_ms ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(LocalFolderEntry {
                path: row.get(0)?,
                added_at_ms: row.get(1)?,
                last_scan_ms: row.get(2)?,
                track_count: row.get::<_, i64>(3)?.max(0) as usize,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn replace_local_tracks_for_folder(
        &mut self,
        folder_path: &str,
        items: &[LocalTrackEntry],
        scanned_at_ms: i64,
    ) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM local_tracks WHERE folder_path = ?1",
            params![folder_path],
        )?;
        for item in items {
            Self::upsert_song_on(&tx, &item.track)?;
            tx.execute(
                "INSERT INTO local_tracks(
                    id, folder_path, file_path, size_bytes, modified_ms,
                    format_label, mime_type, track_number, replaygain_db
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                   folder_path = excluded.folder_path,
                   file_path = excluded.file_path,
                   size_bytes = excluded.size_bytes,
                   modified_ms = excluded.modified_ms,
                   format_label = excluded.format_label,
                   mime_type = excluded.mime_type,
                   track_number = excluded.track_number,
                   replaygain_db = excluded.replaygain_db",
                params![
                    item.track.id,
                    folder_path,
                    item.file_path,
                    item.size_bytes as i64,
                    item.modified_ms,
                    item.format_label,
                    item.mime_type,
                    i64::from(item.track_number),
                    item.replaygain_db.map(f64::from),
                ],
            )?;
        }
        tx.execute(
            "UPDATE local_folders SET last_scan_ms = ?2, track_count = ?3 WHERE path = ?1",
            params![folder_path, scanned_at_ms, items.len() as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_local_tracks(&self) -> DbResult<Vec<LocalTrackEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    l.folder_path, l.file_path, l.size_bytes, l.modified_ms,
                    l.format_label, l.mime_type, l.track_number, l.replaygain_db
             FROM local_tracks l JOIN songs s ON l.id = s.id
             ORDER BY COALESCE(s.album, ''), l.track_number ASC, s.title ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(LocalTrackEntry {
                track: row_to_track(row)?,
                folder_path: row.get(8)?,
                file_path: row.get(9)?,
                size_bytes: row.get::<_, i64>(10)?.max(0) as u64,
                modified_ms: row.get(11)?,
                format_label: row.get(12)?,
                mime_type: row.get(13)?,
                track_number: row.get::<_, i64>(14)?.max(0) as u32,
                replaygain_db: row.get::<_, Option<f64>>(15)?.map(|v| v as f32),
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_local_track(&self, id: &str) -> DbResult<Option<LocalTrackEntry>> {
        Ok(self
            .conn
            .query_row(
                "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                        l.folder_path, l.file_path, l.size_bytes, l.modified_ms,
                        l.format_label, l.mime_type, l.track_number, l.replaygain_db
                 FROM local_tracks l JOIN songs s ON l.id = s.id
                 WHERE l.id = ?1",
                params![id],
                |row| {
                    Ok(LocalTrackEntry {
                        track: row_to_track(row)?,
                        folder_path: row.get(8)?,
                        file_path: row.get(9)?,
                        size_bytes: row.get::<_, i64>(10)?.max(0) as u64,
                        modified_ms: row.get(11)?,
                        format_label: row.get(12)?,
                        mime_type: row.get(13)?,
                        track_number: row.get::<_, i64>(14)?.max(0) as u32,
                        replaygain_db: row.get::<_, Option<f64>>(15)?.map(|v| v as f32),
                    })
                },
            )
            .optional()?)
    }
    /// Import Android's earlier followed artists once, without overwriting existing Rust data.
    pub fn migrate_android_followed_artists(&mut self, artists: &[FollowedArtist]) -> DbResult<bool> {
        const MARKER: &str = "android_followed_artists_imported_v1";
        let tx = self.conn.transaction()?;
        let done: Option<String> = tx.query_row("SELECT value FROM settings WHERE key = ?1", [MARKER], |row| row.get(0)).optional()?;
        if done.is_some() {
            tx.commit()?;
            return Ok(false);
        }
        for artist in artists {
            let existing: Option<String> = tx.query_row(
                "SELECT known_release_ids FROM followed_artists WHERE browse_id = ?1",
                [&artist.browse_id], |row| row.get(0),
            ).optional()?;
            let mut known = existing.as_deref().map(decode_release_ids).unwrap_or_default();
            let mut seen: HashSet<String> = known.iter().cloned().collect();
            for id in &artist.known_release_ids {
                let trimmed = id.trim();
                if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
                    known.push(trimmed.to_string());
                }
            }
            if existing.is_some() {
                tx.execute("UPDATE followed_artists SET known_release_ids = ?2 WHERE browse_id = ?1", params![artist.browse_id, known.join("\n")])?;
            } else {
                tx.execute(
                    "INSERT INTO followed_artists (browse_id, name, thumbnail_url, known_release_ids, followed_at_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![artist.browse_id, artist.name, artist.thumbnail_url, known.join("\n"), artist.followed_at_ms],
                )?;
            }
        }
        tx.execute("INSERT INTO settings(key, value) VALUES (?1, '1')", [MARKER])?;
        tx.commit()?;
        Ok(true)
    }

    pub fn upsert_followed_artist(&self, artist: &FollowedArtist) -> DbResult<()> {
        let joined = encode_release_ids(&artist.known_release_ids);
        self.conn.execute(
            "
            INSERT INTO followed_artists (browse_id, name, thumbnail_url, known_release_ids, followed_at_ms)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(browse_id) DO UPDATE SET
                name = excluded.name,
                thumbnail_url = COALESCE(excluded.thumbnail_url, followed_artists.thumbnail_url),
                known_release_ids = CASE
                    WHEN excluded.known_release_ids != '' THEN excluded.known_release_ids
                    ELSE followed_artists.known_release_ids
                END
            ",
            params![
                artist.browse_id,
                artist.name,
                artist.thumbnail_url,
                joined,
                artist.followed_at_ms
            ],
        )?;
        Ok(())
    }

    pub fn remove_followed_artist(&self, browse_id: &str) -> DbResult<bool> {
        let changed = self.conn.execute(
            "DELETE FROM followed_artists WHERE browse_id = ?1",
            params![browse_id],
        )?;
        Ok(changed > 0)
    }

    pub fn list_followed_artists(&self) -> DbResult<Vec<FollowedArtist>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT browse_id, name, thumbnail_url, known_release_ids, followed_at_ms
            FROM followed_artists
            ORDER BY followed_at_ms DESC, name COLLATE NOCASE ASC
            ",
        )?;
        let rows = stmt.query_map([], |row| {
            let raw_ids: String = row.get(3)?;
            Ok(FollowedArtist {
                browse_id: row.get(0)?,
                name: row.get(1)?,
                thumbnail_url: row.get(2)?,
                known_release_ids: decode_release_ids(&raw_ids),
                followed_at_ms: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn update_followed_known(
        &self,
        browse_id: &str,
        known_release_ids: &[String],
    ) -> DbResult<()> {
        let joined = encode_release_ids(known_release_ids);
        self.conn.execute(
            "UPDATE followed_artists SET known_release_ids = ?2 WHERE browse_id = ?1",
            params![browse_id, joined],
        )?;
        Ok(())
    }

    pub fn save_subsonic_server(&self, cfg: &SubsonicServerConfig) -> DbResult<()> {
        self.conn.execute(
            "
            INSERT INTO subsonic_servers (slot, url, username, token, salt, server_type)
            VALUES (1, ?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(slot) DO UPDATE SET
                url = excluded.url,
                username = excluded.username,
                token = excluded.token,
                salt = excluded.salt,
                server_type = excluded.server_type
            ",
            params![cfg.url, cfg.user, cfg.token, cfg.salt, cfg.server_type],
        )?;
        Ok(())
    }

    pub fn get_subsonic_server(&self) -> DbResult<Option<SubsonicServerConfig>> {
        self.conn
            .query_row(
                "SELECT url, username, token, salt, server_type FROM subsonic_servers WHERE slot = 1",
                [],
                |row| {
                    Ok(SubsonicServerConfig {
                        url: row.get(0)?,
                        user: row.get(1)?,
                        token: row.get(2)?,
                        salt: row.get(3)?,
                        server_type: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(DbError::from)
    }

    pub fn clear_subsonic_server(&self) -> DbResult<()> {
        self.conn
            .execute("DELETE FROM subsonic_servers WHERE slot = 1", [])?;
        Ok(())
    }

    pub fn load_sync_state(&self) -> DbResult<Option<SyncStateRow>> {
        self.conn
            .query_row(
                "SELECT device_id, counter, doc_json, last_sync_ms, acked_fingerprints FROM sync_state WHERE slot = 1",
                [],
                |row| {
                    Ok(SyncStateRow {
                        device_id: row.get(0)?,
                        counter: row.get::<_, i64>(1)?.max(0) as u64,
                        doc_json: row.get(2)?,
                        last_sync_ms: row.get(3)?,
                        acked_fingerprints: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(DbError::from)
    }

    pub fn save_sync_state(&self, state: &SyncStateRow) -> DbResult<()> {
        self.conn.execute(
            "
            INSERT INTO sync_state (slot, device_id, counter, doc_json, last_sync_ms, acked_fingerprints)
            VALUES (1, ?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(slot) DO UPDATE SET
                device_id = excluded.device_id,
                counter = excluded.counter,
                doc_json = excluded.doc_json,
                last_sync_ms = excluded.last_sync_ms,
                acked_fingerprints = excluded.acked_fingerprints
            ",
            params![
                state.device_id,
                state.counter.min(i64::MAX as u64) as i64,
                state.doc_json,
                state.last_sync_ms,
                state.acked_fingerprints
            ],
        )?;
        Ok(())
    }

    pub fn clear_sync_state(&self) -> DbResult<()> {
        self.conn.execute("DELETE FROM sync_state WHERE slot = 1", [])?;
        Ok(())
    }

}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStateRow {
    pub device_id: String,
    pub counter: u64,
    pub doc_json: String,
    pub last_sync_ms: i64,
    pub acked_fingerprints: String,
}

fn encode_release_ids(ids: &[String]) -> String {
    let mut seen = HashSet::new();
    let mut kept = Vec::new();
    for id in ids {
        let trimmed = id.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            kept.push(trimmed.to_string());
        }
    }
    if kept.len() > 300 {
        kept.drain(..kept.len() - 300);
    }
    kept.join("\n")
}

fn decode_release_ids(raw: &str) -> Vec<String> {
    raw.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn row_to_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    let duration_text: Option<String> = row.get(4)?;
    let duration_ms = duration_text
        .as_deref()
        .and_then(sonora_model::parse_duration_ms);
    let is_video = row
        .get::<_, i64>("is_video")
        .map(|v| v != 0)
        .unwrap_or(false);
    Ok(Track {
        id: row.get(0)?,
        title: row.get(1)?,
        artist: row.get(2)?,
        thumbnail_url: row.get(3)?,
        duration_text,
        album_name: row.get(5)?,
        album_id: row.get(6)?,
        artist_id: row.get(7)?,
        duration_ms,
        is_explicit: false,
        queue_source: is_video.then(|| "video".to_string()),
        is_video,
    })
}

#[cfg(test)]
mod tests;
