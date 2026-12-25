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
    let doc: BackupDocument = serde_json::from_str(raw_json)
        .map_err(|e| format!("Invalid backup JSON: {e}"))?;
    validate_backup_document(&doc)?;
    Ok(doc)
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

/// Writes bytes to a sibling temporary file, fsyncs it, and atomically replaces `path`.
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("Could not create backup directory: {e}"))?;
    }
    let tmp_name = format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("sonora-backup"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    {
        let mut file = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("Could not create temporary backup file: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| format!("Could not write temporary backup file: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("Could not flush temporary backup file: {e}"))?;
    }
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp_path, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("Could not finalize backup file: {e}")
    })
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
    }
}
