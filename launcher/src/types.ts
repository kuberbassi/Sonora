export interface PodcastShow { browse_id: string; title: string; author: string; thumbnail_url: string | null; description: string | null }
export interface PodcastEpisode { video_id: string; title: string; show_title: string; show_browse_id: string | null; thumbnail_url: string | null; description: string | null; published: string | null; duration_text: string | null; played_percent: number }
export interface PodcastShowPage { show: PodcastShow; episodes: PodcastEpisode[]; continuation: string | null }
export interface SongComment { id: string; author: string; avatar_url: string | null; text: string; published: string | null; likes: string | null; replies: string | null; by_creator: boolean; mine: boolean; likes_with_mine: string | null; liked: boolean; like_action: string | null; unlike_action: string | null; reply_params: string | null; delete_action: string | null; replies_token: string | null; is_reply: boolean }
export interface CommentPage { comments: SongComment[]; next: string | null; create_params: string | null }
export interface CommentThread { video_id: string; first_token: string | null; turned_off: boolean; from_video: boolean }
export interface FollowedArtist { browse_id: string; name: string; thumbnail_url: string | null; known_release_ids: string[]; followed_at_ms: number }
export interface ArtistReleaseAlert { artist_browse_id: string; artist_name: string; item: ShelfItem }
export interface SubsonicStatus { connected: boolean; url: string | null; user: string | null; server_type: string | null }
export interface SubsonicAlbum { id: string; name: string; artist: string; artist_id: string | null; cover: string | null; song_count: number; year: number | null }
export interface SubsonicArtist { id: string; name: string; cover: string | null; album_count: number }
export interface SubsonicPlaylist { id: string; name: string; song_count: number; cover: string | null }
export interface SubsonicSearchResults { artists: SubsonicArtist[]; albums: SubsonicAlbum[]; songs: Track[] }
export interface SubsonicAlbumPage { album: SubsonicAlbum; songs: Track[] }
export interface SubsonicArtistPage { artist: SubsonicArtist; albums: SubsonicAlbum[] }
export interface SubsonicPlaylistPage { playlist: SubsonicPlaylist; songs: Track[] }
export interface AudiobookItem { id: string; title: string; author: string; runtime: string | null; cover_url: string }
export interface AudiobookChapter { id: string; number: number; title: string; duration_ms: number }
export interface AudiobookPage { book: AudiobookItem; description: string | null; chapters: AudiobookChapter[] }

export interface Track {
  id: string;
  /** Local queue occurrence, distinct even when the same recording appears twice. */
  queue_item_id?: number;
  title: string;
  artist: string;
  artist_id?: string | null;
  album_name?: string | null;
  album_id?: string | null;
  duration_ms?: number | null;
  duration_text?: string | null;
  thumbnail_url?: string | null;
  is_explicit: boolean;
  queue_source?: string | null;
  is_video?: boolean;
}

export interface AccountProfile {
  name: string;
  handle: string;
  avatar_url?: string | null;
}

export interface GeneratedMix {
  id: string;
  title: string;
  subtitle: string;
  tracks: Track[];
}

export type SmartSource = "EVERYTHING" | "HISTORY" | "LIKED" | "DOWNLOADS";
export type SmartSort = "MOST_PLAYED" | "RECENTLY_PLAYED" | "LONGEST_UNPLAYED" | "NEWEST" | "TITLE" | "ARTIST" | "SHUFFLE";
export type SmartRule = { type: "plays"; atLeast: number; withinDays: number | null } | { type: "not_played" | "new"; days: number } | { type: "liked" | "downloaded" | "lossless" } | { type: "artist"; name: string };
export interface SmartRules { from: SmartSource; match: "ALL" | "ANY"; conditions: SmartRule[]; sort: SmartSort; limit: number | null }
export interface SmartPlaylist { id: string; name: string; rules: SmartRules; createdAt: number }
export interface SmartSongFact { track: Track; played_at_ms: number[]; liked: boolean; downloaded_at_ms: number | null; lossless: boolean }

export interface HomeRecommendationsBundle {
  daily_mixes: GeneratedMix[];
  taste_picks: Track[];
}

export interface SpotifyMix {
  id: string;
  title: string;
  description: string;
  cover_url?: string | null;
}

export interface PhonePairingOffer {
  link: string;
  host: string;
  port: number;
  expires_in_sec: number;
}

export interface ShelfItem {
  title: string;
  subtitle: string;
  thumbnail_url?: string | null;
  video_id?: string | null;
  browse_id?: string | null;
  is_explicit: boolean;
  params?: string | null;
  playlist_id?: string | null;
  is_artist?: boolean;
  is_video?: boolean;
}

export interface BrowseChip {
  label: string;
  browse_id: string;
  params?: string | null;
  selected: boolean;
}

export interface MoodGenreItem {
  label: string;
  browse_id: string;
  params?: string | null;
  color_stripe?: number | null;
}

export interface ChannelOption {
  name: string;
  handle: string;
  avatar_url?: string | null;
  page_id?: string | null;
  data_sync_id?: string | null;
  auth_user?: string | null;
  selected: boolean;
}

export interface YtmLibraryBundle {
  playlists: ShelfItem[];
  albums: ShelfItem[];
  artists: ShelfItem[];
}

export interface YtmLikedSyncResult {
  added_count: number;
  liked_ids: string[];
  liked_tracks: Track[];
}

export interface ShelfSection {
  title: string;
  items: ShelfItem[];
  more_browse_id?: string | null;
  more_params?: string | null;
}

export interface BrowsePage {
  title?: string | null;
  subtitle?: string | null;
  thumbnail_url?: string | null;
  playlist_id?: string | null;
  channel_id?: string | null;
  subscriber_count?: string | null;
  is_saved?: boolean;
  is_subscribed?: boolean;
  chips?: BrowseChip[];
  moods?: MoodGenreItem[];
  continuation?: string | null;
  track_play_counts?: Record<string, string>;
  sections: ShelfSection[];
  tracks: Track[];
}

export interface SearchBundle {
  songs: Track[];
  videos?: Track[];
  albums: ShelfItem[];
  artists: ShelfItem[];
  playlists: ShelfItem[];
  top_track?: Track | null;
  top_item?: ShelfItem | null;
}

export interface LyricWord {
  text: string;
  start_ms: number;
  end_ms: number;
}

export interface LyricLine {
  start_ms: number;
  end_ms: number;
  text: string;
  words: LyricWord[];
  word_synced: boolean;
}

export interface LyricsBundle {
  synced_lines: LyricLine[];
  plain_lyrics?: string | null;
  source: string;
  instrumental: boolean;
}

export interface SkipSegment {
  start_ms: number;
  end_ms: number;
  category: string;
}

export interface SongBio {
  source: string;
  summary: string;
  url?: string | null;
}

export interface RadioStation {
  id: string;
  name: string;
  country: string;
  tags: string;
  stream_url: string;
  favicon?: string | null;
  bitrate: number;
}

export interface DownloadedTrack {
  track: Track;
  file_path: string;
  size_bytes: number;
  format_label: string;
  downloaded_at_ms: number;
}

export interface ReplayTrackCount {
  track: Track;
  play_count: number;
  total_heard_ms: number;
}

export interface ReplayArtistCount {
  artist: string;
  artist_id?: string | null;
  play_count: number;
  thumbnail_url?: string | null;
  total_heard_ms: number;
}

export interface ReplayAlbumCount {
  title: string;
  album_id?: string | null;
  artist: string;
  thumbnail_url?: string | null;
  play_count: number;
  total_heard_ms: number;
}

export interface ReplayStats {
  total_plays: number;
  unique_tracks: number;
  unique_artists: number;
  active_days: number;
  longest_streak_days: number;
  total_heard_ms: number;
  hour_buckets: number[];
  hour_heard_ms: number[];
  weekday_heard_ms: number[];
  daily_heard_ms: Record<string, number>;
  unique_albums: number;
  top_tracks: ReplayTrackCount[];
  top_artists: ReplayArtistCount[];
  top_albums: ReplayAlbumCount[];
  habits: {
    first_listens: number;
    repeat_plays: number;
    timed_plays: number;
    finished_plays: number;
    skipped_plays: number;
    weekend_plays: number;
    top_artist_plays: number;
    sessions: number;
    measured_listening_ms: number;
    new_artists?: number | null;
    known_artists: number;
  };
  engine?: {
    learned_plays: number;
    discovery_percent: number;
    new_artist_completion_percent: number;
    known_artist_completion_percent: number;
    analyzed_songs: number;
    weight_shifts: {feature: string; change_percent: number}[];
    sound_energy_percent?: number | null;
    sound_bpm?: number | null;
    sound_minor_percent?: number | null;
  } | null;
}

export interface StreamPlaybackInfo {
  stream_url: string;
  mime_type: string;
  bitrate_kbps: number;
  source_label: string;
  lossless: boolean;
  offline: boolean;
  loudness_db?: number | null;
  duration_sec?: number | null;
  sample_rate_hz?: number | null;
}

export interface IntegrationsStatus {
  ytm_signed_in: boolean;
  connect_history_linked?: boolean;
  connect_history_last_contact?: number | null;
  spotify_connected: boolean;
  listenbrainz_user?: string | null;
  lastfm_user?: string | null;
  lastfm_has_keys: boolean;
  discord_app_id_configured: boolean;
}

export interface LastFmTokenInit {
  token: string;
  auth_url: string;
}

export interface ConnectCTrack {
  id: string;
  title: string;
  artist?: string;
  thumb?: string | null;
  length?: string | null;
  album?: string | null;
}

export interface ConnectLocalSnapshot {
  track?: ConnectCTrack | null;
  private?: boolean;
  playing?: boolean;
  pos?: number;
  queue?: ConnectCTrack[];
  volume?: number;
  shuffle?: boolean;
  smart?: boolean;
  canSmart?: boolean;
  repeat?: string;
  autoplay?: boolean | null;
  quality?: string | null;
  wants?: boolean | null;
}

export interface ConnectRemoteDevice {
  id: string;
  name: string;
  form: string;
  last_seen: number;
  state?: Record<string, unknown> | null;
  received_at: number;
  since: number;
}

export interface ConnectSessionView {
  my_id: string;
  my_name: string;
  relays: number;
  active_id?: string | null;
  devices: ConnectRemoteDevice[];
  pending?: string[];
}

export interface SyncStatus {
  linked: boolean;
  device_id?: string | null;
  counter: number;
  last_sync_ms: number;
  record_count: number;
  conflict_count: number;
}

export interface SyncReport {
  pushed_events: number;
  received_chunks: number;
  merged_records: number;
  conflicts: number;
  last_sync_ms: number;
}

export interface BackupValidationSummary {
  schema_version: number;
  liked_count: number;
  folder_count: number;
  playlist_count: number;
  playlist_track_count: number;
  followed_count: number;
  play_history_count: number;
  spotify_sync_count: number;
  settings_count: number;
  checksum_verified: boolean;
  warnings: string[];
}

export interface BackupPreviewReport {
  incoming: BackupValidationSummary;
  current_liked_count: number;
  current_folder_count: number;
  current_playlist_count: number;
  current_followed_count: number;
  current_play_history_count: number;
  current_spotify_sync_count: number;
  current_wrapped_minutes: number;
  incoming_wrapped_minutes: number;
}

export interface BackupRestoreReport {
  replace_existing: boolean;
  liked_applied: number;
  folders_applied: number;
  playlists_applied: number;
  playlist_tracks_applied: number;
  followed_applied: number;
  play_history_applied: number;
  spotify_syncs_applied: number;
  settings_applied: number;
  skipped_duplicates: number;
  pre_restore_snapshot?: string | null;
  wrapped_minutes_before: number;
  wrapped_minutes_after: number;
  warnings: string[];
}

export interface UpdateCheckResult {
  tag_name: string;
  html_url: string;
  notes: string;
}

export interface UpdaterSnapshot {
  status: string;
  current_version: string;
  latest_version: string | null;
  release_url: string | null;
  notes: string | null;
  progress: number;
  error: string | null;
  signature_key_present: boolean;
  signature_verified: boolean;
}

export type ThemeMode = "System" | "Light" | "Dark";
export type WindowControlStyle = "WindowsGlass" | "MacOsTrafficLights";
export type GlassStyle = "Liquid" | "Frosted" | "Solid" | "Matte";
export type AudioQuality = "Auto" | "High" | "Lossless";
export type NormalizationLevel = "Quiet" | "Normal" | "Loud";
export type SpatialMode =
  | "Off"
  | "Crossfeed"
  | "Wide"
  | "StudioSpace"
  | "ConcertHall"
  | "BinauralStage"
  | "DolbyStage";
export type AudioBackend = "Auto" | "WasapiShared" | "WasapiExclusive" | "WebAudio";

export interface SpatialEndpointInfo {
  spatial_client_available: boolean;
  spatial_sound_enabled: boolean;
  max_dynamic_objects: number;
  detail: string;
}

export interface DeviceEndpointInfo {
  id: string;
  name: string;
  is_default: boolean;
  mix_sample_rate_hz: number;
  mix_channels: number;
  mix_channel_layout: string;
  mix_bits_per_sample: number;
  mix_is_float: boolean;
  spatial: SpatialEndpointInfo;
}

export interface SupportedFormatEntry {
  sample_rate_hz: number;
  store_bits: number;
  valid_bits: number;
  is_float: boolean;
  channels: number;
  channel_layout: string;
}

export interface DeviceCapabilities {
  endpoint: DeviceEndpointInfo;
  exclusive_supported: boolean;
  supported_exclusive_formats: SupportedFormatEntry[];
}

export interface SourceFormatSnapshot {
  codec: string | { Unknown: string };
  profile?: string | null;
  container: string;
  sample_rate_hz: number;
  bit_depth?: number | null;
  channels: number;
  channel_layout: string;
  bitrate_kbps?: number | null;
  duration_ms?: number | null;
  lossless: boolean;
  native_immersive: boolean;
}

export interface PcmFormatSnapshot {
  sample_rate_hz: number;
  channels: number;
  channel_layout: string;
  sample_format: string;
  interleaved: boolean;
}

export type ResampleStatusSnapshot =
  | "None"
  | { Active: { from_hz: number; to_hz: number; resampler: string } };

export type BitPerfectVerdictSnapshot =
  | "VerifiedBitExact"
  | { NotBitPerfect: { reason: string } };

export interface DspStageSummary {
  policy: string;
  reference_bypass: boolean;
  active_effects: string[];
  gain_db: number;
  software_volume_db: number;
  resampling: ResampleStatusSnapshot;
  downmix?: string | null;
}

export interface DeviceOutputSummary {
  device_name: string;
  backend: string;
  share_mode: string;
  sample_rate_hz: number;
  bit_depth: number;
  is_float: boolean;
  channel_layout: string;
  buffer_frames: number;
  buffer_ms: number;
  platform_spatial_active: boolean;
}

export interface PlaybackHealthMetrics {
  underruns: number;
  device_errors: number;
  peak_dbfs: number;
  short_term_lufs?: number | null;
  stereo_correlation?: number | null;
}

export interface SignalPathSnapshot {
  source_provider: string;
  source?: SourceFormatSnapshot | null;
  decoder_name: string;
  decoded_pcm?: PcmFormatSnapshot | null;
  dsp: DspStageSummary;
  output?: DeviceOutputSummary | null;
  health: PlaybackHealthMetrics;
  immersion: string;
  bit_perfect: BitPerfectVerdictSnapshot;
}

export interface NativeTransportState {
  active: boolean;
  paused: boolean;
  ended: boolean;
  current_track_id?: string;
  gapless_transitions?: number;
  position_ms: number;
  duration_ms: number;
  volume: number;
  signal_path: SignalPathSnapshot;
}

export interface DeviceEqProfile {
  eq_enabled: boolean;
  eq_preset: string;
  eq_bands: number[];
  bass_boost_db: number;
  stereo_width: number;
}

export interface LocalFolderEntry {
  path: string;
  added_at_ms: number;
  last_scan_ms: number;
  track_count: number;
}

export interface LocalTrackEntry {
  track: Track;
  folder_path: string;
  file_path: string;
  size_bytes: number;
  modified_ms: number;
  format_label: string;
  mime_type: string;
  track_number: number;
  replaygain_db?: number | null;
}

export interface LocalLibraryBundle {
  folders: LocalFolderEntry[];
  tracks: LocalTrackEntry[];
}

export interface ServiceEndpoints {
  telemetry_enabled: boolean;
  remote_config_url?: string | null;
  update_check_url?: string | null;
  lossless_addon_url?: string | null;
  artist_signature_api?: string | null;
  lrclib_enabled: boolean;
  simpmusic_enabled: boolean;
  paxsenix_enabled: boolean;
  better_lyrics_enabled: boolean;
  lyrics_plus_enabled: boolean;
  jiosaavn_direct_enabled: boolean;
  apple_art_enabled: boolean;
  musicbrainz_enabled: boolean;
  sponsorblock_enabled: boolean;
  nostr_relays: string[];
}

export interface AppConfig {
  theme_mode: ThemeMode;
  pure_black: boolean;
  accent_argb: number;
  color_from_artwork: boolean;
  window_controls: WindowControlStyle;
  glass_style: GlassStyle;
  glass_intensity?: number;
  reduce_motion: boolean;
  yt_history_two_way_sync: boolean;
  spotify_auto_sync: boolean;
  spotify_save_likes?: boolean;
  playback_speed: number;
  crossfade_ms: number;
  normalize_volume: boolean;
  normalization_level: NormalizationLevel;
  audio_quality: AudioQuality;
  eq_enabled: boolean;
  eq_preset: string;
  eq_bands: number[];
  ab_bypass_matched?: boolean;
  auto_device_eq?: boolean;
  device_eq_profiles?: Record<string, DeviceEqProfile>;
  spatial_mode: SpatialMode;
  audio_backend?: AudioBackend;
  bass_boost_db?: number;
  stereo_width?: number;
  reverb_level?: number;
  pitch_linked?: boolean;
  eight_d_speed?: "Off" | "Slow" | "Medium" | "Fast";
  space_3d_speed?: "Off" | "Slow" | "Medium" | "Fast";
  output_device_id?: string | null;
  dac_passthrough: boolean;
  volume_pct?: number;
  muted?: boolean;
  discord_rpc_enabled: boolean;
  discord_app_id?: string | null;
  auto_play_radio: boolean;
  sidebar_collapsed: boolean;
  compact_rows: boolean;
  visualizer_enabled: boolean;
  lyrics_blur_lines: boolean;
  close_to_tray: boolean;
  auto_update?: boolean;
  launch_at_login?: boolean;
  onboarding_done: boolean;
  country_code: string;
  taste_genres: string[];
  taste_artists: string[];
  endpoints: ServiceEndpoints;
}

export interface PlaylistFolder {
  id: string;
  name: string;
  parent_id?: string | null;
  position: number;
  created_at_ms: number;
  playlist_count: number;
}

export interface PlaylistSummary {
  id: string;
  name: string;
  position: number;
  track_count: number;
  cover_url?: string | null;
  collage_urls?: string[];
  source?: string | null;
  folder_name?: string | null;
  owner_name?: string | null;
  spotify_revision?: string | null;
  description?: string | null;
  folder_id?: string | null;
  pinned?: boolean;
  pin_position?: number;
  updated_at_ms?: number;
  is_editable?: boolean;
}

export interface PlayEntry {
  track: Track;
  played_at_ms: number;
  heard_ms?: number | null;
}

export interface SpotifySyncLink {
  id: string;
  source_url: string;
  title: string;
  local_playlist_id: string;
  auto_sync: boolean;
  last_synced_at_ms: number;
  track_count: number;
  cover_url?: string | null;
  folder_name?: string | null;
  owner_name?: string | null;
  revision?: string | null;
  source_count?: number | null;
  unmatched_tracks?: string[];
}

export interface BootstrapPayload {
  config: AppConfig;
  playlists: PlaylistSummary[];
  liked_ids: string[];
  recent: PlayEntry[];
  spotify_syncs: SpotifySyncLink[];
  ytm_signed_in: boolean;
  proxy_port: number;
}

export {
  CONTRACT_VERSION,
  CORE_ERROR_CODES,
  createEpochGuard,
  isRetryableErrorCode,
} from "./contract";
export type {
  ContractDescriptor,
  ContractEnvelope,
  ContractError,
  CoreErrorCode,
} from "./contract";
