use super::*;

#[derive(Debug, Deserialize)]
pub(super) struct PlayTracksArgs {
    pub(super) tracks: Vec<Track>,
    #[serde(default)]
    pub(super) start_index: usize,
    pub(super) origin_playlist_id: Option<String>,
    #[serde(default)]
    pub(super) smart_available: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct TracksArg {
    pub(super) tracks: Vec<Track>,
}

#[derive(Debug, Deserialize)]
pub(super) struct IndexArg {
    pub(super) index: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct MoveArg {
    pub(super) from: usize,
    pub(super) to: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct BoolArg {
    #[serde(default)]
    pub(super) auto_advance: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct PositionArg {
    pub(super) position_ms: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct SeedArg {
    #[serde(default = "default_seed")]
    pub(super) seed: u64,
}

pub(super) fn default_seed() -> u64 {
    now_ms().unsigned_abs()
}

#[derive(Debug, Deserialize)]
pub(super) struct QueryArg {
    pub(super) query: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct PodcastQueryArg {
    pub(super) query: String,
    #[serde(default)]
    pub(super) country: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct BrowseArg {
    pub(super) browse_id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct LyricsArg {
    pub(super) video_id: Option<String>,
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) album: Option<String>,
    pub(super) duration_s: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(super) struct StreamArg {
    pub(super) video_id: String,
    pub(super) title: Option<String>,
    pub(super) artist: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct StreamPoTokenArg {
    pub(super) video_id: String,
    pub(super) title: Option<String>,
    pub(super) artist: Option<String>,
    pub(super) player_po_token: Option<String>,
    pub(super) streaming_po_token: Option<String>,
    pub(super) visitor_data: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SetLikeArg {
    pub(super) track: Track,
    pub(super) liked: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct PathArg {
    pub(super) path: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct SinceArg {
    pub(super) since_ms: i64,
}

#[derive(Debug, Deserialize)]
pub(super) struct StatusArg {
    pub(super) status: PlaybackStatus,
    pub(super) position_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SleepTimerArg {
    pub(super) mode: String,
    pub(super) minutes: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PreloadEvalArg {
    #[serde(default)]
    pub(super) unmetered: bool,
    #[serde(default)]
    pub(super) boost: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct OriginImpressionArg {
    pub(super) origin_key: String,
    #[serde(default)]
    pub(super) started: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct RecordTraitsArg {
    pub(super) video_id: String,
    pub(super) traits: SongTraits,
}

#[derive(Debug, Deserialize)]
pub(super) struct VideoIdArg {
    pub(super) video_id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct PlanAutomixArg {
    pub(super) duration_ms: i64,
    #[serde(default)]
    pub(super) ending: Option<Ending>,
    #[serde(default)]
    pub(super) opening: Option<Opening>,
    #[serde(default)]
    pub(super) options: AutomixOptions,
}

#[derive(Debug, Deserialize)]
pub(super) struct SmartDownloadsEvalArg {
    #[serde(default)]
    pub(super) mix_tracks: Vec<Vec<Track>>,
    #[serde(default = "default_smart_limit")]
    pub(super) limit: usize,
    #[serde(default)]
    pub(super) hide_explicit: bool,
}

pub(super) fn default_smart_limit() -> usize {
    50
}

#[derive(Debug, Deserialize)]
pub(super) struct DownloadPlaybackArg {
    pub(super) track_id: String,
    pub(super) choice: DownloadedPlayback,
    #[serde(default)]
    pub(super) online: bool,
    #[serde(default)]
    pub(super) metered: bool,
    #[serde(default)]
    pub(super) only_if_better: bool,
    #[serde(default)]
    pub(super) best_stream_kbps: u32,
}

#[derive(Debug, Deserialize)]
pub(super) struct AutoEqSearchArg {
    pub(super) query: String,
    #[serde(default = "default_autoeq_limit")]
    pub(super) limit: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct RecordPlayArg {
    pub(super) track: Track,
    pub(super) played_at_ms: Option<i64>,
    pub(super) heard_ms: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ListenOutcomeArg {
    pub(super) track: Track,
    pub(super) heard_ms: i64,
    pub(super) played_at_ms: Option<i64>,
    pub(super) length_ms: Option<i64>,
    #[serde(default)]
    pub(super) from_autoplay: bool,
    #[serde(default)]
    pub(super) upcoming_autoplay: Vec<Track>,
}

pub(super) fn default_autoeq_limit() -> usize {
    60
}

#[derive(Debug, Deserialize)]
pub(super) struct ShowIdArg {
    pub(super) show_id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct TokenArg {
    pub(super) continuation_token: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct ImportFollowedArtistsArg {
    pub(super) artists: Vec<sonora_model::FollowedArtist>,
}

#[derive(Debug, Deserialize)]
pub(super) struct UpdateFollowedKnownArg {
    pub(super) browse_id: String,
    pub(super) known_release_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct FollowArtistArg {
    pub(super) browse_id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) thumbnail_url: Option<String>,
    #[serde(default)]
    pub(super) known_release_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SubsonicConnectArg {
    pub(super) address: String,
    pub(super) user: String,
    #[serde(default)]
    pub(super) password: String,
}

pub(super) fn default_subsonic_list_type() -> String {
    "newest".to_string()
}

pub(super) fn default_subsonic_size() -> usize {
    40
}

pub(super) fn default_subsonic_cover_size() -> u32 {
    600
}

pub(super) fn default_one_usize() -> usize {
    1
}

#[derive(Debug, Deserialize)]
pub(super) struct SubsonicAlbumsArg {
    #[serde(default = "default_subsonic_list_type")]
    pub(super) list_type: String,
    #[serde(default = "default_subsonic_size")]
    pub(super) size: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct AlbumIdArg {
    pub(super) album_id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct SongIdArg {
    pub(super) song_id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct SubsonicCoverArg {
    pub(super) cover_ref: String,
    #[serde(default = "default_subsonic_cover_size")]
    pub(super) size: u32,
}

#[derive(Debug, Deserialize)]
pub(super) struct SubsonicScrobbleArg {
    pub(super) song_id: String,
    pub(super) time_ms: i64,
    #[serde(default)]
    pub(super) submission: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct AudiobooksSearchArg {
    #[serde(default)]
    pub(super) query: Option<String>,
    #[serde(default = "default_one_usize")]
    pub(super) page: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct IdArg {
    pub(super) id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct ChapterIdArg {
    pub(super) chapter_id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct CookieArg {
    #[serde(default)]
    pub(super) cookie: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SyncSubsonicArg {
    #[serde(default)]
    pub(super) config: Option<SubsonicServerConfig>,
}
