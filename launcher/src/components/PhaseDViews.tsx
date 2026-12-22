import React, { useEffect, useState } from "react";
import { Bell, BookOpen, Headphones, Play, RefreshCw, Search, Server, Trash2 } from "lucide-react";
import { api } from "../api";
import type {
  ArtistReleaseAlert,
  AudiobookItem,
  AudiobookPage,
  FollowedArtist,
  ShelfItem,
  PodcastShow,
  PodcastShowPage,
  SubsonicAlbum,
  SubsonicPlaylist,
  SubsonicStatus,
  Track,
} from "../types";
import { CoverArt } from "./CoverArt";
import { EmptyState, PageHeader } from "./PageChrome";
import { ShelfCard } from "./ShelfCard";
import { ShelfSection } from "./ShelfSection";
import { TrackRow } from "./TrackRow";

const podcastTopics = ["Music", "Science", "News", "Technology", "Storytelling"];
let podcastDiscovery: { fetchedAt: number; shelves: { title: string; shows: PodcastShow[] }[] } | null = null;
let podcastRequest: Promise<{ title: string; shows: PodcastShow[] }[]> | null = null;
function discoverPodcasts() {
  if (podcastDiscovery && Date.now() - podcastDiscovery.fetchedAt < 15 * 60_000) return Promise.resolve(podcastDiscovery.shelves);
  if (podcastRequest) return podcastRequest;
  podcastRequest = Promise.allSettled(podcastTopics.map(async (title) => ({ title, shows: (await api.searchRssPodcasts(title)).slice(0, 12) })))
    .then(results => {
      const seen = new Set<string>();
      const shelves = results.flatMap(result => {
        if (result.status !== "fulfilled") return [];
        const shows = result.value.shows.filter(show => {
          if (seen.has(show.browse_id)) return false;
          seen.add(show.browse_id);
          return true;
        });
        return shows.length ? [{ ...result.value, shows }] : [];
      });
      if (shelves.length) podcastDiscovery = { fetchedAt: Date.now(), shelves };
      return shelves;
    }).finally(() => { podcastRequest = null; });
  return podcastRequest;
}

export const PodcastsView: React.FC<{
  onPlayList: (tracks: Track[], index: number) => void;
  onNotify: (msg: string) => void;
}> = ({ onPlayList, onNotify }) => {
  const [query, setQuery] = useState("");
  const [shows, setShows] = useState<PodcastShow[]>([]);
  const [activeShow, setActiveShow] = useState<PodcastShowPage | null>(null);
  const [loading, setLoading] = useState(false);
  const [searched, setSearched] = useState(false);
  const [discovery, setDiscovery] = useState(podcastDiscovery?.shelves ?? []);
  const [discovering, setDiscovering] = useState(!podcastDiscovery);
  useEffect(() => {
    let active = true;
    discoverPodcasts().then(shelves => { if (active) setDiscovery(shelves); })
      .finally(() => { if (active) setDiscovering(false); });
    return () => { active = false; };
  }, []);

  const runSearch = async (q: string) => {
    const clean = q.trim();
    if (!clean) return;
    setSearched(true);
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

  const openShow = async (showId: string, play = false) => {
    setLoading(true);
    try {
      const page = await api.browsePodcastShow(showId);
      setActiveShow(page);
      if (play && page.episodes.length) onPlayList(episodeTracks(page), 0);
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
        {searched && <button type="button" className="pill-btn" onClick={() => { setSearched(false); setQuery(""); setShows([]); setActiveShow(null); }}>Browse</button>}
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
                liked={false}
                onPlay={() => onPlayList(list, idx)}
              />
            ))}
          </div>
        </div>
      ) : !searched && discovery.length ? (
        <div className="podcast-discovery">
          {discovery.map(shelf => <ShelfSection key={shelf.title} title={shelf.title} action={<button type="button" className="pill-btn" onClick={() => {setQuery(shelf.title); void runSearch(shelf.title);}}>View all</button>}>
            {shelf.shows.map(show => <ShelfCard key={show.browse_id} title={show.title} subtitle={show.author} coverUrl={show.thumbnail_url} onOpen={() => openShow(show.browse_id)} onPlay={() => openShow(show.browse_id, true)}/>)}
          </ShelfSection>)}
        </div>
      ) : !searched && discovering ? <div className="shelf-grid discovery-skeleton" aria-label="Loading podcasts">{Array.from({length: 5}, (_, index) => <div key={index}/>)}</div>
      : shows.length === 0 ? (
        <EmptyState icon={<Headphones size={28}/>} title={loading ? "Finding podcasts" : searched ? "No podcasts found" : "Find your next listen"} description={searched ? "Search by show or creator, or paste a feed address." : "Search for a show or RSS feed to browse and stream episodes."} action={!searched&&!loading?<>{["Music","Science","News","Technology"].map(term=><button key={term} type="button" className="pill-btn" onClick={()=>{setQuery(term);void runSearch(term);}}>{term}</button>)}</>:undefined}/>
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
              onPlay={() => openShow(s.browse_id, true)}
            />
          ))}
        </div>
      )}
    </div>
  );
};

export const ReleasesView: React.FC<{
  navigation: React.ReactNode;
  followed: FollowedArtist[];
  onFollowedChange: (artists: FollowedArtist[]) => void;
  subscriptions: ShelfItem[];
  onOpenArtist: (name: string, id?: string | null) => void;
  onPlayArtist: (item: ShelfItem) => void;
  onOpenBrowse: (title: string, browseId: string, params?: string | null, playlistId?: string | null, cover?: string | null, artist?: string | null) => void;
  onNotify: (msg: string) => void;
}> = ({ navigation, followed, onFollowedChange, subscriptions, onOpenArtist, onPlayArtist, onOpenBrowse, onNotify }) => {
  const [alerts, setAlerts] = useState<ArtistReleaseAlert[]>([]);
  const [checking, setChecking] = useState(false);
  const [query, setQuery] = useState("");
  const [latest, setLatest] = useState<ArtistReleaseAlert[]>([]);
  const [loadingReleases, setLoadingReleases] = useState(true);
  const [releaseRevision, setReleaseRevision] = useState(0);
  const artistSources = followed.length ? followed : subscriptions.filter(item => item.browse_id).map(item => ({ browse_id: item.browse_id!, name: item.title }));
  const releaseKey = artistSources.slice(0, 18).map(artist => artist.browse_id).join("|");
  const candidates = subscriptions.filter((a) => a.browse_id && !followed.some((f) => f.browse_id === a.browse_id));
  const filtered = followed.filter((a) => a.name.toLowerCase().includes(query.toLowerCase()));
  useEffect(() => {
    let canceled = false;
    if (!artistSources.length) { setLoadingReleases(false); return; }
    setLoadingReleases(true);
    Promise.allSettled(artistSources.slice(0, 18).map(async (artist) => {
      const page = await api.browseYtm(artist.browse_id);
      const releases = page.sections.filter((section) => /album|single|release/i.test(section.title)).flatMap((section) => section.items);
      return releases.filter((item) => item.browse_id).slice(0, 2).map((item) => ({ artist_browse_id: artist.browse_id, artist_name: artist.name, item }));
    })).then((results) => {
      if (!canceled) {
        const seen = new Set<string>();
        const releases = results.flatMap(r => r.status === "fulfilled" ? r.value : []).filter(release => {
          const id = release.item.browse_id!;
          if (seen.has(id)) return false;
          seen.add(id);
          return true;
        });
        const year = (release: ArtistReleaseAlert) => Number(release.item.subtitle?.match(/\b(?:19|20)\d{2}\b/)?.[0] ?? 0);
        setLatest(releases.sort((a,b) => year(b) - year(a)));
        setLoadingReleases(false);
      }
    });
    return () => { canceled = true; };
  }, [releaseKey, releaseRevision]);
  const refresh = async () => {
    setChecking(true);
    try {
      const found = await api.checkFollowedReleases();
      setAlerts(found);
      setReleaseRevision(value => value + 1);
      onFollowedChange(await api.listFollowedArtists());
      onNotify(found.length ? `Found ${found.length} new releases` : "You are up to date");
    } catch (e) { onNotify(String(e)); }
    finally { setChecking(false); }
  };
  const visible = alerts.length ? alerts : latest;
  return (
    <div className="view-enter releases-page">
      <PageHeader title="Release radar" description="New music from the artists you follow." tabs={navigation} actions={<button className="pill-btn primary" disabled={checking} onClick={refresh}><RefreshCw size={16} className={checking ? "spin" : ""}/> Sync</button>}/>
      {loadingReleases && !visible.length && <section className="section-block"><h2 className="section-heading">Latest releases</h2><div className="shelf-grid discovery-skeleton" aria-label="Loading releases">{Array.from({length: 5}, (_, index) => <div key={index}/>)}</div></section>}
      {!!visible.length && <section className="section-block"><h2 className="section-heading">{alerts.length ? "New releases" : "Latest releases"}</h2><div className="shelf-grid">{visible.map((release, index) => <ShelfCard key={`${release.artist_browse_id}-${release.item.browse_id}-${index}`} title={release.item.title} subtitle={`${release.artist_name} · ${release.item.subtitle || "Release"}`} coverUrl={release.item.thumbnail_url} onOpen={() => { if (release.item.browse_id) onOpenBrowse(release.item.title, release.item.browse_id, release.item.params, release.item.playlist_id, release.item.thumbnail_url, release.artist_name); }} />)}</div></section>}
      <section className="section-block"><div className="section-head"><h2 className="section-heading">Your artists <small>{followed.length}</small></h2><input className="field-input artist-library-search" placeholder="Find in your artists" value={query} onChange={(e) => setQuery(e.target.value)} /></div>
        {followed.length === 0 ? <div className="release-empty"><Bell size={30} /><h3>Follow your favorite artists</h3><p>New albums and singles will appear here.</p></div> : <div className="followed-artists-grid">{filtered.map((artist) => <ShelfCard key={artist.browse_id} title={artist.name} subtitle="Artist" coverUrl={artist.thumbnail_url} round artistFallback onOpen={() => onOpenArtist(artist.name, artist.browse_id)} onPlay={() => onPlayArtist({title:artist.name, subtitle:"Artist", browse_id:artist.browse_id, thumbnail_url:artist.thumbnail_url, is_artist:true,is_explicit:false})} cornerTools={<button className="shelf-nav-btn" title="Unfollow" aria-label={`Unfollow ${artist.name}`} onClick={async () => { try { onFollowedChange(await api.unfollowArtist(artist.browse_id)); } catch (error) { onNotify(String(error)); } }}><Trash2 size={14} /></button>} />)}</div>}
      </section>
      {!!candidates.length && <section className="section-block"><h2 className="section-heading">From your YouTube Music library</h2><div className="followed-artists-grid">{candidates.map((artist) => <ShelfCard key={artist.browse_id} title={artist.title} subtitle="Artist" coverUrl={artist.thumbnail_url} round artistFallback onOpen={() => onOpenArtist(artist.title, artist.browse_id)} onPlay={()=>onPlayArtist(artist)}><button className="pill-btn" onClick={async (e) => { e.stopPropagation(); try { onFollowedChange(await api.followArtist(artist.browse_id!, artist.title, artist.thumbnail_url)); } catch (error) { onNotify(String(error)); } }}>Follow</button></ShelfCard>)}</div></section>}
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
                liked={false}
                onPlay={() => onPlayList(list, idx)}
              />
            ))}
          </div>
        </div>
      ) : books.length === 0 && !loading ? (
        <EmptyState icon={<BookOpen size={28}/>} title="No audiobooks found" description="Try searching for a different title or author."/>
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
