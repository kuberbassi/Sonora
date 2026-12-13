import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import {
  ChevronLeft,
  Compass,
  Disc3,
  Download,
  Heart,
  History,
  Home,
  Library,
  ListMusic,
  Maximize2,
  Mic2,
  Minus,
  Moon,
  Music,
  PanelLeftClose,
  PanelLeftOpen,
  Pause,
  Play,
  Plus,
  Radio,
  RefreshCw,
  Repeat,
  Search,
  Settings,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Sparkles,
  Square,
  User,
  Volume2,
  X,
} from "lucide-react";
import { api } from "./api";
import { ArtistLinks } from "./ArtistLinks";
import { SonoraMark } from "./SonoraMark";
import {
  EQ_PRESETS,
  SonoraAudioEngine,
  extractArtworkAccent,
  formatDuration,
} from "./audio/AudioEngine";
import { EqualizerPanel } from "./components/EqualizerPanel";
import { FullscreenPlayer } from "./components/FullscreenPlayer";
import { InspectorPane, type InspectorTab } from "./components/InspectorPane";
import { SettingsView } from "./components/SettingsView";
import { DownloadsView, RadioView, ReplayView, SearchView } from "./components/SubViews";
import { TrackRow } from "./components/TrackRow";
import type {
  AppConfig,
  BrowsePage,
  DownloadedTrack,
  IntegrationsStatus,
  LyricsBundle,
  PlayEntry,
  PlaylistSummary,
  RadioStation,
  ReplayStats,
  SearchBundle,
  SkipSegment,
  SongBio,
  SpotifySyncLink,
  StreamPlaybackInfo,
  Track,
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

function argbToHex(argb: number): string {
  return "#" + (argb & 0xffffff).toString(16).padStart(6, "0");
}

export const App: React.FC = () => {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [integrations, setIntegrations] = useState<IntegrationsStatus | null>(null);
  const [playlists, setPlaylists] = useState<PlaylistSummary[]>([]);
  const [likedIds, setLikedIds] = useState<Set<string>>(new Set());
  const [likedTracks, setLikedTracks] = useState<Track[]>([]);
  const [recent, setRecent] = useState<PlayEntry[]>([]);
  const [downloads, setDownloads] = useState<DownloadedTrack[]>([]);
  const [spotifySyncs, setSpotifySyncs] = useState<SpotifySyncLink[]>([]);

  const [tab, setTab] = useState<TabKey>("home");
  const [homeChip, setHomeChip] = useState<"all" | "recents" | "playlists" | "liked">("all");
  const [historyStack, setHistoryStack] = useState<TabKey[]>(["home"]);
  const [toast, setToast] = useState<string | null>(null);

  const [homePage, setHomePage] = useState<BrowsePage | null>(null);
  const [explorePage, setExplorePage] = useState<BrowsePage | null>(null);
  const [browseDetail, setBrowseDetail] = useState<{ title: string; page: BrowsePage | null } | null>(null);
  const [artistView, setArtistView] = useState<{ name: string; page: BrowsePage | null } | null>(null);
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
  const [repeatMode, setRepeatMode] = useState<"off" | "all" | "one">("off");
  const [volume, setVolume] = useState(80);
  const [streamInfo, setStreamInfo] = useState<StreamPlaybackInfo | null>(null);
  const [ambientHex, setAmbientHex] = useState<string | null>(null);

  const [lyrics, setLyrics] = useState<LyricsBundle | null>(null);
  const [lyricsLoading, setLyricsLoading] = useState(false);
  const [bio, setBio] = useState<SongBio | null>(null);
  const [skipSegments, setSkipSegments] = useState<SkipSegment[]>([]);

  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("queue");
  const [fullscreenOpen, setFullscreenOpen] = useState(false);
  const [accountOpen, setAccountOpen] = useState(false);
  const [eqPopoverOpen, setEqPopoverOpen] = useState(false);
  const [sleepPopoverOpen, setSleepPopoverOpen] = useState(false);
  const [sleepEndAt, setSleepEndAt] = useState<number | null>(null);
  const [sleepRemainingMin, setSleepRemainingMin] = useState<number | null>(null);
  const [playlistPickerTrack, setPlaylistPickerTrack] = useState<Track | null>(null);
  const [downloadingIds, setDownloadingIds] = useState<Set<string>>(new Set());

  const [cookieDraft, setCookieDraft] = useState("");
  const [spotifyUrlDraft, setSpotifyUrlDraft] = useState("");
  const [busy, setBusy] = useState(false);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const engineRef = useRef<SonoraAudioEngine | null>(null);
  const scrobbledCurrentRef = useRef<string | null>(null);
  const playStartWallRef = useRef<number>(0);

  const currentSong = queueIndex >= 0 && queueIndex < queue.length ? queue[queueIndex] : null;
  const currentLiked = currentSong ? likedIds.has(currentSong.id) : false;
  const downloadedIds = useMemo(() => new Set(downloads.map((d) => d.track.id)), [downloads]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = window.setTimeout(() => setToast(null), 3600);
    return () => window.clearTimeout(t);
  }, [toast]);

  const navigate = useCallback((next: TabKey) => {
    setTab(next);
    setHistoryStack((s) => [...s.slice(-19), next]);
  }, []);

  const refreshIntegrations = useCallback(async () => {
    try {
      setIntegrations(await api.getIntegrationsStatus());
    } catch {
      // ignore
    }
  }, []);

  // Bootstrap data + initial shelves + background due Spotify sync
  useEffect(() => {
    (async () => {
      try {
        const boot = await api.bootstrap();
        setConfig(boot.config);
        setPlaylists(boot.playlists);
        setLikedIds(new Set(boot.liked_ids));
        setRecent(boot.recent);
        setSpotifySyncs(boot.spotify_syncs);
        const [home, explore, dl, integ] = await Promise.allSettled([
          api.browseYtm("FEmusic_home"),
          api.browseYtm("FEmusic_explore"),
          api.listDownloads(),
          api.getIntegrationsStatus(),
        ]);
        if (home.status === "fulfilled") setHomePage(home.value);
        if (explore.status === "fulfilled") setExplorePage(explore.value);
        if (dl.status === "fulfilled") setDownloads(dl.value);
        if (integ.status === "fulfilled") setIntegrations(integ.value);
        api.syncDueSpotifyPlaylists().then(([pls, links]) => {
          setPlaylists(pls);
          setSpotifySyncs(links);
        }).catch(() => {});
      } catch (e) {
        showToast(String(e));
      }
    })();
  }, [showToast]);

  // Listen to native Google YTM & Spotify login events from popup windows
  useEffect(() => {
    const unlistenYtm = listen<boolean>("sonora://ytm-signed-in", async () => {
      await refreshIntegrations();
      showToast("Signed in to YouTube Music");
      const home = await api.browseYtm("FEmusic_home").catch(() => null);
      if (home) setHomePage(home);
    });
    const unlistenSp = listen<boolean>("sonora://spotify-connected", async () => {
      await refreshIntegrations();
      showToast("Connected Spotify — syncing playlists");
      try {
        const [pls, links] = await api.syncSpotifyAccount();
        setPlaylists(pls);
        setSpotifySyncs(links);
        showToast(`Synced ${links.length} Spotify playlists`);
      } catch (e) {
        showToast(String(e));
      }
    });
    return () => {
      unlistenYtm.then((u) => u());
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
    root.setAttribute("data-glass", config.glass_style.toLowerCase());
    root.setAttribute("data-reduce-motion", config.reduce_motion ? "true" : "false");
    const hex = config.color_from_artwork && ambientHex ? ambientHex : argbToHex(config.accent_argb);
    root.style.setProperty("--accent", hex);
    root.style.setProperty("--accent-soft", `${hex}26`);
  }, [config, ambientHex]);

  // Extract artwork tint cleanly on song change
  useEffect(() => {
    if (!config?.color_from_artwork || !currentSong?.thumbnail_url) {
      setAmbientHex(null);
      return;
    }
    let cancelled = false;
    extractArtworkAccent(currentSong.thumbnail_url).then((hex) => {
      if (!cancelled) setAmbientHex(hex);
    });
    return () => {
      cancelled = true;
    };
  }, [currentSong?.id, currentSong?.thumbnail_url, config?.color_from_artwork]);

  // Apply AudioEngine settings whenever config changes
  useEffect(() => {
    const eng = engineRef.current;
    if (!eng || !config) return;
    eng.setSpeed(config.playback_speed || 1.0);
    eng.setNormalize(config.normalize_volume);
    eng.setEqualizer(config.eq_bands?.length === 10 ? config.eq_bands : EQ_PRESETS.Flat);
  }, [config?.playback_speed, config?.normalize_volume, config?.eq_bands]);

  const stepQueueRef = useRef<(delta: number, autoEnded?: boolean) => void>(() => {});
  const currentSongRef = useRef<Track | null>(null);
  currentSongRef.current = currentSong;
  const skipSegmentsRef = useRef<SkipSegment[]>([]);
  skipSegmentsRef.current = skipSegments;
  const lastSkipCheckRef = useRef<number>(0);

  // Initialize singleton WebAudio engine
  useEffect(() => {
    const engine = new SonoraAudioEngine({
      onTimeUpdate: (cur, dur) => {
        setCurrentSec(cur);
        if (dur > 0 && Number.isFinite(dur)) setDurationSec(dur);

        // SponsorBlock auto-skip check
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

        // Scrobble at 50% or 4 minutes (Last.fm & ListenBrainz rule)
        const song = currentSongRef.current;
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
      onError: (msg) => {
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
  const activeVideoKey = currentSong ? `${currentSong.id}:${queueIndex}` : "";
  useEffect(() => {
    if (!currentSong) return;
    let cancelled = false;
    setActiveRadio(null);
    setStreamInfo(null);
    setLyrics(null);
    setBio(null);
    setSkipSegments([]);
    setCurrentSec(0);
    setDurationSec(0);
    scrobbledCurrentRef.current = null;
    playStartWallRef.current = Date.now();

    (async () => {
      try {
        const info = await api.resolveStreamInfo(currentSong.id, currentSong.title, currentSong.artist);
        if (cancelled) return;
        setStreamInfo(info);
        await engineRef.current?.loadAndPlay(info.stream_url, config?.playback_speed || 1.0);
        api.scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms).catch(() => {});
      } catch (e) {
        if (!cancelled) showToast(`Playback failed: ${String(e)}`);
      }
    })();

    // Parallel metadata enrichment: Lyrics, SponsorBlock, Song Bio
    setLyricsLoading(true);
    api
      .fetchLyrics(
        currentSong.title,
        currentSong.artist,
        currentSong.album_name,
        currentSong.duration_ms ? Math.round(currentSong.duration_ms / 1000) : null
      )
      .then((res) => {
        if (!cancelled) setLyrics(res);
      })
      .finally(() => {
        if (!cancelled) setLyricsLoading(false);
      });

    api.fetchSponsorblock(currentSong.id).then((segs) => {
      if (!cancelled) setSkipSegments(segs);
    }).catch(() => {});

    api.fetchSongBio(currentSong.title, currentSong.artist).then((b) => {
      if (!cancelled) setBio(b);
    }).catch(() => {});

    return () => {
      cancelled = true;
    };
  }, [activeVideoKey]);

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
        elapsedMs: Math.round(currentSec * 1000),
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
  }, [currentSong?.id, currentSong?.title, activeRadio?.id, playing, currentLiked]);

  const togglePlay = useCallback(() => {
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

  const playFromList = useCallback(
    async (list: Track[], index: number) => {
      const song = list[index];
      if (!song) return;
      setQueue(list);
      setQueueIndex(index);
      setPlaying(true);
      try {
        const updatedRecent = await api.recordPlay(song, null);
        setRecent(updatedRecent);
      } catch {
        // ignore local DB error
      }
    },
    []
  );

  const startRadioFor = useCallback(
    async (seed: Track) => {
      try {
        const nextTracks = await api.fetchNextUp(seed.id, null);
        const dedup = [seed, ...nextTracks.filter((t) => t.id !== seed.id)];
        await playFromList(dedup, 0);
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
        engineRef.current.seek(0);
        engineRef.current.play().catch(() => {});
        return;
      }
      if (queue.length === 0) return;

      if (shuffled && queue.length > 1) {
        const idx = Math.floor(Math.random() * queue.length);
        playFromList(queue, idx);
        return;
      }

      const rawNext = queueIndex + delta;
      if (rawNext >= queue.length) {
        if (repeatMode === "all") {
          playFromList(queue, 0);
        } else if (config?.auto_play_radio && currentSong) {
          try {
            const existing = new Set(queue.map((t) => t.id));
            const more = (await api.fetchNextUp(currentSong.id, null)).filter((t) => !existing.has(t.id));
            if (more.length > 0) {
              const extended = [...queue, ...more];
              setQueue(extended);
              playFromList(extended, queue.length);
            } else {
              setPlaying(false);
            }
          } catch {
            setPlaying(false);
          }
        } else {
          setPlaying(false);
        }
        return;
      }

      const bounded = (rawNext + queue.length) % queue.length;
      playFromList(queue, bounded);
    },
    [queue, queueIndex, repeatMode, shuffled, config?.auto_play_radio, currentSong, playFromList]
  );
  stepQueueRef.current = stepQueue;

  // Bind Taskbar & SMTC media events + Global Keyboard Shortcuts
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
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        navigate("search");
        setTimeout(() => searchInputRef.current?.focus(), 40);
        return;
      }
      if (typing) return;
      if (e.code === "Space") {
        e.preventDefault();
        togglePlay();
      } else if (e.key === "ArrowRight" && e.altKey) {
        stepQueue(1);
      } else if (e.key === "ArrowLeft" && e.altKey) {
        stepQueue(-1);
      } else if (e.key.toLowerCase() === "l" && !e.ctrlKey) {
        setInspectorTab("lyrics");
        setInspectorOpen(true);
      } else if (e.key === "Escape" && fullscreenOpen) {
        setFullscreenOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      unlistenPromise.then((u) => u());
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [togglePlay, stepQueue, currentSong, handleToggleLike, fullscreenOpen, navigate]);

  const openArtist = async (name: string, browseId?: string | null) => {
    navigate("artist");
    setFullscreenOpen(false);
    setArtistView({ name, page: null });
    try {
      if (browseId && browseId.startsWith("UC")) {
        const page = await api.browseYtm(browseId);
        setArtistView({ name: page.title || name, page });
      } else {
        const hits = await api.searchSongs(name);
        const hitBrowse = hits.find((h) => h.artist_id)?.artist_id;
        if (hitBrowse) {
          const page = await api.browseYtm(hitBrowse);
          setArtistView({ name: page.title || name, page });
        } else {
          setArtistView({ name, page: { title: name, sections: [], tracks: hits } });
        }
      }
    } catch {
      setArtistView({ name, page: { title: name, sections: [], tracks: [] } });
    }
  };

  const openBrowse = async (title: string, browseId: string) => {
    navigate("browse");
    setBrowseDetail({ title, page: null });
    try {
      const page = await api.browseYtm(browseId);
      setBrowseDetail({ title: page.title || title, page });
    } catch (e) {
      showToast(String(e));
      setBrowseDetail({ title, page: { title, sections: [], tracks: [] } });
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

  const playRadioStation = async (station: RadioStation) => {
    setActiveRadio(station);
    setPlaying(true);
    setStreamInfo({
      stream_url: station.stream_url,
      mime_type: "audio/mpeg",
      bitrate_kbps: station.bitrate || 128,
      source_label: `Live Radio · ${station.bitrate || 128} kbps`,
      lossless: false,
      offline: false,
    });
    try {
      await engineRef.current?.loadAndPlay(station.stream_url, 1.0);
    } catch (e) {
      showToast(`Station stream failed: ${String(e)}`);
    }
  };

  const updateCfg = async (patch: Partial<AppConfig>) => {
    if (!config) return;
    const saved = await api.saveConfig({ ...config, ...patch });
    setConfig(saved);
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
        { key: "downloads", label: "Downloads", icon: <Download size={16} strokeWidth={1.6} /> },
      ],
    },
    {
      heading: "Insights & sync",
      items: [
        { key: "replay", label: "Replay", icon: <Sparkles size={16} strokeWidth={1.6} /> },
        { key: "spotify", label: "Spotify sync", icon: <RefreshCw size={16} strokeWidth={1.6} /> },
        { key: "settings", label: "Settings", icon: <Settings size={16} strokeWidth={1.6} /> },
      ],
    },
  ];

  const onNavClick = async (key: TabKey) => {
    navigate(key);
    if (key === "liked") setLikedTracks(await api.listLiked());
    if (key === "downloads") setDownloads(await api.listDownloads());
    if (key === "replay") setReplayStats(await api.getReplayStats(replayDays));
    if (key === "radio" && radioStations.length === 0) {
      setRadioLoading(true);
      api.fetchRadioStations(null).then(setRadioStations).finally(() => setRadioLoading(false));
    }
  };

  return (
    <div className="desktop-shell">
      {config?.color_from_artwork && <div className="ambient-wash" />}

      {/* Top Desktop Header Strip: Left Account & Sonora Mark | Center Global Search | Right Controls */}
      <header className="top-strip" data-tauri-drag-region>
        <div className="top-left">
          <button
            type="button"
            className="avatar-btn"
            title={integrations?.ytm_signed_in ? "YouTube Music connected" : "Account"}
            onClick={() => setAccountOpen((o) => !o)}
          >
            <User size={15} />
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
              <button type="button" className="mac-dot zoom" title="Maximize" onClick={() => appWindow.toggleMaximize()}>
                +
              </button>
              <button type="button" className="mac-dot min" title="Minimize" onClick={() => appWindow.minimize()}>
                −
              </button>
              <button type="button" className="mac-dot close" title="Close" onClick={() => appWindow.close()}>
                ×
              </button>
            </div>
          ) : (
            <div className="win-buttons">
              <button type="button" className="win-btn" title="Minimize" onClick={() => appWindow.minimize()}>
                <Minus size={14} />
              </button>
              <button type="button" className="win-btn" title="Maximize" onClick={() => appWindow.toggleMaximize()}>
                <Square size={12} />
              </button>
              <button type="button" className="win-btn close" title="Close" onClick={() => appWindow.close()}>
                <X size={14} />
              </button>
            </div>
          )}
        </div>
      </header>

      {/* Main Desktop Workspace: Left Sidebar + Fluid Feed + Optional Right Inspector */}
      <div className="workspace-body">
        <aside className={`sidebar-rail${collapsed ? " collapsed" : ""}`}>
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
        </aside>

        <main className="main-scroll">
          <div className="main-container">
            {tab === "home" && (
              <div className="view-enter">
                <div className="hero-header">
                  <h1 className="hero-title">Listen now</h1>
                </div>

                <div className="chip-row">
                  {(
                    [
                      ["all", "All"],
                      ["recents", "Quick picks"],
                      ["liked", "Liked songs"],
                      ["playlists", "Playlists"],
                    ] as const
                  ).map(([id, label]) => (
                    <button
                      key={id}
                      type="button"
                      className={`chip${homeChip === id ? " active" : ""}`}
                      onClick={async () => {
                        setHomeChip(id);
                        if (id === "liked") setLikedTracks(await api.listLiked());
                      }}
                    >
                      {label}
                    </button>
                  ))}
                </div>

                {(homeChip === "all" || homeChip === "recents") && recent.length > 0 && (
                  <section className="section-block">
                    <h2 className="section-heading">Quick picks</h2>
                    <div className="quick-grid">
                      {recent.slice(0, 9).map((entry, idx) => (
                        <TrackRow
                          key={`${entry.track.id}-${idx}`}
                          track={entry.track}
                          active={currentSong?.id === entry.track.id}
                          liked={likedIds.has(entry.track.id)}
                          downloaded={downloadedIds.has(entry.track.id)}
                          downloading={downloadingIds.has(entry.track.id)}
                          onPlay={() => playFromList(recent.map((r) => r.track), idx)}
                          onToggleLike={() => handleToggleLike(entry.track)}
                          onOpenArtist={openArtist}
                          onDownload={() => handleDownload(entry.track)}
                          onAddToPlaylist={() => setPlaylistPickerTrack(entry.track)}
                        />
                      ))}
                    </div>
                  </section>
                )}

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
                          onPlay={() => playFromList(likedTracks, idx)}
                          onToggleLike={() => handleToggleLike(t)}
                          onOpenArtist={openArtist}
                          onDownload={() => handleDownload(t)}
                          onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                        />
                      ))}
                    </div>
                  </section>
                )}

                {homeChip === "playlists" && (
                  <section className="section-block">
                    <h2 className="section-heading">Your playlists</h2>
                    <div className="shelf-grid">
                      {playlists.map((p) => (
                        <button
                          type="button"
                          key={p.id}
                          className="shelf-card"
                          onClick={async () => {
                            const tracks = await api.getPlaylistTracks(p.id);
                            setActivePlaylist({ summary: p, tracks });
                            navigate("playlist");
                          }}
                        >
                          {p.cover_url ? (
                            <img className="shelf-art" src={p.cover_url} alt="" loading="lazy" />
                          ) : (
                            <div className="shelf-art" />
                          )}
                          <div className="shelf-title">{p.name}</div>
                          <div className="shelf-sub">{p.track_count} songs</div>
                        </button>
                      ))}
                    </div>
                  </section>
                )}

                {homeChip === "all" &&
                  homePage?.sections.map((sec, i) => (
                    <section className="section-block" key={`${sec.title}-${i}`}>
                      <h2 className="section-heading">{sec.title || "For you"}</h2>
                      <div className="shelf-grid">
                        {sec.items.map((item, j) => (
                          <button
                            type="button"
                            key={`${item.title}-${j}`}
                            className="shelf-card"
                            onClick={() => {
                              if (item.browse_id?.startsWith("UC")) {
                                openArtist(item.title, item.browse_id);
                              } else if (item.browse_id) {
                                openBrowse(item.title, item.browse_id);
                              } else if (item.video_id) {
                                playFromList(
                                  [
                                    {
                                      id: item.video_id,
                                      title: item.title,
                                      artist: item.subtitle,
                                      thumbnail_url: item.thumbnail_url,
                                      is_explicit: item.is_explicit,
                                    },
                                  ],
                                  0
                                );
                              }
                            }}
                          >
                            {item.thumbnail_url ? (
                              <img
                                className={`shelf-art${item.browse_id?.startsWith("UC") ? " round" : ""}`}
                                src={item.thumbnail_url}
                                alt=""
                                loading="lazy"
                              />
                            ) : (
                              <div className="shelf-art" />
                            )}
                            <div className="shelf-title">{item.title}</div>
                            <div className="shelf-sub">{item.subtitle}</div>
                          </button>
                        ))}
                      </div>
                    </section>
                  ))}
              </div>
            )}

            {tab === "explore" && (
              <div className="view-enter">
                <div className="hero-header">
                  <h1 className="hero-title">Explore</h1>
                </div>
                {explorePage?.sections.map((sec, i) => (
                  <section className="section-block" key={`${sec.title}-${i}`}>
                    <h2 className="section-heading">{sec.title || "Charts"}</h2>
                    <div className="shelf-grid">
                      {sec.items.map((item, j) => (
                        <button
                          type="button"
                          key={`${item.title}-${j}`}
                          className="shelf-card"
                          onClick={() => {
                            if (item.browse_id?.startsWith("UC")) {
                              openArtist(item.title, item.browse_id);
                            } else if (item.browse_id) {
                              openBrowse(item.title, item.browse_id);
                            } else if (item.video_id) {
                              playFromList(
                                [
                                  {
                                    id: item.video_id,
                                    title: item.title,
                                    artist: item.subtitle,
                                    thumbnail_url: item.thumbnail_url,
                                    is_explicit: item.is_explicit,
                                  },
                                ],
                                0
                              );
                            }
                          }}
                        >
                          {item.thumbnail_url ? (
                            <img
                              className={`shelf-art${item.browse_id?.startsWith("UC") ? " round" : ""}`}
                              src={item.thumbnail_url}
                              alt=""
                              loading="lazy"
                            />
                          ) : (
                            <div className="shelf-art" />
                          )}
                          <div className="shelf-title">{item.title}</div>
                          <div className="shelf-sub">{item.subtitle}</div>
                        </button>
                      ))}
                    </div>
                  </section>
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
                onQueryChange={setSearchQuery}
                onSubmit={runSearch}
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onOpenArtist={openArtist}
                onOpenBrowse={openBrowse}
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
                      track={entry.track}
                      active={currentSong?.id === entry.track.id}
                      liked={likedIds.has(entry.track.id)}
                      downloaded={downloadedIds.has(entry.track.id)}
                      downloading={downloadingIds.has(entry.track.id)}
                      onPlay={() => playFromList(recent.map((r) => r.track), idx)}
                      onToggleLike={() => handleToggleLike(entry.track)}
                      onOpenArtist={openArtist}
                      onDownload={() => handleDownload(entry.track)}
                      onAddToPlaylist={() => setPlaylistPickerTrack(entry.track)}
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
                      onPlay={() => playFromList(likedTracks, idx)}
                      onToggleLike={() => handleToggleLike(t)}
                      onOpenArtist={openArtist}
                      onDownload={() => handleDownload(t)}
                      onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                    />
                  ))}
                </div>
              </div>
            )}

            {tab === "downloads" && (
              <DownloadsView
                downloads={downloads}
                likedIds={likedIds}
                currentSongId={currentSong?.id ?? null}
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
                onRemoved={setDownloads}
              />
            )}

            {tab === "replay" && (
              <ReplayView
                stats={replayStats}
                days={replayDays}
                likedIds={likedIds}
                currentSongId={currentSong?.id ?? null}
                onChangeDays={async (d) => {
                  setReplayDays(d);
                  setReplayStats(await api.getReplayStats(d));
                }}
                onPlayList={playFromList}
                onToggleLike={handleToggleLike}
                onOpenArtist={openArtist}
              />
            )}

            {tab === "library" && (
              <div className="view-enter">
                <div className="hero-header">
                  <h1 className="hero-title">Playlists</h1>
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
                <div className="shelf-grid">
                  {playlists.map((p) => (
                    <button
                      type="button"
                      key={p.id}
                      className="shelf-card"
                      onClick={async () => {
                        const tracks = await api.getPlaylistTracks(p.id);
                        setActivePlaylist({ summary: p, tracks });
                        setPlaylistRenameDraft(null);
                        navigate("playlist");
                      }}
                    >
                      {p.cover_url ? (
                        <img className="shelf-art" src={p.cover_url} alt="" loading="lazy" />
                      ) : (
                        <div className="shelf-art" />
                      )}
                      <div className="shelf-title">{p.name}</div>
                      <div className="shelf-sub">{p.track_count} songs</div>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {tab === "playlist" && activePlaylist && (
              <div className="view-enter">
                <div className="detail-hero">
                  {activePlaylist.summary.cover_url ? (
                    <img className="detail-cover" src={activePlaylist.summary.cover_url} alt="" />
                  ) : (
                    <div className="detail-cover" />
                  )}
                  <div className="detail-meta">
                    <span className="detail-kind">Playlist</span>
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
                            summary: { ...activePlaylist.summary, name: playlistRenameDraft.trim() },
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
                        <button type="submit" className="pill-btn primary">Save</button>
                      </form>
                    ) : (
                      <h1 className="hero-title">{activePlaylist.summary.name}</h1>
                    )}
                    <p className="settings-desc">{activePlaylist.tracks.length} songs</p>
                    <div className="detail-actions">
                      {activePlaylist.tracks.length > 0 && (
                        <button
                          type="button"
                          className="pill-btn primary"
                          onClick={() => playFromList(activePlaylist.tracks, 0)}
                        >
                          <Play size={14} fill="currentColor" />
                          <span>Play</span>
                        </button>
                      )}
                      <button
                        type="button"
                        className="pill-btn"
                        onClick={() => setPlaylistRenameDraft(activePlaylist.summary.name)}
                      >
                        Rename
                      </button>
                      <button
                        type="button"
                        className="pill-btn"
                        onClick={async () => {
                          setPlaylists(await api.deletePlaylist(activePlaylist.summary.id));
                          navigate("library");
                        }}
                      >
                        Delete
                      </button>
                    </div>
                  </div>
                </div>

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
                      onPlay={() => playFromList(activePlaylist.tracks, idx)}
                      onToggleLike={() => handleToggleLike(t)}
                      onOpenArtist={openArtist}
                      onDownload={() => handleDownload(t)}
                      onRemove={async () => {
                        const nextTracks = await api.removePlaylistTrack(activePlaylist.summary.id, idx);
                        setActivePlaylist({ ...activePlaylist, tracks: nextTracks });
                        setPlaylists(await api.bootstrap().then((b) => b.playlists));
                      }}
                    />
                  ))}
                </div>
              </div>
            )}

            {tab === "browse" && browseDetail && (
              <div className="view-enter">
                <div className="detail-hero">
                  {browseDetail.page?.tracks[0]?.thumbnail_url ? (
                    <img className="detail-cover" src={browseDetail.page.tracks[0].thumbnail_url} alt="" />
                  ) : (
                    <div className="detail-cover" />
                  )}
                  <div className="detail-meta">
                    <span className="detail-kind">Collection</span>
                    <h1 className="hero-title">{browseDetail.title}</h1>
                    <p className="settings-desc">
                      {browseDetail.page ? `${browseDetail.page.tracks.length} songs` : "Loading tracks"}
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
                          onClick={() => startRadioFor(browseDetail.page!.tracks[0])}
                        >
                          <Radio size={14} />
                          <span>Start radio</span>
                        </button>
                      </div>
                    )}
                  </div>
                </div>

                {browseDetail.page && (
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
                        onPlay={() => playFromList(browseDetail.page!.tracks, idx)}
                        onToggleLike={() => handleToggleLike(t)}
                        onOpenArtist={openArtist}
                        onDownload={() => handleDownload(t)}
                        onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                      />
                    ))}
                  </div>
                )}
              </div>
            )}

            {tab === "artist" && artistView && (
              <div className="view-enter">
                <div className="hero-header">
                  <div>
                    <span className="detail-kind">Artist</span>
                    <h1 className="hero-title">{artistView.name}</h1>
                  </div>
                  {artistView.page && artistView.page.tracks.length > 0 && (
                    <button
                      type="button"
                      className="pill-btn primary"
                      onClick={() => playFromList(artistView.page!.tracks, 0)}
                    >
                      <Play size={14} fill="currentColor" />
                      <span>Play top songs</span>
                    </button>
                  )}
                </div>

                {artistView.page && artistView.page.tracks.length > 0 && (
                  <section className="section-block">
                    <h2 className="section-heading">Top songs</h2>
                    <div className="track-list">
                      {artistView.page.tracks.map((t, idx) => (
                        <TrackRow
                          key={`${t.id}-${idx}`}
                          index={idx}
                          track={t}
                          active={currentSong?.id === t.id}
                          liked={likedIds.has(t.id)}
                          downloaded={downloadedIds.has(t.id)}
                          downloading={downloadingIds.has(t.id)}
                          onPlay={() => playFromList(artistView.page!.tracks, idx)}
                          onToggleLike={() => handleToggleLike(t)}
                          onOpenArtist={openArtist}
                          onDownload={() => handleDownload(t)}
                          onAddToPlaylist={() => setPlaylistPickerTrack(t)}
                        />
                      ))}
                    </div>
                  </section>
                )}

                {artistView.page?.sections.map((sec, i) => (
                  <section className="section-block" key={`${sec.title}-${i}`}>
                    <h2 className="section-heading">{sec.title || "Discography"}</h2>
                    <div className="shelf-grid">
                      {sec.items.map((item, j) => (
                        <button
                          key={`${item.title}-${j}`}
                          type="button"
                          className="shelf-card"
                          onClick={() => {
                            if (item.browse_id?.startsWith("UC")) {
                              openArtist(item.title, item.browse_id);
                            } else if (item.browse_id) {
                              openBrowse(item.title, item.browse_id);
                            } else if (item.video_id) {
                              playFromList(
                                [
                                  {
                                    id: item.video_id,
                                    title: item.title,
                                    artist: item.subtitle,
                                    thumbnail_url: item.thumbnail_url,
                                    is_explicit: item.is_explicit,
                                  },
                                ],
                                0
                              );
                            }
                          }}
                        >
                          {item.thumbnail_url ? (
                            <img
                              className={`shelf-art${item.browse_id?.startsWith("UC") ? " round" : ""}`}
                              src={item.thumbnail_url}
                              alt=""
                              loading="lazy"
                            />
                          ) : (
                            <div className="shelf-art" />
                          )}
                          <div className="shelf-title">{item.title}</div>
                          <div className="shelf-sub">{item.subtitle}</div>
                        </button>
                      ))}
                    </div>
                  </section>
                ))}
              </div>
            )}

            {tab === "spotify" && (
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
                          showToast(`Synced ${links.length} Spotify playlists`);
                        } catch (e) {
                          showToast(String(e));
                        } finally {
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
                      setPlaylists(await api.bootstrap().then((b) => b.playlists));
                      showToast(`Synced "${res.link.title}" (${res.matched_tracks.length} tracks)`);
                      setSpotifyUrlDraft("");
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

                <div className="settings-group">
                  {spotifySyncs.length === 0 ? (
                    <div className="settings-row">
                      <div>
                        <div className="settings-title">No synced Spotify playlists</div>
                        <div className="settings-desc">
                          Connect Spotify or paste any playlist URL to mirror it in your library automatically
                        </div>
                      </div>
                    </div>
                  ) : (
                    spotifySyncs.map((s) => (
                      <div className="settings-row" key={s.id}>
                        <div>
                          <div className="settings-title">{s.title}</div>
                          <div className="settings-desc">{s.track_count} matched songs · Auto-sync on</div>
                        </div>
                        <div style={{ display: "flex", gap: 8 }}>
                          <button
                            type="button"
                            className="pill-btn"
                            onClick={async () => {
                              const tracks = await api.getPlaylistTracks(s.local_playlist_id);
                              setActivePlaylist({
                                summary: {
                                  id: s.local_playlist_id,
                                  name: s.title,
                                  position: 0,
                                  track_count: tracks.length,
                                },
                                tracks,
                              });
                              navigate("playlist");
                            }}
                          >
                            Open
                          </button>
                          <button
                            type="button"
                            className="pill-btn"
                            onClick={async () => setSpotifySyncs(await api.removeSpotifySync(s.id))}
                          >
                            Remove
                          </button>
                        </div>
                      </div>
                    ))
                  )}
                </div>
              </div>
            )}

            {tab === "settings" && config && (
              <SettingsView
                config={config}
                integrations={integrations}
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
            positionMs={currentSec * 1000}
            lyrics={lyrics}
            lyricsLoading={lyricsLoading}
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
            onSeekMs={(ms) => engineRef.current?.seek(ms / 1000)}
            onOpenArtist={openArtist}
          />
        )}
      </div>

      {/* Desktop Bottom Playback Bar */}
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
                {currentSong.thumbnail_url ? (
                  <img className="dock-cover" src={currentSong.thumbnail_url} alt="" />
                ) : (
                  <div className="dock-cover" />
                )}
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
              <button
                type="button"
                className={`icon-btn${currentLiked ? " lit" : ""}`}
                onClick={() => handleToggleLike(currentSong)}
                title={currentLiked ? "Unlike" : "Like"}
              >
                <Heart size={16} fill={currentLiked ? "currentColor" : "none"} />
              </button>
              <button
                type="button"
                className={`icon-btn${downloadedIds.has(currentSong.id) ? " lit" : ""}`}
                onClick={() => handleDownload(currentSong)}
                title="Download offline"
              >
                <Download size={15} />
              </button>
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
            <button
              type="button"
              className={`icon-btn${shuffled ? " lit" : ""}`}
              onClick={() => setShuffled((s) => !s)}
              title="Shuffle"
            >
              <Shuffle size={15} />
            </button>
            <button type="button" className="icon-btn" onClick={() => stepQueue(-1)} title="Previous">
              <SkipBack size={18} />
            </button>
            <button type="button" className="play-btn-md" onClick={togglePlay} title={playing ? "Pause" : "Play"}>
              {playing ? <Pause size={17} fill="currentColor" /> : <Play size={17} fill="currentColor" style={{ marginLeft: 2 }} />}
            </button>
            <button type="button" className="icon-btn" onClick={() => stepQueue(1)} title="Next">
              <SkipForward size={18} />
            </button>
            <button
              type="button"
              className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
              onClick={() => setRepeatMode((m) => (m === "off" ? "all" : m === "all" ? "one" : "off"))}
              title={`Repeat: ${repeatMode}`}
            >
              <Repeat size={15} />
            </button>
          </div>

          <div className="dock-scrub">
            <span className="scrub-time">{formatDuration(currentSec)}</span>
            <input
              type="range"
              className="scrub-range"
              min={0}
              max={durationSec > 0 ? durationSec : 1}
              step={0.25}
              value={Math.min(currentSec, durationSec || 1)}
              onChange={(e) => engineRef.current?.seek(Number(e.target.value))}
              disabled={!currentSong}
            />
            <span className="scrub-time">{formatDuration(durationSec)}</span>
          </div>
        </div>

        <div className="dock-right">
          {streamInfo && (
            <span className={`quality-pill${streamInfo.lossless ? " lossless" : ""}`}>
              {streamInfo.offline ? "Offline" : streamInfo.lossless ? "FLAC" : `${streamInfo.bitrate_kbps || 128}k`}
            </span>
          )}

          <button
            type="button"
            className={`icon-btn${inspectorOpen && inspectorTab === "lyrics" ? " lit" : ""}`}
            title="Lyrics"
            onClick={() => {
              setInspectorTab("lyrics");
              setInspectorOpen((o) => (inspectorTab === "lyrics" ? !o : true));
            }}
          >
            <Mic2 size={16} />
          </button>

          <button
            type="button"
            className={`icon-btn${eqPopoverOpen ? " lit" : ""}`}
            title="Equalizer & speed"
            onClick={() => setEqPopoverOpen((o) => !o)}
          >
            <SlidersHorizontal size={16} />
          </button>

          <button
            type="button"
            className={`icon-btn${sleepEndAt ? " lit" : ""}`}
            title="Sleep timer"
            onClick={() => setSleepPopoverOpen((o) => !o)}
          >
            <Moon size={16} />
          </button>

          <div className="volume-wrap">
            <Volume2 size={15} color="var(--text-secondary)" />
            <input
              type="range"
              min={0}
              max={100}
              value={volume}
              onChange={(e) => {
                const v = Number(e.target.value);
                setVolume(v);
                engineRef.current?.setVolume(v / 100);
              }}
              className="volume-range"
            />
          </div>

          {currentSong && (
            <button
              type="button"
              className="icon-btn"
              title="Fullscreen player"
              onClick={() => setFullscreenOpen(true)}
            >
              <Maximize2 size={15} />
            </button>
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
          streamInfo={streamInfo}
          lyrics={lyrics}
          lyricsLoading={lyricsLoading}
          queue={queue}
          queueIndex={queueIndex}
          config={config}
          onClose={() => setFullscreenOpen(false)}
          onTogglePlay={togglePlay}
          onStepQueue={stepQueue}
          onToggleShuffle={() => setShuffled((s) => !s)}
          onCycleRepeat={() => setRepeatMode((m) => (m === "off" ? "all" : m === "all" ? "one" : "off"))}
          onToggleLike={() => handleToggleLike(currentSong)}
          onDownload={() => handleDownload(currentSong)}
          onSeekSec={(sec) => engineRef.current?.seek(sec)}
          onVolumeChange={(v) => {
            setVolume(v);
            engineRef.current?.setVolume(v / 100);
          }}
          onSelectQueueIndex={(idx) => playFromList(queue, idx)}
          onOpenArtist={openArtist}
          onUpdateConfig={updateCfg}
        />
      )}

      {/* Account Popover */}
      {accountOpen && (
        <>
          <div className="popover-backdrop" onClick={() => setAccountOpen(false)} />
          <div className="floating-popover left-popover">
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
              <span className="settings-title">
                {integrations?.ytm_signed_in ? "YouTube Music connected" : "Account"}
              </span>
              <button type="button" className="icon-btn" onClick={() => setAccountOpen(false)}>
                <X size={15} />
              </button>
            </div>
            <p className="settings-desc" style={{ marginTop: 6 }}>
              Sign in with Google directly in a secure popup, or paste a cookie header manually.
            </p>
            <div style={{ display: "flex", gap: 8, marginTop: 12 }}>
              {integrations?.ytm_signed_in ? (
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
              ) : (
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={() => {
                    setAccountOpen(false);
                    api.openYtmLogin();
                  }}
                >
                  Sign in with Google
                </button>
              )}
              <button
                type="button"
                className="pill-btn"
                onClick={() => {
                  setAccountOpen(false);
                  navigate("settings");
                }}
              >
                All services
              </button>
            </div>
            <div style={{ display: "flex", gap: 8, marginTop: 10 }}>
              <input
                className="field-input"
                type="password"
                placeholder="Manual SAPISID cookie header"
                value={cookieDraft}
                onChange={(e) => setCookieDraft(e.target.value)}
              />
              <button
                type="button"
                className="pill-btn"
                onClick={async () => {
                  await api.setYtmCookie(cookieDraft);
                  setCookieDraft("");
                  await refreshIntegrations();
                  setAccountOpen(false);
                  showToast("Updated YouTube Music session");
                }}
              >
                Save
              </button>
            </div>
          </div>
        </>
      )}

      {/* Equalizer Popover */}
      {eqPopoverOpen && config && (
        <>
          <div className="popover-backdrop" onClick={() => setEqPopoverOpen(false)} />
          <div className="floating-popover eq-popover">
            <EqualizerPanel config={config} onUpdateConfig={updateCfg} />
          </div>
        </>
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

      {/* Add to Playlist Picker Modal */}
      {playlistPickerTrack && (
        <>
          <div className="popover-backdrop" onClick={() => setPlaylistPickerTrack(null)} />
          <div className="floating-popover center-modal">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 12 }}>
              <span className="settings-title">Add to playlist</span>
              <button type="button" className="icon-btn" onClick={() => setPlaylistPickerTrack(null)}>
                <X size={15} />
              </button>
            </div>
            <p className="settings-desc" style={{ marginBottom: 12 }}>{playlistPickerTrack.title}</p>
            <div style={{ display: "flex", flexDirection: "column", gap: 6, maxHeight: 260, overflowY: "auto" }}>
              {playlists.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className="nav-row"
                  onClick={async () => {
                    const updated = await api.addTrackToPlaylist(p.id, playlistPickerTrack);
                    setPlaylists(updated);
                    showToast(`Added to ${p.name}`);
                    setPlaylistPickerTrack(null);
                  }}
                >
                  <Disc3 size={15} />
                  <span>{p.name}</span>
                  <span style={{ marginLeft: "auto", color: "var(--text-muted)", fontSize: 12 }}>
                    {p.track_count}
                  </span>
                </button>
              ))}
            </div>
          </div>
        </>
      )}

      {toast && <div className="toast-pill">{toast}</div>}
    </div>
  );
};
