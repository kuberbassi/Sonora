import React from "react";
import { Check, Download, Heart, ListPlus, Loader2, MoreHorizontal, Trash2 } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration } from "../audio/AudioEngine";
import type { Track } from "../types";
import { CoverArt } from "./CoverArt";

export interface TrackRowProps {
  track: Track;
  index?: number;
  active: boolean;
  liked: boolean;
  downloaded?: boolean;
  downloading?: boolean;
  compact?: boolean;
  onPlay: () => void;
  onToggleLike: () => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onDownload?: () => void;
  onAddToPlaylist?: () => void;
  onRemove?: () => void;
  onContextMenu?: (e: React.MouseEvent, track: Track, onRemove?: () => void) => void;
}

export const TrackRow: React.FC<TrackRowProps> = React.memo(({
  track,
  index,
  active,
  liked,
  downloaded,
  downloading,
  compact = false,
  onPlay,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onDownload,
  onAddToPlaylist,
  onRemove,
  onContextMenu,
}) => {
  return (
    <div
      className={`track-row${active ? " playing" : ""}${compact ? " compact" : ""}`}
      onClick={onPlay}
      onContextMenu={(e) => {
        if (onContextMenu) {
          e.preventDefault();
          onContextMenu(e, track, onRemove);
        }
      }}
    >
      {typeof index === "number" && (
        <span className="track-idx">{active ? "▶" : index + 1}</span>
      )}
      <CoverArt
        src={track.thumbnail_url}
        videoId={track.id}
        fallbackArtist={track.artist}
        title={track.title}
        className="track-art"
        sizePx={180}
      />
      <div className="track-info">
        <div className="track-title">
          <span>{track.title}</span>
          {track.is_explicit && <span className="explicit-tag">E</span>}
        </div>
        <div className="track-artist">
          <ArtistLinks
            artist={track.artist}
            artistId={track.artist_id}
            onOpenArtist={onOpenArtist}
          />
          {track.album_name && (
            <>
              <span className="track-album-sep"> · </span>
              {track.album_id && onOpenAlbum ? (
                <button
                  type="button"
                  className="artist-link"
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpenAlbum(track.album_name!, track.album_id!);
                  }}
                >
                  {track.album_name}
                </button>
              ) : (
                <span className="track-album-sep">{track.album_name}</span>
              )}
            </>
          )}
        </div>
      </div>

      <span className="track-dur">
        {track.duration_text || (track.duration_ms ? formatDuration(Math.round(track.duration_ms / 1000)) : "")}
      </span>

      <div className="track-row-actions" onClick={(e) => e.stopPropagation()}>
        {onDownload && (
          <button
            type="button"
            className={`icon-btn${downloaded ? " lit" : ""}`}
            title={downloaded ? "Downloaded" : "Download offline"}
            onClick={onDownload}
            disabled={downloading}
          >
            {downloading ? (
              <Loader2 size={15} className="spin" />
            ) : downloaded ? (
              <Check size={15} />
            ) : (
              <Download size={15} />
            )}
          </button>
        )}
        {onAddToPlaylist && (
          <button
            type="button"
            className="icon-btn"
            title="Add to playlist"
            onClick={onAddToPlaylist}
          >
            <ListPlus size={15} />
          </button>
        )}
        <button
          type="button"
          className={`icon-btn${liked ? " lit" : ""}`}
          title={liked ? "Unlike" : "Like"}
          onClick={onToggleLike}
        >
          <Heart size={15} fill={liked ? "currentColor" : "none"} />
        </button>
        {onRemove && (
          <button
            type="button"
            className="icon-btn"
            title="Remove"
            onClick={onRemove}
          >
            <Trash2 size={14} />
          </button>
        )}
        {onContextMenu && (
          <button
            type="button"
            className="icon-btn"
            title="More options"
            onClick={(e) => onContextMenu(e, track, onRemove)}
          >
            <MoreHorizontal size={15} />
          </button>
        )}
      </div>
    </div>
  );
});
