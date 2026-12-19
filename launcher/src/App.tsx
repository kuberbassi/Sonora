import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import {
  BarChart2,
  Bookmark,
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
  Pause,
  Pencil,
  Play,
  Plus,
  QrCode,
  Radio,
  RefreshCw,
  Repeat,
  Repeat1,
  Search,
  Settings,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Square,
  Trash2,
  User,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { api } from "./api";
import { shouldReportYouTubePlay } from "./audio/historyThreshold";
import { ArtistLinks } from "./ArtistLinks";
import { SonoraMark } from "./SonoraMark";
import {
  EQ_PRESETS,
  SonoraAudioEngine,
  extractArtworkAccent,
  extractArtworkPalette,
  formatDuration,
} from "./audio/AudioEngine";
import { Aurora } from "./components/Aurora";
import { CoverArt, upgradeThumbUrl } from "./components/CoverArt";
import { ContextMenu, type TrackContextState } from "./components/ContextMenu";
import { EqualizerPanel } from "./components/EqualizerPanel";
import { FullscreenPlayer } from "./components/FullscreenPlayer";
import { GlideSelect } from "./components/GlideSelect";
import { HoldButton } from "./components/HoldButton";
import { InspectorPane, type InspectorTab } from "./components/InspectorPane";
import { OnboardingView } from "./components/OnboardingView";
import { PhoneQrCard } from "./components/PhoneQrCard";
import { PulseHeart } from "./components/PulseHeart";
import { RubberSegment } from "./components/RubberSegment";
import { SettingsView } from "./components/SettingsView";
import { ShelfCard } from "./components/ShelfCard";
import { ShelfSection } from "./components/ShelfSection";
import { SignalPathModal } from "./components/SignalPathModal";
import { DownloadsView, RadioView, ReplayView, SearchView } from "./components/SubViews";
import { SwipeToast, type SwipeToastVariant } from "./components/SwipeToast";
import { TrackRow } from "./components/TrackRow";
import { ElasticSlider } from "./components/ElasticSlider";
import { WarmTooltip } from "./components/WarmTooltip";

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
  DeviceEqProfile,
  DownloadedTrack,
  GeneratedMix,
  IntegrationsStatus,
  LocalLibraryBundle,
  LyricsBundle,
  PlayEntry,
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
  Track,
  YtmLibraryBundle,
} from "./types";

type TabKey =
  | "home"
  | "explore"
  | "radio"
  | "library"
  | "liked"
  | "history"
  | "downloads"
  | "replay"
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

function fisherYates<T>(items: T[]): T[] {
  const arr = [...items];
  for (let i = arr.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [arr[i], arr[j]] = [arr[j], arr[i]];
  }
  return arr;
}

function computeNextQueueTarget(params: {
  queueLen: number;
  queueIndex: number;
  shuffled: boolean;
  shuffleOrder: number[];
  shufflePos: number;
  repeatMode: "off" | "all" | "one";
}): { nextIdx: number; nextShufflePos?: number } | null {
  const { queueLen, queueIndex, shuffled, shuffleOrder, shufflePos, repeatMode } = params;
  if (queueLen === 0 || repeatMode === "one") return null;
  if (shuffled && queueLen > 1 && shuffleOrder.length === queueLen) {
    let pos = shuffleOrder[shufflePos] === queueIndex ? shufflePos : shuffleOrder.indexOf(queueIndex);
    if (pos < 0) pos = shufflePos;
    const nextPos = pos + 1;
    if (nextPos < shuffleOrder.length) {
      return { nextIdx: shuffleOrder[nextPos], nextShufflePos: nextPos };
    }
    if (repeatMode === "all") {
      return { nextIdx: shuffleOrder[0], nextShufflePos: 0 };
    }
    return null;
  }
  const rawNext = queueIndex + 1;
  if (rawNext < queueLen) return { nextIdx: rawNext };
  if (repeatMode === "all") return { nextIdx: 0 };
  return null;
}

function parseDurationTextSec(text?: string | null): number | null {
  if (!text) return null;
  const parts = text.trim().split(":").map(Number);
  if (parts.some((n) => !Number.isFinite(n) || n < 0)) return null;
  if (parts.length === 2) return parts[0] * 60 + parts[1];
  if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2];
  return null;
}

export const App: React.FC = () => {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [proxyPort, setProxyPort] = useState<number>(0);
  const [integrations, setIntegrations] = useState<IntegrationsStatus | null>(null);
  const [profile, setProfile] = useState<AccountProfile | null>(null);
  const [playlists, setPlaylists] = useState<PlaylistSummary[]>([]);
  const [likedIds, setLikedIds] = useState<Set<string>>(new Set());
  const [likedTracks, setLikedTracks] = useState<Track[]>([]);
  const [recent, setRecent] = useState<PlayEntry[]>([]);
  const [downloads, setDownloads] = useState<DownloadedTrack[]>([]);
  const [localLibrary, setLocalLibrary] = useState<LocalLibraryBundle>({ folders: [], tracks: [] });
  const [spotifySyncs, setSpotifySyncs] = useState<SpotifySyncLink[]>([]);
  const spotifySyncByLocalId = useMemo(() => {
    const map = new Map<string, SpotifySyncLink>();
    for (const s of spotifySyncs) {
      map.set(s.local_playlist_id, s);
    }
    return map;
  }, [spotifySyncs]);
  const [spotifyMixes, setSpotifyMixes] = useState<SpotifyMix[]>([]);
  const [dailyMixes, setDailyMixes] = useState<GeneratedMix[]>([]);
  const [spotifySyncProgress, setSpotifySyncProgress] = useState<{
    current: string;
    index: number;
    count: number;
  } | null>(null);
  const [spotifyFolderFilter, setSpotifyFolderFilter] = useState<string>("all");

  const [tab, setTab] = useState<TabKey>("home");
  const [homeChip, setHomeChip] = useState<"all" | "recents" | "playlists" | "liked">("all");
  const [historyStack, setHistoryStack] = useState<TabKey[]>(["home"]);
  const [toast, setToast] = useState<ToastItem | null>(null);

  const [homePage, setHomePage] = useState<BrowsePage | null>(null);
  const [ytmMixesPage, setYtmMixesPage] = useState<BrowsePage | null>(null);
  const [filteredHomePage, setFilteredHomePage] = useState<BrowsePage | null>(null);
  const [activeMoodChip, setActiveMoodChip] = useState<string | null>(null);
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

  const [searchQuery, setSearchQuery] = useState("");
  const [searchBundle, setSearchBundle] = useState<SearchBundle | null>(null);
  const [searching, setSearching] = useState(false);

  const [radioStations, setRadioStations] = useState<RadioStation[]>([]);
  const [radioLoading, setRadioLoading] = useState(false);
  const [activeRadio, setActiveRadio] = useState<RadioStation | null>(null);

  const [replayStats, setReplayStats] = useState<ReplayStats | null>(null);
  const [replayDays, setReplayDays] = useState(30);

  const [queue, setQueue] = useState<Track[]>([]);
  const [queueIndex, setQueueIndex] = useState<number>(-1);
  const [playing, setPlaying] = useState(false);
  const [currentSec, setCurrentSec] = useState(0);
  const [durationSec, setDurationSec] = useState(0);
  const [shuffled, setShuffled] = useState(false);
  const shuffledRef = useRef<boolean>(false);
  shuffledRef.current = shuffled;
  const shuffleOrderRef = useRef<number[]>([]);
  const shufflePosRef = useRef<number>(0);
  const [repeatMode, setRepeatMode] = useState<"off" | "all" | "one">("off");
  const [volume, setVolume] = useState(80);
  const preMuteVolumeRef = useRef<number>(80);
  const [seekEpoch, setSeekEpoch] = useState(0);
  const [streamInfo, setStreamInfo] = useState<StreamPlaybackInfo | null>(null);
  const [ambientHex, setAmbientHex] = useState<string | null>(null);
  const [auroraPalette, setAuroraPalette] = useState<string[] | null>(null);
  const [activeArtistPhoto, setActiveArtistPhoto] = useState<string | null>(null);
  const ytWorkerRef = useRef<HTMLIFrameElement | null>(null);
  const ytWorkerReadyRef = useRef(false);
  const ytWorkerQueueRef = useRef<unknown[]>([]);

  const [lyrics, setLyrics] = useState<LyricsBundle | null>(null);
  const [lyricsLoading, setLyricsLoading] = useState(false);
  const [lyricsOffsetMs, setLyricsOffsetMs] = useState(0);
  const [bio, setBio] = useState<SongBio | null>(null);
  const [skipSegments, setSkipSegments] = useState<SkipSegment[]>([]);
  const [tasteTracks, setTasteTracks] = useState<Track[]>([]);

  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("queue");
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
  const [playlistFilterDraft, setPlaylistFilterDraft] = useState("");
  const [newPlaylistDraft, setNewPlaylistDraft] = useState("");
  const [ctxMenu, setCtxMenu] = useState<TrackContextState | null>(null);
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
  const streamRetryRef = useRef<string | null>(null);
  const [playSeq, setPlaySeq] = useState<number>(0);

  const currentSong = queueIndex >= 0 && queueIndex < queue.length ? queue[queueIndex] : null;
  const currentLiked = currentSong ? likedIds.has(currentSong.id) : false;
  const downloadedIds = useMemo(() => new Set(downloads.map((d) => d.track.id)), [downloads]);
  const compactRows = config?.compact_rows ?? false;
  const isLightTheme = useMemo(() => {
    if (!config) return false;
    const prefersDark =
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-color-scheme: dark)").matches;
    const isDark = config.theme_mode === "Dark" || (config.theme_mode === "System" && prefersDark);
    return !isDark;
  }, [config]);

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

  const navigate = useCallback((next: TabKey) => {
    setTab(next);
    setHistoryStack((s) => [...s.slice(-19), next]);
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
    setQueue((prev) => prev.map(patchTrack));
    setRecent((prev) => prev.map((r) => ({ ...r, track: patchTrack(r.track) })));
    setTasteTracks((prev) => prev.map(patchTrack));
    setLikedTracks((prev) => prev.map(patchTrack));
  }, []);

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
        setChartsCountry(boot.config.country_code || "US");
        setProxyPort(boot.proxy_port);
        setPlaylists(boot.playlists);
        setLikedIds(new Set(boot.liked_ids));
        setRecent(boot.recent);
        setSpotifySyncs(boot.spotify_syncs);
        hydrateTrackListDurations(boot.recent.map((r) => r.track));
        const [home, explore, dl, localRes, integ, homeRecs, mixedForYou] = await Promise.allSettled([
          api.browseYtm("FEmusic_home"),
          api.browseYtm("FEmusic_explore"),
          api.listDownloads(),
          api.listLocalLibrary(),
          api.getIntegrationsStatus(),
          api.fetchHomeRecommendations(),
          api.browseYtm("FEmusic_mixed_for_you"),
        ]);
        if (home.status === "fulfilled") setHomePage(home.value);
        if (explore.status === "fulfilled") setExplorePage(explore.value);
        if (dl.status === "fulfilled") setDownloads(dl.value);
        if (localRes.status === "fulfilled") setLocalLibrary(localRes.value);
        if (mixedForYou.status === "fulfilled") setYtmMixesPage(mixedForYou.value);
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
      void refreshIntegrations();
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
      try {
        const [pls, links] = await api.syncSpotifyAccount();
        setPlaylists(pls);
        setSpotifySyncs(links);
        showToast(`Synced ${links.length} Spotify playlists`);
      } catch (e) {
        showToast(String(e));
      } finally {
        setSpotifySyncProgress(null);
      }
    });
    return () => {
      unlistenYtm.then((u) => u());
      unlistenPhone.then((u) => u());
      unlistenConnect.then((u) => u());
      unlistenSpProgress.then((u) => u());
      unlistenSp.then((u) => u());
    };
  }, [refreshIntegrations, showToast]);

  // Apply theme, glass, reduce-motion & dynamic artwork tint
  useEffect(() => {
    if (!config) return;
    const root = document.documentElement;
    const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
    const isDark = config.theme_mode === "Dark" || (config.theme_mode === "System" && prefersDark);
    const themeAttr = !isDark ? "light" : config.pure_black ? "dark" : "dark-grey";
    root.setAttribute("data-theme", themeAttr);
    root.setAttribute("data-amoled", isDark && config.pure_black ? "true" : "false");
    root.setAttribute("data-glass", config.glass_style.toLowerCase());
    root.setAttribute("data-reduce-motion", config.reduce_motion ? "true" : "false");
    // Use extracted artwork tint strictly for ambient wash & glow; preserve high-contrast neutral --accent for crisp active icons!
    if (config.color_from_artwork && ambientHex) {
      root.style.setProperty("--ambient-tint", ambientHex);
      root.style.setProperty("--accent-soft", `${ambientHex}2e`);
    } else {
      root.style.removeProperty("--ambient-tint");
      root.style.removeProperty("--accent-soft");
    }
  }, [config, ambientHex]);

  // Extract artwork tint & Aurora stops + real Apple artist portrait on song change
  useEffect(() => {
    if (!config?.color_from_artwork || !currentSong?.thumbnail_url) {
      setAmbientHex(null);
      setAuroraPalette(null);
    } else {
      let cancelled = false;
      extractArtworkAccent(currentSong.thumbnail_url).then((hex) => {
        if (!cancelled) setAmbientHex(hex);
      });
      extractArtworkPalette(currentSong.thumbnail_url).then((pal) => {
        if (!cancelled) setAuroraPalette(pal);
      });
      return () => {
        cancelled = true;
      };
    }
  }, [currentSong?.id, currentSong?.thumbnail_url, config?.color_from_artwork]);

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
    eng.setSpatialMode(config.spatial_mode || "Off");
    eng.setDacPassthrough(Boolean(config.dac_passthrough));
    eng.setOutputDevice(config.output_device_id ?? null).catch(() => {});
    if (nativeAudioActiveRef.current) {
      api.audioSyncProcessing(volume / 100, streamInfo?.loudness_db ?? null).catch(() => {});
    }
  }, [
    config?.playback_speed,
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
        setCurrentSec(cur);
        if (dur > 0 && Number.isFinite(dur)) setDurationSec(dur);

        const nowWall = Date.now();
        if (playingRef.current && lastTickWallMsRef.current > 0) {
          const deltaMs = nowWall - lastTickWallMsRef.current;
          if (deltaMs > 0 && deltaMs < 2500) {
            playHeardMsRef.current += deltaMs;
          }
        }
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
        stepQueueRef.current(1, true);
      },
      onPlayState: (isPlaying) => {
        setPlaying(isPlaying);
      },
      onError: async (msg) => {
        const song = currentSongRef.current;
        if (song && streamRetryRef.current !== song.id) {
          streamRetryRef.current = song.id;
          try {
            const fresh = await api.resolveStreamInfo(song.id, song.title, song.artist, true);
            setStreamInfo(fresh);
            await engine.loadAndPlay(fresh.stream_url, config?.playback_speed || 1.0);
            return;
          } catch {
            // fall through to toast
          }
        }
        if (!activeRadio) showToast(msg);
      },
    });
    engine.setVolume(volume / 100);
    engineRef.current = engine;
    return () => engine.destroy();
  }, []);

  // Sleep timer countdown
  useEffect(() => {
    if (!sleepEndAt) {
      setSleepRemainingMin(null);
      return;
    }
    const tick = () => {
      const rem = sleepEndAt - Date.now();
      if (rem <= 0) {
        setSleepEndAt(null);
        setSleepRemainingMin(null);
        engineRef.current?.fadeOutAndPause(1800);
        showToast("Sleep timer paused playback");
      } else {
        setSleepRemainingMin(Math.ceil(rem / 60_000));
      }
    };
    tick();
    const id = window.setInterval(tick, 10_000);
    return () => window.clearInterval(id);
  }, [sleepEndAt, showToast]);

  // Resolve and play when active song changes
  const activeVideoKey = currentSong ? `${currentSong.id}:${queueIndex}:${playSeq}` : "";
  useEffect(() => {
    if (!currentSong) return;
    let cancelled = false;
    const isLocalTrack = currentSong.id.startsWith("local_");
    const isGaplessHandoff = gaplessHandoffIdRef.current === currentSong.id;
    gaplessHandoffIdRef.current = null;
    gaplessQueuedForRef.current = null;
    gaplessResolvingKeyRef.current = null;

    setActiveRadio(null);
    setLyrics(null);
    setLyricsOffsetMs(0);
    setBio(null);
    setSkipSegments([]);
    const optimisticDur = currentSong.duration_ms
      ? currentSong.duration_ms / 1000
      : parseDurationTextSec(currentSong.duration_text) ?? 0;

    if (!isGaplessHandoff) {
      setStreamInfo(null);
      setCurrentSec(0);
      setDurationSec(optimisticDur);
      lastGaplessCountRef.current = 0;
      engineRef.current?.stopImmediate();
      if (nativeAudioActiveRef.current) {
        nativeAudioActiveRef.current = false;
        setNativeAudioActive(false);
        api.audioControl("stop").catch(() => {});
      }
      scrobbledCurrentRef.current = null;
      ytmReportedRef.current = null;
      streamRetryRef.current = null;
      playStartWallRef.current = Date.now();
      playHeardMsRef.current = 0;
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
    if (isGaplessHandoff) {
      gaplessNextStreamMapRef.current.delete(currentSong.id);
      if (handoffInfo) {
        setStreamInfo(handoffInfo);
        engineRef.current?.setTrackLoudnessDb(handoffInfo.loudness_db ?? null);
        if (handoffInfo.duration_sec && handoffInfo.duration_sec > 0) {
          setDurationSec(handoffInfo.duration_sec);
          applyResolvedDurations({ [currentSong.id]: formatDuration(handoffInfo.duration_sec) });
        }
        api.audioSyncProcessing(volumeRef.current / 100, handoffInfo.loudness_db ?? null).catch(() => {});
      }
      api
        .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
        .catch(() => {});
    } else {
      (async () => {
        try {
          const info = await api.resolveStreamInfo(currentSong.id, currentSong.title, currentSong.artist);
          if (cancelled) return;
          setStreamInfo(info);
          if (info.duration_sec && info.duration_sec > 0) {
            setDurationSec(info.duration_sec);
            const durText = formatDuration(info.duration_sec);
            applyResolvedDurations({ [currentSong.id]: durText });
            if (!knownDurationS) {
              api
                .fetchLyrics(
                  currentSong.id,
                  currentSong.title,
                  currentSong.artist,
                  currentSong.album_name,
                  info.duration_sec
                )
                .then((res) => {
                  if (!cancelled && res) setLyrics(res);
                })
                .catch(() => {});
            }
          }
          engineRef.current?.setTrackLoudnessDb(info.loudness_db ?? null);
          const canNative =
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
                volume: volume / 100,
              });
              if (cancelled) {
                api.audioControl("stop").catch(() => {});
                return;
              }
              nativeAudioActiveRef.current = true;
              setNativeAudioActive(true);
              usedNative = true;
            } catch {
              usedNative = false;
            }
          }
          if (!usedNative) {
            nativeAudioActiveRef.current = false;
            setNativeAudioActive(false);
            await engineRef.current?.loadAndPlay(info.stream_url, config?.playback_speed || 1.0);
          }
          api
            .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
            .catch(() => {});
        } catch (e) {
          const msg = String(e);
          if (cancelled || msg.includes("AbortError")) return;
          try {
            const retryInfo = await api.resolveStreamInfo(
              currentSong.id,
              currentSong.title,
              currentSong.artist,
              true
            );
            if (cancelled) return;
            setStreamInfo(retryInfo);
            engineRef.current?.setTrackLoudnessDb(retryInfo.loudness_db ?? null);
            await engineRef.current?.loadAndPlay(retryInfo.stream_url, config?.playback_speed || 1.0);
            api
              .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
              .catch(() => {});
          } catch (retryErr) {
            const retryMsg = String(retryErr);
            if (!cancelled && !retryMsg.includes("AbortError")) {
              showToast(`Playback failed: ${retryMsg}`);
            }
          }
        }
      })();
    }

    setLyricsLoading(true);
    api
      .fetchLyrics(
        currentSong.id,
        currentSong.title,
        currentSong.artist,
        currentSong.album_name,
        handoffInfo?.duration_sec ?? knownDurationS
      )
      .then((res) => {
        if (!cancelled) setLyrics(res);
      })
      .finally(() => {
        if (!cancelled) setLyricsLoading(false);
      });

    if (!isLocalTrack) {
      api
        .fetchSponsorblock(currentSong.id)
        .then((segs) => {
          if (!cancelled) setSkipSegments(segs);
        })
        .catch(() => {});
    }

    api
      .fetchSongBio(currentSong.title, currentSong.artist)
      .then((b) => {
        if (!cancelled) setBio(b);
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
    const id = window.setInterval(async () => {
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
          const target = computeNextQueueTarget({
            queueLen: queueRef.current.length,
            queueIndex: queueIndexRef.current,
            shuffled: shuffledRef.current,
            shuffleOrder: shuffleOrderRef.current,
            shufflePos: shufflePosRef.current,
            repeatMode: repeatModeRef.current,
          });
          const nextTrack = target ? queueRef.current[target.nextIdx] : null;
          if (target && nextTrack && (!st.current_track_id || st.current_track_id === nextTrack.id)) {
            lastGaplessCountRef.current = gwCount;
            reportCompletedListen(target.nextIdx);
            if (target.nextShufflePos !== undefined) {
              shufflePosRef.current = target.nextShufflePos;
            }
            gaplessHandoffIdRef.current = nextTrack.id;
            gaplessSkipStopRef.current = true;
            gaplessQueuedForRef.current = null;
            gaplessResolvingKeyRef.current = null;
            scrobbledCurrentRef.current = null;
            ytmReportedRef.current = null;
            playStartWallRef.current = Date.now();
            playHeardMsRef.current = 0;
            lastTickWallMsRef.current = Date.now();
            setQueueIndex(target.nextIdx);
            setPlaySeq((s) => s + 1);
            setCurrentSec(cur);
            if (st.duration_ms > 0) setDurationSec(dur);
            recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
            api.recordPlay(nextTrack, null, recordedPlayAtRef.current).then(setRecent).catch(() => {});
            return;
          }
        }

        setCurrentSec(cur);
        if (st.duration_ms > 0) setDurationSec(dur);

        const nowWall = Date.now();
        if (!st.paused && lastTickWallMsRef.current > 0) {
          const deltaMs = nowWall - lastTickWallMsRef.current;
          if (deltaMs > 0 && deltaMs < 2500) {
            playHeardMsRef.current += deltaMs;
          }
        }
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

        const nextTarget = computeNextQueueTarget({
          queueLen: queueRef.current.length,
          queueIndex: queueIndexRef.current,
          shuffled: shuffledRef.current,
          shuffleOrder: shuffleOrderRef.current,
          shufflePos: shufflePosRef.current,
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
              gaplessNextStreamMapRef.current.set(nextTrack.id, nextInfo);
              await api.audioQueueNext({
                videoId: nextTrack.id,
                streamUrl: nextInfo.stream_url,
                mimeType: nextInfo.mime_type,
                bitrateKbps: nextInfo.bitrate_kbps,
                sourceLabel: nextInfo.source_label,
                loudnessDb: nextInfo.loudness_db ?? null,
                volume: volumeRef.current / 100,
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
          nativeAudioActiveRef.current = false;
          setNativeAudioActive(false);
          stepQueueRef.current(1, true);
        }
      } catch {
        // ignore transient IPC error
      }
    }, 125);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [nativeAudioActive]);

  const seekSecSynced = useCallback((sec: number) => {
    if (nativeAudioActiveRef.current) {
      api.audioControl("seek", sec * 1000).catch(() => {});
    } else {
      engineRef.current?.seek(sec);
    }
    setCurrentSec(sec);
    setSeekEpoch((e) => e + 1);
  }, []);

  // Sync Windows tray, Taskbar ThumbBar, SMTC MediaSession, and Discord IPC
  useEffect(() => {
    const title = activeRadio ? activeRadio.name : currentSong?.title ?? null;
    const artist = activeRadio ? activeRadio.country || "Live radio" : currentSong?.artist ?? null;
    const thumb = activeRadio ? activeRadio.favicon ?? null : currentSong?.thumbnail_url ?? null;

    api
      .updatePlaybackMetadata({
        title,
        artist,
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
        elapsedMs: Math.round(engineRef.current ? engineRef.current.getPreciseTimeMs() : currentSec * 1000),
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

  const togglePlay = useCallback(() => {
    if (nativeAudioActiveRef.current) {
      if (playing) {
        api.audioControl("pause").catch(() => {});
        setPlaying(false);
      } else {
        api.audioControl("resume").catch(() => {});
        setPlaying(true);
      }
      return;
    }
    const eng = engineRef.current;
    if (!eng) return;
    if (playing) {
      eng.pause();
    } else {
      eng.play().catch(() => {});
    }
  }, [playing]);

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

  const reportCompletedListen = useCallback((excludeNextIdx?: number) => {
    const prevTrack = currentSongRef.current;
    if (!prevTrack) return;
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
    const expectedNextId =
      excludeNextIdx !== undefined && excludeNextIdx >= 0 && excludeNextIdx < qSnap.length
        ? qSnap[excludeNextIdx].id
        : null;

    api
      .recordListenOutcome(prevTrack, heardMs, lengthMs, fromAutoplay, upcomingAutoplay, recordedPlayAtRef.current || undefined)
      .then((reordered) => {
        if (!reordered || reordered.length < 2) return;
        setQueue((q) => {
          const activeIdx = queueIndexRef.current;
          if (activeIdx < 0 || activeIdx + 1 >= q.length) return q;
          if (expectedNextId && q[activeIdx]?.id !== expectedNextId) return q;
          const head = q.slice(0, activeIdx + 1);
          const reorderedMap = new Set(reordered.map((t) => t.id));
          const nonAutoplayTail = q
            .slice(activeIdx + 1)
            .filter((t) => !autoplayIdsRef.current.has(t.id) && !reorderedMap.has(t.id));
          return [...head, ...nonAutoplayTail, ...reordered];
        });
      })
      .catch(() => {});
  }, []);

  const rebuildShuffleOrder = useCallback((len: number, activeIdx: number) => {
    if (len <= 0) {
      shuffleOrderRef.current = [];
      shufflePosRef.current = 0;
      return;
    }
    const indices = Array.from({ length: len }, (_, i) => i);
    const hasActive = activeIdx >= 0 && activeIdx < len;
    const rest = fisherYates(hasActive ? indices.filter((i) => i !== activeIdx) : indices);
    shuffleOrderRef.current = hasActive ? [activeIdx, ...rest] : rest;
    shufflePosRef.current = 0;
  }, []);

  const toggleShuffle = useCallback(() => {
    const next = !shuffledRef.current;
    shuffledRef.current = next;
    setShuffled(next);
    if (next) {
      rebuildShuffleOrder(queueRef.current.length, queueIndexRef.current);
    } else {
      shuffleOrderRef.current = [];
      shufflePosRef.current = 0;
    }
  }, [rebuildShuffleOrder]);

  const cycleRepeat = useCallback(() => {
    setRepeatMode((m) => (m === "off" ? "all" : m === "all" ? "one" : "off"));
  }, []);

  const applyVolume01 = useCallback((v01: number) => {
    if (nativeAudioActiveRef.current) {
      api.audioControl("volume", v01).catch(() => {});
    }
    engineRef.current?.setVolume(v01);
  }, []);

  const toggleMute = useCallback(() => {
    if (volume > 0) {
      preMuteVolumeRef.current = volume;
      setVolume(0);
      applyVolume01(0);
    } else {
      const restore = preMuteVolumeRef.current > 0 ? preMuteVolumeRef.current : 80;
      setVolume(restore);
      applyVolume01(restore / 100);
    }
  }, [volume, applyVolume01]);

  const playFromList = useCallback(
    async (
      list: Track[],
      index: number,
      opts?: { preserveAutoplayIds?: boolean; preserveShuffleOrder?: boolean }
    ) => {
      const song = list[index];
      if (!song) return;
      if (!opts?.preserveAutoplayIds) {
        reportCompletedListen();
        autoplayIdsRef.current = new Set();
      }
      if (!opts?.preserveShuffleOrder) {
        if (shuffledRef.current) {
          rebuildShuffleOrder(list.length, index);
        } else {
          shuffleOrderRef.current = [];
          shufflePosRef.current = 0;
        }
      }
      gaplessHandoffIdRef.current = null;
      gaplessSkipStopRef.current = false;
      gaplessQueuedForRef.current = null;
      gaplessResolvingKeyRef.current = null;
      lastGaplessCountRef.current = 0;
      engineRef.current?.stopImmediate();
      if (nativeAudioActiveRef.current) {
        nativeAudioActiveRef.current = false;
        setNativeAudioActive(false);
        api.audioControl("stop").catch(() => {});
      }
      recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
      const playedAt = recordedPlayAtRef.current;
      setQueue(list);
      setQueueIndex(index);
      setPlaySeq((s) => s + 1);
      setCurrentSec(0);
      setPlaying(true);
      try {
        const updatedRecent = await api.recordPlay(song, null, playedAt);
        setRecent(updatedRecent);
      } catch {
        // ignore local DB error
      }
    },
    [reportCompletedListen, rebuildShuffleOrder]
  );

  const playShuffled = useCallback(
    async (list: Track[]) => {
      if (list.length === 0) return;
      const mixed = fisherYates(list);
      shuffledRef.current = true;
      setShuffled(true);
      shuffleOrderRef.current = Array.from({ length: mixed.length }, (_, i) => i);
      shufflePosRef.current = 0;
      await playFromList(mixed, 0, { preserveShuffleOrder: true });
    },
    [playFromList]
  );

  const insertPlayNext = useCallback(
    (track: Track) => {
      if (queue.length === 0 || queueIndex < 0) {
        playFromList([track], 0);
        return;
      }
      const next = [...queue];
      next.splice(queueIndex + 1, 0, track);
      setQueue(next);
      showToast(`Playing "${track.title}" next`);
    },
    [queue, queueIndex, playFromList, showToast]
  );

  const appendToQueue = useCallback(
    (track: Track) => {
      if (queue.length === 0 || queueIndex < 0) {
        playFromList([track], 0);
        return;
      }
      setQueue((q) => [...q, track]);
      showToast(`Added "${track.title}" to queue`);
    },
    [queue.length, queueIndex, playFromList, showToast]
  );

  const startRadioFor = useCallback(
    async (seed: Track) => {
      try {
        const nextTracks = await api.fetchRecommendedUpNext(seed, queueRef.current);
        const generated = nextTracks.filter((t) => t.id !== seed.id);
        autoplayIdsRef.current = new Set(generated.map((t) => t.id));
        const dedup = [seed, ...generated];
        await playFromList(dedup, 0, { preserveAutoplayIds: true });
        showToast(`Started radio from ${seed.title}`);
      } catch (e) {
        showToast(String(e));
      }
    },
    [playFromList, showToast]
  );

  const stepQueue = useCallback(
    async (delta: number, autoEnded = false) => {
      if (autoEnded && repeatMode === "one" && engineRef.current) {
        reportCompletedListen();
        scrobbledCurrentRef.current = null;
        ytmReportedRef.current = null;
        playStartWallRef.current = Date.now();
        recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
        if (currentSong) api.recordPlay(currentSong, null, recordedPlayAtRef.current).then(setRecent).catch(() => {});
        playHeardMsRef.current = 0;
        lastTickWallMsRef.current = Date.now();
        setCurrentSec(0);
        if (nativeAudioActiveRef.current) {
          api.audioControl("seek", 0).catch(() => {});
          return;
        }
        engineRef.current
          .restartCurrent()
          .catch(() => {
            if (currentSong) {
              playFromList(queue, queueIndex, {
                preserveAutoplayIds: true,
                preserveShuffleOrder: true,
              });
            }
          });
        return;
      }
      if (queue.length === 0) return;

      if (shuffled && queue.length > 1) {
        if (shuffleOrderRef.current.length !== queue.length) {
          rebuildShuffleOrder(queue.length, queueIndex);
        }
        let order = shuffleOrderRef.current;
        let pos = shufflePosRef.current;
        if (order[pos] !== queueIndex) {
          const found = order.indexOf(queueIndex);
          if (found >= 0) {
            pos = found;
            shufflePosRef.current = found;
          } else {
            rebuildShuffleOrder(queue.length, queueIndex);
            order = shuffleOrderRef.current;
            pos = 0;
          }
        }
        const nextPos = pos + delta;
        if (nextPos < 0) {
          if (repeatMode === "all") {
            const wrappedPos = order.length - 1;
            const targetIdx = order[wrappedPos];
            shufflePosRef.current = wrappedPos;
            reportCompletedListen(targetIdx);
            playFromList(queue, targetIdx, {
              preserveAutoplayIds: true,
              preserveShuffleOrder: true,
            });
          } else {
            engineRef.current?.seek(0);
            setCurrentSec(0);
            setSeekEpoch((e) => e + 1);
          }
          return;
        }
        if (nextPos >= order.length) {
          if (repeatMode === "all") {
            let fresh = fisherYates(Array.from({ length: queue.length }, (_, i) => i));
            if (fresh.length > 1 && fresh[0] === queueIndex) {
              [fresh[0], fresh[1]] = [fresh[1], fresh[0]];
            }
            shuffleOrderRef.current = fresh;
            shufflePosRef.current = 0;
            const targetIdx = fresh[0];
            reportCompletedListen(targetIdx);
            playFromList(queue, targetIdx, {
              preserveAutoplayIds: true,
              preserveShuffleOrder: true,
            });
          } else if (config?.auto_play_radio && currentSong) {
            reportCompletedListen();
            try {
              const existing = new Set(queue.map((t) => t.id));
              const more = (await api.fetchRecommendedUpNext(currentSong, queue)).filter(
                (t) => !existing.has(t.id)
              );
              if (more.length > 0) {
                for (const m of more) autoplayIdsRef.current.add(m.id);
                const baseLen = queue.length;
                const extended = [...queue, ...more];
                const extraOrder = fisherYates(
                  Array.from({ length: more.length }, (_, i) => baseLen + i)
                );
                shuffleOrderRef.current = [...order, ...extraOrder];
                shufflePosRef.current = order.length;
                setQueue(extended);
                playFromList(extended, extraOrder[0], {
                  preserveAutoplayIds: true,
                  preserveShuffleOrder: true,
                });
              } else {
                setPlaying(false);
              }
            } catch {
              setPlaying(false);
            }
          } else {
            reportCompletedListen();
            setPlaying(false);
          }
          return;
        }

        const targetIdx = order[nextPos];
        shufflePosRef.current = nextPos;
        reportCompletedListen(targetIdx);
        playFromList(queue, targetIdx, {
          preserveAutoplayIds: true,
          preserveShuffleOrder: true,
        });
        return;
      }

      const rawNext = queueIndex + delta;
      if (rawNext < 0) {
        if (repeatMode === "all") {
          const lastIdx = queue.length - 1;
          reportCompletedListen(lastIdx);
          playFromList(queue, lastIdx, { preserveAutoplayIds: true });
        } else {
          engineRef.current?.seek(0);
          setCurrentSec(0);
          setSeekEpoch((e) => e + 1);
        }
        return;
      }
      if (rawNext >= queue.length) {
        if (repeatMode === "all") {
          reportCompletedListen(0);
          playFromList(queue, 0, { preserveAutoplayIds: true });
        } else if (config?.auto_play_radio && currentSong) {
          reportCompletedListen();
          try {
            const existing = new Set(queue.map((t) => t.id));
            const more = (await api.fetchRecommendedUpNext(currentSong, queue)).filter(
              (t) => !existing.has(t.id)
            );
            if (more.length > 0) {
              for (const m of more) autoplayIdsRef.current.add(m.id);
              const extended = [...queue, ...more];
              setQueue(extended);
              playFromList(extended, queue.length, { preserveAutoplayIds: true });
            } else {
              setPlaying(false);
            }
          } catch {
            setPlaying(false);
          }
        } else {
          reportCompletedListen();
          setPlaying(false);
        }
        return;
      }

      const bounded = (rawNext + queue.length) % queue.length;
      reportCompletedListen(bounded);
      playFromList(queue, bounded, { preserveAutoplayIds: true });
    },
    [
      queue,
      queueIndex,
      repeatMode,
      shuffled,
      config?.auto_play_radio,
      currentSong,
      playFromList,
      reportCompletedListen,
      rebuildShuffleOrder,
    ]
  );
  stepQueueRef.current = stepQueue;

  // Keep native gapless pre-buffer aligned if queue, shuffle, or repeat mode changes
  useEffect(() => {
    if (!nativeAudioActive || !gaplessQueuedForRef.current) return;
    const target = computeNextQueueTarget({
      queueLen: queue.length,
      queueIndex,
      shuffled,
      shuffleOrder: shuffleOrderRef.current,
      shufflePos: shufflePosRef.current,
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

  // Taskbar / SMTC Media Events & Keyboard Shortcuts
  useEffect(() => {
    const unlistenPromise = listen<string>("sonora://media-action", (event) => {
      switch (event.payload) {
        case "toggle":
          togglePlay();
          break;
        case "previous":
          stepQueue(-1);
          break;
        case "next":
          stepQueue(1);
          break;
        case "like":
          if (currentSong) handleToggleLike(currentSong);
          break;
      }
    });

    if ("mediaSession" in navigator) {
      navigator.mediaSession.setActionHandler("play", () => togglePlay());
      navigator.mediaSession.setActionHandler("pause", () => togglePlay());
      navigator.mediaSession.setActionHandler("previoustrack", () => stepQueue(-1));
      navigator.mediaSession.setActionHandler("nexttrack", () => stepQueue(1));
    }

    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing = target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA");
      const mod = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();

      if (mod && k === "k") {
        e.preventDefault();
        navigate("search");
        setTimeout(() => searchInputRef.current?.focus(), 40);
        return;
      }
      if (typing) return;

      if (e.code === "Space") {
        e.preventDefault();
        togglePlay();
      } else if ((mod || e.altKey) && e.key === "ArrowRight") {
        e.preventDefault();
        stepQueue(1);
      } else if ((mod || e.altKey) && e.key === "ArrowLeft") {
        e.preventDefault();
        stepQueue(-1);
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        seekSecSynced(Math.min(durationSec || 9999, currentSec + 5));
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        seekSecSynced(Math.max(0, currentSec - 5));
      } else if (mod && e.key === "ArrowUp") {
        e.preventDefault();
        const nextV = Math.min(100, volume + 5);
        setVolume(nextV);
        applyVolume01(nextV / 100);
      } else if (mod && e.key === "ArrowDown") {
        e.preventDefault();
        const nextV = Math.max(0, volume - 5);
        setVolume(nextV);
        applyVolume01(nextV / 100);
      } else if (k === "m") {
        e.preventDefault();
        toggleMute();
      } else if (mod && k === "s") {
        e.preventDefault();
        toggleShuffle();
      } else if (mod && k === "r") {
        e.preventDefault();
        cycleRepeat();
      } else if (mod && e.shiftKey && k === "l") {
        e.preventDefault();
        if (currentSong) handleToggleLike(currentSong);
      } else if (k === "l") {
        e.preventDefault();
        setInspectorTab("lyrics");
        setInspectorOpen((o) => (inspectorTab === "lyrics" ? !o : true));
      } else if (k === "q") {
        e.preventDefault();
        setInspectorTab("queue");
        setInspectorOpen((o) => (inspectorTab === "queue" ? !o : true));
      } else if (k === "f") {
        e.preventDefault();
        if (currentSong) setFullscreenOpen((o) => !o);
      } else if (e.key === "Escape") {
        if (ctxMenu) setCtxMenu(null);
        else if (fullscreenOpen) setFullscreenOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      unlistenPromise.then((u) => u());
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [
    togglePlay,
    stepQueue,
    currentSong,
    handleToggleLike,
    fullscreenOpen,
    ctxMenu,
    navigate,
    seekSecSynced,
    currentSec,
    durationSec,
    volume,
    inspectorTab,
  ]);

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

  const openLocalPlaylistById = useCallback(
    async (localId: string, fallbackMeta?: Partial<PlaylistSummary>) => {
      const [freshPlaylists, tracks] = await Promise.all([
        api.bootstrap().then((b) => b.playlists).catch(() => null),
        api.getPlaylistTracks(localId),
      ]);
      if (freshPlaylists) setPlaylists(freshPlaylists);
      const matchedSummary = (freshPlaylists ?? playlists).find((p) => p.id === localId);
      const spMeta = spotifySyncByLocalId.get(localId);
      const summary: PlaylistSummary = {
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
      setFullscreenOpen(false);
      navigate("playlist");
      hydrateTrackListDurations(tracks);
    },
    [playlists, spotifySyncByLocalId, navigate, hydrateTrackListDurations]
  );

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
      setBusy(true);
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
        setBusy(false);
      }
    },
    [spotifySyncs, openLocalPlaylistById, showToast]
  );

  const openBrowse = async (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    initialThumb?: string | null,
    artist?: string | null
  ) => {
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

  const runSearch = async (q: string) => {
    if (!q.trim()) return;
    setSearching(true);
    navigate("search");
    try {
      setSearchBundle(await api.searchAll(q));
    } catch (e) {
      showToast(String(e));
    } finally {
      setSearching(false);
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
    if (nativeAudioActiveRef.current) {
      nativeAudioActiveRef.current = false;
      setNativeAudioActive(false);
      api.audioControl("stop").catch(() => {});
    }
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
      showToast(`Station stream failed: ${String(e)}`);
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

  const navGroups: { heading: string; items: { key: TabKey; label: string; icon: React.ReactNode }[] }[] = [
    {
      heading: "Discover",
      items: [
        { key: "home", label: "Home", icon: <Home size={16} strokeWidth={1.6} /> },
        { key: "explore", label: "Explore", icon: <Compass size={16} strokeWidth={1.6} /> },
        { key: "radio", label: "Live radio", icon: <Radio size={16} strokeWidth={1.6} /> },
      ],
    },
    {
      heading: "Library",
      items: [
        { key: "library", label: "Playlists", icon: <Library size={16} strokeWidth={1.6} /> },
        { key: "liked", label: "Liked songs", icon: <Heart size={16} strokeWidth={1.6} /> },
        { key: "history", label: "History", icon: <History size={16} strokeWidth={1.6} /> },
        { key: "downloads", label: "Offline & local", icon: <Download size={16} strokeWidth={1.6} /> },
      ],
    },
    {
      heading: "Insights & sync",
      items: [
        { key: "replay", label: "Wrapped", icon: <BarChart2 size={16} strokeWidth={1.6} /> },
        { key: "spotify", label: "Spotify sync", icon: <RefreshCw size={16} strokeWidth={1.6} /> },
        { key: "settings", label: "Settings", icon: <Settings size={16} strokeWidth={1.6} /> },
      ],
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
    if (key === "replay") setReplayStats(await api.getReplayStats(replayDays));
    if (key === "radio" && radioStations.length === 0) {
      setRadioLoading(true);
      api.fetchRadioStations(null).then(setRadioStations).finally(() => setRadioLoading(false));
    }
  };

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
      // Open radio mix / release view rather than playing abruptly on single click
      const mixPid = `RDAMVM${item.video_id}`;
      openBrowse(
        item.title,
        mixPid,
        null,
        mixPid,
        item.thumbnail_url,
        cleanedArtist || null
      );
    }
  };

  const playShelfItem = async (item: ShelfItem, fallbackArtist?: string) => {
    const cleanedArtist = cleanShelfArtist(item.subtitle) || fallbackArtist || "";
    try {
      if (item.playlist_id) {
        const mixTracks = await api.fetchMixQueue(item.playlist_id).catch(() => []);
        if (mixTracks.length > 0) {
          playFromList(mixTracks, 0);
          return;
        }
      }
      if (item.browse_id && !item.browse_id.startsWith("UC")) {
        const page = item.params
          ? await api.browseYtmParams(item.browse_id, item.params)
          : await api.browseYtm(item.browse_id);
        if (page.tracks.length > 0) {
          playFromList(page.tracks, 0);
          return;
        }
        const pid = page.playlist_id || item.browse_id.replace(/^VL/, "");
        if (pid.startsWith("RD") || pid.startsWith("PL")) {
          const mixTracks = await api.fetchMixQueue(pid).catch(() => []);
          if (mixTracks.length > 0) {
            playFromList(mixTracks, 0);
            return;
          }
        }
      }
      if (item.video_id) {
        playFromList(
          [
            {
              id: item.video_id,
              title: item.title,
              artist: cleanedArtist,
              artist_id: item.browse_id?.startsWith("UC") ? item.browse_id : undefined,
              thumbnail_url: item.thumbnail_url,
              is_explicit: item.is_explicit,
              is_video: Boolean(item.is_video),
            },
          ],
          0
        );
      }
    } catch (e) {
      showToast(String(e));
    }
  };

  const addTrackWithUndoToast = async (playlistId: string, playlistName: string, track: Track) => {
    const before = await api.getPlaylistTracks(playlistId).catch(() => []);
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
      {(config?.color_from_artwork || !config?.pure_black) && !fullscreenOpen && (
        <div className="app-aurora-ambient" aria-hidden="true">
          <Aurora
            colorStops={
              auroraPalette ??
              (isLightTheme
                ? ["#dbeafe", "#e0e7ff", "#f3f4f6"]
                : ["#1c2d42", "#133a44", "#272336"])
            }
            blend={0.76}
            amplitude={1.24}
            height={0.82}
            layers={3}
            glow={0.92}
            brightness={isLightTheme ? 0.94 : 0.88}
            speed={0.42}
            lightMode={isLightTheme}
          />
        </div>
      )}
      {config?.color_from_artwork && <div className="ambient-wash" />}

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
            <span className="brand-icon-tile">
              <SonoraMark size={14} />
            </span>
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
                setTab(nextStack[nextStack.length - 1]);
              }}
            >
              <ChevronLeft size={15} />
            </button>
          )}
        </div>

        <form
          className="top-search-form"
          onSubmit={(e) => {
            e.preventDefault();
            runSearch(searchQuery);
          }}
        >
          <Search size={14} color="var(--text-muted)" />
          <input
            ref={searchInputRef}
            className="top-search-input"
            placeholder="Search songs, albums, artists"
            value={searchQuery}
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

          <button
            type="button"
            className={`glass-circle-btn${inspectorOpen ? " active" : ""}`}
            title="Toggle inspector"
            onClick={() => setInspectorOpen((o) => !o)}
          >
            <ListMusic size={15} />
          </button>

          {config?.window_controls === "MacOsTrafficLights" ? (
            <div className="mac-dots">
              <button
                type="button"
                className="mac-dot zoom"
                title="Maximize"
                onClick={() => appWindow.toggleMaximize()}
              >
                +
              </button>
              <button
                type="button"
                className="mac-dot min"
                title="Minimize"
                onClick={() => appWindow.minimize()}
              >
                −
              </button>
              <button
                type="button"
                className="mac-dot close"
                title="Close"
                onClick={() => appWindow.close()}
              >
                ×
              </button>
            </div>
          ) : (
            <div className="win-buttons">
              <button type="button" className="win-btn" title="Minimize" onClick={() => appWindow.minimize()}>
                <Minus size={14} />
              </button>
              <button
                type="button"
                className="win-btn"
                title="Maximize"
                onClick={() => appWindow.toggleMaximize()}
              >
                <Square size={12} />
              </button>
              <button
                type="button"
                className="win-btn close"
                title="Close"
                onClick={() => appWindow.close()}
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
            {navGroups.map((group) => (
              <div key={group.heading} className="nav-group">
                {!collapsed && <div className="nav-group-title">{group.heading}</div>}
                {group.items.map((item) => (
                  <button
                    key={item.key}
                    type="button"
                    className={`nav-row${tab === item.key ? " active" : ""}`}
                    title={item.label}
                    onClick={() => onNavClick(item.key)}
                  >
                    <span className="nav-icon-box">{item.icon}</span>
                    {!collapsed && <span className="nav-label">{item.label}</span>}
                  </button>
                ))}
              </div>
            ))}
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
              {playlists.map((p) => {
                const isActive = tab === "playlist" && activePlaylist?.summary.id === p.id;
                const spCover = spotifySyncByLocalId.get(p.id)?.cover_url;
                return (
                  <button
                    key={p.id}
                    type="button"
                    className={`sidebar-pl-row${isActive ? " active" : ""}`}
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
                  </button>
                );
              })}
            </div>
          </div>
        </aside>

        <main className="main-scroll">
          <div className="main-container">
            {tab === "home" && (
              <div className="view-enter">
                <div className="hero-header">
                  <h1 className="hero-title">
                    {profile ? `Listen now · ${profile.name.split(" ")[0]}` : "Listen now"}
                  </h1>
                </div>

                <div className="chip-row" style={{ alignItems: "center" }}>
                  <RubberSegment<"all" | "recents" | "liked" | "playlists">
                    size="sm"
                    equalSlots={false}
                    aria-label="Home filter"
                    value={homeChip}
                    onChange={async (id) => {
                      setHomeChip(id);
                      setActiveMoodChip(null);
                      setFilteredHomePage(null);
                      if (id === "liked") setLikedTracks(await api.listLiked());
                    }}
                    items={[
                      { value: "all", label: "All" },
                      { value: "recents", label: "Quick picks" },
                      { value: "liked", label: "Liked songs" },
                      { value: "playlists", label: "Playlists" },
                    ]}
                  />
                  {homePage?.chips?.slice(0, 8).map((c) => (
                    <button
                      key={c.label}
                      type="button"
                      className={`chip${activeMoodChip === c.label ? " active" : ""}`}
                      onClick={async () => {
                        setHomeChip("all");
                        if (activeMoodChip === c.label) {
                          setActiveMoodChip(null);
                          setFilteredHomePage(null);
                          return;
                        }
                        setActiveMoodChip(c.label);
                        try {
                          const p = await api.browseYtmParams(c.browse_id, c.params);
                          setFilteredHomePage(p);
                        } catch (e) {
                          showToast(String(e));
                        }
                      }}
                    >
                      {c.label}
                    </button>
                  ))}
                </div>

                {homeChip === "all" && (spotifyMixes.length > 0 || dailyMixes.length > 0) && (() => {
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
                            <Play size={16} fill="currentColor" style={{ marginLeft: 1.5 }} />
                          </button>
                        </div>
                      ))}
                    </div>
                  );
                })()}

                {(homeChip === "all" || homeChip === "recents") && recent.length > 0 && (
                  <section className="section-block">
                    <div className="section-head">
                      <h2 className="section-heading">Quick picks</h2>
                    </div>
                    <div className="quick-grid">
                      {recent.slice(0, 9).map((entry, idx) => (
                        <TrackRow
                          key={`${entry.track.id}-${idx}`}
                          track={entry.track}
                          active={currentSong?.id === entry.track.id}
                          liked={likedIds.has(entry.track.id)}
                          downloaded={downloadedIds.has(entry.track.id)}
                          downloading={downloadingIds.has(entry.track.id)}
                          compact={compactRows}
                          onPlay={() => playFromList(recent.map((r) => r.track), idx)}
                          onToggleLike={() => handleToggleLike(entry.track)}
                          onOpenArtist={openArtist}
                          onOpenAlbum={openBrowse}
                          onDownload={() => handleDownload(entry.track)}
                          onAddToPlaylist={() => setPlaylistPickerTrack(entry.track)}
                          onContextMenu={openTrackMenu}
                        />
                      ))}
                    </div>
                  </section>
                )}

                {homeChip === "all" && spotifyMixes.length > 0 && (
                  <ShelfSection title="Made for you on Spotify" layout="carousel">
                    {spotifyMixes.slice(0, 14).map((mix) => (
                      <ShelfCard
                        key={mix.id}
                        title={mix.title}
                        subtitle={mix.description || "Spotify Mix"}
                        coverUrl={mix.cover_url}
                        sizePx={544}
                        onOpen={() => openSpotifyMixOrPlaylist(mix)}
                      />
                    ))}
                  </ShelfSection>
                )}

                {homeChip === "all" &&
                  ytmMixesPage &&
                  ytmMixesPage.sections.some((s) => s.items.length > 0) && (
                    <ShelfSection title="Mixed for you on YouTube Music" layout="carousel">
                      {ytmMixesPage.sections
                        .flatMap((s) => s.items)
                        .slice(0, 14)
                        .map((item, j) => (
                          <ShelfCard
                            key={`ytm-mix-${item.playlist_id ?? item.browse_id ?? j}`}
                            title={item.title}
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
                            subtitle={mix.subtitle}
                            coverUrl={cover}
                            editorialMix={{
                              badge: mix.id.includes("repeat") ? "Heavy Rotation" : "Sonora Mix",
                              paletteIndex: mIdx,
                            }}
                            fallbackArtist={mix.tracks[0]?.artist}
                            sizePx={480}
                            onOpen={() => {
                              setActivePlaylist({
                                summary: {
                                  id: mix.id,
                                  name: mix.title,
                                  position: 0,
                                  track_count: mix.tracks.length,
                                  cover_url: cover,
                                  collage_urls: [],
                                  source: "sonora-mix",
                                },
                                tracks: mix.tracks,
                              });
                              setPlaylistRenameDraft(null);
                              navigate("playlist");
                            }}
                            onPlay={() => playFromList(mix.tracks, 0)}
                          />
                        );
                      })}
                    </ShelfSection>
                  );
                })()}

                {homeChip === "liked" && (
                  <section className="section-block">
                    <h2 className="section-heading">Liked songs</h2>
                    <div className="track-list">
                      {likedTracks.map((t, idx) => (
                        <TrackRow
                          key={t.id}
                          track={t}
                          active={currentSong?.id === t.id}
                          liked={likedIds.has(t.id)}
                          downloaded={downloadedIds.has(t.id)}
                          downloading={downloadingIds.has(t.id)}
                          compact={compactRows}
                          showAlbum
                          onPlay={() => playFromList(likedTracks, idx)}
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

                {homeChip === "playlists" && (
                  <section className="section-block">
                    <h2 className="section-heading">Your playlists</h2>
                    <div className="shelf-grid">
                      {playlists.map((p) => {
                        const spMeta = spotifySyncByLocalId.get(p.id);
                        return (
                          <ShelfCard
                            key={p.id}
                            title={p.name}
                            subtitle={[p.folder_name || spMeta?.folder_name, `${p.track_count} songs`].filter(Boolean).join(" · ")}
                            coverUrl={p.cover_url || spMeta?.cover_url}
                            collageUrls={p.collage_urls}
                            sizePx={480}
                            onOpen={() => openLocalPlaylistById(p.id, p)}
                            onPlay={() =>
                              api.getPlaylistTracks(p.id).then((ts) => {
                                if (ts.length > 0) playFromList(ts, 0);
                              })
                            }
                          />
                        );
                      })}
                    </div>
                  </section>
                )}

                {homeChip === "all" && tasteTracks.length > 0 && (
                  <section className="section-block">
                    <div className="section-head">
                      <h2 className="section-heading">Picked for your taste</h2>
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
                  (filteredHomePage ?? homePage)?.sections.map((sec, i) => (
                    <ShelfSection
                      key={`${sec.title}-${i}`}
                      title={sec.title || "For you"}
                      layout="carousel"
                    >
                      {sec.items.map((item, j) => {
                        const artistCard = isArtistCard(item);
                        return (
                          <ShelfCard
                            key={`${item.title}-${j}`}
                            title={item.title}
                            subtitle={item.subtitle}
                            coverUrl={item.thumbnail_url}
                            videoId={item.video_id}
                            fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                            round={artistCard}
                            artistFallback={artistCard}
                            sizePx={480}
                            onOpen={() => openShelfItem(item)}
                            onPlay={artistCard ? undefined : () => playShelfItem(item)}
                          />
                        );
                      })}
                    </ShelfSection>
                  ))}
              </div>
            )}

            {tab === "explore" && (
              <div className="view-enter">
                <div className="hero-header">
                  <h1 className="hero-title">Explore</h1>
                  <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    <button
                      type="button"
                      className="pill-btn"
                      onClick={() => openBrowse("New releases", "FEmusic_new_releases")}
                    >
                      New releases
                    </button>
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
                      options={[
                        { value: "US", label: "Charts: United States" },
                        { value: "IN", label: "Charts: India" },
                        { value: "GB", label: "Charts: United Kingdom" },
                        { value: "CA", label: "Charts: Canada" },
                        { value: "AU", label: "Charts: Australia" },
                        { value: "DE", label: "Charts: Germany" },
                        { value: "JP", label: "Charts: Japan" },
                        { value: "KR", label: "Charts: South Korea" },
                        { value: "ZZ", label: "Charts: Global" },
                      ]}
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
                  </div>
                </div>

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
                          subtitle={item.subtitle}
                          coverUrl={item.thumbnail_url}
                          videoId={item.video_id}
                          fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                          round={artistCard}
                          artistFallback={artistCard}
                          sizePx={480}
                          onOpen={() => openShelfItem(item)}
                          onPlay={artistCard ? undefined : () => playShelfItem(item)}
                        />
                      );
                    })}
                  </ShelfSection>
                ))}
              </div>
            )}

            {tab === "radio" && (
              <RadioView
                stations={radioStations}
                loading={radioLoading}
                activeStationUrl={activeRadio?.stream_url ?? null}
                onSearch={(q) => {
                  setRadioLoading(true);
                  api.fetchRadioStations(q).then(setRadioStations).finally(() => setRadioLoading(false));
                }}
                onPlayStation={playRadioStation}
              />
            )}

            {tab === "search" && (
              <SearchView
                query={searchQuery}
                bundle={searchBundle}
                searching={searching}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                currentSongId={currentSong?.id ?? null}
                compact={compactRows}
                onQueryChange={setSearchQuery}
                onSubmit={runSearch}
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onOpenArtist={openArtist}
                onOpenBrowse={openBrowse}
                onContextMenu={openTrackMenu}
              />
            )}

            {tab === "history" && (
              <div className="view-enter">
                <div className="hero-header">
                  <h1 className="hero-title">History</h1>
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
                    <span>Sync YT Music history</span>
                  </button>
                </div>
                <div className="track-list">
                  {recent.map((entry, idx) => (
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
                      onPlay={() => playFromList(recent.map((r) => r.track), idx)}
                      onToggleLike={() => handleToggleLike(entry.track)}
                      onOpenArtist={openArtist}
                      onOpenAlbum={openBrowse}
                      onDownload={() => handleDownload(entry.track)}
                      onAddToPlaylist={() => setPlaylistPickerTrack(entry.track)}
                      onContextMenu={openTrackMenu}
                    />
                  ))}
                </div>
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
                        <span>Sync YT Music likes</span>
                      </button>
                    )}
                    {likedTracks.length > 0 && (
                      <button
                        type="button"
                        className="pill-btn primary"
                        onClick={() => playFromList(likedTracks, 0)}
                      >
                        <Play size={14} fill="currentColor" />
                        <span>Play all</span>
                      </button>
                    )}
                  </div>
                </div>
                <div className="track-list">
                  {likedTracks.map((t, idx) => (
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
                      onPlay={() => playFromList(likedTracks, idx)}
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

            {tab === "replay" && (
              <ReplayView
                stats={replayStats}
                days={replayDays}
                likedIds={likedIds}
                currentSongId={currentSong?.id ?? null}
                compact={compactRows}
                onChangeDays={async (d) => {
                  setReplayDays(d);
                  setReplayStats(await api.getReplayStats(d));
                }}
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onOpenAlbum={openBrowse}
                onContextMenu={openTrackMenu}
              />
            )}

            {tab === "library" && (
              <div className="view-enter">
                <div className="hero-header">
                  <h1 className="hero-title">Playlists</h1>
                  <div style={{ display: "flex", gap: 8 }}>
                    {integrations?.ytm_signed_in && (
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
                        <span>Sync YTM library</span>
                      </button>
                    )}
                    <button
                      type="button"
                      className="pill-btn primary"
                      onClick={async () => {
                        const name = `Playlist ${playlists.length + 1}`;
                        setPlaylists(await api.createPlaylist(name));
                      }}
                    >
                      <Plus size={14} />
                      <span>New playlist</span>
                    </button>
                  </div>
                </div>
                <div className="shelf-grid">
                  {playlists.map((p) => {
                    const spMeta = spotifySyncByLocalId.get(p.id);
                    const owner = p.owner_name || spMeta?.owner_name;
                    const folder = p.folder_name || spMeta?.folder_name;
                    const isSpotify = p.source === "spotify" || Boolean(spMeta);
                    return (
                      <ShelfCard
                        key={p.id}
                        title={p.name}
                        subtitle={[
                          folder,
                          isSpotify && owner ? `by ${owner}` : null,
                          `${p.track_count} songs`,
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                        coverUrl={p.cover_url || spMeta?.cover_url}
                        collageUrls={p.collage_urls}
                        sizePx={480}
                        onOpen={() => openLocalPlaylistById(p.id, p)}
                        onPlay={() =>
                          api.getPlaylistTracks(p.id).then((ts) => {
                            if (ts.length > 0) playFromList(ts, 0);
                          })
                        }
                      />
                    );
                  })}
                </div>

                {ytmLibrary && ytmLibrary.playlists.length > 0 && (
                  <ShelfSection title="YouTube Music playlists" layout="carousel">
                    {ytmLibrary.playlists.map((item, idx) => (
                      <ShelfCard
                        key={`ytmpl-${item.browse_id ?? idx}`}
                        title={item.title}
                        subtitle={item.subtitle || "YouTube Music"}
                        coverUrl={item.thumbnail_url}
                        sizePx={480}
                        onOpen={() =>
                          item.browse_id &&
                          openBrowse(item.title, item.browse_id, item.params, item.playlist_id)
                        }
                        onPlay={() => playShelfItem(item)}
                      />
                    ))}
                  </ShelfSection>
                )}

                {ytmLibrary && ytmLibrary.albums.length > 0 && (
                  <ShelfSection title="Saved albums" layout="carousel">
                    {ytmLibrary.albums.map((item, idx) => (
                      <ShelfCard
                        key={`ytmalb-${item.browse_id ?? idx}`}
                        title={item.title}
                        subtitle={item.subtitle}
                        coverUrl={item.thumbnail_url}
                        sizePx={480}
                        onOpen={() =>
                          item.browse_id && openBrowse(item.title, item.browse_id, item.params)
                        }
                        onPlay={() => playShelfItem(item)}
                      />
                    ))}
                  </ShelfSection>
                )}

                {ytmLibrary && ytmLibrary.artists.length > 0 && (
                  <ShelfSection title="Subscribed artists" layout="carousel">
                    {ytmLibrary.artists.map((item, idx) => (
                      <ShelfCard
                        key={`ytmar-${item.browse_id ?? idx}`}
                        title={item.title}
                        subtitle={item.subtitle || "Artist"}
                        coverUrl={item.thumbnail_url}
                        round
                        artistFallback
                        sizePx={480}
                        onOpen={() => openArtist(item.title, item.browse_id)}
                      />
                    ))}
                  </ShelfSection>
                )}
              </div>
            )}

            {tab === "playlist" && activePlaylist && (
              <div className="view-enter">
                <div className="detail-banner">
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
                  <div className="detail-hero">
                    <CoverArt
                      src={
                        activePlaylist.summary.cover_url ??
                        activePlaylist.tracks[0]?.thumbnail_url
                      }
                      collageUrls={activePlaylist.summary.collage_urls}
                      title={activePlaylist.summary.name}
                      className="detail-cover"
                      sizePx={640}
                    />
                    <div className="detail-meta">
                      <span className="detail-kind">
                        {[
                          activePlaylist.summary.source === "spotify" ? "Spotify Playlist" : "Playlist",
                          activePlaylist.summary.folder_name,
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </span>
                      {playlistRenameDraft !== null ? (
                        <form
                          style={{ display: "flex", gap: 8, marginTop: 6 }}
                          onSubmit={async (e) => {
                            e.preventDefault();
                            if (!playlistRenameDraft.trim()) return;
                            const updated = await api.renamePlaylist(
                              activePlaylist.summary.id,
                              playlistRenameDraft
                            );
                            setPlaylists(updated);
                            setActivePlaylist({
                              ...activePlaylist,
                              summary: {
                                ...activePlaylist.summary,
                                name: playlistRenameDraft.trim(),
                              },
                            });
                            setPlaylistRenameDraft(null);
                          }}
                        >
                          <input
                            className="field-input"
                            value={playlistRenameDraft}
                            onChange={(e) => setPlaylistRenameDraft(e.target.value)}
                            autoFocus
                          />
                          <button type="submit" className="pill-btn primary">
                            Save
                          </button>
                        </form>
                      ) : (
                        <h1 className="hero-title">{activePlaylist.summary.name}</h1>
                      )}
                      <p className="settings-desc">
                        {[
                          activePlaylist.summary.owner_name ? `By ${activePlaylist.summary.owner_name}` : null,
                          `${activePlaylist.tracks.length} songs`,
                          formatRuntimeSummary(activePlaylist.tracks),
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </p>
                      <div className="detail-actions">
                        {activePlaylist.tracks.length > 0 && (
                          <>
                            <button
                              type="button"
                              className="pill-btn primary"
                              onClick={() => playFromList(activePlaylist.tracks, 0)}
                            >
                              <Play size={14} fill="currentColor" />
                              <span>Play</span>
                            </button>
                            <button
                              type="button"
                              className={`pill-btn${shuffled ? " active" : ""}`}
                              onClick={() => playShuffled(activePlaylist.tracks)}
                            >
                              <Shuffle size={14} />
                              <span>Shuffle</span>
                            </button>
                            <WarmTooltip label="Download all offline">
                              <button
                                type="button"
                                className="detail-circle-btn"
                                aria-label="Download all offline"
                                onClick={async () => {
                                  const pending = activePlaylist.tracks.filter((t) => !downloadedIds.has(t.id));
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
                                <Download size={15} />
                              </button>
                            </WarmTooltip>
                          </>
                        )}
                        {(() => {
                          const linkedSp = spotifySyncByLocalId.get(activePlaylist.summary.id);
                          if (!linkedSp) return null;
                          return (
                            <WarmTooltip label="Refresh from Spotify">
                              <button
                                type="button"
                                className="detail-circle-btn"
                                aria-label="Refresh from Spotify"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  showToast(`Refreshing ${linkedSp.title}`);
                                  try {
                                    const res = await api.syncSpotifyPlaylist(linkedSp.source_url, true);
                                    setSpotifySyncs((prev) => [
                                      ...prev.filter((x) => x.id !== res.link.id),
                                      res.link,
                                    ]);
                                    await openLocalPlaylistById(res.link.local_playlist_id, {
                                      name: res.link.title,
                                      cover_url: res.link.cover_url,
                                      source: "spotify",
                                      folder_name: res.link.folder_name,
                                      owner_name: res.link.owner_name,
                                    });
                                    showToast(`Refreshed (${res.matched_tracks.length} tracks)`);
                                  } catch (err) {
                                    showToast(String(err));
                                  } finally {
                                    setBusy(false);
                                  }
                                }}
                              >
                                <RefreshCw size={15} className={busy ? "spin" : undefined} />
                              </button>
                            </WarmTooltip>
                          );
                        })()}
                        {activePlaylist.summary.source !== "sonora-mix" && (
                          <>
                            <WarmTooltip label="Rename playlist">
                              <button
                                type="button"
                                className="detail-circle-btn"
                                aria-label="Rename playlist"
                                onClick={() => setPlaylistRenameDraft(activePlaylist.summary.name)}
                              >
                                <Pencil size={14} />
                              </button>
                            </WarmTooltip>
                            <HoldButton
                              size="sm"
                              radius={999}
                              holdTime={650}
                              doneLabel="Deleted"
                              icon={<Trash2 size={14} />}
                              onHold={async () => {
                                setPlaylists(await api.deletePlaylist(activePlaylist.summary.id));
                                navigate("library");
                              }}
                            >
                              Delete
                            </HoldButton>
                          </>
                        )}
                      </div>
                    </div>
                  </div>
                </div>

                {activePlaylist.tracks.length > 0 && (
                  <div className="track-table-head">
                    <span className="track-table-head-num">#</span>
                    <span className="track-table-head-spacer" />
                    <span className="track-table-head-title">Title</span>
                    <span className="track-table-head-album">Album</span>
                    <span className="track-table-head-actions" />
                    <span className="track-table-head-dur">Time</span>
                  </div>
                )}

                <div className="track-list">
                  {activePlaylist.tracks.map((t, idx) => (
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
                      onPlay={() => playFromList(activePlaylist.tracks, idx)}
                      onToggleLike={() => handleToggleLike(t)}
                      onOpenArtist={openArtist}
                      onOpenAlbum={openBrowse}
                      onDownload={() => handleDownload(t)}
                      onContextMenu={openTrackMenu}
                      onRemove={async () => {
                        const nextTracks = await api.removePlaylistTrack(activePlaylist.summary.id, idx);
                        setActivePlaylist({ ...activePlaylist, tracks: nextTracks });
                        setPlaylists(await api.bootstrap().then((b) => b.playlists));
                      }}
                    />
                  ))}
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
                  {(browseDetail.page?.thumbnail_url ??
                    browseDetail.initialThumb ??
                    browseDetail.page?.tracks[0]?.thumbnail_url) && (
                    <img
                      className="detail-banner-blur"
                      src={
                        upgradeThumbUrl(
                          browseDetail.page?.thumbnail_url ??
                            browseDetail.initialThumb ??
                            browseDetail.page?.tracks[0]?.thumbnail_url,
                          720
                        )!
                      }
                      alt=""
                      aria-hidden="true"
                    />
                  )}
                  <div className="detail-banner-scrim" />
                  <div className="detail-hero">
                    <CoverArt
                      src={
                        browseDetail.page?.thumbnail_url ??
                        browseDetail.initialThumb ??
                        browseDetail.page?.tracks[0]?.thumbnail_url
                      }
                      fallbackArtist={browseDetail.artist ?? ""}
                      title={browseDetail.title}
                      className="detail-cover"
                      sizePx={720}
                    />
                    <div className="detail-meta">
                      <span className="detail-kind">Collection</span>
                      <h1 className="hero-title">{browseDetail.title}</h1>
                      <p className="settings-desc">
                        {browseDetail.page?.subtitle ||
                          (browseDetail.page ? `${browseDetail.page.tracks.length} songs` : "Loading tracks")}
                      </p>
                      {browseDetail.page && browseDetail.page.tracks.length > 0 && (
                        <div className="detail-actions">
                          <button
                            type="button"
                            className="pill-btn primary"
                            onClick={() => playFromList(browseDetail.page!.tracks, 0)}
                          >
                            <Play size={14} fill="currentColor" />
                            <span>Play all</span>
                          </button>
                          <button
                            type="button"
                            className="pill-btn"
                            onClick={() => playShuffled(browseDetail.page!.tracks)}
                          >
                            <Shuffle size={14} />
                            <span>Shuffle</span>
                          </button>
                          <WarmTooltip label="Start radio">
                            <button
                              type="button"
                              className="detail-circle-btn"
                              aria-label="Start radio"
                              onClick={() => startRadioFor(browseDetail.page!.tracks[0])}
                            >
                              <Radio size={15} />
                            </button>
                          </WarmTooltip>
                          {integrations?.ytm_signed_in && browseDetail.page.playlist_id && (
                            <WarmTooltip
                              label={browseDetail.page.is_saved ? "Saved in library" : "Save to library"}
                            >
                              <button
                                type="button"
                                className={`detail-circle-btn${browseDetail.page.is_saved ? " lit" : ""}`}
                                aria-pressed={Boolean(browseDetail.page.is_saved)}
                                aria-label={browseDetail.page.is_saved ? "Saved in library" : "Save to library"}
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
                                {browseDetail.page.is_saved ? <Check size={15} /> : <Bookmark size={15} />}
                              </button>
                            </WarmTooltip>
                          )}
                        </div>
                      )}
                    </div>
                  </div>
                </div>

                {browseDetail.page && browseDetail.page.tracks.length > 0 && (
                  <>
                    <div className="track-table-head">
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
                          onPlay={() => playFromList(browseDetail.page!.tracks, idx)}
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
                          subtitle={item.subtitle}
                          coverUrl={item.thumbnail_url}
                          videoId={item.video_id}
                          fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                          round={artistCard}
                          artistFallback={artistCard}
                          sizePx={480}
                          onOpen={() => openShelfItem(item)}
                          onPlay={artistCard ? undefined : () => playShelfItem(item)}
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
              const releaseShelf = artistView.page?.sections.find((s) => {
                const l = s.title.toLowerCase();
                return l.includes("single") || l.includes("album") || l.includes("release");
              });
              const latestRelease = releaseShelf?.items[0] ?? null;
              const songCols: Track[][] = [];
              const allArtistTracks = artistView.page?.tracks ?? [];
              for (let k = 0; k < allArtistTracks.length; k += 4) {
                songCols.push(allArtistTracks.slice(k, k + 4));
              }

              return (
                <div className="view-enter">
                  {/* Full-width mobile-style centered Artist Hero */}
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
                    <div className="artist-mobile-center">
                      <CoverArt
                        src={pfpSrc}
                        title={artistView.name}
                        className="artist-center-pfp"
                        round
                        artistFallback
                        sizePx={544}
                      />
                      <h1 className="artist-center-name">{artistView.name}</h1>
                      {artistView.page?.subscriber_count && (
                        <div className="settings-desc" style={{ marginTop: 4 }}>
                          {artistView.page.subscriber_count}
                        </div>
                      )}

                      {allArtistTracks.length > 0 && (
                        <div className="artist-hero-bubbles">
                          <button
                            type="button"
                            className={`hero-bubble${shuffled ? " primary" : ""}`}
                            title="Shuffle artist"
                            aria-pressed={shuffled}
                            onClick={() => playShuffled(allArtistTracks)}
                          >
                            <Shuffle size={18} />
                          </button>
                          <button
                            type="button"
                            className="hero-bubble primary"
                            title="Play top songs"
                            onClick={() => playFromList(allArtistTracks, 0)}
                          >
                            <Play size={22} fill="currentColor" style={{ marginLeft: 2 }} />
                          </button>
                          <button
                            type="button"
                            className="hero-bubble"
                            title="Artist radio"
                            onClick={() => startRadioFor(allArtistTracks[0])}
                          >
                            <Radio size={18} />
                          </button>
                          {integrations?.ytm_signed_in &&
                            (artistView.page?.channel_id || artistView.browseId) && (
                              <button
                                type="button"
                                className={`pill-btn${artistView.page?.is_subscribed ? " primary active" : ""}`}
                                aria-pressed={Boolean(artistView.page?.is_subscribed)}
                                onClick={async () => {
                                  const cid =
                                    artistView.page?.channel_id ?? artistView.browseId!;
                                  const nextSub = !artistView.page?.is_subscribed;
                                  try {
                                    await api.toggleSubscribeArtist(cid, nextSub);
                                    setArtistView((cur) =>
                                      cur && cur.page
                                        ? {
                                            ...cur,
                                            page: { ...cur.page, is_subscribed: nextSub },
                                          }
                                        : cur
                                    );
                                    showToast(
                                      nextSub ? `Subscribed to ${artistView.name}` : "Unsubscribed"
                                    );
                                  } catch (e) {
                                    showToast(String(e));
                                  }
                                }}
                              >
                                {artistView.page?.is_subscribed ? "Subscribed" : "Subscribe"}
                              </button>
                            )}
                        </div>
                      )}
                    </div>
                  </div>

                  {/* Mobile Latest Release Glass Card */}
                  {latestRelease && latestRelease.browse_id && (
                    <section className="section-block">
                      <button
                        type="button"
                        className="latest-release-card"
                        onClick={() => openBrowse(latestRelease.title, latestRelease.browse_id!)}
                      >
                        <CoverArt
                          src={latestRelease.thumbnail_url}
                          fallbackArtist={artistView.name}
                          title={latestRelease.title}
                          className="latest-release-art"
                          sizePx={320}
                        />
                        <div className="latest-release-meta">
                          {latestRelease.subtitle && (
                            <div className="settings-desc">{latestRelease.subtitle}</div>
                          )}
                          <div className="latest-release-title">{latestRelease.title}</div>
                          <div className="settings-desc">Latest release</div>
                        </div>
                      </button>
                    </section>
                  )}

                  {/* Mobile 4-per-column Horizontal Top Songs */}
                  {allArtistTracks.length > 0 && (
                    <section className="section-block">
                      <h2 className="section-heading">Top songs</h2>
                      <div className="mobile-songs-columns">
                        {songCols.map((col, ci) => (
                          <div key={ci} className="mobile-song-col">
                            {col.map((t, ri) => {
                              const idx = ci * 4 + ri;
                              return (
                                <TrackRow
                                  key={`${t.id}-${idx}`}
                                  track={t}
                                  active={currentSong?.id === t.id}
                                  liked={likedIds.has(t.id)}
                                  downloaded={downloadedIds.has(t.id)}
                                  downloading={downloadingIds.has(t.id)}
                                  compact={compactRows}
                                  onPlay={() => playFromList(allArtistTracks, idx)}
                                  onToggleLike={() => handleToggleLike(t)}
                                  onOpenArtist={openArtist}
                                  onOpenAlbum={openBrowse}
                                  onDownload={() => handleDownload(t)}
                                  onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                                  onContextMenu={openTrackMenu}
                                />
                              );
                            })}
                          </div>
                        ))}
                      </div>
                    </section>
                  )}

                  {/* Mobile Horizontal Shelves (Albums, Singles & EPs, Featured on, Related artists; NO Show More buttons) */}
                  {artistView.page?.sections.map((sec, i) => (
                    <ShelfSection
                      key={`${sec.title}-${i}`}
                      title={sec.title || "Discography"}
                      layout="carousel"
                    >
                      {sec.items.map((item, j) => {
                        const isArtistItem = isArtistCard(item);
                        return (
                          <ShelfCard
                            key={`${item.title}-${j}`}
                            title={item.title}
                            subtitle={item.subtitle}
                            coverUrl={item.thumbnail_url}
                            videoId={item.video_id}
                            fallbackArtist={artistView.name}
                            round={isArtistItem}
                            artistFallback={isArtistItem}
                            sizePx={480}
                            onOpen={() => openShelfItem(item, artistView.name)}
                            onPlay={isArtistItem ? undefined : () => playShelfItem(item, artistView.name)}
                          />
                        );
                      })}
                    </ShelfSection>
                  ))}

                  {artistView.page?.subtitle && (
                    <section className="section-block">
                      <h2 className="section-heading">About the artist</h2>
                      <p className="settings-desc" style={{ maxWidth: 760, lineHeight: 1.65 }}>
                        {artistView.page.subtitle}
                      </p>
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
                  const pl = playlists.find((p) => p.id === s.local_playlist_id);
                  return Boolean(pl?.source === "spotify" || !s.owner_name || s.id === "liked-songs");
                }
                return (s.folder_name ?? "") === spotifyFolderFilter;
              });
              return (
                <div className="view-enter">
                  <div className="hero-header">
                    <h1 className="hero-title">Spotify playlist sync</h1>
                    {integrations?.spotify_connected ? (
                      <button
                        type="button"
                        className="pill-btn primary"
                        disabled={busy}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            const [pls, links] = await api.syncSpotifyAccount();
                            setPlaylists(pls);
                            setSpotifySyncs(links);
                            api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
                            showToast(`Synced ${links.length} Spotify playlists`);
                          } catch (e) {
                            showToast(String(e));
                          } finally {
                            setSpotifySyncProgress(null);
                            setBusy(false);
                          }
                        }}
                      >
                        <RefreshCw size={14} />
                        <span>{busy ? "Syncing" : "Sync full Spotify account"}</span>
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
                  </div>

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
                          />
                        ))}
                      </div>
                    </section>
                  )}

                  <form
                    onSubmit={async (e) => {
                      e.preventDefault();
                      if (!spotifyUrlDraft.trim()) return;
                      setBusy(true);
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
                        showToast(`Synced "${res.link.title}" (${res.matched_tracks.length} tracks)`);
                      } catch (err) {
                        showToast(String(err));
                      } finally {
                        setBusy(false);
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
                    <button type="submit" className="pill-btn primary" disabled={busy}>
                      <RefreshCw size={14} />
                      <span>{busy ? "Syncing" : "Add playlist"}</span>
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
                    <div className="settings-group">
                      <div className="settings-row">
                        <div>
                          <div className="settings-title">No synced Spotify playlists</div>
                          <div className="settings-desc">
                            Connect Spotify or paste any playlist URL to mirror folders and created playlists automatically
                          </div>
                        </div>
                      </div>
                    </div>
                  ) : (
                    <div className="shelf-grid">
                      {filteredSpotifySyncs.map((s) => (
                        <ShelfCard
                          key={s.id}
                          title={s.title}
                          subtitle={[
                            `${s.track_count} songs`,
                            s.folder_name,
                            s.owner_name ? `by ${s.owner_name}` : null,
                          ]
                            .filter(Boolean)
                            .join(" · ")}
                          coverUrl={s.cover_url}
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
                              if (ts.length > 0) playFromList(ts, 0);
                            })
                          }
                          cornerTools={
                            <>
                              <WarmTooltip label="Sync now" placement="bottom">
                                <button
                                  type="button"
                                  className="shelf-corner-btn"
                                  aria-label={`Sync ${s.title}`}
                                  disabled={busy}
                                  onClick={async () => {
                                    setBusy(true);
                                    showToast(`Syncing ${s.title}`);
                                    try {
                                      const res = await api.syncSpotifyPlaylist(s.source_url, true);
                                      setSpotifySyncs((prev) => [
                                        ...prev.filter((x) => x.id !== res.link.id),
                                        res.link,
                                      ]);
                                      setPlaylists(await api.bootstrap().then((b) => b.playlists));
                                      showToast(`Synced "${res.link.title}" (${res.matched_tracks.length} tracks)`);
                                    } catch (err) {
                                      showToast(String(err));
                                    } finally {
                                      setBusy(false);
                                    }
                                  }}
                                >
                                  <RefreshCw size={13} className={busy ? "spin" : undefined} />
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

            {tab === "settings" && config && (
              <SettingsView
                config={config}
                integrations={integrations}
                profile={profile}
                hardwareSampleRateHz={engineRef.current?.getSampleRateHz() ?? null}
                onUpdateConfig={updateCfg}
                onRefreshIntegrations={refreshIntegrations}
                onNotify={showToast}
              />
            )}
          </div>
        </main>

        {inspectorOpen && (
          <InspectorPane
            tab={inspectorTab}
            onTabChange={setInspectorTab}
            onClose={() => setInspectorOpen(false)}
            queue={queue}
            queueIndex={queueIndex}
            currentSong={currentSong}
            playing={playing}
            engine={engineRef.current}
            positionMs={currentSec * 1000}
            lyrics={lyrics}
            lyricsLoading={lyricsLoading}
            syncOffsetMs={lyricsOffsetMs}
            onSyncOffsetChange={setLyricsOffsetMs}
            artistPhotoUrl={activeArtistPhoto}
            bio={bio}
            streamInfo={streamInfo}
            autoPlayRadio={config?.auto_play_radio ?? true}
            onToggleAutoPlay={() => updateCfg({ auto_play_radio: !(config?.auto_play_radio ?? true) })}
            onSelectIndex={(idx) => playFromList(queue, idx)}
            onMoveQueue={(from, to) => {
              const next = [...queue];
              const [moved] = next.splice(from, 1);
              next.splice(to, 0, moved);
              let nextIdx = queueIndex;
              if (queueIndex === from) nextIdx = to;
              else if (from < queueIndex && to >= queueIndex) nextIdx -= 1;
              else if (from > queueIndex && to <= queueIndex) nextIdx += 1;
              setQueue(next);
              setQueueIndex(nextIdx);
            }}
            onRemoveQueue={(idx) => {
              const next = queue.filter((_, i) => i !== idx);
              setQueue(next);
              if (idx < queueIndex) setQueueIndex((q) => q - 1);
              else if (idx === queueIndex && next.length === 0) {
                setQueueIndex(-1);
                engineRef.current?.pause();
              }
            }}
            onClearQueue={() => {
              if (!currentSong) return;
              setQueue([currentSong]);
              setQueueIndex(0);
            }}
            onSaveQueuePlaylist={async () => {
              if (queue.length === 0) return;
              const name = `Queue · ${new Date().toLocaleDateString()}`;
              const pls = await api.createPlaylist(name);
              const created = pls[pls.length - 1];
              if (created) {
                for (const t of queue) {
                  await api.addTrackToPlaylist(created.id, t);
                }
                setPlaylists(await api.bootstrap().then((b) => b.playlists));
                showToast(`Saved "${name}"`);
              }
            }}
            onSeekMs={(ms) => seekSecSynced(ms / 1000)}
            onOpenArtist={openArtist}
            onOpenAlbum={openBrowse}
            onContextMenu={openTrackMenu}
          />
        )}
      </div>

      {/* Bottom Desktop Player Dock */}
      <footer className="player-dock">
        <div className="dock-left">
          {activeRadio ? (
            <>
              <div className="dock-cover" style={{ display: "grid", placeItems: "center" }}>
                {activeRadio.favicon ? (
                  <img className="dock-cover" src={activeRadio.favicon} alt="" />
                ) : (
                  <Radio size={18} color="var(--accent)" />
                )}
              </div>
              <div className="dock-meta">
                <div className="dock-title">{activeRadio.name}</div>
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
                <div className="dock-title" onClick={() => setFullscreenOpen(true)}>
                  {currentSong.title}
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
                    size={16}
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
                    <ListPlus size={15} />
                  </button>
                </WarmTooltip>
              </div>
            </>
          ) : (
            <div style={{ display: "flex", alignItems: "center", gap: 10, color: "var(--text-muted)" }}>
              <Music size={16} />
              <span style={{ fontSize: 13 }}>Select a track to play</span>
            </div>
          )}
        </div>

        <div className="dock-center">
          <div className="dock-transport">
            <WarmTooltip label={shuffled ? "Disable shuffle" : "Shuffle"}>
              <button
                type="button"
                className={`icon-btn${shuffled ? " lit" : ""}`}
                aria-pressed={shuffled}
                onClick={toggleShuffle}
                aria-label="Shuffle"
              >
                <Shuffle size={15} />
              </button>
            </WarmTooltip>
            <WarmTooltip label="Previous">
              <button type="button" className="icon-btn" onClick={() => stepQueue(-1)} aria-label="Previous">
                <SkipBack size={18} />
              </button>
            </WarmTooltip>
            <WarmTooltip label={playing ? "Pause" : "Play"}>
              <button type="button" className="play-btn-md" onClick={togglePlay} aria-label={playing ? "Pause" : "Play"}>
                {playing ? (
                  <Pause size={17} fill="currentColor" />
                ) : (
                  <Play size={17} fill="currentColor" style={{ marginLeft: 2 }} />
                )}
              </button>
            </WarmTooltip>
            <WarmTooltip label="Next">
              <button type="button" className="icon-btn" onClick={() => stepQueue(1)} aria-label="Next">
                <SkipForward size={18} />
              </button>
            </WarmTooltip>
            <WarmTooltip label={`Repeat: ${repeatMode}`}>
              <button
                type="button"
                className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
                aria-pressed={repeatMode !== "off"}
                onClick={cycleRepeat}
                aria-label={`Repeat: ${repeatMode}`}
              >
                {repeatMode === "one" ? <Repeat1 size={15} /> : <Repeat size={15} />}
              </button>
            </WarmTooltip>
          </div>

          <div className="dock-scrub">
            <span className="scrub-time">{formatDuration(currentSec)}</span>
            <ElasticSlider
              ariaLabel="Playback position"
              min={0}
              max={durationSec > 0 ? durationSec : 1}
              step={0.25}
              value={Math.min(currentSec, durationSec || 1)}
              disabled={!currentSong}
              onChange={(val) => seekSecSynced(val)}
            />
            <span className="scrub-time">{formatDuration(durationSec)}</span>
          </div>
        </div>

        <div className="dock-right">
          {streamInfo && (
            <WarmTooltip label="Inspect Signal Path">
              <button
                type="button"
                className={`quality-pill${streamInfo.lossless ? " lossless" : ""}`}
                style={{ cursor: "pointer" }}
                onClick={() => setSignalPathOpen(true)}
              >
                {nativeAudioActive
                  ? streamInfo.lossless
                    ? "WASAPI · FLAC"
                    : "WASAPI"
                  : streamInfo.offline
                    ? "Offline"
                    : streamInfo.lossless
                      ? "FLAC"
                      : `${streamInfo.bitrate_kbps || 128}k`}
              </button>
            </WarmTooltip>
          )}

          <WarmTooltip label="Lyrics">
            <button
              type="button"
              className={`icon-btn${inspectorOpen && inspectorTab === "lyrics" ? " lit" : ""}`}
              aria-pressed={inspectorOpen && inspectorTab === "lyrics"}
              aria-label="Lyrics"
              onClick={() => {
                setInspectorTab("lyrics");
                setInspectorOpen((o) => (inspectorTab === "lyrics" ? !o : true));
              }}
            >
              <Mic2 size={15} />
            </button>
          </WarmTooltip>

          <WarmTooltip label="Up next">
            <button
              type="button"
              className={`icon-btn${inspectorOpen && inspectorTab === "queue" ? " lit" : ""}`}
              aria-pressed={inspectorOpen && inspectorTab === "queue"}
              aria-label="Up next"
              onClick={() => {
                setInspectorTab("queue");
                setInspectorOpen((o) => (inspectorTab === "queue" ? !o : true));
              }}
            >
              <ListMusic size={15} />
            </button>
          </WarmTooltip>

          <WarmTooltip label="Equalizer & speed">
            <button
              type="button"
              className={`icon-btn${eqPopoverOpen ? " lit" : ""}`}
              aria-pressed={eqPopoverOpen}
              aria-label="Equalizer & speed"
              onClick={() => setEqPopoverOpen((o) => !o)}
            >
              <SlidersHorizontal size={15} />
            </button>
          </WarmTooltip>

          <WarmTooltip label="Sleep timer">
            <button
              type="button"
              className={`icon-btn${sleepEndAt ? " lit" : ""}`}
              aria-pressed={Boolean(sleepEndAt)}
              aria-label="Sleep timer"
              onClick={() => setSleepPopoverOpen((o) => !o)}
            >
              <Moon size={15} />
            </button>
          </WarmTooltip>

          <div className="volume-wrap">
            <WarmTooltip label={volume === 0 ? "Unmute" : "Mute"}>
              <button
                type="button"
                className={`icon-btn${volume === 0 ? " lit" : ""}`}
                aria-pressed={volume === 0}
                onClick={toggleMute}
                aria-label={volume === 0 ? "Unmute" : "Mute"}
              >
                {volume === 0 ? <VolumeX size={15} /> : <Volume2 size={15} />}
              </button>
            </WarmTooltip>
            <ElasticSlider
              ariaLabel="Volume"
              min={0}
              max={100}
              step={1}
              value={volume}
              onChange={(v) => {
                setVolume(v);
                applyVolume01(v / 100);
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
                <Maximize2 size={15} />
              </button>
            </WarmTooltip>
          )}
        </div>
      </footer>

      {/* Immersive Fullscreen Player */}
      {fullscreenOpen && currentSong && config && (
        <FullscreenPlayer
          song={currentSong}
          playing={playing}
          liked={currentLiked}
          downloaded={downloadedIds.has(currentSong.id)}
          shuffled={shuffled}
          repeatMode={repeatMode}
          currentSec={currentSec}
          durationSec={durationSec}
          volume={volume}
          engine={engineRef.current}
          streamInfo={streamInfo}
          onOpenSignalPath={() => setSignalPathOpen(true)}
          lyrics={lyrics}
          lyricsLoading={lyricsLoading}
          syncOffsetMs={lyricsOffsetMs}
          onSyncOffsetChange={setLyricsOffsetMs}
          queue={queue}
          queueIndex={queueIndex}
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
            setVolume(v);
            applyVolume01(v / 100);
          }}
          onToggleMute={toggleMute}
          onSelectQueueIndex={(idx) => playFromList(queue, idx)}
          onRemoveQueueIndex={(idx) => {
            const next = queue.filter((_, i) => i !== idx);
            setQueue(next);
            if (idx < queueIndex) setQueueIndex((q) => q - 1);
            else if (idx === queueIndex && next.length === 0) {
              setQueueIndex(-1);
              engineRef.current?.pause();
            }
          }}
          onClearQueue={() => {
            if (!currentSong) return;
            setQueue([currentSong]);
            setQueueIndex(0);
          }}
          onSaveQueuePlaylist={async () => {
            if (queue.length === 0) return;
            const name = `Queue · ${new Date().toLocaleDateString()}`;
            const pls = await api.createPlaylist(name);
            const created = pls[pls.length - 1];
            if (created) {
              for (const t of queue) {
                await api.addTrackToPlaylist(created.id, t);
              }
              setPlaylists(await api.bootstrap().then((b) => b.playlists));
              showToast(`Saved "${name}"`);
            }
          }}
          onOpenArtist={openArtist}
          auroraStops={auroraPalette ?? undefined}
          lightMode={isLightTheme}
        />
      )}

      {/* Account Popover (Google Profile + Phone QR Login, zero manual secret boxes) */}
      {accountOpen && (
        <>
          <div
            className="popover-backdrop"
            onClick={() => {
              setAccountOpen(false);
              setAccountQrOpen(false);
            }}
          />
          <div className="floating-popover left-popover">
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

            <div style={{ display: "flex", flexWrap: "wrap", gap: 8, marginTop: 12 }}>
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
          </div>
        </>
      )}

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
                    setSleepEndAt(Date.now() + m * 60_000);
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
                    setSleepEndAt(null);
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

      {/* Add to Playlist Picker Modal (Create new + pick existing) */}
      {playlistPickerTrack && (
        <>
          <div
            className="popover-backdrop"
            onClick={() => {
              setPlaylistPickerTrack(null);
              setNewPlaylistDraft("");
            }}
          />
          <div className="floating-popover center-modal">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 10 }}>
              <span className="settings-title">Add to playlist</span>
              <button
                type="button"
                className="icon-btn"
                onClick={() => {
                  setPlaylistPickerTrack(null);
                  setNewPlaylistDraft("");
                }}
              >
                <X size={15} />
              </button>
            </div>
            <p className="settings-desc" style={{ marginBottom: 12 }}>
              {playlistPickerTrack.title} · {playlistPickerTrack.artist}
            </p>
            <form
              className="inline-form"
              style={{ marginBottom: 12 }}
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
                  .map((p) => (
                  <button
                    key={p.id}
                    type="button"
                    className="nav-row"
                    style={{ height: 46 }}
                    onClick={async () => {
                      await addTrackWithUndoToast(p.id, p.name, playlistPickerTrack);
                      setPlaylistPickerTrack(null);
                      setPlaylistFilterDraft("");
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
                    <span style={{ color: "var(--text-muted)", fontSize: 12 }}>
                      {p.track_count}
                    </span>
                  </button>
                ))
              )}
            </div>
          </div>
        </>
      )}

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
