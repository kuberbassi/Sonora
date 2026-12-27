import React from "react";
import {
  CheckSquare,
  Copy,
  Download,
  Lock,
  MoreHorizontal,
  Pencil,
  Pin,
  PinOff,
  RefreshCw,
  Search,
  Shuffle,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../../api";
import { formatRuntimeSummary, type PlaybackContextRef } from "../../utils/appHelpers";
import { CoverArt, upgradeThumbUrl } from "../CoverArt";
import { EditorialMixArtwork } from "../ShelfCard";
import { TrackRow } from "../TrackRow";
import { TransportPauseGlyph, TransportPlayGlyph } from "../TransportGlyphs";
import { WarmTooltip } from "../WarmTooltip";
import type { GeneratedMix, PlaylistSummary, SpotifySyncLink, Track } from "../../types";

export type ActivePlaylistState = {
  summary: PlaylistSummary;
  tracks: Track[];
};

type PlaylistViewProps = {
  activePlaylist: ActivePlaylistState;
  dailyMixes: GeneratedMix[];
  spotifySyncByLocalId: Map<string, SpotifySyncLink>;
  spotifySyncTarget: string | null;
  effectiveContextId: string | null;
  effectivePlaying: boolean;
  effectiveShuffled: boolean;
  currentSongId: string | null;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  downloadingIds: Set<string>;
  compactRows: boolean;
  playlistMenuOpen: boolean;
  playlistEditOpen: boolean;
  playlistSelectMode: boolean;
  playlistSelectedPos: number[];
  playlistRemoving: boolean;
  playlistRemovalRef: React.MutableRefObject<boolean>;
  playlistSearchDraft: string;
  playlistSortBy: "custom" | "title" | "artist" | "album" | "duration";
  playlistSortDesc: boolean;
  ignoredUnmatchedByPlaylist: Record<string, string[]>;
  onOpenEdit: () => void;
  onSetArtworkLightbox: (box: {
    url: string;
    title: string;
    subtitle?: string;
    mix?: { covers: string[]; paletteIndex: number };
  }) => void;
  onTogglePlay: () => void;
  onPlayList: (tracks: Track[], index: number, opts?: { context?: PlaybackContextRef }) => void;
  onPlayShuffled: (tracks: Track[], context: PlaybackContextRef) => void;
  onDownload: (track: Track) => Promise<void> | void;
  onBeginSpotifySync: (target: string) => boolean;
  onEndSpotifySync: () => void;
  onSetSpotifySyncs: React.Dispatch<React.SetStateAction<SpotifySyncLink[]>>;
  onSetPlaylists: (pls: PlaylistSummary[]) => void;
  onSetActivePlaylist: React.Dispatch<React.SetStateAction<ActivePlaylistState | null>>;
  onSetPlaylistMenuOpen: React.Dispatch<React.SetStateAction<boolean>>;
  onSetPlaylistSelectMode: React.Dispatch<React.SetStateAction<boolean>>;
  onSetPlaylistSelectedPos: React.Dispatch<React.SetStateAction<number[]>>;
  onSetPlaylistRemoving: (removing: boolean) => void;
  onSetPlaylistSearchDraft: (draft: string) => void;
  onSetPlaylistSortBy: (sort: "custom" | "title" | "artist" | "album" | "duration") => void;
  onSetPlaylistSortDesc: React.Dispatch<React.SetStateAction<boolean>>;
  onSetIgnoredUnmatchedByPlaylist: React.Dispatch<React.SetStateAction<Record<string, string[]>>>;
  onNavigateLibrary: () => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, browseId?: string | null) => void;
  onOpenAlbum: (title: string, browseId: string) => void;
  onOpenTrackMenu: (e: React.MouseEvent, track: Track) => void;
  onNotify: (msg: string) => void;
};

export const PlaylistView: React.FC<PlaylistViewProps> = ({
  activePlaylist,
  dailyMixes,
  spotifySyncByLocalId,
  spotifySyncTarget,
  effectiveContextId,
  effectivePlaying,
  effectiveShuffled,
  currentSongId,
  likedIds,
  downloadedIds,
  downloadingIds,
  compactRows,
  playlistMenuOpen,
  playlistEditOpen,
  playlistSelectMode,
  playlistSelectedPos,
  playlistRemoving,
  playlistRemovalRef,
  playlistSearchDraft,
  playlistSortBy,
  playlistSortDesc,
  ignoredUnmatchedByPlaylist,
  onOpenEdit,
  onSetArtworkLightbox,
  onTogglePlay,
  onPlayList,
  onPlayShuffled,
  onDownload,
  onBeginSpotifySync,
  onEndSpotifySync,
  onSetSpotifySyncs,
  onSetPlaylists,
  onSetActivePlaylist,
  onSetPlaylistMenuOpen,
  onSetPlaylistSelectMode,
  onSetPlaylistSelectedPos,
  onSetPlaylistRemoving,
  onSetPlaylistSearchDraft,
  onSetPlaylistSortBy,
  onSetPlaylistSortDesc,
  onSetIgnoredUnmatchedByPlaylist,
  onNavigateLibrary,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onOpenTrackMenu,
  onNotify,
}) => {
  const heroArt =
    activePlaylist.summary.cover_url ?? activePlaylist.tracks[0]?.thumbnail_url;
  const isSonoraMix =
    activePlaylist.summary.source === "sonora-mix" &&
    !activePlaylist.summary.id.startsWith("smart:");
  const editable = activePlaylist.summary.is_editable !== false;
  const sortArrow = playlistSortDesc ? " \u2193" : " \u2191";
  const toggleSort = (col: "custom" | "title" | "artist" | "album" | "duration") => {
    if (playlistSortBy === col) onSetPlaylistSortDesc((d) => !d);
    else {
      onSetPlaylistSortBy(col);
      onSetPlaylistSortDesc(false);
    }
  };

  return (
    <div className="view-enter">
      <div className="detail-banner">
        <div className="detail-banner-backdrop">
          {upgradeThumbUrl(heroArt, 720) && (
            <img
              className="detail-banner-blur"
              src={upgradeThumbUrl(heroArt, 720)!}
              alt=""
              aria-hidden="true"
            />
          )}
          <div className="detail-banner-scrim" />
        </div>
        <div className="detail-hero">
          <button
            type="button"
            className="detail-cover-btn"
            title={editable ? "Edit playlist cover" : "View full artwork"}
            onClick={() => {
              if (editable) {
                onOpenEdit();
                return;
              }
              if (isSonoraMix) {
                onSetArtworkLightbox({
                  url: activePlaylist.summary.cover_url ?? "",
                  title: activePlaylist.summary.name,
                  subtitle: activePlaylist.summary.description ?? undefined,
                  mix: {
                    covers: activePlaylist.summary.collage_urls ?? [],
                    paletteIndex: Math.max(
                      0,
                      dailyMixes.findIndex((mix) => mix.id === activePlaylist.summary.id)
                    ),
                  },
                });
                return;
              }
              if (heroArt) {
                onSetArtworkLightbox({
                  url: upgradeThumbUrl(heroArt, 1200) || heroArt,
                  title: activePlaylist.summary.name,
                  subtitle: `${activePlaylist.tracks.length} songs`,
                });
              }
            }}
          >
            {isSonoraMix ? (
              <EditorialMixArtwork
                title={activePlaylist.summary.name}
                coverUrl={activePlaylist.summary.cover_url}
                collageUrls={Array.from(
                  new Set(
                    activePlaylist.tracks
                      .map((t) => t.thumbnail_url)
                      .filter((v): v is string => Boolean(v))
                  )
                ).slice(0, 4)}
                paletteIndex={Math.max(
                  0,
                  dailyMixes.findIndex((mix) => mix.id === activePlaylist.summary.id)
                )}
                className="detail-cover"
              />
            ) : (
              <CoverArt
                src={heroArt}
                collageUrls={activePlaylist.summary.collage_urls}
                title={activePlaylist.summary.name}
                className="detail-cover"
                sizePx={640}
              />
            )}
            {editable && (
              <span className="playlist-art-hover">
                <Pencil size={22} />
                Change cover
              </span>
            )}
          </button>
          <div className="detail-meta">
            <span className="detail-kind">
              {[
                activePlaylist.summary.source === "spotify"
                  ? "Spotify Playlist"
                  : activePlaylist.summary.id.startsWith("smart:")
                  ? "Smart playlist"
                  : activePlaylist.summary.source === "sonora-mix"
                  ? "Sonora Mix"
                  : "Playlist",
                activePlaylist.summary.folder_name,
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
            <h1 className="hero-title">{activePlaylist.summary.name}</h1>
            <p className="settings-desc">
              {[
                activePlaylist.summary.owner_name ? `By ${activePlaylist.summary.owner_name}` : null,
                (() => {
                  const link = spotifySyncByLocalId.get(activePlaylist.summary.id);
                  return link?.source_count && link.source_count > activePlaylist.tracks.length
                    ? `${activePlaylist.tracks.length} of ${link.source_count} songs matched`
                    : `${activePlaylist.tracks.length} songs`;
                })(),
                formatRuntimeSummary(activePlaylist.tracks),
              ]
                .filter(Boolean)
                .join(" · ")}
            </p>
            <div className="detail-actions">
              {activePlaylist.tracks.length > 0 && (() => {
                const plCtxId = `${activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist"}:${activePlaylist.summary.id}`;
                const isPlActive = effectiveContextId === plCtxId;
                const isPlPlaying = isPlActive && effectivePlaying;
                const plCtx: PlaybackContextRef = {
                  id: plCtxId,
                  kind: activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist",
                  title: activePlaylist.summary.name,
                  subtitle: `${activePlaylist.tracks.length} songs`,
                  cover: heroArt ?? null,
                  playlistId: activePlaylist.summary.id,
                  trackIds: activePlaylist.tracks.map((t) => t.id),
                };
                return (
                  <>
                    <button
                      type="button"
                      className="hero-play-orb"
                      aria-label={isPlPlaying ? "Pause playlist" : "Play playlist"}
                      onClick={() => {
                        if (isPlActive) onTogglePlay();
                        else onPlayList(activePlaylist.tracks, 0, { context: plCtx });
                      }}
                    >
                      {isPlPlaying ? (
                        <TransportPauseGlyph size={21} />
                      ) : (
                        <TransportPlayGlyph size={21} />
                      )}
                    </button>
                    <WarmTooltip label="Shuffle play">
                      <button
                        type="button"
                        className={`hero-action-orb${effectiveShuffled && isPlActive ? " is-active" : ""}`}
                        aria-label="Shuffle play"
                        onClick={() => onPlayShuffled(activePlaylist.tracks, plCtx)}
                      >
                        <Shuffle size={16} />
                      </button>
                    </WarmTooltip>
                    <WarmTooltip label="Download all offline">
                      <button
                        type="button"
                        className="hero-action-orb"
                        aria-label="Download all offline"
                        onClick={async () => {
                          const pending = activePlaylist.tracks.filter(
                            (t) => !downloadedIds.has(t.id)
                          );
                          onNotify(
                            pending.length === 0
                              ? "All songs already downloaded"
                              : `Downloading ${pending.length} songs offline`
                          );
                          for (const t of pending) {
                            await onDownload(t);
                          }
                        }}
                      >
                        <Download size={16} />
                      </button>
                    </WarmTooltip>
                  </>
                );
              })()}
              {(() => {
                const linkedSp = spotifySyncByLocalId.get(activePlaylist.summary.id);
                if (!linkedSp) return null;
                return (
                  <WarmTooltip label="Sync playlist">
                    <button
                      type="button"
                      className="pill-btn collection-sync-btn"
                      aria-label="Sync playlist"
                      disabled={spotifySyncTarget !== null}
                      onClick={async () => {
                        if (!onBeginSpotifySync(linkedSp.id)) return;
                        onNotify(`Refreshing ${linkedSp.title}`);
                        try {
                          const res = await api.syncSpotifyPlaylist(linkedSp.source_url, true);
                          onSetSpotifySyncs((prev) => [
                            ...prev.filter((x) => x.id !== res.link.id),
                            res.link,
                          ]);
                          const updated = await api.bootstrap();
                          onSetPlaylists(updated.playlists);
                          onSetActivePlaylist((previous) => {
                            if (!previous || previous.summary.id !== res.link.local_playlist_id) {
                              return previous;
                            }
                            const summary = updated.playlists.find(
                              (playlist) => playlist.id === res.link.local_playlist_id
                            );
                            return { summary: summary ?? previous.summary, tracks: res.matched_tracks };
                          });
                          onNotify(
                            `Synced ${res.matched_tracks.length} of ${res.source_count} Spotify tracks${res.unmatched_count ? ` (${res.unmatched_count} unmatched)` : ""}`
                          );
                        } catch (err) {
                          onNotify(String(err));
                        } finally {
                          onEndSpotifySync();
                        }
                      }}
                    >
                      <RefreshCw
                        size={16}
                        className={spotifySyncTarget === linkedSp.id ? "spin" : undefined}
                      />{" "}
                      <span>Sync</span>
                    </button>
                  </WarmTooltip>
                );
              })()}
              {activePlaylist.summary.source !== "sonora-mix" && (
                <div className="playlist-more-anchor">
                  <WarmTooltip label="More options">
                    <button
                      type="button"
                      className={`hero-action-orb${playlistMenuOpen ? " is-active" : ""}`}
                      aria-label="Playlist options"
                      aria-expanded={playlistMenuOpen}
                      onClick={() => onSetPlaylistMenuOpen((o) => !o)}
                    >
                      <MoreHorizontal size={17} />
                    </button>
                  </WarmTooltip>
                  {playlistMenuOpen && (
                    <>
                      <div
                        className="popover-backdrop"
                        onClick={() => onSetPlaylistMenuOpen(false)}
                      />
                      <div className="playlist-more-menu">
                        <button
                          type="button"
                          className="ctx-item"
                          onClick={async () => {
                            onSetPlaylistMenuOpen(false);
                            const nextPinned = !activePlaylist.summary.pinned;
                            const updated = await api.setPlaylistPinned(
                              activePlaylist.summary.id,
                              nextPinned
                            );
                            onSetPlaylists(updated);
                            onSetActivePlaylist({
                              ...activePlaylist,
                              summary: { ...activePlaylist.summary, pinned: nextPinned },
                            });
                            onNotify(nextPinned ? "Pinned playlist" : "Unpinned playlist");
                          }}
                        >
                          {activePlaylist.summary.pinned ? (
                            <PinOff size={14} />
                          ) : (
                            <Pin size={14} />
                          )}
                          <span>
                            {activePlaylist.summary.pinned ? "Unpin playlist" : "Pin to top"}
                          </span>
                        </button>
                        <button
                          type="button"
                          className="ctx-item"
                          onClick={() => {
                            onSetPlaylistMenuOpen(false);
                            onOpenEdit();
                          }}
                        >
                          <Pencil size={14} />
                          <span>Edit details</span>
                        </button>
                        <button
                          type="button"
                          className="ctx-item"
                          onClick={async () => {
                            onSetPlaylistMenuOpen(false);
                            const updated = await api.duplicatePlaylist(activePlaylist.summary.id);
                            onSetPlaylists(updated);
                            onNotify("Duplicated playlist");
                          }}
                        >
                          <Copy size={14} />
                          <span>Duplicate playlist</span>
                        </button>
                        {editable && (
                          <button
                            type="button"
                            className="ctx-item"
                            onClick={() => {
                              onSetPlaylistMenuOpen(false);
                              onSetPlaylistSelectMode((m) => {
                                if (m) onSetPlaylistSelectedPos([]);
                                return !m;
                              });
                            }}
                          >
                            <CheckSquare size={14} />
                            <span>
                              {playlistSelectMode
                                ? "Exit track selection"
                                : "Select multiple tracks"}
                            </span>
                          </button>
                        )}
                        {editable ? (
                          <>
                            <div className="ctx-sep" />
                            <button
                              type="button"
                              className="ctx-item danger"
                              onClick={async () => {
                                onSetPlaylistMenuOpen(false);
                                onSetPlaylists(await api.deletePlaylist(activePlaylist.summary.id));
                                onNavigateLibrary();
                                onNotify("Deleted playlist");
                              }}
                            >
                              <Trash2 size={14} />
                              <span>Delete playlist</span>
                            </button>
                          </>
                        ) : (
                          <div className="ctx-item" style={{ opacity: 0.6 }}>
                            <Lock size={13} />
                            <span>Read-only playlist</span>
                          </div>
                        )}
                      </div>
                    </>
                  )}
                </div>
              )}
            </div>
            {activePlaylist.summary.description && !playlistEditOpen && (
              <p className="settings-desc" style={{ marginTop: 8, maxWidth: 640 }}>
                {activePlaylist.summary.description}
              </p>
            )}
            {playlistSelectMode && editable && (
              <div className="playlist-select-bar">
                <span className="quality-pill">{playlistSelectedPos.length} selected</span>
                <button
                  type="button"
                  className="pill-btn"
                  disabled={playlistRemoving || activePlaylist.tracks.length === 0}
                  onClick={() =>
                    onSetPlaylistSelectedPos(
                      playlistSelectedPos.length === activePlaylist.tracks.length
                        ? []
                        : activePlaylist.tracks.map((_, index) => index)
                    )
                  }
                >
                  {playlistSelectedPos.length === activePlaylist.tracks.length
                    ? "Clear selection"
                    : "Select all"}
                </button>
                {playlistSelectedPos.length > 0 && (
                  <button
                    type="button"
                    className="pill-btn"
                    disabled={playlistRemoving}
                    onClick={async () => {
                      if (playlistRemovalRef.current) return;
                      playlistRemovalRef.current = true;
                      onSetPlaylistRemoving(true);
                      const id = activePlaylist.summary.id;
                      try {
                        const [, nextTracks] = await api.removeTracksFromPlaylist(
                          id,
                          playlistSelectedPos
                        );
                        onSetActivePlaylist((previous) =>
                          previous?.summary.id === id ? { ...previous, tracks: nextTracks } : previous
                        );
                        onSetPlaylists(await api.bootstrap().then((b) => b.playlists));
                        onSetPlaylistSelectedPos([]);
                        onSetPlaylistSelectMode(false);
                        onNotify("Removed selected tracks");
                      } catch (error) {
                        onNotify(String(error));
                      } finally {
                        playlistRemovalRef.current = false;
                        onSetPlaylistRemoving(false);
                      }
                    }}
                  >
                    Remove selected
                  </button>
                )}
                <button
                  type="button"
                  className="pill-btn"
                  disabled={playlistRemoving}
                  onClick={() => {
                    onSetPlaylistSelectedPos([]);
                    onSetPlaylistSelectMode(false);
                  }}
                >
                  Done
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {(() => {
        const link = spotifySyncByLocalId.get(activePlaylist.summary.id);
        if (!link) return null;
        const ignoreKey = `sonora:ignored-unmatched:${activePlaylist.summary.id}`;
        const ignoredSet = new Set<string>(
          ignoredUnmatchedByPlaylist[activePlaylist.summary.id] ??
            (() => {
              try {
                const raw = localStorage.getItem(ignoreKey);
                return raw ? (JSON.parse(raw) as string[]) : [];
              } catch {
                return [];
              }
            })()
        );
        const visibleUnmatched = (link.unmatched_tracks ?? []).filter(
          (name) => !ignoredSet.has(name)
        );
        const rawMissing = Math.max(0, (link.source_count ?? 0) - activePlaylist.tracks.length);
        const displayCount =
          visibleUnmatched.length > 0
            ? visibleUnmatched.length
            : ignoredSet.size > 0
            ? 0
            : rawMissing;
        if (displayCount <= 0) return null;
        return (
          <details className="spotify-match-details">
            <summary>
              {displayCount} {displayCount === 1 ? "track needs" : "tracks need"} a catalogue match
            </summary>
            {visibleUnmatched.length > 0 && (
              <ul>
                {visibleUnmatched.map((name, idx) => (
                  <li key={`${name}-${idx}`} className="spotify-unmatched-row">
                    <span>{name}</span>
                    <button
                      type="button"
                      className="spotify-unmatched-ignore"
                      onClick={() => {
                        const next = [...ignoredSet, name];
                        try {
                          localStorage.setItem(ignoreKey, JSON.stringify(next));
                        } catch {}
                        onSetIgnoredUnmatchedByPlaylist((prev) => ({
                          ...prev,
                          [activePlaylist.summary.id]: next,
                        }));
                        onNotify(`Ignored "${name}"`);
                      }}
                    >
                      Ignore
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <p className="settings-desc">
              Sync retries missing matches while preserving the existing playlist.
            </p>
          </details>
        );
      })()}

      {activePlaylist.tracks.length > 0 && (
        <div className="playlist-inline-search">
          <Search size={14} />
          <input
            type="text"
            placeholder="Find in playlist"
            aria-label="Find in playlist"
            value={playlistSearchDraft}
            onChange={(e) => onSetPlaylistSearchDraft(e.target.value)}
          />
          {playlistSearchDraft && (
            <button
              type="button"
              aria-label="Clear playlist search"
              onClick={() => onSetPlaylistSearchDraft("")}
            >
              <X size={13} />
            </button>
          )}
        </div>
      )}

      {activePlaylist.tracks.length > 0 && (
        <div
          className={`track-table-head is-sortable${compactRows ? " compact" : ""}${editable ? " editable" : ""}`}
        >
          <button
            type="button"
            className={`track-table-head-num track-table-sort-btn${playlistSortBy === "custom" ? " is-active" : ""}`}
            title="Playlist order (click to toggle ascending or descending)"
            onClick={() => toggleSort("custom")}
          >
            #{playlistSortBy === "custom" ? sortArrow : ""}
          </button>
          <span className="track-table-head-spacer" />
          <div className="track-table-head-title track-table-title-group">
            <button
              type="button"
              className={`track-table-sort-btn${playlistSortBy === "title" ? " is-active" : ""}`}
              onClick={() => toggleSort("title")}
            >
              Title{playlistSortBy === "title" ? sortArrow : ""}
            </button>
            <span className="track-table-sort-sep">/</span>
            <button
              type="button"
              className={`track-table-sort-btn${playlistSortBy === "artist" ? " is-active" : ""}`}
              onClick={() => toggleSort("artist")}
            >
              Artist{playlistSortBy === "artist" ? sortArrow : ""}
            </button>
          </div>
          <button
            type="button"
            className={`track-table-head-album track-table-sort-btn${playlistSortBy === "album" ? " is-active" : ""}`}
            onClick={() => toggleSort("album")}
          >
            Album{playlistSortBy === "album" ? sortArrow : ""}
          </button>
          <span className="track-table-head-actions" />
          <button
            type="button"
            className={`track-table-head-dur track-table-sort-btn${playlistSortBy === "duration" ? " is-active" : ""}`}
            onClick={() => toggleSort("duration")}
          >
            Time{playlistSortBy === "duration" ? sortArrow : ""}
          </button>
        </div>
      )}

      <div className="track-list">
        {(() => {
          const q = playlistSearchDraft.trim().toLowerCase();
          const indexed = activePlaylist.tracks
            .map((t, origIdx) => ({ t, origIdx }))
            .filter(({ t }) => {
              if (!q) return true;
              return (
                t.title.toLowerCase().includes(q) ||
                t.artist.toLowerCase().includes(q) ||
                (t.album_name ?? "").toLowerCase().includes(q)
              );
            });
          if (playlistSortBy === "custom") {
            if (playlistSortDesc) indexed.reverse();
          } else {
            const dir = playlistSortDesc ? -1 : 1;
            indexed.sort((a, b) => {
              if (playlistSortBy === "title") return a.t.title.localeCompare(b.t.title) * dir;
              if (playlistSortBy === "artist") return a.t.artist.localeCompare(b.t.artist) * dir;
              if (playlistSortBy === "album") {
                return (a.t.album_name ?? "").localeCompare(b.t.album_name ?? "") * dir;
              }
              return ((a.t.duration_ms ?? 0) - (b.t.duration_ms ?? 0)) * dir;
            });
          }
          const plCtx: PlaybackContextRef = {
            id: `${activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist"}:${activePlaylist.summary.id}`,
            kind: activePlaylist.summary.source === "sonora-mix" ? "mix" : "playlist",
            title: activePlaylist.summary.name,
            subtitle: `${activePlaylist.tracks.length} songs`,
            cover: heroArt ?? null,
            playlistId: activePlaylist.summary.id,
            trackIds: activePlaylist.tracks.map((tr) => tr.id),
          };
          return indexed.map(({ t, origIdx: idx }, displayIdx) => {
            const isSelected = playlistSelectMode && playlistSelectedPos.includes(idx);
            return (
              <TrackRow
                key={`${t.id}-${idx}`}
                index={displayIdx}
                track={t}
                active={currentSongId === t.id}
                selected={isSelected}
                liked={likedIds.has(t.id)}
                downloaded={downloadedIds.has(t.id)}
                downloading={downloadingIds.has(t.id)}
                compact={compactRows}
                showAlbum
                onSelect={
                  editable && playlistSelectMode
                    ? () =>
                        onSetPlaylistSelectedPos((prev) =>
                          prev.includes(idx)
                            ? prev.filter((x) => x !== idx)
                            : [...prev, idx].sort((a, b) => a - b)
                        )
                    : undefined
                }
                onPlay={() =>
                  onPlayList(
                    indexed.map((item) => item.t),
                    displayIdx,
                    { context: plCtx }
                  )
                }
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenAlbum}
                onDownload={() => void onDownload(t)}
                onContextMenu={onOpenTrackMenu}
                onRemove={
                  editable
                    ? async () => {
                        if (playlistRemovalRef.current) return;
                        playlistRemovalRef.current = true;
                        onSetPlaylistRemoving(true);
                        const id = activePlaylist.summary.id;
                        try {
                          const nextTracks = await api.removePlaylistTrack(id, idx);
                          onSetActivePlaylist((previous) =>
                            previous?.summary.id === id ? { ...previous, tracks: nextTracks } : previous
                          );
                          onSetPlaylists(await api.bootstrap().then((b) => b.playlists));
                          onSetPlaylistSelectedPos([]);
                        } catch (error) {
                          onNotify(String(error));
                        } finally {
                          playlistRemovalRef.current = false;
                          onSetPlaylistRemoving(false);
                        }
                      }
                    : undefined
                }
              />
            );
          });
        })()}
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
  );
};
