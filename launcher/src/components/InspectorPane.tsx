import React, { useEffect, useRef } from "react";
import { ArrowDown, ArrowUp, ListPlus, Mic2, Radio, Trash2, X } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import type { LyricsBundle, SongBio, StreamPlaybackInfo, Track } from "../types";

export type InspectorTab = "queue" | "lyrics" | "about";

export const InspectorPane: React.FC<{
  tab: InspectorTab;
  onTabChange: (t: InspectorTab) => void;
  onClose: () => void;
  queue: Track[];
  queueIndex: number;
  currentSong: Track | null;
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
}> = ({
  tab,
  onTabChange,
  onClose,
  queue,
  queueIndex,
  currentSong,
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
}) => {
  const activeLineRef = useRef<HTMLButtonElement | null>(null);

  const synced = lyrics?.synced_lines ?? [];
  const activeIdx = synced.reduce((acc, line, idx) => {
    return positionMs >= line.start_ms ? idx : acc;
  }, -1);

  useEffect(() => {
    if (tab === "lyrics" && activeLineRef.current) {
      activeLineRef.current.scrollIntoView({ behavior: "smooth", block: "center" });
    }
  }, [activeIdx, tab]);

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
                <button type="button" className="chip" onClick={onSaveQueuePlaylist} title="Save queue as playlist">
                  <ListPlus size={13} />
                  <span>Save</span>
                </button>
                <button type="button" className="chip" onClick={onClearQueue} title="Clear upcoming">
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
                  >
                    {t.thumbnail_url ? (
                      <img className="queue-art" src={t.thumbnail_url} alt="" />
                    ) : (
                      <div className="queue-art" />
                    )}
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
                        <button type="button" className="icon-btn" onClick={() => onMoveQueue(i, i - 1)}>
                          <ArrowUp size={13} />
                        </button>
                      )}
                      {i < queue.length - 1 && (
                        <button type="button" className="icon-btn" onClick={() => onMoveQueue(i, i + 1)}>
                          <ArrowDown size={13} />
                        </button>
                      )}
                      <button type="button" className="icon-btn" onClick={() => onRemoveQueue(i)}>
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
        <div className="inspector-body lyrics-scroll">
          {!currentSong ? (
            <div className="empty-state">
              <Mic2 size={20} />
              <p>Play a song to view synced lyrics</p>
            </div>
          ) : lyricsLoading ? (
            <div className="empty-state">
              <p>Loading lyrics</p>
            </div>
          ) : lyrics?.instrumental ? (
            <div className="empty-state">
              <p>Instrumental track</p>
            </div>
          ) : synced.length > 0 ? (
            <div className="lyrics-lines">
              {synced.map((line, idx) => (
                <button
                  key={`${line.start_ms}-${idx}`}
                  ref={idx === activeIdx ? activeLineRef : undefined}
                  type="button"
                  className={`lyric-line${idx === activeIdx ? " active" : idx < activeIdx ? " past" : ""}`}
                  onClick={() => onSeekMs(line.start_ms)}
                >
                  {line.text || "♪"}
                </button>
              ))}
            </div>
          ) : lyrics?.plain_lyrics ? (
            <pre className="lyrics-plain">{lyrics.plain_lyrics}</pre>
          ) : (
            <div className="empty-state">
              <p>No lyrics found for this track</p>
            </div>
          )}
        </div>
      )}

      {tab === "about" && (
        <div className="inspector-body">
          {currentSong ? (
            <div className="about-card">
              <div className="settings-title">{currentSong.title}</div>
              <div className="settings-desc" style={{ marginTop: 4 }}>
                <ArtistLinks
                  artist={currentSong.artist}
                  artistId={currentSong.artist_id}
                  onOpenArtist={onOpenArtist}
                />
              </div>
              {streamInfo && (
                <div className="stream-badge-row">
                  <span className={`quality-pill${streamInfo.lossless ? " lossless" : ""}`}>
                    {streamInfo.source_label}
                  </span>
                </div>
              )}
              {bio ? (
                <div className="bio-block">
                  <p>{bio.summary}</p>
                  {bio.url && (
                    <a className="bio-link" href={bio.url} target="_blank" rel="noreferrer">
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
