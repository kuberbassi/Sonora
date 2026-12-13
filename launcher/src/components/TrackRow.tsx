import React from "react";
import { Check, Download, Heart, ListPlus, Loader2, Trash2 } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import type { Track } from "../types";

export interface TrackRowProps {
  track: Track;
  index?: number;
  active: boolean;
  liked: boolean;
  downloaded?: boolean;
  downloading?: boolean;
  onPlay: () => void;
  onToggleLike: () => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onDownload?: () => void;
  onAddToPlaylist?: () => void;
  onRemove?: () => void;
}

export const TrackRow: React.FC<TrackRowProps> = ({
  track,
  index,
  active,
  liked,
  downloaded,
  downloading,
  onPlay,
  onToggleLike,
  onOpenArtist,
  onDownload,
  onAddToPlaylist,
  onRemove,
}) => {
  return (
    <div className={`track-row${active ? " playing" : ""}`} onClick={onPlay}>
      {typeof index === "number" && (
        <span className="track-idx">{active ? "▶" : index + 1}</span>
      )}
      {track.thumbnail_url ? (
        <img className="track-art" src={track.thumbnail_url} alt="" loading="lazy" />
      ) : (
        <div className="track-art" />
      )}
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
            <span className="track-album-sep"> · {track.album_name}</span>
          )}
        </div>
      </div>

      <span className="track-dur">{track.duration_text ?? ""}</span>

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
      </div>
    </div>
  );
};
