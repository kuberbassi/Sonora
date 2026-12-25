import { api } from "../api";
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  Activity,
  Ban,
  Check,
  ChevronRight,
  Copy,
  Disc3,
  Download,
  ExternalLink,
  EyeOff,
  Heart,
  ListEnd,
  ListPlus,
  ListStart,
  Maximize2,
  Pause,
  Pencil,
  Pin,
  PinOff,
  Play,
  Plus,
  Radio,
  Shuffle,
  Smartphone,
  ThumbsDown,
  Trash2,
  User,
} from "lucide-react";
import type { PlaylistSummary, Track } from "../types";
import { CoverArt } from "./CoverArt";

export interface CollectionContextState {
  x: number;
  y: number;
  title: string;
  subtitle?: string | null;
  coverUrl?: string | null;
  round?: boolean;
  onOpen: () => void;
  onPlay?: () => void;
  onShuffle?: () => void;
  onPlayNext?: () => void;
  onAddQueue?: () => void;
  onEdit?: () => void;
  onTogglePin?: () => void;
  pinned?: boolean;
  onDuplicate?: () => void;
  onCopyLink?: () => void;
  onDelete?: () => void;
}

export interface PlayerContextMenuExtras {
  playing: boolean;
  onTogglePlay: () => void;
  onOpenFullscreen: () => void;
  onOpenSignalPath: () => void;
  onOpenDevices: () => void;
}

export interface TrackContextState {
  track: Track;
  x: number;
  y: number;
  liked: boolean;
  downloaded: boolean;
  onRemove?: () => void;
  playerMenu?: PlayerContextMenuExtras;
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
  const [menuHeight, setMenuHeight] = useState(390);
  const hoverTimerRef = useRef<number | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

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
    if (!showPlaylists || !state) return;
    let cancelled = false;
    const targetId = state.track.id;
    Promise.all(
      playlists.map(async (p) => {
        try {
          const tracks = await api.getPlaylistTracks(p.id);
          return tracks.some((t) => t.id === targetId) ? p.id : null;
        } catch {
          return null;
        }
      })
    ).then((hits) => {
      if (cancelled) return;
      const next = new Set<string>();
      for (const id of hits) if (id) next.add(id);
      setAddedIds(next);
    });
    return () => {
      cancelled = true;
    };
  }, [showPlaylists, state, playlists]);

  useLayoutEffect(() => {
    if (state && menuRef.current) {
      const h = menuRef.current.getBoundingClientRect().height;
      if (h > 40) setMenuHeight(h);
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

  const menuW = 256;
  const subW = 240;
  const left = Math.max(12, Math.min(state.x, window.innerWidth - menuW - 16));
  const fitsBelow = state.y + menuHeight + 16 <= window.innerHeight;
  const top = fitsBelow
    ? Math.max(12, state.y)
    : Math.max(12, Math.min(state.y - menuHeight - 6, window.innerHeight - menuHeight - 16));
  const subLeft =
    left + menuW + subW + 16 <= window.innerWidth ? left + menuW + 6 : Math.max(12, left - subW - 6);

  const { track, playerMenu } = state;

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
      <div
        ref={menuRef}
        className="ctx-menu"
        style={{ left, top, width: menuW }}
        onContextMenu={(e) => e.preventDefault()}
      >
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

        {playerMenu ? (
          <>
            <button
              type="button"
              className="ctx-item"
              onClick={() => {
                playerMenu.onTogglePlay();
                onClose();
              }}
            >
              {playerMenu.playing ? <Pause size={14} /> : <Play size={14} />}
              <span>{playerMenu.playing ? "Pause playback" : "Resume playback"}</span>
            </button>
            <button
              type="button"
              className="ctx-item"
              onClick={() => {
                playerMenu.onOpenFullscreen();
                onClose();
              }}
            >
              <Maximize2 size={14} />
              <span>Open fullscreen player</span>
            </button>
            <button
              type="button"
              className="ctx-item"
              onClick={() => {
                playerMenu.onOpenSignalPath();
                onClose();
              }}
            >
              <Activity size={14} />
              <span>Inspect signal path</span>
            </button>
            <button
              type="button"
              className="ctx-item"
              onClick={() => {
                playerMenu.onOpenDevices();
                onClose();
              }}
            >
              <Smartphone size={14} />
              <span>Connected devices</span>
            </button>
          </>
        ) : (
          <>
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
          </>
        )}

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
            hoverTimerRef.current = window.setTimeout(() => setShowPlaylists(true), 160);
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
        <div className="ctx-sep" />
        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            try {
              const raw = localStorage.getItem("sonora:disliked-tracks");
              const set = new Set<string>(raw ? (JSON.parse(raw) as string[]) : []);
              set.add(track.id);
              localStorage.setItem("sonora:disliked-tracks", JSON.stringify([...set]));
            } catch {}
            void api.recordListenOutcome(track, 5000, track.duration_ms ?? 180000, true, [], Date.now()).catch(() => {});
            onClose();
          }}
        >
          <ThumbsDown size={14} />
          <span>Not for me (dislike)</span>
        </button>
        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            try {
              const raw = localStorage.getItem("sonora:disliked-tracks");
              const set = new Set<string>(raw ? (JSON.parse(raw) as string[]) : []);
              set.add(track.id);
              localStorage.setItem("sonora:disliked-tracks", JSON.stringify([...set]));
            } catch {}
            void api.recordListenOutcome(track, 8000, track.duration_ms ?? 180000, true, [], Date.now()).catch(() => {});
            onClose();
          }}
        >
          <EyeOff size={14} />
          <span>Not interested</span>
        </button>
        <button
          type="button"
          className="ctx-item danger"
          onClick={() => {
            const leadArtist = track.artist.split(",")[0]?.trim() || track.artist;
            try {
              const raw = localStorage.getItem("sonora:blocked-artists");
              const set = new Set<string>(raw ? (JSON.parse(raw) as string[]) : []);
              set.add(leadArtist.toLowerCase());
              localStorage.setItem("sonora:blocked-artists", JSON.stringify([...set]));
            } catch {}
            void api.recordListenOutcome(track, 2000, track.duration_ms ?? 180000, true, [], Date.now()).catch(() => {});
            onClose();
          }}
        >
          <Ban size={14} />
          <span>Don&apos;t play {track.artist.split(",")[0]?.trim() || track.artist}</span>
        </button>
        <div className="ctx-sep" />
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
          style={{ left: subLeft, top: Math.min(top + 110, window.innerHeight - 280), width: subW }}
          onContextMenu={(e) => e.preventDefault()}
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
              style={{ height: 30, fontSize: 12, padding: "0 10px" }}
              placeholder="New playlist..."
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
            />
            <button type="submit" className="icon-btn" title="Create and add">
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
                    disabled={ticked}
                    aria-disabled={ticked}
                    className={`ctx-item${ticked ? " playlist-picker-item is-added" : ""}`}
                    onClick={() => {
                      if (ticked) return;
                      onQuickAddPlaylist(p.id, track);
                      onClose();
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
                    {ticked && <span className="playlist-picker-meta"><Check size={13} /> Added</span>}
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

export const CollectionContextMenu: React.FC<{
  state: CollectionContextState | null;
  onClose: () => void;
}> = ({ state, onClose }) => {
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [menuHeight, setMenuHeight] = useState(260);

  useLayoutEffect(() => {
    if (state && menuRef.current) {
      const h = menuRef.current.getBoundingClientRect().height;
      if (h > 40) setMenuHeight(h);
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

  const menuW = 244;
  const left = Math.max(12, Math.min(state.x, window.innerWidth - menuW - 16));
  const fitsBelow = state.y + menuHeight + 16 <= window.innerHeight;
  const top = fitsBelow
    ? Math.max(12, state.y)
    : Math.max(12, Math.min(state.y - menuHeight - 6, window.innerHeight - menuHeight - 16));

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
      <div
        ref={menuRef}
        className="ctx-menu"
        style={{ left, top, width: menuW }}
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="ctx-header">
          <CoverArt
            src={state.coverUrl}
            title={state.title}
            round={state.round}
            artistFallback={state.round}
            className="queue-art"
            sizePx={120}
          />
          <div className="ctx-head-meta">
            <div className="ctx-title">{state.title}</div>
            {state.subtitle && <div className="ctx-sub">{state.subtitle}</div>}
          </div>
        </div>

        {state.onPlay && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              state.onPlay?.();
              onClose();
            }}
          >
            <Play size={14} />
            <span>Play</span>
          </button>
        )}
        {state.onShuffle && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              state.onShuffle?.();
              onClose();
            }}
          >
            <Shuffle size={14} />
            <span>Shuffle play</span>
          </button>
        )}
        {state.onPlayNext && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              state.onPlayNext?.();
              onClose();
            }}
          >
            <ListStart size={14} />
            <span>Play next</span>
          </button>
        )}
        {state.onAddQueue && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              state.onAddQueue?.();
              onClose();
            }}
          >
            <ListEnd size={14} />
            <span>Add all to queue</span>
          </button>
        )}

        <button
          type="button"
          className="ctx-item"
          onClick={() => {
            state.onOpen();
            onClose();
          }}
        >
          <ExternalLink size={14} />
          <span>{state.round ? "Open artist" : "Open collection"}</span>
        </button>

        {(state.onTogglePin || state.onEdit || state.onDuplicate) && <div className="ctx-sep" />}

        {state.onTogglePin && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              state.onTogglePin?.();
              onClose();
            }}
          >
            {state.pinned ? <PinOff size={14} /> : <Pin size={14} />}
            <span>{state.pinned ? "Unpin playlist" : "Pin to top"}</span>
          </button>
        )}
        {state.onEdit && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              state.onEdit?.();
              onClose();
            }}
          >
            <Pencil size={14} />
            <span>Edit details</span>
          </button>
        )}
        {state.onDuplicate && (
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              state.onDuplicate?.();
              onClose();
            }}
          >
            <Copy size={14} />
            <span>Duplicate playlist</span>
          </button>
        )}

        {state.onCopyLink && (
          <>
            <div className="ctx-sep" />
            <button
              type="button"
              className="ctx-item"
              onClick={() => {
                state.onCopyLink?.();
                onClose();
              }}
            >
              <Copy size={14} />
              <span>Copy share link</span>
            </button>
          </>
        )}

        {state.onDelete && (
          <>
            <div className="ctx-sep" />
            <button
              type="button"
              className="ctx-item danger"
              onClick={() => {
                state.onDelete?.();
                onClose();
              }}
            >
              <Trash2 size={14} />
              <span>Delete playlist</span>
            </button>
          </>
        )}
      </div>
    </>
  );
};
