import React, { useId, useSyncExternalStore, useEffect, useRef, useState } from "react";
import { CheckSquare, Square, Trash2 } from "lucide-react";
import { api } from "../api";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration } from "../audio/AudioEngine";
import type { Track } from "../types";
import { CoverArt } from "./CoverArt";
import { PulseHeart } from "./PulseHeart";
import { TransportPauseGlyph, TransportPlayGlyph, WaveformBars } from "./TransportGlyphs";
import { WarmTooltip } from "./WarmTooltip";

const albumLookups = new Map<string, Promise<Track | null>>();
const albumQueues = Array.from({length:3}, () => Promise.resolve());
let albumQueueIndex = 0;
function lookupAlbum(track: Track) {
  const cached = albumLookups.get(track.id);
  if (cached) return cached;
  const index = albumQueueIndex++ % albumQueues.length;
  const next = albumQueues[index].then(() => api.resolveTrackAlbum(track)).catch(() => null);
  albumLookups.set(track.id, next);
  albumQueues[index] = next.then((resolved) => { if (!resolved?.album_id) albumLookups.delete(track.id); });
  if (albumLookups.size > 800) albumLookups.delete(albumLookups.keys().next().value!);
  return next;
}

let globalSelectedRowId: string | null = null;
const selectionListeners = new Set<() => void>();

export function clearGlobalTrackSelection() {
  if (globalSelectedRowId === null) return;
  globalSelectedRowId = null;
  selectionListeners.forEach((fn) => fn());
}

function setGlobalSelectedRow(id: string | null) {
  if (globalSelectedRowId === id) return;
  globalSelectedRowId = id;
  selectionListeners.forEach((fn) => fn());
}

function subscribeSelection(cb: () => void) {
  selectionListeners.add(cb);
  return () => selectionListeners.delete(cb);
}

let playbackMirror: {
  songId: string | null;
  playing: boolean;
  togglePlay: (() => void) | null;
} = {
  songId: null,
  playing: false,
  togglePlay: null,
};
const playbackListeners = new Set<() => void>();

export function setTrackRowPlaybackMirror(
  songId: string | null,
  playing: boolean,
  togglePlay: () => void
) {
  const changed =
    playbackMirror.songId !== songId ||
    playbackMirror.playing !== playing ||
    playbackMirror.togglePlay !== togglePlay;
  playbackMirror = { songId, playing, togglePlay };
  if (changed) {
    playbackListeners.forEach((fn) => fn());
  }
}

function subscribePlayback(cb: () => void) {
  playbackListeners.add(cb);
  return () => playbackListeners.delete(cb);
}

function getPlaybackSnapshot() {
  return playbackMirror;
}

interface TrackRowProps {
  index?: number;
  track: Track;
  active?: boolean;
  isPlaying?: boolean;
  selected?: boolean;
  liked?: boolean;
  downloaded?: boolean;
  downloading?: boolean;
  compact?: boolean;
  showAlbum?: boolean;
  playCount?: string | null;
  onSelect?: () => void;
  onOpen?: () => void;
  onPlay: () => void;
  onTogglePlay?: () => void;
  onToggleLike?: () => void;
  onOpenArtist?: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onDownload?: () => void;
  onAddToPlaylist?: () => void;
  onRemove?: () => void;
  onContextMenu?: (e: React.MouseEvent, track: Track, onRemove?: () => void) => void;
}

export const TrackRow: React.FC<TrackRowProps> = ({
  index,
  track,
  active,
  isPlaying: isPlayingProp,
  selected,
  liked,
  compact,
  showAlbum,
  playCount,
  onSelect,
  onOpen,
  onPlay,
  onTogglePlay,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onRemove,
  onContextMenu,
}) => {
  const rowUid = useId();
  const rowRef = useRef<HTMLDivElement>(null);
  const pendingOpen = useRef<ReturnType<typeof setTimeout> | null>(null);
  const cancelPendingOpen = () => {
    if (pendingOpen.current !== null) clearTimeout(pendingOpen.current);
    pendingOpen.current = null;
  };
  useEffect(() => cancelPendingOpen, [track.id]);
  const [resolvedAlbum, setResolvedAlbum] = useState<Track | null>(null);
  useEffect(() => {
    setResolvedAlbum(null);
    if (!showAlbum || (track.album_name && track.album_id) || !/^[A-Za-z0-9_-]{11}$/.test(track.id) || !rowRef.current) return;
    let canceled = false;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect();
      lookupAlbum(track).then((resolved) => { if (!canceled) setResolvedAlbum(resolved); });
    });
    observer.observe(rowRef.current);
    return () => { canceled = true; observer.disconnect(); };
  }, [track.id, track.album_name, track.album_id, showAlbum]);
  const album = track.album_name || resolvedAlbum?.album_name;
  const albumId = track.album_id || resolvedAlbum?.album_id;
  const globalSel = useSyncExternalStore(
    subscribeSelection,
    () => globalSelectedRowId,
    () => null
  );
  const mirror = useSyncExternalStore(
    subscribePlayback,
    getPlaybackSnapshot,
    getPlaybackSnapshot
  );

  const isCurrent = Boolean(active ?? (mirror.songId && mirror.songId === track.id));
  const isNowPlaying = isCurrent && Boolean(isPlayingProp ?? mirror.playing);
  const isRowSelected = onSelect ? Boolean(selected) : !isCurrent && (Boolean(selected) || globalSel === rowUid);
  const hasIndexCol = typeof index === "number";

  const handlePrimaryPlayToggle = () => {
    cancelPendingOpen();
    setGlobalSelectedRow(rowUid);
    if (isCurrent && (onTogglePlay || mirror.togglePlay)) {
      (onTogglePlay ?? mirror.togglePlay)!();
    } else {
      onPlay();
    }
  };

  const durationLabel =
    track.duration_text ||
    (track.duration_ms && track.duration_ms > 0
      ? formatDuration(Math.round(track.duration_ms / 1000))
      : "");

  const rowClasses = [
    "track-row",
    isCurrent ? "playing" : "",
    isCurrent && !isNowPlaying ? "is-paused" : "",
    isRowSelected ? "selected" : "",
    compact ? "compact" : "",
    showAlbum ? "with-album" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div
      ref={rowRef}
      className={rowClasses}
      tabIndex={0}
      aria-selected={onSelect ? isRowSelected : isRowSelected || isCurrent}
      onClick={(e) => {
        setGlobalSelectedRow(rowUid);
        cancelPendingOpen();
        if (onSelect && e.detail <= 1) onSelect();
        else if (e.detail === 1 && onOpen) {
          pendingOpen.current = setTimeout(() => {
            pendingOpen.current = null;
            onOpen();
          }, 500);
        }
      }}
      onDoubleClick={(e) => {
        const target = e.target as HTMLElement;
        if (target.closest("button, a, .track-row-actions, .track-album-col") || (onOpenArtist && target.closest(".track-artist"))) return;
        cancelPendingOpen();
        if (onSelect) return;
        setGlobalSelectedRow(rowUid);
        onPlay();
      }}
      onKeyDown={(e) => {
        if (e.target === e.currentTarget && (e.key === "Enter" || (onSelect && e.key === " "))) {
          e.preventDefault();
          if (onSelect) onSelect(); else handlePrimaryPlayToggle();
        }
      }}
      onContextMenu={(e) => {
        if (!onContextMenu) return;
        cancelPendingOpen();
        e.preventDefault();
        setGlobalSelectedRow(rowUid);
        onContextMenu(e, track, onRemove);
      }}
    >
      {hasIndexCol && (
        <button
          type="button"
          className="track-num"
          aria-label={onSelect ? `${selected ? "Deselect" : "Select"} ${track.title}` : isNowPlaying ? `Pause ${track.title}` : `Play ${track.title}`}
          aria-pressed={onSelect ? Boolean(selected) : undefined}
          onClick={(e) => {
            e.stopPropagation();
            if (onSelect) onSelect(); else handlePrimaryPlayToggle();
          }}
        >
          {onSelect ? (selected ? <CheckSquare size={17} /> : <Square size={17} />) : isCurrent ? (
            <>
              <span className="num-eq">
                <WaveformBars playing={isNowPlaying} size="sm" />
              </span>
              <span className="num-play">
                {isNowPlaying ? (
                  <TransportPauseGlyph size={14} />
                ) : (
                  <TransportPlayGlyph size={14} />
                )}
              </span>
            </>
          ) : (
            <>
              <span className="num-text">{index + 1}</span>
              <span className="num-play">
                <TransportPlayGlyph size={14} />
              </span>
            </>
          )}
        </button>
      )}

      <div className="track-art-wrap">
        <CoverArt
          src={track.thumbnail_url}
          videoId={track.id}
          fallbackArtist={track.artist}
          title={track.title}
          className="track-art"
          sizePx={220}
        />
        {!hasIndexCol && (
          <button
            type="button"
            className={`track-art-play${isCurrent ? " is-active" : ""}${isNowPlaying ? " is-playing" : ""}`}
            aria-label={isNowPlaying ? `Pause ${track.title}` : `Play ${track.title}`}
            onClick={(e) => {
              e.stopPropagation();
              handlePrimaryPlayToggle();
            }}
          >
            {isCurrent && (
              <span className="art-eq">
                <WaveformBars playing={isNowPlaying} size="sm" />
              </span>
            )}
            <span className="art-play-glyph">
              {isNowPlaying ? (
                <TransportPauseGlyph size={16} />
              ) : (
                <TransportPlayGlyph size={16} />
              )}
            </span>
          </button>
        )}
      </div>

      <div className="track-info">
        <div className="track-title-row">
          <span className="track-title">{track.title}</span>
          {track.is_explicit && <span className="explicit-tag">E</span>}
        </div>
        <div className="track-artist" onClick={onOpenArtist ? (e) => e.stopPropagation() : undefined}>
          {onOpenArtist ? <ArtistLinks
            artist={track.artist}
            artistId={track.artist_id}
            onOpenArtist={onOpenArtist}
          /> : track.artist}
        </div>
      </div>

      {showAlbum && (
        <div className="track-album-col" onClick={(e) => e.stopPropagation()}>
          {album && albumId && onOpenAlbum ? (
            <button
              type="button"
              className="track-album-btn"
              onClick={() => onOpenAlbum(album!, albumId!)}
              title={album}
            >
              {album}
            </button>
          ) : (
            <span className="track-album-text" title={album ?? "Unknown album"}>{album ?? "Unknown album"}</span>
          )}
        </div>
      )}

      <div className="track-row-actions" onClick={(e) => e.stopPropagation()}>
        {onToggleLike && <WarmTooltip label={liked ? "Remove from Liked songs" : "Save to Liked songs"}>
          <PulseHeart
            liked={Boolean(liked)}
            onToggle={onToggleLike}
            size={16}
            compactInline
            label={liked ? "Unlike" : "Like"}
          />
        </WarmTooltip>}
        {onRemove && (
          <WarmTooltip label="Remove">
            <button
              type="button"
              className="icon-btn remove-btn"
              aria-label="Remove"
              onClick={onRemove}
            >
              <Trash2 size={14} />
            </button>
          </WarmTooltip>
        )}
      </div>

      {playCount && <span className="track-play-count">{playCount}</span>}

      <span className="track-dur">{durationLabel}</span>
    </div>
  );
};
