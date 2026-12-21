use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sonora_db::PlaylistFolder;
use sonora_model::{FollowedArtist, Track};

use crate::sync::is_syncable_setting;

pub const BACKUP_FORMAT_MARKER: &str = "sonora-backup";
pub const BACKUP_SCHEMA_VERSION: u32 = 1;
pub const MAX_BACKUP_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_BACKUP_ITEMS: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupPlaylist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub pinned: bool,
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
    pub folders: Vec<PlaylistFolder>,
    #[serde(default)]
    pub playlists: Vec<BackupPlaylist>,
    #[serde(default)]
    pub followed_artists: Vec<FollowedArtist>,
    #[serde(default)]
    pub settings: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupValidationSummary {
    pub schema_version: u32,
    pub liked_count: usize,
    pub folder_count: usize,
    pub playlist_count: usize,
    pub followed_count: usize,
    pub settings_count: usize,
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

pub fn serialize_backup(doc: &BackupDocument) -> Result<String, String> {
    validate_backup_document(doc)?;
    let text = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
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
    if doc.schema_version != BACKUP_SCHEMA_VERSION {
        return Err(format!("Unsupported backup schema version: {}", doc.schema_version));
    }
    if doc.liked.len() > MAX_BACKUP_ITEMS
        || doc.folders.len() > MAX_BACKUP_ITEMS
        || doc.playlists.len() > MAX_BACKUP_ITEMS
        || doc.followed_artists.len() > MAX_BACKUP_ITEMS
    {
        return Err("Backup item count exceeds limit".into());
    }
    for (k, _) in &doc.settings {
        if !is_syncable_setting(k) {
            return Err(format!("Backup contains forbidden or credential setting: {k}"));
        }
    }
    for pl in &doc.playlists {
        if pl.id.trim().is_empty() || pl.name.trim().is_empty() {
            return Err("Backup playlist entry is missing id or name".into());
        }
        if pl.tracks.len() > MAX_BACKUP_ITEMS {
            return Err("Backup playlist track count exceeds limit".into());
        }
    }
    for fld in &doc.folders {
        if fld.id.trim().is_empty() || fld.name.trim().is_empty() {
            return Err("Backup folder entry is missing id or name".into());
        }
    }
    Ok(BackupValidationSummary {
        schema_version: doc.schema_version,
        liked_count: doc.liked.len(),
        folder_count: doc.folders.len(),
        playlist_count: doc.playlists.len(),
        followed_count: doc.followed_artists.len(),
        settings_count: doc.settings.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn backup_roundtrips_and_strips_credentials() {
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

        let doc = BackupDocument {
            format: BACKUP_FORMAT_MARKER.into(),
            schema_version: BACKUP_SCHEMA_VERSION,
            exported_at_ms: 1_800_000_000_000,
            liked: vec![],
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
                description: Some("Curated".into()),
                cover_url: None,
                folder_id: Some("fld_1".into()),
                pinned: true,
                tracks: vec![],
            }],
            followed_artists: vec![],
            settings,
        };
        let encoded = serialize_backup(&doc).unwrap();
        let decoded = parse_and_validate_backup(&encoded).unwrap();
        assert_eq!(decoded, doc);
    }

    #[test]
    fn backup_rejects_bad_marker_future_version_and_secrets() {
        let bad_marker = r#"{"format":"other","schema_version":1,"exported_at_ms":1}"#;
        assert!(parse_and_validate_backup(bad_marker).is_err());

        let bad_ver = r#"{"format":"sonora-backup","schema_version":99,"exported_at_ms":1}"#;
        assert!(parse_and_validate_backup(bad_ver).is_err());

        let secret_leak = r#"{"format":"sonora-backup","schema_version":1,"exported_at_ms":1,"settings":{"ytm_cookie":"leak"}}"#;
        assert!(parse_and_validate_backup(secret_leak).is_err());
    }
}
