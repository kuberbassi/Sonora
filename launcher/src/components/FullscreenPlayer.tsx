import React, { useState } from "react";
import {
  ChevronDown,
  Download,
  Heart,
  ListPlus,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume2,
} from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { SonoraAudioEngine, formatDuration } from "../audio/AudioEngine";
import type { AppConfig, LyricsBundle, StreamPlaybackInfo, Track } from "../types";
import { BeautifulLyrics } from "./BeautifulLyrics";
import { CoverArt, upgradeThumbUrl } from "./CoverArt";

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
  engine: SonoraAudioEngine | null;
  streamInfo: StreamPlaybackInfo | null;
  lyrics: LyricsBundle | null;
  lyricsLoading: boolean;
  syncOffsetMs?: number;
  onSyncOffsetChange?: (ms: number) => void;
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
  onAddToPlaylist: () => void;
  onSeekSec: (sec: number) => void;
  onVolumeChange: (v: number) => void;
  onSelectQueueIndex: (idx: number) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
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
  engine,
  streamInfo,
  lyrics,
  lyricsLoading,
  syncOffsetMs,
  onSyncOffsetChange,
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
  onAddToPlaylist,
  onSeekSec,
  onVolumeChange,
  onSelectQueueIndex,
  onOpenArtist,
}) => {
  const [rightTab, setRightTab] = useState<"lyrics" | "cinema" | "queue">("lyrics");
  const heroArt = upgradeThumbUrl(song.thumbnail_url, 800);

  return (
    <div className="player-sheet">
      <div className="player-sheet-backdrop" aria-hidden="true">
        {heroArt && (
          <>
            <img className="backdrop-orb orb-a" src={heroArt} alt="" />
            <img className="backdrop-orb orb-b" src={heroArt} alt="" />
            <img className="backdrop-orb orb-c" src={heroArt} alt="" />
          </>
        )}
        <div className="backdrop-scrim" />
      </div>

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
            className={`seg-btn${rightTab === "cinema" ? " active" : ""}`}
            onClick={() => setRightTab("cinema")}
          >
            Cinema
          </button>
          <button
            type="button"
            className={`seg-btn${rightTab === "queue" ? " active" : ""}`}
            onClick={() => setRightTab("queue")}
          >
            Up next
          </button>
        </div>

        <div style={{ width: 32 }} />
      </div>

      {rightTab === "cinema" ? (
        <div className="cinema-stage">
          <div className="cinema-lyrics-wrap">
            <BeautifulLyrics
              lyrics={lyrics}
              loading={lyricsLoading}
              engine={engine}
              playing={playing}
              fallbackMs={currentSec * 1000}
              onSeekMs={(ms) => onSeekSec(ms / 1000)}
            />
          </div>
          <div className="cinema-mini-bar">
            <CoverArt
              src={song.thumbnail_url}
              videoId={song.id}
              fallbackArtist={song.artist}
              title={song.title}
              className="dock-cover"
              sizePx={240}
            />
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="dock-title">{song.title}</div>
              <div className="dock-artist">{song.artist}</div>
            </div>
            <div className="pane-controls">
              <button type="button" className="icon-btn" onClick={() => onStepQueue(-1)}>
                <SkipBack size={18} />
              </button>
              <button type="button" className="play-btn-md" onClick={onTogglePlay}>
                {playing ? (
                  <Pause size={17} fill="currentColor" />
                ) : (
                  <Play size={17} fill="currentColor" style={{ marginLeft: 2 }} />
                )}
              </button>
              <button type="button" className="icon-btn" onClick={() => onStepQueue(1)}>
                <SkipForward size={18} />
              </button>
            </div>
          </div>
        </div>
      ) : (
        <div className="player-sheet-grid">
          <div className="player-sheet-left">
            <CoverArt
              src={song.thumbnail_url}
              videoId={song.id}
              fallbackArtist={song.artist}
              title={song.title}
              className="player-sheet-cover"
              sizePx={800}
            />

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
                  {(streamInfo.sample_rate_hz || engine?.getSampleRateHz()) && (
                    <span className="quality-pill">
                      {Math.round((streamInfo.sample_rate_hz ?? engine?.getSampleRateHz() ?? 48000) / 1000)} kHz
                    </span>
                  )}
                  {config.dac_passthrough ? (
                    <span className="quality-pill lossless">DAC Bypass</span>
                  ) : config.spatial_mode !== "Off" ? (
                    <span className="quality-pill">
                      {config.spatial_mode === "DolbyStage" ? "Dolby Stage" : "Wide Stereo"}
                    </span>
                  ) : null}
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
                style={
                  {
                    "--pct": `${durationSec > 0 ? Math.min(100, (currentSec / durationSec) * 100) : 0}%`,
                  } as React.CSSProperties
                }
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
              <button
                type="button"
                className="icon-btn"
                onClick={() => onStepQueue(-1)}
                title="Previous"
              >
                <SkipBack size={22} />
              </button>
              <button
                type="button"
                className="play-btn-lg"
                onClick={onTogglePlay}
                title={playing ? "Pause" : "Play"}
              >
                {playing ? (
                  <Pause size={22} fill="currentColor" />
                ) : (
                  <Play size={22} fill="currentColor" style={{ marginLeft: 2 }} />
                )}
              </button>
              <button
                type="button"
                className="icon-btn"
                onClick={() => onStepQueue(1)}
                title="Next"
              >
                <SkipForward size={22} />
              </button>
              <button
                type="button"
                className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
                onClick={onCycleRepeat}
                title={`Repeat: ${repeatMode}`}
              >
                {repeatMode === "one" ? <Repeat1 size={18} /> : <Repeat size={18} />}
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
                  style={{ "--pct": `${volume}%` } as React.CSSProperties}
                  onChange={(e) => onVolumeChange(Number(e.target.value))}
                  className="volume-range"
                />
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={onAddToPlaylist}
                  title="Add to playlist"
                >
                  <ListPlus size={17} />
                </button>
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

          <div className="player-sheet-right">
            {rightTab === "lyrics" && (
              <BeautifulLyrics
                lyrics={lyrics}
                loading={lyricsLoading}
                engine={engine}
                playing={playing}
                fallbackMs={currentSec * 1000}
                syncOffsetMs={syncOffsetMs}
                onSyncOffsetChange={onSyncOffsetChange}
                onSeekMs={(ms) => onSeekSec(ms / 1000)}
              />
            )}

            {rightTab === "queue" && (
              <div className="full-queue-scroll">
                <div className="full-queue-heading">Up next · {queue.length} tracks</div>
                {queue.map((t, i) => (
                  <div
                    key={`${t.id}-fs-${i}`}
                    className={`queue-row full${i === queueIndex ? " active" : ""}`}
                    onClick={() => onSelectQueueIndex(i)}
                  >
                    <span className="track-idx">{i === queueIndex ? "▶" : i + 1}</span>
                    <CoverArt
                      src={t.thumbnail_url}
                      videoId={t.id}
                      fallbackArtist={t.artist}
                      title={t.title}
                      className="queue-art"
                      sizePx={180}
                    />
                    <div className="queue-meta">
                      <div className="track-title">{t.title}</div>
                      <div className="track-artist">{t.artist}</div>
                    </div>
                    <span className="track-dur">
                      {t.duration_text ||
                        (t.duration_ms ? formatDuration(Math.round(t.duration_ms / 1000)) : "")}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
