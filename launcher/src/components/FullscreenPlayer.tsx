import React, { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  Download,
  Film,
  Infinity as InfinityIcon,
  ListPlus,
  Mic2,
  Music,
  Repeat,
  Repeat1,
  Shuffle,
  Trash2,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import {
  LosslessWaveMark,
  TransportNextGlyph,
  TransportPauseGlyph,
  TransportPlayGlyph,
  TransportPrevGlyph,
} from "./TransportGlyphs";
import { api } from "../api";
import { SonoraMark } from "../SonoraMark";
import { ArtistLinks } from "../ArtistLinks";
import { SonoraAudioEngine, formatDuration } from "../audio/AudioEngine";
import type { AppConfig, LyricsBundle, StreamPlaybackInfo, Track } from "../types";
import { BeautifulLyrics } from "./BeautifulLyrics";
import { CoverArt, upgradeThumbUrl } from "./CoverArt";
import { ElasticSlider } from "./ElasticSlider";
import { FuseButton } from "./FuseButton";
import { HoldButton } from "./HoldButton";
import { PulseHeart } from "./PulseHeart";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";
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
  nativeAudioActive?: boolean;
  streamInfo: StreamPlaybackInfo | null;
  onOpenSignalPath?: () => void;
  lyrics: LyricsBundle | null;
  lyricsLoading: boolean;
  syncOffsetMs?: number;
  onSyncOffsetChange?: (ms: number) => void;
  queue: Track[];
  queueIndex: number;
  autoPlayRadio?: boolean;
  onToggleAutoPlay?: () => void;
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
  onToggleMute?: () => void;
  onSelectQueueIndex: (idx: number) => void;
  onRemoveQueueIndex?: (idx: number) => void;
  onClearQueue?: () => void;
  onSaveQueuePlaylist?: () => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  auroraStops?: string[];
  lightMode?: boolean;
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
  nativeAudioActive = false,
  streamInfo,
  onOpenSignalPath,
  lyrics,
  lyricsLoading,
  syncOffsetMs,
  onSyncOffsetChange,
  queue,
  queueIndex,
  autoPlayRadio = true,
  onToggleAutoPlay,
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
  onToggleMute,
  onSelectQueueIndex,
  onRemoveQueueIndex,
  onClearQueue,
  onSaveQueuePlaylist,
  onOpenArtist,
}) => {
  const [rightTab, setRightTab] = useState<"lyrics" | "queue" | "cinema">("lyrics");
  const [scrubPreviewSec, setScrubPreviewSec] = useState<number | null>(null);
  const displaySec = scrubPreviewSec ?? currentSec;
  const [lyricsEnabled, setLyricsEnabled] = useState(true);
  const [mediaMode, setMediaMode] = useState<"audio" | "video">("audio");
  const [videoInfo, setVideoInfo] = useState<StreamPlaybackInfo | null>(null);
  const [videoLoading, setVideoLoading] = useState(false);
  const [videoError, setVideoError] = useState<string | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);

  const hasVideoChoice = Boolean(song.is_video || song.queue_source === "video");
  const heroArt = upgradeThumbUrl(song.thumbnail_url, 800);

  // Reset back to audio mode cleanly whenever switching to a YTM catalogue track
  useEffect(() => {
    if (!hasVideoChoice && mediaMode === "video") {
      setMediaMode("audio");
    }
  }, [song.id, hasVideoChoice, mediaMode]);

  useEffect(() => {
    if (!hasVideoChoice || mediaMode !== "video") {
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
  }, [song.id, hasVideoChoice, mediaMode]);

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

  const rateHz = streamInfo?.sample_rate_hz ?? engine?.getSampleRateHz();
  const qualitySummary = streamInfo
    ? [
        streamInfo.source_label,
        rateHz ? `${Math.round(rateHz / 1000)} kHz` : null,
        config.dac_passthrough
          ? "Reference Bypass"
          : config.spatial_mode && config.spatial_mode !== "Off"
            ? config.spatial_mode === "DolbyStage" || config.spatial_mode === "BinauralStage"
              ? "Binaural Stage"
              : config.spatial_mode === "StudioSpace"
                ? "Studio Space"
                : config.spatial_mode === "ConcertHall"
                  ? "Concert Hall"
                  : config.spatial_mode === "Crossfeed"
                    ? "Crossfeed"
                    : "Wide Stereo"
            : null,
      ]
        .filter(Boolean)
        .join(" · ")
    : "";

  const nowPlayingTrack = queueIndex >= 0 && queueIndex < queue.length ? queue[queueIndex] : song;
  const upcomingTracks =
    queueIndex >= 0 ? queue.slice(queueIndex + 1).map((t, off) => ({ track: t, index: queueIndex + 1 + off })) : [];
  const earlierTracks =
    queueIndex > 0 ? queue.slice(0, queueIndex).map((t, idx) => ({ track: t, index: idx })) : [];

  const renderQueueRow = (t: Track, idx: number, isActive: boolean) => (
    <div
      key={`${t.id}-fs-${idx}`}
      className={`queue-row full${isActive ? " active" : ""}`}
      onClick={() => onSelectQueueIndex(idx)}
    >
      <span className="track-idx">{isActive ? "▶" : idx + 1}</span>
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
        <div className="track-artist" onClick={(e) => e.stopPropagation()}>
          <ArtistLinks
            artist={t.artist}
            artistId={t.artist_id}
            onOpenArtist={(n, id) => {
              onClose();
              onOpenArtist(n, id);
            }}
          />
        </div>
      </div>
      <span className="track-dur">
        {t.duration_text ||
          (t.duration_ms ? formatDuration(Math.round(t.duration_ms / 1000)) : "")}
      </span>
      {onRemoveQueueIndex && (
        <button
          type="button"
          className="icon-btn"
          aria-label="Remove from queue"
          onClick={(e) => {
            e.stopPropagation();
            onRemoveQueueIndex(idx);
          }}
        >
          <X size={14} />
        </button>
      )}
    </div>
  );

  return (
    <div className="player-sheet">
      <div className="player-sheet-backdrop" aria-hidden="true">
        {heroArt && <img className="backdrop-orb orb-a" src={heroArt} alt="" />}
        <div className="metal-stage-arc" />
        <div className="backdrop-scrim" />
      </div>

      <div className="player-sheet-topbar">
        <div className="player-sheet-topbar-left">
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
          <div className="fullscreen-brand"><SonoraMark size={24}/><span>Now playing</span></div>
        </div>

        <div className="player-sheet-topbar-center">
          <RubberSegment<"lyrics" | "queue" | "cinema">
            size="sm"
            aria-label="Fullscreen mode"
            value={rightTab}
            onChange={(next) => {
              setMediaMode("audio");
              setRightTab(next);
            }}
            items={[
              { value: "lyrics", label: "Lyrics" },
              { value: "queue", label: "Up next" },
              { value: "cinema", label: "Cinema" },
            ]}
          />
        </div>

        <div className="player-sheet-topbar-right">
          {rightTab === "lyrics" && !(hasVideoChoice && mediaMode === "video") && (
            <WarmTooltip label={lyricsEnabled ? "Turn off lyrics overlay" : "Show lyrics"} placement="bottom">
              <button
                type="button"
                className={`pill-btn glass-toggle${lyricsEnabled ? " lit" : ""}`}
                aria-pressed={lyricsEnabled}
                onClick={() => setLyricsEnabled((v) => !v)}
              >
                <Mic2 size={14} />
                <span>{lyricsEnabled ? "Lyrics On" : "Lyrics Off"}</span>
              </button>
            </WarmTooltip>
          )}
          {hasVideoChoice && (
            <RubberSegment<"audio" | "video">
              size="sm"
              aria-label="Media source"
              value={mediaMode}
              onChange={setMediaMode}
              items={[
                { value: "audio", label: "Audio", icon: <Music size={12} /> },
                { value: "video", label: "Video", icon: <Film size={12} /> },
              ]}
            />
          )}
        </div>
      </div>

      {hasVideoChoice && mediaMode === "video" ? (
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
                <span>
                  {videoError
                    ? "Video stream unavailable for this track."
                    : "No music video found for this track."}
                </span>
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
              {videoInfo && <span className="quality-pill">{videoInfo.source_label}</span>}
            </div>

            <div className="scrub-wrap" style={{ flex: 1, maxWidth: 460 }}>
              <ElasticSlider
                ariaLabel="Playback position"
                min={0}
                max={durationSec > 0 ? durationSec : 1}
                step={0.25}
                value={Math.min(currentSec, durationSec || 1)}
                disabled={durationSec <= 0}
                playing={playing}
                commitOnRelease
                onPreviewChange={setScrubPreviewSec}
                onChange={onSeekSec}
              />
              <div className="scrub-times">
                <span>{formatDuration(displaySec)}</span>
                {qualitySummary && (
                  <button
                    type="button"
                    className="scrub-quality-inline scrub-quality-btn"
                    style={{ cursor: onOpenSignalPath ? "pointer" : "default" }}
                    onClick={onOpenSignalPath}
                  >
                    {qualitySummary}
                  </button>
                )}
                <span>{formatDuration(durationSec)}</span>
              </div>
            </div>

            <div className="pane-controls">
              <button
                type="button"
                className={`icon-btn${shuffled ? " lit" : ""}`}
                aria-pressed={shuffled}
                onClick={onToggleShuffle}
                aria-label="Shuffle"
              >
                <Shuffle size={16} />
              </button>
              <button type="button" className="icon-btn" onClick={() => onStepQueue(-1)} aria-label="Previous">
                <TransportPrevGlyph size={19} />
              </button>
              <button type="button" className="play-btn-bare" onClick={onTogglePlay} aria-label={playing ? "Pause" : "Play"}>
                {playing ? (
                  <TransportPauseGlyph size={21} />
                ) : (
                  <TransportPlayGlyph size={21} />
                )}
              </button>
              <button type="button" className="icon-btn" onClick={() => onStepQueue(1)} aria-label="Next">
                <TransportNextGlyph size={19} />
              </button>
              <button
                type="button"
                className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
                aria-pressed={repeatMode !== "off"}
                onClick={onCycleRepeat}
                aria-label={`Repeat: ${repeatMode}`}
              >
                {repeatMode === "one" ? <Repeat1 size={16} /> : <Repeat size={16} />}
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
              nativeActive={nativeAudioActive}
              playbackRate={config.playback_speed || 1}
              playing={playing}
              fallbackMs={currentSec * 1000}
              syncOffsetMs={syncOffsetMs}
              onSyncOffsetChange={onSyncOffsetChange}
              onSeekMs={(ms) => onSeekSec(ms / 1000)}
            />
          </div>
          <div className="cinema-mini-bar">
            <div className="cinema-scrub-tier">
              <div className="scrub-wrap">
                <ElasticSlider
                  ariaLabel="Playback position"
                  min={0}
                  max={durationSec > 0 ? durationSec : 1}
                  step={0.25}
                  value={Math.min(currentSec, durationSec || 1)}
                  disabled={durationSec <= 0}
                  playing={playing}
                  commitOnRelease
                  onPreviewChange={setScrubPreviewSec}
                  onChange={onSeekSec}
                />
                <div className="scrub-times">
                  <span>{formatDuration(displaySec)}</span>
                  {qualitySummary && (
                    <button
                      type="button"
                      className="scrub-quality-inline scrub-quality-btn"
                      style={{ cursor: onOpenSignalPath ? "pointer" : "default" }}
                      onClick={onOpenSignalPath}
                    >
                      {qualitySummary}
                    </button>
                  )}
                  <span>{formatDuration(durationSec)}</span>
                </div>
              </div>
            </div>
            <div className="cinema-bottom-tier">
              <div className="cinema-song-cell">
                <CoverArt
                  src={song.thumbnail_url}
                  videoId={song.id}
                  fallbackArtist={song.artist}
                  title={song.title}
                  className="dock-cover"
                  sizePx={240}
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
                <PulseHeart liked={liked} onToggle={onToggleLike} size={17} compactInline label={liked ? "Unlike" : "Like"} />
              </div>
              <div className="pane-controls">
                <button
                  type="button"
                  className={`icon-btn${shuffled ? " lit" : ""}`}
                  aria-pressed={shuffled}
                  onClick={onToggleShuffle}
                  aria-label="Shuffle"
                >
                  <Shuffle size={16} />
                </button>
                <button type="button" className="icon-btn" onClick={() => onStepQueue(-1)} aria-label="Previous">
                  <TransportPrevGlyph size={19} />
                </button>
                <button type="button" className="play-btn-bare" onClick={onTogglePlay} aria-label={playing ? "Pause" : "Play"}>
                  {playing ? (
                    <TransportPauseGlyph size={21} />
                  ) : (
                    <TransportPlayGlyph size={21} />
                  )}
                </button>
                <button type="button" className="icon-btn" onClick={() => onStepQueue(1)} aria-label="Next">
                  <TransportNextGlyph size={19} />
                </button>
                <button
                  type="button"
                  className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
                  aria-pressed={repeatMode !== "off"}
                  onClick={onCycleRepeat}
                  aria-label={`Repeat: ${repeatMode}`}
                >
                  {repeatMode === "one" ? <Repeat1 size={16} /> : <Repeat size={16} />}
                </button>
              </div>
              <div className="cinema-right-cell">
                <div className="volume-wrap" style={{ width: 120 }}>
                  <button
                    type="button"
                    className={`icon-btn${volume === 0 ? " lit" : ""}`}
                    aria-pressed={volume === 0}
                    onClick={onToggleMute}
                    aria-label={volume === 0 ? "Unmute" : "Mute"}
                  >
                    {volume === 0 ? <VolumeX size={15} /> : <Volume2 size={15} />}
                  </button>
                  <ElasticSlider
                    ariaLabel="Volume"
                    min={0}
                    max={100}
                    step={1}
                    value={volume}
                    onChange={onVolumeChange}
                  />
                </div>
                {onToggleAutoPlay && (
                  <button
                    type="button"
                    className={`icon-btn${autoPlayRadio ? " lit" : ""}`}
                    aria-pressed={autoPlayRadio}
                    onClick={onToggleAutoPlay}
                    aria-label="AutoPlay"
                  >
                    <InfinityIcon size={16} />
                  </button>
                )}
              </div>
            </div>
          </div>
        </div>
      ) : (
        <div className={`player-sheet-grid${rightTab === "lyrics" && !lyricsEnabled ? " is-showcase" : ""}`}>
          <div className="player-sheet-left">
            <CoverArt
              src={song.thumbnail_url}
              videoId={song.id}
              fallbackArtist={song.artist}
              title={song.title}
              className="player-sheet-cover"
              sizePx={800}
            />

            <div className="player-sheet-head-row">
              <div className="player-sheet-meta">
                <div className="player-sheet-title-line">
                  <div className="player-sheet-title" title={song.title}>
                    {song.title}
                  </div>
                  {streamInfo && (
                    <button
                      type="button"
                      className={`audio-tier-tag${streamInfo.lossless ? " is-lossless" : ""}`}
                      onClick={onOpenSignalPath}
                      title="Inspect audio signal path"
                    >
                      {streamInfo.lossless && <LosslessWaveMark size={11} />}
                      <span>
                        {streamInfo.lossless
                          ? "Lossless"
                          : streamInfo.offline
                            ? "Offline"
                            : "Hi-Res"}
                      </span>
                    </button>
                  )}
                </div>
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
              </div>
              <div className="player-sheet-quick-actions">
                <WarmTooltip label={liked ? "Remove from Liked" : "Save to Liked"}>
                  <PulseHeart
                    liked={liked}
                    onToggle={onToggleLike}
                    size={18}
                    compactInline
                    label={liked ? "Unlike" : "Like"}
                  />
                </WarmTooltip>
                <WarmTooltip label={downloaded ? "Downloaded" : "Download offline"}>
                  <button
                    type="button"
                    className={`icon-btn${downloaded ? " lit" : ""}`}
                    aria-pressed={downloaded}
                    onClick={onDownload}
                    aria-label={downloaded ? "Downloaded" : "Download offline"}
                  >
                    <Download size={16} />
                  </button>
                </WarmTooltip>
                <WarmTooltip label="Add to playlist">
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={onAddToPlaylist}
                    aria-label="Add to playlist"
                  >
                    <ListPlus size={16} />
                  </button>
                </WarmTooltip>
              </div>
            </div>

            <div className="scrub-wrap">
              <ElasticSlider
                ariaLabel="Playback position"
                min={0}
                max={durationSec > 0 ? durationSec : 1}
                step={0.25}
                value={Math.min(currentSec, durationSec || 1)}
                disabled={durationSec <= 0}
                playing={playing}
                commitOnRelease
                onPreviewChange={setScrubPreviewSec}
                onChange={onSeekSec}
              />
              <div className="scrub-times">
                <span>{formatDuration(displaySec)}</span>
                {qualitySummary && (
                  <button
                    type="button"
                    className="scrub-quality-inline scrub-quality-btn"
                    style={{ cursor: onOpenSignalPath ? "pointer" : "default" }}
                    onClick={onOpenSignalPath}
                  >
                    {qualitySummary}
                  </button>
                )}
                <span>{formatDuration(durationSec)}</span>
              </div>
            </div>

            <div className="player-sheet-transport-centered">
              <WarmTooltip label={shuffled ? "Disable shuffle" : "Shuffle"}>
                <button
                  type="button"
                  className={`icon-btn${shuffled ? " lit" : ""}`}
                  aria-pressed={shuffled}
                  onClick={onToggleShuffle}
                  aria-label="Shuffle"
                >
                  <Shuffle size={17} />
                </button>
              </WarmTooltip>
              <WarmTooltip label="Previous">
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => onStepQueue(-1)}
                  aria-label="Previous"
                >
                  <TransportPrevGlyph size={24} />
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
                    <TransportPauseGlyph size={25} />
                  ) : (
                    <TransportPlayGlyph size={25} />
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
                  <TransportNextGlyph size={24} />
                </button>
              </WarmTooltip>
              <WarmTooltip label={`Repeat: ${repeatMode}`}>
                <button
                  type="button"
                  className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`}
                  aria-pressed={repeatMode !== "off"}
                  onClick={onCycleRepeat}
                  aria-label={`Repeat: ${repeatMode}`}
                >
                  {repeatMode === "one" ? <Repeat1 size={17} /> : <Repeat size={17} />}
                </button>
              </WarmTooltip>
            </div>

            <div className="player-sheet-footer-row">
              <div className="volume-wrap" style={{ width: 164 }}>
                <WarmTooltip label={volume === 0 ? "Unmute" : "Mute"}>
                  <button
                    type="button"
                    className={`icon-btn${volume === 0 ? " lit" : ""}`}
                    aria-pressed={volume === 0}
                    onClick={onToggleMute}
                    aria-label={volume === 0 ? "Unmute" : "Mute"}
                  >
                    {volume === 0 ? <VolumeX size={16} /> : <Volume2 size={16} />}
                  </button>
                </WarmTooltip>
                <ElasticSlider
                  ariaLabel="Volume"
                  min={0}
                  max={100}
                  step={0.5}
                  wheelControl
                  formatValueBubble={(v) => `${Math.round(v)}%`}
                  value={volume}
                  onChange={onVolumeChange}
                />
              </div>

              <div className="player-sheet-capsule">
                {onToggleAutoPlay && (
                  <WarmTooltip label={autoPlayRadio ? "AutoPlay on" : "AutoPlay off"}>
                    <button
                      type="button"
                      className={`icon-btn${autoPlayRadio ? " lit" : ""}`}
                      aria-pressed={autoPlayRadio}
                      onClick={onToggleAutoPlay}
                      aria-label="AutoPlay"
                    >
                      <InfinityIcon size={16} />
                    </button>
                  </WarmTooltip>
                )}
              </div>
            </div>
          </div>

          {!(rightTab === "lyrics" && !lyricsEnabled) && (
            <div className="player-sheet-right">
              {rightTab === "lyrics" && (
                <BeautifulLyrics
                  lyrics={lyrics}
                  loading={lyricsLoading}
                  engine={engine}
                  nativeActive={nativeAudioActive}
              playbackRate={config.playback_speed || 1}
                  playing={playing}
                  fallbackMs={currentSec * 1000}
                  syncOffsetMs={syncOffsetMs}
                  onSyncOffsetChange={onSyncOffsetChange}
                  onSeekMs={(ms) => onSeekSec(ms / 1000)}
                />
              )}

              {rightTab === "queue" && (
                <div className="full-queue-shell">
                  <div className="full-queue-header">
                    <div className="full-queue-title">Queue</div>
                    {queue.length > 0 && (
                      <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                        {onSaveQueuePlaylist && (
                          <FuseButton
                            size="md"
                            radius={10}
                            label="Save"
                            doneLabel="Saved"
                            icon={<ListPlus size={14} />}
                            undoWindow={2000}
                            onCommit={onSaveQueuePlaylist}
                          />
                        )}
                        {onClearQueue && (
                          <HoldButton
                            size="md"
                            radius={10}
                            holdTime={550}
                            doneLabel="Cleared"
                            icon={<Trash2 size={14} />}
                            onHold={onClearQueue}
                          >
                            Clear
                          </HoldButton>
                        )}
                      </div>
                    )}
                  </div>

                  <div className="full-queue-scroll">
                    <div className="full-queue-section-label">Now playing</div>
                    {renderQueueRow(nowPlayingTrack, Math.max(0, queueIndex), true)}

                    {onToggleAutoPlay && (
                      <div className="full-queue-autoplay-card">
                        <div className="full-queue-autoplay-left">
                          <div className="full-queue-autoplay-icon">
                            <InfinityIcon size={18} />
                          </div>
                          <div style={{ minWidth: 0 }}>
                            <div className="settings-title">AutoPlay</div>
                            <div className="settings-desc">Similar music, selected to play next</div>
                          </div>
                        </div>
                        <SquishSwitch
                          checked={autoPlayRadio}
                          onChange={() => onToggleAutoPlay()}
                          width={44}
                          height={24}
                          ariaLabel="AutoPlay similar music"
                        />
                      </div>
                    )}

                    {upcomingTracks.length > 0 && (
                      <>
                        <div className="full-queue-section-label">Next up · {upcomingTracks.length}</div>
                        {upcomingTracks.map(({ track, index }) => renderQueueRow(track, index, false))}
                      </>
                    )}

                    {earlierTracks.length > 0 && (
                      <>
                        <div className="full-queue-section-label">Earlier · {earlierTracks.length}</div>
                        {earlierTracks.map(({ track, index }) => renderQueueRow(track, index, false))}
                      </>
                    )}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
