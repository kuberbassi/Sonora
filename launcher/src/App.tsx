import React, { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import {
  ChevronDown,
  ChevronLeft,
  Compass,
  Heart,
  History,
  Home,
  Library,
  ListMusic,
  Minus,
  Music,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Repeat,
  Search,
  Settings,
  Shuffle,
  SkipBack,
  SkipForward,
  Square,
  User,
  Volume2,
  X,
} from "lucide-react";
import { api } from "./api";
import { ArtistLinks } from "./ArtistLinks";
import { SonoraMark } from "./SonoraMark";
import type {
  AppConfig,
  BrowsePage,
  PlayEntry,
  PlaylistSummary,
  SpotifySyncLink,
  Track,
} from "./types";

type TabKey =
  | "home"
  | "explore"
  | "library"
  | "search"
  | "history"
  | "liked"
  | "spotify"
  | "settings"
  | "playlist"
  | "artist";

const ACCENTS = [
  0xffe53935,
  0xfff4511e,
  0xff43a047,
  0xff00897b,
  0xff1e88e5,
  0xff3949ab,
  0xff8e24aa,
  0xffd81b60,
];

function argbToHex(argb: number): string {
  return "#" + (argb & 0xffffff).toString(16).padStart(6, "0");
}

function TrackRow({
  track,
  active,
  liked,
  onPlay,
  onToggleLike,
  onOpenArtist,
}: {
  track: Track;
  active: boolean;
  liked: boolean;
  onPlay: () => void;
  onToggleLike: () => void;
  onOpenArtist: (name: string, id?: string | null) => void;
}) {
  return (
    <div className={`track-row${active ? " playing" : ""}`} onClick={onPlay}>
      {track.thumbnail_url ? (
        <img className="track-art" src={track.thumbnail_url} alt="" loading="lazy" />
      ) : (
        <div className="track-art" />
      )}
      <div className="track-info">
        <div className="track-title">{track.title}</div>
        <div className="track-artist">
          <ArtistLinks
            artist={track.artist}
            artistId={track.artist_id}
            onOpenArtist={onOpenArtist}
          />
        </div>
      </div>
      <span className="track-dur">{track.duration_text ?? ""}</span>
      <button
        type="button"
        className={`icon-btn${liked ? " lit" : ""}`}
        title={liked ? "Unlike" : "Like"}
        onClick={(e) => {
          e.stopPropagation();
          onToggleLike();
        }}
      >
        <Heart size={16} fill={liked ? "currentColor" : "none"} />
      </button>
    </div>
  );
}

export const App: React.FC = () => {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [playlists, setPlaylists] = useState<PlaylistSummary[]>([]);
  const [likedIds, setLikedIds] = useState<Set<string>>(new Set());
  const [likedTracks, setLikedTracks] = useState<Track[]>([]);
  const [recent, setRecent] = useState<PlayEntry[]>([]);
  const [spotifySyncs, setSpotifySyncs] = useState<SpotifySyncLink[]>([]);
  const [ytmSignedIn, setYtmSignedIn] = useState(false);

  const [tab, setTab] = useState<TabKey>("home");
  const [homeChip, setHomeChip] = useState<"all" | "recents" | "playlists" | "liked" | "spotify">("all");
  const [historyStack, setHistoryStack] = useState<TabKey[]>(["home"]);
  const [accountOpen, setAccountOpen] = useState(false);
  const [paneOpen, setPaneOpen] = useState(false);
  const [playerSheetOpen, setPlayerSheetOpen] = useState(false);
  const [dockFolded, setDockFolded] = useState(false);
  const lastScrollY = useRef(0);

  const [homePage, setHomePage] = useState<BrowsePage | null>(null);
  const [explorePage, setExplorePage] = useState<BrowsePage | null>(null);
  const [artistView, setArtistView] = useState<{ name: string; page: BrowsePage | null } | null>(null);
  const [activePlaylist, setActivePlaylist] = useState<{ summary: PlaylistSummary; tracks: Track[] } | null>(null);

  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<Track[]>([]);
  const [searching, setSearching] = useState(false);

  const [queue, setQueue] = useState<Track[]>([]);
  const [queueIndex, setQueueIndex] = useState<number>(-1);
  const [playing, setPlaying] = useState(false);
  const [shuffled, setShuffled] = useState(false);
  const [repeatMode, setRepeatMode] = useState<"off" | "all" | "one">("off");
  const [volume, setVolume] = useState(80);

  const [cookieDraft, setCookieDraft] = useState("");
  const [spotifyUrlDraft, setSpotifyUrlDraft] = useState("");
  const [syncMessage, setSyncMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const currentSong = queueIndex >= 0 && queueIndex < queue.length ? queue[queueIndex] : null;
  const currentLiked = currentSong ? likedIds.has(currentSong.id) : false;

  const navigate = (next: TabKey) => {
    setDockFolded(false);
    setTab(next);
    setHistoryStack((s) => [...s.slice(-19), next]);
  };

  useEffect(() => {
    (async () => {
      try {
        const boot = await api.bootstrap();
        setConfig(boot.config);
        setPlaylists(boot.playlists);
        setLikedIds(new Set(boot.liked_ids));
        setRecent(boot.recent);
        setSpotifySyncs(boot.spotify_syncs);
        setYtmSignedIn(boot.ytm_signed_in);
        const [home, explore] = await Promise.allSettled([
          api.browseYtm("FEmusic_home"),
          api.browseYtm("FEmusic_explore"),
        ]);
        if (home.status === "fulfilled") setHomePage(home.value);
        if (explore.status === "fulfilled") setExplorePage(explore.value);
      } catch (e) {
        setSyncMessage(String(e));
      }
    })();
  }, []);

  useEffect(() => {
    if (!config) return;
    const root = document.documentElement;
    const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
    const isDark = config.theme_mode === "Dark" || (config.theme_mode === "System" && prefersDark);
    const themeAttr = !isDark ? "light" : config.pure_black ? "dark" : "dark-grey";
    root.setAttribute("data-theme", themeAttr);
    root.setAttribute("data-glass", config.glass_style.toLowerCase());
    const hex = argbToHex(config.accent_argb);
    root.style.setProperty("--accent", hex);
    root.style.setProperty("--accent-soft", `${hex}28`);
  }, [config]);

  useEffect(() => {
    api
      .updatePlaybackMetadata({
        title: currentSong?.title ?? null,
        artist: currentSong?.artist ?? null,
        playing,
        liked: currentLiked,
      })
      .catch(() => {});
  }, [currentSong?.id, currentSong?.title, currentSong?.artist, playing, currentLiked]);

  const handleToggleLike = async (track: Track) => {
    const nextLiked = !likedIds.has(track.id);
    const updated = await api.toggleLike(track, nextLiked);
    setLikedIds(new Set(updated));
    if (tab === "liked" || homeChip === "liked") {
      setLikedTracks(await api.listLiked());
    }
  };

  const playFromList = async (list: Track[], index: number) => {
    const song = list[index];
    if (!song) return;
    setQueue(list);
    setQueueIndex(index);
    setPlaying(true);
    try {
      const updatedRecent = await api.recordPlay(song, null);
      setRecent(updatedRecent);
    } catch {
      // ignore local history failure
    }
  };

  const stepQueue = (delta: number) => {
    if (queue.length === 0) return;
    if (shuffled && queue.length > 1) {
      const idx = Math.floor(Math.random() * queue.length);
      playFromList(queue, idx);
      return;
    }
    const next = (queueIndex + delta + queue.length) % queue.length;
    playFromList(queue, next);
  };

  useEffect(() => {
    const unlistenPromise = listen<string>("sonora://media-action", (event) => {
      switch (event.payload) {
        case "toggle":
          setPlaying((p) => !p);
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
    return () => {
      unlistenPromise.then((u) => u());
    };
  });

  const openArtist = async (name: string, browseId?: string | null) => {
    navigate("artist");
    setPlayerSheetOpen(false);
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

  const runSearch = async (q: string) => {
    if (!q.trim()) return;
    setSearching(true);
    navigate("search");
    try {
      setSearchResults(await api.searchSongs(q));
    } finally {
      setSearching(false);
    }
  };

  const updateCfg = async (patch: Partial<AppConfig>) => {
    if (!config) return;
    const saved = await api.saveConfig({ ...config, ...patch });
    setConfig(saved);
  };

  const handleFeedScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const y = e.currentTarget.scrollTop;
    const delta = y - lastScrollY.current;
    if (y > 80 && delta > 14 && !dockFolded) {
      setDockFolded(true);
    } else if ((delta < -14 || y < 24) && dockFolded) {
      setDockFolded(false);
    }
    lastScrollY.current = y;
  };

  const appWindow = getCurrentWindow();
  const dockTabs: { key: TabKey; label: string; icon: React.ReactNode }[] = [
    { key: "home", label: "Home", icon: <Home size={16} /> },
    { key: "explore", label: "Explore", icon: <Compass size={16} /> },
    { key: "library", label: "Library", icon: <Library size={16} /> },
    { key: "history", label: "History", icon: <History size={16} /> },
    { key: "spotify", label: "Sync", icon: <RefreshCw size={16} /> },
    { key: "settings", label: "Settings", icon: <Settings size={16} /> },
  ];

  return (
    <div className="phone-shell">
      {config?.color_from_artwork && <div className="ambient-wash" />}

      <div className="main-stage">
        {/* Top Floating Strip: Left Profile + Official S Mark | Right Switchable macOS/Windows Controls */}
        <header className="floating-top-strip" data-tauri-drag-region>
          <div className="top-left">
            <button
              type="button"
              className="avatar-btn"
              title="Account"
              onClick={() => setAccountOpen((o) => !o)}
            >
              <User size={16} />
            </button>
            <button
              type="button"
              className="brand-pill"
              onClick={() => navigate("home")}
            >
              <span className="brand-icon-tile">
                <SonoraMark size={15} />
              </span>
              <span className="brand-word">Sonora</span>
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
                <ChevronLeft size={16} />
              </button>
            )}
          </div>

          <div className="top-right">
            <button
              type="button"
              className="glass-circle-btn"
              title="Player pane"
              onClick={() => setPaneOpen((o) => !o)}
            >
              <ListMusic size={16} />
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

        {/* Full-bleed Edge-to-Edge Phone Feed */}
        <div className="feed-scroll" onScroll={handleFeedScroll}>
          {tab === "home" && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">Listen now</h1>
              </div>

              <div className="chip-row">
                {(
                  [
                    ["all", "All"],
                    ["recents", "Recents"],
                    ["liked", "Liked songs"],
                    ["playlists", "Playlists"],
                    ["spotify", "Spotify sync"],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    className={`chip${homeChip === id ? " active" : ""}`}
                    onClick={async () => {
                      setHomeChip(id);
                      if (id === "liked") setLikedTracks(await api.listLiked());
                      if (id === "spotify") navigate("spotify");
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
                    {recent.slice(0, 8).map((entry, idx) => (
                      <TrackRow
                        key={`${entry.track.id}-${idx}`}
                        track={entry.track}
                        active={currentSong?.id === entry.track.id}
                        liked={likedIds.has(entry.track.id)}
                        onPlay={() =>
                          playFromList(
                            recent.map((r) => r.track),
                            idx
                          )
                        }
                        onToggleLike={() => handleToggleLike(entry.track)}
                        onOpenArtist={openArtist}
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
                        onPlay={() => playFromList(likedTracks, idx)}
                        onToggleLike={() => handleToggleLike(t)}
                        onOpenArtist={openArtist}
                      />
                    ))}
                  </div>
                </section>
              )}

              {homeChip === "playlists" && (
                <section className="section-block">
                  <h2 className="section-heading">Your playlists</h2>
                  <div className="shelf-row">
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
                    <div className="shelf-row">
                      {sec.items.map((item, j) => (
                        <button
                          type="button"
                          key={`${item.title}-${j}`}
                          className="shelf-card"
                          onClick={() => {
                            if (item.video_id) {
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
                            } else if (item.browse_id?.startsWith("UC")) {
                              openArtist(item.title, item.browse_id);
                            }
                          }}
                        >
                          {item.thumbnail_url ? (
                            <img className="shelf-art" src={item.thumbnail_url} alt="" loading="lazy" />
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
            </>
          )}

          {tab === "explore" && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">Explore</h1>
              </div>
              {explorePage?.sections.map((sec, i) => (
                <section className="section-block" key={`${sec.title}-${i}`}>
                  <h2 className="section-heading">{sec.title || "Charts"}</h2>
                  <div className="shelf-row">
                    {sec.items.map((item, j) => (
                      <button
                        type="button"
                        key={`${item.title}-${j}`}
                        className="shelf-card"
                        onClick={() => {
                          if (item.browse_id?.startsWith("UC")) {
                            openArtist(item.title, item.browse_id);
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
                          <img className="shelf-art" src={item.thumbnail_url} alt="" loading="lazy" />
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
            </>
          )}

          {tab === "search" && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">Search</h1>
              </div>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  runSearch(searchQuery);
                }}
                style={{ display: "flex", gap: 8, marginBottom: 20 }}
              >
                <input
                  className="field-input"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder="Songs, artists, albums"
                  autoFocus
                />
                <button type="submit" className="pill-btn primary">
                  {searching ? "Searching" : "Search"}
                </button>
              </form>
              <div className="track-list">
                {searchResults.map((t, idx) => (
                  <TrackRow
                    key={t.id}
                    track={t}
                    active={currentSong?.id === t.id}
                    liked={likedIds.has(t.id)}
                    onPlay={() => playFromList(searchResults, idx)}
                    onToggleLike={() => handleToggleLike(t)}
                    onOpenArtist={openArtist}
                  />
                ))}
              </div>
            </>
          )}

          {tab === "history" && (
            <>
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
                      setSyncMessage(`Synced ${res.added_count} plays from YouTube Music`);
                    } catch (e) {
                      setSyncMessage(String(e));
                    } finally {
                      setBusy(false);
                    }
                  }}
                >
                  <RefreshCw size={14} />
                  <span>Sync YT Music history</span>
                </button>
              </div>
              {syncMessage && (
                <p style={{ fontSize: 12, color: "var(--text-secondary)", marginBottom: 12 }}>{syncMessage}</p>
              )}
              <div className="track-list">
                {recent.map((entry, idx) => (
                  <TrackRow
                    key={`${entry.track.id}-${entry.played_at_ms}-${idx}`}
                    track={entry.track}
                    active={currentSong?.id === entry.track.id}
                    liked={likedIds.has(entry.track.id)}
                    onPlay={() =>
                      playFromList(
                        recent.map((r) => r.track),
                        idx
                      )
                    }
                    onToggleLike={() => handleToggleLike(entry.track)}
                    onOpenArtist={openArtist}
                  />
                ))}
              </div>
            </>
          )}

          {tab === "liked" && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">Liked songs</h1>
              </div>
              <div className="track-list">
                {likedTracks.map((t, idx) => (
                  <TrackRow
                    key={t.id}
                    track={t}
                    active={currentSong?.id === t.id}
                    liked={likedIds.has(t.id)}
                    onPlay={() => playFromList(likedTracks, idx)}
                    onToggleLike={() => handleToggleLike(t)}
                    onOpenArtist={openArtist}
                  />
                ))}
              </div>
            </>
          )}

          {tab === "library" && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">Library</h1>
                <div style={{ display: "flex", gap: 8 }}>
                  <button
                    type="button"
                    className="pill-btn"
                    onClick={async () => {
                      navigate("liked");
                      setLikedTracks(await api.listLiked());
                    }}
                  >
                    <Heart size={14} />
                    <span>Liked</span>
                  </button>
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
              <div className="shelf-row" style={{ flexWrap: "wrap" }}>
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
                      <img className="shelf-art" src={p.cover_url} alt="" />
                    ) : (
                      <div className="shelf-art" />
                    )}
                    <div className="shelf-title">{p.name}</div>
                    <div className="shelf-sub">{p.track_count} songs</div>
                  </button>
                ))}
              </div>
            </>
          )}

          {tab === "playlist" && activePlaylist && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">{activePlaylist.summary.name}</h1>
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={() => playFromList(activePlaylist.tracks, 0)}
                >
                  <Play size={14} fill="currentColor" />
                  <span>Play</span>
                </button>
              </div>
              <div className="track-list">
                {activePlaylist.tracks.map((t, idx) => (
                  <TrackRow
                    key={`${t.id}-${idx}`}
                    track={t}
                    active={currentSong?.id === t.id}
                    liked={likedIds.has(t.id)}
                    onPlay={() => playFromList(activePlaylist.tracks, idx)}
                    onToggleLike={() => handleToggleLike(t)}
                    onOpenArtist={openArtist}
                  />
                ))}
              </div>
            </>
          )}

          {tab === "artist" && artistView && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">{artistView.name}</h1>
              </div>
              <div className="track-list">
                {artistView.page?.tracks.map((t, idx) => (
                  <TrackRow
                    key={`${t.id}-${idx}`}
                    track={t}
                    active={currentSong?.id === t.id}
                    liked={likedIds.has(t.id)}
                    onPlay={() => playFromList(artistView.page?.tracks ?? [], idx)}
                    onToggleLike={() => handleToggleLike(t)}
                    onOpenArtist={openArtist}
                  />
                ))}
              </div>
            </>
          )}

          {tab === "spotify" && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">Spotify playlist sync</h1>
              </div>
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  if (!spotifyUrlDraft.trim()) return;
                  setBusy(true);
                  setSyncMessage(null);
                  try {
                    const res = await api.syncSpotifyPlaylist(spotifyUrlDraft, true);
                    setSpotifySyncs((prev) => [
                      ...prev.filter((x) => x.id !== res.link.id),
                      res.link,
                    ]);
                    setPlaylists(await api.bootstrap().then((b) => b.playlists));
                    setSyncMessage(
                      `Synced "${res.link.title}" (${res.matched_tracks.length} tracks matched)`
                    );
                    setSpotifyUrlDraft("");
                  } catch (err) {
                    setSyncMessage(String(err));
                  } finally {
                    setBusy(false);
                  }
                }}
                style={{ display: "flex", gap: 8, marginBottom: 16 }}
              >
                <input
                  className="field-input"
                  placeholder="https://open.spotify.com/playlist/..."
                  value={spotifyUrlDraft}
                  onChange={(e) => setSpotifyUrlDraft(e.target.value)}
                />
                <button type="submit" className="pill-btn primary" disabled={busy}>
                  <RefreshCw size={14} />
                  <span>{busy ? "Syncing" : "Sync playlist"}</span>
                </button>
              </form>
              {syncMessage && (
                <p style={{ fontSize: 12, color: "var(--text-secondary)", marginBottom: 14 }}>
                  {syncMessage}
                </p>
              )}
              <div className="settings-group">
                {spotifySyncs.length === 0 ? (
                  <div className="settings-row">
                    <div>
                      <div className="settings-title">No synced Spotify playlists</div>
                      <div className="settings-desc">
                        Paste any public Spotify playlist link above to keep it mirrored inside your library
                      </div>
                    </div>
                  </div>
                ) : (
                  spotifySyncs.map((s) => (
                    <div className="settings-row" key={s.id}>
                      <div>
                        <div className="settings-title">{s.title}</div>
                        <div className="settings-desc">{s.track_count} matched songs · Auto-sync enabled</div>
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
            </>
          )}

          {tab === "settings" && config && (
            <>
              <div className="hero-header">
                <h1 className="hero-title">Settings</h1>
              </div>

              <div className="settings-group">
                <div className="settings-row">
                  <div>
                    <div className="settings-title">Theme</div>
                    <div className="settings-desc">Choose system, light, or dark appearance</div>
                  </div>
                  <div className="seg-group">
                    {(["System", "Light", "Dark"] as const).map((m) => (
                      <button
                        key={m}
                        type="button"
                        className={`seg-btn${config.theme_mode === m ? " active" : ""}`}
                        onClick={() => updateCfg({ theme_mode: m })}
                      >
                        {m}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="settings-row">
                  <div>
                    <div className="settings-title">Pure black</div>
                    <div className="settings-desc">AMOLED pure black surfaces in dark mode</div>
                  </div>
                  <button
                    type="button"
                    className={`pill-btn${config.pure_black ? " primary" : ""}`}
                    onClick={() => updateCfg({ pure_black: !config.pure_black })}
                  >
                    {config.pure_black ? "On" : "Off"}
                  </button>
                </div>

                <div className="settings-row">
                  <div>
                    <div className="settings-title">Accent color</div>
                    <div className="settings-desc">Active capsule, progress indicators, and highlights</div>
                  </div>
                  <div className="swatch-row">
                    {ACCENTS.map((argb) => (
                      <button
                        key={argb}
                        type="button"
                        className={`swatch${config.accent_argb === argb ? " active" : ""}`}
                        style={{ background: argbToHex(argb) }}
                        onClick={() => updateCfg({ accent_argb: argb })}
                      />
                    ))}
                  </div>
                </div>

                <div className="settings-row">
                  <div>
                    <div className="settings-title">Window controls</div>
                    <div className="settings-desc">Top-right macOS dots or Windows Glass buttons</div>
                  </div>
                  <div className="seg-group">
                    <button
                      type="button"
                      className={`seg-btn${config.window_controls === "MacOsTrafficLights" ? " active" : ""}`}
                      onClick={() => updateCfg({ window_controls: "MacOsTrafficLights" })}
                    >
                      macOS (right)
                    </button>
                    <button
                      type="button"
                      className={`seg-btn${config.window_controls === "WindowsGlass" ? " active" : ""}`}
                      onClick={() => updateCfg({ window_controls: "WindowsGlass" })}
                    >
                      Windows Glass
                    </button>
                  </div>
                </div>

                <div className="settings-row">
                  <div>
                    <div className="settings-title">Glass material</div>
                    <div className="settings-desc">Translucent dock and top strip blur</div>
                  </div>
                  <div className="seg-group">
                    {(["Liquid", "Frosted", "Solid"] as const).map((g) => (
                      <button
                        key={g}
                        type="button"
                        className={`seg-btn${config.glass_style === g ? " active" : ""}`}
                        onClick={() => updateCfg({ glass_style: g })}
                      >
                        {g}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <div className="settings-group">
                <div className="settings-row">
                  <div>
                    <div className="settings-title">Updates repository</div>
                    <div className="settings-desc">{config.endpoints.update_check_url ?? "Disabled"}</div>
                  </div>
                </div>
                <div className="settings-row">
                  <div>
                    <div className="settings-title">Third-party telemetry</div>
                    <div className="settings-desc">Disabled by default for low idle memory and privacy</div>
                  </div>
                  <span className="settings-desc">{config.endpoints.telemetry_enabled ? "On" : "Off"}</span>
                </div>
              </div>
            </>
          )}
        </div>
      </div>

      {/* Tablet/Desktop Phone-Style Floating Rounded Player Pane */}
      {paneOpen && (
        <aside className="player-pane">
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
            <span style={{ fontSize: 14, fontWeight: 600 }}>Now playing</span>
            <button type="button" className="icon-btn" onClick={() => setPaneOpen(false)}>
              <X size={16} />
            </button>
          </div>

          {currentSong ? (
            <>
              {currentSong.thumbnail_url ? (
                <img className="pane-cover" src={currentSong.thumbnail_url} alt="" />
              ) : (
                <div className="pane-cover" />
              )}
              <div>
                <div style={{ fontSize: 16, fontWeight: 600 }}>{currentSong.title}</div>
                <div style={{ fontSize: 13, color: "var(--text-secondary)", marginTop: 2 }}>
                  <ArtistLinks
                    artist={currentSong.artist}
                    artistId={currentSong.artist_id}
                    onOpenArtist={openArtist}
                  />
                </div>
              </div>
              <div className="pane-controls">
                <button type="button" className={`icon-btn${shuffled ? " lit" : ""}`} onClick={() => setShuffled((s) => !s)}>
                  <Shuffle size={16} />
                </button>
                <button type="button" className="icon-btn" onClick={() => stepQueue(-1)}>
                  <SkipBack size={20} />
                </button>
                <button type="button" className="play-btn-lg" onClick={() => setPlaying((p) => !p)}>
                  {playing ? <Pause size={20} fill="currentColor" /> : <Play size={20} fill="currentColor" style={{ marginLeft: 2 }} />}
                </button>
                <button type="button" className="icon-btn" onClick={() => stepQueue(1)}>
                  <SkipForward size={20} />
                </button>
                <button
                  type="button"
                  className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
                  onClick={() => setRepeatMode((m) => (m === "off" ? "all" : m === "all" ? "one" : "off"))}
                >
                  <Repeat size={16} />
                </button>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <Volume2 size={15} color="var(--text-secondary)" />
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={volume}
                  onChange={(e) => setVolume(Number(e.target.value))}
                  style={{ flex: 1, accentColor: "var(--accent)" }}
                />
              </div>
            </>
          ) : (
            <div style={{ padding: "24px 0", textAlign: "center", color: "var(--text-muted)", fontSize: 13 }}>
              Pick a track to play
            </div>
          )}

          <div style={{ fontSize: 12, fontWeight: 600, color: "var(--text-secondary)", marginTop: 4 }}>
            Up next
          </div>
          <div style={{ flex: 1, overflowY: "auto" }}>
            {queue.map((t, i) => (
              <TrackRow
                key={`${t.id}-pane-${i}`}
                track={t}
                active={i === queueIndex}
                liked={likedIds.has(t.id)}
                onPlay={() => playFromList(queue, i)}
                onToggleLike={() => handleToggleLike(t)}
                onOpenArtist={openArtist}
              />
            ))}
          </div>
        </aside>
      )}

      {/* Floating Phone-Style Bottom Glass Chrome: Now-Playing Mini Pill + Tab Dock + Search Orb */}
      <div className={`bottom-chrome${dockFolded ? " folded" : ""}`}>
        {currentSong ? (
          <div className="mini-pill" onClick={() => setPlayerSheetOpen(true)}>
            {currentSong.thumbnail_url ? (
              <img className="mini-cover" src={currentSong.thumbnail_url} alt="" />
            ) : (
              <div className="mini-cover" />
            )}
            <div className="mini-meta">
              <div className="mini-title">{currentSong.title}</div>
              <div className="mini-artist">
                <ArtistLinks
                  artist={currentSong.artist}
                  artistId={currentSong.artist_id}
                  onOpenArtist={openArtist}
                />
              </div>
            </div>
            <div className="mini-actions" onClick={(e) => e.stopPropagation()}>
              <button
                type="button"
                className={`icon-btn${currentLiked ? " lit" : ""}`}
                onClick={() => handleToggleLike(currentSong)}
              >
                <Heart size={16} fill={currentLiked ? "currentColor" : "none"} />
              </button>
              <button type="button" className="icon-btn" onClick={() => setPlaying((p) => !p)}>
                {playing ? <Pause size={18} fill="currentColor" /> : <Play size={18} fill="currentColor" />}
              </button>
              <button type="button" className="icon-btn" onClick={() => stepQueue(1)}>
                <SkipForward size={17} />
              </button>
            </div>
          </div>
        ) : (
          <div className="mini-pill" style={{ cursor: "default", justifyContent: "center" }}>
            <Music size={15} color="var(--text-muted)" />
            <span style={{ fontSize: 12, color: "var(--text-muted)" }}>Nothing playing</span>
          </div>
        )}

        <div className="nav-dock-row">
          <nav className="dock-pill">
            {dockTabs.map((item) => (
              <button
                key={item.key}
                type="button"
                className={`dock-tab${tab === item.key ? " active" : ""}`}
                onClick={() => navigate(item.key)}
              >
                {item.icon}
                <span>{item.label}</span>
              </button>
            ))}
          </nav>

          <button
            type="button"
            className={`search-orb${tab === "search" ? " active" : ""}`}
            title="Search"
            onClick={() => navigate("search")}
          >
            <Search size={19} />
          </button>
        </div>
      </div>

      {/* Fullscreen Immersive Phone Player Sheet */}
      {playerSheetOpen && currentSong && (
        <div className="player-sheet">
          <div className="player-sheet-bg" />
          <button
            type="button"
            className="glass-circle-btn"
            style={{ position: "absolute", top: 20, left: 20 }}
            onClick={() => setPlayerSheetOpen(false)}
          >
            <ChevronDown size={18} />
          </button>
          <div className="player-sheet-inner">
            {currentSong.thumbnail_url ? (
              <img className="player-sheet-cover" src={currentSong.thumbnail_url} alt="" />
            ) : (
              <div className="player-sheet-cover" />
            )}
            <div style={{ textAlign: "center", width: "100%" }}>
              <div style={{ fontSize: 22, fontWeight: 600 }}>{currentSong.title}</div>
              <div style={{ fontSize: 15, color: "var(--text-secondary)", marginTop: 4 }}>
                <ArtistLinks
                  artist={currentSong.artist}
                  artistId={currentSong.artist_id}
                  onOpenArtist={openArtist}
                />
              </div>
            </div>
            <div className="pane-controls">
              <button type="button" className={`icon-btn${shuffled ? " lit" : ""}`} onClick={() => setShuffled((s) => !s)}>
                <Shuffle size={18} />
              </button>
              <button type="button" className="icon-btn" onClick={() => stepQueue(-1)}>
                <SkipBack size={24} />
              </button>
              <button type="button" className="play-btn-lg" onClick={() => setPlaying((p) => !p)}>
                {playing ? <Pause size={22} fill="currentColor" /> : <Play size={22} fill="currentColor" style={{ marginLeft: 2 }} />}
              </button>
              <button type="button" className="icon-btn" onClick={() => stepQueue(1)}>
                <SkipForward size={24} />
              </button>
              <button
                type="button"
                className={`icon-btn${currentLiked ? " lit" : ""}`}
                onClick={() => handleToggleLike(currentSong)}
              >
                <Heart size={18} fill={currentLiked ? "currentColor" : "none"} />
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Left-Anchored Account Popover */}
      {accountOpen && (
        <>
          <div className="popover-backdrop" onClick={() => setAccountOpen(false)} />
          <div className="account-popover">
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
              <span style={{ fontSize: 14, fontWeight: 600 }}>
                {ytmSignedIn ? "YouTube Music connected" : "Local account"}
              </span>
              <button type="button" className="icon-btn" onClick={() => setAccountOpen(false)}>
                <X size={15} />
              </button>
            </div>
            <p className="settings-desc">
              Paste your YouTube Music Cookie header for private shelves and two-way listening history sync.
            </p>
            <input
              className="field-input"
              type="password"
              placeholder="SAPISID=...; __Secure-3PAPISID=..."
              value={cookieDraft}
              onChange={(e) => setCookieDraft(e.target.value)}
            />
            <div style={{ display: "flex", gap: 8 }}>
              <button
                type="button"
                className="pill-btn primary"
                onClick={async () => {
                  const ok = await api.setYtmCookie(cookieDraft);
                  setYtmSignedIn(ok);
                  setCookieDraft("");
                  setAccountOpen(false);
                }}
              >
                Save cookie
              </button>
              <button
                type="button"
                className="pill-btn"
                onClick={() => {
                  setAccountOpen(false);
                  navigate("settings");
                }}
              >
                Settings
              </button>
            </div>
          </div>
        </>
      )}
    </div>
  );
};
