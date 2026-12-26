use ring::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sonora_db::{PlayHistoryRow, PlaylistFolder, SpotifySyncLink};
use sonora_model::{FollowedArtist, Track};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use crate::sync::is_syncable_setting;

pub const BACKUP_FORMAT_MARKER: &str = "sonora-backup";
pub const BACKUP_SCHEMA_VERSION: u32 = 2;
pub const BACKUP_MIN_SUPPORTED_VERSION: u32 = 1;
pub const MAX_BACKUP_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_BACKUP_ITEMS: usize = 50_000;
pub const MAX_BACKUP_HISTORY_ITEMS: usize = 500_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupPlaylist {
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupDocument {
    pub format: String,
    pub schema_version: u32,
    pub exported_at_ms: i64,
    #[serde(default)]
    pub liked: Vec<Track>,
    #[serde(default)]
    pub liked_timestamps: BTreeMap<String, i64>,
    #[serde(default)]
    pub folders: Vec<PlaylistFolder>,
    #[serde(default)]
    pub playlists: Vec<BackupPlaylist>,
    #[serde(default)]
    pub followed_artists: Vec<FollowedArtist>,
    #[serde(default)]
    pub play_history: Vec<PlayHistoryRow>,
    #[serde(default)]
    pub spotify_syncs: Vec<SpotifySyncLink>,
    #[serde(default)]
    pub settings: Map<String, Value>,
    #[serde(default)]
    pub checksum_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupValidationSummary {
    pub schema_version: u32,
    pub liked_count: usize,
    pub folder_count: usize,
    pub playlist_count: usize,
    pub playlist_track_count: usize,
    pub followed_count: usize,
    pub play_history_count: usize,
    pub spotify_sync_count: usize,
    pub settings_count: usize,
    pub checksum_verified: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupPreviewReport {
    pub incoming: BackupValidationSummary,
    pub current_liked_count: usize,
    pub current_folder_count: usize,
    pub current_playlist_count: usize,
    pub current_followed_count: usize,
    pub current_play_history_count: usize,
    pub current_spotify_sync_count: usize,
    pub current_wrapped_minutes: i64,
    pub incoming_wrapped_minutes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRestoreReport {
    pub replace_existing: bool,
    pub liked_applied: usize,
    pub folders_applied: usize,
    pub playlists_applied: usize,
    pub playlist_tracks_applied: usize,
    pub followed_applied: usize,
    pub play_history_applied: usize,
    pub spotify_syncs_applied: usize,
    pub settings_applied: usize,
    pub skipped_duplicates: usize,
    pub pre_restore_snapshot: Option<String>,
    pub wrapped_minutes_before: i64,
    pub wrapped_minutes_after: i64,
    pub warnings: Vec<String>,
}

/// Filters arbitrary serialized config JSON to non-credential, sync-safe settings only.
pub fn sanitize_backup_settings(raw: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    if let Value::Object(map) = raw {
        for (k, v) in map {
            if is_syncable_setting(k) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// Computes a deterministic SHA-256 hex checksum over the document with `checksum_sha256` cleared.
pub fn compute_backup_checksum(doc: &BackupDocument) -> Result<String, String> {
    let mut canonical = doc.clone();
    canonical.checksum_sha256 = None;
    let bytes = serde_json::to_vec(&canonical).map_err(|e| e.to_string())?;
    let hash = digest(&SHA256, &bytes);
    Ok(hash.as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn serialize_backup(doc: &BackupDocument) -> Result<String, String> {
    let mut stamped = doc.clone();
    stamped.checksum_sha256 = None;
    let _ = validate_backup_document(&stamped)?;
    stamped.checksum_sha256 = Some(compute_backup_checksum(&stamped)?);
    let text = serde_json::to_string_pretty(&stamped).map_err(|e| e.to_string())?;
    if text.len() > MAX_BACKUP_BYTES {
        return Err("Backup exceeds maximum allowed size".into());
    }
    Ok(text)
}

pub fn parse_and_validate_backup(raw_json: &str) -> Result<BackupDocument, String> {
    if raw_json.len() > MAX_BACKUP_BYTES {
        return Err("Backup exceeds maximum allowed size".into());
    }
    let raw_value: Value = serde_json::from_str(raw_json)
        .map_err(|e| format!("Invalid backup JSON: {e}"))?;
    if let Some(android_doc) = parse_android_v1_backup(&raw_value)? {
        let _ = validate_backup_document(&android_doc)?;
        return Ok(android_doc);
    }
    let doc: BackupDocument = serde_json::from_value(raw_value)
        .map_err(|e| format!("Invalid backup JSON: {e}"))?;
    validate_backup_document(&doc)?;
    Ok(doc)
}

fn json_song_ref_to_track(val: &Value) -> Option<Track> {
    let obj = val.as_object()?;
    let id = obj.get("videoId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())?;
    let title = obj.get("title").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(id);
    let artist = obj.get("artist").and_then(Value::as_str).unwrap_or("");
    let duration_text = obj.get("durationText").and_then(Value::as_str).map(ToString::to_string);
    let duration_ms = duration_text.as_deref().and_then(sonora_model::parse_duration_ms);
    Some(Track {
        id: id.to_string(),
        title: title.to_string(),
        artist: artist.to_string(),
        artist_id: obj.get("artistId").and_then(Value::as_str).map(ToString::to_string),
        album_name: obj.get("albumName").and_then(Value::as_str).map(ToString::to_string),
        album_id: None,
        duration_ms,
        duration_text,
        thumbnail_url: obj.get("thumbnailUrl").and_then(Value::as_str).map(ToString::to_string),
        is_explicit: obj.get("explicit").and_then(Value::as_bool).unwrap_or(false),
        queue_source: None,
        is_video: false,
    })
}

/// Converts a native Android v1 backup (`{"app":"Sonora","version":1,...}`) into
/// a validated `BackupDocument` so users can restore Android exports on Windows.
fn parse_android_v1_backup(raw: &Value) -> Result<Option<BackupDocument>, String> {
    let Some(obj) = raw.as_object() else {
        return Ok(None);
    };
    if obj.get("format").and_then(Value::as_str) == Some(BACKUP_FORMAT_MARKER) {
        return Ok(None);
    }
    if obj.get("app").and_then(Value::as_str) != Some("Sonora") {
        return Ok(None);
    }
    let version = obj.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version != 1 {
        return Err(format!("Unsupported Android backup version: {version}"));
    }
    if !obj.contains_key("settings") {
        return Err("Android backup is missing settings".into());
    }
    let history_arr = obj
        .get("history")
        .and_then(Value::as_array)
        .ok_or_else(|| "Android backup is missing valid history array".to_string())?;
    let library_obj = obj
        .get("library")
        .and_then(Value::as_object)
        .ok_or_else(|| "Android backup is missing valid library object".to_string())?;

    let liked_arr = library_obj
        .get("liked")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let playlists_arr = library_obj
        .get("playlists")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let exported_at_ms = history_arr
        .iter()
        .filter_map(|r| r.get("playedAt").and_then(Value::as_i64))
        .max()
        .unwrap_or(0);

    let liked: Vec<Track> = liked_arr.iter().filter_map(json_song_ref_to_track).collect();
    let mut liked_timestamps = BTreeMap::new();
    for (idx, tr) in liked.iter().enumerate() {
        liked_timestamps.insert(tr.id.clone(), exported_at_ms.saturating_sub(idx as i64));
    }

    let mut playlists = Vec::with_capacity(playlists_arr.len());
    for (idx, pl_val) in playlists_arr.iter().enumerate() {
        let Some(pl) = pl_val.as_object() else { continue };
        let id = pl.get("id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let name = pl.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let (Some(id), Some(name)) = (id, name) else { continue };
        let tracks = pl
            .get("songs")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(json_song_ref_to_track).collect())
            .unwrap_or_default();
        let created_at = pl.get("createdAt").and_then(Value::as_i64).unwrap_or(0);
        let source = pl
            .get("spotifyId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|_| "spotify".to_string());
        playlists.push(BackupPlaylist {
            id: id.to_string(),
            name: name.to_string(),
            position: idx as i64,
            description: None,
            cover_url: pl.get("coverUrl").and_then(Value::as_str).map(ToString::to_string),
            folder_id: None,
            folder_name: None,
            source,
            owner_name: None,
            spotify_revision: pl.get("spotifyRevision").and_then(Value::as_str).map(ToString::to_string),
            pinned: false,
            pin_position: 0,
            updated_at_ms: created_at,
            tracks,
        });
    }

    let mut play_history = Vec::with_capacity(history_arr.len());
    for row in history_arr {
        let Some(track) = json_song_ref_to_track(row) else { continue };
        let Some(played_at_ms) = row.get("playedAt").and_then(Value::as_i64) else { continue };
        let heard_ms = row.get("listenedMs").and_then(Value::as_i64).map(|v| v.max(0));
        play_history.push(PlayHistoryRow {
            track,
            played_at_ms,
            heard_ms,
            origin_device: row.get("device").and_then(Value::as_str).map(ToString::to_string),
            from_account: row.get("fromAccount").and_then(Value::as_bool).unwrap_or(false),
        });
    }

    Ok(Some(BackupDocument {
        format: BACKUP_FORMAT_MARKER.into(),
        schema_version: BACKUP_SCHEMA_VERSION,
        exported_at_ms,
        liked,
        liked_timestamps,
        folders: Vec::new(),
        playlists,
        followed_artists: Vec::new(),
        play_history,
        spotify_syncs: Vec::new(),
        // Android settings use a different mobile-specific schema; preserve desktop settings intact.
        settings: Map::new(),
        checksum_sha256: None,
    }))
}

pub fn validate_backup_document(doc: &BackupDocument) -> Result<BackupValidationSummary, String> {
    if doc.format != BACKUP_FORMAT_MARKER {
        return Err("Unsupported backup format marker".into());
    }
    if !(BACKUP_MIN_SUPPORTED_VERSION..=BACKUP_SCHEMA_VERSION).contains(&doc.schema_version) {
        return Err(format!("Unsupported backup schema version: {}", doc.schema_version));
    }
    if doc.liked.len() > MAX_BACKUP_ITEMS
        || doc.folders.len() > MAX_BACKUP_ITEMS
        || doc.playlists.len() > MAX_BACKUP_ITEMS
        || doc.followed_artists.len() > MAX_BACKUP_ITEMS
        || doc.spotify_syncs.len() > MAX_BACKUP_ITEMS
        || doc.play_history.len() > MAX_BACKUP_HISTORY_ITEMS
    {
        return Err("Backup item count exceeds limit".into());
    }
    for (k, _) in &doc.settings {
        if !is_syncable_setting(k) {
            return Err(format!("Backup contains forbidden or credential setting: {k}"));
        }
    }
    let mut playlist_track_count = 0usize;
    for pl in &doc.playlists {
        if pl.id.trim().is_empty() || pl.name.trim().is_empty() {
            return Err("Backup playlist entry is missing id or name".into());
        }
        if pl.tracks.len() > MAX_BACKUP_ITEMS {
            return Err("Backup playlist track count exceeds limit".into());
        }
        playlist_track_count += pl.tracks.len();
    }
    for fld in &doc.folders {
        if fld.id.trim().is_empty() || fld.name.trim().is_empty() {
            return Err("Backup folder entry is missing id or name".into());
        }
    }
    for link in &doc.spotify_syncs {
        if link.id.trim().is_empty() || link.local_playlist_id.trim().is_empty() {
            return Err("Backup Spotify sync mapping is missing id or playlist reference".into());
        }
    }

    let mut checksum_verified = false;
    if let Some(expected) = doc.checksum_sha256.as_deref() {
        let actual = compute_backup_checksum(doc)?;
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err("Backup checksum mismatch: file may be corrupted or modified".into());
        }
        checksum_verified = true;
    }

    let mut warnings = Vec::new();
    if doc.schema_version == 1 {
        warnings.push("Legacy v1 backup: play history and Spotify sync mappings were not included in v1 exports.".into());
    }
    warnings.push("Provider logins, downloaded audio files, and local folder paths are excluded by design.".into());

    Ok(BackupValidationSummary {
        schema_version: doc.schema_version,
        liked_count: doc.liked.len(),
        folder_count: doc.folders.len(),
        playlist_count: doc.playlists.len(),
        playlist_track_count,
        followed_count: doc.followed_artists.len(),
        play_history_count: doc.play_history.len(),
        spotify_sync_count: doc.spotify_syncs.len(),
        settings_count: doc.settings.len(),
        checksum_verified,
        warnings,
    })
}

/// Computes total qualified listening minutes across a set of play history rows
/// (matching SQLite `replay_plays`: account/remote plays or local listens >= min(30s, half length)).
pub fn estimate_wrapped_minutes(rows: &[PlayHistoryRow]) -> i64 {
    let mut total_ms: i64 = 0;
    for row in rows {
        let heard = row.heard_ms.unwrap_or(0).max(0);
        let qualified = if row.from_account || row.origin_device.is_some() {
            true
        } else {
            let duration_ms = row
                .track
                .duration_ms
                .or_else(|| {
                    row.track
                        .duration_text
                        .as_deref()
                        .and_then(sonora_model::parse_duration_ms)
                })
                .unwrap_or(0);
            let threshold = if duration_ms > 0 && duration_ms < 60_000 {
                (duration_ms / 2) as i64
            } else {
                30_000
            };
            heard >= threshold
        };
        if qualified {
            total_ms += heard;
        }
    }
    total_ms / 60_000
}

use std::sync::atomic::{AtomicU64, Ordering};

static ATOMIC_WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Writes bytes to a unique sibling temporary file, fsyncs it, and atomically replaces `path`.
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("Could not create backup directory: {e}"))?;
    }
    let seq = ATOMIC_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let base_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("sonora-backup");
    let tag = format!("{}-{seq}-{nanos}", std::process::id());
    let tmp_path = path.with_file_name(format!(".{base_name}.tmp-{tag}"));
    {
        let mut file = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("Could not create temporary backup file: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| format!("Could not write temporary backup file: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("Could not flush temporary backup file: {e}"))?;
    }
    let bak_path = path.with_file_name(format!(".{base_name}.bak-{tag}"));
    let had_existing = path.exists();
    if had_existing {
        if bak_path.exists() {
            let _ = std::fs::remove_file(&bak_path);
        }
        std::fs::rename(path, &bak_path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("Could not stage existing backup file: {e}")
        })?;
    }
    if let Err(e) = std::fs::rename(&tmp_path, path) {
        if had_existing {
            let _ = std::fs::rename(&bak_path, path);
        }
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Could not finalize backup file: {e}"));
    }
    if had_existing {
        let _ = std::fs::remove_file(&bak_path);
    }
    Ok(())
}

/// Keeps at most `keep` newest `.db` snapshots in `dir`.
pub fn prune_old_snapshots(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("db"))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok()?;
            Some((modified, e.path()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_track(id: &str, title: &str, len: &str) -> Track {
        serde_json::from_value(json!({
            "id": id,
            "title": title,
            "artist": "Test Artist",
            "duration_text": len,
            "is_explicit": false
        }))
        .unwrap()
    }

    #[test]
    fn backup_v2_roundtrips_with_history_syncs_and_checksum_and_strips_credentials() {
        let raw_cfg = json!({
            "theme_mode": "Dark",
            "pure_black": true,
            "ytm_cookie": "SECRET_COOKIE",
            "spotify_sp_dc": "SECRET_SP_DC",
            "lastfm_secret": "SECRET_LFM",
            "output_device_id": "wasapi-device-1"
        });
        let settings = sanitize_backup_settings(&raw_cfg);
        assert!(!settings.contains_key("ytm_cookie"));
        assert!(!settings.contains_key("spotify_sp_dc"));
        assert!(!settings.contains_key("lastfm_secret"));
        assert!(!settings.contains_key("output_device_id"));

        let track = sample_track("vid00000001", "Starlight", "3:00");
        let mut liked_timestamps = BTreeMap::new();
        liked_timestamps.insert(track.id.clone(), 1_750_000_000_000);

        let doc = BackupDocument {
            format: BACKUP_FORMAT_MARKER.into(),
            schema_version: BACKUP_SCHEMA_VERSION,
            exported_at_ms: 1_800_000_000_000,
            liked: vec![track.clone()],
            liked_timestamps,
            folders: vec![PlaylistFolder {
                id: "fld_1".into(),
                name: "OSTs".into(),
                parent_id: None,
                position: 0,
                created_at_ms: 100,
                playlist_count: 1,
            }],
            playlists: vec![BackupPlaylist {
                id: "pl_1".into(),
                name: "Favorites".into(),
                position: 2,
                description: Some("Curated".into()),
                cover_url: Some("https://example.com/cover.jpg".into()),
                folder_id: Some("fld_1".into()),
                folder_name: Some("OSTs".into()),
                source: None,
                owner_name: None,
                spotify_revision: None,
                pinned: true,
                pin_position: 1,
                updated_at_ms: 1_790_000_000_000,
                tracks: vec![track.clone()],
            }],
            followed_artists: vec![],
            play_history: vec![
                PlayHistoryRow {
                    track: track.clone(),
                    played_at_ms: 1_700_000_000_000,
                    heard_ms: Some(180_000),
                    origin_device: None,
                    from_account: false,
                },
                PlayHistoryRow {
                    track: track.clone(),
                    played_at_ms: 1_760_000_000_000,
                    heard_ms: Some(120_000),
                    origin_device: Some("phone".into()),
                    from_account: false,
                },
            ],
            spotify_syncs: vec![SpotifySyncLink {
                id: "sp_1".into(),
                source_url: "https://open.spotify.com/playlist/abc".into(),
                title: "My Mix".into(),
                local_playlist_id: "pl_sp_1".into(),
                auto_sync: true,
                last_synced_at_ms: 1_790_000_000_000,
                track_count: 42,
                cover_url: None,
                folder_name: Some("Spotify".into()),
                owner_name: Some("Me".into()),
                revision: Some("rev1".into()),
                source_count: Some(42),
                unmatched_tracks: vec![],
            }],
            settings,
            checksum_sha256: None,
        };
        let encoded = serialize_backup(&doc).unwrap();
        let decoded = parse_and_validate_backup(&encoded).unwrap();
        let summary = validate_backup_document(&decoded).unwrap();
        assert!(summary.checksum_verified);
        assert_eq!(summary.schema_version, 2);
        assert_eq!(summary.play_history_count, 2);
        assert_eq!(summary.spotify_sync_count, 1);
        assert_eq!(summary.playlist_track_count, 1);
        assert_eq!(estimate_wrapped_minutes(&decoded.play_history), 5);
        assert_eq!(decoded.playlists[0].position, 2);
        assert_eq!(decoded.playlists[0].pin_position, 1);

        // Tampering with exported payload must fail checksum verification
        let tampered = encoded.replace("Favorites", "Corrupted");
        assert!(parse_and_validate_backup(&tampered).is_err());
    }

    #[test]
    fn backup_accepts_legacy_v1_without_checksum_or_history() {
        let v1 = r#"{
            "format": "sonora-backup",
            "schema_version": 1,
            "exported_at_ms": 1700000000000,
            "liked": [],
            "folders": [],
            "playlists": [{"id": "pl_old", "name": "Old List", "tracks": []}],
            "followed_artists": [],
            "settings": {"theme_mode": "Dark"}
        }"#;
        let doc = parse_and_validate_backup(v1).unwrap();
        let summary = validate_backup_document(&doc).unwrap();
        assert_eq!(summary.schema_version, 1);
        assert!(!summary.checksum_verified);
        assert_eq!(summary.playlist_count, 1);
        assert!(summary.warnings.iter().any(|w| w.contains("Legacy v1")));
    }

    #[test]
    fn backup_rejects_bad_marker_future_version_and_secrets() {
        let bad_marker = r#"{"format":"other","schema_version":2,"exported_at_ms":1}"#;
        assert!(parse_and_validate_backup(bad_marker).is_err());

        let bad_ver = r#"{"format":"sonora-backup","schema_version":99,"exported_at_ms":1}"#;
        assert!(parse_and_validate_backup(bad_ver).is_err());

        let secret_leak = r#"{"format":"sonora-backup","schema_version":2,"exported_at_ms":1,"settings":{"ytm_cookie":"leak"}}"#;
        assert!(parse_and_validate_backup(secret_leak).is_err());

        // Truncated and malformed JSON fail explicitly
        assert!(parse_and_validate_backup(r#"{"format":"sonora-backup","schema_version":2"#).is_err());
        assert!(parse_and_validate_backup("not-json").is_err());
    }

    #[test]
    fn android_v1_backup_converts_cleanly_and_atomic_write_preserves_target() {
        let android_json = r#"{
            "app": "Sonora",
            "version": 1,
            "settings": {"theme": "dark"},
            "history": [
                {"videoId": "vid00000001", "title": "Song A", "artist": "Artist A", "durationText": "3:00", "playedAt": 1790000000000, "listenedMs": 180000, "fromAccount": false},
                {"videoId": "vid00000002", "title": "Song B", "artist": "Artist B", "durationText": "2:00", "playedAt": 1790000060000, "listenedMs": 60000, "device": "phone"}
            ],
            "library": {
                "liked": [{"videoId": "vid00000001", "title": "Song A", "artist": "Artist A", "durationText": "3:00", "explicit": true}],
                "playlists": [{"id": "apl_1", "name": "Phone Mix", "createdAt": 1789000000000, "coverUrl": "https://example.com/p.jpg", "spotifyId": "sp123", "spotifyRevision": "rev9", "songs": [{"videoId": "vid00000002", "title": "Song B", "artist": "Artist B", "durationText": "2:00"}]}]
            }
        }"#;
        let doc = parse_and_validate_backup(android_json).expect("parse android v1");
        assert_eq!(doc.liked.len(), 1);
        assert_eq!(doc.liked[0].id, "vid00000001");
        assert!(doc.liked[0].is_explicit);
        assert_eq!(doc.playlists.len(), 1);
        assert_eq!(doc.playlists[0].name, "Phone Mix");
        assert_eq!(doc.playlists[0].source.as_deref(), Some("spotify"));
        assert_eq!(doc.playlists[0].spotify_revision.as_deref(), Some("rev9"));
        assert_eq!(doc.playlists[0].cover_url.as_deref(), Some("https://example.com/p.jpg"));
        assert_eq!(doc.play_history.len(), 2);
        assert_eq!(estimate_wrapped_minutes(&doc.play_history), 4);
        assert!(doc.settings.is_empty());

        // Reject unsupported Android versions and missing sections
        assert!(parse_and_validate_backup(r#"{"app":"Sonora","version":2,"settings":{},"history":[],"library":{}}"#).is_err());
        assert!(parse_and_validate_backup(r#"{"app":"Sonora","version":1,"settings":{}}"#).is_err());

        // Atomic write replaces existing file cleanly without leaving temp/backup files
        let dir = std::env::temp_dir().join(format!("sonora_atomic_write_{}", std::process::id()));
        let target = dir.join("backup.json");
        write_file_atomic(&target, b"first").unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "first");
        write_file_atomic(&target, b"second").unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "second");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_handles_empty_and_large_multi_year_datasets() {
        let empty = BackupDocument {
            format: BACKUP_FORMAT_MARKER.into(),
            schema_version: BACKUP_SCHEMA_VERSION,
            exported_at_ms: 1_800_000_000_000,
            liked: Vec::new(),
            liked_timestamps: BTreeMap::new(),
            folders: Vec::new(),
            playlists: Vec::new(),
            followed_artists: Vec::new(),
            play_history: Vec::new(),
            spotify_syncs: Vec::new(),
            settings: Map::new(),
            checksum_sha256: None,
        };
        let empty_json = serialize_backup(&empty).unwrap();
        let empty_parsed = parse_and_validate_backup(&empty_json).unwrap();
        let empty_summary = validate_backup_document(&empty_parsed).unwrap();
        assert!(empty_summary.checksum_verified);
        assert_eq!(empty_summary.play_history_count, 0);
        assert_eq!(estimate_wrapped_minutes(&empty_parsed.play_history), 0);

        let track = sample_track("vid00000099", "Marathon Track", "4:00");
        let rows: Vec<PlayHistoryRow> = (0..5_000)
            .map(|i| PlayHistoryRow {
                track: track.clone(),
                played_at_ms: 1_650_000_000_000 + i * 60_000,
                heard_ms: Some(120_000),
                origin_device: None,
                from_account: false,
            })
            .collect();
        let large = BackupDocument {
            play_history: rows,
            ..empty
        };
        let large_json = serialize_backup(&large).unwrap();
        let large_parsed = parse_and_validate_backup(&large_json).unwrap();
        let large_summary = validate_backup_document(&large_parsed).unwrap();
        assert!(large_summary.checksum_verified);
        assert_eq!(large_summary.play_history_count, 5_000);
        assert_eq!(estimate_wrapped_minutes(&large_parsed.play_history), 10_000);

        // Truncating mid-stream must always fail integrity parsing.
        assert!(parse_and_validate_backup(&large_json[..large_json.len() / 2]).is_err());
    }
}
