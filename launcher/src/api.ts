import { invoke } from "@tauri-apps/api/core";
import type {
  AuthoritativePlaybackStatus,
  AuthoritativePlayerSessionState,
  CorePlaybackSnapshotDto,
  QueueSnapshotDto,
  RustRepeatMode,
  ShuffleMode,
} from "./state/playbackSync";
import type {
  ArtistReleaseAlert, AudiobookItem, AudiobookPage, CommentPage, CommentThread,
  FollowedArtist, PodcastShow, PodcastShowPage, SubsonicAlbum, SubsonicAlbumPage,
  SubsonicArtist, SubsonicArtistPage, SubsonicPlaylist, SubsonicPlaylistPage, SubsonicSearchResults, SubsonicStatus,
  AccountProfile,
  AppConfig,
  BootstrapPayload,
  BrowsePage,
  ContractDescriptor,
  ChannelOption,
  DeviceCapabilities,
  DeviceEndpointInfo,
  DownloadedTrack,
  HomeRecommendationsBundle,
  IntegrationsStatus,
  LastFmTokenInit,
  LocalLibraryBundle,
  LyricsBundle,
  NativeTransportState,
  PhonePairingOffer,
  PlayEntry,
  PlaylistFolder,
  PlaylistSummary,
  RadioStation,
  ReplayStats,
  SearchBundle,
  ShelfItem,
  SignalPathSnapshot,
  SkipSegment,
  SongBio,
  SpotifyMix,
  SpotifySyncLink,
  StreamPlaybackInfo,
  Track,
  UpdateCheckResult,
  UpdaterSnapshot,
  ConnectCTrack,
  ConnectLocalSnapshot,
  ConnectSessionView,
  SyncReport,
  BackupPreviewReport,
  BackupRestoreReport,
  BackupValidationSummary,
  SyncStatus,
  YtmLibraryBundle,
  YtmLikedSyncResult,
} from "./types";

export const api = {
  getCoreContract: () => invoke<ContractDescriptor>("get_core_contract"),
  getEqPresets: () => invoke<Record<string, number[]>>("get_eq_presets"),
  corePlaybackSnapshot: () => invoke<CorePlaybackSnapshotDto>("core_playback_snapshot"),
  corePlayTracks: (
    tracks: Track[],
    startIndex = 0,
    originPlaylistId?: string | null,
    smartAvailable = false,
    opts?: { preserveShuffle?: boolean; startShuffled?: boolean; seed?: number },
  ) =>
    invoke<{ active: Track | null; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_play_tracks",
      {
        tracks,
        startIndex,
        originPlaylistId: originPlaylistId ?? null,
        smartAvailable,
        preserveShuffle: opts?.preserveShuffle ?? false,
        startShuffled: opts?.startShuffled ?? false,
        seed: opts?.seed ?? null,
      },
    ),
  coreEnqueueNext: (tracks: Track[]) =>
    invoke<{ queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>("core_enqueue_next", {
      tracks,
    }),
  coreEnqueueLast: (tracks: Track[]) =>
    invoke<{ queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>("core_enqueue_last", {
      tracks,
    }),
  coreAppendAutoplay: (tracks: Track[], seed?: number) =>
    invoke<{ added: number; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_append_autoplay",
      { tracks, seed: seed ?? null },
    ),
  coreReplaceUpcoming: (tracks: Track[]) =>
    invoke<{ queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_replace_upcoming",
      { tracks },
    ),
  corePatchQueueTracks: (patches: Record<string, { duration_ms?: number | null; duration_text?: string | null }>) =>
    invoke<{ queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_patch_queue_tracks",
      { patches },
    ),
  coreNextTrack: (autoAdvance = false) =>
    invoke<{ track: Track | null; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_next_track",
      { autoAdvance },
    ),
  corePreviousTrack: (positionMs: number) =>
    invoke<{
      restarted: boolean;
      track: Track | null;
      queue: QueueSnapshotDto;
      player: AuthoritativePlayerSessionState;
    }>("core_previous_track", { positionMs }),
  coreJumpToIndex: (index: number) =>
    invoke<{ track: Track | null; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_jump_to_index",
      { index },
    ),
  coreCycleRepeat: () =>
    invoke<{ repeat: RustRepeatMode; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_cycle_repeat",
    ),
  coreSetRepeat: (repeat: RustRepeatMode) =>
    invoke<{ repeat: RustRepeatMode; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_set_repeat",
      { repeat },
    ),
  coreToggleShuffle: (seed?: number) =>
    invoke<{ shuffle_mode: ShuffleMode; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_toggle_shuffle",
      { seed: seed ?? null },
    ),
  coreSetShuffleMode: (mode: ShuffleMode, seed?: number) =>
    invoke<{ shuffle_mode: ShuffleMode; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_set_shuffle_mode",
      { mode, seed: seed ?? null },
    ),
  coreRemoveQueueItem: (index: number) =>
    invoke<{ changed: Track | null | undefined; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_remove_queue_item",
      { index },
    ),
  coreMoveQueueItem: (from: number, to: number) =>
    invoke<{ moved: boolean; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_move_queue_item",
      { from, to },
    ),
  coreSetPlaybackStatus: (status: AuthoritativePlaybackStatus, positionMs?: number) =>
    invoke<AuthoritativePlayerSessionState>("core_set_playback_status", {
      status,
      positionMs: positionMs ?? null,
    }),
  coreSetSleepTimer: (mode: "off" | "end_of_track" | "minutes", minutes?: number) =>
    invoke<AuthoritativePlayerSessionState>("core_set_sleep_timer", {
      mode,
      minutes: minutes ?? null,
    }),
  coreClearUpcoming: () =>
    invoke<{ removed: number; queue: QueueSnapshotDto; player: AuthoritativePlayerSessionState }>(
      "core_clear_upcoming",
    ),
  browsePodcastShow: (showId: string) => invoke<PodcastShowPage>("browse_podcast_show", { showId }),
  searchRssPodcasts: (query: string) => invoke<PodcastShow[]>("search_rss_podcasts", { query }),
  openCommentThread: (videoId: string) => invoke<CommentThread>("open_comment_thread", { videoId }),
  fetchCommentPage: (continuationToken: string) => invoke<CommentPage>("fetch_comment_page", { continuationToken }),
  mutateComment: (kind: "post" | "reply" | "action", params: string, text?: string) => invoke<CommentPage>("mutate_comment", { kind, params, text: text ?? null }),
  followArtist: (browseId: string, name: string, thumbnailUrl?: string | null, knownReleaseIds?: string[] | null) =>
    invoke<FollowedArtist[]>("follow_artist", { browseId, name, thumbnailUrl: thumbnailUrl ?? null, knownReleaseIds: knownReleaseIds ?? null }),
  unfollowArtist: (browseId: string) => invoke<FollowedArtist[]>("unfollow_artist", { browseId }),
  listFollowedArtists: () => invoke<FollowedArtist[]>("list_followed_artists"),
  checkFollowedReleases: () => invoke<ArtistReleaseAlert[]>("check_followed_releases"),
  subsonicConnect: (address: string, user: string, password: string) => invoke<SubsonicStatus>("subsonic_connect", { address, user, password }),
  subsonicDisconnect: () => invoke<SubsonicStatus>("subsonic_disconnect"),
  subsonicStatus: () => invoke<SubsonicStatus>("subsonic_status"),
  subsonicSearch: (query: string) => invoke<SubsonicSearchResults>("subsonic_search", { query }),
  subsonicAlbums: (listType?: string | null, size?: number | null) => invoke<SubsonicAlbum[]>("subsonic_albums", { listType: listType ?? null, size: size ?? null }),
  subsonicAlbum: (albumId: string) => invoke<SubsonicAlbumPage>("subsonic_album", { albumId }),
  subsonicArtists: () => invoke<SubsonicArtist[]>("subsonic_artists"),
  subsonicArtist: (id: string) => invoke<SubsonicArtistPage>("subsonic_artist", { id }),
  subsonicPlaylist: (id: string) => invoke<SubsonicPlaylistPage>("subsonic_playlist", { id }),
  subsonicRandomSongs: (size?: number | null) => invoke<Track[]>("subsonic_random_songs", { size: size ?? null }),
  subsonicPlaylists: () => invoke<SubsonicPlaylist[]>("subsonic_playlists"),
  subsonicStreamUrl: (songId: string) => invoke<string>("subsonic_stream_url", { songId }),
  subsonicResolveCoverUrl: (coverRef: string, size?: number | null) => invoke<string>("subsonic_resolve_cover_url", { coverRef, size: size ?? null }),
  subsonicScrobble: (songId: string, timeMs: number, submission: boolean) => invoke<void>("subsonic_scrobble", { songId, timeMs, submission }),
  searchAudiobooks: (query?: string | null, page?: number | null) => invoke<AudiobookItem[]>("search_audiobooks", { query: query ?? null, page: page ?? null }),
  fetchAudiobook: (id: string) => invoke<AudiobookPage>("fetch_audiobook", { id }),
  audiobookChapterUrl: (chapterId: string) => invoke<string | null>("audiobook_chapter_url", { chapterId }),
  bootstrap: () => invoke<BootstrapPayload>("get_bootstrap"),
  saveConfig: (config: AppConfig) => invoke<AppConfig>("save_config", { config }),
  openYtmLogin: () => invoke<void>("open_ytm_login"),
  signOutYtm: () => invoke<boolean>("sign_out_ytm"),
  getAccountProfile: () => invoke<AccountProfile | null>("get_account_profile"),
  startPhonePairing: () => invoke<PhonePairingOffer>("start_phone_pairing"),
  cancelPhonePairing: () => invoke<void>("cancel_phone_pairing"),
  openSpotifyLogin: () => invoke<void>("open_spotify_login"),
  signOutSpotify: () => invoke<boolean>("sign_out_spotify"),
  getSpotifyMixes: () => invoke<SpotifyMix[]>("get_spotify_mixes"),
  syncSpotifyAccount: () =>
    invoke<[PlaylistSummary[], SpotifySyncLink[]]>("sync_spotify_account"),
  syncDueSpotifyPlaylists: () =>
    invoke<[PlaylistSummary[], SpotifySyncLink[]]>("sync_due_spotify_playlists"),
  browseYtm: (browseId: string) => invoke<BrowsePage>("browse_ytm", { browseId }),
  browseYtmParams: (browseId: string, params?: string | null) =>
    invoke<BrowsePage>("browse_ytm_params", { browseId, params: params ?? null }),
  browseYtmContinuation: (token: string) =>
    invoke<BrowsePage>("browse_ytm_continuation", { token }),
  fetchYtmCharts: (country?: string | null) =>
    invoke<BrowsePage>("fetch_ytm_charts", { country: country ?? null }),
  fetchMixQueue: (playlistId: string) => invoke<Track[]>("fetch_mix_queue", { playlistId }),
  searchSuggestions: (query: string) => invoke<string[]>("search_suggestions", { query }),
  listListeningTimestamps: () => invoke<number[]>("list_listening_timestamps"),
  resolveTrackAlbum: (track: Track) => invoke<Track | null>("resolve_track_album", { track }),
  hydrateTrackDurations: (ids: string[]) =>
    invoke<Record<string, string>>("hydrate_track_durations", { ids }),
  updateTrackDuration: (id: string, durationSec: number) =>
    invoke<void>("update_track_duration", { id, durationSec }),
  fetchYtmLibrary: () => invoke<YtmLibraryBundle>("fetch_ytm_library"),
  syncYtmLiked: () => invoke<YtmLikedSyncResult>("sync_ytm_liked"),
  toggleSubscribeArtist: (channelId: string, subscribed: boolean) =>
    invoke<boolean>("toggle_subscribe_artist", { channelId, subscribed }),
  toggleSaveCollection: (playlistId: string, saved: boolean) =>
    invoke<boolean>("toggle_save_collection", { playlistId, saved }),
  reportYtmPlay: (videoId: string, watchedSec: number) =>
    invoke<void>("report_ytm_play", { videoId, watchedSec }),
  getYtmChannels: () => invoke<ChannelOption[]>("get_ytm_channels"),
  selectYtmChannel: (
    pageId?: string | null,
    dataSyncId?: string | null,
    authUser?: string | null
  ) =>
    invoke<void>("select_ytm_channel", {
      pageId: pageId ?? null,
      dataSyncId: dataSyncId ?? null,
      authUser: authUser ?? null,
    }),
  searchSongs: (query: string) => invoke<Track[]>("search_songs", { query }),
  resolveArtist: (name: string) => invoke<ShelfItem | null>("resolve_artist", { name }),
  searchAll: (query: string) => invoke<SearchBundle>("search_all", { query }),
  fetchNextUp: (videoId: string, playlistId?: string | null) =>
    invoke<Track[]>("fetch_next_up", { videoId, playlistId: playlistId ?? null }),
  resolveStreamInfo: (videoId: string, title?: string, artist?: string, forceRefresh?: boolean) =>
    invoke<StreamPlaybackInfo>("resolve_stream_info", {
      videoId,
      title: title ?? null,
      artist: artist ?? null,
      forceRefresh: forceRefresh ?? false,
    }),
  prefetchStream: (videoId: string, title?: string, artist?: string) =>
    invoke<void>("prefetch_stream", {
      videoId,
      title: title ?? null,
      artist: artist ?? null,
    }),
  translateLyrics: (lines: string[], target: string) => invoke<(string | null)[]>("translate_lyrics", { lines, target }),
  fetchLyrics: (
    videoId: string,
    title: string,
    artist: string,
    album?: string | null,
    durationS?: number | null
  ) =>
    invoke<LyricsBundle | null>("fetch_lyrics", {
      videoId,
      title,
      artist,
      album: album ?? null,
      durationS: durationS ?? null,
    }),
  fetchSponsorblock: (videoId: string) =>
    invoke<SkipSegment[]>("fetch_sponsorblock", { videoId }),
  fetchSongBio: (title: string, artist: string) =>
    invoke<SongBio | null>("fetch_song_bio", { title, artist }),
  fetchRadioStations: (query?: string | null) =>
    invoke<RadioStation[]>("fetch_radio_stations", { query: query ?? null }),
  toggleLike: (track: Track, liked: boolean) => invoke<string[]>("toggle_like", { track, liked }),
  listLiked: () => invoke<Track[]>("list_liked"),
  recordPlay: (track: Track, heardMs?: number | null, playedAtMs?: number) =>
    invoke<PlayEntry[]>("record_play", { track, heardMs: heardMs ?? null, playedAtMs: playedAtMs ?? null }),
  getPlaylistTracks: (playlistId: string) =>
    invoke<Track[]>("get_playlist_tracks", { playlistId }),
  listPlaylistsForTrack: (trackId: string) =>
    invoke<string[]>("list_playlists_for_track", { trackId }),
  createPlaylist: (name: string) => invoke<PlaylistSummary[]>("create_playlist", { name }),
  deletePlaylist: (playlistId: string) => invoke<PlaylistSummary[]>("delete_playlist", { playlistId }),
  renamePlaylist: (playlistId: string, name: string) =>
    invoke<PlaylistSummary[]>("rename_playlist", { playlistId, name }),
  addTrackToPlaylist: (playlistId: string, track: Track) =>
    invoke<PlaylistSummary[]>("add_track_to_playlist", { playlistId, track }),
  removePlaylistTrack: (playlistId: string, position: number) =>
    invoke<Track[]>("remove_playlist_track", { playlistId, position }),
  syncYtmHistory: () => invoke<{ added_count: number; recent: PlayEntry[] }>("sync_ytm_history", { todayMs: new Date().setHours(0, 0, 0, 0) }),
  syncSpotifyPlaylist: (sourceUrl: string, autoSync: boolean) =>
    invoke<{
      link: SpotifySyncLink;
      matched_tracks: Track[];
      unmatched_count: number;
      source_count: number;
    }>("sync_spotify_playlist", { sourceUrl, autoSync }),
  removeSpotifySync: (id: string) => invoke<SpotifySyncLink[]>("remove_spotify_sync", { id }),
  downloadTrack: (track: Track) => invoke<DownloadedTrack[]>("download_track", { track }),
  listDownloads: () => invoke<DownloadedTrack[]>("list_downloads"),
  removeDownload: (id: string) => invoke<DownloadedTrack[]>("remove_download", { id }),
  getReplayStats: (days: number) => {
    const date = new Date();
    date.setHours(0, 0, 0, 0);
    if (days === 7) date.setDate(date.getDate() - (date.getDay() + 6) % 7);
    else if (days === 30) date.setDate(1);
    else if (days === 365) date.setMonth(0, 1);
    else if (days === 0) return invoke<ReplayStats>("get_replay_stats", { days, sinceMs: 0 });
    else return invoke<ReplayStats>("get_replay_stats", { days });
    return invoke<ReplayStats>("get_replay_stats", { days, sinceMs: date.getTime() });
  },
  getWrappedStats: (period: "year" | "month" | "all") => {
    const now = new Date();
    const sinceMs = period === "all" ? 0 : period === "year" ? new Date(now.getFullYear(), 0, 1).getTime() : now.getTime() - 30 * 86_400_000;
    return invoke<ReplayStats>("get_replay_stats", { days: 0, sinceMs, estimateMissing: true });
  },
  getArtistGenre: (artist: string) => invoke<string | null>("get_artist_genre", { artist }),
  getSmartSongFacts: () => invoke<import("./types").SmartSongFact[]>("get_smart_song_facts"),
  getSmartPlaylists: () => invoke<import("./types").SmartPlaylist[]>("get_smart_playlists"),
  saveSmartPlaylists: (playlists: import("./types").SmartPlaylist[]) => invoke<void>("save_smart_playlists", { playlists }),
  getIntegrationsStatus: () => invoke<IntegrationsStatus>("get_integrations_status"),
  includeEarlierHistory: () => invoke<void>("include_earlier_history"),
  unlinkConnectHistory: () => invoke<void>("unlink_connect_history"),
  connectGetView: () => invoke<ConnectSessionView | null>("connect_get_view"),
  connectReportLocalState: (snapshot: ConnectLocalSnapshot | null) =>
    invoke<void>("connect_report_local_state", { snapshot }),
  connectAckCommand: (to: string, id: string, ok: boolean, reason?: string | null) =>
    invoke<void>("connect_ack_command", { to, id, ok, reason: reason ?? null }),
  connectSendCommand: (args: {
    to: string;
    action: string;
    pos?: number;
    value?: number;
    track?: ConnectCTrack | null;
    tracks?: ConnectCTrack[];
    mode?: string | null;
    index?: number | null;
  }) =>
    invoke<string>("connect_send_command", {
      to: args.to,
      action: args.action,
      pos: args.pos ?? null,
      value: args.value ?? null,
      track: args.track ?? null,
      tracks: args.tracks ?? null,
      mode: args.mode ?? null,
      index: args.index ?? null,
    }),
  connectTransferTo: (to: string, queue: ConnectCTrack[], index: number, pos: number, playing: boolean) =>
    invoke<string>("connect_transfer_to", { to, queue, index, pos, playing }),
  getSyncStatus: () => invoke<SyncStatus>("get_sync_status"),
  triggerDeviceSync: () => invoke<SyncReport>("trigger_device_sync"),
  syncFullHistory: () => invoke<number>("sync_full_history"),
  defaultBackupPath: () => invoke<string>("default_backup_path"),
  exportBackupFile: (path: string) => invoke<BackupValidationSummary>("export_backup_file", { path }),
  previewBackupJson: (rawJson: string) => invoke<BackupPreviewReport>("preview_backup_json", { rawJson }),
  importBackupJson: (rawJson: string, replaceExisting: boolean) =>
    invoke<BackupRestoreReport>("import_backup_json", { rawJson, replaceExisting }),
  listPlaylistFolders: () => invoke<PlaylistFolder[]>("list_playlist_folders"),
  createPlaylistFolder: (name: string, parentId?: string | null) =>
    invoke<PlaylistFolder[]>("create_playlist_folder", { name, parentId: parentId ?? null }),
  renamePlaylistFolder: (id: string, name: string) =>
    invoke<PlaylistFolder[]>("rename_playlist_folder", { id, name }),
  deletePlaylistFolder: (id: string) =>
    invoke<[PlaylistFolder[], PlaylistSummary[]]>("delete_playlist_folder", { id }),
  reorderPlaylistFolders: (folderIds: string[]) =>
    invoke<PlaylistFolder[]>("reorder_playlist_folders", { folderIds }),
  movePlaylistToFolder: (playlistId: string, folderId: string | null) =>
    invoke<PlaylistSummary[]>("move_playlist_to_folder", { playlistId, folderId }),
  setPlaylistPinned: (playlistId: string, pinned: boolean) =>
    invoke<PlaylistSummary[]>("set_playlist_pinned", { playlistId, pinned }),
  reorderPlaylists: (playlistIds: string[]) =>
    invoke<PlaylistSummary[]>("reorder_playlists", { playlistIds }),
  updatePlaylistDetails: (args: {
    playlistId: string;
    name?: string | null;
    description?: string | null;
    coverUrl?: string | null;
  }) =>
    invoke<PlaylistSummary[]>("update_playlist_details", {
      playlistId: args.playlistId,
      name: args.name ?? null,
      description: args.description ?? null,
      coverUrl: args.coverUrl ?? null,
    }),
  reorderPlaylistTracks: (playlistId: string, fromIndex: number, toIndex: number) =>
    invoke<Track[]>("reorder_playlist_tracks", { playlistId, fromIndex, toIndex }),
  addTracksToPlaylist: (playlistId: string, tracks: Track[], skipDuplicates = true) =>
    invoke<[number, PlaylistSummary[]]>("add_tracks_to_playlist", {
      playlistId,
      tracks,
      skipDuplicates,
    }),
  removeTracksFromPlaylist: (playlistId: string, positions: number[]) =>
    invoke<[number, Track[]]>("remove_tracks_from_playlist", { playlistId, positions }),
  duplicatePlaylist: (sourceId: string, newName?: string | null) =>
    invoke<PlaylistSummary[]>("duplicate_playlist", { sourceId, newName: newName ?? null }),
  setListenBrainzToken: (token: string) =>
    invoke<string | null>("set_listenbrainz_token", { token }),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
  startLastfmAuth: () => invoke<LastFmTokenInit>("start_lastfm_auth"),
  finishLastfmAuth: (token: string) => invoke<string>("finish_lastfm_auth", { token }),
  signOutLastfm: () => invoke<void>("sign_out_lastfm"),
  scrobbleEvent: (
    track: Track,
    scrobble: boolean,
    startedAtMs?: number | null,
    durationMs?: number | null
  ) =>
    invoke<void>("scrobble_event", {
      track,
      scrobble,
      startedAtMs: startedAtMs ?? null,
      durationMs: durationMs ?? null,
    }),
  updateDiscordPresence: (args: {
    title?: string | null;
    artist?: string | null;
    artworkUrl?: string | null;
    playing: boolean;
    elapsedMs: number;
    durationMs: number;
    videoId?: string | null;
  }) =>
    invoke<void>("update_discord_presence", {
      args: {
        title: args.title ?? null,
        artist: args.artist ?? null,
        artwork_url: args.artworkUrl ?? null,
        playing: args.playing,
        elapsed_ms: args.elapsedMs,
        duration_ms: args.durationMs,
        video_id: args.videoId ?? null,
      },
    }),
  updateMediaPosition: (positionMs: number, durationMs: number) => invoke<void>("update_media_position", { positionMs, durationMs }),
  updatePlaybackMetadata: (args: {
    title?: string | null;
    artist?: string | null;
    artwork_url?: string | null;
    playing: boolean;
    liked: boolean;
  }) => invoke<void>("update_playback_metadata", { args }),
  showTrackContextMenu: (args: {
    track: Track;
    liked: boolean;
    downloaded: boolean;
    canRemove: boolean;
  }) => invoke<void>("show_track_context_menu", args),
  checkAppUpdate: () => invoke<UpdateCheckResult | null>("check_app_update"),
  getUpdaterState: () => invoke<UpdaterSnapshot>("get_updater_state"),
  installAvailableUpdate: () => invoke<boolean>("install_available_update"),
  cancelUpdateDownload: () => invoke<void>("cancel_update_download"),
  getAutostartEnabled: () => invoke<boolean>("get_autostart_enabled"),
  setAutostartEnabled: (enabled: boolean) => invoke<boolean>("set_autostart_enabled", { enabled }),
  getArtistHeroArt: (artistName: string, browseId: string, titles: string[]) =>
    invoke<{ hero_url: string; hero_aspect: number } | null>("get_artist_hero_art", {
      artistName,
      browseId,
      titles,
    }),
  resolveVideoInfo: (videoId: string, forceRefresh?: boolean) =>
    invoke<StreamPlaybackInfo>("resolve_video_info", {
      videoId,
      forceRefresh: forceRefresh ?? false,
    }),
  submitYtWorkerResult: (id: string, result: unknown) =>
    invoke<void>("submit_yt_worker_result", { id, result }),
  resolveFallbackCover: (title: string, artist: string) =>
    invoke<string | null>("resolve_fallback_cover", { title, artist }),
  fetchRecommendedUpNext: (seed: Track, queueContext: Track[]) =>
    invoke<Track[]>("fetch_recommended_up_next", { seed, queueContext }),
  recordListenOutcome: (
    track: Track,
    heardMs: number,
    lengthMs: number | null,
    fromAutoplay: boolean,
    upcomingAutoplay: Track[],
    playedAtMs?: number
  ) =>
    invoke<Track[] | null>("record_listen_outcome", {
      track,
      heardMs,
      lengthMs,
      fromAutoplay,
      upcomingAutoplay,
      playedAtMs: playedAtMs ?? null,
    }),
  fetchHomeRecommendations: () =>
    invoke<HomeRecommendationsBundle>("fetch_home_recommendations"),
  audioListDevices: () => invoke<DeviceEndpointInfo[]>("audio_list_devices"),
  audioProbeDevice: (deviceId?: string | null) =>
    invoke<DeviceCapabilities>("audio_probe_device", { deviceId: deviceId ?? null }),
  audioStartTrack: (args: {
    videoId: string;
    streamUrl: string;
    mimeType: string;
    bitrateKbps: number;
    sourceLabel: string;
    loudnessDb?: number | null;
    volume: number;
  }) =>
    invoke<NativeTransportState>("audio_start_track", {
      args: {
        video_id: args.videoId,
        stream_url: args.streamUrl,
        mime_type: args.mimeType,
        bitrate_kbps: args.bitrateKbps,
        source_label: args.sourceLabel,
        loudness_db: args.loudnessDb ?? null,
        volume: args.volume,
      },
    }),
  audioQueueNext: (
    args: {
      videoId: string;
      streamUrl: string;
      mimeType: string;
      bitrateKbps: number;
      sourceLabel: string;
      loudnessDb?: number | null;
      volume: number;
    } | null
  ) =>
    invoke<void>("audio_queue_next", {
      args: args
        ? {
            video_id: args.videoId,
            stream_url: args.streamUrl,
            mime_type: args.mimeType,
            bitrate_kbps: args.bitrateKbps,
            source_label: args.sourceLabel,
            loudness_db: args.loudnessDb ?? null,
            volume: args.volume,
          }
        : null,
    }),
  listLocalLibrary: () => invoke<LocalLibraryBundle>("list_local_library"),
  pickLocalFolder: () => invoke<string | null>("pick_local_folder"),
  addLocalFolder: (path: string) => invoke<LocalLibraryBundle>("add_local_folder", { path }),
  removeLocalFolder: (path: string) => invoke<LocalLibraryBundle>("remove_local_folder", { path }),
  scanLocalFolders: () => invoke<LocalLibraryBundle>("scan_local_folders"),
  audioControl: (action: "pause" | "resume" | "stop" | "seek" | "volume" | "mute" | "state", valueF64?: number) =>
    invoke<NativeTransportState>("audio_control", {
      action,
      valueF64: valueF64 ?? null,
    }),
  audioSyncProcessing: (volume: number, loudnessDb?: number | null) =>
    invoke<NativeTransportState>("audio_sync_processing", {
      loudnessDb: loudnessDb ?? null,
      volume,
    }),
  audioGetSignalPath: (args: {
    webaudioActive: boolean;
    webaudioRateHz?: number | null;
    sourceLabel?: string | null;
    mimeType?: string | null;
    bitrateKbps?: number | null;
    lossless?: boolean | null;
    durationSec?: number | null;
    softwareVolume?: number | null;
  }) =>
    invoke<SignalPathSnapshot>("audio_get_signal_path", {
      args: {
        webaudio_active: args.webaudioActive,
        webaudio_rate_hz: args.webaudioRateHz ?? null,
        source_label: args.sourceLabel ?? null,
        mime_type: args.mimeType ?? null,
        bitrate_kbps: args.bitrateKbps ?? null,
        lossless: args.lossless ?? null,
        duration_sec: args.durationSec ?? null,
        software_volume: args.softwareVolume ?? null,
      },
    }),
};
