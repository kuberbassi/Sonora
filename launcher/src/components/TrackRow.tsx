import React from "react";
import { Play, Trash2 } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration } from "../audio/AudioEngine";
import type { Track } from "../types";
import { CoverArt } from "./CoverArt";
import { PulseHeart } from "./PulseHeart";
import { WarmTooltip } from "./WarmTooltip";

interface TrackRowProps {
  index?: number;
  track: Track;
  active?: boolean;
  selected?: boolean;
  liked?: boolean;
  downloaded?: boolean;
  downloading?: boolean;
  compact?: boolean;
  showAlbum?: boolean;
  onSelect?: () => void;
  onPlay: () => void;
  onToggleLike: () => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onDownload?: () => void;
  onAddToPlaylist?: () => void;
  onRemove?: () => void;
  onContextMenu?: (e: React.MouseEvent, track: Track, onRemove?: () => void) => void;
}

/**
 * Spotify-styled track row requiring double-click (or explicit Play button) to play,
 * with Artist links directly below the title, optional Album column, hover Heart, and right duration.
 */
export const TrackRow: React.FC<TrackRowProps> = ({
  index,
  track,
  active,
  selected,
  liked,
  compact,
  showAlbum,
  onSelect,
  onPlay,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onRemove,
  onContextMenu,
}) => {
  const durationLabel =
    track.duration_text ||
    (track.duration_ms && track.duration_ms > 0
      ? formatDuration(Math.round(track.duration_ms / 1000))
      : "");

  const rowClasses = [
    "track-row",
    active ? "playing" : "",
    selected ? "selected" : "",
    compact ? "compact" : "",
    showAlbum ? "with-album" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div
      className={rowClasses}
      tabIndex={0}
      onClick={onSelect}
      onDoubleClick={onPlay}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          onPlay();
        }
      }}
      onContextMenu={(e) => {
        if (!onContextMenu) return;
        e.preventDefault();
        onContextMenu(e, track, onRemove);
      }}
    >
      {typeof index === "number" && (
        <button
          type="button"
          className="track-num"
          aria-label={`Play ${track.title}`}
          onClick={(e) => {
            e.stopPropagation();
            onPlay();
          }}
        >
          {active ? (
            <span className="eq-bars" aria-hidden="true">
              <span />
              <span />
              <span />
            </span>
          ) : (
            <>
              <span className="num-text">{index + 1}</span>
              <Play size={13} fill="currentColor" className="num-play" />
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
          sizePx={160}
        />
        {typeof index !== "number" && (
          <button
            type="button"
            className="track-art-play"
            aria-label={`Play ${track.title}`}
            onClick={(e) => {
              e.stopPropagation();
              onPlay();
            }}
          >
            <Play size={14} fill="currentColor" style={{ marginLeft: 1.5 }} />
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
            size={15}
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

      <span className="track-dur">{durationLabel}</span>
    </div>
  );
};
