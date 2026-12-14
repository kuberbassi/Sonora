import React, { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  Download,
  Film,
  ListPlus,
  Music,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume2,
} from "lucide-react";
import { api } from "../api";
import { ArtistLinks } from "../ArtistLinks";
import { SonoraAudioEngine, formatDuration } from "../audio/AudioEngine";
import type { AppConfig, LyricsBundle, StreamPlaybackInfo, Track } from "../types";
import { Aurora } from "./Aurora";
import { BeautifulLyrics } from "./BeautifulLyrics";
import { CoverArt, upgradeThumbUrl } from "./CoverArt";
import { ElasticSlider } from "./ElasticSlider";
import { PulseHeart } from "./PulseHeart";
import { WarmTooltip } from "./WarmTooltip";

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
  auroraStops?: string[];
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
  auroraStops,
}) => {
  const [rightTab, setRightTab] = useState<"lyrics" | "cinema" | "queue">("lyrics");
  const [mediaMode, setMediaMode] = useState<"audio" | "video">("audio");
  const [videoInfo, setVideoInfo] = useState<StreamPlaybackInfo | null>(null);
  const [videoLoading, setVideoLoading] = useState(false);
  const [videoError, setVideoError] = useState<string | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const heroArt = upgradeThumbUrl(song.thumbnail_url, 800);

  useEffect(() => {
    if (mediaMode !== "video") {
      setVideoError(null);
      return;
    }
    let cancelled = false;
    setVideoLoading(true);
    setVideoError(null);
    setVideoInfo(null);
    api
      .resolveVideoInfo(song.id)
      .then((res) => {
        if (!cancelled) setVideoInfo(res);
      })
      .catch((e) => {
        if (!cancelled) setVideoError(String(e));
      })
      .finally(() => {
        if (!cancelled) setVideoLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [song.id, mediaMode]);

  useEffect(() => {
    const vid = videoRef.current;
    if (!vid || mediaMode !== "video" || !videoInfo) return;
    vid.playbackRate = config.playback_speed || 1.0;
    const targetSec = engine ? engine.getPreciseTimeMs() / 1000 : currentSec;
    if (Math.abs((vid.currentTime || 0) - targetSec) > 0.45 && Number.isFinite(targetSec)) {
      try {
        vid.currentTime = targetSec;
      } catch {
        // wait for metadata load
      }
    }
    if (playing) {
      vid.play().catch(() => {});
    } else {
      vid.pause();
    }
  }, [mediaMode, videoInfo, playing, currentSec, config.playback_speed, engine]);

  return (
    <div className="player-sheet">
      <div className="player-sheet-backdrop" aria-hidden="true">
        {heroArt && (
          <>
            <img className="backdrop-orb orb-a" src={heroArt} alt="" />
            <img className="backdrop-orb orb-b" src={heroArt} alt="" />
            <img className="backdrop-orb orb-c" src={heroArt} alt="" />
            <img className="backdrop-orb orb-d" src={heroArt} alt="" />
          </>
        )}
        <Aurora
          colorStops={auroraStops ?? ["#1f2937", "#3b82f6", "#0f172a"]}
          blend={0.62}
          amplitude={1.05}
          speed={0.48}
        />
        <div className="backdrop-aurora-wash" />
        <div className="backdrop-scrim" />
      </div>

      <div className="player-sheet-topbar">
        <WarmTooltip label="Collapse player" placement="bottom">
          <button
            type="button"
            className="glass-circle-btn"
            onClick={onClose}
            aria-label="Collapse player"
          >
            <ChevronDown size={18} />
          </button>
        </WarmTooltip>

        <div className="seg-group">
          <button
            type="button"
            className={`seg-btn${mediaMode === "audio" && rightTab === "lyrics" ? " active" : ""}`}
            onClick={() => {
              setMediaMode("audio");
              setRightTab("lyrics");
            }}
          >
            Lyrics
          </button>
          <button
            type="button"
            className={`seg-btn${mediaMode === "audio" && rightTab === "cinema" ? " active" : ""}`}
            onClick={() => {
              setMediaMode("audio");
              setRightTab("cinema");
            }}
          >
            Cinema
          </button>
          <button
            type="button"
            className={`seg-btn${mediaMode === "audio" && rightTab === "queue" ? " active" : ""}`}
            onClick={() => {
              setMediaMode("audio");
              setRightTab("queue");
            }}
          >
            Up next
          </button>
        </div>

        <div className="seg-group">
          <button
            type="button"
            className={`seg-btn${mediaMode === "audio" ? " active" : ""}`}
            onClick={() => setMediaMode("audio")}
          >
            <Music size={12} style={{ marginRight: 5 }} />
            Audio
          </button>
          <button
            type="button"
            className={`seg-btn${mediaMode === "video" ? " active" : ""}`}
            onClick={() => setMediaMode("video")}
          >
            <Film size={12} style={{ marginRight: 5 }} />
            Video
          </button>
        </div>
      </div>

      {mediaMode === "video" ? (
        <div className="fullscreen-video-stage">
          <div className="fullscreen-video-frame">
            {videoLoading ? (
              <div className="fullscreen-video-empty">
                <div className="loader-ring" />
                <span>Loading music video...</span>
              </div>
            ) : videoInfo ? (
              <video
                ref={videoRef}
                className="fullscreen-video-el"
                src={videoInfo.stream_url}
                muted
                playsInline
                autoPlay={playing}
                preload="auto"
                onLoadedMetadata={() => {
                  const vid = videoRef.current;
                  if (!vid) return;
                  const targetSec = engine ? engine.getPreciseTimeMs() / 1000 : currentSec;
                  if (Number.isFinite(targetSec) && targetSec > 0) {
                    try {
                      vid.currentTime = targetSec;
                    } catch {
                      // ignore seek before ready
                    }
                  }
                  vid.playbackRate = config.playback_speed || 1.0;
                  if (playing) vid.play().catch(() => {});
                }}
              />
            ) : (
              <div className="fullscreen-video-empty">
                <span>{videoError ? "Video stream unavailable for this track." : "No music video found for this track."}</span>
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={() => setMediaMode("audio")}
                >
                  Switch back to Audio
                </button>
              </div>
            )}
          </div>

          <div className="fullscreen-video-controls">
            <div className="fullscreen-video-meta">
              <CoverArt
                src={song.thumbnail_url}
                videoId={song.id}
                fallbackArtist={song.artist}
                title={song.title}
                className="dock-cover"
                sizePx={200}
              />
              <div style={{ minWidth: 0, flex: 1 }}>
                <div className="dock-title">{song.title}</div>
                <div className="dock-artist">
                  <ArtistLinks
                    artist={song.artist}
                    artistId={song.artist_id}
                    onOpenArtist={(n, id) => {
                      onClose();
                      onOpenArtist(n, id);
                    }}
                  />
                </div>
              </div>
              {videoInfo && (
                <span className="quality-pill">{videoInfo.source_label}</span>
              )}
            </div>

            <div className="scrub-wrap" style={{ flex: 1, maxWidth: 460 }}>
              <ElasticSlider
                ariaLabel="Playback position"
                min={0}
                max={durationSec > 0 ? durationSec : 1}
                step={0.25}
                value={Math.min(currentSec, durationSec || 1)}
                disabled={durationSec <= 0}
                onChange={onSeekSec}
              />
              <div className="scrub-times">
                <span>{formatDuration(currentSec)}</span>
                <span>{formatDuration(durationSec)}</span>
              </div>
            </div>

            <div className="pane-controls">
              <button type="button" className="icon-btn" onClick={() => onStepQueue(-1)} aria-label="Previous">
                <SkipBack size={18} />
              </button>
              <button type="button" className="play-btn-md" onClick={onTogglePlay} aria-label={playing ? "Pause" : "Play"}>
                {playing ? (
                  <Pause size={17} fill="currentColor" />
                ) : (
                  <Play size={17} fill="currentColor" style={{ marginLeft: 2 }} />
                )}
              </button>
              <button type="button" className="icon-btn" onClick={() => onStepQueue(1)} aria-label="Next">
                <SkipForward size={18} />
              </button>
              <PulseHeart liked={liked} onToggle={onToggleLike} size={17} compactInline label={liked ? "Unlike" : "Like"} />
            </div>
          </div>
        </div>
      ) : rightTab === "cinema" ? (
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
              <ElasticSlider
                ariaLabel="Playback position"
                min={0}
                max={durationSec > 0 ? durationSec : 1}
                step={0.25}
                value={Math.min(currentSec, durationSec || 1)}
                disabled={durationSec <= 0}
                onChange={onSeekSec}
              />
              <div className="scrub-times">
                <span>{formatDuration(currentSec)}</span>
                <span>{formatDuration(durationSec)}</span>
              </div>
            </div>

            <div className="pane-controls">
              <WarmTooltip label={shuffled ? "Disable shuffle" : "Shuffle"}>
                <button
                  type="button"
                  className={`icon-btn${shuffled ? " lit" : ""}`}
                  onClick={onToggleShuffle}
                  aria-label="Shuffle"
                >
                  <Shuffle size={18} />
                </button>
              </WarmTooltip>
              <WarmTooltip label="Previous">
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => onStepQueue(-1)}
                  aria-label="Previous"
                >
                  <SkipBack size={22} />
                </button>
              </WarmTooltip>
              <WarmTooltip label={playing ? "Pause" : "Play"}>
                <button
                  type="button"
                  className="play-btn-lg"
                  onClick={onTogglePlay}
                  aria-label={playing ? "Pause" : "Play"}
                >
                  {playing ? (
                    <Pause size={22} fill="currentColor" />
                  ) : (
                    <Play size={22} fill="currentColor" style={{ marginLeft: 2 }} />
                  )}
                </button>
              </WarmTooltip>
              <WarmTooltip label="Next">
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => onStepQueue(1)}
                  aria-label="Next"
                >
                  <SkipForward size={22} />
                </button>
              </WarmTooltip>
              <WarmTooltip label={`Repeat: ${repeatMode}`}>
                <button
                  type="button"
                  className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
                  onClick={onCycleRepeat}
                  aria-label={`Repeat: ${repeatMode}`}
                >
                  {repeatMode === "one" ? <Repeat1 size={18} /> : <Repeat size={18} />}
                </button>
              </WarmTooltip>
            </div>

            <div className="player-sheet-footer-actions">
              <div className="volume-wrap">
                <Volume2 size={15} color="var(--text-secondary)" />
                <ElasticSlider
                  ariaLabel="Volume"
                  min={0}
                  max={100}
                  step={1}
                  value={volume}
                  onChange={onVolumeChange}
                />
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <WarmTooltip label="Add to playlist">
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={onAddToPlaylist}
                    aria-label="Add to playlist"
                  >
                    <ListPlus size={17} />
                  </button>
                </WarmTooltip>
                <WarmTooltip label={downloaded ? "Downloaded" : "Download offline"}>
                  <button
                    type="button"
                    className={`icon-btn${downloaded ? " lit" : ""}`}
                    onClick={onDownload}
                    aria-label={downloaded ? "Downloaded" : "Download offline"}
                  >
                    <Download size={17} />
                  </button>
                </WarmTooltip>
                <WarmTooltip label={liked ? "Remove from Liked" : "Save to Liked"}>
                  <PulseHeart
                    liked={liked}
                    onToggle={onToggleLike}
                    size={18}
                    compactInline
                    label={liked ? "Unlike" : "Like"}
                  />
                </WarmTooltip>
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
