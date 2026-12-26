pub mod addons;
pub mod android_audio;
pub mod backup;
pub mod connect;
pub mod connect_session;
pub mod contract;
pub mod account_history;
pub mod downloads;
pub mod ffi;
pub mod player_state;
pub mod preload;
pub mod queue;
pub mod recognize;
pub mod runtime;
pub mod sync;
pub mod telegram;
pub mod together;

pub use contract::{
    extract_epoch, ContractDescriptor, ContractEnvelope, ContractError, CoreErrorCode, EpochGate,
    CONTRACT_VERSION,
};
pub use downloads::{
    build_range_plan, device_download_verdict, download_selection, download_url_ranged,
    file_kbps, is_lossless_codec, is_youtube_id, lossless_kbps, miss_holds,
    parse_content_range_total, plays_downloaded_file, should_try_lossless_download,
    smart_download_allowed, smart_download_selection, stream_beats_file, weave_mix_starts,
    ByteRange, DeviceDownloadRules, DeviceDownloadVerdict, DownloadQualityTier, DownloadSelection,
    DownloadState, DownloadedPlayback, LosslessMiss, ManagedDownloadEntry, RangedDownloadReport,
    ADDON_RANGED_CHUNK_BYTES, LOSSY_CDN_CHUNK_BYTES, SMART_MIX_SONGS_KEPT, SMART_RESERVE_BYTES,
};
pub use player_state::{
    clean_filename_stem_title, hash_local_track_id, is_supported_audio_ext, scan_local_folder,
    PlaybackStatus, PlayerSessionState, SleepTimerState,
};
pub use preload::{
    plan_for_queue, plan_for_queue_tracks, plan_off_queue, play_chance_in_queue,
    play_chance_on_screen, preload_gate_holds, upgrade_alignment, upgrade_format_ready,
    AudioBudget, LossyHoldBackParams, LossyHoldBackState, OffQueueWant, OriginStats,
    PreloadHistory, QueuePreloadPlan, ReadiedSongs, SongHistory, UpgradeAlignment,
    UpgradeBridgeResult, UpgradeBufferResult, PLAY_CHANCE_LIKELY, PLAY_CHANCE_WORTH,
    PRELOAD_BUFFER_LIKELY_US, PRELOAD_BUFFER_US,
};
pub use queue::{
    PersistedQueueState, PlaybackQueueEngine, QueueSnapshot, QueueTier, QueuedTrack, ShuffleMode,
    StepPreviousOutcome, SMART_SHUFFLE_EVERY,
};
pub use runtime::{
    sponsorblock_hash_prefix, CoreError, CoreResult, CoreSnapshot, HomeRecommendationsBundle,
    LocalLibraryBundle, SonoraCore, SubsonicAlbumPage, SubsonicArtistPage, SubsonicPlaylistPage,
    SubsonicStatus,
};
pub use sonora_mix;
