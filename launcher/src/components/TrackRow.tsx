import React from "react";
import { Heart, Play, Trash2 } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration } from "../audio/AudioEngine";
import type { Track } from "../types";
import { CoverArt } from "./CoverArt";
import { WarmTooltip } from "./WarmTooltip";

interface TrackRowProps {
  index?: number;
  track: Track;
  active?: boolean;
  liked?: boolean;
  downloaded?: boolean;
  downloading?: boolean;
  compact?: boolean;
  showAlbum?: boolean;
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
 * Spotify-styled track row with Artist links directly below the title, an optional Album column
 * on full vertical lists, a clean hover Heart action, and extreme-right aligned duration.
 */
export const TrackRow: React.FC<TrackRowProps> = ({
  index,
  track,
  active,
  liked,
  compact,
  showAlbum,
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
    compact ? "compact" : "",
    showAlbum ? "with-album" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div
      className={rowClasses}
      onClick={onPlay}
      onContextMenu={(e) => {
        if (!onContextMenu) return;
        e.preventDefault();
        onContextMenu(e, track, onRemove);
      }}
    >
      {typeof index === "number" && (
        <span className="track-num">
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
        </span>
      )}

      <CoverArt
        src={track.thumbnail_url}
        videoId={track.id}
        fallbackArtist={track.artist}
        title={track.title}
        className="track-art"
        sizePx={160}
      />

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
          <button
            type="button"
            className={`icon-btn like-btn${liked ? " lit" : ""}`}
            aria-label={liked ? "Unlike" : "Like"}
            onClick={onToggleLike}
          >
            <Heart size={15} fill={liked ? "currentColor" : "none"} />
          </button>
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
