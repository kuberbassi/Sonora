import React from "react";
import { History, RefreshCw } from "lucide-react";
import { EmptyState, PageHeader } from "../PageChrome";
import { TrackRow } from "../TrackRow";
import type { PlayEntry, Track } from "../../types";

type HistoryViewProps = {
  navigation: React.ReactNode;
  busy: boolean;
  sortedHistory: PlayEntry[];
  historyOldest: boolean;
  compactRows: boolean;
  currentSongId: string | null;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  downloadingIds: Set<string>;
  onSync: () => void;
  onToggleSort: () => void;
  onPlayList: (tracks: Track[], index: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (artist: string, browseId?: string | null) => void;
  onOpenAlbum: (title: string, browseId: string) => void;
  onDownload: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  onContextMenu: (e: React.MouseEvent, track: Track) => void;
};

export const HistoryView: React.FC<HistoryViewProps> = ({
  navigation,
  busy,
  sortedHistory,
  historyOldest,
  compactRows,
  currentSongId,
  likedIds,
  downloadedIds,
  downloadingIds,
  onSync,
  onToggleSort,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onDownload,
  onAddToPlaylist,
  onContextMenu,
}) => (
  <div className="view-enter">
    <PageHeader
      title="History"
      tabs={navigation}
      actions={
        <button type="button" className="pill-btn" disabled={busy} onClick={onSync}>
          <RefreshCw size={14} />
          <span>Sync</span>
        </button>
      }
    />
    {sortedHistory.length === 0 ? (
      <EmptyState
        icon={<History size={28} />}
        title="Your history is quiet"
        description="Play music or sync your YouTube Music listening history."
      />
    ) : (
      <>
        <button className="pill-btn history-sort-control" type="button" onClick={onToggleSort}>
          {historyOldest ? "Oldest \u2191" : "Latest \u2193"}
        </button>
        <div className={`track-table-head${compactRows ? " compact" : ""}`}>
          <span className="track-table-head-num">#</span>
          <span className="track-table-head-spacer" />
          <span className="track-table-head-title">Title</span>
          <span className="track-table-head-album">Album</span>
          <span className="track-table-head-actions" />
          <span className="track-table-head-dur">Time</span>
        </div>
        <div className="track-list">
          {sortedHistory.map((entry, idx) => (
            <TrackRow
              key={`${entry.track.id}-${entry.played_at_ms}-${idx}`}
              index={idx}
              track={entry.track}
              active={currentSongId === entry.track.id}
              liked={likedIds.has(entry.track.id)}
              downloaded={downloadedIds.has(entry.track.id)}
              downloading={downloadingIds.has(entry.track.id)}
              compact={compactRows}
              showAlbum
              onPlay={() => onPlayList(sortedHistory.map((r) => r.track), idx)}
              onToggleLike={() => onToggleLike(entry.track)}
              onOpenArtist={onOpenArtist}
              onOpenAlbum={onOpenAlbum}
              onDownload={() => onDownload(entry.track)}
              onAddToPlaylist={() => onAddToPlaylist(entry.track)}
              onContextMenu={onContextMenu}
            />
          ))}
        </div>
      </>
    )}
  </div>
);
