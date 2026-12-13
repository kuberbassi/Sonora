import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  BootstrapPayload,
  BrowsePage,
  PlayEntry,
  PlaylistSummary,
  SpotifySyncLink,
  Track,
} from "./types";

export const api = {
  bootstrap: () => invoke<BootstrapPayload>("get_bootstrap"),
  saveConfig: (config: AppConfig) => invoke<AppConfig>("save_config", { config }),
  setYtmCookie: (cookie: string) => invoke<boolean>("set_ytm_cookie", { cookie }),
  browseYtm: (browseId: string) => invoke<BrowsePage>("browse_ytm", { browseId }),
  searchSongs: (query: string) => invoke<Track[]>("search_songs", { query }),
  fetchNextUp: (videoId: string, playlistId?: string | null) =>
    invoke<Track[]>("fetch_next_up", { videoId, playlistId: playlistId ?? null }),
  toggleLike: (track: Track, liked: boolean) => invoke<string[]>("toggle_like", { track, liked }),
  listLiked: () => invoke<Track[]>("list_liked"),
  recordPlay: (track: Track, heardMs?: number | null) =>
    invoke<PlayEntry[]>("record_play", { track, heardMs: heardMs ?? null }),
  getPlaylistTracks: (playlistId: string) =>
    invoke<Track[]>("get_playlist_tracks", { playlistId }),
  createPlaylist: (name: string) => invoke<PlaylistSummary[]>("create_playlist", { name }),
  deletePlaylist: (playlistId: string) => invoke<PlaylistSummary[]>("delete_playlist", { playlistId }),
  syncYtmHistory: () => invoke<{ added_count: number; recent: PlayEntry[] }>("sync_ytm_history"),
  syncSpotifyPlaylist: (sourceUrl: string, autoSync: boolean) =>
    invoke<{
      link: SpotifySyncLink;
      matched_tracks: Track[];
      unmatched_count: number;
    }>("sync_spotify_playlist", { sourceUrl, autoSync }),
  removeSpotifySync: (id: string) => invoke<SpotifySyncLink[]>("remove_spotify_sync", { id }),
  updatePlaybackMetadata: (args: {
    title?: string | null;
    artist?: string | null;
    playing: boolean;
    liked: boolean;
  }) => invoke<void>("update_playback_metadata", { args }),
};
