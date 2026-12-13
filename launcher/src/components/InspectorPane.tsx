import React from "react";
import { ArrowDown, ArrowUp, ListPlus, Radio, Trash2, X } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricsBundle, SongBio, StreamPlaybackInfo, Track } from "../types";
import { BeautifulLyrics } from "./BeautifulLyrics";
import { CoverArt } from "./CoverArt";

export type InspectorTab = "queue" | "lyrics" | "about";

export const InspectorPane: React.FC<{
  tab: InspectorTab;
  onTabChange: (t: InspectorTab) => void;
  onClose: () => void;
  queue: Track[];
  queueIndex: number;
  currentSong: Track | null;
  playing: boolean;
  engine: SonoraAudioEngine | null;
  positionMs: number;
  lyrics: LyricsBundle | null;
  lyricsLoading: boolean;
  bio: SongBio | null;
  streamInfo: StreamPlaybackInfo | null;
  autoPlayRadio: boolean;
  onToggleAutoPlay: () => void;
  onSelectIndex: (idx: number) => void;
  onMoveQueue: (from: number, to: number) => void;
  onRemoveQueue: (idx: number) => void;
  onClearQueue: () => void;
  onSaveQueuePlaylist: () => void;
  onSeekMs: (ms: number) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
}> = ({
  tab,
  onTabChange,
  onClose,
  queue,
  queueIndex,
  currentSong,
  playing,
  engine,
  positionMs,
  lyrics,
  lyricsLoading,
  bio,
  streamInfo,
  autoPlayRadio,
  onToggleAutoPlay,
  onSelectIndex,
  onMoveQueue,
  onRemoveQueue,
  onClearQueue,
  onSaveQueuePlaylist,
  onSeekMs,
  onOpenArtist,
  onOpenAlbum,
  onContextMenu,
}) => {
  return (
    <aside className="inspector-pane">
      <div className="inspector-head">
        <div className="seg-group">
          <button
            type="button"
            className={`seg-btn${tab === "queue" ? " active" : ""}`}
            onClick={() => onTabChange("queue")}
          >
            Queue
          </button>
          <button
            type="button"
            className={`seg-btn${tab === "lyrics" ? " active" : ""}`}
            onClick={() => onTabChange("lyrics")}
          >
            Lyrics
          </button>
          <button
            type="button"
            className={`seg-btn${tab === "about" ? " active" : ""}`}
            onClick={() => onTabChange("about")}
          >
            About
          </button>
        </div>
        <button type="button" className="icon-btn" title="Close pane" onClick={onClose}>
          <X size={16} />
        </button>
      </div>

      {tab === "queue" && (
        <div className="inspector-body">
          <div className="queue-actions-bar">
            <button
              type="button"
              className={`chip${autoPlayRadio ? " active" : ""}`}
              onClick={onToggleAutoPlay}
              title="Append similar tracks automatically when queue ends"
            >
              <Radio size={13} />
              <span>AutoPlay</span>
            </button>
            {queue.length > 0 && (
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="chip"
                  onClick={onSaveQueuePlaylist}
                  title="Save queue as playlist"
                >
                  <ListPlus size={13} />
                  <span>Save</span>
                </button>
                <button
                  type="button"
                  className="chip"
                  onClick={onClearQueue}
                  title="Clear upcoming"
                >
                  <Trash2 size={13} />
                  <span>Clear</span>
                </button>
              </div>
            )}
          </div>

          {queue.length === 0 ? (
            <div className="empty-state">
              <p>Queue is empty. Play a song to begin.</p>
            </div>
          ) : (
            <div className="queue-list">
              {queue.map((t, i) => {
                const isActive = i === queueIndex;
                return (
                  <div
                    key={`${t.id}-q-${i}`}
                    className={`queue-row${isActive ? " active" : ""}`}
                    onClick={() => onSelectIndex(i)}
                    onContextMenu={(e) => {
                      if (onContextMenu) {
                        e.preventDefault();
                        onContextMenu(e, t);
                      }
                    }}
                  >
                    <CoverArt
                      src={t.thumbnail_url}
                      title={t.title}
                      className="queue-art"
                      sizePx={180}
                    />
                    <div className="queue-meta">
                      <div className="track-title">{t.title}</div>
                      <div className="track-artist">
                        <ArtistLinks
                          artist={t.artist}
                          artistId={t.artist_id}
                          onOpenArtist={onOpenArtist}
                        />
                      </div>
                    </div>
                    <div className="queue-row-btns" onClick={(e) => e.stopPropagation()}>
                      {i > 0 && (
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => onMoveQueue(i, i - 1)}
                        >
                          <ArrowUp size={13} />
                        </button>
                      )}
                      {i < queue.length - 1 && (
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => onMoveQueue(i, i + 1)}
                        >
                          <ArrowDown size={13} />
                        </button>
                      )}
                      <button
                        type="button"
                        className="icon-btn"
                        onClick={() => onRemoveQueue(i)}
                      >
                        <X size={13} />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {tab === "lyrics" && (
        <BeautifulLyrics
          lyrics={lyrics}
          loading={lyricsLoading}
          engine={engine}
          playing={playing}
          fallbackMs={positionMs}
          compact
          onSeekMs={onSeekMs}
        />
      )}

      {tab === "about" && (
        <div className="inspector-body">
          {currentSong ? (
            <div className="about-card">
              <CoverArt
                src={currentSong.thumbnail_url}
                title={currentSong.title}
                className="about-cover"
                sizePx={544}
              />
              <div className="settings-title" style={{ marginTop: 12 }}>
                {currentSong.title}
              </div>
              <div className="settings-desc" style={{ marginTop: 4 }}>
                <ArtistLinks
                  artist={currentSong.artist}
                  artistId={currentSong.artist_id}
                  onOpenArtist={onOpenArtist}
                />
                {currentSong.album_name && currentSong.album_id && onOpenAlbum && (
                  <>
                    <span> · </span>
                    <button
                      type="button"
                      className="artist-link"
                      onClick={() => onOpenAlbum(currentSong.album_name!, currentSong.album_id!)}
                    >
                      {currentSong.album_name}
                    </button>
                  </>
                )}
              </div>
              {streamInfo && (
                <div className="stream-badge-row" style={{ marginTop: 10 }}>
                  <span className={`quality-pill${streamInfo.lossless ? " lossless" : ""}`}>
                    {streamInfo.source_label}
                  </span>
                </div>
              )}
              {bio ? (
                <div className="bio-block">
                  <p>{bio.summary}</p>
                  {bio.url && (
                    <a
                      className="bio-link"
                      href={bio.url}
                      target="_blank"
                      rel="noreferrer"
                    >
                      Read more on {bio.source}
                    </a>
                  )}
                </div>
              ) : (
                <p className="settings-desc" style={{ marginTop: 12 }}>
                  No editorial notes available for this track.
                </p>
              )}
            </div>
          ) : (
            <div className="empty-state">
              <p>Select a track to inspect audio details</p>
            </div>
          )}
        </div>
      )}
    </aside>
  );
};
