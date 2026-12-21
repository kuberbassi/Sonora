import React, { useEffect, useState } from "react";
import { Bell, BookOpen, Headphones, Play, RefreshCw, Search, Server, Trash2 } from "lucide-react";
import { api } from "../api";
import type {
  ArtistReleaseAlert,
  AudiobookItem,
  AudiobookPage,
  FollowedArtist,
  PodcastShow,
  PodcastShowPage,
  SubsonicAlbum,
  SubsonicPlaylist,
  SubsonicStatus,
  Track,
} from "../types";
import { CoverArt } from "./CoverArt";
import { ShelfCard } from "./ShelfCard";
import { TrackRow } from "./TrackRow";

export const PodcastsView: React.FC<{
  onPlayList: (tracks: Track[], index: number) => void;
  onNotify: (msg: string) => void;
}> = ({ onPlayList, onNotify }) => {
  const [query, setQuery] = useState("");
  const [shows, setShows] = useState<PodcastShow[]>([]);
  const [activeShow, setActiveShow] = useState<PodcastShowPage | null>(null);
  const [loading, setLoading] = useState(false);

  const runSearch = async (q: string) => {
    const clean = q.trim();
    if (!clean) return;
    setLoading(true);
    setActiveShow(null);
    try {
      setShows(await api.searchRssPodcasts(clean));
    } catch (e) {
      onNotify(`Podcast search failed: ${String(e)}`);
    } finally {
      setLoading(false);
    }
  };

  const openShow = async (showId: string) => {
    setLoading(true);
    try {
      setActiveShow(await api.browsePodcastShow(showId));
    } catch (e) {
      onNotify(`Could not open show: ${String(e)}`);
    } finally {
      setLoading(false);
    }
  };

  const episodeTracks = (page: PodcastShowPage): Track[] =>
    page.episodes.map((ep) => ({
      id: ep.video_id,
      title: ep.title,
      artist: ep.show_title || page.show.author,
      thumbnail_url: ep.thumbnail_url || page.show.thumbnail_url,
      duration_text: ep.duration_text,
      is_explicit: false,
    }));

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Podcasts</h1>
      </div>

      <form
        className="inline-form"
        onSubmit={(e) => {
          e.preventDefault();
          runSearch(query);
        }}
      >
        <input
          className="field-input"
          placeholder="Search RSS podcasts"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button type="submit" className="pill-btn primary" disabled={loading}>
          <Search size={14} />
          <span>{loading ? "Searching" : "Search"}</span>
        </button>
      </form>

      {activeShow ? (
        <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
          <div style={{ display: "flex", gap: 16, alignItems: "center", flexWrap: "wrap" }}>
            <CoverArt src={activeShow.show.thumbnail_url} className="detail-cover" sizePx={240} />
            <div style={{ flex: 1, minWidth: 220 }}>
              <button
                type="button"
                className="pill-btn"
                style={{ marginBottom: 8 }}
                onClick={() => setActiveShow(null)}
              >
                Back to results
              </button>
              <h2 className="hero-title" style={{ fontSize: 24 }}>{activeShow.show.title}</h2>
              <p className="settings-desc">{activeShow.show.author}</p>
              {activeShow.show.description && (
                <p className="settings-desc" style={{ marginTop: 6, maxWidth: 680 }}>
                  {activeShow.show.description}
                </p>
              )}
            </div>
          </div>

          <div className="track-list">
            {episodeTracks(activeShow).map((t, idx, list) => (
              <TrackRow
                key={t.id}
                track={t}
                index={idx}
                active={false}
                liked={false}
                onPlay={() => onPlayList(list, idx)}
                onToggleLike={() => {}}
                onOpenArtist={() => {}}
                onContextMenu={() => {}}
              />
            ))}
          </div>
        </div>
      ) : shows.length === 0 ? (
        <div className="inspector-empty" style={{ padding: "40px 0" }}>
          <Headphones size={24} />
          <p>Search any podcast feed to browse and stream episodes directly.</p>
        </div>
      ) : (
        <div className="shelf-grid">
          {shows.map((s) => (
            <ShelfCard
              key={s.browse_id}
              title={s.title}
              subtitle={s.author}
              coverUrl={s.thumbnail_url}
              sizePx={480}
              onOpen={() => openShow(s.browse_id)}
              onPlay={() => openShow(s.browse_id)}
            />
          ))}
        </div>
      )}
    </div>
  );
};

export const ReleasesView: React.FC<{
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenBrowse: (title: string, browseId: string, params?: string | null, playlistId?: string | null, cover?: string | null, artist?: string | null) => void;
  onNotify: (msg: string) => void;
}> = ({ onOpenArtist, onOpenBrowse, onNotify }) => {
  const [followed, setFollowed] = useState<FollowedArtist[]>([]);
  const [alerts, setAlerts] = useState<ArtistReleaseAlert[]>([]);
  const [checking, setChecking] = useState(false);

  const load = async () => {
    try {
      setFollowed(await api.listFollowedArtists());
    } catch (e) {
      onNotify(String(e));
    }
  };

  useEffect(() => {
    load();
  }, []);

  const checkNew = async () => {
    setChecking(true);
    try {
      const found = await api.checkFollowedReleases();
      setAlerts(found);
      onNotify(
        found.length === 0 ? "No new releases found" : `Found ${found.length} new releases`
      );
      await load();
    } catch (e) {
      onNotify(`Release check failed: ${String(e)}`);
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Followed releases</h1>
        <button type="button" className="pill-btn primary" disabled={checking} onClick={checkNew}>
          <RefreshCw size={14} className={checking ? "spin" : ""} />
          <span>{checking ? "Checking" : "Check new releases"}</span>
        </button>
      </div>

      {alerts.length > 0 && (
        <section style={{ marginBottom: 24 }}>
          <h2 className="section-heading">New releases</h2>
          <div className="shelf-grid">
            {alerts.map((a, idx) => (
              <ShelfCard
                key={`${a.artist_browse_id}-${idx}`}
                title={a.item.title}
                subtitle={`${a.artist_name}${a.item.subtitle ? ` · ${a.item.subtitle}` : ""}`}
                coverUrl={a.item.thumbnail_url}
                sizePx={480}
                onOpen={() => {
                  if (a.item.browse_id) {
                    onOpenBrowse(a.item.title, a.item.browse_id, a.item.params, a.item.playlist_id, a.item.thumbnail_url, a.artist_name);
                  }
                }}
                onPlay={() => {
                  if (a.item.browse_id) {
                    onOpenBrowse(a.item.title, a.item.browse_id, a.item.params, a.item.playlist_id, a.item.thumbnail_url, a.artist_name);
                  }
                }}
              />
            ))}
          </div>
        </section>
      )}

      <h2 className="section-heading">Followed artists ({followed.length})</h2>
      {followed.length === 0 ? (
        <div className="inspector-empty" style={{ padding: "36px 0" }}>
          <Bell size={24} />
          <p>Follow artists from their profile pages to track new albums and singles here.</p>
        </div>
      ) : (
        <div className="shelf-grid">
          {followed.map((a) => (
            <div key={a.browse_id} style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <ShelfCard
                title={a.name}
                subtitle={`${a.known_release_ids.length} tracked releases`}
                coverUrl={a.thumbnail_url}
                round
                sizePx={480}
                onOpen={() => onOpenArtist(a.name, a.browse_id)}
                onPlay={() => onOpenArtist(a.name, a.browse_id)}
              />
              <button
                type="button"
                className="pill-btn"
                style={{ alignSelf: "flex-start", height: 28, fontSize: 12 }}
                onClick={async () => {
                  setFollowed(await api.unfollowArtist(a.browse_id));
                  onNotify(`Unfollowed ${a.name}`);
                }}
              >
                <Trash2 size={12} />
                <span>Unfollow</span>
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};

export const AudiobooksView: React.FC<{
  onPlayList: (tracks: Track[], index: number) => void;
  onNotify: (msg: string) => void;
}> = ({ onPlayList, onNotify }) => {
  const [query, setQuery] = useState("");
  const [books, setBooks] = useState<AudiobookItem[]>([]);
  const [activeBook, setActiveBook] = useState<AudiobookPage | null>(null);
  const [loading, setLoading] = useState(false);

  const search = async (q: string) => {
    setLoading(true);
    setActiveBook(null);
    try {
      setBooks(await api.searchAudiobooks(q.trim() || null, 0));
    } catch (e) {
      onNotify(`Audiobook search failed: ${String(e)}`);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    search("");
  }, []);

  const openBook = async (id: string) => {
    setLoading(true);
    try {
      setActiveBook(await api.fetchAudiobook(id));
    } catch (e) {
      onNotify(`Could not load audiobook: ${String(e)}`);
    } finally {
      setLoading(false);
    }
  };

  const chapterTracks = (page: AudiobookPage): Track[] =>
    page.chapters.map((ch) => ({
      id: ch.id,
      title: `${ch.number}. ${ch.title}`,
      artist: page.book.author,
      album_name: page.book.title,
      thumbnail_url: page.book.cover_url,
      duration_ms: ch.duration_ms > 0 ? ch.duration_ms : null,
      is_explicit: false,
    }));

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Audiobooks</h1>
      </div>

      <form
        className="inline-form"
        onSubmit={(e) => {
          e.preventDefault();
          search(query);
        }}
      >
        <input
          className="field-input"
          placeholder="Search LibriVox audiobooks"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button type="submit" className="pill-btn primary" disabled={loading}>
          <Search size={14} />
          <span>{loading ? "Loading" : "Search"}</span>
        </button>
      </form>

      {activeBook ? (
        <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
          <div style={{ display: "flex", gap: 16, alignItems: "center", flexWrap: "wrap" }}>
            <CoverArt src={activeBook.book.cover_url} className="detail-cover" sizePx={240} />
            <div style={{ flex: 1, minWidth: 220 }}>
              <button
                type="button"
                className="pill-btn"
                style={{ marginBottom: 8 }}
                onClick={() => setActiveBook(null)}
              >
                Back to books
              </button>
              <h2 className="hero-title" style={{ fontSize: 24 }}>{activeBook.book.title}</h2>
              <p className="settings-desc">
                {[activeBook.book.author, activeBook.book.runtime].filter(Boolean).join(" · ")}
              </p>
              {activeBook.description && (
                <p className="settings-desc" style={{ marginTop: 6, maxWidth: 680 }}>
                  {activeBook.description}
                </p>
              )}
            </div>
          </div>
          <div className="track-list">
            {chapterTracks(activeBook).map((t, idx, list) => (
              <TrackRow
                key={t.id}
                track={t}
                index={idx}
                active={false}
                liked={false}
                onPlay={() => onPlayList(list, idx)}
                onToggleLike={() => {}}
                onOpenArtist={() => {}}
                onContextMenu={() => {}}
              />
            ))}
          </div>
        </div>
      ) : books.length === 0 && !loading ? (
        <div className="inspector-empty" style={{ padding: "36px 0" }}>
          <BookOpen size={24} />
          <p>No audiobooks found.</p>
        </div>
      ) : (
        <div className="shelf-grid">
          {books.map((b) => (
            <ShelfCard
              key={b.id}
              title={b.title}
              subtitle={[b.author, b.runtime].filter(Boolean).join(" · ")}
              coverUrl={b.cover_url}
              sizePx={480}
              onOpen={() => openBook(b.id)}
              onPlay={() => openBook(b.id)}
            />
          ))}
        </div>
      )}
    </div>
  );
};

export const SubsonicView: React.FC<{
  onPlayList: (tracks: Track[], index: number) => void;
  onNotify: (msg: string) => void;
}> = ({ onPlayList, onNotify }) => {
  const [status, setStatus] = useState<SubsonicStatus | null>(null);
  const [address, setAddress] = useState("");
  const [user, setUser] = useState("");
  const [password, setPassword] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [albums, setAlbums] = useState<SubsonicAlbum[]>([]);
  const [playlists, setPlaylists] = useState<SubsonicPlaylist[]>([]);
  const [songs, setSongs] = useState<Track[]>([]);
  const [activeTitle, setActiveTitle] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const loadLibrary = async () => {
    const [aRes, pRes, rRes] = await Promise.allSettled([
      api.subsonicAlbums("newest", 24),
      api.subsonicPlaylists(),
      api.subsonicRandomSongs(20),
    ]);
    if (aRes.status === "fulfilled") setAlbums(aRes.value);
    if (pRes.status === "fulfilled") setPlaylists(pRes.value);
    if (rRes.status === "fulfilled") {
      setSongs(rRes.value);
      setActiveTitle("Random songs");
    }
  };

  useEffect(() => {
    api
      .subsonicStatus()
      .then((s) => {
        setStatus(s);
        if (s.connected) loadLibrary();
      })
      .catch(() => {});
  }, []);

  const connect = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const next = await api.subsonicConnect(address.trim(), user.trim(), password);
      setStatus(next);
      setPassword("");
      onNotify("Connected to Subsonic server");
      await loadLibrary();
    } catch (err) {
      onNotify(`Subsonic connect failed: ${String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const disconnect = async () => {
    setBusy(true);
    try {
      setStatus(await api.subsonicDisconnect());
      setAlbums([]);
      setPlaylists([]);
      setSongs([]);
      setActiveTitle(null);
      onNotify("Disconnected from Subsonic server");
    } finally {
      setBusy(false);
    }
  };

  const doSearch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!searchQuery.trim()) return;
    setBusy(true);
    try {
      const res = await api.subsonicSearch(searchQuery.trim());
      setAlbums(res.albums);
      setSongs(res.songs);
      setActiveTitle(`Search: ${searchQuery.trim()}`);
    } catch (err) {
      onNotify(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Subsonic / Navidrome</h1>
        {status?.connected && (
          <button type="button" className="pill-btn" disabled={busy} onClick={disconnect}>
            Disconnect
          </button>
        )}
      </div>

      {!status?.connected ? (
        <form onSubmit={connect} className="settings-group" style={{ padding: 16, display: "flex", flexDirection: "column", gap: 10, maxWidth: 460 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Server size={16} />
            <span className="settings-title">Connect your self-hosted server</span>
          </div>
          <input
            className="field-input"
            placeholder="https://music.example.com"
            value={address}
            onChange={(e) => setAddress(e.target.value)}
            required
          />
          <input
            className="field-input"
            placeholder="Username"
            value={user}
            onChange={(e) => setUser(e.target.value)}
            required
          />
          <input
            className="field-input"
            type="password"
            placeholder="Password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            required
          />
          <button type="submit" className="pill-btn primary" disabled={busy}>
            <Play size={14} fill="currentColor" />
            <span>{busy ? "Connecting" : "Connect"}</span>
          </button>
        </form>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <div className="settings-desc">
            Connected to {status.url} as {status.user}
            {status.server_type ? ` (${status.server_type})` : ""}
          </div>
          <form className="inline-form" onSubmit={doSearch}>
            <input
              className="field-input"
              placeholder="Search albums, artists, or songs"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
            <button type="submit" className="pill-btn primary" disabled={busy}>
              <Search size={14} />
              <span>Search</span>
            </button>
            <button type="button" className="pill-btn" disabled={busy} onClick={loadLibrary}>
              <RefreshCw size={14} />
              <span>Refresh</span>
            </button>
          </form>

          {playlists.length > 0 && (
            <section>
              <h2 className="section-heading">Playlists</h2>
              <div className="shelf-grid">
                {playlists.map((pl) => (
                  <ShelfCard
                    key={pl.id}
                    title={pl.name}
                    subtitle={`${pl.song_count} songs`}
                    coverUrl={pl.cover}
                    sizePx={480}
                    onOpen={async () => {
                      const page = await api.subsonicPlaylist(pl.id);
                      setSongs(page.songs);
                      setActiveTitle(page.playlist.name);
                    }}
                    onPlay={async () => {
                      const page = await api.subsonicPlaylist(pl.id);
                      if (page.songs.length > 0) onPlayList(page.songs, 0);
                    }}
                  />
                ))}
              </div>
            </section>
          )}

          {albums.length > 0 && (
            <section>
              <h2 className="section-heading">Albums</h2>
              <div className="shelf-grid">
                {albums.map((alb) => (
                  <ShelfCard
                    key={alb.id}
                    title={alb.name}
                    subtitle={[alb.artist, alb.year ? String(alb.year) : null].filter(Boolean).join(" · ")}
                    coverUrl={alb.cover}
                    sizePx={480}
                    onOpen={async () => {
                      const page = await api.subsonicAlbum(alb.id);
                      setSongs(page.songs);
                      setActiveTitle(page.album.name);
                    }}
                    onPlay={async () => {
                      const page = await api.subsonicAlbum(alb.id);
                      if (page.songs.length > 0) onPlayList(page.songs, 0);
                    }}
                  />
                ))}
              </div>
            </section>
          )}

          {songs.length > 0 && (
            <section>
              <h2 className="section-heading">{activeTitle ?? "Songs"}</h2>
              <div className="track-list">
                {songs.map((t, idx, list) => (
                  <TrackRow
                    key={`${t.id}-${idx}`}
                    track={t}
                    index={idx}
                    active={false}
                    liked={false}
                    onPlay={() => onPlayList(list, idx)}
                    onToggleLike={() => {}}
                    onOpenArtist={() => {}}
                    onContextMenu={() => {}}
                  />
                ))}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
};
