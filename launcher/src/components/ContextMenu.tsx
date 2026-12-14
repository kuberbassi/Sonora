import React, { useEffect, useRef, useState } from "react";
import {
  Check,
  ChevronRight,
  Copy,
  Disc3,
  Download,
  Heart,
  ListEnd,
  ListPlus,
  ListStart,
  Play,
  Plus,
  Radio,
  Trash2,
  User,
} from "lucide-react";
import type { PlaylistSummary, Track } from "../types";
import { CoverArt } from "./CoverArt";

export interface TrackContextState {
  track: Track;
  x: number;
  y: number;
  liked: boolean;
  downloaded: boolean;
  onRemove?: () => void;
}

export const ContextMenu: React.FC<{
  state: TrackContextState | null;
  playlists: PlaylistSummary[];
  onClose: () => void;
  onPlayNow: (t: Track) => void;
  onPlayNext: (t: Track) => void;
  onAddQueue: (t: Track) => void;
  onStartRadio: (t: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onToggleLike: (t: Track) => void;
  onDownload: (t: Track) => void;
  onOpenPlaylistPicker: (t: Track) => void;
  onQuickAddPlaylist: (playlistId: string, t: Track) => void;
  onCreatePlaylistWithTrack: (name: string, t: Track) => void;
  onCopyLink: (t: Track) => void;
}> = ({
  state,
  playlists,
  onClose,
  onPlayNow,
  onPlayNext,
  onAddQueue,
  onStartRadio,
  onOpenArtist,
  onOpenAlbum,
  onToggleLike,
  onDownload,
  onOpenPlaylistPicker: _onOpenPlaylistPicker,
  onQuickAddPlaylist,
  onCreatePlaylistWithTrack,
  onCopyLink,
}) => {
  const [showPlaylists, setShowPlaylists] = useState(false);
  const [newName, setNewName] = useState("");
  const [addedIds, setAddedIds] = useState<Set<string>>(new Set());
  const hoverTimerRef = useRef<number | null>(null);

  useEffect(() => {
    setShowPlaylists(false);
    setNewName("");
    setAddedIds(new Set());
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
  }, [state]);

  useEffect(() => {
    if (!state) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [state, onClose]);

  if (!state) return null;

  const menuW = 248;
  const subW = 236;
  const estH = 385;
  const left = Math.max(10, Math.min(state.x, window.innerWidth - menuW - 14));
  const top = Math.max(10, Math.min(state.y, window.innerHeight - estH - 14));
  const subLeft =
    left + menuW + subW + 14 <= window.innerWidth ? left + menuW + 6 : Math.max(10, left - subW - 6);

  const { track } = state;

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
      <div className="ctx-menu" style={{ left, top, width: menuW }}>
        <div className="ctx-header">
          <CoverArt
            src={track.thumbnail_url}
            videoId={track.id}
            fallbackArtist={track.artist}
            title={track.title}
            className="queue-art"
            sizePx={120}
          />
          <div className="ctx-head-meta">
            <div className="ctx-title">{track.title}</div>
            <div className="ctx-sub">{track.artist}</div>
          </div>
        </div>

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onPlayNow(track);
            onClose();
          }}
        >
          <Play size={14} />
          <span>Play now</span>
        </button>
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
            onAddQueue(track);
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

        <div className="ctx-sep" />

        <button
          type="button"
          className="ctx-item"
          onMouseEnter={() => {
            if (hoverTimerRef.current !== null) window.clearTimeout(hoverTimerRef.current);
            hoverTimerRef.current = window.setTimeout(() => setShowPlaylists(true), 180);
          }}
          onMouseLeave={() => {
            if (hoverTimerRef.current !== null) {
              window.clearTimeout(hoverTimerRef.current);
              hoverTimerRef.current = null;
            }
          }}
          onClick={() => {
            setShowPlaylists((v) => !v);
          }}
        >
          <ListPlus size={14} />
          <span style={{ flex: 1 }}>Add to playlist</span>
          <ChevronRight size={13} color="var(--text-muted)" />
        </button>
        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            onToggleLike(track);
            onClose();
          }}
        >
          <Heart size={14} fill={state.liked ? "currentColor" : "none"} />
          <span>{state.liked ? "Remove from Liked songs" : "Save to Liked songs"}</span>
        </button>
        <button
          type="button"
          className="ctx-item"
          disabled={state.downloaded}
          onClick={() => {
            onDownload(track);
            onClose();
          }}
        >
          <Download size={14} />
          <span>{state.downloaded ? "Downloaded offline" : "Download offline"}</span>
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
          <span>Copy share link</span>
        </button>

        {state.onRemove && (
          <>
            <div className="ctx-sep" />
            <button
              type="button"
              className="ctx-item danger"
              onClick={() => {
                state.onRemove?.();
                onClose();
              }}
            >
              <Trash2 size={14} />
              <span>Remove</span>
            </button>
          </>
        )}
      </div>

      {showPlaylists && (
        <div
          className="ctx-menu ctx-submenu"
          style={{ left: subLeft, top: Math.min(top + 150, window.innerHeight - 280), width: subW }}
        >
          <form
            className="ctx-inline-create"
            onSubmit={(e) => {
              e.preventDefault();
              if (!newName.trim()) return;
              onCreatePlaylistWithTrack(newName.trim(), track);
              setNewName("");
              onClose();
            }}
          >
            <input
              className="field-input"
              style={{ height: 28, fontSize: 12, padding: "0 8px" }}
              placeholder="New playlist..."
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
            />
            <button type="submit" className="icon-btn" title="Create & add">
              <Plus size={14} />
            </button>
          </form>
          <div style={{ maxHeight: 220, overflowY: "auto" }}>
            {playlists.length === 0 ? (
              <div className="ctx-sub" style={{ padding: "8px 10px" }}>
                No playlists yet
              </div>
            ) : (
              playlists.map((p) => {
                const ticked = addedIds.has(p.id);
                return (
                  <button
                    key={p.id}
                    type="button"
                    className="ctx-item"
                    onClick={() => {
                      onQuickAddPlaylist(p.id, track);
                      setAddedIds((prev) => new Set([...prev, p.id]));
                    }}
                  >
                    <CoverArt
                      src={p.cover_url}
                      collageUrls={p.collage_urls}
                      title={p.name}
                      className="queue-art"
                      sizePx={96}
                    />
                    <span style={{ flex: 1, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                      {p.name}
                    </span>
                    {ticked && <Check size={13} />}
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </>
  );
};
