import React, { useState } from "react";
import { Disc3, FolderPlus, HardDrive, Play, RefreshCw, X } from "lucide-react";
import { api } from "../../api";
import { EmptyState, PageHeader } from "../PageChrome";
import type { DownloadedTrack, LocalLibraryBundle, Track } from "../../types";
import { RubberSegment } from "../RubberSegment";
import { TrackRow } from "../TrackRow";

export const DownloadsView: React.FC<{
  downloads: DownloadedTrack[];
  localLibrary: LocalLibraryBundle;
  likedIds: Set<string>;
  currentSongId: string | null;
  compact: boolean;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onRemoved: (updated: DownloadedTrack[]) => void;
  onLocalUpdated: (updated: LocalLibraryBundle) => void;
  onNotify: (msg: string) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track, onRemove?: () => void) => void;
}> = ({
  downloads,
  localLibrary,
  likedIds,
  currentSongId,
  compact,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onRemoved,
  onLocalUpdated,
  onNotify,
  onContextMenu,
}) => {
  const [section, setSection] = useState<"downloads" | "local">(
    downloads.length === 0 && localLibrary.tracks.length > 0 ? "local" : "downloads"
  );
  const [scanning, setScanning] = useState(false);

  const dlTracks = downloads.map((d) => d.track);
  const dlMb = downloads.reduce((acc, d) => acc + d.size_bytes, 0) / (1024 * 1024);
  const localTracks = localLibrary.tracks.map((t) => t.track);
  const localMb = localLibrary.tracks.reduce((acc, t) => acc + t.size_bytes, 0) / (1024 * 1024);
  const activeTracks = section === "downloads" ? dlTracks : localTracks;

  const handleAddFolder = async () => {
    try {
      const picked = await api.pickLocalFolder();
      if (!picked) return;
      setScanning(true);
      const bundle = await api.addLocalFolder(picked);
      onLocalUpdated(bundle);
      setSection("local");
      onNotify(`Scanned ${bundle.tracks.length} local tracks`);
    } catch (e) {
      onNotify(String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleRescan = async () => {
    setScanning(true);
    try {
      const bundle = await api.scanLocalFolders();
      onLocalUpdated(bundle);
      onNotify(`Scanned ${bundle.tracks.length} local tracks`);
    } catch (e) {
      onNotify(String(e));
    } finally {
      setScanning(false);
    }
  };

  return (
    <div className="view-enter">
      <PageHeader title="Offline & Local" description={section === "downloads"
              ? `${downloads.length} offline downloads · ${dlMb.toFixed(1)} MB stored`
              : `${localLibrary.tracks.length} local library tracks across ${localLibrary.folders.length} folders · ${(localMb / 1024 >= 1 ? `${(localMb / 1024).toFixed(2)} GB` : `${localMb.toFixed(1)} MB`)}`} tabs={
          <RubberSegment<"downloads" | "local">
            size="sm"
            aria-label="Offline source"
            value={section}
            onChange={setSection}
            items={[
              { value: "downloads", label: `Downloads (${downloads.length})` },
              { value: "local", label: `Local folders (${localLibrary.tracks.length})` },
            ]}
          />
        } actions={<>
          {section === "local" && (
            <>
              <button
                type="button"
                className="pill-btn"
                disabled={scanning}
                onClick={handleAddFolder}
              >
                <FolderPlus size={14} />
                <span>{scanning ? "Scanning" : "Add folder"}</span>
              </button>
              {localLibrary.folders.length > 0 && (
                <button
                  type="button"
                  className="detail-circle-btn"
                  title="Rescan local folders"
                  aria-label="Rescan local folders"
                  disabled={scanning}
                  onClick={handleRescan}
                >
                  <RefreshCw size={14} className={scanning ? "spin" : undefined} />
                </button>
              )}
            </>
          )}
          {activeTracks.length > 0 && (
            <button
              type="button"
              className="pill-btn primary"
              onClick={() => onPlayList(activeTracks, 0)}
            >
              <Play size={14} fill="currentColor" />
              <span>Play all</span>
            </button>
          )}
        </>}/>

      {section === "downloads" ? (
        downloads.length === 0 ? (
          <EmptyState icon={<Disc3 size={29}/>} title="Music for offline listening" description="Download songs or playlists to take your music anywhere."/>
        ) : (
          <div className="track-list">
            {downloads.map((d, idx) => (
              <TrackRow
                key={d.track.id}
                index={idx}
                track={d.track}
                active={currentSongId === d.track.id}
                liked={likedIds.has(d.track.id)}
                downloaded
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(dlTracks, idx)}
                onToggleLike={() => onToggleLike(d.track)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenAlbum}
                onContextMenu={onContextMenu}
                onRemove={async () => {
                  onRemoved(await api.removeDownload(d.track.id));
                }}
              />
            ))}
          </div>
        )
      ) : (
        <>
          {localLibrary.folders.length > 0 && (
            <div className="chip-row" style={{ marginBottom: 16 }}>
              {localLibrary.folders.map((f) => (
                <span key={f.path} className="chip" style={{ gap: 8 }}>
                  <HardDrive size={12} />
                  <span>{f.path} ({f.track_count})</span>
                  <button
                    type="button"
                    aria-label={`Remove folder ${f.path}`}
                    title="Remove folder from Sonora"
                    style={{ display: "inline-flex", opacity: 0.72 }}
                    onClick={async () => {
                      const next = await api.removeLocalFolder(f.path);
                      onLocalUpdated(next);
                    }}
                  >
                    <X size={12} />
                  </button>
                </span>
              ))}
            </div>
          )}

          {localLibrary.tracks.length === 0 ? (
            <EmptyState icon={<HardDrive size={29}/>} title="Your local music library" description="Add a music folder to browse and play your local FLAC, ALAC, WAV, AIFF and MP3 files." action={<button type="button" className="pill-btn primary" disabled={scanning} onClick={handleAddFolder}><FolderPlus size={15}/> Add folder</button>}/>
          ) : (
            <div className="track-list">
              {localLibrary.tracks.map((lt, idx) => (
                <TrackRow
                  key={lt.track.id}
                  index={idx}
                  track={{
                    ...lt.track,
                    album_name: lt.track.album_name
                      ? `${lt.track.album_name} · ${lt.format_label}`
                      : lt.format_label,
                  }}
                  active={currentSongId === lt.track.id}
                  liked={likedIds.has(lt.track.id)}
                  downloaded
                  compact={compact}
                  showAlbum
                  onPlay={() => onPlayList(localTracks, idx)}
                  onToggleLike={() => onToggleLike(lt.track)}
                  onOpenArtist={onOpenArtist}
                  onOpenAlbum={onOpenAlbum}
                  onContextMenu={onContextMenu}
                />
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
};
