use serde::{Deserialize, Serialize};
use sonora_model::Track;
use std::collections::HashSet;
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
    incoming
        .iter()
        .enumerate()
        .filter_map(|(index, id)| seen.insert(id.as_str()).then_some(index))
        .collect()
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
