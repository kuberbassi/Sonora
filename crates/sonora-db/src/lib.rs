use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sonora_model::{
    DownloadedTrack, FollowedArtist, LocalFolderEntry, LocalTrackEntry, ReplayArtistCount,
    ReplayStats, ReplayTrackCount, SubsonicServerConfig, Track,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Android library playlist identity conflicts with an existing native playlist")]
    LibraryIdentityConflict,
    #[error("database integrity check failed: {0}")]
    IntegrityFailed(String),
}

pub type DbResult<T> = Result<T, DbError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistFolder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub position: i64,
    pub created_at_ms: i64,
    #[serde(default)]
    pub playlist_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub position: i64,
    pub track_count: usize,
    pub cover_url: Option<String>,
    #[serde(default)]
    pub collage_urls: Vec<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub folder_name: Option<String>,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub spotify_revision: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub pin_position: i64,
    #[serde(default)]
    pub updated_at_ms: i64,
    #[serde(default = "default_true")]
    pub is_editable: bool,
}

fn default_true() -> bool {
    true
}

pub fn is_editable_playlist_id(id: &str) -> bool {
    let trimmed = id.trim().strip_prefix("VL").unwrap_or(id.trim());
    !trimmed.is_empty()
        && trimmed != "LM"
        && trimmed != "SE"
        && !trimmed.starts_with("RD")
        && !trimmed.starts_with("OLAK")
        && !trimmed.starts_with("MPRE")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayEntry {
    pub track: Track,
    pub played_at_ms: i64,
    pub heard_ms: Option<i64>,
}

/// Full persisted listen row including sync provenance so multi-year Wrapped
/// and Replay statistics restore identically across devices and reinstalls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayHistoryRow {
    pub track: Track,
    pub played_at_ms: i64,
    #[serde(default)]
    pub heard_ms: Option<i64>,
    #[serde(default)]
    pub origin_device: Option<String>,
    #[serde(default)]
    pub from_account: bool,
}

/// Full playlist payload accepted by atomic backup restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePlaylistRecord {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub folder_name: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub spotify_revision: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub pin_position: i64,
    #[serde(default)]
    pub updated_at_ms: i64,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

/// Counts of rows inserted or updated by an atomic backup restore transaction.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreDbCounts {
    pub liked: usize,
    pub folders: usize,
    pub playlists: usize,
    pub playlist_tracks: usize,
    pub followed_artists: usize,
    pub play_history: usize,
    pub spotify_syncs: usize,
    pub skipped_duplicates: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AndroidLibraryPlaylist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AndroidLibraryLike {
    pub track: Track,
    pub liked_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AndroidLibraryProjection {
    pub likes: Vec<AndroidLibraryLike>,
    pub playlists: Vec<AndroidLibraryPlaylist>,
}

/// Positions of incoming tracks which do not already occur in the playlist.
pub fn unique_append_indices(existing: &[String], incoming: &[String]) -> Vec<usize> {
    let mut seen: HashSet<&str> = existing.iter().map(String::as_str).collect();
    incoming.iter().enumerate().filter_map(|(index, id)| seen.insert(id.as_str()).then_some(index)).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotifySyncLink {
    pub id: String,
    pub source_url: String,
    pub title: String,
    pub local_playlist_id: String,
    pub auto_sync: bool,
    pub last_synced_at_ms: i64,
    pub track_count: i64,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub folder_name: Option<String>,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub revision: Option<String>,
    #[serde(default)]
    pub source_count: Option<i64>,
    #[serde(default)]
    pub unmatched_tracks: Vec<String>,
}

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
             CREATE INDEX IF NOT EXISTS playlist_songs_by_track ON playlist_songs(playlist, id);"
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

    pub fn record_play(&mut self, track: &Track, at_ms: i64, heard_ms: Option<i64>) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        Self::record_play_on(&tx, track, at_ms, heard_ms)?;
        tx.commit()?;
        Ok(())
    }

    fn record_play_on(conn: &Connection, track: &Track, at_ms: i64, heard_ms: Option<i64>) -> DbResult<()> {
        Self::upsert_song_on(conn, track)?;
        let changed = conn.execute(
            "UPDATE plays SET heard = CASE WHEN from_account = 1 THEN ?3 WHEN ?3 IS NULL THEN heard
                ELSE MAX(COALESCE(heard, 0), ?3) END, from_account = 0 WHERE id = ?1 AND at = ?2 AND origin_device IS NULL",
            params![track.id, at_ms, heard_ms.map(|ms| ms.max(0))],
        )?;
        if changed == 0 {
            conn.execute(
                "INSERT INTO plays(id, at, heard) VALUES (?1, ?2, ?3)",
                params![track.id, at_ms, heard_ms.map(|ms| ms.max(0))],
            )?;
        }
        let threshold = track.duration_ms.or_else(||track.duration_text.as_deref().and_then(sonora_model::parse_duration_ms))
            .filter(|ms|*ms>0).map_or(30_000, |ms| (ms / 2).min(30_000));
        if heard_ms.is_some_and(|heard| heard >= threshold as i64) {
            conn.execute("DELETE FROM plays WHERE id = ?1 AND from_account = 1 AND at > ?2 - 86400000 AND at < ?2 + 86400000", params![track.id,at_ms])?;
        }
        Ok(())
    }

    /// Import the Android history once, preserving existing exact play records.
    pub fn migrate_android_history(&mut self, entries: &[PlayEntry]) -> DbResult<bool> {
        const MARKER: &str = "migration.android_history.v1";
        let tx = self.conn.transaction()?;
        let done = tx.query_row("SELECT 1 FROM settings WHERE key = ?1", [MARKER], |row| row.get::<_, i64>(0)).optional()?.is_some();
        if done { return Ok(false); }
        for entry in entries {
            Self::record_play_on(&tx, &entry.track, entry.played_at_ms, entry.heard_ms)?;
        }
        tx.execute("INSERT INTO settings(key, value) VALUES (?1, '1')", [MARKER])?;
        tx.commit()?;
        Ok(true)
    }

    /// Merges remote YT Music history tracks without duplicating plays already recorded nearby.
    pub fn merge_remote_plays(&mut self, entries: &[(Track, i64)], dedup_window_ms: i64) -> DbResult<usize> {
        let tx = self.conn.transaction()?;
        let mut inserted = 0usize;
        for (track, at_ms) in entries {
            Self::upsert_song_on(&tx, track)?;
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM replay_plays WHERE id = ?1 AND at >= ?2 - ?3 AND at <= ?2 + ?3 LIMIT 1",
                    params![track.id, at_ms, dedup_window_ms],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_none() {
                let estimated = track.duration_ms.or_else(|| track.duration_text.as_deref().and_then(sonora_model::parse_duration_ms))
                    .filter(|ms| *ms > 0).unwrap_or(180_000) as i64;
                let changed = tx.execute(
                    "UPDATE plays SET heard = ?3, from_account = 1 WHERE id = ?1 AND at = ?2 AND origin_device IS NULL AND COALESCE(from_account,0) = 0",
                    params![track.id, at_ms, estimated],
                )?;
                if changed == 0 {
                    tx.execute("INSERT INTO plays(id, at, heard, from_account) VALUES (?1, ?2, ?3, 1)", params![track.id, at_ms, estimated])?;
                }
                inserted += 1;
            }
        }
        tx.commit()?;
        Ok(inserted)
    }

    pub fn list_recent(&self, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at AS latest_at, p.heard AS latest_heard,
                    COALESCE(s.is_video, 0) AS is_video, p.rowid AS latest_rowid
             FROM plays p JOIN songs s ON p.id = s.id
             WHERE p.rowid = (SELECT q.rowid FROM plays q WHERE q.id = p.id ORDER BY q.at DESC, q.rowid DESC LIMIT 1)
             ORDER BY latest_at DESC, latest_rowid DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(PlayEntry {
                track: row_to_track(row)?,
                played_at_ms: row.get(8)?,
                heard_ms: row.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Raw chronological listen log (newest first) used by the TasteModel and DailyMixes engine.
    pub fn list_play_history(&self, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at, p.heard, COALESCE(s.is_video, 0) AS is_video, p.rowid
             FROM plays p JOIN songs s ON p.id = s.id
             ORDER BY p.at DESC, p.rowid DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(PlayEntry {
                track: row_to_track(row)?,
                played_at_ms: row.get(8)?,
                heard_ms: row.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Measured listening time by song for an acoustic listening profile.
    pub fn replay_sound_weights(&self, since_ms: i64) -> DbResult<Vec<(String, f64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, SUM(MAX(heard, 0)) / 180000.0
             FROM plays WHERE at >= ?1 AND heard > 0 GROUP BY id",
        )?;
        let rows = stmt.query_map([since_ms], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_listening_timestamps(&self) -> DbResult<Vec<i64>> {
        let mut stmt = self.conn.prepare("SELECT at FROM replay_plays ORDER BY at DESC")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn cached_track_album(&self, id: &str) -> DbResult<Option<(String, String)>> {
        Ok(self.conn.query_row(
            "SELECT album, album_id FROM songs WHERE id = ?1 AND album IS NOT NULL AND album != '' AND album_id IS NOT NULL AND album_id != ''",
            [id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?)
    }

    pub fn play_identities_since(&self, since_ms: i64) -> DbResult<Vec<(String, i64)>> {
        let mut stmt = self.conn.prepare("SELECT id, at FROM replay_plays WHERE at >= ?1")?;
        let rows = stmt.query_map([since_ms], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Only local listening events may be published back to linked devices.
    pub fn list_local_play_history(&self, since_ms: i64, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at, p.heard, COALESCE(s.is_video, 0)
             FROM plays p JOIN songs s ON p.id = s.id
             WHERE p.origin_device IS NULL AND COALESCE(p.from_account, 0) = 0 AND p.heard IS NOT NULL AND p.at >= ?1
             ORDER BY p.at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![since_ms, limit as i64], |row| Ok(PlayEntry {
            track: row_to_track(row)?, played_at_ms: row.get(8)?, heard_ms: row.get(9)?,
        }))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// The account estimates originated on this peer and may be shared inside its linked group.
    pub fn list_local_account_history(&self, since_ms: i64, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at, p.heard, COALESCE(s.is_video, 0)
             FROM plays p JOIN songs s ON p.id = s.id
             WHERE p.origin_device IS NULL AND COALESCE(p.from_account,0) = 1 AND p.at >= ?1
             ORDER BY p.at DESC LIMIT ?2"
        )?;
        let rows = stmt.query_map(params![since_ms, limit as i64], |row| Ok(PlayEntry {
            track: row_to_track(row)?, played_at_ms: row.get(8)?, heard_ms: row.get(9)?,
        }))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Account estimates are lower confidence than actual listens. Deduplicate within
    /// the same conservative day window and keep the earliest estimate consistently.
    pub fn merge_device_account_plays(&mut self, device: &str, entries: &[PlayEntry]) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        for entry in entries {
            let actual: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM replay_plays WHERE id = ?1 AND COALESCE(from_account,0) = 0 AND at > ?2 - 86400000 AND at < ?2 + 86400000)",
                params![entry.track.id, entry.played_at_ms], |row| row.get(0))?;
            if actual { continue; }
            Self::upsert_song_on(&tx, &entry.track)?;
            let existing = tx.query_row(
                "SELECT rowid, at, COALESCE(heard,0) FROM plays WHERE id = ?1 AND from_account = 1 AND at > ?2 - 86400000 AND at < ?2 + 86400000 ORDER BY at ASC LIMIT 1",
                params![entry.track.id,entry.played_at_ms], |row| Ok((row.get::<_,i64>(0)?,row.get::<_,i64>(1)?,row.get::<_,i64>(2)?))).optional()?;
            let heard = entry.heard_ms.unwrap_or(0).max(0);
            if let Some((rowid, at, previous_heard)) = existing {
                if entry.played_at_ms < at {
                    tx.execute("UPDATE plays SET at = ?2, heard = ?3, origin_device = ?4 WHERE rowid = ?1",
                        params![rowid,entry.played_at_ms,heard.max(previous_heard),device])?;
                } else if heard > previous_heard {
                    tx.execute("UPDATE plays SET heard = ?2 WHERE rowid = ?1", params![rowid,heard])?;
                }
            } else {
                tx.execute("INSERT INTO plays(id,at,heard,origin_device,from_account) VALUES (?1,?2,?3,?4,1)",
                    params![entry.track.id,entry.played_at_ms,heard,device])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Merge authenticated device history without re-publishing imported plays.
    pub fn merge_device_plays(&mut self, device: &str, entries: &[PlayEntry]) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        for entry in entries {
            let known = tx.query_row("SELECT 1 FROM songs WHERE id = ?1", [&entry.track.id], |row| row.get::<_, i64>(0)).optional()?.is_some();
            if !known { Self::upsert_song_on(&tx, &entry.track)?; }
            let changed = tx.execute(
                "UPDATE plays SET heard = MAX(COALESCE(heard, 0), ?3)
                 WHERE id = ?1 AND at = ?2 AND origin_device = ?4 AND COALESCE(from_account,0) = 0",
                params![entry.track.id, entry.played_at_ms, entry.heard_ms.unwrap_or(0).max(0), device],
            )?;
            if changed == 0 {
                tx.execute("INSERT INTO plays(id, at, heard, origin_device) VALUES (?1, ?2, ?3, ?4)",
                    params![entry.track.id, entry.played_at_ms, entry.heard_ms, device])?;
            }
            // A dated account-history approximation should not count again when the linked device supplies the actual listen.
            tx.execute("DELETE FROM plays WHERE id = ?1 AND from_account = 1 AND at > ?2 - 86400000 AND at < ?2 + 86400000", params![entry.track.id, entry.played_at_ms])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_latest_play_heard(&self, video_id: &str, heard_ms: i64) -> DbResult<()> {
        self.conn.execute(
            "UPDATE plays SET heard = ?2
             WHERE rowid = (
                 SELECT rowid FROM plays WHERE id = ?1 AND origin_device IS NULL AND from_account = 0 ORDER BY at DESC LIMIT 1
             )",
            params![video_id, heard_ms],
        )?;
        Ok(())
    }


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

    pub fn replay_stats(&self, since_ms: i64) -> DbResult<ReplayStats> {
        self.replay_stats_with_estimates(since_ms, false)
    }

    /// Replay reports measured time. Wrapped estimates otherwise untimed listens using the same fallback as Android.
    pub fn replay_stats_with_estimates(&self, since_ms: i64, estimate_missing: bool) -> DbResult<ReplayStats> {
        let estimated_duration = |length: Option<&str>| -> i64 {
            if estimate_missing { length.and_then(sonora_model::parse_duration_ms).map(|ms| ms as i64).unwrap_or(180_000) } else { 0 }
        };
        let (total_plays_i, unique_tracks_i): (i64, i64) = self.conn.query_row(
            "SELECT COUNT(*), COUNT(DISTINCT id)
             FROM replay_plays WHERE at >= ?1",
            params![since_ms],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    COUNT(*) AS cnt, COALESCE(SUM(MAX(COALESCE(p.heard, 0), 0)), 0) AS heard_sum,
                    SUM(CASE WHEN COALESCE(p.heard, 0) <= 0 THEN 1 ELSE 0 END) AS untimed
             FROM replay_plays p JOIN songs s ON p.id = s.id
             WHERE p.at >= ?1
             GROUP BY p.id
             ORDER BY cnt DESC, heard_sum DESC",
        )?;
        let mut top_tracks: Vec<ReplayTrackCount> = stmt
            .query_map(params![since_ms], |row| {
                let track = row_to_track(row)?;
                let heard: i64 = row.get(9)?;
                let untimed: i64 = row.get(10)?;
                let total_heard_ms = heard + untimed * estimated_duration(track.duration_text.as_deref());
                Ok(ReplayTrackCount {
                    track,
                    play_count: row.get::<_, i64>(8)?.max(0) as usize,
                    total_heard_ms,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        top_tracks.sort_by(|a,b| b.play_count.cmp(&a.play_count).then_with(|| b.total_heard_ms.cmp(&a.total_heard_ms)).then_with(|| a.track.id.cmp(&b.track.id)));
        top_tracks.truncate(25);

        let mut habits = sonora_model::ReplayListeningHabits::default();
        let primary_name = |raw: &str| raw.split(',').next().unwrap_or_default().split(" & ").next().unwrap_or_default().trim().to_string();
        let mut first_artist_seen = HashMap::<String, i64>::new();
        let mut first_artist_stmt = self.conn.prepare("SELECT s.artist, MIN(p.at) FROM replay_plays p JOIN songs s ON p.id = s.id GROUP BY s.artist")?;
        for row in first_artist_stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))? {
            let (artist, at) = row?;
            let key = primary_name(&artist).to_lowercase();
            if !key.is_empty() { first_artist_seen.entry(key).and_modify(|old| *old = (*old).min(at)).or_insert(at); }
        }
        habits.known_artists = first_artist_seen.len();
        if first_artist_seen.values().any(|at| *at < since_ms) {
            habits.new_artists = Some(first_artist_seen.values().filter(|at| **at >= since_ms).count());
        }
        habits.first_listens = self.conn.query_row(
            "SELECT COUNT(*) FROM (SELECT MIN(at) AS first_at FROM replay_plays GROUP BY id) WHERE first_at >= ?1",
            [since_ms], |row| row.get(0),
        )?;
        habits.repeat_plays = self.conn.query_row(
            "SELECT COALESCE(SUM(play_count), 0) FROM (
                SELECT COUNT(*) AS play_count FROM replay_plays WHERE at >= ?1 GROUP BY id HAVING COUNT(*) >= 5
            )",
            [since_ms], |row| row.get(0),
        )?;
        let mut hour_buckets = vec![0u32; 24];
        let mut total_heard_ms = 0i64;
        let mut hour_heard_ms = vec![0i64; 24];
        let mut weekday_heard_ms = vec![0i64; 7];
        let mut daily_heard_ms = std::collections::BTreeMap::new();
        let mut active_days = 0usize;
        let mut longest_streak_days = 0usize;
        let mut cur_streak = 0usize;
        let mut prev_day: Option<i64> = None;
        let mut time_stmt = self.conn.prepare(
            "SELECT CAST(strftime('%H', at / 1000, 'unixepoch', 'localtime') AS INTEGER),
                    CAST(julianday(date(p.at / 1000, 'unixepoch', 'localtime')) AS INTEGER),
                    p.at, p.heard, s.length,
                    CAST(strftime('%w', p.at / 1000, 'unixepoch', 'localtime') AS INTEGER),
                    date(p.at / 1000, 'unixepoch', 'localtime'), COALESCE(p.from_account, 0)
             FROM replay_plays p LEFT JOIN songs s ON p.id = s.id
             WHERE p.at >= ?1
             ORDER BY p.at ASC",
        )?;
        let time_rows = time_stmt.query_map(params![since_ms], |row| {
            Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, Option<i64>>(1)?,
                row.get::<_, i64>(2)?, row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<String>>(4)?, row.get::<_, Option<i64>>(5)?, row.get::<_, Option<String>>(6)?, row.get::<_, i64>(7)?))
        })?;
        let mut last_session_end: Option<i64> = None;
        for r in time_rows {
            let (hr_opt, day_opt, at, heard, length, weekday, date, from_account) = r?;
            let estimated_ms = heard.filter(|ms| *ms > 0).unwrap_or_else(|| estimated_duration(length.as_deref()));
            total_heard_ms += estimated_ms;
            if let Some(weekday) = weekday.filter(|day| (0..7).contains(day)) {
                weekday_heard_ms[((weekday + 6) % 7) as usize] += estimated_ms;
            }
            if let Some(date) = date {
                *daily_heard_ms.entry(date).or_insert(0) += estimated_ms;
            }
            if matches!(weekday, Some(0 | 6)) { habits.weekend_plays += 1; }
            if last_session_end.is_none_or(|end| at.saturating_sub(end) >= 30 * 60_000) {
                habits.sessions += 1;
            }
            let heard_ms = if from_account != 0 { 0 } else { heard.unwrap_or(0).max(0) };
            habits.measured_listening_ms += heard_ms;
            last_session_end = Some(last_session_end.unwrap_or(at).max(at.saturating_add(heard_ms)));
            if heard_ms > 0 {
                habits.timed_plays += 1;
                if heard_ms < 30_000 { habits.skipped_plays += 1; }
                if let Some(duration) = length.as_deref().and_then(sonora_model::parse_duration_ms) {
                    if duration > 0 && (heard_ms as u64 >= duration * 8 / 10 || heard_ms as u64 >= duration.saturating_sub(15_000)) {
                        habits.finished_plays += 1;
                    }
                }
            }
            if let Some(hr) = hr_opt
                && (0..24).contains(&hr)
            {
                hour_buckets[hr as usize] += 1;
                hour_heard_ms[hr as usize] += estimated_ms;
            }
            if let Some(day) = day_opt {
                match prev_day {
                    None => {
                        active_days = 1;
                        cur_streak = 1;
                        longest_streak_days = 1;
                    }
                    Some(prev) if day != prev => {
                        active_days += 1;
                        if day == prev + 1 {
                            cur_streak += 1;
                        } else {
                            cur_streak = 1;
                        }
                        longest_streak_days = longest_streak_days.max(cur_streak);
                    }
                    Some(_) => {}
                }
                prev_day = Some(day);
            }
        }

        let mut agg_stmt = self.conn.prepare(
            "SELECT s.artist, s.artist_id, s.cover, s.album, s.album_id, COUNT(*) AS cnt,
                    COALESCE(SUM(MAX(COALESCE(p.heard, 0), 0)), 0),
                    SUM(CASE WHEN COALESCE(p.heard, 0) <= 0 THEN 1 ELSE 0 END), s.length
             FROM replay_plays p JOIN songs s ON p.id = s.id
             WHERE p.at >= ?1
             GROUP BY p.id",
        )?;
        let mut primary_artist_counts: HashMap<String, usize> = HashMap::new();
        let mut artist_counts: HashMap<String, (Option<String>, usize, Option<String>, i64)> = HashMap::new();
        let mut album_counts: HashMap<String, (Option<String>, String, Option<String>, usize, i64)> = HashMap::new();
        let agg_rows = agg_stmt.query_map(params![since_ms], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?.max(0) as usize,
                row.get::<_, i64>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })?;
        for r in agg_rows {
            let (artist_raw, artist_id, cover, album_opt, album_id, cnt, heard_sum, untimed, length) = r?;
            let heard_sum = heard_sum + untimed * estimated_duration(length.as_deref());
            let artist = primary_name(&artist_raw);
            if !artist.is_empty() {
                *primary_artist_counts.entry(artist.to_lowercase()).or_default() += cnt;
                let entry = artist_counts
                    .entry(artist)
                    .or_insert_with(|| (artist_id.clone(), 0, cover.clone(), 0));
                entry.1 += cnt;
                entry.3 += heard_sum;
                if entry.0.is_none() {
                    entry.0 = artist_id.clone();
                }
                if entry.2.is_none() {
                    entry.2 = cover.clone();
                }
            }
            if let Some(alb) = album_opt.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                let entry = album_counts
                    .entry(alb)
                    .or_insert_with(|| (album_id.clone(), artist_raw.clone(), cover.clone(), 0, 0));
                entry.3 += cnt;
                entry.4 += heard_sum;
                if entry.0.is_none() {
                    entry.0 = album_id.clone();
                }
                if entry.2.is_none() {
                    entry.2 = cover.clone();
                }
            }
        }
        let mut primary_counts: Vec<_> = primary_artist_counts.into_values().collect();
        primary_counts.sort_unstable_by(|a, b| b.cmp(a));
        habits.top_artist_plays = primary_counts.into_iter().take(5).sum();
        let unique_artists = artist_counts.len();
        let mut top_artists: Vec<ReplayArtistCount> = artist_counts
            .into_iter()
            .map(|(artist, (artist_id, play_count, thumbnail_url, total_heard_ms))| ReplayArtistCount {
                artist,
                artist_id,
                play_count,
                thumbnail_url,
                total_heard_ms,
            })
            .collect();
        top_artists.sort_by(|a, b| b.play_count.cmp(&a.play_count).then_with(|| b.total_heard_ms.cmp(&a.total_heard_ms)).then_with(|| a.artist.cmp(&b.artist)));
        top_artists.truncate(25);

        let unique_albums = album_counts.len();
        let mut top_albums: Vec<sonora_model::ReplayAlbumCount> = album_counts
            .into_iter()
            .map(|(title, (album_id, artist, thumbnail_url, play_count, total_heard_ms))| sonora_model::ReplayAlbumCount {
                title,
                album_id,
                artist,
                thumbnail_url,
                play_count,
                total_heard_ms,
            })
            .collect();
        top_albums.sort_by(|a, b| b.play_count.cmp(&a.play_count).then_with(|| b.total_heard_ms.cmp(&a.total_heard_ms)).then_with(|| a.title.cmp(&b.title)));
        top_albums.truncate(25);

        Ok(ReplayStats {
            total_plays: total_plays_i.max(0) as usize,
            unique_tracks: unique_tracks_i.max(0) as usize,
            unique_artists,
            active_days,
            longest_streak_days,
            total_heard_ms,
            hour_buckets,
            hour_heard_ms,
            weekday_heard_ms,
            daily_heard_ms,
            unique_albums,
            top_tracks,
            top_artists,
            top_albums,
            habits,
            engine: None,
        })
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

    /// Runs SQLite PRAGMA integrity_check and returns an error if any page or index is corrupt.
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
        if dest.exists() {
            let _ = std::fs::remove_file(dest);
        }
        if let Err(e) = std::fs::rename(&tmp, dest) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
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
mod tests {
    use super::*;

    fn sample_track(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: "Unknown Brain, Chris Linton".into(),
            artist_id: Some("UCartist1".into()),
            album_name: Some("NCS".into()),
            album_id: Some("MPREb_1".into()),
            duration_ms: Some(185_000),
            duration_text: Some("3:05".into()),
            thumbnail_url: Some(format!("https://lh3.googleusercontent.com/{id}=w544-h544-l90-rj")),
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[test]
    fn legacy_follow_migration_is_atomic_idempotent_and_preserves_existing_rows() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let artist = |id: &str, name: &str| FollowedArtist {
            browse_id: id.into(), name: name.into(), thumbnail_url: None,
            known_release_ids: vec!["release-1".into()], followed_at_ms: 123,
        };
        let mut existing = artist("existing", "Rust");
        existing.known_release_ids = vec!["rust-release".into()];
        db.upsert_followed_artist(&existing).unwrap();
        db.conn.execute_batch("CREATE TRIGGER fail_follow_import BEFORE INSERT ON followed_artists WHEN NEW.browse_id = 'fail' BEGIN SELECT RAISE(ABORT, 'test failure'); END;").unwrap();
        assert!(db.migrate_android_followed_artists(&[artist("new", "New"), artist("fail", "Fail")]).is_err());
        assert_eq!(db.list_followed_artists().unwrap().len(), 1);
        db.conn.execute_batch("DROP TRIGGER fail_follow_import;").unwrap();
        assert_eq!(db.migrate_android_followed_artists(&[artist("existing", "Old"), artist("new", "New")]).unwrap(), true);
        let entries = db.list_followed_artists().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries.iter().find(|a| a.browse_id == "existing").unwrap().name, "Rust");
        assert_eq!(entries.iter().find(|a| a.browse_id == "existing").unwrap().known_release_ids, vec!["rust-release", "release-1"]);
        assert_eq!(entries.iter().find(|a| a.browse_id == "new").unwrap().followed_at_ms, 123);
        db.remove_followed_artist("new").unwrap();
        assert_eq!(db.migrate_android_followed_artists(&[artist("new", "New")]).unwrap(), false);
        assert_eq!(db.list_followed_artists().unwrap().len(), 1);
    }

    #[test]
    fn migrates_legacy_schema_without_new_columns() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE songs(id TEXT PRIMARY KEY, title TEXT NOT NULL, artist TEXT NOT NULL, cover TEXT, length TEXT);
             CREATE TABLE liked(id TEXT PRIMARY KEY, at INTEGER NOT NULL);
             CREATE TABLE plays(id TEXT NOT NULL, at INTEGER NOT NULL);
             CREATE TABLE playlists(id TEXT PRIMARY KEY, name TEXT NOT NULL, position INTEGER NOT NULL);
             CREATE TABLE playlist_songs(playlist TEXT NOT NULL, position INTEGER NOT NULL, id TEXT NOT NULL);
             CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO songs VALUES('v1', 'Old Song', 'Artist', NULL, '2:50');
             INSERT INTO plays VALUES('v1', 1000);",
        )
        .unwrap();

        let db = SonoraDb::init(conn).unwrap();
        let recent = db.list_recent(10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].track.title, "Old Song");
        assert_eq!(recent[0].heard_ms, None);
    }

    #[test]
    fn delayed_play_update_targets_original_listen() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "Superhero");
        db.record_play(&track, 1000, Some(30_000)).unwrap();
        db.record_play(&track, 2000, Some(5000)).unwrap();
        db.record_play(&track, 1000, Some(90_000)).unwrap();
        db.record_play(&track, 1000, Some(40_000)).unwrap();
        let rows = db.list_play_history(10).unwrap();
        assert_eq!(rows[0].heard_ms, Some(5000));
        assert_eq!(rows[1].heard_ms, Some(90_000));
        db.record_play(&track, 1000, Some(30_000)).unwrap();
        assert_eq!(db.list_play_history(10).unwrap().len(), 2);
        assert_eq!(db.list_recent(10).unwrap()[0].heard_ms, Some(5000));
    }

    #[test]
    fn android_history_migration_preserves_existing_and_is_idempotent() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "Superhero");
        db.record_play(&track, 1000, Some(90_000)).unwrap();
        let entries = vec![
            PlayEntry { track: track.clone(), played_at_ms: 1000, heard_ms: Some(30_000) },
            PlayEntry { track, played_at_ms: 2000, heard_ms: Some(40_000) },
        ];
        assert!(db.migrate_android_history(&entries).unwrap());
        assert!(!db.migrate_android_history(&entries).unwrap());
        let rows = db.list_play_history(10).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].heard_ms, Some(90_000));
    }

    #[test]
    fn imported_device_plays_are_idempotent_and_never_exported_as_local() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "Superhero");
        db.record_play(&track, 1000, Some(30_000)).unwrap();
        let entry = PlayEntry { track: track.clone(), played_at_ms: 1000, heard_ms: Some(90_000) };
        db.merge_device_plays("phone", &[entry.clone()]).unwrap();
        db.merge_device_plays("phone", &[PlayEntry { heard_ms: Some(40_000), ..entry }]).unwrap();
        db.record_play(&track, 1000, Some(50_000)).unwrap();
        assert_eq!(db.list_play_history(10).unwrap().len(), 2);
        let local = db.list_local_play_history(0, 10).unwrap();
        assert_eq!(local.len(), 1);
        assert_eq!(local[0].heard_ms, Some(50_000));
    }

    #[test]
    fn linked_history_replaces_account_echo_with_measured_play() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("echo", "A song");
        db.merge_remote_plays(&[(track.clone(), 1000)], 0).unwrap();
        db.merge_device_plays("phone", &[PlayEntry { track, played_at_ms: 3000, heard_ms: Some(93_000) }]).unwrap();
        let stats = db.replay_stats(0).unwrap();
        assert_eq!(stats.total_plays, 1);
        assert_eq!(stats.total_heard_ms, 93_000);
        assert_eq!(stats.active_days, 1);
        assert!(db.list_local_play_history(0, 10).unwrap().is_empty());
    }

    #[test]
    fn android_library_projection_preserves_native_rows_and_playlist_order() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let a = sample_track("songA", "A");
        let b = sample_track("songB", "B");
        let c = sample_track("songC", "C");
        db.create_playlist("native", "Native").unwrap();
        db.add_to_playlist("native", &c).unwrap();
        db.set_liked(&c, true, 10).unwrap();
        let mut projection = AndroidLibraryProjection {
            likes: vec![AndroidLibraryLike { track: a.clone(), liked_at_ms: 20 }],
            playlists: vec![AndroidLibraryPlaylist { id: "phone".into(), name: "Phone".into(), tracks: vec![b.clone(), a.clone()] }],
        };
        db.project_android_library(&projection).unwrap();
        db.project_android_library(&projection).unwrap();
        assert_eq!(db.list_playlist_tracks("phone").unwrap().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["songB", "songA"]);
        let conflict = AndroidLibraryProjection { likes: vec![], playlists: vec![AndroidLibraryPlaylist { id: "native".into(), name: "Conflict".into(), tracks: vec![a.clone()] }] };
        assert!(matches!(db.project_android_library(&conflict), Err(DbError::LibraryIdentityConflict)));
        assert_eq!(db.list_playlist_tracks("phone").unwrap().len(), 2);
        assert_eq!(db.list_playlist_tracks("native").unwrap()[0].id, "songC");
        projection.playlists[0].tracks = vec![a.clone(), b];
        projection.playlists[0].name = "Renamed".into();
        projection.likes.clear();
        db.project_android_library(&projection).unwrap();
        assert_eq!(db.list_playlist_tracks("phone").unwrap()[0].id, "songA");
        assert_eq!(db.list_liked().unwrap().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["songC"]);
        projection.playlists.clear();
        db.project_android_library(&projection).unwrap();
        assert_eq!(db.list_playlists().unwrap().len(), 1);
        assert_eq!(db.list_playlist_tracks("native").unwrap()[0].id, "songC");
        db.add_to_playlist("native", &c).unwrap();
        assert_eq!(db.list_playlist_tracks("native").unwrap().len(), 1);
    }

    #[test]
    fn playlist_append_preserves_first_occurrence_and_order() {
        let existing = vec!["a".into()];
        let incoming = vec!["a".into(), "b".into(), "b".into(), "c".into()];
        assert_eq!(unique_append_indices(&existing, &incoming), vec![1, 3]);
    }

    #[test]
    fn replay_qualifies_listens_and_merges_shared_account_estimates() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "A");
        db.record_play(&track, 1000, None).unwrap();
        db.record_play(&track, 2000, Some(5000)).unwrap();
        assert_eq!(db.replay_stats(0).unwrap().total_plays,0);
        let estimate = PlayEntry { track:track.clone(), played_at_ms:3000, heard_ms:Some(180_000) };
        db.merge_device_account_plays("phone",&[estimate.clone()]).unwrap();
        db.merge_device_account_plays("phone",&[estimate]).unwrap();
        assert_eq!(db.replay_stats(0).unwrap().total_plays,1);
        db.merge_device_plays("phone",&[PlayEntry {track,played_at_ms:4000,heard_ms:Some(90_000)}]).unwrap();
        let stats = db.replay_stats(0).unwrap();
        assert_eq!(stats.total_plays,1);
        assert_eq!(stats.total_heard_ms,90_000);
    }

    #[test]
    fn manages_liked_playlists_and_deduplicated_history() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let a = sample_track("songA", "Superhero");
        let b = sample_track("songB", "Afterlight");

        db.set_liked(&a, true, 100).unwrap();
        db.set_liked(&b, true, 200).unwrap();
        assert_eq!(db.list_liked().unwrap().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["songB", "songA"]);

        db.set_liked(&b, false, 300).unwrap();
        assert!(db.liked_ids().unwrap().contains("songA"));
        assert!(!db.liked_ids().unwrap().contains("songB"));

        db.record_play(&a, 10_000, Some(95_000)).unwrap();
        let added = db
            .merge_remote_plays(&[(a.clone(), 12_000), (b.clone(), 20_000)], 60_000)
            .unwrap();
        assert_eq!(added, 1);
        assert_eq!(db.list_recent(10).unwrap().len(), 2);

        let stats = db.replay_stats(0).unwrap();
        assert_eq!(stats.total_plays, 2);
        assert_eq!(stats.unique_tracks, 2);
        assert_eq!(stats.unique_artists, 1);
        assert_eq!(stats.unique_albums, 1);
        assert_eq!(stats.hour_heard_ms.iter().sum::<i64>(), stats.total_heard_ms);
        assert_eq!(stats.weekday_heard_ms.iter().sum::<i64>(), stats.total_heard_ms);
        assert_eq!(stats.daily_heard_ms.values().sum::<i64>(), stats.total_heard_ms);
        assert_eq!(stats.top_artists[0].artist, "Unknown Brain");
        assert_eq!(stats.top_artists[0].total_heard_ms, stats.total_heard_ms);
        assert_eq!(stats.active_days, 1);
        assert_eq!(stats.longest_streak_days, 1);
        assert_eq!(stats.hour_buckets.len(), 24);
        assert_eq!(stats.hour_buckets.iter().sum::<u32>(), 2);
        assert_eq!(stats.habits.first_listens, 2);
        assert_eq!(stats.habits.timed_plays, 1);
        assert_eq!(stats.habits.measured_listening_ms, 95_000);
        assert_eq!(stats.total_heard_ms, 280_000);
        let wrapped = db.replay_stats_with_estimates(0, true).unwrap();
        assert_eq!(wrapped.total_heard_ms, 280_000);
        assert_eq!(wrapped.hour_heard_ms.iter().sum::<i64>(), wrapped.total_heard_ms);
        assert_eq!(stats.habits.sessions, 1);
        assert_eq!(stats.top_albums.first().map(|a| a.title.as_str()), Some("NCS"));

        db.create_playlist("pl1", "Gym").unwrap();
        db.add_to_playlist("pl1", &a).unwrap();
        db.add_to_playlist("pl1", &b).unwrap();
        let pls = db.list_playlists().unwrap();
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].track_count, 2);
        assert_eq!(pls[0].cover_url.as_deref(), a.thumbnail_url.as_deref());

        db.replace_playlist_tracks("pl1", &[b.clone()]).unwrap();
        assert_eq!(db.list_playlist_tracks("pl1").unwrap().len(), 1);

        db.upsert_spotify_sync(&SpotifySyncLink {
            id: "sp1".into(),
            source_url: "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M".into(),
            title: "Today's Top Hits".into(),
            local_playlist_id: "pl1".into(),
            auto_sync: true,
            last_synced_at_ms: 55_000,
            track_count: 50,
            cover_url: None,
            folder_name: None,
            owner_name: None,
            revision: None,
            source_count: Some(52),
            unmatched_tracks: vec!["Missing track - Artist".into()],
        })
        .unwrap();
        assert_eq!(db.list_spotify_syncs().unwrap().len(), 1);

        let local_item = LocalTrackEntry {
            track: Track {
                id: "local_deadbeef".into(),
                title: "Master Take".into(),
                artist: "Studio Artist".into(),
                artist_id: None,
                album_name: Some("Masters Vol 1".into()),
                album_id: None,
                duration_ms: Some(212_000),
                duration_text: Some("3:32".into()),
                thumbnail_url: None,
                is_explicit: false,
                queue_source: Some("local".into()),
                is_video: false,
            },
            folder_path: "C:\\Music".into(),
            file_path: "C:\\Music\\01.flac".into(),
            size_bytes: 42_000_000,
            modified_ms: 99_000,
            format_label: "FLAC · 24-bit · 96 kHz · Stereo".into(),
            mime_type: "audio/flac".into(),
            track_number: 1,
            replaygain_db: Some(-4.2),
        };
        db.add_local_folder("C:\\Music", 1000).unwrap();
        db.replace_local_tracks_for_folder("C:\\Music", &[local_item], 2000)
            .unwrap();
        assert_eq!(db.list_local_folders().unwrap()[0].track_count, 1);
        assert_eq!(db.list_local_tracks().unwrap().len(), 1);
        assert!(db.get_local_track("local_deadbeef").unwrap().is_some());
        db.remove_local_folder("C:\\Music").unwrap();
        assert!(db.list_local_tracks().unwrap().is_empty());
    }

    #[test]
    fn followed_artists_and_subsonic_server_roundtrip() {
        let db = SonoraDb::open_in_memory().unwrap();
        let artist = FollowedArtist {
            browse_id: "UCartist1".into(),
            name: "Karan Aujla".into(),
            thumbnail_url: Some("https://img.example/a.jpg".into()),
            known_release_ids: vec!["MPREb_1".into(), "MPREb_2".into()],
            followed_at_ms: 123_456,
        };
        db.upsert_followed_artist(&artist).unwrap();
        let listed = db.list_followed_artists().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].known_release_ids, vec!["MPREb_1", "MPREb_2"]);

        db.update_followed_known("UCartist1", &["MPREb_1".into(), "MPREb_3".into()])
            .unwrap();
        assert_eq!(
            db.list_followed_artists().unwrap()[0].known_release_ids,
            vec!["MPREb_1", "MPREb_3"]
        );
        assert!(db.remove_followed_artist("UCartist1").unwrap());
        assert!(db.list_followed_artists().unwrap().is_empty());

        let cfg = SubsonicServerConfig {
            url: "https://navidrome.example".into(),
            user: "kuber".into(),
            token: "deadbeef".into(),
            salt: "salty".into(),
            server_type: Some("navidrome".into()),
        };
        db.save_subsonic_server(&cfg).unwrap();
        assert_eq!(db.get_subsonic_server().unwrap(), Some(cfg));
        db.clear_subsonic_server().unwrap();
        assert!(db.get_subsonic_server().unwrap().is_none());
    }

    #[test]
    fn spotify_playlist_folders_pins_reorder_and_metadata_roundtrip() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let t1 = sample_track("t1", "Alpha");
        let t2 = sample_track("t2", "Beta");
        let t3 = sample_track("t3", "Gamma");

        db.create_playlist_folder("f_root", "Root Folder", None, 100)
            .unwrap();
        db.create_playlist_folder("f_sub", "Anime OSTs", Some("f_root"), 110)
            .unwrap();
        db.create_playlist("p1", "List One").unwrap();
        db.create_playlist("p2", "List Two").unwrap();
        db.create_playlist("OLAK5uy_ost", "Album Not Editable").unwrap();

        db.move_playlist_to_folder("p1", Some("f_sub"), 200).unwrap();
        db.update_playlist_details(
            "p1",
            Some("List One Renamed"),
            Some("My curated OST rotation"),
            Some("https://img.example/cover.jpg"),
            210,
        )
        .unwrap();
        assert_eq!(
            db.add_tracks_to_playlist("p1", &[t1.clone(), t2.clone(), t1.clone()], true, 220)
                .unwrap(),
            2
        );
        db.add_tracks_to_playlist("p1", &[t3.clone()], true, 230)
            .unwrap();
        db.reorder_playlist_tracks("p1", 2, 0, 240).unwrap();
        assert_eq!(
            db.list_playlist_tracks("p1")
                .unwrap()
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["t3", "t1", "t2"]
        );

        db.duplicate_playlist("p1", "p1_copy", "List One Copy", 250)
            .unwrap();
        assert_eq!(db.list_playlist_tracks("p1_copy").unwrap().len(), 3);
        assert_eq!(
            db.remove_tracks_from_playlist("p1_copy", &[0, 2], 260)
                .unwrap(),
            2
        );
        assert_eq!(db.list_playlist_tracks("p1_copy").unwrap()[0].id, "t1");

        db.set_playlist_pinned("p2", true, 270).unwrap();
        db.reorder_playlists(&["p1_copy".into(), "p1".into(), "p2".into()], 280)
            .unwrap();
        let lists = db.list_playlists().unwrap();
        // Pinned playlist always comes first regardless of base position.
        assert_eq!(lists[0].id, "p2");
        assert!(lists[0].pinned);
        let p1 = lists.iter().find(|p| p.id == "p1").unwrap();
        assert_eq!(p1.name, "List One Renamed");
        assert_eq!(p1.description.as_deref(), Some("My curated OST rotation"));
        assert_eq!(p1.folder_name.as_deref(), Some("Anime OSTs"));
        assert!(p1.is_editable);
        let olak = lists.iter().find(|p| p.id == "OLAK5uy_ost").unwrap();
        assert!(!olak.is_editable);

        db.rename_playlist_folder("f_sub", "Film & Anime OSTs")
            .unwrap();
        assert_eq!(
            db.list_playlists()
                .unwrap()
                .iter()
                .find(|p| p.id == "p1")
                .unwrap()
                .folder_name
                .as_deref(),
            Some("Film & Anime OSTs")
        );
        // Deleting child folder promotes playlists up to parent folder without deleting them.
        db.delete_playlist_folder("f_sub").unwrap();
        let p1_after = db
            .list_playlists()
            .unwrap()
            .into_iter()
            .find(|p| p.id == "p1")
            .unwrap();
        assert_eq!(p1_after.folder_id.as_deref(), Some("f_root"));
        assert_eq!(p1_after.folder_name.as_deref(), Some("Root Folder"));
        assert_eq!(db.list_playlist_folders().unwrap().len(), 1);
    }
}
