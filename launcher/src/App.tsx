import { regionOptions } from "./regions";
import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import {
  Bookmark,
  Check,
  CheckSquare,
  ChevronLeft,
  ChevronRight,
  Compass,
  Copy,
  Download,
  Flame,
  Heart,
  History,
  Home,
  Library,
  ListMusic,
  ListPlus,
  Lock,
  Maximize2,
  Mic2,
  Minus,
  Moon,
  MoreHorizontal,
  Music,
  PanelLeftClose,
  PanelLeftOpen,
  Pencil,
  Pin,
  PinOff,
  Plus,
  QrCode,
  Radio,
  RefreshCw,
  Repeat,
  Repeat1,
  Search,
  Settings,
  Shuffle,
  SlidersHorizontal,
  Smartphone,
  Square,
  Trash2,
  User,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { api } from "./api";
import { shouldReportYouTubePlay } from "./audio/historyThreshold";
import {
  applyRemoteConnectVolume,
  applySliderVolume,
  applyToggleMute,
  effectiveVolume01,
  effectiveVolumePct,
  fromConfigVolume,
  isEffectivelyMuted,
  type LocalVolumeState,
} from "./audio/volumePolicy";
import {
  peekNextQueueIndex,
  reconcilePlayerSession,
  reconcileQueueSnapshot,
  sleepTimerEndsAtMs,
  toRustRepeatMode,
  type AuthoritativePlayerSessionState,
  type LocalQueueCursor,
  type ProjectedQueueView,
  type QueueSnapshotDto,
} from "./state/playbackSync";
import { ArtistLinks } from "./ArtistLinks";
import { SonoraMark } from "./SonoraMark";
import {
  EQ_PRESETS,
  SonoraAudioEngine,
  formatDuration,
} from "./audio/AudioEngine";
import {
  createRecoveryState,
  nextRecoveryAction,
  recordHealthyPlaybackProgress,
  type PlaybackRecoveryState,
} from "./audio/recoveryPolicy";
import { CoverArt, upgradeThumbUrl } from "./components/CoverArt";
import { ConnectDevicesCard } from "./components/ConnectDevicesCard";
import { CollectionContextMenu, ContextMenu, type CollectionContextState, type TrackContextState } from "./components/ContextMenu";
import { EqualizerPanel } from "./components/EqualizerPanel";
import { FullscreenPlayer } from "./components/FullscreenPlayer";
import { GlideSelect } from "./components/GlideSelect";
import { HoldButton } from "./components/HoldButton";
import { InspectorPane, type InspectorTab } from "./components/InspectorPane";
import { OnboardingView } from "./components/OnboardingView";
import {
  AudiobooksView,
  PodcastsView,
  ReleasesView,
  SubsonicView,
} from "./components/PhaseDViews";
import { PhoneQrCard } from "./components/PhoneQrCard";
import { PlaylistFoldersPanel } from "./components/PlaylistFoldersPanel";
import { PulseHeart } from "./components/PulseHeart";
import { RubberSegment } from "./components/RubberSegment";
import { SettingsView } from "./components/SettingsView";
import { EditorialMixArtwork, ShelfCard } from "./components/ShelfCard";
import { ShelfSection } from "./components/ShelfSection";
import { EmptyState, PageHeader } from "./components/PageChrome";
import { SmartPlaylistsPanel, loadSmartMix } from "./components/SmartPlaylistsPanel";
import { SignalPathModal } from "./components/SignalPathModal";
import { TogetherView, toRoomTrack, fromRoomTrack } from "./components/TogetherView";
import { RoomCode, roomIdentity } from "./together/crypto";
import { RoomSession, type RoomPlayer, type RoomView } from "./together/session";
import { UsersRound } from "lucide-react";
import { DownloadsView, RadioView, ReplayView, SearchView } from "./components/SubViews";
import { SwipeToast, type SwipeToastVariant } from "./components/SwipeToast";
import {
  TrackRow,
  clearGlobalTrackSelection,
  setTrackRowPlaybackMirror,
} from "./components/TrackRow";
import {
  LosslessWaveMark,
  TransportNextGlyph,
  TransportPauseGlyph,
  TransportPlayGlyph,
  TransportPrevGlyph,
  WaveformBars,
} from "./components/TransportGlyphs";
import { ElasticSlider } from "./components/ElasticSlider";
import { WarmTooltip } from "./components/WarmTooltip";

function isRegularSpotifyPlaylist(s: SpotifySyncLink): boolean {
  const folder = s.folder_name?.split(/\s*[/\\>]\s*/).map(name => name.trim().toLowerCase()) ?? [];
  const generatedFolder = folder.some(name => /^(blends?|mix(?:es)?)$/.test(name));
  const generatedBySpotify = s.owner_name?.trim().toLowerCase() === "spotify" && /^(daily mix|discover weekly|release radar|daylist|blend\b|.*\b mix\b)/i.test(s.title);
  return !generatedFolder && !generatedBySpotify;
}

function mixSortRank(title: string): number {
  const lower = title.toLowerCase();
  if (lower.includes("supermix")) return 0;
  const num = title.match(/\b(\d+)\b/);
  if (num) return Number(num[1]);
  if (lower.includes("discover")) return 900;
  if (lower.includes("release radar")) return 901;
  if (lower.includes("replay") || lower.includes("archive")) return 902;
  return 999;
}

function sortMixItemsByNumber<T extends { title: string }>(items: T[]): T[] {
  return [...items]
    .map((item, idx) => ({ item, idx, rank: mixSortRank(item.title) }))
    .sort((a, b) => (a.rank !== b.rank ? a.rank - b.rank : a.idx - b.idx))
    .map((entry) => entry.item);
}

function formatRuntimeSummary(tracks: Track[]): string {
  const totalMs = tracks.reduce((sum, t) => sum + Math.max(0, t.duration_ms ?? 0), 0);
  if (totalMs <= 0) return "";
  const totalMins = Math.round(totalMs / 60000);
  const hrs = Math.floor(totalMins / 60);
  const mins = totalMins % 60;
  if (hrs > 0) return mins > 0 ? `${hrs} hr ${mins} min` : `${hrs} hr`;
  return `${Math.max(1, totalMins)} min`;
}

function cleanShelfArtist(raw?: string | null): string {
  if (!raw) return "";
  const parts = raw
    .split(/\s*[•·]\s*/)
    .map((s) => s.trim())
    .filter(Boolean);
  const filtered = parts.filter((seg) => {
    const lower = seg.toLowerCase();
    if (
      ["song", "video", "single", "ep", "album", "playlist", "podcast", "episode", "artist"].includes(
        lower
      )
    ) {
      return false;
    }
    if (/^\d[\d.,]*\s*[kmb]?\+?\s*(views?|plays?|listeners?|subscribers?|songs?|tracks?)$/i.test(seg)) {
      return false;
    }
    if (/^(19|20)\d{2}$/.test(seg) || /^\d{1,2}:\d{2}(:\d{2})?$/.test(seg)) {
      return false;
    }
    return true;
  });
  return (filtered.length > 0 ? filtered.join(" · ") : raw).trim();
}
import type {
  AccountProfile,
  AppConfig,
  BrowsePage,
  ConnectCTrack,
  ConnectRemoteDevice,
  ConnectSessionView,
  DeviceEqProfile,
  DownloadedTrack,
  GeneratedMix,
  FollowedArtist,
  IntegrationsStatus,
  LocalLibraryBundle,
  LyricsBundle,
  PlayEntry,
  PlaylistFolder,
  PlaylistSummary,
  RadioStation,
  ReplayStats,
  SearchBundle,
  ShelfItem,
  SkipSegment,
  SongBio,
  SpotifyMix,
  SpotifySyncLink,
  StreamPlaybackInfo,
  SyncStatus,
  Track,
  YtmLibraryBundle,
} from "./types";

type TabKey =
  | "home"
  | "explore"
  | "radio"
  | "podcasts"
  | "audiobooks"
  | "releases"
  | "subsonic"
  | "library"
  | "liked"
  | "history"
  | "downloads"
  | "replay"
  | "wrapped"
  | "listening"
  | "together"
  | "spotify"
  | "settings"
  | "search"
  | "playlist"
  | "artist"
  | "browse";

type ToastItem = {
  key: number;
  message: string;
  variant?: SwipeToastVariant;
  undoLabel?: string;
  onUndo?: () => void;
};

function isArtistCard(item: ShelfItem): boolean {
  if (typeof item.is_artist === "boolean") return item.is_artist;
  return Boolean(item.browse_id?.startsWith("UC") && !item.video_id && !item.playlist_id);
}

function inferToastVariant(msg: string): SwipeToastVariant {
  const lower = msg.toLowerCase();
  if (
    /failed|error|timed out|timeout|unavailable|invalid|504|502|503|404|403|401|could not|cannot|unable/i.test(
      lower
    )
  ) {
    return "error";
  }
  if (/syncing|fetching|loading|pairing|refreshing|starting/i.test(lower)) {
    return "info";
  }
  return "success";
}

function parseDurationTextSec(text?: string | null): number | null {
  if (!text) return null;
  const parts = text.trim().split(":").map(Number);
  if (parts.some((n) => !Number.isFinite(n) || n < 0)) return null;
  if (parts.length === 2) return parts[0] * 60 + parts[1];
  if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2];
  return null;
}

type PlaybackContextRef = {
  id: string;
  kind: "playlist" | "album" | "artist" | "radio" | "mix";
  title: string;
  subtitle: string;
  cover: string | null;
  playlistId?: string | null;
  browseId?: string | null;
  artistName?: string | null;
  stationUrl?: string | null;
  trackIds: string[];
};

function connectTrack(track: Track): ConnectCTrack {
  return {id:track.id, title:track.title, artist:track.artist, thumb:track.thumbnail_url, length:track.duration_text, album:track.album_name};
}

function localTrack(track: ConnectCTrack): Track {
  return {id:track.id, title:track.title, artist:track.artist ?? "", thumbnail_url:track.thumb, duration_text:track.length, album_name:track.album, is_explicit:false};
}

const RECENT_CONTEXTS_STORAGE_KEY = "sonora_recent_contexts_v1";

function loadStoredContexts(): PlaybackContextRef[] {
  try {
    const raw = window.localStorage.getItem(RECENT_CONTEXTS_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as PlaybackContextRef[]).slice(0, 8) : [];
  } catch {
    return [];
  }
}

export const App: React.FC = () => {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [proxyPort, setProxyPort] = useState<number>(0);
  const [integrations, setIntegrations] = useState<IntegrationsStatus | null>(null);
  const [profile, setProfile] = useState<AccountProfile | null>(null);
  const [playlists, setPlaylists] = useState<PlaylistSummary[]>([]);
  const [playlistFolders, setPlaylistFolders] = useState<PlaylistFolder[]>([]);
  const [connectView, setConnectView] = useState<ConnectSessionView | null>(null);
  const roomRef = useRef<RoomSession | null>(null);
  const roomPlayerRef = useRef<RoomPlayer | null>(null);
  const [roomView, setRoomView] = useState<RoomView | null>(null);
  const [roomPicksPlayNow, setRoomPicksPlayNow] = useState(() => localStorage.getItem("sonora:room-picks-play-now") !== "off");
  const [roomStarting, setRoomStarting] = useState(false);
  const [syncStatus, setSyncStatus] = useState<SyncStatus | null>(null);
  const [playlistDescDraft, setPlaylistDescDraft] = useState<string>("");
  const [playlistCoverDraft, setPlaylistCoverDraft] = useState<string>("");
  const [playlistEditOpen, setPlaylistEditOpen] = useState(false);
  const [playlistEditSaving, setPlaylistEditSaving] = useState(false);
  const [playlistImageLoading, setPlaylistImageLoading] = useState(false);
  const [playlistFolderDraft, setPlaylistFolderDraft] = useState("");
  const playlistUploadRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!playlistEditOpen) return;
    const close = (e: KeyboardEvent) => { if (e.key === "Escape") setPlaylistEditOpen(false); };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [playlistEditOpen]);
  const [playlistMenuOpen, setPlaylistMenuOpen] = useState(false);
  const [playlistSelectMode, setPlaylistSelectMode] = useState(false);
  const playlistRemovalRef = useRef(false);
  const [playlistRemoving, setPlaylistRemoving] = useState(false);
  const [playlistSelectedPos, setPlaylistSelectedPos] = useState<number[]>([]);
  const [playlistSearchDraft, setPlaylistSearchDraft] = useState("");
  const [playlistSortBy, setPlaylistSortBy] = useState<"custom" | "title" | "artist" | "album" | "duration">(() => {
    try {
      const saved = localStorage.getItem("sonora:playlist-sort-by");
      if (saved === "custom" || saved === "title" || saved === "artist" || saved === "album" || saved === "duration") {
        return saved;
      }
    } catch {}
    return "custom";
  });
  const [playlistSortDesc, setPlaylistSortDesc] = useState(() => {
    try {
      return localStorage.getItem("sonora:playlist-sort-desc") === "true";
    } catch {
      return false;
    }
  });
  useEffect(() => {
    try {
      localStorage.setItem("sonora:playlist-sort-by", playlistSortBy);
      localStorage.setItem("sonora:playlist-sort-desc", String(playlistSortDesc));
    } catch {}
  }, [playlistSortBy, playlistSortDesc]);
  const [activeContext, setActiveContext] = useState<PlaybackContextRef | null>(null);
  const [recentContexts, setRecentContexts] = useState<PlaybackContextRef[]>(() => loadStoredContexts());
  const [remoteTargetId, setRemoteTargetId] = useState<string | null>(null);
  const [remoteOptimistic, setRemoteOptimistic] = useState<{
    devId: string;
    playing?: boolean;
    track?: ConnectCTrack;
    queue?: ConnectCTrack[];
    posSec?: number;
    volumePct?: number;
    shuffle?: boolean;
    repeat?: "off" | "all" | "one";
    at: number;
  } | null>(null);
  const remoteVolTimerRef = useRef<number | null>(null);
  const [likedIds, setLikedIds] = useState<Set<string>>(new Set());
  const [likedTracks, setLikedTracks] = useState<Track[]>([]);
  const [recent, setRecent] = useState<PlayEntry[]>([]);
  const [playTimestamps, setPlayTimestamps] = useState<number[]>([]);
  const [followedArtists, setFollowedArtists] = useState<FollowedArtist[]>([]);
  const mainScrollRef = useRef<HTMLElement>(null);
  const refreshListening = useCallback(() => { api.listListeningTimestamps().then(setPlayTimestamps).catch(() => {}); }, []);
  const [likedSort, setLikedSort] = useState<"latest" | "title" | "artist" | "album" | "duration">("latest");
  const [likedReverse, setLikedReverse] = useState(false);
  const [historyOldest, setHistoryOldest] = useState(false);
  const sortedLiked = useMemo(() => {
    const tracks = [...likedTracks];
    if (likedSort === "title") tracks.sort((a, b) => a.title.localeCompare(b.title));
    if (likedSort === "artist") tracks.sort((a, b) => a.artist.localeCompare(b.artist));
    if (likedSort === "album") tracks.sort((a, b) => (a.album_name ?? "").localeCompare(b.album_name ?? ""));
    if (likedSort === "duration") tracks.sort((a, b) => (a.duration_ms ?? 0) - (b.duration_ms ?? 0));
    return likedReverse ? tracks.reverse() : tracks;
  }, [likedTracks, likedSort, likedReverse]);
  const sortedHistory = useMemo(() => historyOldest ? [...recent].reverse() : recent, [recent, historyOldest]);
  const likedSortButton = (key: typeof likedSort, label: string) => (
    <button type="button" title={key === "latest" ? (likedReverse ? "Sort newest first" : "Sort oldest first") : `Sort by ${label}`} className={`track-table-sort-btn${likedSort === key ? " is-active" : ""}`}
      onClick={() => {
        if (likedSort === key) setLikedReverse((v) => !v);
        else { setLikedSort(key); setLikedReverse(false); }
      }}>
      {label}{likedSort === key ? (key === "latest" ? (likedReverse ? " \u2191" : " \u2193") : (likedReverse ? " \u2193" : " \u2191")) : ""}
    </button>
  );
  const likedHeader = (
    <div className={`track-table-head is-sortable liked-table-head${config?.compact_rows ? " compact" : ""}`}>
      <span className="track-table-head-num">{likedSortButton("latest", "#")}</span>
      <span className="track-table-head-spacer" />
      <span className="track-table-head-title">{likedSortButton("title", "Title")} / {likedSortButton("artist", "Artist")}</span>
      <span className="track-table-head-album">{likedSortButton("album", "Album")}</span>
      <span className="track-table-head-actions" />
      <span className="track-table-head-dur">{likedSortButton("duration", "Time")}</span>
    </div>
  );
  const [downloads, setDownloads] = useState<DownloadedTrack[]>([]);
  const [localLibrary, setLocalLibrary] = useState<LocalLibraryBundle>({ folders: [], tracks: [] });
  const [spotifySyncs, setSpotifySyncs] = useState<SpotifySyncLink[]>([]);
  const [ignoredUnmatchedByPlaylist, setIgnoredUnmatchedByPlaylist] = useState<Record<string, string[]>>({});
  const spotifySyncByLocalId = useMemo(() => {
    const map = new Map<string, SpotifySyncLink>();
    for (const s of spotifySyncs) {
      map.set(s.local_playlist_id, s);
    }
    return map;
  }, [spotifySyncs]);
  const [spotifyMixes, setSpotifyMixes] = useState<SpotifyMix[]>([]);
  const [dailyMixes, setDailyMixes] = useState<GeneratedMix[]>([]);
  const [spotifySyncTarget, setSpotifySyncTarget] = useState<string | null>(null);
  const spotifySyncTargetRef = useRef<string | null>(null);
  const beginSpotifySync = (target: string) => {
    if (spotifySyncTargetRef.current !== null) return false;
    spotifySyncTargetRef.current = target;
    setSpotifySyncTarget(target);
    return true;
  };
  const endSpotifySync = () => {
    spotifySyncTargetRef.current = null;
    setSpotifySyncTarget(null);
    setSpotifySyncProgress(null);
  };
  const [spotifySyncProgress, setSpotifySyncProgress] = useState<{
    current: string;
    index: number;
    count: number;
  } | null>(null);
  const [spotifyFolderFilter, setSpotifyFolderFilter] = useState<string>("all");

  const [tab, setTab] = useState<TabKey>("home");
  const [libraryView, setLibraryView] = useState<"overview" | "playlists" | "artists" | "smart">("overview");
  const [homeChip, setHomeChip] = useState<"all" | "recents" | "playlists" | "liked">("all");
  const [historyStack, setHistoryStack] = useState<TabKey[]>(["home"]);
  const [toast, setToast] = useState<ToastItem | null>(null);

  const [homePage, setHomePage] = useState<BrowsePage | null>(null);
  const [ytmMixesPage, setYtmMixesPage] = useState<BrowsePage | null>(null);
  const [explorePage, setExplorePage] = useState<BrowsePage | null>(null);
  const [chartsCountry, setChartsCountry] = useState<string>("US");
  const [ytmLibrary, setYtmLibrary] = useState<YtmLibraryBundle | null>(null);
  const [browseDetail, setBrowseDetail] = useState<{
    title: string;
    browseId?: string | null;
    initialThumb?: string | null;
    artist?: string | null;
    page: BrowsePage | null;
  } | null>(null);
  const [artistView, setArtistView] = useState<{
    name: string;
    browseId?: string | null;
    page: BrowsePage | null;
    heroUrl?: string | null;
  } | null>(null);
  const [activePlaylist, setActivePlaylist] = useState<{ summary: PlaylistSummary; tracks: Track[] } | null>(null);
  const [playlistRenameDraft, setPlaylistRenameDraft] = useState<string | null>(null);
  useEffect(() => { setPlaylistSortBy("custom"); setPlaylistSortDesc(false); setPlaylistSelectMode(false); setPlaylistSelectedPos([]); }, [activePlaylist?.summary.id]);

  const [searchQuery, setSearchQuery] = useState("");
  const [searchBundle, setSearchBundle] = useState<SearchBundle | null>(null);
  const [searching, setSearching] = useState(false);

  const [radioStations, setRadioStations] = useState<RadioStation[]>([]);
  const [radioLoading, setRadioLoading] = useState(false);
  const [activeRadio, setActiveRadio] = useState<RadioStation | null>(null);
  const activeRadioRef = useRef<RadioStation | null>(null);

  const [replayStats, setReplayStats] = useState<ReplayStats | null>(null);
  const [replayDays, setReplayDays] = useState(365);

  const [queue, setQueue] = useState<Track[]>([]);
  const [queueIndex, setQueueIndex] = useState<number>(-1);
  const [playing, setPlaying] = useState(false);
  const [currentSec, setCurrentSec] = useState(0);
  const [durationSec, setDurationSec] = useState(0);
  const [shuffled, setShuffled] = useState(false);
  const shuffledRef = useRef<boolean>(false);
  shuffledRef.current = shuffled;
  const queueCursorRef = useRef<LocalQueueCursor>({ epoch: 0, revision: 0 });
  const playbackEpochRef = useRef(0);
  const streamGuardRef = useRef(0);
  const restoredAwaitingPlayRef = useRef(false);
  const [repeatMode, setRepeatMode] = useState<"off" | "all" | "one">("off");
  const [volume, setVolume] = useState(80);
  const [muted, setMuted] = useState(false);
  const preMuteVolumeRef = useRef<number>(80);
  const mutedRef = useRef<boolean>(false);
  mutedRef.current = muted;
  const volumePersistTimerRef = useRef<number | null>(null);
  const [seekEpoch, setSeekEpoch] = useState(0);
  const [scrubPreviewSec, setScrubPreviewSec] = useState<number | null>(null);
  const seekLockUntilRef = useRef<number>(0);
  const isScrubbingRef = useRef<boolean>(false);
  const pendingTransferRef = useRef<{
    trackId: string;
    seekSec: number;
    shouldPlay: boolean;
    sourceDeviceId?: string;
    projectionStartedAt?: number;
  } | null>(null);
  const [connectPopoverOpen, setConnectPopoverOpen] = useState(false);
  const [speedDialPage, setSpeedDialPage] = useState(0);
  const speedDialPagerRef = useRef<HTMLDivElement>(null);
  const speedDialDragRef = useRef<{ x: number; left: number; dragged: boolean } | null>(null);
  const speedDialSuppressClick = useRef(false);
  const [selectedDialKey, setSelectedDialKey] = useState<string | null>(null);
  const [artworkLightbox, setArtworkLightbox] = useState<{
    url: string;
    title: string;
    subtitle?: string;
    mix?: { covers: string[]; paletteIndex: number };
  } | null>(null);
  const [streamInfo, setStreamInfo] = useState<StreamPlaybackInfo | null>(null);
  const streamInfoRef = useRef<StreamPlaybackInfo | null>(null);
  streamInfoRef.current = streamInfo;
  const [, setActiveArtistPhoto] = useState<string | null>(null);
  const ytWorkerRef = useRef<HTMLIFrameElement | null>(null);
  const ytWorkerReadyRef = useRef(false);
  const ytWorkerQueueRef = useRef<unknown[]>([]);

  const [lyrics, setLyrics] = useState<LyricsBundle | null>(null);
  const [lyricsLoading, setLyricsLoading] = useState(false);
  const [audioReady, setAudioReady] = useState(false);
  const audioReadyRef = useRef(false);
  audioReadyRef.current = audioReady;
  const pendingSeekRef = useRef<number | null>(null);
  const [playbackError, setPlaybackError] = useState<string | null>(null);
  const [streamBuffering, setStreamBuffering] = useState(false);

  const applyCoreQueueSnapshot = useCallback(
    (snap: QueueSnapshotDto | null | undefined): ProjectedQueueView | null => {
      if (!snap) return null;
      const projected = reconcileQueueSnapshot(queueCursorRef.current, snap);
      if (!projected) return null;
      queueCursorRef.current = { epoch: projected.epoch, revision: projected.revision };
      queueRef.current = projected.tracks;
      queueIndexRef.current = projected.currentIndex;
      repeatModeRef.current = projected.repeatMode;
      shuffledRef.current = projected.shuffled;
      autoplayIdsRef.current = projected.autoplayIds;
      playbackEpochRef.current = Math.max(playbackEpochRef.current, projected.epoch);
      setQueue(projected.tracks);
      setQueueIndex(projected.currentIndex);
      setRepeatMode(projected.repeatMode);
      setShuffled(projected.shuffled);
      return projected;
    },
    [],
  );

  const applyCorePlayerState = useCallback(
    (player: AuthoritativePlayerSessionState | null | undefined) => {
      if (!player || typeof player.epoch !== "number") return null;
      if (player.sleep_timer !== undefined) {
        setSleepEndAt(sleepTimerEndsAtMs(player.sleep_timer));
      }
      const reconciled = reconcilePlayerSession(
        {
          epoch: playbackEpochRef.current,
          isPlaying: playingRef.current,
          isBuffering: false,
          currentSec: currentSecRef.current,
          durationSec: durationSecRef.current,
          error: null,
        },
        player,
      );
      if (reconciled.epoch > playbackEpochRef.current) {
        playbackEpochRef.current = reconciled.epoch;
      }
      if (reconciled.error) setPlaybackError(reconciled.error);
      return reconciled;
    },
    [],
  );

  const applyCoreResult = useCallback(
    (res: { queue?: QueueSnapshotDto; player?: AuthoritativePlayerSessionState } | null | undefined) => {
      if (!res) return null;
      const projected = applyCoreQueueSnapshot(res.queue);
      applyCorePlayerState(res.player);
      return projected;
    },
    [applyCoreQueueSnapshot, applyCorePlayerState],
  );

  // Hydrate authoritative RustCore queue & PlayerSessionState snapshot once on startup.
  useEffect(() => {
    let alive = true;
    api
      .corePlaybackSnapshot()
      .then((snap) => {
        if (!alive || !snap) return;
        const projected = applyCoreQueueSnapshot(snap.queue);
        const reconciled = applyCorePlayerState(snap.player);
        if (projected && projected.tracks.length > 0 && projected.currentIndex >= 0 && !playingRef.current) {
          // Restored session always comes back paused so startup never blasts audio unexpectedly.
          restoredAwaitingPlayRef.current = true;
          const active = projected.tracks[projected.currentIndex];
          currentSongRef.current = active;
          const restoredSec = reconciled ? reconciled.currentSec : 0;
          const restoredDur =
            reconciled && reconciled.durationSec > 0
              ? reconciled.durationSec
              : active.duration_ms
                ? active.duration_ms / 1000
                : parseDurationTextSec(active.duration_text) ?? 0;
          currentSecRef.current = restoredSec;
          durationSecRef.current = restoredDur;
          setCurrentSec(restoredSec);
          setDurationSec(restoredDur);
          setPlaying(false);
        }
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [applyCoreQueueSnapshot, applyCorePlayerState]);
  const [, setBio] = useState<SongBio | null>(null);
  const [skipSegments, setSkipSegments] = useState<SkipSegment[]>([]);
  const [tasteTracks, setTasteTracks] = useState<Track[]>([]);

  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("queue");
  const [panelKind, setPanelKind] = useState<"inspector" | "together">("inspector");
  const reducedMotion = Boolean(useReducedMotion() || config?.reduce_motion);
  const togglePanel = (kind: "inspector" | "together") => {
    setInspectorOpen(open => panelKind === kind ? !open : true);
    setPanelKind(kind);
  };
  const [fullscreenOpen, setFullscreenOpen] = useState(false);
  const [signalPathOpen, setSignalPathOpen] = useState(false);
  const [nativeAudioActive, setNativeAudioActive] = useState(false);
  const nativeAudioActiveRef = useRef(false);
  const gaplessNextStreamMapRef = useRef<Map<string, StreamPlaybackInfo>>(new Map());
  const gaplessQueuedForRef = useRef<{ currentId: string; nextId: string; nextIdx: number } | null>(null);
  const gaplessResolvingKeyRef = useRef<string | null>(null);
  const gaplessHandoffIdRef = useRef<string | null>(null);
  const gaplessSkipStopRef = useRef<boolean>(false);
  const lastGaplessCountRef = useRef<number>(0);
  const [accountOpen, setAccountOpen] = useState(false);
  const [accountQrOpen, setAccountQrOpen] = useState(false);
  const [eqPopoverOpen, setEqPopoverOpen] = useState(false);
  const [sleepPopoverOpen, setSleepPopoverOpen] = useState(false);
  const [sleepEndAt, setSleepEndAt] = useState<number | null>(null);
  const [sleepRemainingMin, setSleepRemainingMin] = useState<number | null>(null);
  const [playlistPickerTrack, setPlaylistPickerTrack] = useState<Track | null>(null);
  const [showCreateInPicker, setShowCreateInPicker] = useState(false);
  const [pickerExistingIds, setPickerExistingIds] = useState<Set<string>>(() => new Set());
  const [playlistFilterDraft, setPlaylistFilterDraft] = useState("");
  const [newPlaylistDraft, setNewPlaylistDraft] = useState("");
  const [ctxMenu, setCtxMenu] = useState<TrackContextState | null>(null);
  const [collectionMenu, setCollectionMenu] = useState<CollectionContextState | null>(null);
  const [artistBioExpanded, setArtistBioExpanded] = useState(false);
  useEffect(() => setArtistBioExpanded(false), [artistView?.browseId, artistView?.name]);
  const [downloadingIds, setDownloadingIds] = useState<Set<string>>(new Set());
  const pendingRemoveRef = useRef<(() => void) | null>(null);

  const [spotifyUrlDraft, setSpotifyUrlDraft] = useState("");
  const [busy, setBusy] = useState(false);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const engineRef = useRef<SonoraAudioEngine | null>(null);
  const scrobbledCurrentRef = useRef<string | null>(null);
  const ytmReportedRef = useRef<string | null>(null);
  const playStartWallRef = useRef<number>(0);
  const recordedPlayAtRef = useRef<number>(0);
  const playHeardMsRef = useRef<number>(0);
  const lastTickWallMsRef = useRef<number>(0);
  const autoplayIdsRef = useRef<Set<string>>(new Set());
  const recoveryStateRef = useRef<PlaybackRecoveryState>(createRecoveryState());
  const recoveryTimerRef = useRef<number | null>(null);
  const recoveryInFlightRef = useRef<boolean>(false);
  const clearRecoveryTimer = useCallback(() => {
    if (recoveryTimerRef.current !== null) {
      window.clearTimeout(recoveryTimerRef.current);
      recoveryTimerRef.current = null;
    }
  }, []);
  const resetPlaybackRecovery = useCallback((trackId: string | null = null) => {
    clearRecoveryTimer();
    recoveryInFlightRef.current = false;
    recoveryStateRef.current = createRecoveryState(trackId);
  }, [clearRecoveryTimer]);
  const [playSeq, setPlaySeq] = useState<number>(0);

  const localSong = queueIndex >= 0 && queueIndex < queue.length ? queue[queueIndex] : null;
  const downloadedIds = useMemo(() => new Set(downloads.map((d) => d.track.id)), [downloads]);
  const compactRows = config?.compact_rows ?? false;

  // Spotify-style unified Connect remote device target:
  // when remoteTargetId points to an online device (or another paired device is playing while desktop is paused),
  // the main player dock & fullscreen controls operate directly on that device!
  const remoteTargetDevice = useMemo<ConnectRemoteDevice | null>(() => {
    if (!connectView || connectView.devices.length === 0) return null;
    if (remoteTargetId) {
      const explicit = connectView.devices.find((d) => d.id === remoteTargetId);
      if (explicit) return explicit;
    }
    if (!playing && !activeRadio && connectView.active_id && connectView.active_id !== connectView.my_id) {
      const activeDev = connectView.devices.find((d) => d.id === connectView.active_id);
      const st = (activeDev?.state ?? {}) as { playing?: boolean; track?: { id?: string } | null };
      if (activeDev && st.playing && st.track?.id) return activeDev;
    }
    return null;
  }, [connectView, remoteTargetId, playing, activeRadio]);

  useEffect(() => {
    if (remoteTargetId && connectView && !connectView.devices.some((d) => d.id === remoteTargetId)) {
      setRemoteTargetId(null);
    }
  }, [remoteTargetId, connectView]);

  const remoteStateParsed = useMemo(() => {
    if (!remoteTargetDevice) return null;
    const st = (remoteTargetDevice.state ?? {}) as {
      track?: ConnectCTrack | null;
      queue?: ConnectCTrack[];
      playing?: boolean;
      buffering?: boolean;
      pos?: number;
      volume?: number;
      shuffle?: boolean;
      repeat?: string;
    };
    const opt =
      remoteOptimistic &&
      remoteOptimistic.devId === remoteTargetDevice.id &&
      Date.now() - remoteOptimistic.at < 4500 &&
      !(remoteOptimistic.track && st.track?.id === remoteOptimistic.track.id && remoteTargetDevice.received_at >= remoteOptimistic.at)
        ? remoteOptimistic
        : null;
    const remoteTrack = opt?.track && opt.track.id !== st.track?.id ? opt.track : st.track;
    const track: Track | null = remoteTrack?.id
      ? {
          id: remoteTrack.id,
          title: remoteTrack.title,
          artist: remoteTrack.artist || "",
          album_name: remoteTrack.album ?? null,
          thumbnail_url: remoteTrack.thumb ?? null,
          duration_text: remoteTrack.length ?? null,
          duration_ms: remoteTrack.length ? (parseDurationTextSec(remoteTrack.length) ?? 0) * 1000 || null : null,
          is_explicit: false,
        }
      : null;
    const remPlaying = opt?.playing ?? Boolean(st.playing);
    const basePosSec =
      opt?.posSec !== undefined
        ? opt.posSec
        : typeof st.pos === "number"
          ? Math.max(0, st.pos / 1000)
          : 0;
    const durSec = parseDurationTextSec(remoteTrack?.length) ?? 0;
    const volPct =
      opt?.volumePct !== undefined
        ? opt.volumePct
        : typeof st.volume === "number"
          ? Math.round(Math.max(0, Math.min(1, st.volume)) * 100)
          : volume;
    const remShuffle = opt?.shuffle ?? Boolean(st.shuffle);
    const remRepeat: "off" | "all" | "one" =
      opt?.repeat ?? (st.repeat === "one" ? "one" : st.repeat === "all" ? "all" : "off");
    const upcoming = (opt?.queue ?? st.queue ?? []).map((entry): Track => ({
      id: entry.id, title: entry.title, artist: entry.artist || "", album_name: entry.album ?? null,
      thumbnail_url: entry.thumb ?? null, duration_text: entry.length ?? null,
      duration_ms: entry.length ? (parseDurationTextSec(entry.length) ?? 0) * 1000 || null : null, is_explicit: false,
    }));
    return {
      dev: remoteTargetDevice,
      track,
      upcoming,
      playing: remPlaying,
      buffering: Boolean(st.buffering),
      basePosSec,
      durSec,
      volPct,
      shuffle: remShuffle,
      repeat: remRepeat,
      receivedAt: opt ? opt.at : remoteTargetDevice.received_at,
    };
  }, [remoteTargetDevice, remoteOptimistic, volume]);

  const [remoteTickNow, setRemoteTickNow] = useState<number>(() => Date.now());
  useEffect(() => {
    if (!remoteStateParsed || !remoteStateParsed.playing) return;
    const id = window.setInterval(() => setRemoteTickNow(Date.now()), 250);
    return () => window.clearInterval(id);
  }, [Boolean(remoteStateParsed), remoteStateParsed?.playing]);

  const currentSong = remoteStateParsed ? remoteStateParsed.track : localSong;
  const currentLiked = currentSong ? likedIds.has(currentSong.id) : false;
  const effectivePlaying = remoteStateParsed ? remoteStateParsed.playing : playing;
  const effectiveBuffering = Boolean(currentSong && effectivePlaying && (remoteStateParsed ? remoteStateParsed.buffering : !audioReady || streamBuffering) && !activeRadio);
  const effectiveDurationSec = remoteStateParsed
    ? remoteStateParsed.durSec
    : durationSec;
  const effectiveCurrentSec = remoteStateParsed
    ? Math.min(
        effectiveDurationSec > 0 ? effectiveDurationSec : 99999,
        remoteStateParsed.basePosSec +
          (remoteStateParsed.playing && remoteStateParsed.receivedAt > 0
            ? Math.max(0, (remoteTickNow - remoteStateParsed.receivedAt) / 1000)
            : 0)
      )
    : currentSec;
  const effectiveVolume = remoteStateParsed
    ? remoteStateParsed.volPct
    : effectiveVolumePct({ volume, muted, preMuteVolume: preMuteVolumeRef.current });
  const effectiveMuted = remoteStateParsed ? remoteStateParsed.volPct === 0 : isEffectivelyMuted({ volume, muted, preMuteVolume: preMuteVolumeRef.current });
  const effectiveShuffled = remoteStateParsed ? remoteStateParsed.shuffle : shuffled;
  const effectiveRepeatMode = remoteStateParsed ? remoteStateParsed.repeat : repeatMode;
  const effectiveQueue = useMemo(() => remoteStateParsed ? [...(remoteStateParsed.track ? [remoteStateParsed.track] : []), ...remoteStateParsed.upcoming] : queue, [remoteStateParsed, queue]);
  const effectiveQueueIndex = remoteStateParsed ? (remoteStateParsed.track ? 0 : -1) : queueIndex;

  const [playlistActivity, setPlaylistActivity] = useState<Record<string, number>>(() => {
    try {
      const stored: unknown = JSON.parse(localStorage.getItem("sonora:playlist-activity") || "{}");
      if (stored && typeof stored === "object" && !Array.isArray(stored)) {
        return Object.fromEntries(Object.entries(stored).filter(([, at]) => typeof at === "number" && Number.isFinite(at)));
      }
    } catch {}
    return {};
  });
  const touchPlaylist = useCallback((id: string) => {
    setPlaylistActivity((previous) => {
      const next = Object.fromEntries(Object.entries({ ...previous, [id]: Date.now() }).sort((a,b) => b[1] - a[1]).slice(0, 250));
      try { localStorage.setItem("sonora:playlist-activity", JSON.stringify(next)); } catch {}
      return next;
    });
  }, []);
  const knownPlaylistIds = useRef<Set<string> | null>(null);
  useEffect(() => {
    if (!playlists.length) return;
    if (knownPlaylistIds.current) {
      for (const playlist of playlists) {
        if (!knownPlaylistIds.current.has(playlist.id) && playlist.source !== "spotify") touchPlaylist(playlist.id);
      }
    }
    knownPlaylistIds.current = new Set(playlists.map((playlist) => playlist.id));
  }, [playlists, touchPlaylist]);
  const sidebarPlaylists = useMemo(() => [...playlists].sort((a, b) =>
    (playlistActivity[b.id] ?? 0) - (playlistActivity[a.id] ?? 0) || a.position - b.position
  ), [playlists, playlistActivity]);

  const rememberPlaybackContext = useCallback((ctx: PlaybackContextRef | null) => {
    setActiveContext(ctx);
    if (!ctx) return;
    if (ctx.kind === "playlist" && ctx.playlistId) touchPlaylist(ctx.playlistId);
    setRecentContexts((prev) => {
      const next = [ctx, ...prev.filter((x) => x.id !== ctx.id)].slice(0, 8);
      try {
        window.localStorage.setItem(RECENT_CONTEXTS_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore storage quota errors
      }
      return next;
    });
  }, [touchPlaylist]);

  // Keep active source indicator lit ONLY while the currently playing song belongs to that playlist/album/artist
  const effectiveContextId = useMemo<string | null>(() => {
    if (activeRadio) return `radio:${activeRadio.stream_url}`;
    if (!activeContext || !currentSong) return null;
    if (
      activeContext.trackIds.length === 0 ||
      activeContext.trackIds.includes(currentSong.id) ||
      (activeContext.kind === "artist" &&
        activeContext.artistName &&
        currentSong.artist.toLowerCase().includes(activeContext.artistName.toLowerCase()))
    ) {
      return activeContext.id;
    }
    return null;
  }, [activeContext, activeRadio, currentSong]);

  // Compute real daily listening streak from play history
  const listeningStreak = useMemo(() => {
    const daySet = new Set<string>();
    const fmtDay = (d: Date) =>
      `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
        d.getDate()
      ).padStart(2, "0")}`;
    const todayStr = fmtDay(new Date());
    let todayPlays = 0;
    for (const timestamp of playTimestamps) {
      if (!timestamp) continue;
      const ds = fmtDay(new Date(timestamp));
      daySet.add(ds);
      if (ds === todayStr) todayPlays++;
    }
    if (daySet.size === 0) return { days: 0, playedToday: false, todayPlays: 0 };
    const playedToday = daySet.has(todayStr);
    const cursor = new Date();
    if (!playedToday) {
      cursor.setDate(cursor.getDate() - 1);
      if (!daySet.has(fmtDay(cursor))) {
        return { days: 0, playedToday: false, todayPlays: 0 };
      }
    }
    let days = 0;
    while (daySet.has(fmtDay(cursor))) {
      days++;
      cursor.setDate(cursor.getDate() - 1);
    }
    return { days, playedToday, todayPlays };
  }, [playTimestamps]);

  useEffect(() => { refreshListening(); }, [recent, refreshListening]);
  useEffect(() => {
    if (tab !== "replay" && tab !== "wrapped" && tab !== "listening") return;
    let active = true;
    api.getReplayStats(replayDays).then((stats) => { if (active) setReplayStats(stats); }).catch(() => {});
    return () => { active = false; };
  }, [tab, replayDays, recent, playTimestamps]);

  // Track IDs & albums already represented by an active or recent collection (playlist/album/mix/artist)
  // so Recent & active and Speed Dial never repeat songs whose parent album or playlist is already shown.
  const coveredCollectionLookup = useMemo(() => {
    const ordered = [
      ...(activeContext && effectiveContextId === activeContext.id ? [activeContext] : []),
      ...recentContexts,
    ];
    const trackIds = new Set<string>();
    const albumIds = new Set<string>();
    const albumTitles = new Set<string>();
    for (const ctx of ordered) {
      for (const tid of ctx.trackIds) {
        if (tid) trackIds.add(tid);
      }
      if (ctx.kind === "album") {
        if (ctx.browseId) albumIds.add(ctx.browseId.toLowerCase());
        if (ctx.title) albumTitles.add(ctx.title.trim().toLowerCase());
      }
    }
    const isCovered = (t: Track): boolean => {
      if (trackIds.has(t.id)) return true;
      if (t.album_id && albumIds.has(t.album_id.toLowerCase())) return true;
      if (t.album_name && albumTitles.has(t.album_name.trim().toLowerCase())) return true;
      return false;
    };
    return { ordered, trackIds, isCovered };
  }, [activeContext, effectiveContextId, recentContexts]);

  // Build mobile-style Speed Dial items (artists in circular frame + active/recent collections + deduplicated songs)
  const speedDialItems = useMemo(() => {
    type DialItem =
      | {
          kind: "artist";
          key: string;
          title: string;
          subtitle: string;
          cover: string | null;
          browseId: string;
        }
      | {
          kind: "collection";
          key: string;
          ctx: PlaybackContextRef;
        }
      | {
          kind: "track";
          key: string;
          track: Track;
          list: Track[];
          index: number;
        };
    const items: DialItem[] = [];
    const seenTrackIds = new Set<string>();
    const seenAlbumNames = new Set<string>();
    const seenCollectionIds = new Set<string>();
    const recentTracks = recent.map((r) => r.track);

    // Lead with up to 2 subscribed/top artists (circular artist orbs)
    const dialArtists = [...followedArtists.map((artist) => ({ browse_id: artist.browse_id, title: artist.name, thumbnail_url: artist.thumbnail_url })), ...(ytmLibrary?.artists ?? [])];
    for (const art of dialArtists.filter((a, index, all) => all.findIndex((other) => other.browse_id === a.browse_id) === index).slice(0, 2)) {
      if (art.browse_id) {
        items.push({
          kind: "artist",
          key: `dial-art-${art.browse_id}`,
          title: art.title,
          subtitle: "Artist",
          cover: art.thumbnail_url ?? null,
          browseId: art.browse_id,
        });
      }
    }

    // Surface active & recent playlists/albums/mixes as single compact collection tiles instead of flooding 20 songs from them
    for (const ctx of coveredCollectionLookup.ordered) {
      if (seenCollectionIds.has(ctx.id) || items.length >= 30) continue;
      if (ctx.kind === "artist") {
        if (ctx.browseId && !items.some((item) => item.kind === "artist" && item.browseId === ctx.browseId)) items.unshift({ kind: "artist", key: `dial-art-${ctx.browseId}`, title: ctx.artistName || ctx.title, subtitle: "Artist", cover: ctx.cover, browseId: ctx.browseId });
        continue;
      }
      seenCollectionIds.add(ctx.id);
      items.push({
        kind: "collection",
        key: `dial-ctx-${ctx.id}`,
        ctx,
      });
    }

    recentTracks.forEach((t, idx) => {
      if (seenTrackIds.has(t.id) || coveredCollectionLookup.isCovered(t) || items.length >= 30) return;
      const albKey = t.album_name?.trim().toLowerCase();
      if (albKey && albKey.length > 1 && seenAlbumNames.has(albKey)) return;
      if (albKey && albKey.length > 1) seenAlbumNames.add(albKey);
      seenTrackIds.add(t.id);
      items.push({
        kind: "track",
        key: `dial-rec-${t.id}`,
        track: t,
        list: recentTracks,
        index: idx,
      });
    });

    tasteTracks.forEach((t, idx) => {
      if (seenTrackIds.has(t.id) || coveredCollectionLookup.isCovered(t) || items.length >= 30) return;
      seenTrackIds.add(t.id);
      items.push({
        kind: "track",
        key: `dial-taste-${t.id}`,
        track: t,
        list: tasteTracks,
        index: idx,
      });
    });

    return items;
  }, [recent, followedArtists, ytmLibrary?.artists, tasteTracks, coveredCollectionLookup]);

  const clearToast = useCallback(() => setToast(null), []);

  const showToast = useCallback(
    (
      msg: string,
      undo?: { label?: string; onUndo: () => void; variant?: SwipeToastVariant } | SwipeToastVariant
    ) => {
      const undoObj = typeof undo === "string" ? undefined : undo;
      const explicitVariant = typeof undo === "string" ? undo : undo?.variant;
      setToast({
        key: Date.now() + Math.random(),
        message: msg,
        variant: explicitVariant ?? inferToastVariant(msg),
        undoLabel: undoObj?.label ?? "Undo",
        onUndo: undoObj?.onUndo,
      });
    },
    []
  );

  // Populate duplicate-prevention set whenever the Add to playlist picker opens.
  useEffect(() => {
    if (!playlistPickerTrack) {
      setShowCreateInPicker(false);
      setPickerExistingIds(new Set());
      return;
    }
    let cancelled = false;
    const targetId = playlistPickerTrack.id;
    api
      .listPlaylistsForTrack(targetId)
      .then((hits) => {
        if (cancelled) return;
        setPickerExistingIds(new Set(hits));
      })
      .catch(() => {
        if (!cancelled) setPickerExistingIds(new Set());
      });
    return () => {
      cancelled = true;
    };
  }, [playlistPickerTrack, playlists]);

  // Pause CSS animations while minimized/hidden in taskbar or tray to keep idle CPU near zero.
  useEffect(() => {
    const syncVisibility = () => {
      document.documentElement.dataset.hidden = document.visibilityState === "hidden" ? "true" : "false";
    };
    syncVisibility();
    document.addEventListener("visibilitychange", syncVisibility);
    return () => {
      document.removeEventListener("visibilitychange", syncVisibility);
      delete document.documentElement.dataset.hidden;
    };
  }, []);

  useEffect(() => {
    const root = document.documentElement.style;
    const raw = currentSong?.thumbnail_url ?? activeRadio?.favicon ?? null;
    if (!raw) {
      root.setProperty("--sconce-tint", "232, 236, 246");
      return;
    }
    const src = upgradeThumbUrl(raw, 120) ?? raw;
    let cancelled = false;
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      if (cancelled) return;
      try {
        const canvas = document.createElement("canvas");
        canvas.width = 16;
        canvas.height = 16;
        const ctx = canvas.getContext("2d");
        if (!ctx) return;
        ctx.drawImage(img, 0, 0, 16, 16);
        const data = ctx.getImageData(0, 0, 16, 16).data;
        let r = 0, g = 0, b = 0, wSum = 0;
        for (let i = 0; i < data.length; i += 4) {
          const pr = data[i], pg = data[i + 1], pb = data[i + 2];
          const max = Math.max(pr, pg, pb);
          const min = Math.min(pr, pg, pb);
          const sat = max === 0 ? 0 : (max - min) / max;
          const lum = (pr + pg + pb) / 3;
          // Bias toward vivid mid-bright tones for an architectural specular rim tint.
          const w = lum > 22 && lum < 235 ? 0.25 + sat * 2.2 : 0.05;
          r += pr * w;
          g += pg * w;
          b += pb * w;
          wSum += w;
        }
        if (wSum > 0) {
          const br = Math.round(r / wSum);
          const bg = Math.round(g / wSum);
          const bb = Math.round(b / wSum);
          // Blend softly with silver-ice (42% album tint, 58% satin silver) so contrast stays refined.
          const tr = Math.round(br * 0.42 + 232 * 0.58);
          const tg = Math.round(bg * 0.42 + 236 * 0.58);
          const tb = Math.round(bb * 0.42 + 246 * 0.58);
          root.setProperty("--sconce-tint", `${tr}, ${tg}, ${tb}`);
        }
      } catch {
        root.setProperty("--sconce-tint", "232, 236, 246");
      }
    };
    img.onerror = () => {
      if (!cancelled) root.setProperty("--sconce-tint", "232, 236, 246");
    };
    img.src = src;
    return () => {
      cancelled = true;
    };
  }, [currentSong?.thumbnail_url, activeRadio?.favicon]);

  const navigate = useCallback((next: TabKey) => {
    clearGlobalTrackSelection();
    setSelectedDialKey(null);
    if (next === "home") setSpeedDialPage(0);
    setPlaylistMenuOpen(false);
    mainScrollRef.current?.scrollTo({ top: 0, behavior: "instant" });
    setTab(next);
    setHistoryStack((s) => s[s.length - 1] === next ? s : [...s.slice(-19), next]);
  }, []);

  // Global WebView2 browser contextmenu blocker so native Edge "Back | Refresh | Save as | Print" never appears
  useEffect(() => {
    const blockBrowserMenu = (e: MouseEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag !== "INPUT" && tag !== "TEXTAREA") {
        e.preventDefault();
      }
    };
    window.addEventListener("contextmenu", blockBrowserMenu);
    return () => window.removeEventListener("contextmenu", blockBrowserMenu);
  }, []);

  const applyResolvedDurations = useCallback((map: Record<string, string>) => {
    const keys = Object.keys(map);
    if (keys.length === 0) return;
    const patchTrack = (t: Track): Track => {
      const txt = map[t.id];
      if (!txt || (t.duration_text && t.duration_text.trim().length > 0)) return t;
      const sec = parseDurationTextSec(txt);
      return {
        ...t,
        duration_text: txt,
        duration_ms: t.duration_ms ?? (sec ? sec * 1000 : null),
      };
    };
    const patches: Record<string, { duration_ms?: number | null; duration_text?: string | null }> = {};
    for (const id of keys) {
      const txt = map[id];
      if (!txt || !txt.trim()) continue;
      const sec = parseDurationTextSec(txt);
      patches[id] = { duration_ms: sec ? sec * 1000 : null, duration_text: txt };
    }
    if (Object.keys(patches).length > 0) {
      api.corePatchQueueTracks(patches).then(applyCoreResult).catch(() => {});
    }
    setRecent((prev) => prev.map((r) => ({ ...r, track: patchTrack(r.track) })));
    setTasteTracks((prev) => prev.map(patchTrack));
    setLikedTracks((prev) => prev.map(patchTrack));
  }, [applyCoreResult]);

  const hydrateTrackListDurations = useCallback(
    async (tracks: Track[]) => {
      const missing = tracks
        .filter((t) => (!t.duration_text || !t.duration_text.trim()) && t.id.length === 11)
        .map((t) => t.id);
      if (missing.length === 0) return;
      try {
        const res = await api.hydrateTrackDurations(missing);
        applyResolvedDurations(res);
      } catch {
        // ignore duration lookup errors
      }
    },
    [applyResolvedDurations]
  );

  const syncYtmSignedInData = useCallback(async () => {
    try {
      const [lib, likedRes] = await Promise.allSettled([
        api.fetchYtmLibrary(),
        api.syncYtmLiked(),
      ]);
      if (lib.status === "fulfilled") setYtmLibrary(lib.value);
      if (likedRes.status === "fulfilled") {
        setLikedIds(new Set(likedRes.value.liked_ids));
        setLikedTracks(likedRes.value.liked_tracks);
      }
    } catch {
      // ignore network errors
    }
  }, []);

  const refreshIntegrations = useCallback(async () => {
    try {
      const integ = await api.getIntegrationsStatus();
      setIntegrations(integ);
      if (integ.ytm_signed_in) {
        api.getAccountProfile().then(setProfile).catch(() => {});
        syncYtmSignedInData();
      } else {
        setProfile(null);
        setYtmLibrary(null);
      }
      if (integ.spotify_connected) {
        api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
      } else {
        setSpotifyMixes([]);
      }
    } catch {
      // ignore
    }
  }, [syncYtmSignedInData]);

  // Bootstrap data + initial shelves + background Spotify & account sync
  useEffect(() => {
    (async () => {
      try {
        const boot = await api.bootstrap();
        setConfig(boot.config);
        const initVol = fromConfigVolume(boot.config);
        preMuteVolumeRef.current = initVol.preMuteVolume;
        volumeRef.current = initVol.volume;
        mutedRef.current = initVol.muted;
        setVolume(initVol.volume);
        setMuted(initVol.muted);
        engineRef.current?.setVolume(initVol.volume / 100);
        engineRef.current?.setMuted(initVol.muted);
        api.audioControl("volume", initVol.volume / 100).catch(() => {});
        api.audioControl("mute", initVol.muted ? 1 : 0).catch(() => {});
        setChartsCountry(boot.config.country_code || "US");
        setProxyPort(boot.proxy_port);
        setPlaylists(boot.playlists);
        setLikedIds(new Set(boot.liked_ids));
        setRecent(boot.recent);
        api.listFollowedArtists().then(setFollowedArtists).catch(() => {});
        setSpotifySyncs(boot.spotify_syncs);
        hydrateTrackListDurations(boot.recent.map((r) => r.track));
        const [home, explore, dl, localRes, integ, homeRecs, mixedForYou, foldersRes, connRes, syncRes] = await Promise.allSettled([
          api.browseYtm("FEmusic_home"),
          api.browseYtm("FEmusic_explore"),
          api.listDownloads(),
          api.listLocalLibrary(),
          api.getIntegrationsStatus(),
          api.fetchHomeRecommendations(),
          api.browseYtm("FEmusic_mixed_for_you"),
          api.listPlaylistFolders(),
          api.connectGetView(),
          api.getSyncStatus(),
        ]);
        if (home.status === "fulfilled") setHomePage(home.value);
        if (explore.status === "fulfilled") setExplorePage(explore.value);
        if (dl.status === "fulfilled") setDownloads(dl.value);
        if (localRes.status === "fulfilled") setLocalLibrary(localRes.value);
        if (mixedForYou.status === "fulfilled") setYtmMixesPage(mixedForYou.value);
        if (foldersRes.status === "fulfilled") setPlaylistFolders(foldersRes.value);
        if (connRes.status === "fulfilled") setConnectView(connRes.value);
        if (syncRes.status === "fulfilled") setSyncStatus(syncRes.value);
        if (homeRecs.status === "fulfilled") {
          setDailyMixes(homeRecs.value.daily_mixes);
          if (homeRecs.value.taste_picks.length > 0) {
            setTasteTracks(homeRecs.value.taste_picks.slice(0, 12));
            hydrateTrackListDurations(homeRecs.value.taste_picks.slice(0, 12));
          }
        }
        if (integ.status === "fulfilled") {
          setIntegrations(integ.value);
          if (integ.value.ytm_signed_in) {
            api.getAccountProfile().then(setProfile).catch(() => {});
            syncYtmSignedInData();
          }
          if (integ.value.spotify_connected) {
            api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
          }
        }
        api
          .syncDueSpotifyPlaylists()
          .then(([pls, links]) => {
            setPlaylists(pls);
            setSpotifySyncs(links);
          })
          .catch(() => {});
      } catch (e) {
        showToast(String(e));
      }
    })();
  }, [showToast]);

  // Isolated WebView2 YouTube BotGuard & cipher worker bridge (0% CPU when idle)
  useEffect(() => {
    const onMessage = (ev: MessageEvent) => {
      const d = ev.data as { __sonora_yt_worker_res?: boolean; id?: string; result?: unknown } | undefined;
      if (d?.__sonora_yt_worker_res && d.id) {
        api.submitYtWorkerResult(d.id, d.result).catch(() => {});
      }
    };
    window.addEventListener("message", onMessage);

    const unlistenPromise = listen<unknown>("sonora://yt-worker", (event) => {
      const win = ytWorkerRef.current?.contentWindow;
      if (win && ytWorkerReadyRef.current) {
        win.postMessage(event.payload, "*");
      } else {
        ytWorkerQueueRef.current.push(event.payload);
      }
    });

    return () => {
      window.removeEventListener("message", onMessage);
      unlistenPromise.then((u) => u());
    };
  }, []);

  // Native Google YTM, Spotify & Phone QR Pairing event listeners
  useEffect(() => {
    const unlistenYtm = listen<boolean>("sonora://ytm-signed-in", async () => {
      await refreshIntegrations();
      showToast("Signed in to YouTube Music");
      const home = await api.browseYtm("FEmusic_home").catch(() => null);
      if (home) setHomePage(home);
    });
    const unlistenPhone = listen<{ ytm?: boolean; spotify?: boolean; lastfm?: boolean; discord?: boolean; connect?: boolean } | boolean>(
      "sonora://phone-paired",
      async (event) => {
        setAccountOpen(false);
        setAccountQrOpen(false);
        await refreshIntegrations();
        const p = event.payload;
        if (typeof p === "object" && p) {
          const extras = [
            "YouTube Music",
            p.spotify ? "Spotify" : null,
            p.lastfm ? "Last.fm" : null,
            p.discord ? "Discord" : null,
            p.connect ? "Your devices" : null,
          ].filter(Boolean);
          showToast(`Paired ${extras.join(", ")} from Sonora mobile`);
        } else {
          showToast("Paired account from Sonora mobile");
        }
        const home = await api.browseYtm("FEmusic_home").catch(() => null);
        if (home) setHomePage(home);
      }
    );
    const unlistenConnect = listen<PlayEntry[]>("sonora://connect-history-updated", (event) => {
      setRecent(event.payload);
      api.fetchHomeRecommendations().then((result) => setDailyMixes(result.daily_mixes)).catch(() => {});
      void refreshIntegrations();
    });
    const unlistenConnectView = listen<ConnectSessionView | null>(
      "sonora://connect-view",
      (event) => {
        setConnectView(event.payload ?? null);
      }
    );
    const unlistenSyncUpdated = listen<unknown>("sonora://sync-updated", () => {
      api.getSyncStatus().then(setSyncStatus).catch(() => {});
      refreshListening();
      api.fetchHomeRecommendations().then((result) => setDailyMixes(result.daily_mixes)).catch(() => {});
      api.bootstrap().then((b) => { setPlaylists(b.playlists); setSpotifySyncs(b.spotify_syncs); setRecent(b.recent); }).catch(() => {});
      api.listPlaylistFolders().then(setPlaylistFolders).catch(() => {});
      api.listFollowedArtists().then(setFollowedArtists).catch(() => {});
    });
    const unlistenSpProgress = listen<{ current: string; index: number; count: number }>(
      "sonora://spotify-sync-progress",
      (event) => {
        setSpotifySyncProgress(event.payload);
      }
    );
    const unlistenSp = listen<boolean>("sonora://spotify-connected", async () => {
      await refreshIntegrations();
      api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
      showToast("Connected Spotify, syncing playlists");
      if (!beginSpotifySync("all")) return;
      try {
        const [pls, links] = await api.syncSpotifyAccount();
        setPlaylists(pls);
        setSpotifySyncs(links);
        showToast(`Synced ${links.length} Spotify playlists`);
      } catch (e) {
        showToast(String(e));
        api.bootstrap().then((b)=>{setPlaylists(b.playlists); setSpotifySyncs(b.spotify_syncs);}).catch(()=>{});
      } finally {
        endSpotifySync();
      }
    });
    return () => {
      unlistenYtm.then((u) => u());
      unlistenPhone.then((u) => u());
      unlistenConnect.then((u) => u());
      unlistenConnectView.then((u) => u());
      unlistenSyncUpdated.then((u) => u());
      unlistenSpProgress.then((u) => u());
      unlistenSp.then((u) => u());
    };
  }, [refreshIntegrations, showToast, refreshListening]);

  // Lock Desktop shell onto the finalized Matt Brushed Metal aesthetic
  // (graphite foundation, gunmetal surfaces, satin borders, single prism progress hairline).
  useEffect(() => {
    const root = document.documentElement;
    root.setAttribute("data-theme", "matt-brushed-metal");
    root.setAttribute("data-amoled", "false");
    root.setAttribute("data-glass", "matte");
    root.setAttribute("data-reduce-motion", config?.reduce_motion ? "true" : "false");
    root.style.setProperty("--glass-blur", "none");
    root.style.removeProperty("--glass-bg");
    root.style.removeProperty("--ambient-tint");
    root.style.removeProperty("--artwork-ink");
    root.style.removeProperty("--artwork-wash");
    root.style.removeProperty("--accent-soft");
  }, [config?.reduce_motion]);

  // Fetch real artist portrait on song change (artwork stays true-color; chrome stays Matt Brushed Metal)
  useEffect(() => {
    if (!currentSong) {
      setActiveArtistPhoto(null);
      return;
    }
    let cancelled = false;
    setActiveArtistPhoto(null);
    const primary = currentSong.artist.split(",")[0]?.trim() || currentSong.artist;
    api
      .getArtistHeroArt(primary, currentSong.artist_id || primary, [currentSong.title])
      .then((hero) => {
        if (!cancelled && hero?.hero_url) setActiveArtistPhoto(hero.hero_url);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [currentSong?.id, currentSong?.artist]);

  // Seed personalized Home taste shelf & Daily Mixes from listener taste profile + seeds
  const tasteKey = `${(config?.taste_artists ?? []).slice(0, 3).join("|")}::${(config?.taste_genres ?? []).slice(0, 2).join("|")}`;
  useEffect(() => {
    if (!config?.onboarding_done) return;
    let cancelled = false;
    api
      .fetchHomeRecommendations()
      .then((bundle) => {
        if (cancelled) return;
        if (bundle.daily_mixes.length > 0) setDailyMixes(bundle.daily_mixes);
        if (bundle.taste_picks.length > 0) {
          const picks = bundle.taste_picks.slice(0, 12);
          setTasteTracks(picks);
          hydrateTrackListDurations(picks);
          return;
        }
        const seeds = [
          ...(config.taste_artists ?? []).slice(0, 2),
          ...(config.taste_genres ?? []).slice(0, 1),
        ];
        if (seeds.length === 0) return;
        Promise.allSettled(seeds.map((s) => api.searchSongs(s))).then((results) => {
          if (cancelled) return;
          const seen = new Set<string>();
          const merged: Track[] = [];
          for (const r of results) {
            if (r.status === "fulfilled") {
              for (const t of r.value.slice(0, 6)) {
                if (!seen.has(t.id)) {
                  seen.add(t.id);
                  merged.push(t);
                }
              }
            }
          }
          setTasteTracks(merged.slice(0, 12));
          hydrateTrackListDurations(merged.slice(0, 12));
        });
      })
      .catch(() => {
        const seeds = [
          ...(config.taste_artists ?? []).slice(0, 2),
          ...(config.taste_genres ?? []).slice(0, 1),
        ];
        if (seeds.length === 0) return;
        Promise.allSettled(seeds.map((s) => api.searchSongs(s))).then((results) => {
          if (cancelled) return;
          const seen = new Set<string>();
          const merged: Track[] = [];
          for (const r of results) {
            if (r.status === "fulfilled") {
              for (const t of r.value.slice(0, 6)) {
                if (!seen.has(t.id)) {
                  seen.add(t.id);
                  merged.push(t);
                }
              }
            }
          }
          setTasteTracks(merged.slice(0, 12));
          hydrateTrackListDurations(merged.slice(0, 12));
        });
      });
    return () => {
      cancelled = true;
    };
  }, [config?.onboarding_done, tasteKey, hydrateTrackListDurations]);

  // Apply AudioEngine settings whenever config changes
  useEffect(() => {
    const eng = engineRef.current;
    if (!eng || !config) return;
    eng.setSpeed(config.playback_speed || 1.0);
    eng.setCrossfadeMs(config.crossfade_ms || 0);
    eng.setNormalization(config.normalize_volume, config.normalization_level || "Normal");
    eng.setEqEnabled(Boolean(config.eq_enabled ?? true) && !config.ab_bypass_matched);
    eng.setEqualizer(config.eq_bands?.length === 10 ? config.eq_bands : EQ_PRESETS.Flat);
    eng.setBassBoost(config.bass_boost_db || 0);
    eng.setStereoWidth(config.stereo_width || 1.0);
    eng.setReverbLevel(config.reverb_level || 0);
    eng.setPitchLinked(config.pitch_linked ?? true);
    eng.setEightDSpeed(config.eight_d_speed || "Off");
    eng.setSpace3DSpeed(config.space_3d_speed || "Off");
    eng.setSpatialMode(config.spatial_mode || "Off");
    eng.setDacPassthrough(Boolean(config.dac_passthrough));
    eng.setOutputDevice(config.output_device_id ?? null).catch(() => {});
    if (nativeAudioActiveRef.current) {
      const needsWebAudio =
        !config.dac_passthrough &&
        (Math.abs((config.playback_speed || 1.0) - 1.0) >= 0.01 ||
          (config.reverb_level || 0) >= 0.02 ||
          (config.eight_d_speed || "Off") !== "Off" ||
          (config.space_3d_speed || "Off") !== "Off");
      if (needsWebAudio && streamInfo?.stream_url && currentSongRef.current) {
        const resumeAt = currentSecRef.current;
        const wasPlaying = playingRef.current;
        nativeAudioActiveRef.current = false;
        setNativeAudioActive(false);
        api.audioControl("stop").catch(() => {});
        eng.setVolume(volumeRef.current / 100);
        eng.setMuted(mutedRef.current);
        eng.loadAndPlay(streamInfo.stream_url, config.playback_speed || 1.0)
          .then(() => {
            if (resumeAt > 0.5) eng.seek(resumeAt);
            if (!wasPlaying) eng.pause();
            eng.setVolume(volumeRef.current / 100);
            eng.setMuted(mutedRef.current);
            eng.setSpeed(config.playback_speed || 1.0);
            eng.setPitchLinked(config.pitch_linked ?? true);
            eng.setBassBoost(config.bass_boost_db || 0);
            eng.setStereoWidth(config.stereo_width || 1.0);
            eng.setReverbLevel(config.reverb_level || 0);
            eng.setEightDSpeed(config.eight_d_speed || "Off");
            eng.setSpace3DSpeed(config.space_3d_speed || "Off");
            eng.setSpatialMode(config.spatial_mode || "Off");
          })
          .catch(() => {});
      } else {
        api.audioSyncProcessing(
          effectiveVolume01({ volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current }),
          streamInfo?.loudness_db ?? null,
        ).catch(() => {});
      }
    }
  }, [
    config?.playback_speed,
    config?.pitch_linked,
    config?.eight_d_speed,
    config?.space_3d_speed,
    config?.crossfade_ms,
    config?.normalize_volume,
    config?.normalization_level,
    config?.eq_enabled,
    config?.ab_bypass_matched,
    config?.eq_bands,
    config?.spatial_mode,
    config?.audio_backend,
    config?.bass_boost_db,
    config?.stereo_width,
    config?.reverb_level,
    config?.dac_passthrough,
    config?.output_device_id,
    volume,
    streamInfo?.loudness_db,
  ]);

  const stepQueueRef = useRef<(delta: number, autoEnded?: boolean) => void>(() => {});
  const configRef = useRef<AppConfig | null>(null);
  configRef.current = config;
  const repeatModeRef = useRef<"off" | "all" | "one">("off");
  repeatModeRef.current = repeatMode;
  const volumeRef = useRef<number>(80);
  volumeRef.current = volume;
  const currentSongRef = useRef<Track | null>(null);
  currentSongRef.current = currentSong;
  const playingRef = useRef<boolean>(false);
  playingRef.current = playing;
  const lastHeardPosition = useRef<number | null>(null);
  const currentSecRef = useRef<number>(0);
  currentSecRef.current = currentSec;
  const durationSecRef = useRef<number>(0);
  durationSecRef.current = durationSec;
  const queueRef = useRef<Track[]>([]);
  queueRef.current = queue;
  const queueIndexRef = useRef<number>(-1);
  queueIndexRef.current = queueIndex;
  const skipSegmentsRef = useRef<SkipSegment[]>([]);
  skipSegmentsRef.current = skipSegments;
  const lastSkipCheckRef = useRef<number>(0);

  // Initialize singleton WebAudio engine
  useEffect(() => {
    const engine = new SonoraAudioEngine({
      onTimeUpdate: (cur, dur) => {
        if (activeRadioRef.current) {
          setCurrentSec(cur);
          return;
        }
        if (!isScrubbingRef.current && pendingSeekRef.current === null && Date.now() >= seekLockUntilRef.current) {
          setCurrentSec(cur);
        }
        if (dur > 0 && Number.isFinite(dur)) setDurationSec(dur);

        const nowWall = Date.now();
        const previousPosition = lastHeardPosition.current;
        if (playingRef.current && previousPosition !== null && cur > previousPosition && nowWall >= seekLockUntilRef.current && lastTickWallMsRef.current > 0) {
          const deltaMs = nowWall - lastTickWallMsRef.current;
          if (deltaMs > 0 && deltaMs < 2500) {
            playHeardMsRef.current += Math.min(deltaMs, (cur - previousPosition) * 1000 / Math.max(.25, configRef.current?.playback_speed || 1));
            const curSongId = currentSongRef.current?.id;
            if (curSongId) {
              recoveryStateRef.current = recordHealthyPlaybackProgress(
                recoveryStateRef.current,
                curSongId,
                deltaMs,
              );
            }
          }
        }
        lastHeardPosition.current = cur;
        lastTickWallMsRef.current = nowWall;

        const ms = cur * 1000;
        if (Date.now() - lastSkipCheckRef.current > 400) {
          lastSkipCheckRef.current = Date.now();
          for (const seg of skipSegmentsRef.current) {
            if (ms >= seg.start_ms && ms < seg.end_ms - 500) {
              engine.seek(seg.end_ms / 1000);
              showToast(`Skipped ${seg.category.replace("_", " ")}`);
              break;
            }
          }
        }

        const song = currentSongRef.current;
        if (song && dur > 0 && Number.isFinite(dur)) {
          if (!song.duration_text || !song.duration_ms) {
            const secInt = Math.round(dur);
            if (secInt > 0) {
              const fmt = formatDuration(secInt);
              api.updateTrackDuration(song.id, secInt).catch(() => {});
              applyResolvedDurations({ [song.id]: fmt });
            }
          }
          if (shouldReportYouTubePlay(song.id, playHeardMsRef.current, dur * 1000) && ytmReportedRef.current !== `${song.id}:${playStartWallRef.current}`) {
            ytmReportedRef.current = `${song.id}:${playStartWallRef.current}`;
            api.reportYtmPlay(song.id, Math.floor(playHeardMsRef.current / 1000)).catch(() => {});
          }
        }
        if (song && dur > 30 && scrobbledCurrentRef.current !== song.id) {
          if (cur >= Math.min(dur * 0.5, 240)) {
            scrobbledCurrentRef.current = song.id;
            api
              .scrobbleEvent(song, true, playStartWallRef.current, Math.round(dur * 1000))
              .catch(() => {});
          }
        }
      },
      onEnded: () => {
        const liveStation = activeRadioRef.current;
        if (liveStation) {
          // Bounded backoff reconnect so flaky live radio EOF never spins in a 0ms loop.
          const decision = nextRecoveryAction(
            recoveryStateRef.current,
            `radio:${liveStation.id}`,
            "live stream ended",
            { isLive: true },
          );
          recoveryStateRef.current = decision.nextState;
          if (!decision.shouldRetry) {
            setPlaying(false);
            showToast(`Station disconnected: ${liveStation.name}`);
            return;
          }
          clearRecoveryTimer();
          const streamTarget =
            proxyPort > 0
              ? `http://127.0.0.1:${proxyPort}/radio?url=${encodeURIComponent(liveStation.stream_url)}`
              : liveStation.stream_url;
          recoveryTimerRef.current = window.setTimeout(() => {
            recoveryTimerRef.current = null;
            if (activeRadioRef.current?.id !== liveStation.id) return;
            engineRef.current?.loadAndPlay(streamTarget, 1.0).catch(() => {
              if (activeRadioRef.current?.id === liveStation.id) {
                setPlaying(false);
              }
            });
          }, decision.delayMs);
          return;
        }
        // Guard YouTube live stations (e.g. "Listen together") played as track items.
        const activeInfo = streamInfoRef.current;
        if (
          activeInfo?.source_label?.startsWith("LIVE") ||
          activeInfo?.mime_type?.toLowerCase().includes("mpegurl")
        ) {
          const liveSong = currentSongRef.current;
          const liveSongId = liveSong?.id ?? "live";
          const liveEpoch = playbackEpochRef.current;
          const liveGuard = streamGuardRef.current;
          const decision = nextRecoveryAction(
            recoveryStateRef.current,
            liveSongId,
            "live stream ended",
            { isLive: true },
          );
          recoveryStateRef.current = decision.nextState;
          if (!decision.shouldRetry) {
            setPlaying(false);
            api.coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000)).catch(() => {});
            showToast("Live stream paused after repeated drops");
            return;
          }
          if (liveReconnectTimerRef.current !== null) {
            window.clearTimeout(liveReconnectTimerRef.current);
          }
          liveReconnectTimerRef.current = window.setTimeout(() => {
            liveReconnectTimerRef.current = null;
            if (
              playbackEpochRef.current !== liveEpoch ||
              streamGuardRef.current !== liveGuard ||
              currentSongRef.current?.id !== liveSongId
            ) {
              return;
            }
            engineRef.current?.loadAndPlay(activeInfo.stream_url, 1.0).catch(() => {
              if (playbackEpochRef.current === liveEpoch && streamGuardRef.current === liveGuard) {
                setPlaying(false);
                api.coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000)).catch(() => {});
              }
            });
          }, decision.delayMs);
          return;
        }
        // Guard against premature EOF mid-song (e.g. expired signed URL or network hiccup):
        // classify, apply bounded backoff, refresh the stream URL, and resume at eofCur.
        const eofSong = currentSongRef.current;
        const eofDur = durationSecRef.current;
        const eofCur = currentSecRef.current;
        if (eofSong && eofDur >= 15 && eofCur > 0.5 && eofCur < eofDur - 5) {
          if (recoveryInFlightRef.current) return;
          const decision = nextRecoveryAction(
            recoveryStateRef.current,
            eofSong.id,
            "premature EOF",
            { isPrematureEof: true },
          );
          recoveryStateRef.current = decision.nextState;
          if (decision.shouldRetry) {
            recoveryInFlightRef.current = true;
            const recoverEpoch = playbackEpochRef.current;
            const recoverGuard = streamGuardRef.current;
            clearRecoveryTimer();
            recoveryTimerRef.current = window.setTimeout(() => {
              recoveryTimerRef.current = null;
              if (
                recoverEpoch !== playbackEpochRef.current ||
                recoverGuard !== streamGuardRef.current ||
                currentSongRef.current?.id !== eofSong.id
              ) {
                recoveryInFlightRef.current = false;
                return;
              }
              api
                .resolveStreamInfo(eofSong.id, eofSong.title, eofSong.artist, decision.refreshUrl)
                .then(async (fresh) => {
                  if (
                    recoverEpoch !== playbackEpochRef.current ||
                    recoverGuard !== streamGuardRef.current ||
                    currentSongRef.current?.id !== eofSong.id
                  ) return;
                  setStreamInfo(fresh);
                  await engineRef.current?.loadAndPlay(fresh.stream_url, configRef.current?.playback_speed || 1.0);
                  if (recoverEpoch !== playbackEpochRef.current || recoverGuard !== streamGuardRef.current) return;
                  engineRef.current?.seek(eofCur);
                  if (!playingRef.current) engineRef.current?.pause();
                  audioReadyRef.current = true;
                  setAudioReady(true);
                })
                .catch(() => {
                  if (recoverEpoch === playbackEpochRef.current && recoverGuard === streamGuardRef.current) {
                    const retryAgain = nextRecoveryAction(
                      recoveryStateRef.current,
                      eofSong.id,
                      "premature EOF retry failed",
                      { isPrematureEof: true },
                    );
                    if (!retryAgain.shouldRetry) {
                      showToast(`Skipped "${eofSong.title}": stream unavailable`);
                      stepQueueRef.current(1, true);
                    }
                  }
                })
                .finally(() => {
                  recoveryInFlightRef.current = false;
                });
            }, decision.delayMs);
            return;
          }
          showToast(`Skipped "${eofSong.title}": stream could not recover`);
        }
        stepQueueRef.current(1, true);
      },
      onPlayState: (isPlaying) => {
        if (audioReadyRef.current || activeRadioRef.current) {
          playingRef.current = isPlaying;
          setPlaying(isPlaying);
          if (!activeRadioRef.current) {
            api
              .coreSetPlaybackStatus(isPlaying ? "Playing" : "Paused", Math.round(currentSecRef.current * 1000))
              .catch(() => {});
          }
        }
      },
      onBuffering: setStreamBuffering,
      onError: async (msg) => {
        if (activeRadioRef.current) {
          setPlaying(false);
          showToast(`Station stream failed: ${msg}`);
          return;
        }
        const song = currentSongRef.current;
        const epoch = playbackEpochRef.current;
        const guard = streamGuardRef.current;
        if (song && !recoveryInFlightRef.current) {
          const decision = nextRecoveryAction(recoveryStateRef.current, song.id, msg);
          recoveryStateRef.current = decision.nextState;
          if (decision.shouldRetry) {
            recoveryInFlightRef.current = true;
            const resumePosition = pendingSeekRef.current ?? currentSecRef.current;
            audioReadyRef.current = false;
            setAudioReady(false);
            engine.stopImmediate();
            clearRecoveryTimer();
            recoveryTimerRef.current = window.setTimeout(async () => {
              recoveryTimerRef.current = null;
              try {
                if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current || currentSongRef.current?.id !== song.id) return;
                const fresh = await api.resolveStreamInfo(song.id, song.title, song.artist, decision.refreshUrl);
                if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current || currentSongRef.current?.id !== song.id) return;
                setStreamInfo(fresh);
                await engine.loadAndPlay(fresh.stream_url, configRef.current?.playback_speed || 1.0);
                if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
                engine.seek(pendingSeekRef.current ?? resumePosition);
                pendingSeekRef.current = null;
                if (!playingRef.current) engine.pause();
                audioReadyRef.current = true;
                setAudioReady(true);
                setPlaybackError(null);
              } catch (retryErr) {
                if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
                const errText = String(retryErr);
                const exhausted = !nextRecoveryAction(recoveryStateRef.current, song.id, errText).shouldRetry;
                if (exhausted) {
                  engine.pause();
                  audioReadyRef.current = false;
                  setAudioReady(false);
                  setStreamBuffering(false);
                  setPlaybackError(errText);
                  playingRef.current = false;
                  setPlaying(false);
                  api.coreSetPlaybackStatus("Error", Math.round(currentSecRef.current * 1000)).catch(() => {});
                  showToast(errText);
                }
              } finally {
                recoveryInFlightRef.current = false;
              }
            }, decision.delayMs);
            return;
          }
        }
        if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
        engine.pause();
        audioReadyRef.current = false;
        setAudioReady(false);
        setStreamBuffering(false);
        setPlaybackError(msg);
        playingRef.current = false;
        setPlaying(false);
        api.coreSetPlaybackStatus("Error", Math.round(currentSecRef.current * 1000)).catch(() => {});
        showToast(msg);
      },
    });
    engine.setVolume(volumeRef.current / 100);
    engine.setMuted(mutedRef.current);
    engineRef.current = engine;
    return () => {
      clearRecoveryTimer();
      engine.destroy();
    };
  }, []);

  // Sleep timer countdown (exact one-shot timeout so expiry never overshoots by 10s,
  // and disarms audioReadyRef immediately so Repeat One cannot restart during fade-out).
  useEffect(() => {
    if (!sleepEndAt) {
      setSleepRemainingMin(null);
      return;
    }
    let timerId: number | null = null;
    const schedule = () => {
      const rem = sleepEndAt - Date.now();
      if (rem <= 0) {
        setSleepEndAt(null);
        setSleepRemainingMin(null);
        audioReadyRef.current = false;
        playingRef.current = false;
        setPlaying(false);
        api.coreSetSleepTimer("off").catch(() => {});
        api.coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000)).catch(() => {});
        if (nativeAudioActiveRef.current) {
          api.audioControl("pause").catch(() => {});
        } else {
          engineRef.current?.fadeOutAndPause(1800);
        }
        showToast("Sleep timer paused playback");
        return;
      }
      setSleepRemainingMin(Math.ceil(rem / 60_000));
      timerId = window.setTimeout(schedule, Math.min(rem, 15_000));
    };
    schedule();
    return () => {
      if (timerId !== null) window.clearTimeout(timerId);
    };
  }, [sleepEndAt, showToast]);

  // Resolve and play locally when active LOCAL song changes
  const activeVideoKey = localSong ? `${localSong.id}:${localSong.queue_item_id ?? 0}:${playSeq}` : "";
  useEffect(() => {
    const currentSong = localSong;
    if (!currentSong) return;
    if (restoredAwaitingPlayRef.current) {
      return;
    }
    let cancelled = false;
    const epoch = playbackEpochRef.current;
    const guard = streamGuardRef.current;
    const stale = () => cancelled || playbackEpochRef.current !== epoch || streamGuardRef.current !== guard;
    const isLocalTrack = currentSong.id.startsWith("local_");
    const isGaplessHandoff = gaplessHandoffIdRef.current === currentSong.id;
    gaplessHandoffIdRef.current = null;
    gaplessQueuedForRef.current = null;
    gaplessResolvingKeyRef.current = null;

    activeRadioRef.current = null;
    setActiveRadio(null);
    setLyrics(null);
    setBio(null);
    setSkipSegments([]);
    const optimisticDur = currentSong.duration_ms
      ? currentSong.duration_ms / 1000
      : parseDurationTextSec(currentSong.duration_text) ?? 0;

    if (!isGaplessHandoff) {
      setStreamInfo(null);
      audioReadyRef.current = false;
      setAudioReady(false);
      const pendingInit =
        pendingTransferRef.current?.trackId === currentSong.id
          ? pendingTransferRef.current.seekSec
          : pendingSeekRef.current ?? 0;
      setCurrentSec(pendingInit);
      setDurationSec(optimisticDur);
      lastGaplessCountRef.current = 0;
      engineRef.current?.stopImmediate();
      if (nativeAudioActiveRef.current) {
        nativeAudioActiveRef.current = false;
        setNativeAudioActive(false);
      }
      scrobbledCurrentRef.current = null;
      ytmReportedRef.current = null;
      resetPlaybackRecovery(currentSong.id);
      playStartWallRef.current = Date.now();
      playHeardMsRef.current = 0;
      lastHeardPosition.current = null;
      lastTickWallMsRef.current = Date.now();
    }

    const nextQueued = queueIndex >= 0 && queueIndex + 1 < queue.length ? queue[queueIndex + 1] : null;
    const prefetchTimer =
      nextQueued &&
      (configRef.current?.audio_backend === "WebAudio" ||
        Math.abs((configRef.current?.playback_speed || 1.0) - 1.0) >= 0.01)
        ? window.setTimeout(() => {
            api.prefetchStream(nextQueued.id, nextQueued.title, nextQueued.artist).catch(() => {});
          }, 8000)
        : null;

    const knownDurationS = currentSong.duration_ms
      ? Math.round(currentSong.duration_ms / 1000)
      : parseDurationTextSec(currentSong.duration_text);
    const handoffInfo = isGaplessHandoff
      ? gaplessNextStreamMapRef.current.get(currentSong.id) ?? null
      : null;
    let lyricRequest = 0;
    const requestLyrics = (duration?: number | null) => {
      const sequence = ++lyricRequest;
      setLyricsLoading(true);
      api.fetchLyrics(currentSong.id, currentSong.title, currentSong.artist, currentSong.album_name, duration ?? undefined)
        .then(result => { if (!stale() && sequence === lyricRequest) setLyrics(previous => result ?? previous); })
        .catch(() => {})
        .finally(() => { if (!stale() && sequence === lyricRequest) setLyricsLoading(false); });
    };
    if (isGaplessHandoff) {
      setAudioReady(true);
      gaplessNextStreamMapRef.current.delete(currentSong.id);
      if (handoffInfo) {
        setStreamInfo(handoffInfo);
        engineRef.current?.setTrackLoudnessDb(handoffInfo.loudness_db ?? null);
        if (handoffInfo.duration_sec && handoffInfo.duration_sec > 0) {
          setDurationSec(handoffInfo.duration_sec);
          applyResolvedDurations({ [currentSong.id]: formatDuration(handoffInfo.duration_sec) });
        }
        api.audioSyncProcessing(
          effectiveVolume01({ volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current }),
          handoffInfo.loudness_db ?? null,
        ).catch(() => {});
      }
      api
        .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
        .catch(() => {});
    } else {
      (async () => {
        try {
          const info = await api.resolveStreamInfo(currentSong.id, currentSong.title, currentSong.artist);
          if (stale()) return;
          setStreamInfo(info);
          if (info.source_label.startsWith("LIVE") || info.mime_type.toLowerCase().includes("mpegurl")) {
            setDurationSec(0);
          } else if (info.duration_sec && info.duration_sec > 0) {
            setDurationSec(info.duration_sec);
            const durText = formatDuration(info.duration_sec);
            applyResolvedDurations({ [currentSong.id]: durText });
            if (!knownDurationS) requestLyrics(info.duration_sec);
          }
          engineRef.current?.setTrackLoudnessDb(info.loudness_db ?? null);
          const isLiveSource =
            info.source_label.startsWith("LIVE") ||
            info.mime_type.toLowerCase().includes("mpegurl");
          const canNative =
            !isLiveSource &&
            config?.audio_backend !== "WebAudio" &&
            Math.abs((config?.playback_speed || 1.0) - 1.0) < 0.01 &&
            typeof (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== "undefined";
          let usedNative = false;
          if (canNative) {
            try {
              await api.audioStartTrack({
                videoId: currentSong.id,
                streamUrl: info.stream_url,
                mimeType: info.mime_type,
                bitrateKbps: info.bitrate_kbps,
                sourceLabel: info.source_label,
                loudnessDb: info.loudness_db ?? null,
                volume: effectiveVolume01({ volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current }),
              });
              if (stale()) return;
              nativeAudioActiveRef.current = true;
              setNativeAudioActive(true);
              usedNative = true;
            } catch {
              if (stale()) return;
              usedNative = false;
            }
          }
          if (!usedNative) {
            nativeAudioActiveRef.current = false;
            setNativeAudioActive(false);
            await engineRef.current?.loadAndPlay(info.stream_url, config?.playback_speed || 1.0);
          }
          if (stale()) return;
          const requestedSeek = pendingSeekRef.current;
          pendingSeekRef.current = null;
          if (requestedSeek !== null) {
            if (usedNative) await api.audioControl("seek", requestedSeek * 1000);
            else engineRef.current?.seek(requestedSeek);
            currentSecRef.current = requestedSeek;
            setCurrentSec(requestedSeek);
          }
          if (stale()) return;
          if (!playingRef.current) {
            if (usedNative) await api.audioControl("pause").catch(() => {});
            else engineRef.current?.pause();
          }
          if (stale()) return;
          audioReadyRef.current = true;
          setAudioReady(true);
          if (pendingTransferRef.current?.trackId === currentSong.id) {
            const xfer = pendingTransferRef.current;
            pendingTransferRef.current = null;
            const projected = xfer.seekSec + (xfer.shouldPlay && xfer.projectionStartedAt ? Math.max(0, Date.now() - xfer.projectionStartedAt) / 1000 : 0);
            const target = Math.min(optimisticDur || Number.MAX_SAFE_INTEGER, projected);
            if (target > 0) {
              seekLockUntilRef.current = Date.now() + 550;
              if (usedNative) {
                await api.audioControl("seek", target * 1000).catch(() => {});
              } else {
                engineRef.current?.seek(target);
              }
              setCurrentSec(target);
              setSeekEpoch((e) => e + 1);
            }
            if (xfer.sourceDeviceId && xfer.shouldPlay) {
              api.connectSendCommand({ to: xfer.sourceDeviceId, action: "pause" }).catch((error) => showToast(String(error)));
            }
            if (!xfer.shouldPlay) {
              if (usedNative) {
                await api.audioControl("pause").catch(() => {});
              } else {
                engineRef.current?.pause();
              }
              playingRef.current = false;
              setPlaying(false);
              api.coreSetPlaybackStatus("Paused", Math.round(target * 1000)).catch(() => {});
            }
          }
          api
            .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
            .catch(() => {});
        } catch (e) {
          const msg = String(e);
          if (stale() || msg.includes("AbortError")) return;
          const decision = nextRecoveryAction(recoveryStateRef.current, currentSong.id, msg);
          recoveryStateRef.current = decision.nextState;
          if (!decision.shouldRetry) {
            setPlaying(false);
            playingRef.current = false;
            setPlaybackError(msg);
            setStreamBuffering(false);
            setAudioReady(false);
            showToast(`Playback failed: ${msg}`);
            return;
          }
          try {
            const retryInfo = await api.resolveStreamInfo(
              currentSong.id,
              currentSong.title,
              currentSong.artist,
              decision.refreshUrl
            );
            if (stale()) return;
            setStreamInfo(retryInfo);
            engineRef.current?.setTrackLoudnessDb(retryInfo.loudness_db ?? null);
            await engineRef.current?.loadAndPlay(retryInfo.stream_url, config?.playback_speed || 1.0);
            if (stale()) return;
            if (pendingSeekRef.current !== null) engineRef.current?.seek(pendingSeekRef.current);
            pendingSeekRef.current = null;
            if (!playingRef.current) engineRef.current?.pause();
            audioReadyRef.current = true;
            setAudioReady(true);
            api
              .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
              .catch(() => {});
          } catch (retryErr) {
            const retryMsg = String(retryErr);
            if (!stale() && !retryMsg.includes("AbortError")) {
              setPlaying(false);
              playingRef.current = false;
              setPlaybackError(retryMsg);
              setStreamBuffering(false);
              setAudioReady(false);
              showToast(`Playback failed: ${retryMsg}`);
            }
          }
        }
      })();
    }

    requestLyrics(handoffInfo?.duration_sec ?? knownDurationS);

    if (!isLocalTrack) {
      api
        .fetchSponsorblock(currentSong.id)
        .then((segs) => {
          if (!stale()) setSkipSegments(segs);
        })
        .catch(() => {});
    }

    api
      .fetchSongBio(currentSong.title, currentSong.artist)
      .then((b) => {
        if (!stale()) setBio(b);
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (prefetchTimer !== null) window.clearTimeout(prefetchTimer);
      engineRef.current?.stopImmediate();
      if (nativeAudioActiveRef.current) {
        if (gaplessSkipStopRef.current) {
          gaplessSkipStopRef.current = false;
        } else {
          nativeAudioActiveRef.current = false;
          setNativeAudioActive(false);
          api.audioControl("stop").catch(() => {});
        }
      }
    };
  }, [activeVideoKey]);

  // Poll native WASAPI playback clock, gapless pre-buffering/handoff & telemetry
  useEffect(() => {
    if (!nativeAudioActive) return;
    let alive = true;
    let polling = false;
    let lastUiClock = 0;
    const id = window.setInterval(async () => {
      if (polling) return;
      polling = true;
      try {
        const st = await api.audioControl("state");
        if (!alive || !nativeAudioActiveRef.current) return;
        const cur = st.position_ms / 1000;
        const dur = st.duration_ms > 0 ? st.duration_ms / 1000 : durationSecRef.current;

        const song = currentSongRef.current;
        const gwCount = st.gapless_transitions ?? 0;
        const transitioned =
          Boolean(song) &&
          ((Boolean(st.current_track_id) && st.current_track_id !== song!.id) ||
            gwCount > lastGaplessCountRef.current) &&
          gaplessHandoffIdRef.current !== st.current_track_id;

        if (transitioned && song) {
          const target = peekNextQueueIndex({
            queueLen: queueRef.current.length,
            queueIndex: queueIndexRef.current,
            repeatMode: repeatModeRef.current,
          });
          const nextTrack = target ? queueRef.current[target.nextIdx] : null;
          if (target && nextTrack && (!st.current_track_id || st.current_track_id === nextTrack.id)) {
            lastGaplessCountRef.current = gwCount;
            reportCompletedListen(target.nextIdx);
            gaplessHandoffIdRef.current = nextTrack.id;
            gaplessSkipStopRef.current = true;
            gaplessQueuedForRef.current = null;
            gaplessResolvingKeyRef.current = null;
            scrobbledCurrentRef.current = null;
            ytmReportedRef.current = null;
            playStartWallRef.current = Date.now();
            playHeardMsRef.current = 0;
            lastHeardPosition.current = cur;
            lastTickWallMsRef.current = Date.now();
            streamGuardRef.current += 1;
            const res = await api.coreNextTrack(true).catch(() => null);
            if (!alive || !res) return;
            const projected = applyCoreResult(res);
            if (!projected || projected.currentIndex < 0) return;
            const authoritativeNext = projected.tracks[projected.currentIndex] ?? nextTrack;
            currentSongRef.current = authoritativeNext;
            setPlaySeq((s) => s + 1);
            setCurrentSec(cur);
            if (st.duration_ms > 0) setDurationSec(dur);
            api.coreSetPlaybackStatus("Playing", Math.round(cur * 1000)).catch(() => {});
            recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
            api.recordPlay(authoritativeNext, null, recordedPlayAtRef.current).then(setRecent).catch(() => {});
            return;
          }
        }

        const clockNow = Date.now();
        if (!isScrubbingRef.current && clockNow >= seekLockUntilRef.current) {
          currentSecRef.current = cur;
          if (st.paused || clockNow - lastUiClock >= 235) {
            lastUiClock = clockNow;
            setCurrentSec(cur);
          }
        }
        if (st.duration_ms > 0) setDurationSec(dur);

        const nowWall = Date.now();
        const previousPosition = lastHeardPosition.current;
        if (!st.paused && previousPosition !== null && cur > previousPosition && nowWall >= seekLockUntilRef.current && lastTickWallMsRef.current > 0) {
          const deltaMs = nowWall - lastTickWallMsRef.current;
          if (deltaMs > 0 && deltaMs < 2500) {
            playHeardMsRef.current += Math.min(deltaMs, (cur - previousPosition) * 1000);
            if (song) {
              recoveryStateRef.current = recordHealthyPlaybackProgress(
                recoveryStateRef.current,
                song.id,
                deltaMs,
              );
            }
          }
        }
        lastHeardPosition.current = cur;
        lastTickWallMsRef.current = nowWall;

        const segs = skipSegmentsRef.current;
        if (segs.length > 0 && !st.paused && nowWall - lastSkipCheckRef.current > 700) {
          const hit = segs.find((s) => st.position_ms >= s.start_ms && st.position_ms < s.end_ms - 600);
          if (hit) {
            lastSkipCheckRef.current = nowWall;
            api.audioControl("seek", hit.end_ms).catch(() => {});
          }
        }

        if (song && dur > 0) {
          if (
            shouldReportYouTubePlay(song.id, playHeardMsRef.current, dur * 1000) &&
            ytmReportedRef.current !== `${song.id}:${playStartWallRef.current}`
          ) {
            ytmReportedRef.current = `${song.id}:${playStartWallRef.current}`;
            api.reportYtmPlay(song.id, Math.floor(playHeardMsRef.current / 1000)).catch(() => {});
          }
          if (dur > 30 && scrobbledCurrentRef.current !== song.id && cur >= Math.min(dur * 0.5, 240)) {
            scrobbledCurrentRef.current = song.id;
            api
              .scrobbleEvent(song, true, playStartWallRef.current, Math.round(dur * 1000))
              .catch(() => {});
          }
        }

        const nextTarget = peekNextQueueIndex({
          queueLen: queueRef.current.length,
          queueIndex: queueIndexRef.current,
          repeatMode: repeatModeRef.current,
        });
        const nextTrack = nextTarget ? queueRef.current[nextTarget.nextIdx] : null;
        const pairKey =
          song && nextTrack && nextTarget
            ? `${song.id}:${queueIndexRef.current}->${nextTrack.id}:${nextTarget.nextIdx}`
            : null;
        if (
          song &&
          nextTrack &&
          nextTarget &&
          pairKey &&
          !st.paused &&
          !st.ended &&
          (cur >= 4 || (dur > 0 && cur >= dur * 0.35)) &&
          gaplessResolvingKeyRef.current !== pairKey &&
          gaplessQueuedForRef.current?.nextId !== nextTrack.id &&
          Math.abs((configRef.current?.playback_speed || 1.0) - 1.0) < 0.01
        ) {
          gaplessResolvingKeyRef.current = pairKey;
          const capturedSongId = song.id;
          const capturedNextIdx = nextTarget.nextIdx;
          api
            .resolveStreamInfo(nextTrack.id, nextTrack.title, nextTrack.artist)
            .then(async (nextInfo) => {
              if (
                !alive ||
                !nativeAudioActiveRef.current ||
                currentSongRef.current?.id !== capturedSongId
              ) {
                return;
              }
              const nextMap = gaplessNextStreamMapRef.current;
              nextMap.delete(nextTrack.id);
              nextMap.set(nextTrack.id, nextInfo);
              while (nextMap.size > 4) {
                const oldest = nextMap.keys().next().value;
                if (oldest === undefined) break;
                nextMap.delete(oldest);
              }
              await api.audioQueueNext({
                videoId: nextTrack.id,
                streamUrl: nextInfo.stream_url,
                mimeType: nextInfo.mime_type,
                bitrateKbps: nextInfo.bitrate_kbps,
                sourceLabel: nextInfo.source_label,
                loudnessDb: nextInfo.loudness_db ?? null,
                volume: effectiveVolume01({ volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current }),
              });
              if (
                alive &&
                nativeAudioActiveRef.current &&
                currentSongRef.current?.id === capturedSongId
              ) {
                gaplessQueuedForRef.current = {
                  currentId: capturedSongId,
                  nextId: nextTrack.id,
                  nextIdx: capturedNextIdx,
                };
              }
            })
            .catch(() => {
              if (gaplessResolvingKeyRef.current === pairKey) {
                gaplessResolvingKeyRef.current = null;
              }
            });
        }

        if (st.ended) {
          // Guard against premature native EOF mid-song (expired URL / chunk hiccup):
          // apply bounded recovery policy before skipping or restarting.
          const isPremature = Boolean(song) && dur >= 15 && cur > 0.5 && cur < dur - 5;
          if (isPremature && song) {
            if (recoveryInFlightRef.current) return;
            const decision = nextRecoveryAction(
              recoveryStateRef.current,
              song.id,
              "premature EOF",
              { isPrematureEof: true },
            );
            recoveryStateRef.current = decision.nextState;
            if (decision.shouldRetry) {
              recoveryInFlightRef.current = true;
              const recoverEpoch = playbackEpochRef.current;
              const recoverGuard = streamGuardRef.current;
              const resumeSec = cur;
              clearRecoveryTimer();
              recoveryTimerRef.current = window.setTimeout(() => {
                recoveryTimerRef.current = null;
                if (
                  !alive ||
                  recoverEpoch !== playbackEpochRef.current ||
                  recoverGuard !== streamGuardRef.current ||
                  currentSongRef.current?.id !== song.id
                ) {
                  recoveryInFlightRef.current = false;
                  return;
                }
                api
                  .resolveStreamInfo(song.id, song.title, song.artist, decision.refreshUrl)
                  .then(async (fresh) => {
                    if (
                      !alive ||
                      recoverEpoch !== playbackEpochRef.current ||
                      recoverGuard !== streamGuardRef.current ||
                      currentSongRef.current?.id !== song.id
                    ) return;
                    setStreamInfo(fresh);
                    await api.audioStartTrack({
                      videoId: song.id,
                      streamUrl: fresh.stream_url,
                      mimeType: fresh.mime_type,
                      bitrateKbps: fresh.bitrate_kbps,
                      sourceLabel: fresh.source_label,
                      loudnessDb: fresh.loudness_db ?? null,
                      volume: effectiveVolume01({ volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current }),
                    });
                    if (!alive || recoverEpoch !== playbackEpochRef.current || recoverGuard !== streamGuardRef.current) return;
                    await api.audioControl("seek", resumeSec * 1000).catch(() => {});
                    if (!playingRef.current) await api.audioControl("pause").catch(() => {});
                  })
                  .catch(() => {
                    if (!alive || recoverEpoch !== playbackEpochRef.current || recoverGuard !== streamGuardRef.current) return;
                    const nextCheck = nextRecoveryAction(
                      recoveryStateRef.current,
                      song.id,
                      "native premature EOF retry failed",
                      { isPrematureEof: true },
                    );
                    if (!nextCheck.shouldRetry) {
                      nativeAudioActiveRef.current = false;
                      setNativeAudioActive(false);
                      showToast(`Skipped "${song.title}": stream unavailable`);
                      stepQueueRef.current(1, true);
                    }
                  })
                  .finally(() => {
                    recoveryInFlightRef.current = false;
                  });
              }, decision.delayMs);
              return;
            }
            showToast(`Skipped "${song.title}": stream could not recover`);
          }
          const isRepeatOne = repeatModeRef.current === "one";
          if (isRepeatOne) {
            // Keep nativeAudioActiveRef true briefly so stepQueue knows to restart the native WASAPI track cleanly.
            stepQueueRef.current(1, true);
          } else {
            nativeAudioActiveRef.current = false;
            setNativeAudioActive(false);
            stepQueueRef.current(1, true);
          }
        }
      } catch {
        // ignore transient IPC error
      } finally { polling = false; }
    }, 125);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [nativeAudioActive]);

  const seekSecSynced = useCallback(
    (sec: number) => {
      if (activeRadioRef.current) return;
      const clamped = Math.max(0, sec);
      if (roomRef.current?.intercept({kind: "seek", ms: clamped * 1000})) return;
      if (remoteStateParsed) {
        setRemoteOptimistic((prev) => ({
          devId: remoteStateParsed.dev.id,
          ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
          posSec: clamped,
          at: Date.now(),
        }));
        api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: "seek",
            pos: Math.round(clamped * 1000),
          })
          .catch(() => {});
        return;
      }
      seekLockUntilRef.current = Date.now() + 850;
      if (!audioReadyRef.current) {
        pendingSeekRef.current = clamped;
      } else if (nativeAudioActiveRef.current) {
        api.audioControl("seek", clamped * 1000).catch(() => {});
      } else {
        engineRef.current?.seek(clamped);
      }
      lastHeardPosition.current = null;
      currentSecRef.current = clamped;
      setCurrentSec(clamped);
      setSeekEpoch((e) => e + 1);
      api
        .coreSetPlaybackStatus(playingRef.current ? "Playing" : "Paused", Math.round(clamped * 1000))
        .catch(() => {});
    },
    [remoteStateParsed]
  );

  // Sync Windows tray, Taskbar ThumbBar, SMTC MediaSession, and Discord IPC
  useEffect(() => {
    const title = activeRadio ? activeRadio.name : currentSong?.title ?? null;
    const artist = activeRadio ? activeRadio.country || "Live radio" : currentSong?.artist ?? null;
    const thumb = activeRadio ? activeRadio.favicon ?? null : currentSong?.thumbnail_url ?? null;

    api
      .updatePlaybackMetadata({
        title,
        artist,
        artwork_url: activeRadio?.favicon ?? currentSong?.thumbnail_url ?? null,
        playing,
        liked: currentLiked,
      })
      .catch(() => {});

    api
      .updateDiscordPresence({
        title,
        artist,
        artworkUrl: thumb,
        playing,
        elapsedMs: Math.round(effectiveCurrentSec * 1000),
        durationMs: Math.round(durationSec * 1000),
        videoId: activeRadio ? null : currentSong?.id ?? null,
      })
      .catch(() => {});

    if ("mediaSession" in navigator && title) {
      navigator.mediaSession.metadata = new MediaMetadata({
        title,
        artist: artist ?? "Sonora",
        album: currentSong?.album_name ?? "Sonora",
        artwork: thumb ? [{ src: thumb, sizes: "544x544", type: "image/jpeg" }] : [],
      });
      navigator.mediaSession.playbackState = playing ? "playing" : "paused";
    }
  }, [
    currentSong?.id,
    currentSong?.title,
    activeRadio?.id,
    playing,
    currentLiked,
    Math.round(durationSec),
    seekEpoch,
  ]);

  const timelineSecond = Math.floor(effectiveCurrentSec);
  useEffect(() => {
    const duration = activeRadio ? 0 : Math.max(0, effectiveDurationSec);
    const position = Math.min(duration, Math.max(0, effectiveCurrentSec));
    api.updateMediaPosition(Math.round(position * 1000), Math.round(duration * 1000)).catch(() => {});
    if ("mediaSession" in navigator) {
      try {
        if (duration > 0) navigator.mediaSession.setPositionState({ duration, position, playbackRate: config?.playback_speed || 1 });
        else navigator.mediaSession.setPositionState();
      } catch {}
    }
  }, [timelineSecond, effectiveDurationSec, currentSong?.id, activeRadio?.id, seekEpoch, effectivePlaying, config?.playback_speed]);
  useEffect(() => {
    const unlisten = listen<number>("sonora://media-seek", event => seekSecSynced(event.payload / 1000));
    try { navigator.mediaSession?.setActionHandler("seekto", event => { if (event.seekTime !== undefined) seekSecSynced(event.seekTime); }); } catch {}
    return () => { unlisten.then(dispose => dispose()); try { navigator.mediaSession?.setActionHandler("seekto", null); } catch {} };
  }, [seekSecSynced]);

  const togglePlay = useCallback(() => {
    if (roomRef.current?.intercept({kind:"toggle"})) return;
    if (remoteStateParsed) {
      const nextPlaying = !remoteStateParsed.playing;
      setRemoteOptimistic((prev) => ({
        devId: remoteStateParsed.dev.id,
        ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
        playing: nextPlaying,
        posSec: effectiveCurrentSec,
        at: Date.now(),
      }));
      api
        .connectSendCommand({
          to: remoteStateParsed.dev.id,
          action: nextPlaying ? "play" : "pause",
        })
        .catch(() => {});
      return;
    }
    if (restoredAwaitingPlayRef.current && currentSongRef.current && !activeRadioRef.current) {
      restoredAwaitingPlayRef.current = false;
      pendingSeekRef.current = currentSecRef.current > 0 ? currentSecRef.current : null;
      playingRef.current = true;
      audioReadyRef.current = false;
      setPlaying(true);
      setAudioReady(false);
      setPlaySeq((s) => s + 1);
      api.coreSetPlaybackStatus("Playing", Math.round(currentSecRef.current * 1000)).catch(() => {});
      return;
    }
    if (playbackError && currentSongRef.current && !activeRadioRef.current) {
      setPlaybackError(null);
      pendingSeekRef.current = currentSecRef.current;
      playingRef.current = true;
      audioReadyRef.current = false;
      setPlaying(true);
      setAudioReady(false);
      setPlaySeq(sequence=>sequence+1);
      api.coreSetPlaybackStatus("Buffering", Math.round(currentSecRef.current * 1000)).catch(() => {});
      return;
    }
    if (!audioReadyRef.current && !activeRadioRef.current && currentSongRef.current) {
      playingRef.current = !playingRef.current;
      setPlaying(playingRef.current);
      api
        .coreSetPlaybackStatus(playingRef.current ? "Playing" : "Paused", Math.round(currentSecRef.current * 1000))
        .catch(() => {});
      return;
    }
    const nextPlaying = !playingRef.current;
    if (nativeAudioActiveRef.current) {
      api.audioControl(nextPlaying ? "resume" : "pause").catch(() => {});
      playingRef.current = nextPlaying;
      setPlaying(nextPlaying);
      api
        .coreSetPlaybackStatus(nextPlaying ? "Playing" : "Paused", Math.round(currentSecRef.current * 1000))
        .catch(() => {});
      return;
    }
    const eng = engineRef.current;
    if (!eng) return;
    playingRef.current = nextPlaying;
    setPlaying(nextPlaying);
    if (nextPlaying) {
      eng.play().catch(() => {});
    } else {
      eng.pause();
    }
    api
      .coreSetPlaybackStatus(nextPlaying ? "Playing" : "Paused", Math.round(currentSecRef.current * 1000))
      .catch(() => {});
  }, [playing, remoteStateParsed, effectiveCurrentSec, playbackError]);

  useEffect(() => {
    setTrackRowPlaybackMirror(currentSong?.id ?? null, effectivePlaying, togglePlay);
  }, [currentSong?.id, effectivePlaying, togglePlay]);

  const handleToggleLike = useCallback(
    async (track: Track) => {
      const nextLiked = !likedIds.has(track.id);
      const updated = await api.toggleLike(track, nextLiked);
      setLikedIds(new Set(updated));
      if (tab === "liked" || homeChip === "liked") {
        setLikedTracks(await api.listLiked());
      }
    },
    [likedIds, tab, homeChip]
  );

  useEffect(() => {
    let lastRecordedAt = 0;
    let lastHeard = 0;
    let running = false;
    const interval = window.setInterval(() => {
      const track = currentSongRef.current;
      const playedAt = recordedPlayAtRef.current;
      const heard = Math.floor(playHeardMsRef.current);
      if (activeRadioRef.current || !track || !playedAt || heard < 1000 || running) return;
      if (playedAt === lastRecordedAt && heard - lastHeard < 1000) return;
      running = true;
      api.recordPlay(track, heard, playedAt).then(recent => {
        lastRecordedAt = playedAt;
        lastHeard = heard;
        setRecent(recent);
      }).catch(() => {}).finally(() => { running = false; });
    }, 30_000);
    return () => window.clearInterval(interval);
  }, []);

  const reportCompletedListen = useCallback((excludeNextIdx?: number) => {
    const prevTrack = currentSongRef.current;
    if (!prevTrack || activeRadioRef.current) return;
    const heardMs = Math.round(playHeardMsRef.current);
    if (heardMs < 1_000) return;
    const lengthMs =
      prevTrack.duration_ms ??
      (durationSecRef.current > 0 ? Math.round(durationSecRef.current * 1000) : null);
    const fromAutoplay = autoplayIdsRef.current.has(prevTrack.id);
    const curIdx = queueIndexRef.current;
    const startAfter = Math.max(
      curIdx + 1,
      excludeNextIdx !== undefined ? excludeNextIdx + 1 : curIdx + 1
    );
    const qSnap = queueRef.current;
    const upcomingAutoplay =
      startAfter < qSnap.length
        ? qSnap.slice(startAfter).filter((t) => autoplayIdsRef.current.has(t.id))
        : [];

    api
      .recordListenOutcome(prevTrack, heardMs, lengthMs, fromAutoplay, upcomingAutoplay, recordedPlayAtRef.current || undefined)
      .then((reordered) => {
        if (!reordered || reordered.length < 2) return;
        // Refresh the steered queue straight from RustCore (authoritative owner).
        api.corePlaybackSnapshot().then((snap) => applyCoreResult(snap)).catch(() => {});
      })
      .catch(() => {});
  }, [applyCoreResult]);

  const toggleShuffle = useCallback(() => {
    if (remoteStateParsed) {
      const next = !remoteStateParsed.shuffle;
      setRemoteOptimistic((prev) => ({
        devId: remoteStateParsed.dev.id,
        ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
        shuffle: next,
        at: Date.now(),
      }));
      api
        .connectSendCommand({
          to: remoteStateParsed.dev.id,
          action: "shuffle",
          value: next ? 1 : 0,
        })
        .catch(() => {});
      return;
    }
    api
      .coreToggleShuffle(Date.now())
      .then((res) => applyCoreResult(res))
      .catch((e) => showToast(String(e)));
  }, [remoteStateParsed, applyCoreResult, showToast]);

  const cycleRepeat = useCallback(() => {
    if (remoteStateParsed) {
      const cur = remoteStateParsed.repeat;
      const next: "off" | "all" | "one" = cur === "off" ? "all" : cur === "all" ? "one" : "off";
      setRemoteOptimistic((prev) => ({
        devId: remoteStateParsed.dev.id,
        ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
        repeat: next,
        at: Date.now(),
      }));
      api
        .connectSendCommand({
          to: remoteStateParsed.dev.id,
          action: "repeat",
          mode: next,
        })
        .catch(() => {});
      return;
    }
    api
      .coreCycleRepeat()
      .then((res) => applyCoreResult(res))
      .catch((e) => showToast(String(e)));
  }, [remoteStateParsed, applyCoreResult, showToast]);

  const persistLocalVolume = useCallback((next: LocalVolumeState, immediate = false) => {
    if (volumePersistTimerRef.current !== null) {
      window.clearTimeout(volumePersistTimerRef.current);
      volumePersistTimerRef.current = null;
    }
    const write = () => {
      const cfg = configRef.current;
      if (!cfg) return;
      api.saveConfig({ ...cfg, volume_pct: next.volume, muted: next.muted }).then(setConfig).catch(() => {});
    };
    if (immediate) write();
    else volumePersistTimerRef.current = window.setTimeout(write, 180);
  }, []);

  const commitLocalVolumeState = useCallback(
    (next: LocalVolumeState, immediatePersist = false) => {
      preMuteVolumeRef.current = next.preMuteVolume;
      volumeRef.current = next.volume;
      mutedRef.current = next.muted;
      setVolume(next.volume);
      setMuted(next.muted);
      // Always push to both engines regardless of nativeAudioActiveRef so a mute/volume
      // change during buffering, device switch, or track start can never be dropped.
      api.audioControl("volume", next.volume / 100).catch(() => {});
      api.audioControl("mute", next.muted ? 1 : 0).catch(() => {});
      engineRef.current?.setVolume(next.volume / 100);
      engineRef.current?.setMuted(next.muted);
      persistLocalVolume(next, immediatePersist);
    },
    [persistLocalVolume],
  );

  const applyVolume01 = useCallback(
    (v01: number) => {
      if (remoteStateParsed) {
        const pct = Math.round(Math.max(0, Math.min(1, v01)) * 100);
        setRemoteOptimistic((prev) => ({
          devId: remoteStateParsed.dev.id,
          ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
          volumePct: pct,
          at: Date.now(),
        }));
        if (remoteVolTimerRef.current !== null) window.clearTimeout(remoteVolTimerRef.current);
        remoteVolTimerRef.current = window.setTimeout(() => {
          api
            .connectSendCommand({
              to: remoteStateParsed.dev.id,
              action: "volume",
              value: Math.max(0, Math.min(1, v01)),
            })
            .catch(() => {});
        }, 70);
        return;
      }
      const next = applySliderVolume(
        { volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current },
        v01 * 100,
      );
      commitLocalVolumeState(next, false);
    },
    [remoteStateParsed, commitLocalVolumeState],
  );

  const toggleMute = useCallback(() => {
    if (remoteStateParsed) {
      if (effectiveVolume > 0) {
        preMuteVolumeRef.current = effectiveVolume;
        applyVolume01(0);
      } else {
        const restore = preMuteVolumeRef.current > 0 ? preMuteVolumeRef.current : 80;
        applyVolume01(restore / 100);
      }
      return;
    }
    const next = applyToggleMute({
      volume: volumeRef.current,
      muted: mutedRef.current,
      preMuteVolume: preMuteVolumeRef.current,
    });
    commitLocalVolumeState(next, true);
  }, [effectiveVolume, remoteStateParsed, applyVolume01, commitLocalVolumeState]);

  const beginLocalTrackTransition = useCallback((song: Track) => {
    restoredAwaitingPlayRef.current = false;
    gaplessHandoffIdRef.current = null;
    gaplessSkipStopRef.current = false;
    gaplessQueuedForRef.current = null;
    gaplessResolvingKeyRef.current = null;
    lastGaplessCountRef.current = 0;
    engineRef.current?.stopImmediate();
    api.audioControl("stop").catch(() => {});
    if (nativeAudioActiveRef.current) {
      nativeAudioActiveRef.current = false;
      setNativeAudioActive(false);
    }
    recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
    playHeardMsRef.current = 0;
    audioReadyRef.current = false;
    setAudioReady(false);
    setStreamBuffering(false);
    setPlaybackError(null);
    pendingSeekRef.current = null;
    playingRef.current = true;
    currentSongRef.current = song;
    currentSecRef.current = 0;
    setPlaySeq((s) => s + 1);
    setCurrentSec(0);
    setDurationSec(song.duration_ms ? song.duration_ms / 1000 : parseDurationTextSec(song.duration_text) ?? 0);
    setPlaying(true);
    api.coreSetPlaybackStatus("Playing", 0).catch(() => {});
    api.recordPlay(song, null, recordedPlayAtRef.current).then(setRecent).catch(() => {});
  }, []);

  const playFromList = useCallback(
    async (
      list: Track[],
      index: number,
      opts?: {
        forceLocal?: boolean;
        preserveAutoplayIds?: boolean;
        preserveShuffleOrder?: boolean;
        pushPrevToHistory?: boolean;
        prependToBackStack?: Track[];
        context?: PlaybackContextRef | null;
      }
    ) => {
      const song = list[index];
      if (!song) return;
      if (!opts?.forceLocal && roomRef.current && !roomRef.current.hosting && roomRef.current.view.phase === "live") {
        const shared = toRoomTrack(song);
        if (shared) roomRef.current.suggest(shared, roomPicksPlayNow);
        else showToast("This track cannot be shared in a room");
        return;
      }
      if (opts && "context" in opts) {
        rememberPlaybackContext(opts.context ?? null);
      }
      if (!opts?.forceLocal && remoteStateParsed) {
        const cTracks: ConnectCTrack[] = list.slice(index, index + 60).map((t) => ({
          id: t.id,
          title: t.title,
          artist: t.artist,
          thumb: t.thumbnail_url ?? null,
          length: t.duration_text ?? null,
          album: t.album_name ?? null,
        }));
        setRemoteOptimistic({
          devId: remoteStateParsed.dev.id,
          track: cTracks[0],
          queue: cTracks.slice(1),
          playing: true,
          posSec: 0,
          at: Date.now(),
        });
        api
          .connectTransferTo(remoteStateParsed.dev.id, cTracks, 0, 0, true)
          .catch((e) => showToast(String(e)));
        return;
      }
      if (!opts?.preserveAutoplayIds) {
        reportCompletedListen();
      }
      streamGuardRef.current += 1;
      const preserveShuffle = !opts?.preserveShuffleOrder && shuffledRef.current;
      try {
        const res = await api.corePlayTracks(list, index, opts?.context?.id ?? null, false, {
          preserveShuffle,
          seed: Date.now(),
        });
        const projected = applyCoreResult(res);
        if (!projected || projected.currentIndex < 0) return;
        const active = projected.tracks[projected.currentIndex] ?? res.active ?? song;
        beginLocalTrackTransition(active);
      } catch (e) {
        showToast(String(e));
      }
    },
    [
      reportCompletedListen,
      applyCoreResult,
      beginLocalTrackTransition,
      rememberPlaybackContext,
      remoteStateParsed,
      roomPicksPlayNow,
      showToast,
    ]
  );

  const playShuffled = useCallback(
    async (list: Track[], context?: PlaybackContextRef | null) => {
      if (list.length === 0) return;
      if (context !== undefined) rememberPlaybackContext(context ?? null);
      reportCompletedListen();
      streamGuardRef.current += 1;
      try {
        const res = await api.corePlayTracks(list, 0, context?.id ?? null, false, {
          startShuffled: true,
          seed: Date.now(),
        });
        const projected = applyCoreResult(res);
        if (!projected || projected.currentIndex < 0) return;
        const active = projected.tracks[projected.currentIndex] ?? res.active;
        if (active) beginLocalTrackTransition(active);
      } catch (e) {
        showToast(String(e));
      }
    },
    [rememberPlaybackContext, reportCompletedListen, applyCoreResult, beginLocalTrackTransition, showToast]
  );

  const selectQueueIndex = useCallback(
    async (idx: number) => {
      if (remoteStateParsed) {
        if (idx === 0 && remoteStateParsed.track) { if (!effectivePlaying) togglePlay(); return; }
        const track = effectiveQueue[idx];
        if (!track) return;
        await api.connectSendCommand({to:remoteStateParsed.dev.id, action:"jump", pos:idx - effectiveQueueIndex - 1, track:{id:track.id,title:track.title,artist:track.artist,thumb:track.thumbnail_url,length:track.duration_text,album:track.album_name}}).catch(error=>showToast(String(error)));
        return;
      }
      if (idx < 0 || idx >= queueRef.current.length) return;
      if (idx === queueIndexRef.current) {
        if (!effectivePlaying) togglePlay();
        return;
      }
      reportCompletedListen(idx);
      streamGuardRef.current += 1;
      try {
        const res = await api.coreJumpToIndex(idx);
        const projected = applyCoreResult(res);
        if (!projected || projected.currentIndex < 0) return;
        const active = projected.tracks[projected.currentIndex] ?? res.track;
        if (active) beginLocalTrackTransition(active);
      } catch (e) {
        showToast(String(e));
      }
    },
    [effectivePlaying, togglePlay, reportCompletedListen, applyCoreResult, beginLocalTrackTransition, remoteStateParsed, effectiveQueue, effectiveQueueIndex, showToast]
  );

  const insertPlayNext = useCallback(
    (track: Track) => {
      if (roomRef.current && !roomRef.current.hosting && roomRef.current.view.phase === "live") {
        const shared = toRoomTrack(track);
        if (shared) roomRef.current.suggest(shared, false);
        else showToast("This track cannot be shared in a room");
        return;
      }
      if (remoteStateParsed) {
        api.connectSendCommand({to:remoteStateParsed.dev.id, action:"playNext", tracks:[{id:track.id,title:track.title,artist:track.artist,thumb:track.thumbnail_url,length:track.duration_text,album:track.album_name}]}).catch(error=>showToast(String(error)));
        return;
      }
      if (queueRef.current.length === 0 || queueIndexRef.current < 0) {
        void playFromList([track], 0);
        return;
      }
      api
        .coreEnqueueNext([track])
        .then((res) => {
          applyCoreResult(res);
          showToast(`Playing "${track.title}" next`);
        })
        .catch((e) => showToast(String(e)));
    },
    [remoteStateParsed, applyCoreResult, playFromList, showToast]
  );

  const appendToQueue = useCallback(
    (track: Track) => {
      if (roomRef.current && !roomRef.current.hosting && roomRef.current.view.phase === "live") {
        const shared = toRoomTrack(track);
        if (shared) roomRef.current.suggest(shared, false);
        else showToast("This track cannot be shared in a room");
        return;
      }
      if (remoteStateParsed) {
        api.connectSendCommand({to:remoteStateParsed.dev.id, action:"addToQueue", tracks:[{id:track.id,title:track.title,artist:track.artist,thumb:track.thumbnail_url,length:track.duration_text,album:track.album_name}]}).catch(error=>showToast(String(error)));
        return;
      }
      if (queueRef.current.length === 0 || queueIndexRef.current < 0) {
        void playFromList([track], 0);
        return;
      }
      api
        .coreEnqueueLast([track])
        .then((res) => {
          applyCoreResult(res);
          showToast(`Added "${track.title}" to queue`);
        })
        .catch((e) => showToast(String(e)));
    },
    [remoteStateParsed, applyCoreResult, playFromList, showToast]
  );

  const removeQueueItem = useCallback(async (index: number) => {
    if (remoteStateParsed) {
      const track = effectiveQueue[index];
      if (!track || index <= effectiveQueueIndex) return;
      await api.connectSendCommand({to:remoteStateParsed.dev.id, action:"remove", pos:index-effectiveQueueIndex-1, track:connectTrack(track)}).catch(error=>showToast(String(error)));
      return;
    }
    const current = queueIndexRef.current;
    if (index <= current || index >= queueRef.current.length) return;
    try {
      const res = await api.coreRemoveQueueItem(index);
      const projected = applyCoreResult(res);
      if (projected && res.changed !== null && res.changed !== undefined && projected.currentIndex >= 0) {
        const active = projected.tracks[projected.currentIndex];
        if (active) beginLocalTrackTransition(active);
      }
    } catch (e) {
      showToast(String(e));
    }
  }, [remoteStateParsed, effectiveQueue, effectiveQueueIndex, applyCoreResult, beginLocalTrackTransition, showToast]);

  const moveQueueItem = useCallback(async (from: number, to: number) => {
    if (remoteStateParsed) {
      const track = effectiveQueue[from];
      if (!track || from <= effectiveQueueIndex || to <= effectiveQueueIndex) return;
      await api.connectSendCommand({to:remoteStateParsed.dev.id, action:"move", pos:from-effectiveQueueIndex-1, value:to-effectiveQueueIndex-1, track:connectTrack(track)}).catch(error=>showToast(String(error)));
      return;
    }
    const current = queueIndexRef.current;
    if (from <= current || to <= current || from >= queueRef.current.length || to >= queueRef.current.length) return;
    try {
      const res = await api.coreMoveQueueItem(from, to);
      applyCoreResult(res);
    } catch (e) {
      showToast(String(e));
    }
  }, [remoteStateParsed, effectiveQueue, effectiveQueueIndex, applyCoreResult, showToast]);

  const clearUpcoming = useCallback(async () => {
    if (remoteStateParsed) {
      try {
        for (let index=effectiveQueue.length-1; index>effectiveQueueIndex; index--) {
          await api.connectSendCommand({to:remoteStateParsed.dev.id, action:"remove",pos:index-effectiveQueueIndex-1,track:connectTrack(effectiveQueue[index])});
        }
      } catch (error) { showToast(String(error)); }
      return;
    }
    try {
      const res = await api.coreClearUpcoming();
      applyCoreResult(res);
    } catch (e) {
      showToast(String(e));
    }
  }, [remoteStateParsed, effectiveQueue, effectiveQueueIndex, applyCoreResult, showToast]);

  const saveQueuePlaylist = useCallback(async () => {
    if (!effectiveQueue.length) return;
    const name = `Queue \u00b7 ${new Date().toLocaleDateString()}`;
    try {
      const existing = new Set(playlists.map(playlist=>playlist.id));
      const updated = await api.createPlaylist(name);
      const created = updated.find(playlist=>!existing.has(playlist.id) && playlist.name===name);
      if (!created) throw new Error("Couldn't identify the new playlist");
      for (const track of effectiveQueue) await api.addTrackToPlaylist(created.id,track);
      setPlaylists((await api.bootstrap()).playlists);
      touchPlaylist(created.id);
      showToast(`Saved "${name}"`);
    } catch (error) { showToast(String(error)); }
  }, [effectiveQueue,playlists,touchPlaylist,showToast]);

  const radioRequestEpochRef = useRef<number>(0);
  const liveReconnectTimerRef = useRef<number | null>(null);
  const startRadioFor = useCallback(
    async (seed: Track) => {
      const radioEpoch = ++radioRequestEpochRef.current;
      const contextSnapshot = queueRef.current;
      // Start playing the seed immediately so radio never stalls waiting for upstream discovery.
      await playFromList([seed], 0, { preserveShuffleOrder: true });
      const activeEpoch = playbackEpochRef.current;
      const activeGuard = streamGuardRef.current;
      showToast(`Starting radio from ${seed.title}`);
      try {
        const nextTracks = await api.fetchRecommendedUpNext(seed, contextSnapshot);
        // Discard stale responses if the user started a different song or radio.
        if (
          radioRequestEpochRef.current !== radioEpoch ||
          playbackEpochRef.current !== activeEpoch ||
          streamGuardRef.current !== activeGuard ||
          currentSongRef.current?.id !== seed.id
        ) {
          return;
        }
        const res = await api.coreAppendAutoplay(nextTracks, Date.now());
        applyCoreResult(res);
        if (res.added === 0) {
          showToast("No additional radio tracks found");
          return;
        }
        showToast(`Radio ready (${res.added} up next)`);
      } catch (e) {
        if (radioRequestEpochRef.current === radioEpoch) {
          showToast(String(e));
        }
      }
    },
    [playFromList, applyCoreResult, showToast]
  );

  const lastManualStepAtRef = useRef(0);
  const stepQueue = useCallback(
    async (delta: number, autoEnded = false) => {
      if (activeRadioRef.current) return;
      if (autoEnded && !audioReadyRef.current) return;
      if (!autoEnded) {
        const now = performance.now();
        if (now - lastManualStepAtRef.current < 160) return;
        lastManualStepAtRef.current = now;
      } else {
        // Disarm immediately so a duplicate ended/error event from the same song can never double-skip.
        audioReadyRef.current = false;
      }
      if (roomRef.current && !roomRef.current.hosting && roomRef.current.view.phase === "live") {
        if (!autoEnded) roomRef.current.intercept({kind:delta >= 0 ? "next" : "previous"});
        return;
      }
      if (!autoEnded && remoteStateParsed) {
        if (delta < 0 && effectiveCurrentSec > 3.0) {
          seekSecSynced(0);
          return;
        }
        setRemoteOptimistic((prev) => ({
          devId: remoteStateParsed.dev.id,
          ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
          posSec: 0,
          at: Date.now(),
        }));
        api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: delta >= 0 ? "next" : "previous",
          })
          .catch(() => {});
        return;
      }
      const curQueue = queueRef.current;
      const curIdx = queueIndexRef.current;
      const activeSong = curIdx >= 0 ? curQueue[curIdx] ?? null : null;
      if (curQueue.length === 0) return;

      // Repeat One on natural track completion: advance RustCore epoch cleanly & restart audio.
      if (autoEnded && repeatModeRef.current === "one") {
        reportCompletedListen();
        resetPlaybackRecovery(activeSong?.id ?? null);
        scrobbledCurrentRef.current = null;
        ytmReportedRef.current = null;
        playStartWallRef.current = Date.now();
        recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
        const res = await api.coreNextTrack(true).catch(() => null);
        if (res) applyCoreResult(res);
        if (activeSong) api.recordPlay(activeSong, null, recordedPlayAtRef.current).then(setRecent).catch(() => {});
        playHeardMsRef.current = 0;
        lastHeardPosition.current = null;
        lastTickWallMsRef.current = Date.now();
        setCurrentSec(0);
        setSeekEpoch((e) => e + 1);
        if (nativeAudioActiveRef.current) {
          nativeAudioActiveRef.current = false;
          setNativeAudioActive(false);
          if (activeSong) beginLocalTrackTransition(activeSong);
          return;
        }
        if (engineRef.current) {
          engineRef.current
            .restartCurrent()
            .then(() => {
              audioReadyRef.current = true;
              setAudioReady(true);
              api.coreSetPlaybackStatus("Playing", 0).catch(() => {});
            })
            .catch(() => {
              if (activeSong) beginLocalTrackTransition(activeSong);
            });
        } else if (activeSong) {
          beginLocalTrackTransition(activeSong);
        }
        return;
      }

      // Standard 3-second Previous (|<) rule owned by Rust PlaybackQueueEngine::step_previous.
      if (!autoEnded && delta < 0) {
        const res = await api.corePreviousTrack(Math.round(currentSecRef.current * 1000)).catch(() => null);
        if (!res) return;
        const projected = applyCoreResult(res);
        if (!projected) return;
        if (res.restarted) {
          seekSecSynced(0);
          return;
        }
        if (res.track) {
          reportCompletedListen();
          streamGuardRef.current += 1;
          beginLocalTrackTransition(res.track);
        }
        return;
      }

      // Forward step (delta >= 0) owned by Rust PlaybackQueueEngine::step_next.
      reportCompletedListen(curIdx + 1);
      const nextRes = await api.coreNextTrack(autoEnded).catch(() => null);
      if (!nextRes) return;
      const nextProjected = applyCoreResult(nextRes);
      if (!nextProjected) return;
      if (nextRes.track) {
        streamGuardRef.current += 1;
        beginLocalTrackTransition(nextRes.track);
        return;
      }

      if (config?.auto_play_radio && activeSong) {
        const epoch = playbackEpochRef.current;
        const guard = streamGuardRef.current;
        try {
          const more = await api.fetchRecommendedUpNext(activeSong, queueRef.current);
          if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
          if (queueRef.current.length > queueIndexRef.current + 1) {
            void stepQueueRef.current(1, autoEnded);
            return;
          }
          const appendRes = await api.coreAppendAutoplay(more, Date.now());
          const appendedProjected = applyCoreResult(appendRes);
          if (!appendedProjected) return;
          if (appendRes.added > 0) {
            const advanceRes = await api.coreNextTrack(autoEnded);
            const advProjected = applyCoreResult(advanceRes);
            if (advProjected && advanceRes.track) {
              streamGuardRef.current += 1;
              beginLocalTrackTransition(advanceRes.track);
              return;
            }
          }
          playingRef.current = false;
          setPlaying(false);
          api.coreSetPlaybackStatus("Ended", Math.round(currentSecRef.current * 1000)).catch(() => {});
        } catch {
          if (epoch === playbackEpochRef.current && guard === streamGuardRef.current) {
            playingRef.current = false;
            setPlaying(false);
            api.coreSetPlaybackStatus("Ended", Math.round(currentSecRef.current * 1000)).catch(() => {});
          }
        }
      } else {
        playingRef.current = false;
        setPlaying(false);
        api.coreSetPlaybackStatus("Ended", Math.round(currentSecRef.current * 1000)).catch(() => {});
      }
    },
    [
      config?.auto_play_radio,
      applyCoreResult,
      beginLocalTrackTransition,
      reportCompletedListen,
      seekSecSynced,
      remoteStateParsed,
      effectiveCurrentSec,
    ]
  );
  stepQueueRef.current = stepQueue;

  const roomSeek = (ms: number) => {
    const sec = Math.max(0, ms / 1000);
    seekLockUntilRef.current = Date.now() + 550;
    if (nativeAudioActiveRef.current) void api.audioControl("seek", sec * 1000).catch(() => {});
    else engineRef.current?.seek(sec);
    currentSecRef.current = sec;
    setCurrentSec(sec);
    setSeekEpoch((e) => e + 1);
    api
      .coreSetPlaybackStatus(playingRef.current ? "Playing" : "Paused", Math.round(sec * 1000))
      .catch(() => {});
  };
  const roomPlay = (on: boolean) => {
    restoredAwaitingPlayRef.current = false;
    if (nativeAudioActiveRef.current) void api.audioControl(on ? "resume" : "pause").catch(() => {});
    else if (on) void engineRef.current?.play().catch(() => {});
    else engineRef.current?.pause();
    playingRef.current = on;
    setPlaying(on);
    api
      .coreSetPlaybackStatus(on ? "Playing" : "Paused", Math.round(currentSecRef.current * 1000))
      .catch(() => {});
  };
  roomPlayerRef.current = {
    currentId: () => localSong?.id ?? null,
    current: () => toRoomTrack(localSong),
    upcoming: () => queue.slice(queueIndex + 1).map(toRoomTrack).filter((track): track is NonNullable<typeof track> => Boolean(track)),
    upcomingIds: () => queue.slice(queueIndex + 1).map((track) => track.id),
    playing: () => playingRef.current,
    buffering: () => Boolean(pendingTransferRef.current) || Boolean(localSong && !streamInfo),
    positionMs: () => currentSecRef.current * 1000,
    setRate: (rate) => { if (!nativeAudioActiveRef.current) engineRef.current?.setSpeed(rate * (config?.playback_speed || 1)); },
    play: () => roomPlay(true),
    pause: () => roomPlay(false),
    seekTo: roomSeek,
    load: (tracks, startMs, shouldPlay) => {
      const list = tracks.filter((t) => /^[A-Za-z0-9_-]{11}$/.test(t.id)).map(fromRoomTrack);
      if (!list.length) return;
      pendingTransferRef.current = { trackId: list[0].id, seekSec: startMs / 1000, shouldPlay, projectionStartedAt: Date.now() };
      void playFromList(list, 0, { forceLocal: true, preserveShuffleOrder: true, context: null });
    },
    replaceUpcoming: (tracks) => {
      const valid = tracks.filter((t) => /^[A-Za-z0-9_-]{11}$/.test(t.id)).map(fromRoomTrack);
      api.coreReplaceUpcoming(valid).then((res) => applyCoreResult(res)).catch(() => {});
    },
    addToQueue: (track) => { if (/^[A-Za-z0-9_-]{11}$/.test(track.id)) appendToQueue(fromRoomTrack(track)); },
    playNow: (track) => { if (/^[A-Za-z0-9_-]{11}$/.test(track.id)) void playFromList([fromRoomTrack(track), ...queue.slice(queueIndex + 1)], 0); },
    skipNext: () => { void stepQueue(1); },
    skipPrevious: () => { void stepQueue(-1); },
  };
  useEffect(() => { roomRef.current?.playerChanged(); }, [localSong?.id, queue, playing, seekEpoch]);
  useEffect(() => () => roomRef.current?.stop(false), []);
  const leaveRoom = () => {
    roomRef.current?.stop(true);
    roomRef.current = null;
    setRoomView(null);
  };
  const startRoom = async (name: string, codeText: string | null, askToJoin: boolean) => {
    if (roomStarting || roomRef.current) return;
    if (remoteTargetId) { showToast("Switch playback to this computer to listen together"); return; }
    setRoomStarting(true);
    try {
      const hosting = codeText === null;
      const code = hosting ? RoomCode.generate() : RoomCode.parse(codeText);
      if (!code) throw new Error("Enter a valid 12-character room code");
      const identity = await roomIdentity();
      const proxy = new Proxy({} as RoomPlayer, { get: (_, key) => (...args: unknown[]) => {
        const player = roomPlayerRef.current;
        if (!player) return;
        const method = player[key as keyof RoomPlayer] as (...values: unknown[]) => unknown;
        return method(...args);
      } });
      const room = new RoomSession(identity, await RoomCode.of(code), name.trim().slice(0, 40) || "Listener", hosting, proxy, setRoomView, showToast, askToJoin);
      roomRef.current = room;
      setRoomView(room.view);
      await room.start();
    } catch (error) {
      roomRef.current?.stop(false);
      roomRef.current = null;
      setRoomView(null);
      showToast(String(error));
    } finally { setRoomStarting(false); }
  };


  // Keep native gapless pre-buffer aligned if queue, shuffle, or repeat mode changes
  useEffect(() => {
    if (!nativeAudioActive || !gaplessQueuedForRef.current) return;
    const target = peekNextQueueIndex({
      queueLen: queue.length,
      queueIndex,
      repeatMode,
    });
    const expectedNextId = target ? queue[target.nextIdx]?.id : undefined;
    const cur = gaplessQueuedForRef.current;
    if (cur.currentId !== currentSong?.id || cur.nextId !== expectedNextId) {
      gaplessQueuedForRef.current = null;
      gaplessResolvingKeyRef.current = null;
      api.audioQueueNext(null).catch(() => {});
    }
  }, [nativeAudioActive, repeatMode, shuffled, queue, queueIndex, currentSong?.id]);

  // Keep dynamic playback/UI state in a ref so Tauri media listeners, MediaSession,
  // and keyboard shortcuts register once on mount without per-second teardown races.
  const shortcutCtxRef = useRef({
    togglePlay,
    stepQueue,
    currentSong,
    handleToggleLike,
    fullscreenOpen,
    ctxMenu,
    navigate,
    seekSecSynced,
    inspectorTab,
    panelKind,
    playFromList,
    applyVolume01,
    commitLocalVolumeState,
    effectiveCurrentSec,
    effectiveDurationSec,
    effectiveVolume,
    remoteStateParsed,
    appendToQueue,
    insertPlayNext,
    selectQueueIndex,
    removeQueueItem,
    moveQueueItem,
    showToast,
    toggleMute,
    toggleShuffle,
    cycleRepeat,
  });
  shortcutCtxRef.current = {
    togglePlay,
    stepQueue,
    currentSong,
    handleToggleLike,
    fullscreenOpen,
    ctxMenu,
    navigate,
    seekSecSynced,
    inspectorTab,
    panelKind,
    playFromList,
    applyVolume01,
    commitLocalVolumeState,
    effectiveCurrentSec,
    effectiveDurationSec,
    effectiveVolume,
    remoteStateParsed,
    appendToQueue,
    insertPlayNext,
    selectQueueIndex,
    removeQueueItem,
    moveQueueItem,
    showToast,
    toggleMute,
    toggleShuffle,
    cycleRepeat,
  };

  // Taskbar / SMTC Media Events & Keyboard Shortcuts (registered once; zero per-tick churn)
  useEffect(() => {
    let disposed = false;
    const unlistenPromise = listen<string>("sonora://media-action", (event) => {
      const ctx = shortcutCtxRef.current;
      switch (event.payload) {
        case "play":
          if (!playingRef.current) ctx.togglePlay();
          break;
        case "pause":
          if (playingRef.current) ctx.togglePlay();
          break;
        case "toggle":
          ctx.togglePlay();
          break;
        case "previous":
          ctx.stepQueue(-1);
          break;
        case "next":
          ctx.stepQueue(1);
          break;
        case "like":
          if (ctx.currentSong) ctx.handleToggleLike(ctx.currentSong);
          break;
      }
    });

    const unlistenConnectCmd = listen<{
      from?: string;
      id?: string;
      action?: string;
      pos?: number;
      value?: number;
      index?: number | null;
      mode?: string | null;
      track?: ConnectCTrack | null;
      tracks?: ConnectCTrack[];
    }>("sonora://connect-command", async (event) => {
      const ctx = shortcutCtxRef.current;
      const cmd = event.payload;
      if (!cmd?.action) return;
      let ok = true;
      let reason: string | null = null;
      try {
        if (ctx.remoteStateParsed) throw new Error("Playback is on another device");
        switch (cmd.action) {
          case "play":
            if (!playingRef.current) ctx.togglePlay();
            break;
          case "pause":
            if (playingRef.current) ctx.togglePlay();
            break;
          case "toggle":
            ctx.togglePlay();
            break;
          case "next":
            void ctx.stepQueue(1);
            break;
          case "previous":
          case "prev":
            ctx.stepQueue(-1);
            break;
          case "seek":
            if (typeof cmd.pos === "number") {
              ctx.seekSecSynced(Math.max(0, cmd.pos / 1000));
            }
            break;
          case "volume":
            if (typeof cmd.value === "number") {
              const pct = Math.max(0, Math.min(100, Math.round(cmd.value * 100)));
              const next = applyRemoteConnectVolume(
                { volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current },
                pct,
              );
              ctx.commitLocalVolumeState(next, false);
            }
            break;
          case "shuffle":
            if (shuffledRef.current !== (Number(cmd.value) > .5)) ctx.toggleShuffle();
            break;
          case "repeat":
            if (cmd.mode !== "off" && cmd.mode !== "all" && cmd.mode !== "one") throw new Error("Invalid repeat mode");
            applyCoreResult(await api.coreSetRepeat(toRustRepeatMode(cmd.mode)));
            break;
          case "autoplay":
            await updateCfg({auto_play_radio:Number(cmd.value) > .5});
            break;
          case "playTrack":
            if (!cmd.track || !/^[A-Za-z0-9_-]{11}$/.test(cmd.track.id)) throw new Error("Track unavailable");
            await ctx.playFromList([localTrack(cmd.track)],0,{forceLocal:true});
            break;
          case "addToQueue":
          case "playNext": {
            const tracks = (cmd.tracks ?? []).filter(track=>/^[A-Za-z0-9_-]{11}$/.test(track.id));
            if (!tracks.length) throw new Error("No playable tracks received");
            for (const track of tracks) {
              if (cmd.action === "playNext") ctx.insertPlayNext(localTrack(track));
              else ctx.appendToQueue(localTrack(track));
            }
            break;
          }
          case "jump":
          case "remove":
          case "move": {
            const index = queueIndexRef.current + 1 + Number(cmd.pos);
            const track = queueRef.current[index];
            if (!Number.isInteger(index) || index <= queueIndexRef.current || !track || track.id !== cmd.track?.id) throw new Error("Queue changed; try again");
            if (cmd.action === "jump") await ctx.selectQueueIndex(index);
            else if (cmd.action === "remove") await ctx.removeQueueItem(index);
            else {
              const destination = queueIndexRef.current + 1 + Number(cmd.value);
              if (!Number.isInteger(destination) || destination <= queueIndexRef.current || destination >= queueRef.current.length) throw new Error("Queue changed; try again");
              await ctx.moveQueueItem(index,destination);
            }
            break;
          }
          default:
            ok = false;
            reason = `Unsupported action: ${cmd.action}`;
        }
      } catch (err) {
        ok = false;
        reason = String(err);
      }
      if (cmd.from && cmd.id) {
        api.connectAckCommand(cmd.from, cmd.id, ok, reason).catch(() => {});
      }
    });

    const unlistenConnectTransfer = listen<{
      transfer?: { queue?: ConnectCTrack[]; index?: number | null; playing?: boolean; from?: string; id?: string };
      adjusted_pos_ms?: number;
    }>("sonora://connect-transfer", async (event) => {
      const ctx = shortcutCtxRef.current;
      const tr = event.payload?.transfer;
      if (!tr?.queue || tr.queue.length === 0) return;
      const mapped: Track[] = tr.queue.map((ct) => ({
        id: ct.id,
        title: ct.title,
        artist: ct.artist || "",
        album_name: ct.album ?? null,
        thumbnail_url: ct.thumb ?? null,
        duration_text: ct.length ?? null,
        is_explicit: false,
      }));
      const idx = Math.max(0, Math.min(mapped.length - 1, tr.index ?? 0));
      const targetSec =
        typeof event.payload?.adjusted_pos_ms === "number" && event.payload.adjusted_pos_ms > 0
          ? event.payload.adjusted_pos_ms / 1000
          : 0;
      pendingTransferRef.current = {
        trackId: mapped[idx].id,
        seekSec: targetSec,
        shouldPlay: tr.playing !== false,
      };
      setRemoteTargetId(null);
      setRemoteOptimistic(null);
      await ctx.playFromList(mapped, idx, { forceLocal: true });
      if (tr.from && tr.id) api.connectAckCommand(tr.from, tr.id, true).catch(() => {});
      ctx.showToast(`Switched "${mapped[idx].title}" to desktop`);
    });

    const unlistenConnectYield = listen<unknown>("sonora://connect-yield", () => {
      const ctx = shortcutCtxRef.current;
      if (playingRef.current) {
        if (nativeAudioActiveRef.current) {
          api.audioControl("pause").catch(() => {});
        } else {
          engineRef.current?.pause();
        }
        setPlaying(false);
        ctx.showToast("Playback moved to another device");
      }
    });

    if ("mediaSession" in navigator) {
      navigator.mediaSession.setActionHandler("play", () => {
        if (!playingRef.current) shortcutCtxRef.current.togglePlay();
      });
      navigator.mediaSession.setActionHandler("pause", () => {
        if (playingRef.current) shortcutCtxRef.current.togglePlay();
      });
      navigator.mediaSession.setActionHandler("previoustrack", () => shortcutCtxRef.current.stepQueue(-1));
      navigator.mediaSession.setActionHandler("nexttrack", () => shortcutCtxRef.current.stepQueue(1));
    }

    // Clear sticky focus left on titlebar window controls after minimize/restore so Space plays/pauses.
    const onWindowFocus = () => {
      const active = document.activeElement as HTMLElement | null;
      if (active?.closest(".win-btn, .mac-dot")) {
        active.blur();
      }
    };

    const onKeyDown = (e: KeyboardEvent) => {
      const ctx = shortcutCtxRef.current;
      const target = e.target as HTMLElement | null;
      const typing = target?.closest("input, textarea, select, [contenteditable=true], [role=textbox]");
      const mod = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();

      if (e.key === "Escape") {
        setArtworkLightbox(null);
        setConnectPopoverOpen(false);
      }
      if (mod && k === "k") {
        e.preventDefault();
        ctx.navigate("search");
        setTimeout(() => searchInputRef.current?.focus(), 40);
        return;
      }
      if (e.defaultPrevented || typing || target?.closest('[role="dialog"], [role="menu"], [role="listbox"]') || document.querySelector('[aria-modal="true"]')) return;
      if ((e.code === "Space" || e.key.startsWith("Arrow")) && target?.closest('button, a, [role="slider"], [role="tab"], [role="switch"]')) return;

      if (e.code === "Space") {
        e.preventDefault();
        if (!e.repeat) ctx.togglePlay();
      } else if ((mod || e.altKey) && e.key === "ArrowRight") {
        e.preventDefault();
        ctx.stepQueue(1);
      } else if ((mod || e.altKey) && e.key === "ArrowLeft") {
        e.preventDefault();
        ctx.stepQueue(-1);
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        if (ctx.effectiveDurationSec > 0) ctx.seekSecSynced(Math.min(ctx.effectiveDurationSec, ctx.effectiveCurrentSec + 5));
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        if (ctx.effectiveDurationSec > 0) ctx.seekSecSynced(Math.max(0, ctx.effectiveCurrentSec - 5));
      } else if (mod && e.key === "ArrowUp") {
        e.preventDefault();
        const base = ctx.remoteStateParsed ? ctx.effectiveVolume : volumeRef.current;
        ctx.applyVolume01(Math.min(100, base + 5) / 100);
      } else if (mod && e.key === "ArrowDown") {
        e.preventDefault();
        const base = ctx.remoteStateParsed ? ctx.effectiveVolume : volumeRef.current;
        ctx.applyVolume01(Math.max(0, base - 5) / 100);
      } else if (k === "m" && !e.repeat) {
        e.preventDefault();
        ctx.toggleMute();
      } else if (mod && k === "s") {
        e.preventDefault();
        ctx.toggleShuffle();
      } else if (mod && k === "r") {
        e.preventDefault();
        ctx.cycleRepeat();
      } else if (mod && e.shiftKey && k === "l") {
        e.preventDefault();
        if (ctx.currentSong) ctx.handleToggleLike(ctx.currentSong);
      } else if (k === "l" && !e.repeat) {
        e.preventDefault();
        setInspectorTab("lyrics");
        setInspectorOpen((o) => (ctx.panelKind === "inspector" && ctx.inspectorTab === "lyrics" ? !o : true));
        setPanelKind("inspector");
      } else if (k === "q" && !e.repeat) {
        e.preventDefault();
        setInspectorTab("queue");
        setInspectorOpen((o) => (ctx.panelKind === "inspector" && ctx.inspectorTab === "queue" ? !o : true));
        setPanelKind("inspector");
      } else if (k === "f" && !e.repeat) {
        e.preventDefault();
        if (ctx.currentSong) setFullscreenOpen((o) => !o);
      } else if (e.key === "Escape") {
        if (ctx.ctxMenu) setCtxMenu(null);
        else if (ctx.fullscreenOpen) setFullscreenOpen(false);
      }
    };
    window.addEventListener("focus", onWindowFocus);
    window.addEventListener("keydown", onKeyDown);

    return () => {
      disposed = true;
      void unlistenPromise.then((u) => { if (disposed) u(); });
      void unlistenConnectCmd.then((u) => { if (disposed) u(); });
      void unlistenConnectTransfer.then((u) => { if (disposed) u(); });
      void unlistenConnectYield.then((u) => { if (disposed) u(); });
      window.removeEventListener("focus", onWindowFocus);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, []);

  // Report local playback state to Your devices (Connect) when enrolled
  useEffect(() => {
    if (!connectView) return;
    const timer = window.setTimeout(() => {
      const snapshot = {
        track: localSong
          ? {
              id: localSong.id,
              title: localSong.title,
              artist: localSong.artist,
              thumb: localSong.thumbnail_url ?? null,
              length: localSong.duration_text ?? null,
              album: localSong.album_name ?? null,
            }
          : null,
        playing,
        pos: Math.max(0, Math.round(currentSec * 1000)),
        queue: queue.slice(Math.max(0, queueIndex + 1), Math.max(0, queueIndex + 1) + 40).map((t) => ({
          id: t.id,
          title: t.title,
          artist: t.artist,
          thumb: t.thumbnail_url ?? null,
          length: t.duration_text ?? null,
          album: t.album_name ?? null,
        })),
        volume: Math.max(0, Math.min(1, volume / 100)),
        shuffle: shuffled,
        repeat: repeatMode,
      };
      api.connectReportLocalState(snapshot).catch(() => {});
    }, 140);
    return () => window.clearTimeout(timer);
  }, [Boolean(connectView), localSong?.id, playing, Math.floor(currentSec / 3), seekEpoch, queue.length, volume, shuffled, repeatMode]);

  const pullPlaybackFromDevice = useCallback(
    async (dev: ConnectRemoteDevice) => {
      const st = (dev.state ?? {}) as {
        track?: ConnectCTrack | null;
        queue?: ConnectCTrack[];
        pos?: number;
        playing?: boolean;
        volume?: number;
      };
      const shown = remoteStateParsed?.dev.id === dev.id ? remoteStateParsed : null;
      const optimistic = remoteOptimistic?.devId === dev.id && remoteOptimistic.track?.id === shown?.track?.id ? remoteOptimistic : null;
      const transferTrack = optimistic?.track ?? st.track;
      if (!transferTrack?.id) {
        setRemoteTargetId(null);
        setRemoteOptimistic(null);
        setConnectPopoverOpen(false);
        showToast("Switched output to this computer");
        return;
      }
      const tail = optimistic?.queue ?? st.queue ?? [];
      const rawQueue = [transferTrack, ...(tail[0]?.id === transferTrack.id ? tail.slice(1) : tail)];
      const mapped: Track[] = rawQueue.map((ct) => ({
        id: ct.id,
        title: ct.title,
        artist: ct.artist || "",
        album_name: ct.album ?? null,
        thumbnail_url: ct.thumb ?? null,
        duration_text: ct.length ?? null,
        is_explicit: false,
      }));
      const idx = 0;
      const basePosMs = typeof st.pos === "number" ? Math.max(0, st.pos) : 0;
      const elapsedMs = st.playing && dev.received_at > 0 ? Math.max(0, Date.now() - dev.received_at) : 0;
      const durationMs = (parseDurationTextSec(transferTrack.length) ?? 0) * 1000;
      const projectedSec = shown ? effectiveCurrentSec : Math.min(durationMs || Number.MAX_SAFE_INTEGER, basePosMs + elapsedMs) / 1000;

      setRemoteTargetId(null);
      setRemoteOptimistic(null);
      pendingTransferRef.current = {
        trackId: mapped[idx].id,
        seekSec: projectedSec,
        shouldPlay: shown?.playing ?? Boolean(st.playing),
        sourceDeviceId: dev.id,
        projectionStartedAt: Date.now(),
      };
      await playFromList(mapped, idx, { forceLocal: true });
      setConnectPopoverOpen(false);
      showToast(`Listening on this computer`);
    },
    [playFromList, showToast, remoteStateParsed, remoteOptimistic, effectiveCurrentSec]
  );

  const handleSelectRemoteTarget = useCallback(
    async (dev: ConnectRemoteDevice) => {
      if (roomRef.current?.view.phase === "live") { showToast("Leave the listening room to switch devices"); return; }
      if (remoteStateParsed?.dev.id === dev.id) return;
      const remoteSnapshot = remoteStateParsed?.dev.state as { track?: ConnectCTrack; queue?: ConnectCTrack[] } | undefined;
      const source = remoteSnapshot?.track ? [remoteSnapshot.track, ...(remoteSnapshot.queue ?? []).filter((t) => t.id !== remoteSnapshot.track!.id)] : queue.slice(Math.max(0, queueIndex)).map((t) => ({ id: t.id, title: t.title, artist: t.artist, thumb: t.thumbnail_url ?? null, length: t.duration_text ?? null, album: t.album_name ?? null }));
      const transferAt = Date.now();
      try {
        if (source.length) {
          await api.connectTransferTo(dev.id, source.slice(0, 60), 0, Math.max(0, Math.round(effectiveCurrentSec * 1000)), effectivePlaying);
          if (remoteStateParsed) await api.connectSendCommand({ to: remoteStateParsed.dev.id, action: "pause" });
          else if (playingRef.current) {
            if (nativeAudioActiveRef.current) await api.audioControl("pause");
            else engineRef.current?.pause();
            playingRef.current = false;
            setPlaying(false);
            api.coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000)).catch(() => {});
          }
        }
        setRemoteTargetId(dev.id);
        setRemoteOptimistic(source[0] ? { devId: dev.id, track: source[0], queue: source.slice(1, 60), playing: effectivePlaying, posSec: effectiveCurrentSec, at: transferAt } : null);
        setConnectPopoverOpen(false);
        showToast(`Listening on ${dev.name}`);
      } catch (error) { showToast(String(error)); }
    }, [remoteStateParsed, queue, queueIndex, effectiveCurrentSec, effectivePlaying, showToast]
  );

  const handleSelectLocalTarget = useCallback(
    async (pullFrom?: ConnectRemoteDevice | null) => {
      if (pullFrom) {
        await pullPlaybackFromDevice(pullFrom);
        return;
      }
      setRemoteTargetId(null);
      setRemoteOptimistic(null);
      setConnectPopoverOpen(false);
      showToast("Listening on this computer");
    },
    [pullPlaybackFromDevice, showToast]
  );

  const handleTransferredAway = useCallback(() => {
    if (playingRef.current) {
      if (nativeAudioActiveRef.current) {
        api.audioControl("pause").catch(() => {});
      } else {
        engineRef.current?.pause();
      }
      playingRef.current = false;
      setPlaying(false);
      api.coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000)).catch(() => {});
    }
    setConnectPopoverOpen(false);
  }, []);

  const openArtist = async (name: string, browseId?: string | null) => {
    navigate("artist");
    setFullscreenOpen(false);
    setArtistView({ name, browseId: browseId ?? null, page: null, heroUrl: null });
    try {
      let resolvedId = browseId && browseId.startsWith("UC") ? browseId : null;
      let page: BrowsePage;
      if (resolvedId) {
        page = await api.browseYtm(resolvedId);
      } else {
        const artistMatch = await api.resolveArtist(name);
        if (artistMatch?.browse_id) {
          resolvedId = artistMatch.browse_id;
          page = await api.browseYtm(resolvedId);
        } else {
          const all = await api.searchAll(name);
          page = { title: name, sections: [], tracks: all.songs };
        }
      }
      const displayName = page.title || name;
      setArtistView({ name: displayName, browseId: resolvedId, page, heroUrl: null });

      const titles = [
        ...page.tracks.map((t) => t.title),
        ...page.sections.flatMap((s) => s.items.map((it) => it.title)),
      ].slice(0, 40);
      api
        .getArtistHeroArt(displayName, resolvedId || displayName, titles)
        .then((hero) => {
          if (hero?.hero_url) {
            setArtistView((cur) =>
              cur && cur.name === displayName ? { ...cur, heroUrl: hero.hero_url } : cur
            );
          }
        })
        .catch(() => {});
    } catch {
      setArtistView({ name, browseId: browseId ?? null, page: { title: name, sections: [], tracks: [] }, heroUrl: null });
    }
  };

  const openDailyMix = useCallback((mix: GeneratedMix) => {
    const covers = Array.from(new Set(mix.tracks.map((track) => track.thumbnail_url).filter((v): v is string => Boolean(v)))).slice(0, 4);
    setActivePlaylist({ summary: { id: mix.id, name: mix.title, position: 0, track_count: mix.tracks.length, cover_url: covers[0] ?? null, collage_urls: covers, description: mix.subtitle, source: "sonora-mix", is_editable: false }, tracks: mix.tracks });
    setPlaylistRenameDraft(null);
    setPlaylistEditOpen(false);
    setPlaylistMenuOpen(false);
    setPlaylistSelectMode(false);
    setPlaylistSelectedPos([]);
    navigate("playlist");
  }, [navigate]);
  useEffect(() => {
    setActivePlaylist(previous => {
      if (!previous || previous.summary.source !== "sonora-mix" || previous.summary.id.startsWith("smart:")) return previous;
      const mix = dailyMixes.find(entry => entry.id === previous.summary.id);
      if (!mix?.tracks.length) return previous;
      const covers = Array.from(new Set(mix.tracks.map(track=>track.thumbnail_url).filter((url):url is string=>Boolean(url)))).slice(0,4);
      return {summary:{...previous.summary, name:mix.title, description:mix.subtitle, track_count:mix.tracks.length, cover_url:covers[0] ?? null, collage_urls:covers}, tracks:mix.tracks};
    });
    setRecentContexts(previous => {
      let changed = false;
      const updated = previous.map(context => {
        const mix = dailyMixes.find(item => context.id === `mix:${item.id}` || context.playlistId === item.id);
        if (!mix?.tracks.length) return context;
        const cover = mix.tracks.find(track => track.thumbnail_url)?.thumbnail_url ?? null;
        const subtitle = `${mix.tracks.length} songs`;
        if (context.cover === cover && context.title === mix.title && context.subtitle === subtitle) return context;
        changed = true;
        return {...context, cover, title: mix.title, subtitle};
      });
      if (changed) {
        try { localStorage.setItem(RECENT_CONTEXTS_STORAGE_KEY, JSON.stringify(updated)); } catch {}
      }
      return changed ? updated : previous;
    });
  }, [dailyMixes]);

  const resolveGeneratedMix = useCallback(async (id: string) => {
    if (id.startsWith("smart:")) return loadSmartMix(id);
    const known = dailyMixes.find((mix) => mix.id === id);
    if (known?.tracks.length) return known;
    const refreshed = await api.fetchHomeRecommendations();
    setDailyMixes(refreshed.daily_mixes);
    return refreshed.daily_mixes.find((mix) => mix.id === id) ?? null;
  }, [dailyMixes]);

  const openLocalPlaylistById = useCallback(
    async (localId: string, fallbackMeta?: Partial<PlaylistSummary>) => {
      if (/^(smart:|daily-|mix-)/.test(localId) || dailyMixes.some((mix) => mix.id === localId)) {
        const mix = await resolveGeneratedMix(localId);
        if (mix) openDailyMix(mix);
        return;
      }
      const [freshPlaylists, tracks] = await Promise.all([
        api.bootstrap().then((b) => b.playlists).catch(() => null),
        api.getPlaylistTracks(localId),
      ]);
      if (freshPlaylists) setPlaylists(freshPlaylists);
      const matchedSummary = (freshPlaylists ?? playlists).find((p) => p.id === localId);
      if (!matchedSummary && !tracks.length && !spotifySyncByLocalId.has(localId)) {
        const mix = await resolveGeneratedMix(localId).catch(() => null);
        if (mix) { openDailyMix(mix); return; }
        showToast("This playlist is no longer available");
        return;
      }
      touchPlaylist(localId);
      const spMeta = spotifySyncByLocalId.get(localId);
      const summary: PlaylistSummary = {
        ...fallbackMeta,
        ...matchedSummary,
        id: localId,
        name: matchedSummary?.name ?? fallbackMeta?.name ?? spMeta?.title ?? "Playlist",
        position: matchedSummary?.position ?? 0,
        track_count: tracks.length || matchedSummary?.track_count || 0,
        cover_url:
          matchedSummary?.cover_url || spMeta?.cover_url || fallbackMeta?.cover_url || null,
        collage_urls: matchedSummary?.collage_urls ?? fallbackMeta?.collage_urls ?? [],
        source: matchedSummary?.source || fallbackMeta?.source || (spMeta ? "spotify" : null),
        folder_name:
          matchedSummary?.folder_name ?? fallbackMeta?.folder_name ?? spMeta?.folder_name ?? null,
        owner_name:
          matchedSummary?.owner_name ?? fallbackMeta?.owner_name ?? spMeta?.owner_name ?? null,
        spotify_revision:
          matchedSummary?.spotify_revision ??
          fallbackMeta?.spotify_revision ??
          spMeta?.revision ??
          null,
      };
      setActivePlaylist({ summary, tracks });
      setPlaylistRenameDraft(null);
      setPlaylistEditOpen(false);
      setPlaylistMenuOpen(false);
      setPlaylistSelectMode(false);
      setPlaylistSelectedPos([]);
      setFullscreenOpen(false);
      navigate("playlist");
      hydrateTrackListDurations(tracks);
    },
    [playlists, spotifySyncByLocalId, navigate, hydrateTrackListDurations, dailyMixes, resolveGeneratedMix, openDailyMix, touchPlaylist, showToast]
  );

  const syncAllSpotify = async () => {
    if (!beginSpotifySync("all")) return;
    try {
      const [pls, links] = await api.syncSpotifyAccount();
      setPlaylists(pls);
      setSpotifySyncs(links);
      api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
      showToast(`Synced ${links.length} Spotify playlists`);
    } catch (error) {
      showToast(String(error));
      api.bootstrap().then(result => { setPlaylists(result.playlists); setSpotifySyncs(result.spotify_syncs); }).catch(() => {});
    } finally {
      endSpotifySync();
    }
  };

  const openSpotifyMixOrPlaylist = useCallback(
    async (mix: { id: string; title: string; cover_url?: string | null }) => {
      const existingLink = spotifySyncs.find(
        (s) => s.id === mix.id || s.source_url.includes(mix.id)
      );
      if (existingLink && existingLink.track_count > 0) {
        await openLocalPlaylistById(existingLink.local_playlist_id, {
          name: existingLink.title,
          cover_url: existingLink.cover_url ?? mix.cover_url,
          source: "spotify",
          folder_name: existingLink.folder_name,
          owner_name: existingLink.owner_name,
        });
        return;
      }
      if (!beginSpotifySync(mix.id)) return;
      showToast(`Syncing ${mix.title}`);
      try {
        const res = await api.syncSpotifyPlaylist(
          `https://open.spotify.com/playlist/${mix.id}`,
          true
        );
        setSpotifySyncs((prev) => [
          ...prev.filter((x) => x.id !== res.link.id),
          res.link,
        ]);
        await openLocalPlaylistById(res.link.local_playlist_id, {
          name: res.link.title,
          cover_url: res.link.cover_url ?? mix.cover_url,
          source: "spotify",
          folder_name: res.link.folder_name,
          owner_name: res.link.owner_name,
        });
        if (res.matched_tracks.length === 0) {
          showToast(`Synced "${res.link.title}" (no playable matches found)`);
        } else {
          showToast(`Opened "${res.link.title}" (${res.matched_tracks.length} tracks)`);
        }
      } catch (e) {
        showToast(String(e));
      } finally {
        endSpotifySync();
      }
    },
    [spotifySyncs, openLocalPlaylistById, showToast]
  );

  const browseRequestRef = useRef(0);
  const openBrowse = async (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    initialThumb?: string | null,
    artist?: string | null
  ) => {
    const request = ++browseRequestRef.current;
    navigate("browse");
    setFullscreenOpen(false);
    setBrowseDetail({ title, browseId, initialThumb: initialThumb ?? null, artist: artist ?? null, page: null });
    try {
      let page = params
        ? await api.browseYtmParams(browseId, params)
        : await api.browseYtm(browseId);
      const mixPid = playlistId || browseId.replace(/^VL/, "");
      if (page.tracks.length === 0 && (mixPid.startsWith("RD") || Boolean(playlistId))) {
        const mixTracks = await api.fetchMixQueue(mixPid).catch(() => []);
        if (mixTracks.length > 0) {
          page = {
            ...page,
            playlist_id: page.playlist_id ?? mixPid,
            thumbnail_url: page.thumbnail_url ?? initialThumb ?? mixTracks[0]?.thumbnail_url,
            tracks: mixTracks,
          };
        }
      }
      if (request !== browseRequestRef.current) return;
      const resolvedArtist =
        artist || page.tracks[0]?.artist || cleanShelfArtist(page.subtitle) || null;
      setBrowseDetail({
        title: page.title || title,
        browseId,
        initialThumb: initialThumb ?? page.thumbnail_url ?? null,
        artist: resolvedArtist,
        page,
      });
    } catch (e) {
      const mixPid = playlistId || browseId.replace(/^VL/, "");
      if (mixPid.startsWith("RD") || Boolean(playlistId)) {
        try {
          const mixTracks = await api.fetchMixQueue(mixPid);
          if (request !== browseRequestRef.current) return;
          setBrowseDetail({
            title,
            browseId,
            initialThumb: initialThumb ?? mixTracks[0]?.thumbnail_url ?? null,
            artist: artist ?? mixTracks[0]?.artist ?? null,
            page: {
              title,
              playlist_id: mixPid,
              thumbnail_url: initialThumb ?? mixTracks[0]?.thumbnail_url,
              sections: [],
              tracks: mixTracks,
            },
          });
          return;
        } catch {
          // fall through to toast
        }
      }
      if (request !== browseRequestRef.current) return;
      showToast(String(e));
      setBrowseDetail({
        title,
        browseId,
        initialThumb: initialThumb ?? null,
        artist: artist ?? null,
        page: { title, sections: [], tracks: [] },
      });
    }
  };

  const searchRequestRef = useRef(0);
  const runSearch = async (q: string) => {
    if (!q.trim()) return;
    const request = ++searchRequestRef.current;
    setSearching(true);
    navigate("search");
    try {
      const bundle = await api.searchAll(q);
      if (request !== searchRequestRef.current) return;
      setSearchBundle(bundle);
    } catch (e) {
      if (request !== searchRequestRef.current) return;
      showToast(String(e));
    } finally {
      if (request === searchRequestRef.current) setSearching(false);
    }
  };

  const handleDownload = async (track: Track) => {
    if (downloadedIds.has(track.id) || downloadingIds.has(track.id)) return;
    setDownloadingIds((s) => new Set([...s, track.id]));
    try {
      const list = await api.downloadTrack(track);
      setDownloads(list);
      showToast(`Downloaded ${track.title}`);
    } catch (e) {
      showToast(`Download failed: ${String(e)}`);
    } finally {
      setDownloadingIds((s) => {
        const n = new Set(s);
        n.delete(track.id);
        return n;
      });
    }
  };

  const openTrackMenu = useCallback(
    (e: React.MouseEvent, track: Track, onRemove?: () => void) => {
      e.preventDefault();
      e.stopPropagation();
      setCtxMenu({
        track,
        x: e.clientX,
        y: e.clientY,
        liked: likedIds.has(track.id),
        downloaded: downloadedIds.has(track.id),
        onRemove,
      });
    },
    [likedIds, downloadedIds]
  );

  useEffect(() => {
    const unlistenCtx = listen<{ action: string; track_json: string }>(
      "sonora://ctx-action",
      (event) => {
        try {
          const t = JSON.parse(event.payload.track_json) as Track;
          switch (event.payload.action) {
            case "play":
              playFromList([t], 0);
              break;
            case "next":
              insertPlayNext(t);
              break;
            case "queue":
              appendToQueue(t);
              break;
            case "radio":
              startRadioFor(t);
              break;
            case "artist":
              openArtist(t.artist.split(",")[0]?.trim() || t.artist, t.artist_id);
              break;
            case "album":
              if (t.album_id) openBrowse(t.album_name || "Album", t.album_id);
              break;
            case "playlist":
              setPlaylistPickerTrack(t);
              break;
            case "like":
              handleToggleLike(t);
              break;
            case "download":
              handleDownload(t);
              break;
            case "copy":
              navigator.clipboard
                ?.writeText(`https://music.youtube.com/watch?v=${t.id}`)
                .then(() => showToast("Copied YouTube Music link"))
                .catch(() => {});
              break;
            case "remove":
              pendingRemoveRef.current?.();
              break;
          }
        } catch {
          // ignore malformed payload
        }
      }
    );
    return () => {
      unlistenCtx.then((u) => u());
    };
  }, [
    playFromList,
    insertPlayNext,
    appendToQueue,
    startRadioFor,
    handleToggleLike,
    showToast,
  ]);

  const playRadioStation = async (station: RadioStation) => {
    streamGuardRef.current += 1;
    restoredAwaitingPlayRef.current = false;
    pendingSeekRef.current = null;
    setPlaybackError(null);
    api.audioControl("stop").catch(() => {});
    reportCompletedListen();
    activeRadioRef.current = station;
    playHeardMsRef.current = 0;
    setCurrentSec(0);
    setDurationSec(0);
    setFullscreenOpen(false);
    setLyrics(null);
    setSkipSegments([]);
    setRemoteTargetId(null);
    engineRef.current?.stopImmediate();
    if (nativeAudioActiveRef.current) {
      nativeAudioActiveRef.current = false;
      setNativeAudioActive(false);
      api.audioControl("stop").catch(() => {});
    }
    rememberPlaybackContext({
      id: `radio:${station.stream_url}`,
      kind: "radio",
      title: station.name,
      subtitle: station.country || "Live radio",
      cover: station.favicon ?? null,
      stationUrl: station.stream_url,
      trackIds: [],
    });
    setActiveRadio(station);
    setPlaying(true);
    const streamTarget =
      proxyPort > 0
        ? `http://127.0.0.1:${proxyPort}/radio?url=${encodeURIComponent(station.stream_url)}`
        : station.stream_url;
    setStreamInfo({
      stream_url: streamTarget,
      mime_type: "audio/mpeg",
      bitrate_kbps: station.bitrate || 128,
      source_label: `Live Radio · ${station.bitrate || 128} kbps`,
      lossless: false,
      offline: false,
    });
    try {
      await engineRef.current?.loadAndPlay(streamTarget, 1.0);
    } catch (e) {
      if (activeRadioRef.current?.id === station.id) {
        setPlaying(false);
        showToast(`Station stream failed: ${String(e)}`);
      }
    }
  };

  const updateCfg = async (patch: Partial<AppConfig>) => {
    if (!config) return;
    const regionChanged = patch.country_code && patch.country_code !== config.country_code;
    const prevDevKey = config.output_device_id || "default";
    const autoDevEq = (patch.auto_device_eq ?? config.auto_device_eq) !== false;
    let nextPatch: Partial<AppConfig> = patch;
    if (autoDevEq) {
      const profiles: Record<string, DeviceEqProfile> = {
        ...(config.device_eq_profiles ?? {}),
        ...(patch.device_eq_profiles ?? {}),
      };
      if (patch.output_device_id !== undefined && patch.output_device_id !== config.output_device_id) {
        profiles[prevDevKey] = {
          eq_enabled: config.eq_enabled ?? true,
          eq_preset: config.eq_preset || "Flat",
          eq_bands: config.eq_bands?.length === 10 ? [...config.eq_bands] : [...EQ_PRESETS.Flat],
          bass_boost_db: config.bass_boost_db ?? 0,
          stereo_width: config.stereo_width ?? 1.0,
        };
        const nextDevKey = patch.output_device_id || "default";
        const restored = profiles[nextDevKey];
        if (restored) {
          nextPatch = {
            ...patch,
            eq_enabled: restored.eq_enabled,
            eq_preset: restored.eq_preset,
            eq_bands: restored.eq_bands?.length === 10 ? [...restored.eq_bands] : [...EQ_PRESETS.Flat],
            bass_boost_db: restored.bass_boost_db,
            stereo_width: restored.stereo_width,
            device_eq_profiles: profiles,
          };
        } else {
          nextPatch = { ...patch, device_eq_profiles: profiles };
        }
      } else if (
        patch.device_eq_profiles === undefined &&
        (patch.eq_enabled !== undefined ||
          patch.eq_preset !== undefined ||
          patch.eq_bands !== undefined ||
          patch.bass_boost_db !== undefined ||
          patch.stereo_width !== undefined)
      ) {
        const bandsSrc = patch.eq_bands ?? config.eq_bands;
        profiles[prevDevKey] = {
          eq_enabled: patch.eq_enabled ?? config.eq_enabled ?? true,
          eq_preset: patch.eq_preset ?? config.eq_preset ?? "Flat",
          eq_bands: bandsSrc?.length === 10 ? [...bandsSrc] : [...EQ_PRESETS.Flat],
          bass_boost_db: patch.bass_boost_db ?? config.bass_boost_db ?? 0,
          stereo_width: patch.stereo_width ?? config.stereo_width ?? 1.0,
        };
        nextPatch = { ...patch, device_eq_profiles: profiles };
      }
    }
    const saved = await api.saveConfig({ ...config, ...nextPatch });
    setConfig(saved);
    if (regionChanged) {
      setChartsCountry(saved.country_code || "US");
      setRadioStations([]);
      Promise.allSettled([api.browseYtm("FEmusic_home"), api.browseYtm("FEmusic_explore")]).then(
        ([homeRes, expRes]) => {
          if (homeRes.status === "fulfilled") setHomePage(homeRes.value);
          if (expRes.status === "fulfilled") setExplorePage(expRes.value);
        }
      );
    }
  };

  const appWindow = getCurrentWindow();
  const collapsed = config?.sidebar_collapsed ?? false;

  const primaryNavItems: { key: TabKey; label: string; active: boolean; icon: React.ReactNode }[] = [
    { key: "home", label: "Home", active: tab === "home", icon: <Home size={15} strokeWidth={1.7} /> },
    {
      key: "explore",
      label: "Explore",
      active: tab === "explore" || tab === "releases",
      icon: <Compass size={15} strokeWidth={1.7} />,
    },
    {
      key: "radio",
      label: "Radio",
      active: tab === "radio" || tab === "podcasts" || tab === "audiobooks",
      icon: <Radio size={15} strokeWidth={1.7} />,
    },
  ];
  const libraryNavItems: { key: TabKey; label: string; active: boolean; icon: React.ReactNode }[] = [
    {
      key: "library",
      label: "Library",
      active: tab === "library" || tab === "playlist" || tab === "spotify",
      icon: <Library size={15} strokeWidth={1.7} />,
    },
    { key: "liked", label: "Liked songs", active: tab === "liked", icon: <Heart size={15} strokeWidth={1.7} /> },
    { key: "downloads", label: "Downloads", active: tab === "downloads", icon: <Download size={15} strokeWidth={1.7} /> },
    {
      key: "history",
      label: "History",
      active: tab === "history" || tab === "replay" || tab === "wrapped" || tab === "listening",
      icon: <History size={15} strokeWidth={1.7} />,
    },
  ];

  const onNavClick = async (key: TabKey) => {
    navigate(key);
    if (key === "liked") setLikedTracks(await api.listLiked());
    if (key === "downloads") {
      const [dlRes, localRes] = await Promise.allSettled([api.listDownloads(), api.listLocalLibrary()]);
      if (dlRes.status === "fulfilled") setDownloads(dlRes.value);
      if (localRes.status === "fulfilled") setLocalLibrary(localRes.value);
    }
    if (key === "radio" && radioStations.length === 0) {
      setRadioLoading(true);
      api.fetchRadioStations(null).then(setRadioStations).catch(error => showToast(String(error))).finally(() => setRadioLoading(false));
    }
  };

  const openTrackAlbum = async (track: Track) => {
    try {
      const resolved = track.album_id && track.album_name ? track : await api.resolveTrackAlbum(track);
      if (resolved?.album_id && resolved.album_name) await openBrowse(resolved.album_name, resolved.album_id, null, null, resolved.thumbnail_url, resolved.artist);
      else showToast("No album is available for this track");
    } catch (error) { showToast(String(error)); }
  };

  const libraryNavigation = <RubberSegment<"overview" | "playlists" | "artists" | "smart" | "spotify"> size="sm" equalSlots={false} aria-label="Library sections" value={tab === "spotify" ? "spotify" : libraryView} onChange={(value) => {
    if (value === "spotify") navigate("spotify");
    else { setLibraryView(value); navigate("library"); }
  }} items={[{ value: "overview", label: "Library" }, { value: "playlists", label: "Playlists" }, { value: "artists", label: "Artists" }, { value: "smart", label: "Smart playlists" }, { value: "spotify", label: "Spotify" }]} />;
  const listeningNavigation = <RubberSegment<"history" | "replay" | "wrapped" | "listening"> size="sm" equalSlots={false} aria-label="Listening history sections" value={tab === "wrapped" || tab === "listening" || tab === "replay" ? tab : "history"} onChange={onNavClick} items={[{value:"history",label:"Recent"},{value:"replay",label:"Replay"},{value:"wrapped",label:"Wrapped"},{value:"listening",label:"Your listening"}]}/>;
  const audioNavigation = <RubberSegment<"radio" | "podcasts" | "audiobooks"> size="sm" equalSlots={false} aria-label="Broadcast and spoken audio" value={tab === "podcasts" || tab === "audiobooks" ? tab : "radio"} onChange={onNavClick} items={[{value:"radio",label:"Live radio"},{value:"podcasts",label:"Podcasts"},{value:"audiobooks",label:"Audiobooks"}]}/>;
  const exploreNavigation = <RubberSegment<"explore" | "releases"> size="sm" equalSlots={false} aria-label="Explore sections" value={tab === "releases" ? "releases" : "explore"} onChange={navigate} items={[{value:"explore",label:"Discover"},{value:"releases",label:"Releases"}]}/>;

  const openShelfItem = (item: ShelfItem, fallbackArtist?: string) => {
    const cleanedArtist = cleanShelfArtist(item.subtitle) || fallbackArtist || "";
    if (isArtistCard(item) && item.browse_id) {
      openArtist(item.title, item.browse_id);
    } else if (item.playlist_id && !item.browse_id) {
      const targetBrowse =
        item.playlist_id.startsWith("VL") || item.playlist_id.startsWith("RD")
          ? item.playlist_id
          : `VL${item.playlist_id}`;
      openBrowse(
        item.title,
        targetBrowse,
        item.params,
        item.playlist_id,
        item.thumbnail_url,
        cleanedArtist || null
      );
    } else if (item.browse_id && !item.browse_id.startsWith("UC")) {
      openBrowse(
        item.title,
        item.browse_id,
        item.params,
        item.playlist_id,
        item.thumbnail_url,
        cleanedArtist || null
      );
    } else if (item.playlist_id) {
      const targetBrowse =
        item.playlist_id.startsWith("VL") || item.playlist_id.startsWith("RD")
          ? item.playlist_id
          : `VL${item.playlist_id}`;
      openBrowse(
        item.title,
        targetBrowse,
        null,
        item.playlist_id,
        item.thumbnail_url,
        cleanedArtist || null
      );
    } else if (item.video_id) {
      void openTrackAlbum({ id: item.video_id, title: item.title, artist: cleanedArtist, thumbnail_url: item.thumbnail_url, is_explicit: item.is_explicit });
    }
  };

  const playShelfItem = async (item: ShelfItem, fallbackArtist?: string, shuffle = false) => {
    const cleanedArtist = cleanShelfArtist(item.subtitle) || fallbackArtist || "";
    const artist = isArtistCard(item);
    const contextId = item.browse_id ?? item.playlist_id;
    const play = (tracks: Track[]) => {
      const context: PlaybackContextRef | null = contextId ? {
        id: `${artist ? "artist" : "album"}:${contextId}`,
        kind: artist ? "artist" : "album", title: item.title,
        subtitle: cleanedArtist || (artist ? "Artist" : "Collection"), cover: item.thumbnail_url ?? null,
        browseId: item.browse_id ?? (item.playlist_id ? `VL${item.playlist_id}` : null),
        trackIds: tracks.map((t) => t.id),
      } : null;
      return shuffle ? playShuffled(tracks, context) : playFromList(tracks, 0, { context });
    };
    try {
      if (item.playlist_id) {
        const tracks = await api.fetchMixQueue(item.playlist_id).catch(() => []);
        if (tracks.length) { await play(tracks); return; }
      }
      if (contextId) {
        const bid = item.browse_id ?? (contextId.startsWith("VL") || contextId.startsWith("RD") ? contextId : `VL${contextId}`);
        const page = item.params ? await api.browseYtmParams(bid, item.params) : await api.browseYtm(bid);
        if (page.tracks.length) { await play(page.tracks); return; }
        const pid = page.playlist_id || bid.replace(/^VL/, "");
        if (pid.startsWith("RD") || pid.startsWith("PL")) {
          const tracks = await api.fetchMixQueue(pid).catch(() => []);
          if (tracks.length) { await play(tracks); return; }
        }
      }
      if (item.video_id) await play([{ id: item.video_id, title: item.title, artist: cleanedArtist, thumbnail_url: item.thumbnail_url, is_explicit: item.is_explicit, is_video: Boolean(item.is_video) }]);
    } catch (e) { showToast(String(e)); }
  };

  const openCollectionMenu = (e: React.MouseEvent, item: ShelfItem, fallbackArtist?: string) => {
    if (!item.browse_id && !item.playlist_id) return;
    e.preventDefault(); e.stopPropagation(); setCtxMenu(null);
    const link = item.playlist_id
      ? `https://music.youtube.com/playlist?list=${encodeURIComponent(item.playlist_id.replace(/^VL/, ""))}`
      : `https://music.youtube.com/browse/${encodeURIComponent(item.browse_id!)}`;
    setCollectionMenu({ x: e.clientX, y: e.clientY, title: item.title, subtitle: item.subtitle,
      coverUrl: item.thumbnail_url, round: isArtistCard(item),
      onOpen: () => openShelfItem(item, fallbackArtist),
      onPlay: () => void playShelfItem(item, fallbackArtist),
      onShuffle: () => void playShelfItem(item, fallbackArtist, true),
      onCopyLink: () => navigator.clipboard.writeText(link).then(() => showToast("Copied link")).catch((e) => showToast(String(e))),
    });
  };

  const openPlaylistContextMenu = (e: React.MouseEvent, p: PlaylistSummary) => {
    e.preventDefault(); e.stopPropagation(); setCtxMenu(null);
    const play = async (shuffle: boolean) => {
      try {
        const tracks = await api.getPlaylistTracks(p.id);
        if (!tracks.length) return;
        const context: PlaybackContextRef = { id: `playlist:${p.id}`, kind: "playlist", title: p.name,
          subtitle: `${tracks.length} songs`, cover: p.cover_url ?? null, playlistId: p.id, trackIds: tracks.map((t) => t.id) };
        if (shuffle) await playShuffled(tracks, context); else await playFromList(tracks, 0, { context });
      } catch (error) { showToast(String(error)); }
    };
    const editable = p.is_editable !== false;
    setCollectionMenu({ x: e.clientX, y: e.clientY, title: p.name, subtitle: `${p.track_count} songs`, coverUrl: p.cover_url,
      onOpen: () => void openLocalPlaylistById(p.id, p), onPlay: () => void play(false), onShuffle: () => void play(true),
      pinned: p.pinned,
      onTogglePin: () => api.setPlaylistPinned(p.id, !p.pinned).then(setPlaylists).catch((error) => showToast(String(error))),
      onEdit: editable ? async () => {
        try {
          await openLocalPlaylistById(p.id, p);
          setPlaylistRenameDraft(p.name); setPlaylistDescDraft(p.description ?? "");
          setPlaylistCoverDraft(p.cover_url ?? ""); setPlaylistFolderDraft(p.folder_id ?? ""); setPlaylistEditOpen(true);
        } catch (error) { showToast(String(error)); }
      } : undefined,
      onDuplicate: () => api.duplicatePlaylist(p.id).then(setPlaylists).catch((error) => showToast(String(error))),
      onDelete: editable ? () => api.deletePlaylist(p.id).then((updated) => {
        setPlaylists(updated); if (activePlaylist?.summary.id === p.id) navigate("library"); showToast("Deleted playlist");
      }).catch((error) => showToast(String(error))) : undefined,
    });
  };

  const addTrackWithUndoToast = async (playlistId: string, playlistName: string, track: Track) => {
    const before = await api.getPlaylistTracks(playlistId).catch(() => []);
    if (before.some((t) => t.id === track.id)) {
      showToast(`Already in ${playlistName}`, "info");
      return;
    }
    const updated = await api.addTrackToPlaylist(playlistId, track);
    setPlaylists(updated);
    const removeIdx = before.length;
    showToast(`Added to ${playlistName}`, {
      label: "Undo",
      onUndo: () => {
        api
          .removePlaylistTrack(playlistId, removeIdx)
          .then((nextTracks) => {
            setActivePlaylist((prev) =>
              prev && prev.summary.id === playlistId ? { ...prev, tracks: nextTracks } : prev
            );
            api
              .bootstrap()
              .then((b) => setPlaylists(b.playlists))
              .catch(() => {});
          })
          .catch(() => {});
      },
    });
  };

  const ytmPlaylistCards = (ytmLibrary?.playlists ?? []).map((item, idx) => (
    <ShelfCard key={`ytm-playlist-${item.browse_id ?? item.playlist_id ?? idx}`} title={item.title}
      subtitle={item.subtitle || "YouTube Music"} coverUrl={item.thumbnail_url}
      onOpen={() => item.browse_id && openBrowse(item.title, item.browse_id, item.params, item.playlist_id, item.thumbnail_url, cleanShelfArtist(item.subtitle))}
      onPlay={() => playShelfItem(item)} onContextMenu={(e) => openCollectionMenu(e, item)} />
  ));
  const regularSpotifySyncs = spotifySyncs.filter(isRegularSpotifyPlaylist);
  const localLibraryPlaylists = playlists.filter((p) => p.source !== "spotify" && !spotifySyncByLocalId.has(p.id));
  const hasLibraryOverview = Boolean(recent.length || ytmPlaylistCards.length || localLibraryPlaylists.length || regularSpotifySyncs.length || followedArtists.length || ytmLibrary?.artists.length);

  return (
    <div className="desktop-shell">
      {proxyPort > 0 && (
        <iframe
          ref={ytWorkerRef}
          src={`http://127.0.0.1:${proxyPort}/yt-worker.html`}
          title="Sonora Stream Worker"
          style={{ display: "none" }}
          onLoad={() => {
            ytWorkerReadyRef.current = true;
            const win = ytWorkerRef.current?.contentWindow;
            if (win && ytWorkerQueueRef.current.length > 0) {
              for (const req of ytWorkerQueueRef.current.splice(0)) {
                win.postMessage(req, "*");
              }
            }
          }}
        />
      )}
      <div className={`metal-shell-arcs${currentSong?.thumbnail_url || activeRadio?.favicon ? " has-glow" : ""}`} aria-hidden="true">
        {(currentSong?.thumbnail_url || activeRadio?.favicon) && (
          <div className="wall-sconce-glow-field">
            <img
              key={currentSong?.thumbnail_url ?? activeRadio?.favicon ?? ""}
              className="wall-sconce-glow-img"
              src={upgradeThumbUrl(currentSong?.thumbnail_url ?? activeRadio?.favicon, 360) ?? (currentSong?.thumbnail_url ?? activeRadio?.favicon ?? "")}
              alt=""
              decoding="async"
            />
          </div>
        )}
        <div className="wall-sconce wall-sconce-primary">
          <div className="wall-sconce-halo" />
          <div className="wall-sconce-disc" />
        </div>
        <div className="wall-sconce wall-sconce-secondary">
          <div className="wall-sconce-halo" />
          <div className="wall-sconce-disc" />
        </div>
      </div>

      {/* Top Desktop Header Strip */}
      <header className="top-strip" data-tauri-drag-region>
        <div className="top-left">
          <button
            type="button"
            className="avatar-btn"
            title={
              profile
                ? `${profile.name} (${profile.handle || "YouTube Music"})`
                : integrations?.ytm_signed_in
                ? "YouTube Music connected"
                : "Sign in or pair phone"
            }
            onClick={() => setAccountOpen((o) => !o)}
          >
            {profile?.avatar_url ? (
              <img className="avatar-photo" src={profile.avatar_url} alt="" />
            ) : (
              <User size={15} />
            )}
            {integrations?.ytm_signed_in && <span className="status-dot-live" />}
          </button>

          <button type="button" className="brand-pill" onClick={() => navigate("home")}>
            <SonoraMark size={18} />
            <span className="brand-word">Sonora</span>
          </button>

          <button
            type="button"
            className="glass-circle-btn"
            title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
            onClick={() => updateCfg({ sidebar_collapsed: !collapsed })}
          >
            {collapsed ? <PanelLeftOpen size={15} /> : <PanelLeftClose size={15} />}
          </button>

          {historyStack.length > 1 && (
            <button
              type="button"
              className="glass-circle-btn"
              title="Back"
              onClick={() => {
                const nextStack = historyStack.slice(0, -1);
                setHistoryStack(nextStack);
                mainScrollRef.current?.scrollTo({ top: 0, behavior: "instant" });
                setTab(nextStack[nextStack.length - 1]);
              }}
            >
              <ChevronLeft size={15} />
            </button>
          )}
        </div>

        <form
          className="top-search-form"
          onClick={() => {
            if (tab !== "search") navigate("search");
          }}
          onSubmit={(e) => {
            e.preventDefault();
            runSearch(searchQuery);
          }}
        >
          <Search size={14} />
          <input
            ref={searchInputRef}
            className="top-search-input"
            placeholder="Search songs, albums, artists"
            value={tab === "search" ? searchQuery : ""}
            spellCheck={false}
            onFocus={() => {
              if (tab !== "search") navigate("search");
            }}
            onChange={(e) => setSearchQuery(e.target.value)}
          />
          <kbd className="keycap">Ctrl K</kbd>
        </form>

        <div className="top-right">
          {sleepRemainingMin !== null && (
            <button
              type="button"
              className="chip active"
              onClick={() => setSleepPopoverOpen((o) => !o)}
            >
              <Moon size={13} />
              <span>{sleepRemainingMin}m</span>
            </button>
          )}

          <button type="button" className={`glass-circle-btn${inspectorOpen && panelKind === "together" ? " active" : ""}${roomView ? " room-active" : ""}`} title="Listen together" aria-label="Listen together" aria-pressed={inspectorOpen && panelKind === "together"} onClick={() => togglePanel("together")}><UsersRound size={14} strokeWidth={1.65} /></button>
          <button
            type="button"
            className={`glass-circle-btn${inspectorOpen && panelKind === "inspector" ? " active" : ""}`}
            title="Queue and player panels"
            aria-label="Queue and player panels"
            aria-pressed={inspectorOpen && panelKind === "inspector"}
            onClick={() => togglePanel("inspector")}
          >
            <ListMusic size={14} strokeWidth={1.65} />
          </button>

          {config?.window_controls === "MacOsTrafficLights" ? (
            <div className="mac-dots">
              <button
                type="button"
                className="mac-dot zoom"
                title="Maximize"
                onClick={(e) => { e.currentTarget.blur(); void appWindow.toggleMaximize(); }}
              >
                +
              </button>
              <button
                type="button"
                className="mac-dot min"
                title="Minimize"
                onClick={(e) => { e.currentTarget.blur(); void appWindow.minimize(); }}
              >
                −
              </button>
              <button
                type="button"
                className="mac-dot close"
                title="Close"
                onClick={(e) => { e.currentTarget.blur(); void appWindow.close(); }}
              >
                ×
              </button>
            </div>
          ) : (
            <div className="win-buttons">
              <button type="button" className="win-btn" title="Minimize" onClick={(e) => { e.currentTarget.blur(); void appWindow.minimize(); }}>
                <Minus size={14} />
              </button>
              <button
                type="button"
                className="win-btn"
                title="Maximize"
                onClick={(e) => { e.currentTarget.blur(); void appWindow.toggleMaximize(); }}
              >
                <Square size={12} />
              </button>
              <button
                type="button"
                className="win-btn close"
                title="Close"
                onClick={(e) => { e.currentTarget.blur(); void appWindow.close(); }}
              >
                <X size={14} />
              </button>
            </div>
          )}
        </div>
      </header>

      {/* Main Workspace */}
      <div className="workspace-body">
        <aside className={`sidebar-rail${collapsed ? " collapsed" : ""}`}>
          <div className="sidebar-static-groups">
            <div className="nav-group">
              {primaryNavItems.map((item) => (
                <button
                  key={item.key}
                  type="button"
                  className={`nav-row${item.active ? " active" : ""}`}
                  title={item.label}
                  onClick={() => onNavClick(item.key)}
                >
                  <span className="nav-icon-box">{item.icon}</span>
                  {!collapsed && <span className="nav-label">{item.label}</span>}
                </button>
              ))}
            </div>

            <div className="nav-group">
              {!collapsed && <div className="nav-group-title">Library</div>}
              {libraryNavItems.map((item) => (
                <button
                  key={item.key}
                  type="button"
                  className={`nav-row${item.active ? " active" : ""}`}
                  title={item.label}
                  onClick={() => onNavClick(item.key)}
                >
                  <span className="nav-icon-box">{item.icon}</span>
                  {!collapsed && <span className="nav-label">{item.label}</span>}
                </button>
              ))}
            </div>
          </div>

          <div className="sidebar-playlists-section">
            {!collapsed && (
              <div className="sidebar-playlists-head">
                <span className="sidebar-playlists-head-title">Playlists</span>
                <button
                  type="button"
                  className="sidebar-playlists-add"
                  title="New playlist"
                  aria-label="New playlist"
                  onClick={async () => {
                    const name = `Playlist ${playlists.length + 1}`;
                    setPlaylists(await api.createPlaylist(name));
                  }}
                >
                  <Plus size={13} />
                </button>
              </div>
            )}
            <div className="sidebar-playlists-scroll">
              {sidebarPlaylists.map((p) => {
                const isActive = tab === "playlist" && activePlaylist?.summary.id === p.id;
                const isPlayingSource = effectiveContextId === `playlist:${p.id}`;
                const spCover = spotifySyncByLocalId.get(p.id)?.cover_url;
                return (
                  <button
                    key={p.id}
                    type="button"
                    className={`sidebar-pl-row${isActive ? " active" : ""}${isPlayingSource ? " is-playing-source" : ""}`}
                    title={`${p.name} · ${p.track_count} songs`}
                    onClick={() => openLocalPlaylistById(p.id, p)}
                  >
                    <CoverArt
                      src={p.cover_url || spCover}
                      collageUrls={p.collage_urls}
                      className="sidebar-pl-thumb"
                      sizePx={120}
                    />
                    {!collapsed && <span className="sidebar-pl-name">{p.name}</span>}
                    {!collapsed && isPlayingSource && (
                      <WaveformBars playing={effectivePlaying} size="sm" />
                    )}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="sidebar-footer">
            <button
              type="button"
              className={`nav-row${tab === "settings" ? " active" : ""}`}
              title="Settings"
              onClick={() => onNavClick("settings")}
            >
              <span className="nav-icon-box">
                <Settings size={15} strokeWidth={1.7} />
              </span>
              {!collapsed && <span className="nav-label">Settings</span>}
            </button>
          </div>
        </aside>

        <main className="main-scroll" ref={mainScrollRef}>
          <div className="main-container page-transition" key={`${tab}:${tab === "playlist" ? activePlaylist?.summary.id : tab === "browse" ? browseDetail?.browseId || browseDetail?.title : tab === "artist" ? artistView?.browseId || artistView?.name : ""}`}>
            {tab === "home" && (
              <div className="view-enter">
                <div className="home-metal-hero">
                  <div className="home-metal-rule" />
                  <div className="home-metal-eyebrow">
                    {(() => {
                      const h = new Date().getHours();
                      return h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
                    })()}
                  </div>
                  <h1 className="home-metal-title">
                    {profile ? profile.name.split(" ")[0] : "Sonora"}
                  </h1>
                  <div className="home-metal-actions">
                    <button
                      type="button"
                      className="metal-cta-pill"
                      onClick={() => {
                        if (currentSong) {
                          if (!effectivePlaying) togglePlay();
                        } else if (recent.length > 0) {
                          playFromList(recent.map((r) => r.track), 0);
                        } else if (dailyMixes[0]?.tracks.length) {
                          playFromList(dailyMixes[0].tracks, 0);
                        } else if (likedTracks.length > 0) {
                          playFromList(likedTracks, 0);
                        }
                      }}
                    >
                      <TransportPlayGlyph size={15} />
                      <span>Continue listening</span>
                    </button>
                    <button
                      type="button"
                      className="metal-circle-action"
                      title="Shuffle library"
                      aria-label="Shuffle library"
                      onClick={() => {
                        const pool =
                          recent.length > 0
                            ? recent.map((r) => r.track)
                            : dailyMixes[0]?.tracks ?? likedTracks;
                        if (pool.length > 0) playShuffled(pool);
                      }}
                    >
                      <Shuffle size={15} />
                    </button>
                    {listeningStreak.days > 0 && (
                      <button
                        type="button"
                        className={`metal-streak-pill${listeningStreak.playedToday ? " is-lit" : ""}`}
                        title="Open listening stats & Wrapped"
                        onClick={() => onNavClick("replay")}
                      >
                        <Flame size={14} className="metal-streak-icon" />
                        <span>
                          {listeningStreak.days} {listeningStreak.days === 1 ? "day" : "days"} streak
                        </span>
                        {listeningStreak.todayPlays > 0 && (
                          <span className="metal-streak-meta">
                            · {listeningStreak.todayPlays} today
                          </span>
                        )}
                      </button>
                    )}
                  </div>
                </div>

                <div className="home-filter-strip">
                  <RubberSegment<"all" | "recents" | "liked" | "playlists">
                    size="sm"
                    equalSlots={false}
                    aria-label="Home filter"
                    value={homeChip}
                    onChange={async (id) => {
                      setHomeChip(id);
                      if (id === "liked") setLikedTracks(await api.listLiked());
                    }}
                    items={[
                      { value: "all", label: "For you" },
                      { value: "playlists", label: "Playlists" },
                      { value: "liked", label: "Liked songs" },
                    ]}
                  />
                </div>

                {homeChip === "all" && recent.length === 0 && (spotifyMixes.length > 0 || dailyMixes.length > 0) && (() => {
                  const featured: Array<{
                    key: string;
                    kicker: string;
                    title: string;
                    subtitle: string;
                    cover: string | null;
                    onOpen: () => void;
                    onPlay: () => void;
                  }> = [];
                  if (spotifyMixes[0]) {
                    const sm = spotifyMixes[0];
                    featured.push({
                      key: `feat-sp-${sm.id}`,
                      kicker: "Spotify mix",
                      title: sm.title,
                      subtitle: sm.description || "Personalized mix",
                      cover: sm.cover_url ?? null,
                      onOpen: () => openSpotifyMixOrPlaylist(sm),
                      onPlay: () => openSpotifyMixOrPlaylist(sm),
                    });
                  }
                  const dm = dailyMixes[0];
                  if (dm) {
                    const dmCover =
                      dm.tracks.find((t) => Boolean(t.thumbnail_url))?.thumbnail_url ?? null;
                    featured.push({
                      key: `feat-dm-${dm.id}`,
                      kicker: "Daily rotation",
                      title: dm.title,
                      subtitle: dm.subtitle,
                      cover: dmCover,
                      onOpen: () => {
                        setActivePlaylist({
                          summary: {
                            id: dm.id,
                            name: dm.title,
                            position: 0,
                            track_count: dm.tracks.length,
                            cover_url: dmCover,
                            collage_urls: [],
                            source: "sonora-mix",
                            is_editable: false,
                          },
                          tracks: dm.tracks,
                        });
                        setPlaylistRenameDraft(null);
                        navigate("playlist");
                      },
                      onPlay: () => playFromList(dm.tracks, 0),
                    });
                  } else if (tasteTracks[0]) {
                    const tt = tasteTracks[0];
                    featured.push({
                      key: `feat-taste-${tt.id}`,
                      kicker: "Top pick for you",
                      title: tt.title,
                      subtitle: tt.artist,
                      cover: tt.thumbnail_url ?? null,
                      onOpen: () => playFromList(tasteTracks, 0),
                      onPlay: () => playFromList(tasteTracks, 0),
                    });
                  }
                  if (featured.length === 0) return null;
                  return (
                    <div className="editorial-picks-grid">
                      {featured.slice(0, 2).map((card) => (
                        <div
                          key={card.key}
                          role="button"
                          tabIndex={0}
                          className="editorial-pick-card"
                          onClick={card.onOpen}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") {
                              e.preventDefault();
                              card.onOpen();
                            }
                          }}
                        >
                          {card.cover && (
                            <img src={card.cover} alt="" className="editorial-pick-blur" />
                          )}
                          <CoverArt
                            src={card.cover}
                            title={card.title}
                            className="editorial-pick-cover"
                            sizePx={240}
                          />
                          <div className="editorial-pick-meta">
                            <div className="editorial-pick-kicker">{card.kicker}</div>
                            <div className="editorial-pick-title">{card.title}</div>
                            <div className="editorial-pick-sub">{card.subtitle}</div>
                          </div>
                          <button
                            type="button"
                            className="editorial-pick-play"
                            aria-label={`Play ${card.title}`}
                            onClick={(e) => {
                              e.stopPropagation();
                              card.onPlay();
                            }}
                          >
                            <TransportPlayGlyph size={16} />
                          </button>
                        </div>
                      ))}
                    </div>
                  );
                })()}

                {(homeChip === "all" || homeChip === "recents") && speedDialItems.length > 0 && (() => {
                  const perPage = 10;
                  const pageCount = Math.max(1, Math.min(3, Math.ceil(speedDialItems.length / perPage)));
                  const clampedPage = Math.min(speedDialPage, pageCount - 1);
                  return (
                    <section className="section-block">
                      <div className="metal-section-head">
                        <h2 className="section-heading">Speed dial</h2>
                        <span className="metal-section-rule" />
                        {pageCount > 1 && (
                          <div className="shelf-navigation">
                            <button className="shelf-nav-btn" type="button" aria-label="Previous speed dial page" disabled={clampedPage === 0} onClick={() => { const el = speedDialPagerRef.current; if (el) el.scrollTo({ left: (clampedPage - 1) * (el.clientWidth + 20), behavior: "smooth" }); }}><ChevronLeft size={17} /></button>
                            <div className="speed-dial-dots" role="tablist" aria-label="Speed dial pages">
                            {Array.from({ length: pageCount }, (_, pi) => (
                              <button
                                key={pi}
                                type="button"
                                role="tab"
                                aria-selected={clampedPage === pi}
                                aria-label={`Speed dial page ${pi + 1}`}
                                className={`speed-dial-dot${clampedPage === pi ? " is-active" : ""}`}
                                onClick={() => { const el = speedDialPagerRef.current; if (el) el.scrollTo({ left: pi * (el.clientWidth + 20), behavior: "smooth" }); }}
                              />
                            ))}
                            </div>
                            <button className="shelf-nav-btn" type="button" aria-label="Next speed dial page" disabled={clampedPage === pageCount - 1} onClick={() => { const el = speedDialPagerRef.current; if (el) el.scrollTo({ left: (clampedPage + 1) * (el.clientWidth + 20), behavior: "smooth" }); }}><ChevronRight size={17} /></button>
                          </div>
                        )}
                      </div>
                      <div className="speed-dial-pager" ref={speedDialPagerRef}
                        onScroll={(e) => setSpeedDialPage(Math.round(e.currentTarget.scrollLeft / (e.currentTarget.clientWidth + 20)))}
                        onWheel={(e) => { if (e.shiftKey && !e.deltaX) e.currentTarget.scrollLeft += e.deltaY; }}
                        onPointerDown={(e) => {
                          if (e.pointerType !== "mouse" || e.button !== 0) return;
                          speedDialSuppressClick.current = false;
                          speedDialDragRef.current = { x: e.clientX, left: e.currentTarget.scrollLeft, dragged: false };
                        }}
                        onPointerMove={(e) => {
                          const drag = speedDialDragRef.current;
                          if (!drag || !e.buttons) return;
                          const delta = e.clientX - drag.x;
                          if (Math.abs(delta) < 7 && !drag.dragged) return;
                          drag.dragged = true;
                          e.currentTarget.setPointerCapture(e.pointerId);
                          e.currentTarget.classList.add("is-dragging");
                          e.currentTarget.scrollLeft = drag.left - delta;
                        }}
                        onPointerUp={(e) => {
                          const drag = speedDialDragRef.current;
                          speedDialDragRef.current = null;
                          const el = e.currentTarget;
                          el.classList.remove("is-dragging");
                          if (drag?.dragged) {
                            speedDialSuppressClick.current = true;
                            el.scrollTo({ left: Math.round(el.scrollLeft / (el.clientWidth + 20)) * (el.clientWidth + 20), behavior: "smooth" });
                          }
                        }}
                        onPointerCancel={(e) => { speedDialDragRef.current = null; e.currentTarget.classList.remove("is-dragging"); }}
                        onDragStart={(e) => e.preventDefault()}
                        onClickCapture={(e) => { if (speedDialSuppressClick.current) { e.stopPropagation(); e.preventDefault(); speedDialSuppressClick.current = false; } }}>
                        {Array.from({ length: pageCount }, (_, pi) => (
                          <div className="speed-dial-page" key={pi}><div className="speed-dial-grid">
                        {speedDialItems.slice(pi * perPage, (pi + 1) * perPage).map((item) => {
                          if (item.kind === "artist") {
                            const isSel = selectedDialKey === item.key;
                            const isArtistPlaying =
                              effectiveContextId === `artist:${item.browseId}` ||
                              Boolean(
                                currentSong &&
                                  currentSong.artist
                                    .toLowerCase()
                                    .includes(item.title.toLowerCase())
                              );
                            return (
                              <div
                                key={item.key}
                                role="button"
                                tabIndex={0}
                                className={`speed-dial-tile is-artist${isSel ? " is-selected" : ""}${isArtistPlaying ? " is-playing" : ""}`}
                                onClick={() => {
                                  setSelectedDialKey(item.key);
                                  openArtist(item.title, item.browseId);
                                }}
                                onKeyDown={(e) => {
                                  if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
                                    e.preventDefault();
                                    openArtist(item.title, item.browseId);
                                  }
                                }}
                              >
                                <div className="speed-dial-artist-orb">
                                  <CoverArt
                                    src={item.cover}
                                    title={item.title}
                                    className="speed-dial-artist-img"
                                    round
                                    artistFallback
                                    sizePx={420}
                                  />
                                  <button type="button" className={`speed-dial-play${isArtistPlaying ? " is-visible" : ""}`} aria-label={`${isArtistPlaying && effectivePlaying ? "Pause" : "Play"} ${item.title}`} onClick={(e) => { e.stopPropagation(); if (isArtistPlaying) togglePlay(); else void playShelfItem({title:item.title, thumbnail_url:item.cover, browse_id:item.browseId, subtitle:"Artist", is_explicit:false, is_artist:true}); }}>{isArtistPlaying && effectivePlaying ? <TransportPauseGlyph size={17} /> : <TransportPlayGlyph size={17} />}</button>
                                  {isArtistPlaying && (
                                    <span className="speed-dial-artist-wave">
                                      <WaveformBars playing={effectivePlaying} size="sm" />
                                    </span>
                                  )}
                                </div>
                                <div className="speed-dial-artist-name">{item.title}</div>
                              </div>
                            );
                          }

                          if (item.kind === "collection") {
                            const ctx = item.ctx;
                            const mixIndex = dailyMixes.findIndex(mix => ctx.id === `mix:${mix.id}` || ctx.playlistId === mix.id);
                            const liveMix = dailyMixes[mixIndex];
                            const mixCovers = liveMix ? Array.from(new Set(liveMix.tracks.map(track => track.thumbnail_url).filter((url): url is string => Boolean(url)))).slice(0,4) : [];
                            const isCtxActive = effectiveContextId === ctx.id;
                            const isCtxPlaying = isCtxActive && effectivePlaying;
                            const isSel = !isCtxActive && selectedDialKey === item.key;
                            const openCtx = (autoPlay: boolean) => {
                              if (ctx.kind === "playlist" && ctx.playlistId) {
                                if (autoPlay && !playlists.some(playlist => playlist.id === ctx.playlistId)) {
                                  void resolveGeneratedMix(ctx.playlistId).then(mix => {
                                    if (mix?.tracks.length) playFromList(mix.tracks, 0, {context:{...ctx, id:`mix:${mix.id}`, kind:"mix", trackIds:mix.tracks.map(track=>track.id)}});
                                    else showToast("This mix is no longer available");
                                  }).catch(error => showToast(String(error)));
                                } else if (autoPlay) {
                                  api.getPlaylistTracks(ctx.playlistId).then((ts) => {
                                    if (ts.length > 0) {
                                      playFromList(ts, 0, {
                                        context: { ...ctx, trackIds: ts.map((tr) => tr.id) },
                                      });
                                    }
                                  });
                                } else {
                                  void openLocalPlaylistById(ctx.playlistId, {
                                    name: ctx.title,
                                    cover_url: ctx.cover,
                                  });
                                }
                              } else if (ctx.kind === "album" && ctx.browseId) {
                                if (autoPlay) api.browseYtm(ctx.browseId).then((p) => { if (p.tracks.length) playFromList(p.tracks, 0, { context: { ...ctx, trackIds: p.tracks.map((t) => t.id) } }); }).catch((error) => showToast(String(error)));
                                else void openBrowse(ctx.title, ctx.browseId, null, null, ctx.cover, ctx.subtitle);
                              } else if (ctx.kind === "radio" && ctx.stationUrl) {
                                void playRadioStation({
                                  id: ctx.id,
                                  name: ctx.title,
                                  country: ctx.subtitle,
                                  tags: "",
                                  stream_url: ctx.stationUrl,
                                  favicon: ctx.cover,
                                  bitrate: 128,
                                });
                              } else if (ctx.kind === "mix") {
                                void resolveGeneratedMix(ctx.id.slice(4)).then((mix) => {
                                  if (!mix) { showToast("This mix is no longer available"); return; }
                                  if (autoPlay && mix.tracks.length) playFromList(mix.tracks, 0, {context:{...ctx, trackIds:mix.tracks.map(track=>track.id)}});
                                  else openDailyMix(mix);
                                }).catch(error => showToast(String(error)));
                              }
                            };
                            return (
                              <div
                                key={item.key}
                                role="button"
                                tabIndex={0}
                                aria-selected={isSel || isCtxActive}
                                className={`speed-dial-tile${isCtxActive ? " is-playing" : ""}${isSel ? " is-selected" : ""}`}
                                onClick={() => {
                                  setSelectedDialKey(item.key);
                                  openCtx(ctx.kind === "radio");
                                }}
                                onKeyDown={(e) => {
                                  if (e.key === "Enter") {
                                    e.preventDefault();
                                    openCtx(ctx.kind === "radio");
                                  }
                                }}
                              >
                                {liveMix ? <EditorialMixArtwork title={liveMix.title} coverUrl={mixCovers[0]} collageUrls={mixCovers} paletteIndex={mixIndex} className="speed-dial-cover"/> : <CoverArt
                                  src={ctx.cover}
                                  title={ctx.title}
                                  className="speed-dial-cover"
                                  sizePx={360}
                                />}
                                <div className="speed-dial-scrim" />
                                {!isCtxActive && (ctx.kind === "mix" || Boolean(ctx.browseId?.startsWith("RD")) || /\bmix\b/i.test(ctx.title) || Boolean(liveMix)) && (
                                  <span className="shelf-art-badge">MIX</span>
                                )}
                                {!isCtxActive && ctx.kind === "radio" && (
                                  <span className="shelf-art-badge is-live">
                                    <span className="shelf-live-dot" aria-hidden="true" />
                                    <span>LIVE</span>
                                  </span>
                                )}
                                {isCtxActive && (
                                  <span className="speed-dial-live-pill">
                                    <WaveformBars playing={isCtxPlaying} size="sm" />
                                  </span>
                                )}
                                <button
                                  type="button"
                                  className={`speed-dial-play${isCtxActive ? " is-visible" : ""}`}
                                  aria-label={isCtxPlaying ? `Pause ${ctx.title}` : `Play ${ctx.title}`}
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    setSelectedDialKey(item.key);
                                    if (isCtxActive) togglePlay();
                                    else openCtx(true);
                                  }}
                                >
                                  {isCtxPlaying ? (
                                    <TransportPauseGlyph size={16} />
                                  ) : (
                                    <TransportPlayGlyph size={16} />
                                  )}
                                </button>
                                <div className="speed-dial-caption">
                                  <div className="speed-dial-title">{liveMix?.title ?? ctx.title}</div>
                                  <div className="speed-dial-sub">{liveMix ? `${liveMix.tracks.length} songs` : ctx.subtitle}</div>
                                </div>
                              </div>
                            );
                          }

                          const t = item.track;
                          const isCurrent = currentSong?.id === t.id;
                          const isNowPlaying = isCurrent && effectivePlaying;
                          const isSel = !isCurrent && selectedDialKey === item.key;
                          return (
                            <div
                              key={item.key}
                              role="button"
                              tabIndex={0}
                              aria-selected={isSel || isCurrent}
                              className={`speed-dial-tile${isCurrent ? " is-playing" : ""}${isSel ? " is-selected" : ""}`}
                              onClick={() => { setSelectedDialKey(item.key); void openTrackAlbum(t); }}
                              onContextMenu={(e) => {
                                e.preventDefault();
                                setSelectedDialKey(item.key);
                                openTrackMenu(e, t);
                              }}
                              onKeyDown={(e) => {
                                if (e.key === "Enter") {
                                  e.preventDefault();
                                  void openTrackAlbum(t);
                                }
                              }}
                            >
                              <CoverArt
                                src={t.thumbnail_url}
                                videoId={t.id}
                                fallbackArtist={t.artist}
                                title={t.title}
                                className="speed-dial-cover"
                                sizePx={360}
                              />
                              <div className="speed-dial-scrim" />
                              {isCurrent && (
                                <span className="speed-dial-live-pill">
                                  <WaveformBars playing={isNowPlaying} size="sm" />
                                </span>
                              )}
                              <button
                                type="button"
                                className={`speed-dial-play${isCurrent ? " is-visible" : ""}`}
                                aria-label={isNowPlaying ? `Pause ${t.title}` : `Play ${t.title}`}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  setSelectedDialKey(item.key);
                                  if (isCurrent) togglePlay();
                                  else playFromList(item.list, item.index, { context: null });
                                }}
                              >
                                {isNowPlaying ? (
                                  <TransportPauseGlyph size={16} />
                                ) : (
                                  <TransportPlayGlyph size={16} />
                                )}
                              </button>
                              <div className="speed-dial-caption">
                                <div className="speed-dial-title">{t.title}</div>
                                <div className="speed-dial-sub">{t.artist}</div>
                              </div>
                            </div>
                          );
                        })}
                          </div></div>
                        ))}
                      </div>
                    </section>
                  );
                })()}

                {homeChip === "all" && spotifyMixes.length > 0 && (
                  <ShelfSection title="Made for you on Spotify" layout="carousel">
                    {sortMixItemsByNumber(spotifyMixes).slice(0, 14).map((mix) => {
                      const existing = spotifySyncs.find(
                        (s) => s.id === mix.id || s.source_url.includes(mix.id)
                      );
                      const isMixActive =
                        Boolean(existing) &&
                        effectiveContextId === `playlist:${existing!.local_playlist_id}`;
                      return (
                        <ShelfCard
                          key={mix.id}
                          title={mix.title}
                          subtitle={mix.description || "Spotify Mix"}
                          coverUrl={mix.cover_url}
                          active={isMixActive}
                          playing={effectivePlaying}
                          sizePx={544}
                          onOpen={() => openSpotifyMixOrPlaylist(mix)}
                          onContextMenu={(e) => {
                            const link = spotifySyncs.find((s) => s.id === mix.id || s.source_url.includes(mix.id));
                            const p = playlists.find((p) => p.id === link?.local_playlist_id);
                            if (p) openPlaylistContextMenu(e, p);
                            else {
                              e.preventDefault(); e.stopPropagation();
                              setCollectionMenu({ x: e.clientX, y: e.clientY, title: mix.title, coverUrl: mix.cover_url,
                                onOpen: () => void openSpotifyMixOrPlaylist(mix),
                                onCopyLink: () => void navigator.clipboard.writeText(`https://open.spotify.com/playlist/${mix.id}`).then(() => showToast("Copied link")),
                              });
                            }
                          }}
                          onTogglePlay={togglePlay}
                        />
                      );
                    })}
                  </ShelfSection>
                )}

                {homeChip === "all" &&
                  ytmMixesPage &&
                  ytmMixesPage.sections.some((s) => s.items.length > 0) && (
                    <ShelfSection title="Mixed for you on YouTube Music" layout="carousel">
                      {sortMixItemsByNumber(ytmMixesPage.sections.flatMap((s) => s.items))
                        .slice(0, 14)
                        .map((item, j) => (
                          <ShelfCard
                            key={`ytm-mix-${item.playlist_id ?? item.browse_id ?? j}`}
                            title={item.title}
                          onContextMenu={(e) => openCollectionMenu(e, item)}
                            subtitle={item.subtitle}
                            coverUrl={item.thumbnail_url}
                            videoId={item.video_id}
                            fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                            sizePx={480}
                            onOpen={() => openShelfItem(item)}
                            onPlay={() => playShelfItem(item)}
                          />
                        ))}
                    </ShelfSection>
                  )}

                {homeChip === "all" && dailyMixes.length > 0 && (() => {
                  const usedCovers = new Set<string>();
                  return (
                    <ShelfSection title="Daily mixes for you" layout="carousel">
                      {dailyMixes.map((mix, mIdx) => {
                        const uniqueTrack =
                          mix.tracks.find((t) => t.thumbnail_url && !usedCovers.has(t.thumbnail_url)) ??
                          mix.tracks[mIdx % Math.max(1, mix.tracks.length)];
                        const cover = uniqueTrack?.thumbnail_url ?? null;
                        if (cover) usedCovers.add(cover);
                        return (
                          <ShelfCard
                            key={mix.id}
                            title={mix.title}
                            onContextMenu={(e) => {
                              e.preventDefault(); e.stopPropagation();
                              const context: PlaybackContextRef = { id: `mix:${mix.id}`, kind: "mix", title: mix.title, subtitle: mix.subtitle, cover, trackIds: mix.tracks.map((t) => t.id) };
                              setCollectionMenu({ x: e.clientX, y: e.clientY, title: mix.title, subtitle: mix.subtitle, coverUrl: cover,
                                onOpen: () => openDailyMix(mix),
                                onPlay: () => void playFromList(mix.tracks, 0, { context }), onShuffle: () => void playShuffled(mix.tracks, context) });
                            }}
                            subtitle={mix.subtitle}
                            coverUrl={cover}
                            active={effectiveContextId === `mix:${mix.id}`}
                            playing={effectivePlaying}
                            collageUrls={Array.from(new Set(mix.tracks.map((t) => t.thumbnail_url).filter((v): v is string => Boolean(v)))).slice(0, 4)}
                            editorialMix={{
                              badge: mix.id.includes("repeat") ? "Heavy Rotation" : "Sonora Mix",
                              paletteIndex: mIdx,
                            }}
                            fallbackArtist={mix.tracks[0]?.artist}
                            sizePx={480}
                            onOpen={() => openDailyMix(mix)}
                            onPlay={() =>
                              playFromList(mix.tracks, 0, {
                                context: {
                                  id: `mix:${mix.id}`,
                                  kind: "mix",
                                  title: mix.title,
                                  subtitle: mix.subtitle,
                                  cover,
                                  trackIds: mix.tracks.map((t) => t.id),
                                },
                              })
                            }
                            onTogglePlay={togglePlay}
                          />
                        );
                      })}
                    </ShelfSection>
                  );
                })()}

                {homeChip === "liked" && (
                  <section className="section-block">
                    <h2 className="section-heading">Liked songs</h2>
                    {likedHeader}
                    <div className="track-list">
                      {sortedLiked.map((t, idx) => (
                        <TrackRow
                          key={t.id}
                          index={idx}
                          track={t}
                          active={currentSong?.id === t.id}
                          liked={likedIds.has(t.id)}
                          downloaded={downloadedIds.has(t.id)}
                          downloading={downloadingIds.has(t.id)}
                          compact={compactRows}
                          showAlbum
                          onPlay={() => playFromList(sortedLiked, idx)}
                          onToggleLike={() => handleToggleLike(t)}
                          onOpenArtist={openArtist}
                          onOpenAlbum={openBrowse}
                          onDownload={() => handleDownload(t)}
                          onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                          onContextMenu={openTrackMenu}
                        />
                      ))}
                    </div>
                  </section>
                )}

                {homeChip === "playlists" && (playlists.length || ytmPlaylistCards.length ? (
                  <section className="section-block">
                    <h2 className="section-heading">Your playlists</h2>
                    <div className="shelf-grid">
                      {ytmPlaylistCards}
                      {playlists.map((p) => {
                        const spMeta = spotifySyncByLocalId.get(p.id);
                        return (
                          <ShelfCard
                            key={p.id}
                            title={p.name}
                            subtitle={[p.folder_name || spMeta?.folder_name, `${p.track_count} songs`].filter(Boolean).join(" · ")}
                            coverUrl={p.cover_url || spMeta?.cover_url}
                            collageUrls={p.collage_urls}
                            active={effectiveContextId === `playlist:${p.id}`}
                            playing={effectivePlaying}
                            sizePx={480}
                            onOpen={() => openLocalPlaylistById(p.id, p)}
                            onContextMenu={(e) => openPlaylistContextMenu(e, p)}
                            onPlay={() =>
                              api.getPlaylistTracks(p.id).then((ts) => {
                                if (ts.length > 0) {
                                  playFromList(ts, 0, {
                                    context: {
                                      id: `playlist:${p.id}`,
                                      kind: "playlist",
                                      title: p.name,
                                      subtitle: `${ts.length} songs`,
                                      cover: p.cover_url || spMeta?.cover_url || ts[0]?.thumbnail_url || null,
                                      playlistId: p.id,
                                      trackIds: ts.map((t) => t.id),
                                    },
                                  });
                                }
                              })
                            }
                            onTogglePlay={togglePlay}
                          />
                        );
                      })}
                    </div>
                  </section>
                ) : <EmptyState icon={<ListMusic size={30}/>} title="No playlists yet" description="Save or create a playlist from your library."/>)}

                {homeChip === "all" && tasteTracks.length > 0 && (
                  <section className="section-block">
                    <div className="metal-section-head">
                      <h2 className="section-heading">Picked for your taste</h2>
                      <span className="metal-section-rule" />
                    </div>
                    <div className="quick-grid">
                      {tasteTracks.slice(0, 9).map((t, idx) => (
                        <TrackRow
                          key={`taste-${t.id}`}
                          track={t}
                          active={currentSong?.id === t.id}
                          liked={likedIds.has(t.id)}
                          downloaded={downloadedIds.has(t.id)}
                          downloading={downloadingIds.has(t.id)}
                          compact={compactRows}
                          onPlay={() => playFromList(tasteTracks, idx)}
                          onToggleLike={() => handleToggleLike(t)}
                          onOpenArtist={openArtist}
                          onOpenAlbum={openBrowse}
                          onDownload={() => handleDownload(t)}
                          onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                          onContextMenu={openTrackMenu}
                        />
                      ))}
                    </div>
                  </section>
                )}

                {homeChip === "all" &&
                  homePage?.sections.map((sec, i) => (
                    <ShelfSection
                      key={`${sec.title}-${i}`}
                      title={sec.title || "For you"}
                      layout="carousel"
                    >
                      {(/mixed for you|daily mix|song mix/i.test(sec.title || "")
                        ? sortMixItemsByNumber(sec.items)
                        : sec.items
                      ).map((item, j) => {
                        const artistCard = isArtistCard(item);
                        const secTitle = sec.title || "";
                        const isLiveCard =
                          /listen together|live/i.test(secTitle) ||
                          /\bwatching\b/i.test(item.subtitle || "") ||
                          /\bstation\b/i.test(item.title || "");
                        const isMixCard =
                          /song mix|mixed for you|daily mix/i.test(secTitle) ||
                          /^my (super)?mix\b/i.test(item.title || "");
                        const artBadge = isLiveCard
                          ? { label: "LIVE", live: true }
                          : isMixCard
                          ? { label: "MIX" }
                          : undefined;
                        return (
                          <ShelfCard
                            key={`${item.title}-${j}`}
                            title={item.title}
                          onContextMenu={(e) => openCollectionMenu(e, item)}
                            subtitle={item.subtitle}
                            coverUrl={item.thumbnail_url}
                            videoId={item.video_id}
                            fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                            round={artistCard}
                            artistFallback={artistCard}
                            artBadge={artBadge}
                            sizePx={480}
                            onOpen={() => openShelfItem(item)}
                            onPlay={() => playShelfItem(item)}
                          />
                        );
                      })}
                    </ShelfSection>
                  ))}
              </div>
            )}

            {tab === "explore" && (
              <div className="view-enter">
                <PageHeader title="Explore" tabs={exploreNavigation} actions={<>
                    <button
                      type="button"
                      className="pill-btn"
                      onClick={() => openBrowse("Mixed for you", "FEmusic_mixed_for_you")}
                    >
                      Mixed for you
                    </button>
                    <GlideSelect
                      align="right"
                      value={chartsCountry}
                      options={[...regionOptions.map(region => ({...region,label: `Charts: ${region.label}`})), {value:"ZZ",label:"Charts: Global"}]}
                      onChange={async (cc) => {
                        setChartsCountry(cc);
                        try {
                          const charts = await api.fetchYtmCharts(cc);
                          setBrowseDetail({
                            title: `Charts (${cc === "ZZ" ? "Global" : cc})`,
                            browseId: "FEmusic_charts",
                            page: charts,
                          });
                          navigate("browse");
                        } catch (e) {
                          showToast(String(e));
                        }
                      }}
                    />
                </>}/>

                {explorePage?.moods && explorePage.moods.length > 0 && (
                  <section className="section-block">
                    <h2 className="section-heading">Moods and genres</h2>
                    <div className="mood-pill-grid">
                      {explorePage.moods.slice(0, 18).map((m, mi) => {
                        const stripeHex = m.color_stripe
                          ? `#${(m.color_stripe & 0x00ffffff).toString(16).padStart(6, "0")}`
                          : "rgba(255,255,255,0.45)";
                        return (
                          <button
                            key={`${m.label}-${mi}`}
                            type="button"
                            className="mood-pill"
                            onClick={() => openBrowse(m.label, m.browse_id, m.params)}
                          >
                            <span className="mood-pill-bar" style={{ background: stripeHex }} />
                            <span className="track-title">{m.label}</span>
                          </button>
                        );
                      })}
                    </div>
                  </section>
                )}

                {explorePage?.sections.map((sec, i) => (
                  <ShelfSection
                    key={`${sec.title}-${i}`}
                    title={sec.title || "Charts"}
                    layout="carousel"
                  >
                    {sec.items.map((item, j) => {
                      const artistCard = isArtistCard(item);
                      return (
                        <ShelfCard
                          key={`${item.title}-${j}`}
                          title={item.title}
                          onContextMenu={(e) => openCollectionMenu(e, item)}
                          subtitle={item.subtitle}
                          coverUrl={item.thumbnail_url}
                          videoId={item.video_id}
                          fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                          round={artistCard}
                          artistFallback={artistCard}
                          sizePx={480}
                          onOpen={() => openShelfItem(item)}
                          onPlay={() => playShelfItem(item)}
                        />
                      );
                    })}
                  </ShelfSection>
                ))}
              </div>
            )}

            {(tab === "radio" || tab === "podcasts" || tab === "audiobooks") && (
              <div className="view-enter">
                <PageHeader title={tab === "radio" ? "Live radio" : tab === "podcasts" ? "Podcasts" : "Audiobooks"} tabs={audioNavigation}/>
                {tab === "radio" && (
                  <RadioView
                    stations={radioStations}
                    countryCode={config?.country_code}
                    loading={radioLoading}
                    activeStationUrl={activeRadio?.stream_url ?? null}
                    onSearch={(q) => {
                      setRadioLoading(true);
                      api.fetchRadioStations(q || null).then(setRadioStations).catch(error => showToast(String(error))).finally(() => setRadioLoading(false));
                    }}
                    onPlayStation={playRadioStation}
                  />
                )}
                {tab === "podcasts" && (
                  <PodcastsView onPlayList={playFromList} onNotify={showToast} />
                )}
                {tab === "audiobooks" && (
                  <AudiobooksView onPlayList={playFromList} onNotify={showToast} />
                )}
              </div>
            )}

            {tab === "search" && (
              <SearchView
                onCollectionContextMenu={openCollectionMenu}
                query={searchQuery}
                bundle={searchBundle}
                searching={searching}
                explorePage={explorePage}
                tasteTracks={tasteTracks}
                recentTracks={recent.map((r) => r.track)}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                currentSongId={currentSong?.id ?? null}
                playing={effectivePlaying}
                compact={compactRows}
                onQueryChange={setSearchQuery}
                onSubmit={runSearch}
                onPlayList={(ts, idx) => playFromList(ts, idx, { context: null })}
                onTogglePlay={togglePlay}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onOpenArtist={openArtist}
                onOpenBrowse={(title, bid, params) => openBrowse(title, bid, params)}
                onOpenTrackAlbum={openTrackAlbum}
                onOpenShelfItem={(it) => openShelfItem(it)}
                onPlayShelfItem={(it) => playShelfItem(it)}
                onContextMenu={openTrackMenu}
              />
            )}

            {tab === "history" && (
              <div className="view-enter">
                <PageHeader title="History" tabs={listeningNavigation} actions={
                  <button
                    type="button"
                    className="pill-btn"
                    disabled={busy}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        const res = await api.syncYtmHistory();
                        setRecent(res.recent);
                        showToast(`Synced ${res.added_count} plays from YouTube Music`);
                      } catch (e) {
                        showToast(String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}
                  >
                    <RefreshCw size={14} />
                    <span>Sync</span>
                  </button>
                }/>
                {sortedHistory.length === 0 ? <EmptyState icon={<History size={28}/>} title="Your history is quiet" description="Play music or sync your YouTube Music listening history."/> : <>
                <button className="pill-btn history-sort-control" type="button" onClick={() => setHistoryOldest((v) => !v)}>{historyOldest ? "Oldest \u2191" : "Latest \u2193"}</button>
                <div className={`track-table-head${compactRows ? " compact" : ""}`}>
                  <span className="track-table-head-num">#</span><span className="track-table-head-spacer" />
                  <span className="track-table-head-title">Title</span><span className="track-table-head-album">Album</span>
                  <span className="track-table-head-actions" /><span className="track-table-head-dur">Time</span>
                </div>
                <div className="track-list">
                  {sortedHistory.map((entry, idx) => (
                    <TrackRow
                      key={`${entry.track.id}-${entry.played_at_ms}-${idx}`}
                      index={idx}
                      track={entry.track}
                      active={currentSong?.id === entry.track.id}
                      liked={likedIds.has(entry.track.id)}
                      downloaded={downloadedIds.has(entry.track.id)}
                      downloading={downloadingIds.has(entry.track.id)}
                      compact={compactRows}
                      showAlbum
                      onPlay={() => playFromList(sortedHistory.map((r) => r.track), idx)}
                      onToggleLike={() => handleToggleLike(entry.track)}
                      onOpenArtist={openArtist}
                      onOpenAlbum={openBrowse}
                      onDownload={() => handleDownload(entry.track)}
                      onAddToPlaylist={() => setPlaylistPickerTrack(entry.track)}
                      onContextMenu={openTrackMenu}
                    />
                  ))}
                </div></>
                }
              </div>
            )}

            {tab === "liked" && (
              <div className="view-enter">
                <div className="hero-header">
                  <div>
                    <h1 className="hero-title">Liked songs</h1>
                    <p className="settings-desc" style={{ marginTop: 4 }}>
                      {likedTracks.length} songs
                    </p>
                  </div>
                  <div style={{ display: "flex", gap: 8 }}>
                    {integrations?.ytm_signed_in && (
                      <button
                        type="button"
                        className="pill-btn"
                        disabled={busy}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            const res = await api.syncYtmLiked();
                            setLikedIds(new Set(res.liked_ids));
                            setLikedTracks(res.liked_tracks);
                            showToast(`Synced ${res.added_count} likes from YouTube Music`);
                          } catch (e) {
                            showToast(String(e));
                          } finally {
                            setBusy(false);
                          }
                        }}
                      >
                        <RefreshCw size={14} />
                        <span>Sync</span>
                      </button>
                    )}
                    {likedTracks.length > 0 && (
                      <button
                        type="button"
                        className="pill-btn primary"
                        onClick={() => playFromList(sortedLiked, 0)}
                      >
                        <TransportPlayGlyph size={13} />
                        <span>Play all</span>
                      </button>
                    )}
                  </div>
                </div>
                {sortedLiked.length === 0 ? <EmptyState icon={<Heart size={27}/>} title="Keep your favourites close" description="Like songs to build your personal collection."/> : <>{likedHeader}
                <div className="track-list">
                  {sortedLiked.map((t, idx) => (
                    <TrackRow
                      key={t.id}
                      index={idx}
                      track={t}
                      active={currentSong?.id === t.id}
                      liked={likedIds.has(t.id)}
                      downloaded={downloadedIds.has(t.id)}
                      downloading={downloadingIds.has(t.id)}
                      compact={compactRows}
                      showAlbum
                      onPlay={() => playFromList(sortedLiked, idx)}
                      onToggleLike={() => handleToggleLike(t)}
                      onOpenArtist={openArtist}
                      onOpenAlbum={openBrowse}
                      onDownload={() => handleDownload(t)}
                      onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                      onContextMenu={openTrackMenu}
                    />
                  ))}
                </div></>}
              </div>
            )}

            {tab === "downloads" && (
              <DownloadsView
                downloads={downloads}
                localLibrary={localLibrary}
                likedIds={likedIds}
                currentSongId={currentSong?.id ?? null}
                compact={compactRows}
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onOpenAlbum={openBrowse}
                onRemoved={setDownloads}
                onLocalUpdated={setLocalLibrary}
                onNotify={showToast}
                onContextMenu={openTrackMenu}
              />
            )}

            {(tab === "replay" || tab === "wrapped" || tab === "listening") && (
              <div className="view-enter">
                <ReplayView
                  mode={tab === "listening" ? "profile" : tab}
                  navigation={listeningNavigation}
                  onOpenWrapped={()=>navigate("wrapped")}
                  historyLinked={Boolean(integrations?.connect_history_linked)}
                  historyLastContact={integrations?.connect_history_last_contact ?? null}
                  stats={replayStats}
                  days={replayDays}
                  likedIds={likedIds}
                  currentSongId={currentSong?.id ?? null}
                  playbackBusy={effectivePlaying || (!remoteStateParsed && Boolean(localSong && !streamInfo))}
                  onTogglePlayback={togglePlay}
                  compact={compactRows}
                  onChangeDays={value=>{if(value!==replayDays){setReplayStats(null);setReplayDays(value);}}}
                  onPlayList={playFromList}
                  onToggleLike={handleToggleLike}
                  onOpenArtist={openArtist}
                  onOpenAlbum={openBrowse}
                  onPlayCollection={(item) => { void playShelfItem(item); }}
                  onContextMenu={openTrackMenu}
                />
              </div>
            )}

            {tab === "together" && <TogetherView profileName={profile?.name} room={roomView} starting={roomStarting} session={roomRef.current} picksPlayNow={roomPicksPlayNow} onPicksPlayNow={(value)=>{setRoomPicksPlayNow(value);localStorage.setItem("sonora:room-picks-play-now",value?"on":"off");}} onStart={startRoom} onLeave={leaveRoom} />}

            {tab === "library" && (
              <div className="view-enter">
                <PageHeader title="Your library" tabs={libraryNavigation} actions={<>
                    {integrations?.ytm_signed_in && libraryView !== "smart" && (
                      <button
                        type="button"
                        className="pill-btn"
                        disabled={busy}
                        onClick={async () => {
                          setBusy(true);
                          await syncYtmSignedInData();
                          setBusy(false);
                          showToast("Synced YouTube Music library");
                        }}
                      >
                        <RefreshCw size={14} />
                        <span>Sync</span>
                      </button>
                    )}
                    {(libraryView === "playlists" || libraryView === "overview")&&<button
                      type="button"
                      className="pill-btn primary"
                      onClick={async () => {
                        const name = `Playlist ${playlists.length + 1}`;
                        setPlaylists(await api.createPlaylist(name));
                      }}
                    >
                      <Plus size={14} />
                      <span>New playlist</span>
                    </button>}
                </>}/>
                {libraryView === "overview" && <>
                  {!hasLibraryOverview && <EmptyState icon={<Library size={32}/>} title="Your library is waiting" description="Save playlists, follow artists or play some music to see them here."/>}
                  {recent.length > 0 && <ShelfSection title="Recently played">{recent.slice(0, 18).map((entry) => <ShelfCard key={entry.track.id} title={entry.track.title} subtitle={entry.track.artist} coverUrl={entry.track.thumbnail_url} videoId={entry.track.id} onOpen={() => void openTrackAlbum(entry.track)} onPlay={() => playFromList(recent.map((r) => r.track), recent.indexOf(entry))} onContextMenu={(e) => openTrackMenu(e, entry.track)} />)}</ShelfSection>}
                  <ShelfSection title="Playlists" action={<button type="button" className="pill-btn" onClick={() => setLibraryView("playlists")}>View all</button>}>{ytmPlaylistCards.slice(0, 18)}{localLibraryPlaylists.slice(0, 12).map((p) => <ShelfCard key={p.id} title={p.name} subtitle={`${p.track_count} songs`} coverUrl={p.cover_url} collageUrls={p.collage_urls} onOpen={() => openLocalPlaylistById(p.id,p)} onPlay={() => api.getPlaylistTracks(p.id).then((tracks) => playFromList(tracks,0, { context: { id:`playlist:${p.id}`, kind:"playlist", title:p.name, subtitle:`${tracks.length} songs`, cover:p.cover_url ?? null, playlistId:p.id, trackIds:tracks.map((t)=>t.id) } }))} onContextMenu={(e)=>openPlaylistContextMenu(e,p)} />)}</ShelfSection>
                  {spotifySyncs.length > 0 && <ShelfSection title="Spotify playlists" action={<button type="button" className="pill-btn" onClick={() => navigate("spotify")}>View all</button>}>{regularSpotifySyncs.slice(0, 14).map((link) => <ShelfCard key={link.id} title={link.title} subtitle={`${link.track_count} songs`} coverUrl={link.cover_url} onOpen={() => openLocalPlaylistById(link.local_playlist_id, {name:link.title,cover_url:link.cover_url,source:"spotify"})} onPlay={() => api.getPlaylistTracks(link.local_playlist_id).then((tracks) => playFromList(tracks,0, { context:{id:`playlist:${link.local_playlist_id}`,kind:"playlist",title:link.title,subtitle:`${tracks.length} songs`,cover:link.cover_url ?? null,playlistId:link.local_playlist_id,trackIds:tracks.map((t)=>t.id)} }))} />)}</ShelfSection>}
                </>}
                {libraryView === "smart" && <SmartPlaylistsPanel revision={`${playTimestamps.length}:${recent[0]?.played_at_ms ?? 0}:${likedIds.size}:${downloads.length}:${playlists.map(p=>`${p.id}:${p.track_count}:${p.updated_at_ms}`).join("|")}`} onOpen={openDailyMix} onPlay={(mix)=>playFromList(mix.tracks,0,{context:{id:`mix:${mix.id}`,kind:"mix",title:mix.title,subtitle:mix.subtitle,cover:mix.tracks[0]?.thumbnail_url ?? null,trackIds:mix.tracks.map(t=>t.id)}})} onNotify={showToast}/>}
                {libraryView === "playlists" && <PlaylistFoldersPanel
                  onContextMenuPlaylist={openPlaylistContextMenu}
                  playlists={localLibraryPlaylists}
                  folders={playlistFolders}
                  activeSourceId={effectiveContextId}
                  playing={effectivePlaying}
                  spotifySyncByLocalId={spotifySyncByLocalId}
                  onOpenPlaylist={(id, p) => openLocalPlaylistById(id, p)}
                  onPlayPlaylist={(id) => {
                    const pl = playlists.find((x) => x.id === id);
                    const spCover = spotifySyncByLocalId.get(id)?.cover_url;
                    api.getPlaylistTracks(id).then((ts) => {
                      if (ts.length > 0) {
                        playFromList(ts, 0, {
                          context: {
                            id: `playlist:${id}`,
                            kind: "playlist",
                            title: pl?.name ?? "Playlist",
                            subtitle: `${ts.length} songs`,
                            cover: pl?.cover_url || spCover || ts[0]?.thumbnail_url || null,
                            playlistId: id,
                            trackIds: ts.map((t) => t.id),
                          },
                        });
                      }
                    });
                  }}
                  onTogglePlay={togglePlay}
                  onCreateFolder={async (name, parentId) => {
                    setPlaylistFolders(await api.createPlaylistFolder(name, parentId));
                    showToast(`Created folder "${name}"`);
                  }}
                  onRenameFolder={async (id, name) => {
                    setPlaylistFolders(await api.renamePlaylistFolder(id, name));
                  }}
                  onDeleteFolder={async (id) => {
                    const [nextFolders, nextPlaylists] = await api.deletePlaylistFolder(id);
                    setPlaylistFolders(nextFolders);
                    setPlaylists(nextPlaylists);
                    showToast("Folder deleted; playlists kept");
                  }}
                  onMovePlaylistToFolder={async (playlistId, folderId) => {
                    setPlaylists(await api.movePlaylistToFolder(playlistId, folderId));
                    setPlaylistFolders(await api.listPlaylistFolders());
                  }}
                  onTogglePin={async (playlistId, nextPinned) => {
                    setPlaylists(await api.setPlaylistPinned(playlistId, nextPinned));
                    showToast(nextPinned ? "Pinned playlist" : "Unpinned playlist");
                  }}
                  onReorderPlaylists={async (ids) => {
                    const ordered = [...ids];
                    const remaining = playlists.filter((playlist) => !ordered.includes(playlist.id));
                    setPlaylists(await api.reorderPlaylists([...ordered, ...remaining.map((playlist) => playlist.id)]));
                  }}
                  onDuplicatePlaylist={async (playlistId) => {
                    setPlaylists(await api.duplicatePlaylist(playlistId));
                    setPlaylistFolders(await api.listPlaylistFolders());
                    showToast("Duplicated playlist");
                  }}
                  onDeletePlaylist={async (playlistId) => {
                    setPlaylists(await api.deletePlaylist(playlistId));
                    setPlaylistFolders(await api.listPlaylistFolders());
                    showToast("Deleted playlist");
                  }}
                />}

                {libraryView === "playlists" && ytmLibrary && ytmLibrary.playlists.length > 0 && (
                  <ShelfSection title="YouTube Music playlists" layout="carousel">
                    {ytmPlaylistCards}
                  </ShelfSection>
                )}

                {libraryView === "playlists" && ytmLibrary && ytmLibrary.albums.length > 0 && (
                  <ShelfSection title="Saved albums" layout="carousel">
                    {ytmLibrary.albums.map((item, idx) => (
                      <ShelfCard
                        key={`ytmalb-${item.browse_id ?? idx}`}
                        title={item.title}
                          onContextMenu={(e) => openCollectionMenu(e, item)}
                        subtitle={item.subtitle}
                        coverUrl={item.thumbnail_url}
                        sizePx={480}
                        onOpen={() =>
                          item.browse_id && openBrowse(item.title, item.browse_id, item.params, item.playlist_id, item.thumbnail_url, cleanShelfArtist(item.subtitle))
                        }
                        onPlay={() => playShelfItem(item)}
                      />
                    ))}
                  </ShelfSection>
                )}

                {(libraryView === "artists" || libraryView === "overview") && (() => {
                  const seen = new Set<string>();
                  const merged: Array<{ key: string; name: string; browse_id: string | null; subtitle: string; thumbnail_url: string | null; item: ShelfItem }> = [];
                  for (const artist of followedArtists) {
                    const idKey = artist.browse_id?.trim().toLowerCase() || "";
                    const nameKey = artist.name.trim().toLowerCase();
                    if ((idKey && seen.has(`id:${idKey}`)) || seen.has(`name:${nameKey}`)) continue;
                    if (idKey) seen.add(`id:${idKey}`);
                    seen.add(`name:${nameKey}`);
                    merged.push({
                      key: `fol-${artist.browse_id || nameKey}`,
                      name: artist.name,
                      browse_id: artist.browse_id,
                      subtitle: "Artist",
                      thumbnail_url: artist.thumbnail_url ?? null,
                      item: { title: artist.name, subtitle: "Artist", browse_id: artist.browse_id, thumbnail_url: artist.thumbnail_url, is_artist: true, is_explicit: false },
                    });
                  }
                  for (const item of ytmLibrary?.artists ?? []) {
                    const idKey = item.browse_id?.trim().toLowerCase() || "";
                    const nameKey = item.title.trim().toLowerCase();
                    if ((idKey && seen.has(`id:${idKey}`)) || seen.has(`name:${nameKey}`)) continue;
                    if (idKey) seen.add(`id:${idKey}`);
                    seen.add(`name:${nameKey}`);
                    merged.push({
                      key: `ytm-${item.browse_id || nameKey}`,
                      name: item.title,
                      browse_id: item.browse_id ?? null,
                      subtitle: item.subtitle || "Artist",
                      thumbnail_url: item.thumbnail_url ?? null,
                      item,
                    });
                  }
                  if (!merged.length) return null;
                  return (
                    <ShelfSection title="Followed artists" action={<button className="pill-btn" type="button" onClick={() => navigate("releases")}>View all</button>} layout={libraryView === "overview" ? "carousel" : "grid"}>
                      {merged.map((entry) => (
                        <ShelfCard
                          key={entry.key}
                          title={entry.name}
                          subtitle={entry.subtitle}
                          coverUrl={entry.thumbnail_url}
                          round
                          artistFallback
                          sizePx={480}
                          onContextMenu={(e) => openCollectionMenu(e, entry.item)}
                          onOpen={() => openArtist(entry.name, entry.browse_id)}
                          onPlay={() => playShelfItem(entry.item)}
                        />
                      ))}
                    </ShelfSection>
                  );
                })()}
              </div>
            )}

            {tab === "playlist" && activePlaylist && (
              <div className="view-enter">
                <div className="detail-banner">
                  <div className="detail-banner-backdrop">
                  {upgradeThumbUrl(
                    activePlaylist.summary.cover_url ??
                      activePlaylist.tracks[0]?.thumbnail_url,
                    720
                  ) && (
                    <img
                      className="detail-banner-blur"
                      src={
                        upgradeThumbUrl(
                          activePlaylist.summary.cover_url ??
                            activePlaylist.tracks[0]?.thumbnail_url,
                          720
                        )!
                      }
                      alt=""
                      aria-hidden="true"
                    />
                  )}
                  <div className="detail-banner-scrim" />
                  </div>
                  <div className="detail-hero">
                    <button
                      type="button"
                      className="detail-cover-btn"
                      title={activePlaylist.summary.is_editable !== false ? "Edit playlist cover" : "View full artwork"}
                      onClick={() => {
                        if (activePlaylist.summary.is_editable !== false) {
                          setPlaylistRenameDraft(activePlaylist.summary.name);
                          setPlaylistDescDraft(activePlaylist.summary.description ?? "");
                          setPlaylistCoverDraft(activePlaylist.summary.cover_url ?? "");
                          setPlaylistFolderDraft(activePlaylist.summary.folder_id ?? "");
                          setPlaylistEditOpen(true);
                          return;
                        }
                        if (activePlaylist.summary.source === "sonora-mix" && !activePlaylist.summary.id.startsWith("smart:")) {
                          setArtworkLightbox({url:activePlaylist.summary.cover_url ?? "", title:activePlaylist.summary.name, subtitle:activePlaylist.summary.description ?? undefined, mix:{covers:activePlaylist.summary.collage_urls ?? [], paletteIndex:Math.max(0,dailyMixes.findIndex((mix)=>mix.id===activePlaylist.summary.id))}});
                          return;
                        }
                        const raw =
                          activePlaylist.summary.cover_url ??
                          activePlaylist.tracks[0]?.thumbnail_url;
                        if (raw) {
                          setArtworkLightbox({
                            url: upgradeThumbUrl(raw, 1200) || raw,
                            title: activePlaylist.summary.name,
                            subtitle: `${activePlaylist.tracks.length} songs`,
                          });
                        }
                      }}
                    >
                      {activePlaylist.summary.source === "sonora-mix" && !activePlaylist.summary.id.startsWith("smart:") ? <EditorialMixArtwork title={activePlaylist.summary.name} coverUrl={activePlaylist.summary.cover_url} collageUrls={Array.from(new Set(activePlaylist.tracks.map((t)=>t.thumbnail_url).filter((v):v is string=>Boolean(v)))).slice(0,4)} paletteIndex={Math.max(0,dailyMixes.findIndex((mix)=>mix.id===activePlaylist.summary.id))} className="detail-cover" /> : <CoverArt
                        src={
                          activePlaylist.summary.cover_url ??
                          activePlaylist.tracks[0]?.thumbnail_url
                        }
                        collageUrls={activePlaylist.summary.collage_urls}
                        title={activePlaylist.summary.name}
                        className="detail-cover"
                        sizePx={640}
                      />}
                      {activePlaylist.summary.is_editable !== false && <span className="playlist-art-hover"><Pencil size={22}/>Change cover</span>}
                    </button>
                    <div className="detail-meta">
                      <span className="detail-kind">
                        {[
                          activePlaylist.summary.source === "spotify" ? "Spotify Playlist" : activePlaylist.summary.id.startsWith("smart:") ? "Smart playlist" : activePlaylist.summary.source === "sonora-mix" ? "Sonora Mix" : "Playlist",
                          activePlaylist.summary.folder_name,
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </span>
                      <h1 className="hero-title">{activePlaylist.summary.name}</h1>
                      <p className="settings-desc">
                        {[
                          activePlaylist.summary.owner_name ? `By ${activePlaylist.summary.owner_name}` : null,
                          (() => {
                            const link = spotifySyncByLocalId.get(activePlaylist.summary.id);
                            return link?.source_count && link.source_count > activePlaylist.tracks.length ? `${activePlaylist.tracks.length} of ${link.source_count} songs matched` : `${activePlaylist.tracks.length} songs`;
                          })(),
                          formatRuntimeSummary(activePlaylist.tracks),
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </p>
                      <div className="detail-actions">
                        {activePlaylist.tracks.length > 0 && (() => {
                          const plCtxId = `${activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist"}:${activePlaylist.summary.id}`;
                          const isPlActive = effectiveContextId === plCtxId;
                          const isPlPlaying = isPlActive && effectivePlaying;
                          const plCtx: PlaybackContextRef = {
                            id: plCtxId,
                            kind: activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist",
                            title: activePlaylist.summary.name,
                            subtitle: `${activePlaylist.tracks.length} songs`,
                            cover:
                              activePlaylist.summary.cover_url ??
                              activePlaylist.tracks[0]?.thumbnail_url ??
                              null,
                            playlistId: activePlaylist.summary.id,
                            trackIds: activePlaylist.tracks.map((t) => t.id),
                          };
                          return (
                            <>
                              <button
                                type="button"
                                className="hero-play-orb"
                                aria-label={isPlPlaying ? "Pause playlist" : "Play playlist"}
                                onClick={() => {
                                  if (isPlActive) togglePlay();
                                  else playFromList(activePlaylist.tracks, 0, { context: plCtx });
                                }}
                              >
                                {isPlPlaying ? (
                                  <TransportPauseGlyph size={21} />
                                ) : (
                                  <TransportPlayGlyph size={21} />
                                )}
                              </button>
                              <WarmTooltip label="Shuffle play">
                                <button
                                  type="button"
                                  className={`hero-action-orb${effectiveShuffled && isPlActive ? " is-active" : ""}`}
                                  aria-label="Shuffle play"
                                  onClick={() => playShuffled(activePlaylist.tracks, plCtx)}
                                >
                                  <Shuffle size={16} />
                                </button>
                              </WarmTooltip>
                              <WarmTooltip label="Download all offline">
                                <button
                                  type="button"
                                  className="hero-action-orb"
                                  aria-label="Download all offline"
                                  onClick={async () => {
                                    const pending = activePlaylist.tracks.filter(
                                      (t) => !downloadedIds.has(t.id)
                                    );
                                    showToast(
                                      pending.length === 0
                                        ? "All songs already downloaded"
                                        : `Downloading ${pending.length} songs offline`
                                    );
                                    for (const t of pending) {
                                      await handleDownload(t);
                                    }
                                  }}
                                >
                                  <Download size={16} />
                                </button>
                              </WarmTooltip>
                            </>
                          );
                        })()}
                        {(() => {
                          const linkedSp = spotifySyncByLocalId.get(activePlaylist.summary.id);
                          if (!linkedSp) return null;
                          return (
                            <WarmTooltip label="Sync playlist">
                              <button
                                type="button"
                                className="pill-btn collection-sync-btn"
                                aria-label="Sync playlist"
                                disabled={spotifySyncTarget !== null}
                                onClick={async () => {
                                  if (!beginSpotifySync(linkedSp.id)) return;
                                  showToast(`Refreshing ${linkedSp.title}`);
                                  try {
                                    const res = await api.syncSpotifyPlaylist(linkedSp.source_url, true);
                                    setSpotifySyncs((prev) => [
                                      ...prev.filter((x) => x.id !== res.link.id),
                                      res.link,
                                    ]);
                                    const updated = await api.bootstrap();
                                    setPlaylists(updated.playlists);
                                    setActivePlaylist(previous => {
                                      if (!previous || previous.summary.id !== res.link.local_playlist_id) return previous;
                                      const summary = updated.playlists.find(playlist => playlist.id === res.link.local_playlist_id);
                                      return { summary: summary ?? previous.summary, tracks: res.matched_tracks };
                                    });
                                    showToast(`Synced ${res.matched_tracks.length} of ${res.source_count} Spotify tracks${res.unmatched_count ? ` (${res.unmatched_count} unmatched)` : ""}`);
                                  } catch (err) {
                                    showToast(String(err));
                                  } finally {
                                    endSpotifySync();
                                  }
                                }}
                              >
                                <RefreshCw size={16} className={spotifySyncTarget === linkedSp.id ? "spin" : undefined} /> <span>Sync</span>
                              </button>
                            </WarmTooltip>
                          );
                        })()}
                        {activePlaylist.summary.source !== "sonora-mix" && (
                          <div className="playlist-more-anchor">
                            <WarmTooltip label="More options">
                              <button
                                type="button"
                                className={`hero-action-orb${playlistMenuOpen ? " is-active" : ""}`}
                                aria-label="Playlist options"
                                aria-expanded={playlistMenuOpen}
                                onClick={() => setPlaylistMenuOpen((o) => !o)}
                              >
                                <MoreHorizontal size={17} />
                              </button>
                            </WarmTooltip>
                            {playlistMenuOpen && (
                              <>
                                <div
                                  className="popover-backdrop"
                                  onClick={() => setPlaylistMenuOpen(false)}
                                />
                                <div className="playlist-more-menu">
                                  <button
                                    type="button"
                                    className="ctx-item"
                                    onClick={async () => {
                                      setPlaylistMenuOpen(false);
                                      const nextPinned = !activePlaylist.summary.pinned;
                                      const updated = await api.setPlaylistPinned(
                                        activePlaylist.summary.id,
                                        nextPinned
                                      );
                                      setPlaylists(updated);
                                      setActivePlaylist({
                                        ...activePlaylist,
                                        summary: { ...activePlaylist.summary, pinned: nextPinned },
                                      });
                                      showToast(nextPinned ? "Pinned playlist" : "Unpinned playlist");
                                    }}
                                  >
                                    {activePlaylist.summary.pinned ? (
                                      <PinOff size={14} />
                                    ) : (
                                      <Pin size={14} />
                                    )}
                                    <span>
                                      {activePlaylist.summary.pinned ? "Unpin playlist" : "Pin to top"}
                                    </span>
                                  </button>
                                  <button
                                    type="button"
                                    className="ctx-item"
                                    onClick={() => {
                                      setPlaylistMenuOpen(false);
                                      setPlaylistRenameDraft(activePlaylist.summary.name);
                                      setPlaylistDescDraft(activePlaylist.summary.description ?? "");
                                      setPlaylistCoverDraft(activePlaylist.summary.cover_url ?? "");
                                      setPlaylistFolderDraft(activePlaylist.summary.folder_id ?? "");
                                      setPlaylistEditOpen(true);
                                    }}
                                  >
                                    <Pencil size={14} />
                                    <span>Edit details</span>
                                  </button>
                                  <button
                                    type="button"
                                    className="ctx-item"
                                    onClick={async () => {
                                      setPlaylistMenuOpen(false);
                                      const updated = await api.duplicatePlaylist(
                                        activePlaylist.summary.id
                                      );
                                      setPlaylists(updated);
                                      showToast("Duplicated playlist");
                                    }}
                                  >
                                    <Copy size={14} />
                                    <span>Duplicate playlist</span>
                                  </button>
                                  {activePlaylist.summary.is_editable !== false && (
                                    <button
                                      type="button"
                                      className="ctx-item"
                                      onClick={() => {
                                        setPlaylistMenuOpen(false);
                                        setPlaylistSelectMode((m) => {
                                          if (m) setPlaylistSelectedPos([]);
                                          return !m;
                                        });
                                      }}
                                    >
                                      <CheckSquare size={14} />
                                      <span>
                                        {playlistSelectMode
                                          ? "Exit track selection"
                                          : "Select multiple tracks"}
                                      </span>
                                    </button>
                                  )}
                                  {activePlaylist.summary.is_editable !== false ? (
                                    <>
                                      <div className="ctx-sep" />
                                      <button
                                        type="button"
                                        className="ctx-item danger"
                                        onClick={async () => {
                                          setPlaylistMenuOpen(false);
                                          setPlaylists(
                                            await api.deletePlaylist(activePlaylist.summary.id)
                                          );
                                          navigate("library");
                                          showToast("Deleted playlist");
                                        }}
                                      >
                                        <Trash2 size={14} />
                                        <span>Delete playlist</span>
                                      </button>
                                    </>
                                  ) : (
                                    <div className="ctx-item" style={{ opacity: 0.6 }}>
                                      <Lock size={13} />
                                      <span>Read-only playlist</span>
                                    </div>
                                  )}
                                </div>
                              </>
                            )}
                          </div>
                        )}
                      </div>
                      {activePlaylist.summary.description && !playlistEditOpen && (
                        <p className="settings-desc" style={{ marginTop: 8, maxWidth: 640 }}>
                          {activePlaylist.summary.description}
                        </p>
                      )}
                      {playlistSelectMode && activePlaylist.summary.is_editable !== false && (
                        <div className="playlist-select-bar">
                          <span className="quality-pill">{playlistSelectedPos.length} selected</span>
                          <button type="button" className="pill-btn" disabled={playlistRemoving || activePlaylist.tracks.length === 0} onClick={() => setPlaylistSelectedPos(playlistSelectedPos.length === activePlaylist.tracks.length ? [] : activePlaylist.tracks.map((_, index) => index))}>{playlistSelectedPos.length === activePlaylist.tracks.length ? "Clear selection" : "Select all"}</button>
                          {playlistSelectedPos.length > 0 && (
                            <button
                              type="button"
                              className="pill-btn"
                              disabled={playlistRemoving}
                              onClick={async () => {
                                if (playlistRemovalRef.current) return;
                                playlistRemovalRef.current = true; setPlaylistRemoving(true);
                                const id = activePlaylist.summary.id;
                                try {
                                  const [, nextTracks] = await api.removeTracksFromPlaylist(id, playlistSelectedPos);
                                  setActivePlaylist(previous => previous?.summary.id === id ? {...previous, tracks:nextTracks} : previous);
                                  setPlaylists(await api.bootstrap().then((b) => b.playlists));
                                  setPlaylistSelectedPos([]); setPlaylistSelectMode(false);
                                  showToast("Removed selected tracks");
                                } catch (error) { showToast(String(error)); }
                                finally { playlistRemovalRef.current = false; setPlaylistRemoving(false); }
                              }}
                            >
                              Remove selected
                            </button>
                          )}
                          <button
                            type="button"
                            className="pill-btn"
                            disabled={playlistRemoving}
                            onClick={() => {
                              setPlaylistSelectedPos([]);
                              setPlaylistSelectMode(false);
                            }}
                          >
                            Done
                          </button>
                        </div>
                      )}
                    </div>
                  </div>
                </div>

                      {(() => {
                        const link = spotifySyncByLocalId.get(activePlaylist.summary.id);
                        if (!link) return null;
                        const ignoreKey = `sonora:ignored-unmatched:${activePlaylist.summary.id}`;
                        const ignoredSet = new Set<string>(ignoredUnmatchedByPlaylist[activePlaylist.summary.id] ?? (() => {
                          try {
                            const raw = localStorage.getItem(ignoreKey);
                            return raw ? (JSON.parse(raw) as string[]) : [];
                          } catch {
                            return [];
                          }
                        })());
                        const visibleUnmatched = (link.unmatched_tracks ?? []).filter((name) => !ignoredSet.has(name));
                        const rawMissing = Math.max(0, (link.source_count ?? 0) - activePlaylist.tracks.length);
                        const displayCount = visibleUnmatched.length > 0 ? visibleUnmatched.length : (ignoredSet.size > 0 ? 0 : rawMissing);
                        if (displayCount <= 0) return null;
                        return (
                          <details className="spotify-match-details">
                            <summary>{displayCount} {displayCount === 1 ? "track needs" : "tracks need"} a catalogue match</summary>
                            {visibleUnmatched.length > 0 && (
                              <ul>
                                {visibleUnmatched.map((name, idx) => (
                                  <li key={`${name}-${idx}`} className="spotify-unmatched-row">
                                    <span>{name}</span>
                                    <button
                                      type="button"
                                      className="spotify-unmatched-ignore"
                                      onClick={() => {
                                        const next = [...ignoredSet, name];
                                        try { localStorage.setItem(ignoreKey, JSON.stringify(next)); } catch {}
                                        setIgnoredUnmatchedByPlaylist((prev) => ({ ...prev, [activePlaylist.summary.id]: next }));
                                        showToast(`Ignored "${name}"`);
                                      }}
                                    >
                                      Ignore
                                    </button>
                                  </li>
                                ))}
                              </ul>
                            )}
                            <p className="settings-desc">Sync retries missing matches while preserving the existing playlist.</p>
                          </details>
                        );
                      })()}
                {activePlaylist.tracks.length > 0 && (
                  <div className="playlist-inline-search">
                    <Search size={14} />
                    <input
                      type="text"
                      placeholder="Find in playlist"
                      aria-label="Find in playlist"
                      value={playlistSearchDraft}
                      onChange={(e) => setPlaylistSearchDraft(e.target.value)}
                    />
                    {playlistSearchDraft && (
                      <button
                        type="button"
                        aria-label="Clear playlist search"
                        onClick={() => setPlaylistSearchDraft("")}
                      >
                        <X size={13} />
                      </button>
                    )}
                  </div>
                )}
                {activePlaylist.tracks.length > 0 && (
                  <div className={`track-table-head is-sortable${compactRows ? " compact" : ""}${activePlaylist.summary.is_editable !== false ? " editable" : ""}`}>
                    <button
                      type="button"
                      className={`track-table-head-num track-table-sort-btn${playlistSortBy === "custom" ? " is-active" : ""}`}
                      title="Playlist order (click to toggle ascending or descending)"
                      onClick={() => {
                        if (playlistSortBy === "custom") {
                          setPlaylistSortDesc((d) => !d);
                        } else {
                          setPlaylistSortBy("custom");
                          setPlaylistSortDesc(false);
                        }
                      }}
                    >
                      #{playlistSortBy === "custom" ? (playlistSortDesc ? " ↓" : " ↑") : ""}
                    </button>
                    <span className="track-table-head-spacer" />
                    <div className="track-table-head-title track-table-title-group">
                      <button
                        type="button"
                        className={`track-table-sort-btn${playlistSortBy === "title" ? " is-active" : ""}`}
                        onClick={() => {
                          if (playlistSortBy === "title") setPlaylistSortDesc((d) => !d);
                          else {
                            setPlaylistSortBy("title");
                            setPlaylistSortDesc(false);
                          }
                        }}
                      >
                        Title{playlistSortBy === "title" ? (playlistSortDesc ? " ↓" : " ↑") : ""}
                      </button>
                      <span className="track-table-sort-sep">/</span>
                      <button
                        type="button"
                        className={`track-table-sort-btn${playlistSortBy === "artist" ? " is-active" : ""}`}
                        onClick={() => {
                          if (playlistSortBy === "artist") setPlaylistSortDesc((d) => !d);
                          else {
                            setPlaylistSortBy("artist");
                            setPlaylistSortDesc(false);
                          }
                        }}
                      >
                        Artist{playlistSortBy === "artist" ? (playlistSortDesc ? " ↓" : " ↑") : ""}
                      </button>
                    </div>
                    <button
                      type="button"
                      className={`track-table-head-album track-table-sort-btn${playlistSortBy === "album" ? " is-active" : ""}`}
                      onClick={() => {
                        if (playlistSortBy === "album") setPlaylistSortDesc((d) => !d);
                        else {
                          setPlaylistSortBy("album");
                          setPlaylistSortDesc(false);
                        }
                      }}
                    >
                      Album{playlistSortBy === "album" ? (playlistSortDesc ? " ↓" : " ↑") : ""}
                    </button>
                    <span className="track-table-head-actions" />
                    <button
                      type="button"
                      className={`track-table-head-dur track-table-sort-btn${playlistSortBy === "duration" ? " is-active" : ""}`}
                      onClick={() => {
                        if (playlistSortBy === "duration") setPlaylistSortDesc((d) => !d);
                        else {
                          setPlaylistSortBy("duration");
                          setPlaylistSortDesc(false);
                        }
                      }}
                    >
                      Time{playlistSortBy === "duration" ? (playlistSortDesc ? " ↓" : " ↑") : ""}
                    </button>
                  </div>
                )}

                <div className="track-list">
                  {(() => {
                    const q = playlistSearchDraft.trim().toLowerCase();
                    const indexed = activePlaylist.tracks
                      .map((t, origIdx) => ({ t, origIdx }))
                      .filter(({ t }) => {
                        if (!q) return true;
                        return (
                          t.title.toLowerCase().includes(q) ||
                          t.artist.toLowerCase().includes(q) ||
                          (t.album_name ?? "").toLowerCase().includes(q)
                        );
                      });
                    if (playlistSortBy === "custom") {
                      if (playlistSortDesc) indexed.reverse();
                    } else {
                      const dir = playlistSortDesc ? -1 : 1;
                      indexed.sort((a, b) => {
                        if (playlistSortBy === "title") return a.t.title.localeCompare(b.t.title) * dir;
                        if (playlistSortBy === "artist") return a.t.artist.localeCompare(b.t.artist) * dir;
                        if (playlistSortBy === "album") {
                          return (a.t.album_name ?? "").localeCompare(b.t.album_name ?? "") * dir;
                        }
                        return ((a.t.duration_ms ?? 0) - (b.t.duration_ms ?? 0)) * dir;
                      });
                    }
                    const plCtx: PlaybackContextRef = {
                      id: `${activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist"}:${activePlaylist.summary.id}`,
                      kind: activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist",
                      title: activePlaylist.summary.name,
                      subtitle: `${activePlaylist.tracks.length} songs`,
                      cover:
                        activePlaylist.summary.cover_url ??
                        activePlaylist.tracks[0]?.thumbnail_url ??
                        null,
                      playlistId: activePlaylist.summary.id,
                      trackIds: activePlaylist.tracks.map((tr) => tr.id),
                    };
                    return indexed.map(({ t, origIdx: idx }, displayIdx) => {
                      const isSelected = playlistSelectMode && playlistSelectedPos.includes(idx);
                      const editable = activePlaylist.summary.is_editable !== false;
                      return (
                        <TrackRow
                          key={`${t.id}-${idx}`}
                          index={displayIdx}
                          track={t}
                          active={currentSong?.id === t.id}
                          selected={isSelected}
                          liked={likedIds.has(t.id)}
                          downloaded={downloadedIds.has(t.id)}
                          downloading={downloadingIds.has(t.id)}
                          compact={compactRows}
                          showAlbum
                          onSelect={
                            editable && playlistSelectMode
                              ? () =>
                                  setPlaylistSelectedPos((prev) =>
                                    prev.includes(idx)
                                      ? prev.filter((x) => x !== idx)
                                      : [...prev, idx].sort((a, b) => a - b)
                                  )
                              : undefined
                          }
                          onPlay={() =>
                            playFromList(
                              indexed.map((item) => item.t),
                              displayIdx,
                              { context: plCtx }
                            )
                          }
                          onToggleLike={() => handleToggleLike(t)}
                          onOpenArtist={openArtist}
                          onOpenAlbum={openBrowse}
                          onDownload={() => handleDownload(t)}
                          onContextMenu={openTrackMenu}
                          onRemove={
                            editable
                              ? async () => {
                                  if (playlistRemovalRef.current) return;
                                  playlistRemovalRef.current = true; setPlaylistRemoving(true);
                                  const id = activePlaylist.summary.id;
                                  try {
                                    const nextTracks = await api.removePlaylistTrack(id, idx);
                                    setActivePlaylist(previous => previous?.summary.id === id ? {...previous, tracks:nextTracks} : previous);
                                    setPlaylists(await api.bootstrap().then((b) => b.playlists));
                                    setPlaylistSelectedPos([]);
                                  } catch (error) { showToast(String(error)); }
                                  finally { playlistRemovalRef.current = false; setPlaylistRemoving(false); }
                                }
                              : undefined
                          }
                        />
                      );
                    });
                  })()}
                </div>

                {activePlaylist.tracks.length > 0 && (
                  <div className="collection-footer">
                    {[
                      `${activePlaylist.tracks.length} songs`,
                      formatRuntimeSummary(activePlaylist.tracks),
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </div>
                )}
              </div>
            )}

            {tab === "browse" && browseDetail && (
              <div className="view-enter">
                <div className="detail-banner">
                  <div className="detail-banner-backdrop">
                  {(browseDetail.initialThumb ?? browseDetail.page?.thumbnail_url ??
                    browseDetail.page?.tracks[0]?.thumbnail_url) && (
                    <img
                      className="detail-banner-blur"
                      src={
                        upgradeThumbUrl(
                          browseDetail.initialThumb ?? browseDetail.page?.thumbnail_url ??
                            browseDetail.page?.tracks[0]?.thumbnail_url,
                          720
                        )!
                      }
                      alt=""
                      aria-hidden="true"
                    />
                  )}
                  <div className="detail-banner-scrim" />
                  </div>
                  <div className="detail-hero">
                    <button
                      type="button"
                      className="detail-cover-btn"
                      title="View full artwork"
                      onClick={() => {
                        const raw =
                          browseDetail.initialThumb ?? browseDetail.page?.thumbnail_url ??
                          browseDetail.page?.tracks[0]?.thumbnail_url;
                        if (raw) {
                          setArtworkLightbox({
                            url: upgradeThumbUrl(raw, 1200) || raw,
                            title: browseDetail.title,
                            subtitle: browseDetail.page?.subtitle ?? undefined,
                          });
                        }
                      }}
                    >
                      <CoverArt
                        src={
                          browseDetail.initialThumb ?? browseDetail.page?.thumbnail_url ??
                          browseDetail.page?.tracks[0]?.thumbnail_url
                        }
                        fallbackArtist={browseDetail.artist ?? ""}
                        title={browseDetail.title}
                        className="detail-cover"
                        sizePx={720}
                      />
                    </button>
                    <div className="detail-meta">
                      <span className="detail-kind">Collection</span>
                      <h1 className="hero-title">{browseDetail.title}</h1>
                      <p className="settings-desc">
                        {browseDetail.page?.subtitle ||
                          (browseDetail.page ? `${browseDetail.page.tracks.length} songs` : "Loading tracks")}
                      </p>
                      {browseDetail.page && browseDetail.page.tracks.length > 0 && (() => {
                        const brCtxId = `album:${browseDetail.browseId ?? browseDetail.title}`;
                        const isBrActive = effectiveContextId === brCtxId;
                        const isBrPlaying = isBrActive && effectivePlaying;
                        const brCtx: PlaybackContextRef = {
                          id: brCtxId,
                          kind: "album",
                          title: browseDetail.title,
                          subtitle:
                            browseDetail.artist ||
                            browseDetail.page?.subtitle ||
                            `${browseDetail.page.tracks.length} songs`,
                          cover:
                            browseDetail.initialThumb ?? browseDetail.page?.thumbnail_url ??
                            browseDetail.page.tracks[0]?.thumbnail_url ??
                            null,
                          browseId: browseDetail.browseId ?? null,
                          trackIds: browseDetail.page.tracks.map((tr) => tr.id),
                        };
                        return (
                          <div className="detail-actions">
                            <button
                              type="button"
                              className="hero-play-orb"
                              aria-label={isBrPlaying ? "Pause collection" : "Play collection"}
                              onClick={() => {
                                if (isBrActive) togglePlay();
                                else playFromList(browseDetail.page!.tracks, 0, { context: brCtx });
                              }}
                            >
                              {isBrPlaying ? (
                                <TransportPauseGlyph size={21} />
                              ) : (
                                <TransportPlayGlyph size={21} />
                              )}
                            </button>
                            <WarmTooltip label="Shuffle play">
                              <button
                                type="button"
                                className={`hero-action-orb${effectiveShuffled && isBrActive ? " is-active" : ""}`}
                                aria-label="Shuffle play"
                                onClick={() => playShuffled(browseDetail.page!.tracks, brCtx)}
                              >
                                <Shuffle size={16} />
                              </button>
                            </WarmTooltip>
                            <WarmTooltip label="Start radio">
                              <button
                                type="button"
                                className="hero-action-orb"
                                aria-label="Start radio"
                                onClick={() => startRadioFor(browseDetail.page!.tracks[0])}
                              >
                                <Radio size={16} />
                              </button>
                            </WarmTooltip>
                            {integrations?.ytm_signed_in && browseDetail.page.playlist_id && (
                              <WarmTooltip
                                label={browseDetail.page.is_saved ? "Saved in library" : "Save to library"}
                              >
                                <button
                                  type="button"
                                  className={`hero-action-orb${browseDetail.page.is_saved ? " is-active" : ""}`}
                                  aria-pressed={Boolean(browseDetail.page.is_saved)}
                                  aria-label={
                                    browseDetail.page.is_saved ? "Saved in library" : "Save to library"
                                  }
                                  onClick={async () => {
                                    const pid = browseDetail.page!.playlist_id!;
                                    const nextSaved = !browseDetail.page!.is_saved;
                                    try {
                                      await api.toggleSaveCollection(pid, nextSaved);
                                      setBrowseDetail((prev) =>
                                        prev && prev.page
                                          ? { ...prev, page: { ...prev.page, is_saved: nextSaved } }
                                          : prev
                                      );
                                      api.fetchYtmLibrary().then(setYtmLibrary).catch(() => {});
                                      showToast(
                                        nextSaved
                                          ? "Saved to YouTube Music library"
                                          : "Removed from YouTube Music library"
                                      );
                                    } catch (e) {
                                      showToast(String(e));
                                    }
                                  }}
                                >
                                  {browseDetail.page.is_saved ? <Check size={16} /> : <Bookmark size={16} />}
                                </button>
                              </WarmTooltip>
                            )}
                          </div>
                        );
                      })()}
                    </div>
                  </div>
                </div>

                {browseDetail.page && browseDetail.page.tracks.length > 0 && (
                  <>
                    <div className={`track-table-head${compactRows ? " compact" : ""}`}>
                      <span className="track-table-head-num">#</span>
                      <span className="track-table-head-spacer" />
                      <span className="track-table-head-title">Title</span>
                      <span className="track-table-head-album">Album</span>
                      <span className="track-table-head-actions" />
                      <span className="track-table-head-dur">Time</span>
                    </div>
                    <div className="track-list">
                      {browseDetail.page.tracks.map((t, idx) => (
                        <TrackRow
                          key={`${t.id}-${idx}`}
                          index={idx}
                          track={t}
                          active={currentSong?.id === t.id}
                          liked={likedIds.has(t.id)}
                          downloaded={downloadedIds.has(t.id)}
                          downloading={downloadingIds.has(t.id)}
                          compact={compactRows}
                          showAlbum
                          onPlay={() => playFromList(browseDetail.page!.tracks, idx, { context: {
                            id: `album:${browseDetail.browseId ?? browseDetail.title}`, kind: "album", title: browseDetail.title,
                            subtitle: browseDetail.page?.subtitle ?? "Album", cover: browseDetail.initialThumb ?? browseDetail.page?.thumbnail_url ?? null,
                            browseId: browseDetail.browseId, trackIds: browseDetail.page!.tracks.map((t) => t.id),
                          } })}
                          onToggleLike={() => handleToggleLike(t)}
                          onOpenArtist={openArtist}
                          onOpenAlbum={openBrowse}
                          onDownload={() => handleDownload(t)}
                          onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                          onContextMenu={openTrackMenu}
                        />
                      ))}
                    </div>
                    <div className="collection-footer" style={{ marginBottom: 28 }}>
                      {[
                        `${browseDetail.page.tracks.length} songs`,
                        formatRuntimeSummary(browseDetail.page.tracks),
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </div>
                  </>
                )}

                {browseDetail.page?.sections.map((sec, si) => (
                  <ShelfSection key={`bsec-${si}`} title={sec.title || "Related"} layout="carousel">
                    {sec.items.map((item, j) => {
                      const artistCard = isArtistCard(item);
                      return (
                        <ShelfCard
                          key={`${item.title}-${j}`}
                          title={item.title}
                          onContextMenu={(e) => openCollectionMenu(e, item)}
                          subtitle={item.subtitle}
                          coverUrl={item.thumbnail_url}
                          videoId={item.video_id}
                          fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                          round={artistCard}
                          artistFallback={artistCard}
                          sizePx={480}
                          onOpen={() => openShelfItem(item)}
                          onPlay={() => playShelfItem(item)}
                        />
                      );
                    })}
                  </ShelfSection>
                ))}

                {browseDetail.page?.continuation && (
                  <div style={{ marginTop: 18, display: "flex", justifyContent: "center" }}>
                    <button
                      type="button"
                      className="pill-btn"
                      disabled={busy}
                      onClick={async () => {
                        const tok = browseDetail.page?.continuation;
                        if (!tok) return;
                        setBusy(true);
                        try {
                          const more = await api.browseYtmContinuation(tok);
                          setBrowseDetail((prev) =>
                            prev && prev.page
                              ? {
                                  ...prev,
                                  page: {
                                    ...prev.page,
                                    tracks: [...prev.page.tracks, ...more.tracks],
                                    sections: [...prev.page.sections, ...more.sections],
                                    continuation: more.continuation ?? null,
                                  },
                                }
                              : prev
                          );
                        } catch (e) {
                          showToast(String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                    >
                      Load more
                    </button>
                  </div>
                )}
              </div>
            )}

            {tab === "artist" && artistView && (() => {
              const pfpSrc = artistView.page
                ? artistView.page.thumbnail_url ??
                  artistView.heroUrl ??
                  artistView.page.tracks[0]?.thumbnail_url ??
                  null
                : null;
              const bannerSrc =
                artistView.heroUrl ?? artistView.page?.thumbnail_url ?? null;
              const discography = (artistView.page?.sections ?? []).filter((section) => /album|single|release/i.test(section.title));
              const relatedShelves = (artistView.page?.sections ?? []).filter((section) => !discography.includes(section) && !/^(top |popular )?songs$/i.test(section.title));
              const releaseYear = (item: ShelfItem) => Number(item.subtitle.match(/\b(?:19|20)\d{2}\b/)?.[0] ?? 0);
              const latestRelease = discography.flatMap((section) => section.items).filter((item) => item.browse_id).sort((a,b) => releaseYear(b) - releaseYear(a))[0] ?? null;
              const allArtistTracks = artistView.page?.tracks ?? [];
              const artCtxId = `artist:${artistView.browseId ?? artistView.name}`;
              const isArtActive =
                effectiveContextId === artCtxId ||
                Boolean(
                  currentSong &&
                    currentSong.artist.toLowerCase().includes(artistView.name.toLowerCase())
                );
              const isArtPlaying = isArtActive && effectivePlaying;
              const artCtx: PlaybackContextRef = {
                id: artCtxId,
                kind: "artist",
                title: artistView.name,
                subtitle: artistView.page?.subscriber_count || "Artist",
                cover: pfpSrc,
                browseId: artistView.browseId ?? null,
                artistName: artistView.name,
                trackIds: allArtistTracks.map((tr) => tr.id),
              };

              return (
                <div className="view-enter artist-editorial-page">
                  <div className="artist-mobile-hero">
                    {bannerSrc && (
                      <img
                        className="artist-mobile-banner"
                        src={upgradeThumbUrl(bannerSrc, 1200) || bannerSrc}
                        alt=""
                        aria-hidden="true"
                      />
                    )}
                    <div className="artist-mobile-fade" />
                    <div className="artist-hero-rings" aria-hidden="true" />
                    <div className="artist-mobile-center">
                      <div className="artist-kicker-row">
                        <span className="artist-verified-kicker">Artist</span>
                        {artistView.page?.subscriber_count && (
                          <span className="artist-sub-kicker">
                            · {artistView.page.subscriber_count}
                          </span>
                        )}
                      </div>

                      <div className="artist-identity-lockup">
                        <button
                          type="button"
                          className="artist-pfp-btn"
                          title="View portrait"
                          onClick={() => {
                            if (pfpSrc) {
                              setArtworkLightbox({
                                url: upgradeThumbUrl(pfpSrc, 1200) || pfpSrc,
                                title: artistView.name,
                                subtitle: artistView.page?.subscriber_count ?? "Artist",
                              });
                            }
                          }}
                        >
                          <CoverArt
                            src={pfpSrc}
                            title={artistView.name}
                            className="artist-center-pfp"
                            round
                            artistFallback
                            sizePx={640}
                          />
                        </button>
                        <div className="artist-title-stack">
                          <h1 className="artist-center-name">{artistView.name}</h1>
                        </div>
                      </div>

                      {allArtistTracks.length > 0 && (
                        <div className="artist-hero-bubbles">
                          <button
                            type="button"
                            className="hero-play-orb"
                            title={isArtPlaying ? "Pause artist" : "Play top songs"}
                            aria-label={isArtPlaying ? "Pause artist" : "Play top songs"}
                            onClick={() => {
                              if (isArtActive) togglePlay();
                              else playFromList(allArtistTracks, 0, { context: artCtx });
                            }}
                          >
                            {isArtPlaying ? (
                              <TransportPauseGlyph size={22} />
                            ) : (
                              <TransportPlayGlyph size={22} />
                            )}
                          </button>
                          <WarmTooltip label="Shuffle artist">
                            <button
                              type="button"
                              className={`hero-action-orb${effectiveShuffled && isArtActive ? " is-active" : ""}`}
                              aria-pressed={effectiveShuffled && isArtActive}
                              aria-label="Shuffle artist"
                              onClick={() => playShuffled(allArtistTracks, artCtx)}
                            >
                              <Shuffle size={17} />
                            </button>
                          </WarmTooltip>
                          <WarmTooltip label="Artist radio">
                            <button
                              type="button"
                              className="hero-action-orb"
                              aria-label="Artist radio"
                              onClick={() => startRadioFor(allArtistTracks[0])}
                            >
                              <Radio size={17} />
                            </button>
                          </WarmTooltip>
                          {artistView.browseId && (
                            <button type="button" className={`artist-subscribe-pill${followedArtists.some((a) => a.browse_id === artistView.browseId) ? " is-subscribed" : ""}`}
                              aria-pressed={followedArtists.some((a) => a.browse_id === artistView.browseId)}
                              onClick={async () => {
                                const id = artistView.browseId!;
                                const following = followedArtists.some((a) => a.browse_id === id);
                                try {
                                  const known = artistView.page?.sections.filter((sec) => /album|single|release/i.test(sec.title)).flatMap((sec) => sec.items.map((i) => i.browse_id).filter((v): v is string => Boolean(v))) ?? [];
                                  setFollowedArtists(following ? await api.unfollowArtist(id) : await api.followArtist(id, artistView.name, pfpSrc, known));
                                  if (integrations?.ytm_signed_in) api.toggleSubscribeArtist(artistView.page?.channel_id ?? id, !following).catch(() => {});
                                  showToast(following ? `Unfollowed ${artistView.name}` : `Following ${artistView.name}`);
                                } catch (error) { showToast(String(error)); }
                              }}>{followedArtists.some((a) => a.browse_id === artistView.browseId) ? "Following" : "Follow"}</button>
                          )}
                        </div>
                      )}
                    </div>
                  </div>

                  {/* Asymmetric 2-Column Editorial Stage: Popular Tracks + Spotlight Release */}
                  {(allArtistTracks.length > 0 || (latestRelease && latestRelease.browse_id)) && (
                    <section className="section-block artist-primary-grid">
                      {allArtistTracks.length > 0 && (
                        <div className="artist-popular-col">
                          <div className="metal-section-head">
                            <h2 className="section-heading">Popular</h2>
                            <span className="metal-section-rule" />
                          </div>
                          <div className="track-list">
                            {allArtistTracks.slice(0, 6).map((t, idx) => (
                              <TrackRow
                                key={`${t.id}-${idx}`}
                                index={idx}
                                track={t}
                                active={currentSong?.id === t.id}
                                liked={likedIds.has(t.id)}
                                downloaded={downloadedIds.has(t.id)}
                                downloading={downloadingIds.has(t.id)}
                                compact={compactRows}
                                playCount={artistView.page?.track_play_counts?.[t.id] ?? null}
                                onPlay={() =>
                                  playFromList(allArtistTracks, idx, { context: artCtx })
                                }
                                onToggleLike={() => handleToggleLike(t)}
                                onOpenArtist={openArtist}
                                onOpenAlbum={openBrowse}
                                onDownload={() => handleDownload(t)}
                                onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                                onContextMenu={openTrackMenu}
                              />
                            ))}
                          </div>
                        </div>
                      )}

                      {latestRelease && latestRelease.browse_id && (
                        <div className="artist-spotlight-col">
                          <div className="metal-section-head">
                            <h2 className="section-heading">Latest release</h2>
                            <span className="metal-section-rule" />
                          </div>
                          <div
                            role="button"
                            tabIndex={0}
                            className="artist-spotlight-card"
                            onClick={() => openBrowse(latestRelease.title, latestRelease.browse_id!, latestRelease.params, latestRelease.playlist_id, latestRelease.thumbnail_url, cleanShelfArtist(latestRelease.subtitle))}
                            onKeyDown={(e) => {
                              if (e.key === "Enter" || e.key === " ") {
                                e.preventDefault();
                                openBrowse(latestRelease.title, latestRelease.browse_id!, latestRelease.params, latestRelease.playlist_id, latestRelease.thumbnail_url, cleanShelfArtist(latestRelease.subtitle));
                              }
                            }}
                          >
                            <CoverArt
                              src={latestRelease.thumbnail_url}
                              fallbackArtist={artistView.name}
                              title={latestRelease.title}
                              className="artist-spotlight-art"
                              sizePx={480}
                            />
                            <div className="artist-spotlight-body">
                              <span className="artist-spotlight-kicker">
                                {latestRelease.subtitle || "Featured Release"}
                              </span>
                              <div className="artist-spotlight-title">{latestRelease.title}</div>
                              <div className="artist-spotlight-cta">
                                <span>Open release</span>
                              </div>
                            </div>
                          </div>
                        </div>
                      )}
                    </section>
                  )}

                  {/* Discography & Related Artists Carousels */}
                  {[...discography, ...relatedShelves].map((sec, i) => (
                    <ShelfSection
                      key={`${sec.title}-${i}`}
                      title={sec.title || "Discography"}
                      layout="carousel"
                    >
                      {(discography.includes(sec) ? [...sec.items].sort((a,b) => releaseYear(b) - releaseYear(a)) : sec.items).map((item, j) => {
                        const isArtistItem = isArtistCard(item);
                        return (
                          <ShelfCard
                            key={`${item.title}-${j}`}
                            title={item.title}
                          onContextMenu={(e) => openCollectionMenu(e, item, artistView.name)}
                            subtitle={item.subtitle}
                            coverUrl={item.thumbnail_url}
                            videoId={item.video_id}
                            fallbackArtist={artistView.name}
                            round={isArtistItem}
                            artistFallback={isArtistItem}
                            sizePx={480}
                            onOpen={() => openShelfItem(item, artistView.name)}
                            onPlay={() => playShelfItem(item, artistView.name)}
                          />
                        );
                      })}
                    </ShelfSection>
                  ))}

                  {artistView.page?.subtitle && (
                    <section className="section-block">
                      <div className="metal-section-head">
                        <h2 className="section-heading">About {artistView.name}</h2>
                        <span className="metal-section-rule" />
                      </div>
                      <div className="artist-bio-panel">
                        <div className="artist-bio-heading"><CoverArt src={pfpSrc} title={artistView.name} round artistFallback className="artist-bio-portrait" />{artistView.name}</div>
                        <p className={`artist-bio-copy${!artistBioExpanded && artistView.page.subtitle.length > 320 ? " is-clamped" : ""}`}>{artistView.page.subtitle}</p>
                        {artistView.page.subtitle.length > 320 && <button type="button" className="pill-btn" aria-expanded={artistBioExpanded} onClick={() => setArtistBioExpanded((v) => !v)}>{artistBioExpanded ? "Show less" : "Read more"}</button>}
                      </div>
                    </section>
                  )}
                </div>
              );
            })()}

            {tab === "spotify" && (() => {
              const folderNames = Array.from(
                new Set(
                  spotifySyncs
                    .map((s) => s.folder_name?.trim())
                    .filter((f): f is string => Boolean(f))
                )
              );
              const filteredSpotifySyncs = spotifySyncs.filter((s) => {
                if (spotifyFolderFilter === "all") return true;
                if (spotifyFolderFilter === "__created__") {
                  return isRegularSpotifyPlaylist(s);
                }
                return (s.folder_name ?? "") === spotifyFolderFilter;
              });
              return (
                <div className="view-enter">
                  <PageHeader title="Your library" tabs={libraryNavigation} actions={<>
                    {integrations?.spotify_connected ? (
                      <button
                        type="button"
                        className="pill-btn primary"
                        disabled={spotifySyncTarget !== null}
                        onClick={syncAllSpotify}
                      >
                        <RefreshCw size={14} className={spotifySyncTarget === "all" ? "spin" : undefined} />
                        <span>Sync</span>
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="pill-btn primary"
                        onClick={() => api.openSpotifyLogin()}
                      >
                        Connect Spotify account
                      </button>
                    )}
                  </>}/>

                  {spotifySyncProgress && (
                    <div
                      className="settings-group"
                      style={{ marginBottom: 18, padding: "12px 16px" }}
                    >
                      <div className="settings-title">
                        Syncing {spotifySyncProgress.current} ({spotifySyncProgress.index} of{" "}
                        {spotifySyncProgress.count})
                      </div>
                      <div
                        style={{
                          height: 4,
                          marginTop: 8,
                          borderRadius: 99,
                          background: "rgba(255,255,255,0.1)",
                          overflow: "hidden",
                        }}
                      >
                        <div
                          style={{
                            height: "100%",
                            width: `${Math.min(
                              100,
                              Math.round(
                                (spotifySyncProgress.index /
                                  Math.max(1, spotifySyncProgress.count)) *
                                  100
                              )
                            )}%`,
                            background: "var(--accent, #fff)",
                            transition: "width 200ms ease",
                          }}
                        />
                      </div>
                    </div>
                  )}

                  {spotifyMixes.length > 0 && (
                    <section className="section-block">
                      <h2 className="section-heading">Your Spotify mixes</h2>
                      <div className="shelf-grid">
                        {spotifyMixes.map((mix) => (
                          <ShelfCard
                            key={mix.id}
                            title={mix.title}
                            subtitle={mix.description || "Personalized mix"}
                            coverUrl={mix.cover_url}
                            sizePx={480}
                            onOpen={() => openSpotifyMixOrPlaylist(mix)}
                          onContextMenu={(e) => {
                            const link = spotifySyncs.find((s) => s.id === mix.id || s.source_url.includes(mix.id));
                            const p = playlists.find((p) => p.id === link?.local_playlist_id);
                            if (p) openPlaylistContextMenu(e, p);
                            else {
                              e.preventDefault(); e.stopPropagation();
                              setCollectionMenu({ x: e.clientX, y: e.clientY, title: mix.title, coverUrl: mix.cover_url,
                                onOpen: () => void openSpotifyMixOrPlaylist(mix),
                                onCopyLink: () => void navigator.clipboard.writeText(`https://open.spotify.com/playlist/${mix.id}`).then(() => showToast("Copied link")),
                              });
                            }
                          }}
                          />
                        ))}
                      </div>
                    </section>
                  )}

                  <form
                    onSubmit={async (e) => {
                      e.preventDefault();
                      if (!spotifyUrlDraft.trim()) return;
                      if (!beginSpotifySync("url")) return;
                      try {
                        const res = await api.syncSpotifyPlaylist(spotifyUrlDraft, true);
                        setSpotifySyncs((prev) => [
                          ...prev.filter((x) => x.id !== res.link.id),
                          res.link,
                        ]);
                        setSpotifyUrlDraft("");
                        await openLocalPlaylistById(res.link.local_playlist_id, {
                          name: res.link.title,
                          cover_url: res.link.cover_url,
                          source: "spotify",
                          folder_name: res.link.folder_name,
                          owner_name: res.link.owner_name,
                        });
                        showToast(`Synced ${res.matched_tracks.length} of ${res.source_count} tracks`);
                      } catch (err) {
                        showToast(String(err));
                      } finally {
                        endSpotifySync();
                      }
                    }}
                    className="inline-form"
                  >
                    <input
                      className="field-input"
                      placeholder="Or paste any public Spotify playlist URL"
                      value={spotifyUrlDraft}
                      onChange={(e) => setSpotifyUrlDraft(e.target.value)}
                    />
                    <button type="submit" className="pill-btn primary" disabled={spotifySyncTarget !== null} aria-label="Sync Spotify playlist from URL">
                      <RefreshCw size={14} className={spotifySyncTarget === "url" ? "spin" : undefined} />
                      <span>Sync</span>
                    </button>
                  </form>

                  {(folderNames.length > 0 || spotifySyncs.length > 0) && (
                    <div className="chip-row" style={{ marginBottom: 16 }}>
                      <button
                        type="button"
                        className={`chip${spotifyFolderFilter === "all" ? " active" : ""}`}
                        onClick={() => setSpotifyFolderFilter("all")}
                      >
                        All ({spotifySyncs.length})
                      </button>
                      <button
                        type="button"
                        className={`chip${spotifyFolderFilter === "__created__" ? " active" : ""}`}
                        onClick={() => setSpotifyFolderFilter("__created__")}
                      >
                        Created & Liked
                      </button>
                      {folderNames.map((fname) => (
                        <button
                          key={fname}
                          type="button"
                          className={`chip${spotifyFolderFilter === fname ? " active" : ""}`}
                          onClick={() => setSpotifyFolderFilter(fname)}
                        >
                          {fname}
                        </button>
                      ))}
                    </div>
                  )}

                  {filteredSpotifySyncs.length === 0 ? (
                    <EmptyState icon={<Library size={28}/>} title={spotifySyncs.length ? "No playlists in this filter" : "Connect your Spotify library"} description={spotifySyncs.length ? "Choose another collection to see more playlists." : "Connect Spotify or paste a playlist link to sync your music."} action={spotifySyncs.length?<button type="button" className="pill-btn" onClick={()=>setSpotifyFolderFilter("all")}>Show all playlists</button>:undefined}/>
                  ) : (
                    <div className="shelf-grid">
                      {filteredSpotifySyncs.map((s) => (
                        <ShelfCard
                          key={s.id}
                          onContextMenu={(e) => { const p = playlists.find((p) => p.id === s.local_playlist_id); if (p) openPlaylistContextMenu(e, p); }}
                          title={s.title}
                          subtitle={[
                            s.source_count && s.source_count > s.track_count ? `${s.track_count} of ${s.source_count} songs` : `${s.track_count} songs`,
                            s.folder_name,
                            s.owner_name ? `by ${s.owner_name}` : null,
                          ]
                            .filter(Boolean)
                            .join(" · ")}
                          coverUrl={s.cover_url}
                          active={effectiveContextId === `playlist:${s.local_playlist_id}`}
                          playing={effectivePlaying}
                          sizePx={480}
                          onOpen={() =>
                            openLocalPlaylistById(s.local_playlist_id, {
                              name: s.title,
                              cover_url: s.cover_url,
                              source: "spotify",
                              folder_name: s.folder_name,
                              owner_name: s.owner_name,
                            })
                          }
                          onPlay={() =>
                            api.getPlaylistTracks(s.local_playlist_id).then((ts) => {
                              if (ts.length > 0) {
                                playFromList(ts, 0, {
                                  context: {
                                    id: `playlist:${s.local_playlist_id}`,
                                    kind: "playlist",
                                    title: s.title,
                                    subtitle: `${ts.length} songs`,
                                    cover: s.cover_url || ts[0]?.thumbnail_url || null,
                                    playlistId: s.local_playlist_id,
                                    trackIds: ts.map((t) => t.id),
                                  },
                                });
                              }
                            })
                          }
                          onTogglePlay={togglePlay}
                          cornerTools={
                            <>
                              <WarmTooltip label="Sync now" placement="bottom">
                                <button
                                  type="button"
                                  className="shelf-corner-btn shelf-sync-btn"
                                  aria-label={`Sync ${s.title}`}
                                  disabled={spotifySyncTarget !== null}
                                  onClick={async () => {
                                    if (!beginSpotifySync(s.id)) return;
                                    showToast(`Syncing ${s.title}`);
                                    try {
                                      const res = await api.syncSpotifyPlaylist(s.source_url, true);
                                      setSpotifySyncs((prev) => [
                                        ...prev.filter((x) => x.id !== res.link.id),
                                        res.link,
                                      ]);
                                      setPlaylists(await api.bootstrap().then((b) => b.playlists));
                                      showToast(`Synced ${res.matched_tracks.length} of ${res.source_count} tracks`);
                                    } catch (err) {
                                      showToast(String(err));
                                    } finally {
                                      endSpotifySync();
                                    }
                                  }}
                                >
                                  <RefreshCw size={13} className={spotifySyncTarget === s.id ? "spin" : undefined} /><span>Sync</span>
                                </button>
                              </WarmTooltip>
                              <HoldButton
                                size="sm"
                                radius={999}
                                holdTime={600}
                                doneLabel=""
                                title="Hold to remove sync"
                                icon={<Trash2 size={12} />}
                                doneIcon={<Check size={12} />}
                                onHold={async () => setSpotifySyncs(await api.removeSpotifySync(s.id))}
                              >
                                {""}
                              </HoldButton>
                            </>
                          }
                        />
                      ))}
                    </div>
                  )}
                </div>
              );
            })()}

            {tab === "releases" && (
              <div className="view-enter">
                <ReleasesView
                  navigation={exploreNavigation}
                  followed={followedArtists}
                  onFollowedChange={setFollowedArtists}
                  subscriptions={ytmLibrary?.artists ?? []}
                  onOpenArtist={openArtist}
                  onPlayArtist={(item)=>void playShelfItem(item)}
                  onOpenBrowse={openBrowse}
                  onNotify={showToast}
                />
              </div>
            )}

            {tab === "subsonic" && (
              <SubsonicView onPlayList={playFromList} onNotify={showToast} />
            )}

            {tab === "settings" && config && (
              <SettingsView
                onOpenSubsonic={() => navigate("subsonic")}
                config={config}
                integrations={integrations}
                profile={profile}
                hardwareSampleRateHz={engineRef.current?.getSampleRateHz() ?? null}
                onUpdateConfig={updateCfg}
                onRefreshIntegrations={refreshIntegrations}
                onSyncSpotify={syncAllSpotify}
                spotifySyncTarget={spotifySyncTarget}
                onNotify={showToast}
                connectView={connectView}
                syncStatus={syncStatus}
                activeConnectTargetId={remoteStateParsed?.dev.id ?? null}
                currentQueue={queue.map((t) => ({
                  id: t.id,
                  title: t.title,
                  artist: t.artist,
                  thumb: t.thumbnail_url ?? null,
                  length: t.duration_text ?? null,
                  album: t.album_name ?? null,
                }))}
                currentIndex={queueIndex}
                positionMs={Math.round(currentSec * 1000)}
                playing={playing}
                onSelectLocalTarget={handleSelectLocalTarget}
                onSelectRemoteTarget={handleSelectRemoteTarget}
                onPullFromDevice={pullPlaybackFromDevice}
                onTransferredAway={handleTransferredAway}
                onRefreshConnect={async () => {
                  const [cv, ss] = await Promise.allSettled([
                    api.connectGetView(),
                    api.getSyncStatus(),
                  ]);
                  if (cv.status === "fulfilled") setConnectView(cv.value);
                  if (ss.status === "fulfilled") setSyncStatus(ss.value);
                }}
                onBackupRestored={async () => {
                  const boot = await api.bootstrap();
                  setConfig(boot.config);
                  setChartsCountry(boot.config.country_code || "US");
                  setPlaylists(boot.playlists);
                  setLikedIds(new Set(boot.liked_ids));
                  setRecent(boot.recent);
                  setSpotifySyncs(boot.spotify_syncs);
                  const [foldersRes, followedRes] = await Promise.allSettled([
                    api.listPlaylistFolders(),
                    api.listFollowedArtists(),
                  ]);
                  if (foldersRes.status === "fulfilled") setPlaylistFolders(foldersRes.value);
                  if (followedRes.status === "fulfilled") setFollowedArtists(followedRes.value);
                  void refreshListening();
                }}
              />
            )}
          </div>
        </main>

        <AnimatePresence initial={false}>
        {inspectorOpen && (
          <motion.div className="right-panel-shell" key="right-panel" initial={{ width: 0, opacity: 0 }} animate={{ width: 392, opacity: 1 }} exit={{ width: 0, opacity: 0 }} transition={reducedMotion ? {duration:0} : {duration:.26,ease:[.22,1,.36,1]}}>
            <div className="right-panel-inner">
            {panelKind === "together" ? <aside className="inspector-pane together-inspector"><div className="inspector-head together-inspector-head"><div><UsersRound size={19}/><h2>Listen together</h2></div><button type="button" className="icon-btn" aria-label="Close Listen Together" onClick={()=>setInspectorOpen(false)}><X size={17}/></button></div><div className="inspector-scroll"><TogetherView compact profileName={profile?.name} room={roomView} starting={roomStarting} session={roomRef.current} picksPlayNow={roomPicksPlayNow} onPicksPlayNow={(value)=>{setRoomPicksPlayNow(value);localStorage.setItem("sonora:room-picks-play-now",value?"on":"off");}} onStart={startRoom} onLeave={leaveRoom}/></div></aside> : <InspectorPane
            tab={inspectorTab}
            onTabChange={setInspectorTab}
            onClose={() => setInspectorOpen(false)}
            queue={effectiveQueue}
            queueIndex={effectiveQueueIndex}
            recent={recent}
            currentSong={currentSong}
            playing={effectivePlaying}
            engine={remoteStateParsed ? null : engineRef.current}
            nativeAudioActive={!remoteStateParsed && nativeAudioActive}
            playbackRate={config?.playback_speed ?? 1}
            positionMs={effectiveCurrentSec * 1000}
            durationMs={effectiveDurationSec > 0 ? effectiveDurationSec * 1000 : undefined}
            lyrics={lyrics}
            lyricsLoading={lyricsLoading}
            clockReady={Boolean(remoteStateParsed) || audioReady}
            autoPlayRadio={config?.auto_play_radio ?? true}
            onToggleAutoPlay={() => updateCfg({ auto_play_radio: !(config?.auto_play_radio ?? true) })}
            onSelectIndex={(idx) => void selectQueueIndex(idx)}
            onPlayHistoryIndex={(idx) =>
              void playFromList(
                recent.map((r) => r.track),
                idx,
                { context: null }
              )
            }
            onMoveQueue={moveQueueItem}
            onRemoveQueue={removeQueueItem}
            onClearQueue={clearUpcoming}
            onSaveQueuePlaylist={saveQueuePlaylist}
            onSeekMs={(ms) => seekSecSynced(ms / 1000)}
            onOpenArtist={openArtist}
            onContextMenu={openTrackMenu}
          />}
          </div></motion.div>
        )}
        </AnimatePresence>
      </div>

      {/* Bottom Desktop Player Dock */}
      <footer
        className={`player-dock${remoteStateParsed ? " is-remote-target" : ""}`}
        onContextMenu={(e) => {
          e.preventDefault();
          if (!currentSong || activeRadio) return;
          setCtxMenu({
            track: currentSong,
            x: e.clientX,
            y: e.clientY,
            liked: currentLiked,
            downloaded: downloadedIds.has(currentSong.id),
            playerMenu: {
              playing: effectivePlaying,
              onTogglePlay: togglePlay,
              onOpenFullscreen: () => setFullscreenOpen(true),
              onOpenSignalPath: () => setSignalPathOpen(true),
              onOpenDevices: () => setConnectPopoverOpen(true),
            },
          });
        }}
      >
        <div className="dock-left">
          {activeRadio ? (
            <>
              <div className="dock-cover" style={{ display: "grid", placeItems: "center" }}>
                {activeRadio.favicon ? (
                  <img className="dock-cover" src={activeRadio.favicon} alt="" />
                ) : (
                  <Radio size={18} />
                )}
              </div>
              <div className="dock-meta">
                <div className="dock-title-row">
                  <div className="dock-title">{activeRadio.name}</div>
                  <span className="audio-tier-tag">LIVE</span>
                </div>
                <div className="dock-artist">{activeRadio.country || "Live radio"}</div>
              </div>
            </>
          ) : currentSong ? (
            <>
              <button
                type="button"
                className="dock-cover-btn"
                onClick={() => setFullscreenOpen(true)}
                title="Open fullscreen player"
              >
                <CoverArt
                  src={currentSong.thumbnail_url}
                  videoId={currentSong.id}
                  fallbackArtist={currentSong.artist}
                  title={currentSong.title}
                  className="dock-cover"
                  sizePx={240}
                />
              </button>
              <div className="dock-meta">
                <div className="dock-title-row">
                  <div className="dock-title" onClick={() => setFullscreenOpen(true)}>
                    {currentSong.title}
                  </div>
                  {remoteStateParsed ? (
                    <button
                      type="button"
                      className="audio-tier-tag is-remote"
                      onClick={() => setConnectPopoverOpen(true)}
                      title={`Playing on ${remoteStateParsed.dev.name}`}
                    >
                      <Smartphone size={10} />
                      <span>{remoteStateParsed.dev.name}</span>
                    </button>
                  ) : (
                    streamInfo && (
                      <button
                        type="button"
                        className={`audio-tier-tag${streamInfo.lossless ? " is-lossless" : ""}`}
                        onClick={() => setSignalPathOpen(true)}
                        title="Inspect audio signal path"
                      >
                        {streamInfo.lossless && <LosslessWaveMark size={11} />}
                        <span>
                          {streamInfo.lossless
                            ? "Lossless"
                            : streamInfo.offline
                              ? "Offline"
                              : streamInfo.source_label.startsWith("LIVE") || streamInfo.mime_type.toLowerCase().includes("mpegurl")
                                ? "Live"
                                : "Hi-Res"}
                        </span>
                      </button>
                    )
                  )}
                </div>
                <div className="dock-artist">
                  <ArtistLinks
                    artist={currentSong.artist}
                    artistId={currentSong.artist_id}
                    onOpenArtist={openArtist}
                  />
                </div>
              </div>
              <div className="dock-left-actions">
                <WarmTooltip label={currentLiked ? "Remove from Liked" : "Save to Liked"}>
                  <PulseHeart
                    liked={currentLiked}
                    onToggle={() => handleToggleLike(currentSong)}
                    size={18}
                    compactInline
                    label={currentLiked ? "Unlike" : "Like"}
                  />
                </WarmTooltip>
                <WarmTooltip label="Add to playlist">
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => setPlaylistPickerTrack(currentSong)}
                    aria-label="Add to playlist"
                  >
                    <ListPlus size={17} />
                  </button>
                </WarmTooltip>
              </div>
            </>
          ) : (
            <div style={{ display: "flex", alignItems: "center", gap: 10, color: "#343941" }}>
              <Music size={16} />
              <span style={{ fontSize: 13 }}>Select a track to play</span>
            </div>
          )}
        </div>

        <div className="dock-center">
          <div className="dock-transport">
            <WarmTooltip label={effectiveShuffled ? "Disable shuffle" : "Shuffle"}>
              <button
                type="button"
                className={`icon-btn${effectiveShuffled ? " lit" : ""}`}
                aria-pressed={effectiveShuffled}
                onClick={toggleShuffle}
                aria-label="Shuffle"
              >
                <Shuffle size={17} />
              </button>
            </WarmTooltip>
            <WarmTooltip label="Previous">
              <button
                type="button"
                className="dock-transport-glyph-btn"
                onClick={() => stepQueue(-1)}
                aria-label="Previous"
              >
                <TransportPrevGlyph size={22} />
              </button>
            </WarmTooltip>
            <WarmTooltip label={effectiveBuffering ? "Buffering, pause" : playbackError && !remoteStateParsed ? "Retry playback" : effectivePlaying ? "Pause" : "Play"}>
              <button
                type="button"
                className={`dock-transport-play-btn${effectiveBuffering ? " transport-buffering" : ""}`}
                onClick={togglePlay}
                aria-label={effectiveBuffering ? "Pause buffering track" : playbackError && !remoteStateParsed ? "Retry playback" : effectivePlaying ? "Pause" : "Play"}
              >
                {playbackError && !remoteStateParsed ? <RefreshCw size={23}/> : effectivePlaying ? (
                  <TransportPauseGlyph size={26} />
                ) : (
                  <TransportPlayGlyph size={26} />
                )}
              </button>
            </WarmTooltip>
            <WarmTooltip label="Next">
              <button
                type="button"
                className="dock-transport-glyph-btn"
                onClick={() => stepQueue(1)}
                aria-label="Next"
              >
                <TransportNextGlyph size={22} />
              </button>
            </WarmTooltip>
            <WarmTooltip label={`Repeat: ${effectiveRepeatMode}`}>
              <button
                type="button"
                className={`icon-btn${effectiveRepeatMode !== "off" ? " lit" : ""}`}
                aria-pressed={effectiveRepeatMode !== "off"}
                onClick={cycleRepeat}
                aria-label={`Repeat: ${effectiveRepeatMode}`}
              >
                {effectiveRepeatMode === "one" ? <Repeat1 size={17} /> : <Repeat size={17} />}
              </button>
            </WarmTooltip>
          </div>

          <div className="dock-scrub">
            {activeRadio ? <span className="live-broadcast-indicator"><span/> Live broadcast</span> : <>
            <span className="scrub-time">{formatDuration(scrubPreviewSec ?? effectiveCurrentSec)}</span>
            <ElasticSlider
              ariaLabel="Playback position"
              formatValueBubble={formatDuration}
              min={0}
              max={effectiveDurationSec > 0 ? effectiveDurationSec : 1}
              step={0.25}
              value={Math.min(effectiveCurrentSec, effectiveDurationSec || 1)}
              disabled={!currentSong || effectiveDurationSec <= 0}
              playing={effectivePlaying}
              commitOnRelease
              onPreviewChange={(v) => {
                isScrubbingRef.current = v !== null;
                setScrubPreviewSec(v);
              }}
              onChange={(val) => {
                isScrubbingRef.current = false;
                setScrubPreviewSec(null);
                seekSecSynced(val);
              }}
            />
            <span className="scrub-time">{formatDuration(effectiveDurationSec)}</span>
            </>}
          </div>
        </div>

        <div className="dock-right">
          <div className="dock-tool-cluster">
            <WarmTooltip label="Lyrics">
              <button
                type="button"
                className={`icon-btn${inspectorOpen && panelKind === "inspector" && inspectorTab === "lyrics" ? " lit" : ""}`}
                aria-pressed={inspectorOpen && panelKind === "inspector" && inspectorTab === "lyrics"}
                aria-label="Lyrics"
                onClick={() => {
                  setInspectorTab("lyrics");
                  setInspectorOpen((o) => (panelKind === "inspector" && inspectorTab === "lyrics" ? !o : true));
                  setPanelKind("inspector");
                }}
              >
                <Mic2 size={17} />
              </button>
            </WarmTooltip>

            <WarmTooltip label="Sound & equalizer">
              <button
                type="button"
                className={`icon-btn${eqPopoverOpen ? " lit" : ""}`}
                aria-pressed={eqPopoverOpen}
                aria-label="Sound & equalizer"
                onClick={() => setEqPopoverOpen((o) => !o)}
              >
                <SlidersHorizontal size={17} />
              </button>
            </WarmTooltip>

            <WarmTooltip label={sleepEndAt ? "Sleep timer active" : "Sleep timer"}>
              <button
                type="button"
                className={`icon-btn${sleepEndAt ? " lit" : ""}`}
                aria-pressed={Boolean(sleepEndAt)}
                aria-label="Sleep timer"
                onClick={() => setSleepPopoverOpen((o) => !o)}
              >
                <Moon size={17} />
              </button>
            </WarmTooltip>

            <WarmTooltip
              label={
                remoteStateParsed
                  ? `Listening on ${remoteStateParsed.dev.name}`
                  : "Connect to a device"
              }
            >
              <button
                type="button"
                className={`icon-btn dock-connect-btn${connectPopoverOpen || Boolean(remoteStateParsed) ? " lit" : ""}`}
                aria-pressed={connectPopoverOpen || Boolean(remoteStateParsed)}
                aria-label="Connect to a device"
                onClick={() => setConnectPopoverOpen((o) => !o)}
              >
                <Smartphone size={17} />
                {connectView && connectView.devices.length > 0 && (
                  <span className="dock-connect-dot" />
                )}
              </button>
            </WarmTooltip>
          </div>

          <span className="dock-right-divider" aria-hidden="true" />

          <div className="volume-wrap">
            <WarmTooltip label={effectiveMuted ? "Unmute" : "Mute"}>
              <button
                type="button"
                className={`icon-btn${effectiveMuted ? " lit" : ""}`}
                aria-pressed={effectiveMuted}
                onClick={toggleMute}
                aria-label={effectiveMuted ? "Unmute" : "Mute"}
              >
                {effectiveMuted ? <VolumeX size={17} /> : <Volume2 size={17} />}
              </button>
            </WarmTooltip>
            <ElasticSlider
              ariaLabel="Volume"
              min={0}
              max={100}
              step={1}
              wheelControl
              formatValueBubble={(v) => `${Math.round(v)}%`}
              value={Math.round(remoteStateParsed ? effectiveVolume : volume)}
              onChange={(v) => {
                applyVolume01(Math.round(v) / 100);
              }}
            />
          </div>

          {currentSong && (
            <WarmTooltip label="Fullscreen player">
              <button
                type="button"
                className={`icon-btn${fullscreenOpen ? " lit" : ""}`}
                aria-pressed={fullscreenOpen}
                aria-label="Fullscreen player"
                onClick={() => setFullscreenOpen(true)}
              >
                <Maximize2 size={17} />
              </button>
            </WarmTooltip>
          )}
        </div>
      </footer>

      {/* Immersive Fullscreen Player */}
      <AnimatePresence initial={false}>
      {fullscreenOpen && !activeRadio && currentSong && config && (
        <FullscreenPlayer key="fullscreen-player"
          song={currentSong}
          playing={effectivePlaying}
          buffering={effectiveBuffering}
          playbackFailed={Boolean(playbackError && !remoteStateParsed)}
          liked={currentLiked}
          downloaded={downloadedIds.has(currentSong.id)}
          shuffled={effectiveShuffled}
          repeatMode={effectiveRepeatMode}
          currentSec={effectiveCurrentSec}
          durationSec={effectiveDurationSec}
          volume={remoteStateParsed ? effectiveVolume : volume}
          muted={effectiveMuted}
          engine={remoteStateParsed ? null : engineRef.current}
          nativeAudioActive={!remoteStateParsed && nativeAudioActive}
          streamInfo={streamInfo}
          onOpenSignalPath={() => setSignalPathOpen(true)}
          lyrics={lyrics}
          lyricsLoading={lyricsLoading}
          clockReady={Boolean(remoteStateParsed) || audioReady}
          queue={effectiveQueue}
          queueIndex={effectiveQueueIndex}
          autoPlayRadio={config.auto_play_radio ?? true}
          onToggleAutoPlay={() => updateCfg({ auto_play_radio: !(config.auto_play_radio ?? true) })}
          config={config}
          onClose={() => setFullscreenOpen(false)}
          onTogglePlay={togglePlay}
          onStepQueue={stepQueue}
          onToggleShuffle={toggleShuffle}
          onCycleRepeat={cycleRepeat}
          onToggleLike={() => handleToggleLike(currentSong)}
          onDownload={() => handleDownload(currentSong)}
          onAddToPlaylist={() => setPlaylistPickerTrack(currentSong)}
          onSeekSec={(sec) => seekSecSynced(sec)}
          onVolumeChange={(v) => {
            applyVolume01(v / 100);
          }}
          onToggleMute={toggleMute}
          onSelectQueueIndex={(idx) => void selectQueueIndex(idx)}
          onRemoveQueueIndex={removeQueueItem}
          onMoveQueueIndex={moveQueueItem}
          onClearQueue={clearUpcoming}
          onSaveQueuePlaylist={saveQueuePlaylist}
          onOpenArtist={openArtist}
        />
      )}
      </AnimatePresence>

      {/* Account Popover (Google Profile + Phone QR Login, zero manual secret boxes) */}
      <AnimatePresence initial={false}>
      {accountOpen && (
        <React.Fragment key="account-popover">
          <div
            className="popover-backdrop"
            onClick={() => {
              setAccountOpen(false);
              setAccountQrOpen(false);
            }}
          />
          <motion.div className="floating-popover left-popover account-popover" initial={reducedMotion?false:{opacity:0,y:-6,scale:.98}} animate={{opacity:1,y:0,scale:1}} exit={reducedMotion?{opacity:0}:{opacity:0,y:-5,scale:.98}} transition={{duration:reducedMotion?0:.18,ease:[.22,1,.36,1]}}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                {profile?.avatar_url && (
                  <img className="account-avatar-lg" src={profile.avatar_url} alt="" />
                )}
                <div>
                  <div className="settings-title">
                    {profile
                      ? profile.name
                      : integrations?.ytm_signed_in
                      ? "YouTube Music connected"
                      : "Sign in to Sonora"}
                  </div>
                  {profile?.handle && <div className="settings-desc">{profile.handle}</div>}
                </div>
              </div>
              <button
                type="button"
                className="icon-btn"
                onClick={() => {
                  setAccountOpen(false);
                  setAccountQrOpen(false);
                }}
              >
                <X size={15} />
              </button>
            </div>

            <p className="settings-desc" style={{ marginTop: 8 }}>
              Scan a pairing QR code from Sonora on your phone.
            </p>

            <div className="account-popover-actions">
              {integrations?.ytm_signed_in && (
                <button
                  type="button"
                  className="pill-btn"
                  onClick={async () => {
                    await api.signOutYtm();
                    await refreshIntegrations();
                    setAccountOpen(false);
                  }}
                >
                  Sign out
                </button>
              )}

              <button
                type="button"
                className={`pill-btn${accountQrOpen ? " primary" : ""}`}
                onClick={() => setAccountQrOpen((q) => !q)}
              >
                <QrCode size={14} />
                <span>{accountQrOpen ? "Hide QR" : "Phone QR"}</span>
              </button>

              <button
                type="button"
                className="pill-btn"
                onClick={() => {
                  setAccountOpen(false);
                  setAccountQrOpen(false);
                  navigate("settings");
                }}
              >
                All services
              </button>
            </div>

            {accountQrOpen && (
              <div style={{ marginTop: 12 }}>
                <PhoneQrCard />
              </div>
            )}
          </motion.div>
        </React.Fragment>
      )}
      </AnimatePresence>

      {/* Equalizer Popover */}
      {eqPopoverOpen && config && (
        <>
          <div className="popover-backdrop" onClick={() => setEqPopoverOpen(false)} />
          <div className="floating-popover eq-popover">
            <EqualizerPanel
              config={config}
              onUpdateConfig={updateCfg}
              onOpenSignalPath={() => {
                setEqPopoverOpen(false);
                setSignalPathOpen(true);
              }}
            />
          </div>
        </>
      )}

      <SignalPathModal
        open={signalPathOpen}
        onClose={() => setSignalPathOpen(false)}
        nativeActive={nativeAudioActive}
        webaudioRateHz={engineRef.current?.getSampleRateHz() ?? null}
        streamInfo={streamInfo}
        softwareVolume01={volume / 100}
        durationSec={durationSec}
      />

      {/* Dock Connect Devices Handoff Popover */}
      {connectPopoverOpen && (
        <>
          <div className="popover-backdrop" onClick={() => setConnectPopoverOpen(false)} />
          <div className="floating-popover connect-dock-popover">
            <ConnectDevicesCard
              compactPopover
              connectView={connectView}
              syncStatus={syncStatus}
              activeTargetId={remoteStateParsed?.dev.id ?? null}
              currentQueue={queue.map((t) => ({
                id: t.id,
                title: t.title,
                artist: t.artist,
                thumb: t.thumbnail_url ?? null,
                length: t.duration_text ?? null,
                album: t.album_name ?? null,
              }))}
              currentIndex={queueIndex}
              positionMs={Math.round(currentSec * 1000)}
              playing={playing}
              onSelectLocalTarget={handleSelectLocalTarget}
              onSelectRemoteTarget={handleSelectRemoteTarget}
              onPullFromDevice={pullPlaybackFromDevice}
              onTransferredAway={handleTransferredAway}
              onRefresh={async () => {
                const [cv, ss] = await Promise.allSettled([
                  api.connectGetView(),
                  api.getSyncStatus(),
                ]);
                if (cv.status === "fulfilled") setConnectView(cv.value);
                if (ss.status === "fulfilled") setSyncStatus(ss.value);
              }}
              onNotify={showToast}
            />
          </div>
        </>
      )}

      {/* Large Album / Single / Playlist Artwork Lightbox */}
      {artworkLightbox && (
        <div
          className="artwork-lightbox-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={artworkLightbox.title}
          onClick={() => setArtworkLightbox(null)}
        >
          <div
            className="artwork-lightbox-stage"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              className="artwork-lightbox-close"
              aria-label="Close artwork"
              onClick={() => setArtworkLightbox(null)}
            >
              <X size={18} />
            </button>
            {artworkLightbox.mix ? <EditorialMixArtwork title={artworkLightbox.title} coverUrl={artworkLightbox.url} collageUrls={artworkLightbox.mix.covers} paletteIndex={artworkLightbox.mix.paletteIndex} className="mix-lightbox-art"/> :             <img
              src={artworkLightbox.url}
              alt={artworkLightbox.title}
              className="artwork-lightbox-img"
            />}
            <div className="artwork-lightbox-caption">
              <div className="artwork-lightbox-title">{artworkLightbox.title}</div>
              {artworkLightbox.subtitle && (
                <div className="artwork-lightbox-sub">{artworkLightbox.subtitle}</div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Sleep Timer Popover */}
      {sleepPopoverOpen && (
        <>
          <div className="popover-backdrop" onClick={() => setSleepPopoverOpen(false)} />
          <div className="floating-popover sleep-popover">
            <div className="settings-title" style={{ marginBottom: 10 }}>Sleep timer</div>
            <div className="chip-row" style={{ marginBottom: 0 }}>
              {[15, 30, 45, 60].map((m) => (
                <button
                  key={m}
                  type="button"
                  className="chip"
                  onClick={() => {
                    api
                      .coreSetSleepTimer("minutes", m)
                      .then((player) => applyCorePlayerState(player))
                      .catch((e) => showToast(String(e)));
                    setSleepPopoverOpen(false);
                    showToast(`Sleep timer set for ${m} minutes`);
                  }}
                >
                  {m} min
                </button>
              ))}
              {sleepEndAt && (
                <button
                  type="button"
                  className="chip active"
                  onClick={() => {
                    api
                      .coreSetSleepTimer("off")
                      .then((player) => applyCorePlayerState(player))
                      .catch((e) => showToast(String(e)));
                    setSleepPopoverOpen(false);
                  }}
                >
                  Off
                </button>
              )}
            </div>
          </div>
        </>
      )}

      {/* Add to Playlist Picker Modal (Collapsed Create + Duplicate Prevention) */}
      {playlistPickerTrack && (
        <>
          <div
            className="popover-backdrop"
            onClick={() => {
              setPlaylistPickerTrack(null);
              setNewPlaylistDraft("");
              setShowCreateInPicker(false);
            }}
          />
          <div className="floating-popover center-modal playlist-picker-modal">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 10 }}>
              <span className="settings-title">Add to playlist</span>
              <button
                type="button"
                className="icon-btn"
                onClick={() => {
                  setPlaylistPickerTrack(null);
                  setNewPlaylistDraft("");
                  setShowCreateInPicker(false);
                }}
              >
                <X size={15} />
              </button>
            </div>
            <p className="settings-desc" style={{ marginBottom: 12 }}>
              {playlistPickerTrack.title} · {playlistPickerTrack.artist}
            </p>
            {showCreateInPicker ? (
              <form
                className="inline-form"
                style={{ marginBottom: 10 }}
                onSubmit={async (e) => {
                  e.preventDefault();
                  const name = newPlaylistDraft.trim();
                  if (!name) return;
                  const pls = await api.createPlaylist(name);
                  const created = pls.find((p) => p.name === name) ?? pls[pls.length - 1];
                  if (created) {
                    const updated = await api.addTrackToPlaylist(created.id, playlistPickerTrack);
                    setPlaylists(updated);
                    showToast(`Created "${name}" & added song`);
                  } else {
                    setPlaylists(pls);
                  }
                  setNewPlaylistDraft("");
                  setShowCreateInPicker(false);
                  setPlaylistPickerTrack(null);
                }}
              >
                <input
                  className="field-input"
                  placeholder="New playlist name"
                  value={newPlaylistDraft}
                  onChange={(e) => setNewPlaylistDraft(e.target.value)}
                  autoFocus
                />
                <button type="submit" className="pill-btn primary">
                  <Plus size={14} />
                  <span>Create</span>
                </button>
              </form>
            ) : (
              <button
                type="button"
                className="nav-row playlist-picker-new-btn"
                style={{ marginBottom: 10, height: 40 }}
                onClick={() => setShowCreateInPicker(true)}
              >
                <Plus size={15} />
                <span style={{ flex: 1, textAlign: "left" }}>Create new playlist</span>
              </button>
            )}
            <input
              className="field-input"
              style={{ marginBottom: 10, width: "100%" }}
              placeholder="Find a playlist..."
              value={playlistFilterDraft}
              onChange={(e) => setPlaylistFilterDraft(e.target.value)}
            />
            <div style={{ display: "flex", flexDirection: "column", gap: 6, maxHeight: 260, overflowY: "auto" }}>
              {playlists.length === 0 ? (
                <div className="settings-desc" style={{ padding: "8px 4px" }}>
                  No playlists yet. Create one above to add this track.
                </div>
              ) : (
                playlists
                  .filter(
                    (p) =>
                      !playlistFilterDraft.trim() ||
                      p.name.toLowerCase().includes(playlistFilterDraft.trim().toLowerCase())
                  )
                  .map((p) => {
                    const alreadyAdded = pickerExistingIds.has(p.id);
                    return (
                      <button
                        key={p.id}
                        type="button"
                        disabled={alreadyAdded}
                        aria-disabled={alreadyAdded}
                        className={`nav-row playlist-picker-item${alreadyAdded ? " is-added" : ""}`}
                        style={{ height: 46 }}
                        onClick={async () => {
                          if (alreadyAdded) return;
                          await addTrackWithUndoToast(p.id, p.name, playlistPickerTrack);
                          setPlaylistPickerTrack(null);
                          setPlaylistFilterDraft("");
                          setShowCreateInPicker(false);
                        }}
                      >
                        <CoverArt
                          src={p.cover_url}
                          collageUrls={p.collage_urls}
                          title={p.name}
                          className="queue-art"
                          sizePx={120}
                        />
                        <span style={{ flex: 1, textAlign: "left", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                          {p.name}
                        </span>
                        <span className="playlist-picker-meta">
                          {alreadyAdded ? (
                            <>
                              <Check size={13} />
                              <span>Added</span>
                            </>
                          ) : (
                            p.track_count
                          )}
                        </span>
                      </button>
                    );
                  })
              )}
            </div>
          </div>
        </>
      )}

      {playlistEditOpen && activePlaylist && (
        <div className="artwork-lightbox-backdrop" onClick={() => { if (!playlistEditSaving && !playlistImageLoading) setPlaylistEditOpen(false); }}>
          <form className="playlist-edit-modal" role="dialog" aria-modal="true" aria-label="Edit playlist" onClick={(e) => e.stopPropagation()}
            onSubmit={async (e) => {
              e.preventDefault();
              if (playlistEditSaving || playlistImageLoading) return;
              if (!playlistRenameDraft?.trim()) { showToast("Enter a playlist name"); return; }
              const cover = playlistCoverDraft.trim();
              if (cover && !cover.startsWith("data:image/")) {
                try {
                  const url = new URL(cover);
                  if (url.protocol !== "https:" && url.protocol !== "http:") throw new Error("Invalid image URL");
                } catch { showToast("Enter a valid HTTP or HTTPS image URL"); return; }
              }
              const id = activePlaylist.summary.id;
              setPlaylistEditSaving(true);
              try {
                let updated = await api.updatePlaylistDetails({ playlistId: id, name: playlistRenameDraft?.trim(), description: playlistDescDraft, coverUrl: cover });
                if ((activePlaylist.summary.folder_id ?? "") !== playlistFolderDraft) {
                  updated = await api.movePlaylistToFolder(id, playlistFolderDraft || null);
                  setPlaylistFolders(await api.listPlaylistFolders());
                }
                setPlaylists(updated);
                const summary = updated.find((p) => p.id === id);
                if (summary) setActivePlaylist((prev) => prev?.summary.id === id ? { ...prev, summary } : prev);
                setPlaylistEditOpen(false);
                setPlaylistRenameDraft(null);
                showToast("Updated playlist details");
              } catch (error) { showToast(String(error)); }
              finally { setPlaylistEditSaving(false); }
            }}>
            <h2 className="section-heading">Edit playlist</h2>
            <div className="playlist-edit-cover-row">
              <button type="button" className="playlist-edit-cover" disabled={playlistImageLoading || playlistEditSaving} aria-label="Upload cover image" onClick={() => playlistUploadRef.current?.click()}>
                <CoverArt src={playlistCoverDraft} title={playlistRenameDraft} /><span className="playlist-art-hover"><Pencil size={20}/>Change cover</span>
              </button>
              <div className="playlist-edit-cover-actions">
                <input ref={playlistUploadRef} hidden type="file" accept="image/*" onChange={async (e) => {
                  const file = e.currentTarget.files?.[0];
                  e.currentTarget.value = "";
                  if (!file) return;
                  setPlaylistImageLoading(true);
                  const url = URL.createObjectURL(file);
                  try {
                    const image = new Image(); image.src = url; await image.decode();
                    const scale = Math.min(1, 640 / Math.max(image.naturalWidth, image.naturalHeight));
                    const canvas = document.createElement("canvas");
                    canvas.width = Math.max(1, Math.round(image.naturalWidth * scale));
                    canvas.height = Math.max(1, Math.round(image.naturalHeight * scale));
                    const ctx = canvas.getContext("2d");
                    if (!ctx) throw new Error("Image processing unavailable");
                    ctx.fillStyle = "#17191b"; ctx.fillRect(0, 0, canvas.width, canvas.height);
                    ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
                    setPlaylistCoverDraft(canvas.toDataURL("image/jpeg", .88));
                  } catch (error) { showToast(String(error)); }
                  finally { URL.revokeObjectURL(url); setPlaylistImageLoading(false); }
                }} />
                <button type="button" className="pill-btn" disabled={playlistImageLoading || playlistEditSaving} onClick={() => playlistUploadRef.current?.click()}>{playlistImageLoading ? "Preparing image" : "Upload image"}</button>
                <button type="button" className="pill-btn" disabled={playlistImageLoading || playlistEditSaving} onClick={() => setPlaylistCoverDraft("")}>Clear cover</button>
                <input className="field-input" disabled={playlistImageLoading || playlistEditSaving} aria-label="Image URL" placeholder="Or paste image URL" value={playlistCoverDraft.startsWith("data:") ? "" : playlistCoverDraft} onChange={(e) => setPlaylistCoverDraft(e.target.value)} />
              </div>
            </div>
            <label>Name<input className="field-input" required value={playlistRenameDraft ?? ""} onChange={(e) => setPlaylistRenameDraft(e.target.value)} /></label>
            <label>Description<textarea className="field-input" value={playlistDescDraft} onChange={(e) => setPlaylistDescDraft(e.target.value)} /></label>
            <label>Folder<GlideSelect ariaLabel="Folder" value={playlistFolderDraft} onChange={setPlaylistFolderDraft} placement="top" options={[{ value: "", label: "No folder" }, ...playlistFolders.map((f) => ({ value: f.id, label: f.name }))]} /></label>
            <div className="playlist-edit-actions"><button type="button" className="pill-btn" disabled={playlistEditSaving || playlistImageLoading} onClick={() => setPlaylistEditOpen(false)}>Cancel</button><button type="submit" className="pill-btn primary" disabled={playlistEditSaving || playlistImageLoading}>{playlistEditSaving ? "Saving" : "Save details"}</button></div>
          </form>
        </div>
      )}
      <CollectionContextMenu state={collectionMenu} onClose={() => setCollectionMenu(null)} />
      <ContextMenu
        state={ctxMenu}
        playlists={playlists}
        onClose={() => setCtxMenu(null)}
        onPlayNow={(t) => playFromList([t], 0)}
        onPlayNext={insertPlayNext}
        onAddQueue={appendToQueue}
        onStartRadio={startRadioFor}
        onOpenArtist={openArtist}
        onOpenAlbum={openBrowse}
        onToggleLike={handleToggleLike}
        onDownload={handleDownload}
        onOpenPlaylistPicker={(t) => {
          setPlaylistFilterDraft("");
          setPlaylistPickerTrack(t);
        }}
        onQuickAddPlaylist={async (pid, t) => {
          const plName = playlists.find((p) => p.id === pid)?.name ?? "playlist";
          await addTrackWithUndoToast(pid, plName, t);
        }}
        onCreatePlaylistWithTrack={async (name, t) => {
          const pls = await api.createPlaylist(name);
          const created = pls.find((p) => p.name === name) ?? pls[pls.length - 1];
          if (created) {
            setPlaylists(await api.addTrackToPlaylist(created.id, t));
            showToast(`Created "${name}" & added song`);
          } else {
            setPlaylists(pls);
          }
        }}
        onCopyLink={(t) => {
          navigator.clipboard
            ?.writeText(`https://music.youtube.com/watch?v=${t.id}`)
            .then(() => showToast("Copied YouTube Music link"))
            .catch(() => {});
        }}
      />

      {config && !config.onboarding_done && (
        <OnboardingView
          config={config}
          ytmSignedIn={integrations?.ytm_signed_in ?? false}
          spotifyConnected={integrations?.spotify_connected ?? false}
          onComplete={updateCfg}
        />
      )}

      {toast && (
        <SwipeToast
          toastKey={toast.key}
          title={toast.message}
          variant={toast.variant}
          undoLabel={toast.undoLabel}
          onUndo={toast.onUndo}
          compact
          onClose={clearToast}
        />
      )}
    </div>
  );
};
