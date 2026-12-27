import React, { useEffect, useState } from "react";
import { Clock, RefreshCw, Search, X } from "lucide-react";
import { api } from "../../api";
import type { BrowsePage, MoodGenreItem, SearchBundle, ShelfItem, Track } from "../../types";
import { CoverArt } from "../CoverArt";
import { RubberSegment } from "../RubberSegment";
import { ShelfCard } from "../ShelfCard";
import { ShelfSection } from "../ShelfSection";
import { TrackRow } from "../TrackRow";
import { TransportPlayGlyph, WaveformBars } from "../TransportGlyphs";

const RECENT_SEARCHES_KEY = "sonora_recent_searches_v1";

function loadRecentSearches(): string[] {
  try {
    const raw = window.localStorage.getItem(RECENT_SEARCHES_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((x) => typeof x === "string").slice(0, 10) : [];
  } catch {
    return [];
  }
}

function saveRecentSearch(term: string): string[] {
  const clean = term.trim();
  if (!clean) return loadRecentSearches();
  const next = [clean, ...loadRecentSearches().filter((x) => x.toLowerCase() !== clean.toLowerCase())].slice(
    0,
    10
  );
  try {
    window.localStorage.setItem(RECENT_SEARCHES_KEY, JSON.stringify(next));
  } catch {
    // ignore storage quota errors
  }
  return next;
}

export const SearchView: React.FC<{
  query: string;
  bundle: SearchBundle | null;
  searching: boolean;
  explorePage?: BrowsePage | null;
  tasteTracks?: Track[];
  recentTracks?: Track[];
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  currentSongId: string | null;
  playing?: boolean;
  compact: boolean;
  onQueryChange: (q: string) => void;
  onSubmit: (q: string) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onTogglePlay?: () => void;
  onToggleLike: (track: Track) => void;
  onDownload: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenBrowse: (title: string, browseId: string, params?: string | null) => void;
  onOpenTrackAlbum: (track: Track) => void;
  onOpenShelfItem?: (item: ShelfItem) => void;
  onPlayShelfItem?: (item: ShelfItem) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
  onCollectionContextMenu?: (e: React.MouseEvent, item: ShelfItem) => void;
}> = ({
  query,
  bundle,
  searching,
  explorePage = null,
  tasteTracks = [],
  recentTracks = [],
  likedIds,
  downloadedIds,
  currentSongId,
  playing = false,
  compact,
  onQueryChange,
  onSubmit,
  onPlayList,
  onTogglePlay,
  onToggleLike,
  onDownload,
  onOpenArtist,
  onOpenBrowse,
  onOpenTrackAlbum,
  onOpenShelfItem,
  onPlayShelfItem,
  onContextMenu,
  onCollectionContextMenu,
}) => {
  const [filter, setFilter] = useState<"all" | "songs" | "videos" | "albums" | "artists" | "playlists">("all");
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [showSuggestions, setShowSuggestions] = useState(false);
  const [recentQueries, setRecentQueries] = useState<string[]>(() => loadRecentSearches());

  const commitSearch = (q: string) => {
    const clean = q.trim();
    if (!clean) return;
    setRecentQueries(saveRecentSearch(clean));
    setShowSuggestions(false);
    onSubmit(clean);
  };

  const removeRecentQuery = (term: string) => {
    const next = recentQueries.filter((x) => x !== term);
    setRecentQueries(next);
    try {
      window.localStorage.setItem(RECENT_SEARCHES_KEY, JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const clearRecentQueries = () => {
    setRecentQueries([]);
    try {
      window.localStorage.removeItem(RECENT_SEARCHES_KEY);
    } catch {
      // ignore
    }
  };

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
          if (!cancelled) setSuggestions(res.slice(0, 8));
        })
        .catch(() => {});
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [query]);

  const hasResults =
    Boolean(bundle) &&
    Boolean(
      bundle!.songs.length > 0 ||
        (bundle!.videos && bundle!.videos.length > 0) ||
        bundle!.albums.length > 0 ||
        bundle!.artists.length > 0 ||
        bundle!.playlists.length > 0 ||
        bundle!.top_track ||
        bundle!.top_item
    );
  const showDiscoverStage = !searching && (!query.trim() || !hasResults);
  const discoverPicks = (tasteTracks.length > 0 ? tasteTracks : recentTracks).slice(0, 6);
  const moods: MoodGenreItem[] = explorePage?.moods ?? [];

  return (
    <div className="view-enter search-discover-page">
      <div className="search-stage-header">
        <div>
          <div className="home-metal-eyebrow">Catalogue &amp; Discovery</div>
          <h1 className="hero-title">{showDiscoverStage ? "Search & Discover" : "Search"}</h1>
        </div>
        {hasResults && (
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
        )}
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          commitSearch(query);
        }}
        className="search-command-bar search-suggest-anchor"
      >
        <Search size={17} className="search-command-icon" />
        <input
          className="search-command-input"
          spellCheck={false}
          value={query}
          onFocus={() => setShowSuggestions(true)}
          onBlur={() => window.setTimeout(() => setShowSuggestions(false), 160)}
          onChange={(e) => {
            onQueryChange(e.target.value);
            setShowSuggestions(true);
          }}
          placeholder="What do you want to play?"
          autoFocus
        />
        {query.length > 0 && (
          <button
            type="button"
            className="search-command-clear"
            aria-label="Clear search"
            onClick={() => {
              onQueryChange("");
              setSuggestions([]);
            }}
          >
            <X size={14} />
          </button>
        )}
        <button type="submit" className="search-command-submit" disabled={searching || !query.trim()}>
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
                  commitSearch(sug);
                }}
              >
                <Search size={13} />
                <span>{sug}</span>
              </button>
            ))}
          </div>
        )}
      </form>

      {searching && (
        <div className="search-loading-banner">
          <RefreshCw size={15} className="spin" />
          <span>Searching across songs, albums, artists, and playlists...</span>
        </div>
      )}

      {showDiscoverStage && (
        <div className="search-discover-body">
          {recentQueries.length > 0 && (
            <section className="section-block">
              <div className="metal-section-head">
                <h2 className="section-heading">Recent searches</h2>
                <span className="metal-section-rule" />
                <button
                  type="button"
                  className="search-clear-history-btn"
                  onClick={clearRecentQueries}
                >
                  Clear all
                </button>
              </div>
              <div className="recent-search-chips">
                {recentQueries.map((term) => (
                  <div key={term} className="recent-search-pill">
                    <button
                      type="button"
                      className="recent-search-trigger"
                      onClick={() => {
                        onQueryChange(term);
                        commitSearch(term);
                      }}
                    >
                      <Clock size={12} />
                      <span>{term}</span>
                    </button>
                    <button
                      type="button"
                      className="recent-search-remove"
                      aria-label={`Remove ${term}`}
                      onClick={() => removeRecentQuery(term)}
                    >
                      <X size={12} />
                    </button>
                  </div>
                ))}
              </div>
            </section>
          )}

          {discoverPicks.length > 0 && (
            <section className="section-block">
              <div className="metal-section-head">
                <h2 className="section-heading">Jump right in</h2>
                <span className="metal-section-rule" />
              </div>
              <div className="quick-grid">
                {discoverPicks.map((t, idx) => (
                  <TrackRow
                    key={`disc-pick-${t.id}-${idx}`}
                    track={t}
                    active={currentSongId === t.id}
                    liked={likedIds.has(t.id)}
                    downloaded={downloadedIds.has(t.id)}
                    compact={compact}
                    onOpen={() => onOpenTrackAlbum(t)}
                    onPlay={() => onPlayList(discoverPicks, idx)}
                    onToggleLike={() => onToggleLike(t)}
                    onOpenArtist={onOpenArtist}
                    onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                    onDownload={() => onDownload(t)}
                    onContextMenu={onContextMenu}
                  />
                ))}
              </div>
            </section>
          )}

          {moods.length > 0 && (
            <section className="section-block">
              <div className="metal-section-head">
                <h2 className="section-heading">Browse moods &amp; genres</h2>
                <span className="metal-section-rule" />
              </div>
              <div className="discover-genre-grid">
                {moods.slice(0, 20).map((m, mi) => {
                  const stripeHex = m.color_stripe
                    ? `#${(m.color_stripe & 0x00ffffff).toString(16).padStart(6, "0")}`
                    : "#c4c6c6";
                  return (
                    <button
                      key={`${m.label}-${mi}`}
                      type="button"
                      className="discover-genre-tile"
                      style={{ "--genre-accent": stripeHex } as React.CSSProperties}
                      onClick={() => onOpenBrowse(m.label, m.browse_id, m.params)}
                    >
                      <span className="discover-genre-rule" />
                      <span className="discover-genre-label">{m.label}</span>
                    </button>
                  );
                })}
              </div>
            </section>
          )}

          {explorePage?.sections.slice(0, 3).map((sec, si) => (
            <ShelfSection
              key={`disc-sec-${sec.title}-${si}`}
              title={sec.title || "Trending now"}
              layout="carousel"
            >
              {sec.items.map((item, j) => {
                const artistCard =
                  Boolean(item.is_artist) ||
                  Boolean(item.browse_id?.startsWith("UC") && !item.video_id && !item.playlist_id);
                return (
                  <ShelfCard
                    key={`disc-it-${item.title}-${j}`}
                    title={item.title}
                    subtitle={item.subtitle}
                    coverUrl={item.thumbnail_url}
                    videoId={item.video_id}
                    round={artistCard}
                    artistFallback={artistCard}
                    sizePx={480}
                    onOpen={() => {
                      if (onOpenShelfItem) onOpenShelfItem(item);
                      else if (artistCard && item.browse_id) onOpenArtist(item.title, item.browse_id);
                      else if (item.browse_id) onOpenBrowse(item.title, item.browse_id, item.params);
                    }}
                    onPlay={
                      artistCard || !onPlayShelfItem ? undefined : () => onPlayShelfItem(item)
                    }
                    onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
                  />
                );
              })}
            </ShelfSection>
          ))}
        </div>
      )}

      {!showDiscoverStage && bundle && filter === "all" && (bundle.top_track || bundle.top_item || bundle.songs.length > 0) && (
        <div className="search-all-hero-grid">
          {(bundle.top_track || bundle.top_item) && (
            <div className="search-top-spotlight-col">
              <h2 className="section-heading">Top result</h2>
              {bundle.top_track ? (
                <div
                  role="button"
                  tabIndex={0}
                  className="search-top-result-card"
                  onClick={() => onOpenTrackAlbum(bundle.top_track!)}
                  onContextMenu={(e) => {
                    if (onContextMenu) {
                      e.preventDefault();
                      onContextMenu(e, bundle.top_track!);
                    }
                  }}
                >
                  <CoverArt
                    src={bundle.top_track.thumbnail_url}
                    videoId={bundle.top_track.id}
                    fallbackArtist={bundle.top_track.artist}
                    title={bundle.top_track.title}
                    className="search-top-result-art"
                    sizePx={360}
                  />
                  <div className="search-top-result-title">{bundle.top_track.title}</div>
                  <div className="search-top-result-sub">
                    <span className="search-top-result-kind">Song</span>
                    <span>{bundle.top_track.artist}</span>
                  </div>
                  <button
                    type="button"
                    className="search-top-result-play"
                    aria-label={`Play ${bundle.top_track.title}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      if (currentSongId === bundle.top_track!.id && onTogglePlay) {
                        onTogglePlay();
                      } else {
                        onPlayList([bundle.top_track!], 0);
                      }
                    }}
                  >
                    {currentSongId === bundle.top_track.id && playing ? (
                      <WaveformBars playing size="sm" />
                    ) : (
                      <TransportPlayGlyph size={18} />
                    )}
                  </button>
                </div>
              ) : (
                bundle.top_item && (() => {
                  const ti = bundle.top_item!;
                  const isArtist =
                    Boolean(ti.is_artist) ||
                    (!ti.video_id && !ti.playlist_id && Boolean(ti.browse_id?.startsWith("UC")));
                  return (
                    <div
                      role="button"
                      tabIndex={0}
                      className="search-top-result-card"
                      onClick={() => {
                        if (isArtist && ti.browse_id) {
                          onOpenArtist(ti.title, ti.browse_id);
                        } else if (ti.browse_id) {
                          onOpenBrowse(ti.title, ti.browse_id, ti.params);
                        }
                      }}
                    >
                      <CoverArt
                        src={ti.thumbnail_url}
                        title={ti.title}
                        fallbackArtist={ti.subtitle}
                        className={`search-top-result-art${isArtist ? " is-round" : ""}`}
                        round={isArtist}
                        artistFallback={isArtist}
                        sizePx={360}
                      />
                      <div className="search-top-result-title">{ti.title}</div>
                      <div className="search-top-result-sub">
                        <span className="search-top-result-kind">{isArtist ? "Artist" : "Collection"}</span>
                        {ti.subtitle && <span>{ti.subtitle}</span>}
                      </div>
                    </div>
                  );
                })()
              )}
            </div>
          )}

          {bundle.songs.length > 0 && (
            <div className="search-top-songs-col">
              <h2 className="section-heading">Songs</h2>
              <div className="track-list">
                {bundle.songs.slice(0, 4).map((t, idx) => (
                  <TrackRow
                    key={`top-s-${t.id}-${idx}`}
                    track={t}
                    active={currentSongId === t.id}
                    liked={likedIds.has(t.id)}
                    downloaded={downloadedIds.has(t.id)}
                    compact={compact}
                    onOpen={() => onOpenTrackAlbum(bundle.songs[idx])}
                onPlay={() => onPlayList(bundle.songs, idx)}
                    onToggleLike={() => onToggleLike(t)}
                    onOpenArtist={onOpenArtist}
                    onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                    onDownload={() => onDownload(t)}
                    onContextMenu={onContextMenu}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {!showDiscoverStage && bundle && filter === "songs" && bundle.songs.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Songs</h2>
          <div className="track-list">
            {bundle.songs.map((t, idx) => (
              <TrackRow
                key={`${t.id}-${idx}`}
                index={idx}
                track={t}
                active={currentSongId === t.id}
                liked={likedIds.has(t.id)}
                downloaded={downloadedIds.has(t.id)}
                compact={compact}
                showAlbum
                onOpen={() => onOpenTrackAlbum(bundle.songs[idx])}
                onPlay={() => onPlayList(bundle.songs, idx)}
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                onDownload={() => onDownload(t)}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && filter === "all" && bundle.songs.length > 4 && (
        <section className="section-block">
          <h2 className="section-heading">More songs</h2>
          <div className="track-list">
            {bundle.songs.slice(4, 10).map((t, off) => {
              const idx = 4 + off;
              return (
                <TrackRow
                  key={`more-s-${t.id}-${idx}`}
                  index={idx}
                  track={t}
                  active={currentSongId === t.id}
                  liked={likedIds.has(t.id)}
                  downloaded={downloadedIds.has(t.id)}
                  compact={compact}
                  showAlbum
                  onOpen={() => onOpenTrackAlbum(bundle.songs[idx])}
                onPlay={() => onPlayList(bundle.songs, idx)}
                  onToggleLike={() => onToggleLike(t)}
                  onOpenArtist={onOpenArtist}
                  onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                  onDownload={() => onDownload(t)}
                  onContextMenu={onContextMenu}
                />
              );
            })}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "artists") && bundle.artists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Artists</h2>
          <div className="shelf-grid">
            {bundle.artists.map((item, i) => (
              <ShelfCard
                key={`${item.browse_id ?? item.title}-${i}`}
                title={item.title}
                subtitle={item.subtitle || "Artist"}
                coverUrl={item.thumbnail_url}
                round
                artistFallback
                sizePx={480}
                onOpen={() => onOpenArtist(item.title, item.browse_id)}
                onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "albums") && bundle.albums.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Albums</h2>
          <div className="shelf-grid">
            {bundle.albums.map((item, i) => (
              <ShelfCard
                key={`${item.browse_id ?? item.title}-${i}`}
                title={item.title}
                subtitle={item.subtitle}
                coverUrl={item.thumbnail_url}
                fallbackArtist={item.subtitle}
                sizePx={480}
                onOpen={() => item.browse_id && onOpenBrowse(item.title, item.browse_id, item.params)}
                onPlay={onPlayShelfItem ? () => onPlayShelfItem(item) : undefined}
                onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "playlists") && bundle.playlists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Playlists</h2>
          <div className="shelf-grid">
            {bundle.playlists.map((item, i) => (
              <ShelfCard
                key={`${item.browse_id ?? item.title}-${i}`}
                title={item.title}
                subtitle={item.subtitle}
                coverUrl={item.thumbnail_url}
                fallbackArtist={item.subtitle}
                sizePx={480}
                onOpen={() => item.browse_id && onOpenBrowse(item.title, item.browse_id, item.params)}
                onPlay={onPlayShelfItem ? () => onPlayShelfItem(item) : undefined}
                onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "videos") && bundle.videos && bundle.videos.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Music videos</h2>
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
                onOpen={() => onOpenTrackAlbum(bundle.videos![idx])}
                onPlay={() => onPlayList(bundle.videos!, idx)}
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                onDownload={() => onDownload(t)}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}
    </div>
  );
};
