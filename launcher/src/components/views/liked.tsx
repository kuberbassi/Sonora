import React from "react";
import { Heart, RefreshCw } from "lucide-react";
import { EmptyState } from "../PageChrome";
import { TrackRow } from "../TrackRow";
import { TransportPlayGlyph } from "../TransportGlyphs";
import type { Track } from "../../types";

type LikedViewProps = {
  ytmSignedIn: boolean;
  busy: boolean;
  likedCount: number;
  sortedLiked: Track[];
  likedHeader: React.ReactNode;
  compactRows: boolean;
  currentSongId: string | null;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  downloadingIds: Set<string>;
  onSync: () => void;
  onPlayList: (tracks: Track[], index: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (artist: string, browseId?: string | null) => void;
  onOpenAlbum: (title: string, browseId: string) => void;
  onDownload: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  onContextMenu: (e: React.MouseEvent, track: Track) => void;
};

export const LikedView: React.FC<LikedViewProps> = ({
  ytmSignedIn,
  busy,
  likedCount,
  sortedLiked,
  likedHeader,
  compactRows,
  currentSongId,
  likedIds,
  downloadedIds,
  downloadingIds,
  onSync,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onDownload,
  onAddToPlaylist,
  onContextMenu,
}) => (
  <div className="view-enter">
    <div className="hero-header">
      <div>
        <h1 className="hero-title">Liked songs</h1>
        <p className="settings-desc" style={{ marginTop: 4 }}>
          {likedCount} songs
        </p>
      </div>
      <div style={{ display: "flex", gap: 8 }}>
        {ytmSignedIn && (
          <button type="button" className="pill-btn" disabled={busy} onClick={onSync}>
            <RefreshCw size={14} />
            <span>Sync</span>
          </button>
        )}
        {likedCount > 0 && (
          <button type="button" className="pill-btn primary" onClick={() => onPlayList(sortedLiked, 0)}>
            <TransportPlayGlyph size={13} />
            <span>Play all</span>
          </button>
        )}
      </div>
    </div>
    {sortedLiked.length === 0 ? (
      <EmptyState
        icon={<Heart size={27} />}
        title="Keep your favourites close"
        description="Like songs to build your personal collection."
      />
    ) : (
      <>
        {likedHeader}
        <div className="track-list">
          {sortedLiked.map((t, idx) => (
            <TrackRow
              key={t.id}
              index={idx}
              track={t}
              active={currentSongId === t.id}
              liked={likedIds.has(t.id)}
              downloaded={downloadedIds.has(t.id)}
              downloading={downloadingIds.has(t.id)}
              compact={compactRows}
              showAlbum
              onPlay={() => onPlayList(sortedLiked, idx)}
              onToggleLike={() => onToggleLike(t)}
              onOpenArtist={onOpenArtist}
              onOpenAlbum={onOpenAlbum}
              onDownload={() => onDownload(t)}
              onAddToPlaylist={() => onAddToPlaylist(t)}
              onContextMenu={onContextMenu}
            />
          ))}
        </div>
      </>
    )}
  </div>
);
