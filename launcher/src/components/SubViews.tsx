import React, { useState } from "react";
import { Disc3, Play, Radio as RadioIcon, Search } from "lucide-react";
import { api } from "../api";
import type {
  DownloadedTrack,
  RadioStation,
  ReplayStats,
  SearchBundle,
  Track,
} from "../types";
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
  onChangeDays: (d: number) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
}> = ({
  stats,
  days,
  likedIds,
  currentSongId,
  onChangeDays,
  onPlayList,
  onToggleLike,
  onOpenArtist,
}) => {
  const totalMinutes = stats ? Math.round(stats.total_heard_ms / 60_000) : 0;
  const tracksOnly = stats?.top_tracks.map((x) => x.track) ?? [];

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Replay</h1>
        <div className="seg-group">
          {[
            [7, "7 days"],
            [30, "30 days"],
            [365, "Year"],
            [0, "All time"],
          ].map(([d, label]) => (
            <button
              key={label}
              type="button"
              className={`seg-btn${days === d ? " active" : ""}`}
              onClick={() => onChangeDays(d as number)}
            >
              {label}
            </button>
          ))}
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
                {a.thumbnail_url ? (
                  <img className="shelf-art round" src={a.thumbnail_url} alt="" loading="lazy" />
                ) : (
                  <div className="shelf-art round" />
                )}
                <div className="shelf-title">{a.artist}</div>
                <div className="shelf-sub">{a.play_count} plays</div>
              </button>
            ))}
          </div>
        </section>
      )}

      {stats && stats.top_tracks.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Most played tracks</h2>
          <div className="track-list">
            {stats.top_tracks.map((entry, idx) => (
              <TrackRow
                key={entry.track.id}
                index={idx}
                track={entry.track}
                active={currentSongId === entry.track.id}
                liked={likedIds.has(entry.track.id)}
                onPlay={() => onPlayList(tracksOnly, idx)}
                onToggleLike={() => onToggleLike(entry.track)}
                onOpenArtist={onOpenArtist}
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
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onRemoved: (updated: DownloadedTrack[]) => void;
}> = ({
  downloads,
  likedIds,
  currentSongId,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onRemoved,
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
              onPlay={() => onPlayList(tracks, idx)}
              onToggleLike={() => onToggleLike(d.track)}
              onOpenArtist={onOpenArtist}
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
  onQueryChange: (q: string) => void;
  onSubmit: (q: string) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onDownload: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenBrowse: (title: string, browseId: string) => void;
}> = ({
  query,
  bundle,
  searching,
  likedIds,
  downloadedIds,
  currentSongId,
  onQueryChange,
  onSubmit,
  onPlayList,
  onToggleLike,
  onDownload,
  onOpenArtist,
  onOpenBrowse,
}) => {
  const [filter, setFilter] = useState<"all" | "songs" | "albums" | "artists" | "playlists">("all");

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Search</h1>
        <div className="seg-group">
          {(["all", "songs", "albums", "artists", "playlists"] as const).map((k) => (
            <button
              key={k}
              type="button"
              className={`seg-btn${filter === k ? " active" : ""}`}
              onClick={() => setFilter(k)}
            >
              {k[0].toUpperCase() + k.slice(1)}
            </button>
          ))}
        </div>
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          onSubmit(query);
        }}
        className="inline-form"
      >
        <input
          className="field-input"
          value={query}
          onChange={(e) => onQueryChange(e.target.value)}
          placeholder="Songs, albums, artists, or playlists"
          autoFocus
        />
        <button type="submit" className="pill-btn primary" disabled={searching}>
          {searching ? "Searching" : "Search"}
        </button>
      </form>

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
                onPlay={() => onPlayList(bundle.songs, idx)}
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onDownload={() => onDownload(t)}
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
      )}

      {bundle && (filter === "all" || filter === "artists") && bundle.artists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Artists</h2>
          <div className="shelf-grid">
            {bundle.artists.map((item, i) => (
              <button
                key={`${item.browse_id ?? item.title}-${i}`}
                type="button"
                className="shelf-card"
                onClick={() => onOpenArtist(item.title, item.browse_id)}
              >
                {item.thumbnail_url ? (
                  <img className="shelf-art round" src={item.thumbnail_url} alt="" loading="lazy" />
                ) : (
                  <div className="shelf-art round" />
                )}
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
      )}
    </div>
  );
};
