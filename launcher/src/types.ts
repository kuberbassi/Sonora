export interface Track {
  id: string;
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
}

export interface ReplayStats {
  total_plays: number;
  unique_tracks: number;
  total_heard_ms: number;
  top_tracks: ReplayTrackCount[];
  top_artists: ReplayArtistCount[];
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

export interface UpdateCheckResult {
  tag_name: string;
  html_url: string;
  notes: string;
}

export type ThemeMode = "System" | "Light" | "Dark";
export type WindowControlStyle = "WindowsGlass" | "MacOsTrafficLights";
export type GlassStyle = "Liquid" | "Frosted" | "Solid";
export type AudioQuality = "Auto" | "High" | "Lossless";
export type NormalizationLevel = "Quiet" | "Normal" | "Loud";
export type SpatialMode = "Off" | "Wide" | "DolbyStage";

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
  spatial_mode: SpatialMode;
  output_device_id?: string | null;
  dac_passthrough: boolean;
  discord_rpc_enabled: boolean;
  discord_app_id?: string | null;
  auto_play_radio: boolean;
  sidebar_collapsed: boolean;
  compact_rows: boolean;
  visualizer_enabled: boolean;
  lyrics_blur_lines: boolean;
  close_to_tray: boolean;
  onboarding_done: boolean;
  country_code: string;
  taste_genres: string[];
  taste_artists: string[];
  endpoints: ServiceEndpoints;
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
