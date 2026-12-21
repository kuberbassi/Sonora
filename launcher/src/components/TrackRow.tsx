import React, { useId, useSyncExternalStore } from "react";
import { Trash2 } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration } from "../audio/AudioEngine";
import type { Track } from "../types";
import { CoverArt } from "./CoverArt";
import { PulseHeart } from "./PulseHeart";
import { TransportPauseGlyph, TransportPlayGlyph, WaveformBars } from "./TransportGlyphs";
import { WarmTooltip } from "./WarmTooltip";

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
  onPlay: () => void;
  onTogglePlay?: () => void;
  onToggleLike: () => void;
  onOpenArtist: (name: string, id?: string | null) => void;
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
  onPlay,
  onTogglePlay,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onRemove,
  onContextMenu,
}) => {
  const rowUid = useId();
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
  const isRowSelected = !isCurrent && (Boolean(selected) || globalSel === rowUid);
  const hasIndexCol = typeof index === "number";

  const handlePrimaryPlayToggle = () => {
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
      className={rowClasses}
      tabIndex={0}
      aria-selected={isRowSelected || isCurrent}
      onClick={() => {
        setGlobalSelectedRow(rowUid);
        onSelect?.();
      }}
      onDoubleClick={() => {
        setGlobalSelectedRow(rowUid);
        onPlay();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          handlePrimaryPlayToggle();
        }
      }}
      onContextMenu={(e) => {
        if (!onContextMenu) return;
        e.preventDefault();
        setGlobalSelectedRow(rowUid);
        onContextMenu(e, track, onRemove);
      }}
    >
      {hasIndexCol && (
        <button
          type="button"
          className="track-num"
          aria-label={isNowPlaying ? `Pause ${track.title}` : `Play ${track.title}`}
          onClick={(e) => {
            e.stopPropagation();
            handlePrimaryPlayToggle();
          }}
        >
          {isCurrent ? (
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
        <div className="track-artist" onClick={(e) => e.stopPropagation()}>
          <ArtistLinks
            artist={track.artist}
            artistId={track.artist_id}
            onOpenArtist={onOpenArtist}
          />
        </div>
      </div>

      {showAlbum && (
        <div className="track-album-col" onClick={(e) => e.stopPropagation()}>
          {track.album_name && track.album_id && onOpenAlbum ? (
            <button
              type="button"
              className="track-album-btn"
              onClick={() => onOpenAlbum(track.album_name!, track.album_id!)}
            >
              {track.album_name}
            </button>
          ) : (
            <span className="track-album-text">{track.album_name ?? ""}</span>
          )}
        </div>
      )}

      <div className="track-row-actions" onClick={(e) => e.stopPropagation()}>
        <WarmTooltip label={liked ? "Remove from Liked songs" : "Save to Liked songs"}>
          <PulseHeart
            liked={Boolean(liked)}
            onToggle={onToggleLike}
            size={16}
            compactInline
            label={liked ? "Unlike" : "Like"}
          />
        </WarmTooltip>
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
