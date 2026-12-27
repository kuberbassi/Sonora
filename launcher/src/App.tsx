import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import {
  Check,
  ChevronLeft,
  Compass,
  Download,
  Heart,
  History,
  Home,
  Library,
  ListMusic,
  ListPlus,
  Maximize2,
  Mic2,
  Minus,
  Moon,
  Music,
  PanelLeftClose,
  PanelLeftOpen,
  Pencil,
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
const FullscreenPlayer = React.lazy(() => import("./components/FullscreenPlayer").then((m) => ({ default: m.FullscreenPlayer })));
import { GlideSelect } from "./components/GlideSelect";
import { InspectorPane, type InspectorTab } from "./components/InspectorPane";
import { OnboardingView } from "./components/OnboardingView";
import {
  AudiobooksView,
  PodcastsView,
  ReleasesView,
  SubsonicView,
} from "./components/PhaseDViews";
import { PhoneQrCard } from "./components/PhoneQrCard";
import { PulseHeart } from "./components/PulseHeart";
import { RubberSegment } from "./components/RubberSegment";
const SettingsView = React.lazy(() => import("./components/SettingsView").then((m) => ({ default: m.SettingsView })));
import { EditorialMixArtwork, ShelfCard } from "./components/ShelfCard";
import { PageHeader } from "./components/PageChrome";
import { loadSmartMix } from "./components/SmartPlaylistsPanel";
import { SignalPathModal } from "./components/SignalPathModal";
const TogetherView = React.lazy(() => import("./components/TogetherView").then((m) => ({ default: m.TogetherView })));
import { RoomCode, roomIdentity } from "./together/crypto";
import { RoomSession, type RoomPlayer, type RoomView } from "./together/session";
import { UsersRound } from "lucide-react";
import { ArtistView } from "./components/views/artist";
import { BrowseView } from "./components/views/browse";
import { HomeView, type DialItem } from "./components/views/home";
import { LibraryView } from "./components/views/library";
import { PlaylistView } from "./components/views/playlist";
import { SpotifyView } from "./components/views/spotify";
import { DownloadsView } from "./components/views/downloads";
import { ExploreView } from "./components/views/explore";
import { HistoryView } from "./components/views/history";
import { LikedView } from "./components/views/liked";
import { RadioView } from "./components/views/radio";
import { SearchView } from "./components/views/search";
const ReplayView = React.lazy(() => import("./components/views/replay").then((m) => ({ default: m.ReplayView })));
import { SwipeToast, type SwipeToastVariant } from "./components/SwipeToast";
import {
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

import {
  RECENT_CONTEXTS_STORAGE_KEY,
  cleanShelfArtist,
  connectTrack,
  fromRoomTrack,
  inferToastVariant,
  isArtistCard,
  isRegularSpotifyPlaylist,
  loadStoredContexts,
  localTrack,
  parseDurationTextSec,
  toRoomTrack,
  type PlaybackContextRef,
} from "./utils/appHelpers";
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
              <HomeView
                profile={profile}
                currentSong={currentSong}
                effectivePlaying={effectivePlaying}
                effectiveContextId={effectiveContextId}
                recent={recent}
                dailyMixes={dailyMixes}
                likedTracks={likedTracks}
                sortedLiked={sortedLiked}
                likedHeader={likedHeader}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                downloadingIds={downloadingIds}
                compactRows={compactRows}
                tasteTracks={tasteTracks}
                homeChip={homeChip}
                listeningStreak={listeningStreak}
                spotifyMixes={spotifyMixes}
                spotifySyncs={spotifySyncs}
                spotifySyncByLocalId={spotifySyncByLocalId}
                ytmMixesPage={ytmMixesPage}
                homePage={homePage}
                playlists={playlists}
                ytmPlaylistCards={ytmPlaylistCards}
                speedDialItems={speedDialItems}
                speedDialPage={speedDialPage}
                speedDialPagerRef={speedDialPagerRef}
                speedDialDragRef={speedDialDragRef}
                speedDialSuppressClick={speedDialSuppressClick}
                selectedDialKey={selectedDialKey}
                onSetSpeedDialPage={setSpeedDialPage}
                onSetSelectedDialKey={setSelectedDialKey}
                onSetHomeChip={setHomeChip}
                onSetLikedTracks={setLikedTracks}
                onTogglePlay={togglePlay}
                onPlayList={playFromList}
                onPlayShuffled={playShuffled}
                onOpenReplay={() => onNavClick("replay")}
                onOpenSpotifyMixOrPlaylist={openSpotifyMixOrPlaylist}
                onOpenDailyMix={openDailyMix}
                onResolveGeneratedMix={resolveGeneratedMix}
                onOpenLocalPlaylist={openLocalPlaylistById}
                onOpenPlaylistContextMenu={openPlaylistContextMenu}
                onOpenMixFallbackMenu={(e, mix) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setCollectionMenu({
                    x: e.clientX,
                    y: e.clientY,
                    title: mix.title,
                    coverUrl: mix.cover_url,
                    onOpen: () => void openSpotifyMixOrPlaylist(mix),
                    onCopyLink: () =>
                      void navigator.clipboard
                        .writeText(`https://open.spotify.com/playlist/${mix.id}`)
                        .then(() => showToast("Copied link")),
                  });
                }}
                onOpenDailyMixContextMenu={(e, mix, cover) => {
                  e.preventDefault();
                  e.stopPropagation();
                  const context: PlaybackContextRef = {
                    id: `mix:${mix.id}`,
                    kind: "mix",
                    title: mix.title,
                    subtitle: mix.subtitle,
                    cover,
                    trackIds: mix.tracks.map((t) => t.id),
                  };
                  setCollectionMenu({
                    x: e.clientX,
                    y: e.clientY,
                    title: mix.title,
                    subtitle: mix.subtitle,
                    coverUrl: cover,
                    onOpen: () => openDailyMix(mix),
                    onPlay: () => void playFromList(mix.tracks, 0, { context }),
                    onShuffle: () => void playShuffled(mix.tracks, context),
                  });
                }}
                onOpenCollectionMenu={openCollectionMenu}
                onOpenTrackMenu={openTrackMenu}
                onOpenArtist={openArtist}
                onOpenBrowse={openBrowse}
                onOpenTrackAlbum={openTrackAlbum}
                onOpenShelfItem={openShelfItem}
                onPlayShelfItem={playShelfItem}
                onPlayRadioStation={playRadioStation}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onAddToPlaylist={(t) => setPlaylistPickerTrack(t)}
                onNotify={showToast}
              />
            )}

            {tab === "explore" && (
              <ExploreView
                navigation={exploreNavigation}
                chartsCountry={chartsCountry}
                explorePage={explorePage}
                onChangeChartsCountry={setChartsCountry}
                onOpenCharts={(title, page) => {
                  setBrowseDetail({ title, browseId: "FEmusic_charts", page });
                  navigate("browse");
                }}
                onOpenBrowse={openBrowse}
                onOpenCollectionMenu={openCollectionMenu}
                onOpenShelfItem={openShelfItem}
                onPlayShelfItem={playShelfItem}
                onNotify={showToast}
              />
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
              <HistoryView
                navigation={listeningNavigation}
                busy={busy}
                sortedHistory={sortedHistory}
                historyOldest={historyOldest}
                compactRows={compactRows}
                currentSongId={currentSong?.id ?? null}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                downloadingIds={downloadingIds}
                onSync={async () => {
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
                onToggleSort={() => setHistoryOldest((v) => !v)}
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onOpenAlbum={openBrowse}
                onDownload={handleDownload}
                onAddToPlaylist={setPlaylistPickerTrack}
                onContextMenu={openTrackMenu}
              />
            )}

            {tab === "liked" && (
              <LikedView
                ytmSignedIn={Boolean(integrations?.ytm_signed_in)}
                busy={busy}
                likedCount={likedTracks.length}
                sortedLiked={sortedLiked}
                likedHeader={likedHeader}
                compactRows={compactRows}
                currentSongId={currentSong?.id ?? null}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                downloadingIds={downloadingIds}
                onSync={async () => {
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
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onOpenAlbum={openBrowse}
                onDownload={handleDownload}
                onAddToPlaylist={setPlaylistPickerTrack}
                onContextMenu={openTrackMenu}
              />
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
                <React.Suspense fallback={null}>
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
                </React.Suspense>
              </div>
            )}

            {tab === "together" && <React.Suspense fallback={null}><TogetherView profileName={profile?.name} room={roomView} starting={roomStarting} session={roomRef.current} picksPlayNow={roomPicksPlayNow} onPicksPlayNow={(value)=>{setRoomPicksPlayNow(value);localStorage.setItem("sonora:room-picks-play-now",value?"on":"off");}} onStart={startRoom} onLeave={leaveRoom} /></React.Suspense>}

            {tab === "library" && (
              <LibraryView
                navigation={libraryNavigation}
                libraryView={libraryView}
                ytmSignedIn={Boolean(integrations?.ytm_signed_in)}
                busy={busy}
                hasLibraryOverview={hasLibraryOverview}
                recent={recent}
                playlists={playlists}
                localLibraryPlaylists={localLibraryPlaylists}
                playlistFolders={playlistFolders}
                spotifySyncs={spotifySyncs}
                regularSpotifySyncs={regularSpotifySyncs}
                spotifySyncByLocalId={spotifySyncByLocalId}
                ytmPlaylistCards={ytmPlaylistCards}
                ytmLibrary={ytmLibrary}
                followedArtists={followedArtists}
                smartRevision={`${playTimestamps.length}:${recent[0]?.played_at_ms ?? 0}:${likedIds.size}:${downloads.length}:${playlists.map((p)=>`${p.id}:${p.track_count}:${p.updated_at_ms}`).join("|")}`}
                effectiveContextId={effectiveContextId}
                effectivePlaying={effectivePlaying}
                onSyncYtm={async () => {
                  setBusy(true);
                  await syncYtmSignedInData();
                  setBusy(false);
                  showToast("Synced YouTube Music library");
                }}
                onSetLibraryView={setLibraryView}
                onNavigateSpotify={() => navigate("spotify")}
                onNavigateReleases={() => navigate("releases")}
                onSetPlaylists={setPlaylists}
                onSetPlaylistFolders={setPlaylistFolders}
                onOpenLocalPlaylist={openLocalPlaylistById}
                onOpenPlaylistContextMenu={openPlaylistContextMenu}
                onOpenDailyMix={openDailyMix}
                onOpenTrackAlbum={(track) => void openTrackAlbum(track)}
                onOpenArtist={openArtist}
                onOpenBrowse={openBrowse}
                onOpenTrackMenu={openTrackMenu}
                onOpenCollectionMenu={openCollectionMenu}
                onPlayList={playFromList}
                onPlayShelfItem={playShelfItem}
                onTogglePlay={togglePlay}
                onNotify={showToast}
              />
            )}

            {tab === "playlist" && activePlaylist && (
              <PlaylistView
                activePlaylist={activePlaylist}
                dailyMixes={dailyMixes}
                spotifySyncByLocalId={spotifySyncByLocalId}
                spotifySyncTarget={spotifySyncTarget}
                effectiveContextId={effectiveContextId}
                effectivePlaying={effectivePlaying}
                effectiveShuffled={effectiveShuffled}
                currentSongId={currentSong?.id ?? null}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                downloadingIds={downloadingIds}
                compactRows={compactRows}
                playlistMenuOpen={playlistMenuOpen}
                playlistEditOpen={playlistEditOpen}
                playlistSelectMode={playlistSelectMode}
                playlistSelectedPos={playlistSelectedPos}
                playlistRemoving={playlistRemoving}
                playlistRemovalRef={playlistRemovalRef}
                playlistSearchDraft={playlistSearchDraft}
                playlistSortBy={playlistSortBy}
                playlistSortDesc={playlistSortDesc}
                ignoredUnmatchedByPlaylist={ignoredUnmatchedByPlaylist}
                onOpenEdit={() => {
                  setPlaylistRenameDraft(activePlaylist.summary.name);
                  setPlaylistDescDraft(activePlaylist.summary.description ?? "");
                  setPlaylistCoverDraft(activePlaylist.summary.cover_url ?? "");
                  setPlaylistFolderDraft(activePlaylist.summary.folder_id ?? "");
                  setPlaylistEditOpen(true);
                }}
                onSetArtworkLightbox={setArtworkLightbox}
                onTogglePlay={togglePlay}
                onPlayList={playFromList}
                onPlayShuffled={playShuffled}
                onDownload={handleDownload}
                onBeginSpotifySync={beginSpotifySync}
                onEndSpotifySync={endSpotifySync}
                onSetSpotifySyncs={setSpotifySyncs}
                onSetPlaylists={setPlaylists}
                onSetActivePlaylist={setActivePlaylist}
                onSetPlaylistMenuOpen={setPlaylistMenuOpen}
                onSetPlaylistSelectMode={setPlaylistSelectMode}
                onSetPlaylistSelectedPos={setPlaylistSelectedPos}
                onSetPlaylistRemoving={setPlaylistRemoving}
                onSetPlaylistSearchDraft={setPlaylistSearchDraft}
                onSetPlaylistSortBy={setPlaylistSortBy}
                onSetPlaylistSortDesc={setPlaylistSortDesc}
                onSetIgnoredUnmatchedByPlaylist={setIgnoredUnmatchedByPlaylist}
                onNavigateLibrary={() => navigate("library")}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onOpenAlbum={openBrowse}
                onOpenTrackMenu={openTrackMenu}
                onNotify={showToast}
              />
            )}

            {tab === "browse" && browseDetail && (
              <BrowseView
                browseDetail={browseDetail}
                ytmSignedIn={Boolean(integrations?.ytm_signed_in)}
                busy={busy}
                compactRows={compactRows}
                effectiveContextId={effectiveContextId}
                effectivePlaying={effectivePlaying}
                effectiveShuffled={effectiveShuffled}
                currentSongId={currentSong?.id ?? null}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                downloadingIds={downloadingIds}
                onSetArtworkLightbox={setArtworkLightbox}
                onTogglePlay={togglePlay}
                onPlayList={playFromList}
                onPlayShuffled={playShuffled}
                onStartRadioFor={startRadioFor}
                onSetBrowseDetail={setBrowseDetail}
                onSetYtmLibrary={setYtmLibrary}
                onSetBusy={setBusy}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onOpenBrowse={openBrowse}
                onDownload={handleDownload}
                onAddToPlaylist={setPlaylistPickerTrack}
                onOpenTrackMenu={openTrackMenu}
                onOpenCollectionMenu={openCollectionMenu}
                onOpenShelfItem={openShelfItem}
                onPlayShelfItem={playShelfItem}
                onNotify={showToast}
              />
            )}

            {tab === "artist" && artistView && (
              <ArtistView
                artistView={artistView}
                ytmSignedIn={Boolean(integrations?.ytm_signed_in)}
                followedArtists={followedArtists}
                artistBioExpanded={artistBioExpanded}
                effectiveContextId={effectiveContextId}
                effectivePlaying={effectivePlaying}
                effectiveShuffled={effectiveShuffled}
                currentSong={currentSong}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                downloadingIds={downloadingIds}
                compactRows={compactRows}
                onSetArtworkLightbox={setArtworkLightbox}
                onSetFollowedArtists={setFollowedArtists}
                onSetArtistBioExpanded={setArtistBioExpanded}
                onTogglePlay={togglePlay}
                onPlayList={playFromList}
                onPlayShuffled={playShuffled}
                onStartRadioFor={startRadioFor}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onOpenBrowse={openBrowse}
                onDownload={handleDownload}
                onAddToPlaylist={setPlaylistPickerTrack}
                onOpenTrackMenu={openTrackMenu}
                onOpenCollectionMenu={openCollectionMenu}
                onOpenShelfItem={openShelfItem}
                onPlayShelfItem={playShelfItem}
                onNotify={showToast}
              />
            )}

            {tab === "spotify" && (
              <SpotifyView
                navigation={libraryNavigation}
                spotifyConnected={Boolean(integrations?.spotify_connected)}
                spotifySyncs={spotifySyncs}
                spotifyMixes={spotifyMixes}
                spotifyFolderFilter={spotifyFolderFilter}
                spotifySyncTarget={spotifySyncTarget}
                spotifySyncProgress={spotifySyncProgress}
                spotifyUrlDraft={spotifyUrlDraft}
                playlists={playlists}
                effectiveContextId={effectiveContextId}
                effectivePlaying={effectivePlaying}
                onSetFolderFilter={setSpotifyFolderFilter}
                onSetUrlDraft={setSpotifyUrlDraft}
                onSetSpotifySyncs={setSpotifySyncs}
                onSetPlaylists={setPlaylists}
                onSyncAllSpotify={syncAllSpotify}
                onBeginSpotifySync={beginSpotifySync}
                onEndSpotifySync={endSpotifySync}
                onOpenLocalPlaylist={openLocalPlaylistById}
                onOpenSpotifyMixOrPlaylist={openSpotifyMixOrPlaylist}
                onOpenPlaylistContextMenu={openPlaylistContextMenu}
                onOpenMixFallbackMenu={(e, mix) => {
                  e.preventDefault(); e.stopPropagation();
                  setCollectionMenu({
                    x: e.clientX, y: e.clientY, title: mix.title, coverUrl: mix.cover_url,
                    onOpen: () => void openSpotifyMixOrPlaylist(mix),
                    onCopyLink: () => void navigator.clipboard.writeText(`https://open.spotify.com/playlist/${mix.id}`).then(() => showToast("Copied link")),
                  });
                }}
                onPlayList={playFromList}
                onTogglePlay={togglePlay}
                onNotify={showToast}
              />
            )}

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
              <React.Suspense fallback={null}>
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
              </React.Suspense>
            )}
          </div>
        </main>

        <AnimatePresence initial={false}>
        {inspectorOpen && (
          <motion.div className="right-panel-shell" key="right-panel" initial={{ width: 0, opacity: 0 }} animate={{ width: 392, opacity: 1 }} exit={{ width: 0, opacity: 0 }} transition={reducedMotion ? {duration:0} : {duration:.26,ease:[.22,1,.36,1]}}>
            <div className="right-panel-inner">
            {panelKind === "together" ? <aside className="inspector-pane together-inspector"><div className="inspector-head together-inspector-head"><div><UsersRound size={19}/><h2>Listen together</h2></div><button type="button" className="icon-btn" aria-label="Close Listen Together" onClick={()=>setInspectorOpen(false)}><X size={17}/></button></div><div className="inspector-scroll"><React.Suspense fallback={null}><TogetherView compact profileName={profile?.name} room={roomView} starting={roomStarting} session={roomRef.current} picksPlayNow={roomPicksPlayNow} onPicksPlayNow={(value)=>{setRoomPicksPlayNow(value);localStorage.setItem("sonora:room-picks-play-now",value?"on":"off");}} onStart={startRoom} onLeave={leaveRoom}/></React.Suspense></div></aside> : <InspectorPane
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
        <React.Suspense fallback={null} key="fullscreen-player">
        <FullscreenPlayer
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
        </React.Suspense>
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
