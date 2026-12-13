import React, { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import {
  AudioWaveform,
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
        <Heart size={15} fill={liked ? "currentColor" : "none"} />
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
  const [historyStack, setHistoryStack] = useState<TabKey[]>(["home"]);
  const [accountOpen, setAccountOpen] = useState(false);
  const [queueOpen, setQueueOpen] = useState(false);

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

  // Apply live Theme, Pure Black AMOLED, Accent, and Glass tokens directly on :root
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
    root.style.setProperty("--accent-soft", `${hex}26`);
  }, [config]);

  // Sync taskbar thumbnail toolbar + tray state cleanly whenever song/play/like changes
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
    if (tab === "liked") {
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

  // Listen to Win32 Taskbar Thumbnail Toolbar + Tray menu events from Rust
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

  const appWindow = getCurrentWindow();

  return (
    <div className={`app-shell${queueOpen ? " queue-open" : ""}`}>
      {config?.color_from_artwork && <div className="ambient-wash" />}

      {/* Left Sidebar: Profile Icon sits in the top-left of the top strip */}
      <aside className="sidebar">
        <div className="sidebar-top-strip" data-tauri-drag-region>
          <button
            type="button"
            className="avatar-btn"
            title="Account"
            onClick={() => setAccountOpen((o) => !o)}
          >
            <User size={16} />
          </button>
        </div>

        <div className="brand-row" onClick={() => navigate("home")} style={{ cursor: "pointer" }}>
          <div className="brand-badge">
            <AudioWaveform size={15} />
          </div>
          <span className="brand-name">Sonora</span>
        </div>

        <form
          className="sidebar-search"
          onSubmit={(e) => {
            e.preventDefault();
            runSearch(searchQuery);
          }}
        >
          <Search size={14} color="var(--text-muted)" />
          <input
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search"
          />
        </form>

        <nav className="nav-scroll">
          <button type="button" className={`nav-row${tab === "home" ? " active" : ""}`} onClick={() => navigate("home")}>
            <Home size={16} />
            <span>Home</span>
          </button>
          <button type="button" className={`nav-row${tab === "explore" ? " active" : ""}`} onClick={() => navigate("explore")}>
            <Compass size={16} />
            <span>Explore</span>
          </button>
          <button type="button" className={`nav-row${tab === "library" ? " active" : ""}`} onClick={() => navigate("library")}>
            <Library size={16} />
            <span>Library</span>
          </button>
          <button type="button" className={`nav-row${tab === "search" ? " active" : ""}`} onClick={() => navigate("search")}>
            <Search size={16} />
            <span>Search</span>
          </button>

          <div className="nav-group-label">Your music</div>
          <button type="button" className={`nav-row${tab === "history" ? " active" : ""}`} onClick={() => navigate("history")}>
            <History size={16} />
            <span>History</span>
          </button>
          <button
            type="button"
            className={`nav-row${tab === "liked" ? " active" : ""}`}
            onClick={async () => {
              navigate("liked");
              setLikedTracks(await api.listLiked());
            }}
          >
            <Heart size={16} />
            <span>Liked songs</span>
          </button>
          <button type="button" className={`nav-row${tab === "spotify" ? " active" : ""}`} onClick={() => navigate("spotify")}>
            <RefreshCw size={16} />
            <span>Spotify sync</span>
          </button>

          {playlists.length > 0 && <div className="nav-group-label">Playlists</div>}
          {playlists.map((p) => (
            <button
              key={p.id}
              type="button"
              className={`nav-row${tab === "playlist" && activePlaylist?.summary.id === p.id ? " active" : ""}`}
              onClick={async () => {
                const tracks = await api.getPlaylistTracks(p.id);
                setActivePlaylist({ summary: p, tracks });
                navigate("playlist");
              }}
            >
              <ListMusic size={15} />
              <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                {p.name}
              </span>
            </button>
          ))}
        </nav>

        <div className="sidebar-footer">
          <button type="button" className={`nav-row${tab === "settings" ? " active" : ""}`} onClick={() => navigate("settings")}>
            <Settings size={16} />
            <span>Settings</span>
          </button>
        </div>
      </aside>

      {/* Main Content Area */}
      <main className="workspace">
        <header className="topbar" data-tauri-drag-region>
          <div className="transport">
            <button
              type="button"
              className="icon-btn"
              title="Back"
              onClick={() => {
                if (historyStack.length > 1) {
                  const nextStack = historyStack.slice(0, -1);
                  setHistoryStack(nextStack);
                  setTab(nextStack[nextStack.length - 1]);
                }
              }}
            >
              <ChevronLeft size={18} />
            </button>
            <button type="button" className={`icon-btn${shuffled ? " lit" : ""}`} title="Shuffle" onClick={() => setShuffled((s) => !s)}>
              <Shuffle size={15} />
            </button>
            <button type="button" className="icon-btn" title="Previous" onClick={() => stepQueue(-1)}>
              <SkipBack size={17} />
            </button>
            <button type="button" className="play-btn" title={playing ? "Pause" : "Play"} onClick={() => setPlaying((p) => !p)}>
              {playing ? <Pause size={17} fill="currentColor" /> : <Play size={17} fill="currentColor" style={{ marginLeft: 2 }} />}
            </button>
            <button type="button" className="icon-btn" title="Next" onClick={() => stepQueue(1)}>
              <SkipForward size={17} />
            </button>
            <button
              type="button"
              className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
              title={`Repeat: ${repeatMode}`}
              onClick={() => setRepeatMode((m) => (m === "off" ? "all" : m === "all" ? "one" : "off"))}
            >
              <Repeat size={15} />
            </button>
          </div>

          <div className="lcd" data-tauri-drag-region>
            {currentSong ? (
              <>
                {currentSong.thumbnail_url ? (
                  <img className="lcd-cover" src={currentSong.thumbnail_url} alt="" />
                ) : (
                  <div className="lcd-cover" />
                )}
                <div className="lcd-meta">
                  <div className="lcd-title">{currentSong.title}</div>
                  <div className="lcd-sub">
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
                  title={currentLiked ? "Unlike" : "Like"}
                  onClick={() => handleToggleLike(currentSong)}
                >
                  <Heart size={15} fill={currentLiked ? "currentColor" : "none"} />
                </button>
              </>
            ) : (
              <div className="lcd-empty">
                <Music size={15} />
              </div>
            )}
          </div>

          <div className="topbar-right">
            <div className="volume-wrap">
              <Volume2 size={15} color="var(--text-secondary)" />
              <input
                type="range"
                min={0}
                max={100}
                value={volume}
                onChange={(e) => setVolume(Number(e.target.value))}
                className="volume-slider"
                aria-label="Volume"
              />
            </div>

            <button
              type="button"
              className={`icon-btn${queueOpen ? " lit" : ""}`}
              title="Up next"
              onClick={() => setQueueOpen((q) => !q)}
            >
              <ListMusic size={17} />
            </button>

            {/* Right-aligned Window Controls: choice between horizontally-flipped macOS dots or Windows Glass */}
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

        <div className="page-scroll">
          {tab === "home" && (
            <>
              <div className="page-header">
                <h1 className="page-title">Home</h1>
              </div>

              {recent.length > 0 && (
                <section className="section-block">
                  <h2 className="section-heading">Recents</h2>
                  <div className="track-list">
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

              {homePage?.sections.map((sec, i) => (
                <section className="section-block" key={`${sec.title}-${i}`}>
                  <h2 className="section-heading">{sec.title || "Recommended"}</h2>
                  <div className="card-grid">
                    {sec.items.slice(0, 12).map((item, j) => (
                      <button
                        type="button"
                        key={`${item.title}-${j}`}
                        className="card"
                        onClick={() => {
                          if (item.video_id) {
                            const t: Track = {
                              id: item.video_id,
                              title: item.title,
                              artist: item.subtitle,
                              thumbnail_url: item.thumbnail_url,
                              is_explicit: item.is_explicit,
                            };
                            playFromList([t], 0);
                          } else if (item.browse_id?.startsWith("UC")) {
                            openArtist(item.title, item.browse_id);
                          }
                        }}
                      >
                        {item.thumbnail_url ? (
                          <img className="card-art" src={item.thumbnail_url} alt="" loading="lazy" />
                        ) : (
                          <div className="card-art" />
                        )}
                        <div className="card-title">{item.title}</div>
                        <div className="card-sub">{item.subtitle}</div>
                      </button>
                    ))}
                  </div>
                </section>
              ))}
            </>
          )}

          {tab === "explore" && (
            <>
              <div className="page-header">
                <h1 className="page-title">Explore</h1>
              </div>
              {explorePage?.sections.map((sec, i) => (
                <section className="section-block" key={`${sec.title}-${i}`}>
                  <h2 className="section-heading">{sec.title || "Charts"}</h2>
                  <div className="card-grid">
                    {sec.items.slice(0, 12).map((item, j) => (
                      <button
                        type="button"
                        key={`${item.title}-${j}`}
                        className="card"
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
                          <img className="card-art" src={item.thumbnail_url} alt="" loading="lazy" />
                        ) : (
                          <div className="card-art" />
                        )}
                        <div className="card-title">{item.title}</div>
                        <div className="card-sub">{item.subtitle}</div>
                      </button>
                    ))}
                  </div>
                </section>
              ))}
            </>
          )}

          {tab === "search" && (
            <>
              <div className="page-header">
                <h1 className="page-title">Search</h1>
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
              <div className="page-header">
                <h1 className="page-title">History</h1>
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
              <div className="page-header">
                <h1 className="page-title">Liked songs</h1>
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
              <div className="page-header">
                <h1 className="page-title">Library</h1>
                <button
                  type="button"
                  className="pill-btn"
                  onClick={async () => {
                    const name = `Playlist ${playlists.length + 1}`;
                    setPlaylists(await api.createPlaylist(name));
                  }}
                >
                  <Plus size={14} />
                  <span>New playlist</span>
                </button>
              </div>
              <div className="card-grid">
                {playlists.map((p) => (
                  <button
                    type="button"
                    key={p.id}
                    className="card"
                    onClick={async () => {
                      const tracks = await api.getPlaylistTracks(p.id);
                      setActivePlaylist({ summary: p, tracks });
                      navigate("playlist");
                    }}
                  >
                    {p.cover_url ? (
                      <img className="card-art" src={p.cover_url} alt="" />
                    ) : (
                      <div className="card-art" />
                    )}
                    <div className="card-title">{p.name}</div>
                    <div className="card-sub">{p.track_count} songs</div>
                  </button>
                ))}
              </div>
            </>
          )}

          {tab === "playlist" && activePlaylist && (
            <>
              <div className="page-header">
                <h1 className="page-title">{activePlaylist.summary.name}</h1>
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
              <div className="page-header">
                <h1 className="page-title">{artistView.name}</h1>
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
              <div className="page-header">
                <h1 className="page-title">Spotify playlist sync</h1>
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
                        Paste any public Spotify playlist URL above to keep it mirrored inside your library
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
              <div className="page-header">
                <h1 className="page-title">Settings</h1>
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
                    <div className="settings-desc">Active indicators and progress controls</div>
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
                    <div className="settings-desc">
                      Top-right controls beside the left profile icon
                    </div>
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
                    <div className="settings-desc">Backdrop translucency behind top bar</div>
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
                    <div className="settings-desc">Disabled by default for full privacy and low idle overhead</div>
                  </div>
                  <span className="settings-desc">{config.endpoints.telemetry_enabled ? "On" : "Off"}</span>
                </div>
              </div>
            </>
          )}
        </div>
      </main>

      {queueOpen && (
        <aside className="queue-panel">
          <div className="queue-head">
            <span style={{ fontSize: 15, fontWeight: 600 }}>Up next</span>
            <button type="button" className="icon-btn" onClick={() => setQueueOpen(false)}>
              <X size={16} />
            </button>
          </div>
          <div className="nav-scroll" style={{ paddingTop: 10 }}>
            {queue.map((t, i) => (
              <TrackRow
                key={`${t.id}-q-${i}`}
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

      {/* Left-anchored Account Popover under the left profile button */}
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
