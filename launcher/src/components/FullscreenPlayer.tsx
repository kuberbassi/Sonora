import React, { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  Download,
  Heart,
  Pause,
  Play,
  Repeat,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Volume2,
} from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration } from "../audio/AudioEngine";
import type { AppConfig, LyricsBundle, StreamPlaybackInfo, Track } from "../types";
import { EqualizerPanel } from "./EqualizerPanel";

export const FullscreenPlayer: React.FC<{
  song: Track;
  playing: boolean;
  liked: boolean;
  downloaded: boolean;
  shuffled: boolean;
  repeatMode: "off" | "all" | "one";
  currentSec: number;
  durationSec: number;
  volume: number;
  streamInfo: StreamPlaybackInfo | null;
  lyrics: LyricsBundle | null;
  lyricsLoading: boolean;
  queue: Track[];
  queueIndex: number;
  config: AppConfig;
  onClose: () => void;
  onTogglePlay: () => void;
  onStepQueue: (delta: number) => void;
  onToggleShuffle: () => void;
  onCycleRepeat: () => void;
  onToggleLike: () => void;
  onDownload: () => void;
  onSeekSec: (sec: number) => void;
  onVolumeChange: (v: number) => void;
  onSelectQueueIndex: (idx: number) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
}> = ({
  song,
  playing,
  liked,
  downloaded,
  shuffled,
  repeatMode,
  currentSec,
  durationSec,
  volume,
  streamInfo,
  lyrics,
  lyricsLoading,
  queue,
  queueIndex,
  config,
  onClose,
  onTogglePlay,
  onStepQueue,
  onToggleShuffle,
  onCycleRepeat,
  onToggleLike,
  onDownload,
  onSeekSec,
  onVolumeChange,
  onSelectQueueIndex,
  onOpenArtist,
  onUpdateConfig,
}) => {
  const [rightTab, setRightTab] = useState<"lyrics" | "queue" | "eq">("lyrics");
  const activeRef = useRef<HTMLButtonElement | null>(null);
  const positionMs = currentSec * 1000;
  const synced = lyrics?.synced_lines ?? [];
  const activeIdx = synced.reduce((acc, line, idx) => (positionMs >= line.start_ms ? idx : acc), -1);

  useEffect(() => {
    if (rightTab === "lyrics" && activeRef.current) {
      activeRef.current.scrollIntoView({ behavior: "smooth", block: "center" });
    }
  }, [activeIdx, rightTab]);

  return (
    <div className="player-sheet">
      <div className="player-sheet-bg" />

      <div className="player-sheet-topbar">
        <button type="button" className="glass-circle-btn" onClick={onClose} title="Close">
          <ChevronDown size={18} />
        </button>

        <div className="seg-group">
          <button
            type="button"
            className={`seg-btn${rightTab === "lyrics" ? " active" : ""}`}
            onClick={() => setRightTab("lyrics")}
          >
            Lyrics
          </button>
          <button
            type="button"
            className={`seg-btn${rightTab === "queue" ? " active" : ""}`}
            onClick={() => setRightTab("queue")}
          >
            Up next
          </button>
          <button
            type="button"
            className={`seg-btn${rightTab === "eq" ? " active" : ""}`}
            onClick={() => setRightTab("eq")}
          >
            <SlidersHorizontal size={13} style={{ marginRight: 5 }} />
            Equalizer
          </button>
        </div>

        <div style={{ width: 34 }} />
      </div>

      <div className="player-sheet-grid">
        {/* Left: Artwork, Track Info & Transport */}
        <div className="player-sheet-left">
          {song.thumbnail_url ? (
            <img className="player-sheet-cover" src={song.thumbnail_url} alt="" />
          ) : (
            <div className="player-sheet-cover" />
          )}

          <div className="player-sheet-meta">
            <div className="player-sheet-title">{song.title}</div>
            <div className="player-sheet-artist">
              <ArtistLinks
                artist={song.artist}
                artistId={song.artist_id}
                onOpenArtist={(n, id) => {
                  onClose();
                  onOpenArtist(n, id);
                }}
              />
            </div>
            {streamInfo && (
              <div className="stream-badge-row" style={{ marginTop: 10 }}>
                <span className={`quality-pill${streamInfo.lossless ? " lossless" : ""}`}>
                  {streamInfo.source_label}
                </span>
              </div>
            )}
          </div>

          <div className="scrub-wrap">
            <input
              type="range"
              className="scrub-range"
              min={0}
              max={durationSec > 0 ? durationSec : 1}
              step={0.25}
              value={Math.min(currentSec, durationSec || 1)}
              onChange={(e) => onSeekSec(Number(e.target.value))}
            />
            <div className="scrub-times">
              <span>{formatDuration(currentSec)}</span>
              <span>{formatDuration(durationSec)}</span>
            </div>
          </div>

          <div className="pane-controls">
            <button
              type="button"
              className={`icon-btn${shuffled ? " lit" : ""}`}
              onClick={onToggleShuffle}
              title="Shuffle"
            >
              <Shuffle size={18} />
            </button>
            <button type="button" className="icon-btn" onClick={() => onStepQueue(-1)} title="Previous">
              <SkipBack size={22} />
            </button>
            <button type="button" className="play-btn-lg" onClick={onTogglePlay} title={playing ? "Pause" : "Play"}>
              {playing ? <Pause size={22} fill="currentColor" /> : <Play size={22} fill="currentColor" style={{ marginLeft: 2 }} />}
            </button>
            <button type="button" className="icon-btn" onClick={() => onStepQueue(1)} title="Next">
              <SkipForward size={22} />
            </button>
            <button
              type="button"
              className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
              onClick={onCycleRepeat}
              title={`Repeat: ${repeatMode}`}
            >
              <Repeat size={18} />
            </button>
          </div>

          <div className="player-sheet-footer-actions">
            <div className="volume-wrap">
              <Volume2 size={15} color="var(--text-secondary)" />
              <input
                type="range"
                min={0}
                max={100}
                value={volume}
                onChange={(e) => onVolumeChange(Number(e.target.value))}
                className="volume-range"
              />
            </div>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                type="button"
                className={`icon-btn${downloaded ? " lit" : ""}`}
                onClick={onDownload}
                title={downloaded ? "Downloaded" : "Download offline"}
              >
                <Download size={17} />
              </button>
              <button
                type="button"
                className={`icon-btn${liked ? " lit" : ""}`}
                onClick={onToggleLike}
                title={liked ? "Unlike" : "Like"}
              >
                <Heart size={18} fill={liked ? "currentColor" : "none"} />
              </button>
            </div>
          </div>
        </div>

        {/* Right: Lyrics / Up Next / Equalizer */}
        <div className="player-sheet-right">
          {rightTab === "lyrics" && (
            <div className="full-lyrics-scroll">
              {lyricsLoading ? (
                <div className="empty-state">Loading lyrics</div>
              ) : lyrics?.instrumental ? (
                <div className="empty-state">Instrumental track</div>
              ) : synced.length > 0 ? (
                <div className="full-lyrics-lines">
                  {synced.map((line, idx) => (
                    <button
                      key={`${line.start_ms}-${idx}`}
                      ref={idx === activeIdx ? activeRef : undefined}
                      type="button"
                      className={`full-lyric-line${idx === activeIdx ? " active" : idx < activeIdx ? " past" : ""}`}
                      onClick={() => onSeekSec(line.start_ms / 1000)}
                    >
                      {line.text || "♪"}
                    </button>
                  ))}
                </div>
              ) : lyrics?.plain_lyrics ? (
                <pre className="lyrics-plain" style={{ fontSize: 18, lineHeight: 1.8 }}>
                  {lyrics.plain_lyrics}
                </pre>
              ) : (
                <div className="empty-state">No lyrics found for this track</div>
              )}
            </div>
          )}

          {rightTab === "queue" && (
            <div className="full-lyrics-scroll">
              {queue.map((t, i) => (
                <div
                  key={`${t.id}-fs-${i}`}
                  className={`queue-row${i === queueIndex ? " active" : ""}`}
                  onClick={() => onSelectQueueIndex(i)}
                >
                  {t.thumbnail_url ? (
                    <img className="queue-art" src={t.thumbnail_url} alt="" />
                  ) : (
                    <div className="queue-art" />
                  )}
                  <div className="queue-meta">
                    <div className="track-title">{t.title}</div>
                    <div className="track-artist">{t.artist}</div>
                  </div>
                  <span className="track-dur">{t.duration_text ?? ""}</span>
                </div>
              ))}
            </div>
          )}

          {rightTab === "eq" && (
            <div className="full-lyrics-scroll">
              <EqualizerPanel config={config} onUpdateConfig={onUpdateConfig} />
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
