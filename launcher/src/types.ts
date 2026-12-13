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
}

export interface ShelfItem {
  title: string;
  subtitle: string;
  thumbnail_url?: string | null;
  video_id?: string | null;
  browse_id?: string | null;
  is_explicit: boolean;
}

export interface ShelfSection {
  title: string;
  items: ShelfItem[];
}

export interface BrowsePage {
  title?: string | null;
  sections: ShelfSection[];
  tracks: Track[];
}

export type ThemeMode = "System" | "Light" | "Dark";
export type WindowControlStyle = "WindowsGlass" | "MacOsTrafficLights";
export type GlassStyle = "Liquid" | "Frosted" | "Solid";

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
  endpoints: ServiceEndpoints;
}

export interface PlaylistSummary {
  id: string;
  name: string;
  position: number;
  track_count: number;
  cover_url?: string | null;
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
}

export interface BootstrapPayload {
  config: AppConfig;
  playlists: PlaylistSummary[];
  liked_ids: string[];
  recent: PlayEntry[];
  spotify_syncs: SpotifySyncLink[];
  ytm_signed_in: boolean;
}
