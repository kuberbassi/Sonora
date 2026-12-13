import React, { useEffect } from "react";
import {
  Check,
  Copy,
  Disc3,
  Download,
  Heart,
  ListEnd,
  ListPlus,
  ListStart,
  Radio,
  Trash2,
  User,
} from "lucide-react";
import type { Track } from "../types";

export interface TrackContextTarget {
  track: Track;
  x: number;
  y: number;
  onRemove?: () => void;
}

export const TrackContextMenu: React.FC<{
  target: TrackContextTarget;
  liked: boolean;
  downloaded: boolean;
  onClose: () => void;
  onPlayNext: (t: Track) => void;
  onAddToQueue: (t: Track) => void;
  onStartRadio: (t: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onAddToPlaylist: (t: Track) => void;
  onToggleLike: (t: Track) => void;
  onDownload: (t: Track) => void;
  onCopyLink: (t: Track) => void;
}> = ({
  target,
  liked,
  downloaded,
  onClose,
  onPlayNext,
  onAddToQueue,
  onStartRadio,
  onOpenArtist,
  onOpenAlbum,
  onAddToPlaylist,
  onToggleLike,
  onDownload,
  onCopyLink,
}) => {
  const { track } = target;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const left = Math.min(target.x, window.innerWidth - 236);
  const top = Math.min(target.y, window.innerHeight - 360);

  return (
    <>
      <div
        className="ctx-backdrop"
        onClick={onClose}
        onContextMenu={(e) => {
          e.preventDefault();
          onClose();
        }}
      />
      <div className="ctx-menu" style={{ left, top }}>
        <div className="ctx-header">
          <span className="ctx-title">{track.title}</span>
          <span className="ctx-sub">{track.artist}</span>
        </div>

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onPlayNext(track);
            onClose();
          }}
        >
          <ListStart size={14} />
          <span>Play next</span>
        </button>

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onAddToQueue(track);
            onClose();
          }}
        >
          <ListEnd size={14} />
          <span>Add to queue</span>
        </button>

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onStartRadio(track);
            onClose();
          }}
        >
          <Radio size={14} />
          <span>Start song radio</span>
        </button>

        <div className="ctx-sep" />

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onOpenArtist(track.artist.split(",")[0]?.trim() || track.artist, track.artist_id);
            onClose();
          }}
        >
          <User size={14} />
          <span>Go to artist</span>
        </button>

        {track.album_id && onOpenAlbum && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              onOpenAlbum(track.album_name || "Album", track.album_id!);
              onClose();
            }}
          >
            <Disc3 size={14} />
            <span>Go to album</span>
          </button>
        )}

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onAddToPlaylist(track);
            onClose();
          }}
        >
          <ListPlus size={14} />
          <span>Add to playlist</span>
        </button>

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onToggleLike(track);
            onClose();
          }}
        >
          <Heart size={14} fill={liked ? "currentColor" : "none"} />
          <span>{liked ? "Remove from Liked songs" : "Add to Liked songs"}</span>
        </button>

        <button
          type="button"
          className="ctx-item"
          disabled={downloaded}
          onClick={() => {
            onDownload(track);
            onClose();
          }}
        >
          {downloaded ? <Check size={14} /> : <Download size={14} />}
          <span>{downloaded ? "Downloaded offline" : "Download offline"}</span>
        </button>

        <div className="ctx-sep" />

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onCopyLink(track);
            onClose();
          }}
        >
          <Copy size={14} />
          <span>Copy link</span>
        </button>

        {target.onRemove && (
          <button
            type="button"
            className="ctx-item danger"
            onClick={() => {
              target.onRemove?.();
              onClose();
            }}
          >
            <Trash2 size={14} />
            <span>Remove</span>
          </button>
        )}
      </div>
    </>
  );
};
