import React, { useEffect, useState } from "react";
import { Disc3, Play, Radio as RadioIcon, Search } from "lucide-react";
import { api } from "../api";
import type {
  DownloadedTrack,
  RadioStation,
  ReplayStats,
  SearchBundle,
  Track,
} from "../types";
import { CoverArt, upgradeThumbUrl } from "./CoverArt";
import { RubberSegment } from "./RubberSegment";
import { TrackRow } from "./TrackRow";

export const RadioView: React.FC<{
  stations: RadioStation[];
  loading: boolean;
  activeStationUrl: string | null;
  onSearch: (q: string) => void;
  onPlayStation: (s: RadioStation) => void;
}> = ({ stations, loading, activeStationUrl, onSearch, onPlayStation }) => {
  const [query, setQuery] = useState("");

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Live radio</h1>
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          onSearch(query);
        }}
        className="inline-form"
      >
        <input
          className="field-input"
          placeholder="Search stations, genres, or cities"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button type="submit" className="pill-btn primary" disabled={loading}>
          <Search size={14} />
          <span>{loading ? "Loading" : "Find stations"}</span>
        </button>
      </form>

      <div className="station-grid">
        {stations.map((s) => {
          const active = activeStationUrl === s.stream_url;
          return (
            <button
              key={s.id}
              type="button"
              className={`station-card${active ? " active" : ""}`}
              onClick={() => onPlayStation(s)}
            >
              <div className="station-art-wrap">
                {s.favicon ? (
                  <img className="station-art" src={s.favicon} alt="" />
                ) : (
                  <div className="station-art placeholder">
                    <RadioIcon size={22} />
                  </div>
                )}
              </div>
              <div className="station-meta">
                <div className="shelf-title">{s.name}</div>
                <div className="shelf-sub">
                  {[s.country, s.bitrate ? `${s.bitrate} kbps` : null].filter(Boolean).join(" · ")}
                </div>
              </div>
              <span className="station-play-badge">
                <Play size={14} fill="currentColor" />
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
};

export const ReplayView: React.FC<{
  stats: ReplayStats | null;
  days: number;
  likedIds: Set<string>;
  currentSongId: string | null;
  compact: boolean;
  onChangeDays: (d: number) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
}> = ({
  stats,
  days,
  likedIds,
  currentSongId,
  compact,
  onChangeDays,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onContextMenu,
}) => {
  const totalMinutes = stats ? Math.round(stats.total_heard_ms / 60_000) : 0;
  const totalHours = (totalMinutes / 60).toFixed(1);
  const tracksOnly = stats?.top_tracks.map((x) => x.track) ?? [];
  const topArtist = stats?.top_artists[0] ?? null;
  const maxTrackPlays = Math.max(1, ...(stats?.top_tracks.slice(0, 5).map((t) => t.play_count) ?? [1]));
  const heroArt = upgradeThumbUrl(
    topArtist?.thumbnail_url ?? tracksOnly[0]?.thumbnail_url,
    720
  );

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Sonora Wrapped</h1>
        <RubberSegment
          size="sm"
          equalSlots={false}
          aria-label="Wrapped period"
          value={String(days)}
          onChange={(d) => onChangeDays(Number(d))}
          items={[
            { value: "7", label: "7 days" },
            { value: "30", label: "30 days" },
            { value: "365", label: "Year" },
            { value: "0", label: "All time" },
          ]}
        />
      </div>

      {/* Wrapped Spotlight Hero Card */}
      <div className="wrapped-hero">
        {heroArt && <img className="wrapped-hero-blur" src={heroArt} alt="" aria-hidden="true" />}
        <div className="wrapped-hero-scrim" />
        <div className="wrapped-hero-inner">
          <div className="wrapped-spotlight-left">
            <span className="detail-kind">Listening signature</span>
            <h2 className="wrapped-headline">
              {topArtist ? `${topArtist.artist} leads your rotation` : "Start playing to build your Wrapped"}
            </h2>
            <p className="settings-desc" style={{ maxWidth: 460 }}>
              {stats && stats.total_plays > 0
                ? `${stats.total_plays} streams across ${stats.unique_tracks} unique songs (${totalHours} hours tuned in).`
                : "Play tracks and sync your YouTube Music history to unlock personalized listening highlights."}
            </p>
            {tracksOnly.length > 0 && (
              <div style={{ marginTop: 14 }}>
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={() => onPlayList(tracksOnly, 0)}
                >
                  <Play size={14} fill="currentColor" />
                  <span>Play your Wrapped mix</span>
                </button>
              </div>
            )}
          </div>

          {topArtist && (
            <button
              type="button"
              className="wrapped-artist-pill"
              onClick={() => onOpenArtist(topArtist.artist, topArtist.artist_id)}
            >
              <CoverArt
                src={topArtist.thumbnail_url ?? tracksOnly[0]?.thumbnail_url}
                title={topArtist.artist}
                className="wrapped-artist-avatar"
                round
                artistFallback
                sizePx={320}
              />
              <div style={{ textAlign: "left" }}>
                <div className="detail-kind">#1 Top Artist</div>
                <div className="shelf-title" style={{ fontSize: 16 }}>
                  {topArtist.artist}
                </div>
                <div className="shelf-sub">{topArtist.play_count} plays</div>
              </div>
            </button>
          )}
        </div>
      </div>

      <div className="stat-grid">
        <div className="stat-card">
          <div className="stat-label">Total plays</div>
          <div className="stat-value">{stats?.total_plays ?? 0}</div>
        </div>
        <div className="stat-card">
          <div className="stat-label">Minutes listened</div>
          <div className="stat-value">{totalMinutes}</div>
        </div>
        <div className="stat-card">
          <div className="stat-label">Unique tracks</div>
          <div className="stat-value">{stats?.unique_tracks ?? 0}</div>
        </div>
      </div>

      {stats && stats.top_tracks.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Top 5 podium</h2>
          <div className="wrapped-podium">
            {stats.top_tracks.slice(0, 5).map((entry, idx) => {
              const pct = Math.max(12, Math.round((entry.play_count / maxTrackPlays) * 100));
              return (
                <button
                  key={`${entry.track.id}-podium-${idx}`}
                  type="button"
                  className="podium-row"
                  onClick={() => onPlayList(tracksOnly, idx)}
                >
                  <span className="podium-rank">{idx + 1}</span>
                  <CoverArt
                    src={entry.track.thumbnail_url}
                    title={entry.track.title}
                    className="track-art"
                    sizePx={180}
                  />
                  <div className="podium-meta">
                    <div className="podium-top">
                      <span className="track-title">{entry.track.title}</span>
                      <span className="track-dur">{entry.play_count} plays</span>
                    </div>
                    <div className="podium-bar-track">
                      <div className="podium-bar-fill" style={{ width: `${pct}%` }} />
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </section>
      )}

      {stats && stats.top_artists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Top artists</h2>
          <div className="shelf-grid">
            {stats.top_artists.map((a) => (
              <button
                key={a.artist}
                type="button"
                className="shelf-card"
                onClick={() => onOpenArtist(a.artist, a.artist_id)}
              >
                <CoverArt
                  src={a.thumbnail_url}
                  title={a.artist}
                  className="shelf-art"
                  round
                  artistFallback
                  sizePx={360}
                />
                <div className="shelf-title">{a.artist}</div>
                <div className="shelf-sub">{a.play_count} plays</div>
              </button>
            ))}
          </div>
        </section>
      )}

      {stats && stats.top_tracks.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Most played songs</h2>
          <div className="track-list">
            {stats.top_tracks.map((entry, idx) => (
              <TrackRow
                key={entry.track.id}
                index={idx}
                track={entry.track}
                active={currentSongId === entry.track.id}
                liked={likedIds.has(entry.track.id)}
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(tracksOnly, idx)}
                onToggleLike={() => onToggleLike(entry.track)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenAlbum}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}
    </div>
  );
};

export const DownloadsView: React.FC<{
  downloads: DownloadedTrack[];
  likedIds: Set<string>;
  currentSongId: string | null;
  compact: boolean;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onRemoved: (updated: DownloadedTrack[]) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track, onRemove?: () => void) => void;
}> = ({
  downloads,
  likedIds,
  currentSongId,
  compact,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onRemoved,
  onContextMenu,
}) => {
  const tracks = downloads.map((d) => d.track);
  const totalMb = downloads.reduce((acc, d) => acc + d.size_bytes, 0) / (1024 * 1024);

  return (
    <div className="view-enter">
      <div className="hero-header">
        <div>
          <h1 className="hero-title">Downloads</h1>
          <p className="settings-desc" style={{ marginTop: 4 }}>
            {downloads.length} offline tracks · {totalMb.toFixed(1)} MB stored
          </p>
        </div>
        {tracks.length > 0 && (
          <button type="button" className="pill-btn primary" onClick={() => onPlayList(tracks, 0)}>
            <Play size={14} fill="currentColor" />
            <span>Play all</span>
          </button>
        )}
      </div>

      {downloads.length === 0 ? (
        <div className="empty-state">
          <Disc3 size={22} />
          <p>Downloaded songs play offline even without internet.</p>
        </div>
      ) : (
        <div className="track-list">
          {downloads.map((d, idx) => (
            <TrackRow
              key={d.track.id}
              index={idx}
              track={d.track}
              active={currentSongId === d.track.id}
              liked={likedIds.has(d.track.id)}
              downloaded
              compact={compact}
              showAlbum
              onPlay={() => onPlayList(tracks, idx)}
              onToggleLike={() => onToggleLike(d.track)}
              onOpenArtist={onOpenArtist}
              onOpenAlbum={onOpenAlbum}
              onContextMenu={onContextMenu}
              onRemove={async () => {
                onRemoved(await api.removeDownload(d.track.id));
              }}
            />
          ))}
        </div>
      )}
    </div>
  );
};

export const SearchView: React.FC<{
  query: string;
  bundle: SearchBundle | null;
  searching: boolean;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  currentSongId: string | null;
  compact: boolean;
  onQueryChange: (q: string) => void;
  onSubmit: (q: string) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onDownload: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenBrowse: (title: string, browseId: string) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
}> = ({
  query,
  bundle,
  searching,
  likedIds,
  downloadedIds,
  currentSongId,
  compact,
  onQueryChange,
  onSubmit,
  onPlayList,
  onToggleLike,
  onDownload,
  onOpenArtist,
  onOpenBrowse,
  onContextMenu,
}) => {
  const [filter, setFilter] = useState<"all" | "songs" | "videos" | "albums" | "artists" | "playlists">("all");
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [showSuggestions, setShowSuggestions] = useState(false);

  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) {
      setSuggestions([]);
      return;
    }
    let cancelled = false;
    const t = window.setTimeout(() => {
      api
        .searchSuggestions(q)
        .then((res) => {
          if (!cancelled) setSuggestions(res.slice(0, 7));
        })
        .catch(() => {});
    }, 180);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [query]);

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Search</h1>
        <RubberSegment<"all" | "songs" | "videos" | "albums" | "artists" | "playlists">
          size="sm"
          equalSlots={false}
          aria-label="Search category"
          value={filter}
          onChange={setFilter}
          items={[
            { value: "all", label: "All" },
            { value: "songs", label: "Songs" },
            { value: "videos", label: "Videos" },
            { value: "albums", label: "Albums" },
            { value: "artists", label: "Artists" },
            { value: "playlists", label: "Playlists" },
          ]}
        />
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          setShowSuggestions(false);
          onSubmit(query);
        }}
        className="inline-form search-suggest-anchor"
      >
        <input
          className="field-input"
          value={query}
          onFocus={() => setShowSuggestions(true)}
          onBlur={() => window.setTimeout(() => setShowSuggestions(false), 160)}
          onChange={(e) => {
            onQueryChange(e.target.value);
            setShowSuggestions(true);
          }}
          placeholder="Songs, albums, artists, or playlists"
          autoFocus
        />
        <button type="submit" className="pill-btn primary" disabled={searching}>
          {searching ? "Searching" : "Search"}
        </button>
        {showSuggestions && suggestions.length > 0 && (
          <div className="search-suggest-menu">
            {suggestions.map((sug) => (
              <button
                key={sug}
                type="button"
                className="search-suggest-item"
                onMouseDown={(e) => {
                  e.preventDefault();
                  onQueryChange(sug);
                  setShowSuggestions(false);
                  onSubmit(sug);
                }}
              >
                <Search size={13} />
                <span>{sug}</span>
              </button>
            ))}
          </div>
        )}
      </form>

      {bundle && filter === "all" && (bundle.top_track || bundle.top_item) && (
        <section className="section-block">
          <h2 className="section-heading">Top result</h2>
          {bundle.top_track ? (
            <div className="track-list">
              <TrackRow
                track={bundle.top_track}
                active={currentSongId === bundle.top_track.id}
                liked={likedIds.has(bundle.top_track.id)}
                downloaded={downloadedIds.has(bundle.top_track.id)}
                compact={compact}
                showAlbum
                onPlay={() => onPlayList([bundle.top_track!], 0)}
                onToggleLike={() => onToggleLike(bundle.top_track!)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenBrowse}
                onDownload={() => onDownload(bundle.top_track!)}
                onContextMenu={onContextMenu}
              />
            </div>
          ) : (
            bundle.top_item && (
              <button
                type="button"
                className="latest-release-card"
                onClick={() => {
                  const ti = bundle.top_item!;
                  const isArtist =
                    Boolean(ti.is_artist) ||
                    (!ti.video_id && !ti.playlist_id && Boolean(ti.browse_id?.startsWith("UC")));
                  if (isArtist && ti.browse_id) {
                    onOpenArtist(ti.title, ti.browse_id);
                  } else if (ti.browse_id) {
                    onOpenBrowse(ti.title, ti.browse_id);
                  }
                }}
              >
                <CoverArt
                  src={bundle.top_item.thumbnail_url}
                  title={bundle.top_item.title}
                  fallbackArtist={bundle.top_item.subtitle}
                  className="latest-release-art"
                  round={
                    Boolean(bundle.top_item.is_artist) ||
                    (!bundle.top_item.video_id &&
                      !bundle.top_item.playlist_id &&
                      Boolean(bundle.top_item.browse_id?.startsWith("UC")))
                  }
                  artistFallback={
                    Boolean(bundle.top_item.is_artist) ||
                    (!bundle.top_item.video_id &&
                      !bundle.top_item.playlist_id &&
                      Boolean(bundle.top_item.browse_id?.startsWith("UC")))
                  }
                  sizePx={320}
                />
                <div className="latest-release-meta">
                  <div className="latest-release-title">{bundle.top_item.title}</div>
                  <div className="settings-desc">{bundle.top_item.subtitle}</div>
                </div>
              </button>
            )
          )}
        </section>
      )}

      {bundle && (filter === "all" || filter === "songs") && bundle.songs.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Songs</h2>
          <div className="track-list">
            {bundle.songs.map((t, idx) => (
              <TrackRow
                key={`${t.id}-${idx}`}
                track={t}
                active={currentSongId === t.id}
                liked={likedIds.has(t.id)}
                downloaded={downloadedIds.has(t.id)}
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(bundle.songs, idx)}
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenBrowse}
                onDownload={() => onDownload(t)}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}

      {bundle && (filter === "all" || filter === "videos") && bundle.videos && bundle.videos.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Videos</h2>
          <div className="track-list">
            {(filter === "all" ? bundle.videos.slice(0, 4) : bundle.videos).map((t, idx) => (
              <TrackRow
                key={`vid-${t.id}-${idx}`}
                track={t}
                active={currentSongId === t.id}
                liked={likedIds.has(t.id)}
                downloaded={downloadedIds.has(t.id)}
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(bundle.videos!, idx)}
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenBrowse}
                onDownload={() => onDownload(t)}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}

      {bundle && (filter === "all" || filter === "albums") && bundle.albums.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Albums</h2>
          <div className="shelf-grid">
            {bundle.albums.map((item, i) => (
              <button
                key={`${item.browse_id ?? item.title}-${i}`}
                type="button"
                className="shelf-card"
                onClick={() => item.browse_id && onOpenBrowse(item.title, item.browse_id)}
              >
                <CoverArt
                  src={item.thumbnail_url}
                  fallbackArtist={item.subtitle}
                  title={item.title}
                  sizePx={480}
                />
                <div className="shelf-title">{item.title}</div>
                <div className="shelf-sub">{item.subtitle}</div>
              </button>
            ))}
          </div>
        </section>
      )}

      {bundle && (filter === "all" || filter === "artists") && bundle.artists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Artists</h2>
          <div className="shelf-grid">
            {bundle.artists.map((item, i) => (
              <button
                key={`${item.browse_id ?? item.title}-${i}`}
                type="button"
                className="shelf-card is-artist"
                onClick={() => onOpenArtist(item.title, item.browse_id)}
              >
                <CoverArt
                  src={item.thumbnail_url}
                  title={item.title}
                  round
                  artistFallback
                  sizePx={480}
                />
                <div className="shelf-title">{item.title}</div>
                <div className="shelf-sub">{item.subtitle}</div>
              </button>
            ))}
          </div>
        </section>
      )}

      {bundle && (filter === "all" || filter === "playlists") && bundle.playlists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Playlists</h2>
          <div className="shelf-grid">
            {bundle.playlists.map((item, i) => (
              <button
                key={`${item.browse_id ?? item.title}-${i}`}
                type="button"
                className="shelf-card"
                onClick={() => item.browse_id && onOpenBrowse(item.title, item.browse_id)}
              >
                <CoverArt
                  src={item.thumbnail_url}
                  fallbackArtist={item.subtitle}
                  title={item.title}
                  sizePx={480}
                />
                <div className="shelf-title">{item.title}</div>
                <div className="shelf-sub">{item.subtitle}</div>
              </button>
            ))}
          </div>
        </section>
      )}
    </div>
  );
};
