import React, { useEffect, useRef, useState } from "react";
import { motion, useReducedMotion } from "motion/react";
import {
  ChevronDown,
  Download,
  Film,
  GripVertical,
  Infinity as InfinityIcon,
  ListPlus,
  Mic2,
  Music,
  RefreshCw,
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
  WaveformBars,
} from "./TransportGlyphs";
import { api } from "../api";
import { SonoraMark } from "../SonoraMark";
import { ArtistLinks } from "../ArtistLinks";
import { SonoraAudioEngine, formatDuration } from "../audio/AudioEngine";
import type { AppConfig, LyricsBundle, StreamPlaybackInfo, Track } from "../types";
import { BeautifulLyrics, LyricsTranslationPicker } from "./BeautifulLyrics";
import { CoverArt, upgradeThumbUrl } from "./CoverArt";
import { ElasticSlider } from "./ElasticSlider";
import { PulseHeart } from "./PulseHeart";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";
import { WarmTooltip } from "./WarmTooltip";

export const FullscreenPlayer: React.FC<{
  song: Track;
  playing: boolean;
  buffering?: boolean;
  playbackFailed?: boolean;
  liked: boolean;
  downloaded: boolean;
  shuffled: boolean;
  repeatMode: "off" | "all" | "one";
  currentSec: number;
  durationSec: number;
  volume: number;
  muted?: boolean;
  engine: SonoraAudioEngine | null;
  nativeAudioActive?: boolean;
  streamInfo: StreamPlaybackInfo | null;
  onOpenSignalPath?: () => void;
  lyrics: LyricsBundle | null;
  lyricsLoading: boolean;
  clockReady: boolean;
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
  onMoveQueueIndex?: (from: number, to: number) => void;
  onClearQueue?: () => void;
  onSaveQueuePlaylist?: () => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  auroraStops?: string[];
  lightMode?: boolean;
}> = ({
  song,
  playing,
  buffering = false,
  playbackFailed = false,
  liked,
  downloaded,
  shuffled,
  repeatMode,
  currentSec,
  durationSec,
  volume,
  muted,
  engine,
  nativeAudioActive = false,
  streamInfo,
  onOpenSignalPath,
  lyrics,
  lyricsLoading,
  clockReady,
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
  onMoveQueueIndex,
  onClearQueue,
  onSaveQueuePlaylist,
  onOpenArtist,
}) => {
  const reduceMotion = useReducedMotion();
  const [dragFromIdx, setDragFromIdx] = useState<number | null>(null);
  const [dragOverIdx, setDragOverIdx] = useState<number | null>(null);
  const [selectedQueueRow, setSelectedQueueRow] = useState<string | null>(null);
  const [rightTab, setRightTab] = useState<"lyrics" | "queue" | "cinema">("lyrics");
  const [scrubPreviewSec, setScrubPreviewSec] = useState<number | null>(null);
  const displaySec = scrubPreviewSec ?? currentSec;
  const [lyricsEnabled, setLyricsEnabled] = useState(true);
  const [translationTarget, setTranslationTarget] = useState(() => localStorage.getItem("sonora:lyrics-translation") || "");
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
    const targetSec = nativeAudioActive ? currentSec : engine ? engine.getPreciseTimeMs() / 1000 : currentSec;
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
  }, [mediaMode, videoInfo, playing, currentSec, config.playback_speed, engine, nativeAudioActive]);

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
      key={t.queue_item_id ?? `${t.id}-fs-${idx}`}
      data-fs-queue-idx={isActive ? undefined : idx}
      tabIndex={0}
      className={`queue-row full${isActive ? " active" : ""}${selectedQueueRow === String(t.queue_item_id ?? `${idx}:${t.id}`) ? " is-selected" : ""}${dragFromIdx === idx ? " is-dragging" : ""}${dragOverIdx === idx ? " is-drop-target" : ""}`}
      onClick={() => setSelectedQueueRow(String(t.queue_item_id ?? `${idx}:${t.id}`))}
      onDoubleClick={(e) => { if (!(e.target as HTMLElement).closest("button, a")) onSelectQueueIndex(idx); }}
      onKeyDown={(e) => { if (e.target === e.currentTarget && e.key === "Enter") { e.preventDefault(); onSelectQueueIndex(idx); } }}
    >
      {!isActive && onMoveQueueIndex ? (
        <span
          className="queue-drag-handle"
          title="Drag to reorder"
          onClick={(e) => e.stopPropagation()}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            e.stopPropagation();
            const handle = e.currentTarget;
            handle.setPointerCapture(e.pointerId);
            let over: number | null = idx;
            setDragFromIdx(idx);
            setDragOverIdx(idx);
            const onMove = (ev: PointerEvent) => {
              const hit = document.elementFromPoint(ev.clientX, ev.clientY)?.closest<HTMLElement>("[data-fs-queue-idx]");
              const nextIdx = hit?.dataset.fsQueueIdx !== undefined ? Number(hit.dataset.fsQueueIdx) : null;
              over = nextIdx !== null && Number.isFinite(nextIdx) ? nextIdx : null;
              setDragOverIdx(over);
            };
            const finish = () => {
              handle.removeEventListener("pointermove", onMove);
              handle.removeEventListener("pointerup", finish);
              handle.removeEventListener("pointercancel", finish);
              if (over !== null && over !== idx && over !== queueIndex) {
                onMoveQueueIndex(idx, over);
              }
              setDragFromIdx(null);
              setDragOverIdx(null);
            };
            handle.addEventListener("pointermove", onMove);
            handle.addEventListener("pointerup", finish);
            handle.addEventListener("pointercancel", finish);
          }}
        >
          <GripVertical size={14} />
        </span>
      ) : (
        <span className="track-idx">{isActive ? <WaveformBars playing={playing} size="sm"/> : idx + 1}</span>
      )}
      <CoverArt
        src={t.thumbnail_url}
        videoId={t.id}
        fallbackArtist={t.artist}
        title={t.title}
        className="queue-art"
        sizePx={96}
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
      {onRemoveQueueIndex && !isActive && (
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

  const hasLyrics = Boolean(lyrics && !lyrics.instrumental && (lyrics.synced_lines.length || lyrics.plain_lyrics?.trim()));
  useEffect(() => {
    if (!lyricsLoading && !hasLyrics && rightTab === "cinema") setRightTab("lyrics");
  }, [hasLyrics, lyricsLoading, rightTab]);
  const showingVideo = rightTab === "lyrics" && hasVideoChoice && mediaMode === "video";
  const showcase = !showingVideo && rightTab === "lyrics" && (!lyricsEnabled || (!hasLyrics && !lyricsLoading));
  const cinema = !showingVideo && rightTab === "cinema";
  const lyricPlayer = <BeautifulLyrics trackKey={song.id} durationMs={durationSec > 0 ? durationSec * 1000 : undefined} lyrics={lyrics} loading={lyricsLoading} clockReady={clockReady} engine={engine} nativeActive={nativeAudioActive}
    playing={playing} playbackRate={config.playback_speed || 1} fallbackMs={currentSec * 1000} translationTarget={translationTarget} onSeekMs={(ms) => onSeekSec(ms / 1000)} />;
  const artistLinks = <ArtistLinks artist={song.artist} artistId={song.artist_id} onOpenArtist={(name, id) => { onClose(); onOpenArtist(name, id); }} />;
  const trackActions = <div className="stage-track-actions">
    <WarmTooltip label={liked ? "Remove from Liked" : "Save to Liked"}><PulseHeart liked={liked} onToggle={onToggleLike} size={20} compactInline label={liked ? "Unlike" : "Like"} /></WarmTooltip>
    <WarmTooltip label="Add to playlist"><button type="button" className="glass-circle-btn" onClick={onAddToPlaylist} aria-label="Add to playlist"><ListPlus size={19}/></button></WarmTooltip>
    <WarmTooltip label={downloaded ? "Downloaded" : "Download offline"}><button type="button" className={`glass-circle-btn${downloaded ? " active" : ""}`} onClick={onDownload} aria-label="Download offline"><Download size={19}/></button></WarmTooltip>
    {streamInfo && <button type="button" className={`audio-tier-tag${streamInfo.lossless ? " is-lossless" : ""}`} onClick={onOpenSignalPath} aria-label="Inspect audio signal path">{streamInfo.lossless && <LosslessWaveMark size={12}/>} {streamInfo.lossless ? "Lossless" : streamInfo.offline ? "Offline" : streamInfo.source_label.startsWith("LIVE") || streamInfo.mime_type.toLowerCase().includes("mpegurl") ? "Live" : "Hi-Res"}</button>}
  </div>;

  return (
    <motion.div className={`player-sheet immersive-player${showcase ? " is-tv" : ""}${cinema ? " is-cinema" : ""}`}
      initial={reduceMotion ? false : { opacity: 0, scale: .98 }} animate={{ opacity: 1, scale: 1 }} exit={reduceMotion ? { opacity: 1 } : { opacity: 0, scale: .98 }}
      transition={{ duration: reduceMotion ? 0 : .26, ease: [.22, 1, .36, 1] }}>
      <div className="player-sheet-backdrop" aria-hidden="true">
        {heroArt && (
          <React.Fragment key={heroArt}>
            <img className="backdrop-orb orb-a" src={heroArt} alt="" />
            <img className="backdrop-orb orb-b" src={heroArt} alt="" />
            <img className="backdrop-orb orb-c" src={heroArt} alt="" />
          </React.Fragment>
        )}
        <div className="backdrop-scrim" />
      </div>
      <div className="player-sheet-topbar">
        <div className="player-sheet-topbar-left">
          <WarmTooltip label="Collapse player" placement="bottom"><button type="button" className="glass-circle-btn" onClick={onClose} aria-label="Collapse player"><ChevronDown size={20}/></button></WarmTooltip>
          <div className="fullscreen-brand"><SonoraMark size={24}/><span>Sonora</span></div>
        </div>
        <div className="player-sheet-topbar-center">
          <RubberSegment<"lyrics" | "queue" | "cinema"> size="sm" aria-label="Fullscreen mode" value={rightTab} onChange={(next) => { setMediaMode("audio"); setRightTab(next);  }} items={[{ value: "lyrics", label: "Now playing" }, { value: "queue", label: "Up next" }, ...(hasLyrics || lyricsLoading ? [{ value: "cinema" as const, label: "Cinema" }] : [])]}/>
        </div>
        <div className="player-sheet-topbar-right">
          {!showingVideo && hasLyrics && (cinema || (rightTab === "lyrics" && lyricsEnabled)) && <LyricsTranslationPicker target={translationTarget} onChange={setTranslationTarget}/>}
          {rightTab === "lyrics" && !showingVideo && hasLyrics && <WarmTooltip label={lyricsEnabled ? "Hide lyrics" : "Show lyrics"} placement="bottom"><button type="button" className={`glass-circle-btn${lyricsEnabled ? " active" : ""}`} aria-label={lyricsEnabled ? "Hide lyrics" : "Show lyrics"} aria-pressed={lyricsEnabled} onClick={() => setLyricsEnabled(v => !v)}><Mic2 size={19}/></button></WarmTooltip>}
          {rightTab === "lyrics" && hasVideoChoice && <RubberSegment<"audio" | "video"> size="sm" aria-label="Media source" value={mediaMode} onChange={setMediaMode} items={[{value:"audio",label:"Audio",icon:<Music size={14}/>},{value:"video",label:"Video",icon:<Film size={14}/>}]} />}
        </div>
      </div>
      <div className={`immersive-stage${showingVideo ? " video-stage" : cinema ? " cinema-layout" : showcase ? " tv-layout" : " split-layout"}`}>
        {showingVideo ? <div className="immersive-video">
          {videoLoading ? <div className="fullscreen-video-empty"><div className="loader-ring"/><span>Loading music video</span></div> : videoInfo ? <video ref={videoRef} className="fullscreen-video-el" src={videoInfo.stream_url} muted playsInline autoPlay={playing} preload="metadata" onLoadedMetadata={() => { const video = videoRef.current; if (!video) return; video.currentTime = nativeAudioActive ? currentSec : engine ? engine.getPreciseTimeMs()/1000 : currentSec; video.playbackRate = config.playback_speed || 1; if (playing) void video.play().catch(() => {}); }} /> : <div className="fullscreen-video-empty"><span>{videoError ? "Video unavailable for this track" : "No music video found"}</span><button type="button" className="pill-btn primary" onClick={() => setMediaMode("audio")}>Switch to audio</button></div>}
        </div> : cinema ? <div className="cinema-lyric-stage">{lyricPlayer}</div> : <>
          <div className="immersive-cover-stage">
            <CoverArt src={song.thumbnail_url} videoId={song.id} fallbackArtist={song.artist} title={song.title} className="player-sheet-cover" sizePx={900}/>
            <div className="immersive-track-details">
              {showcase && <span className="tv-eyebrow">Now playing</span>}
              <div className="immersive-track-title" title={song.title}>{song.title}</div><div className="immersive-track-artist">{artistLinks}</div>{trackActions}
              {showcase && upcomingTracks[0] && <div className="tv-next"><span>Up next</span><button type="button" onClick={() => onSelectQueueIndex(upcomingTracks[0].index)} title="Play next track"><CoverArt src={upcomingTracks[0].track.thumbnail_url} title={upcomingTracks[0].track.title} sizePx={180}/><div><strong>{upcomingTracks[0].track.title}</strong><span>{upcomingTracks[0].track.artist}</span></div><TransportPlayGlyph size={20}/></button></div>}
            </div>
          </div>
          {!showcase && <div className={`immersive-content${rightTab === "queue" ? " immersive-queue" : " immersive-lyrics"}`}>
            {rightTab === "lyrics" ? lyricPlayer : <div className="full-queue-shell">
              <div className="full-queue-header"><div className="full-queue-title">Up next</div><div className="queue-actions-bar">
                {onToggleAutoPlay && (
                  <span className="autoplay-toggle-wrap" title="AutoPlay similar music">
                    <InfinityIcon size={16} className={autoPlayRadio ? "is-active" : undefined} aria-hidden="true" />
                    <SquishSwitch checked={autoPlayRadio} onChange={onToggleAutoPlay} label="" width={38} height={20} ariaLabel="AutoPlay similar music"/>
                  </span>
                )}
                {queue.length > 0 && onSaveQueuePlaylist && <button type="button" className="icon-btn queue-action-icon-btn" title="Save queue as playlist" aria-label="Save queue as playlist" onClick={onSaveQueuePlaylist}><ListPlus size={16}/></button>}
                {queue.length > 0 && onClearQueue && <button type="button" className="icon-btn queue-action-icon-btn is-danger" title="Clear queue" aria-label="Clear queue" onClick={onClearQueue}><Trash2 size={15}/></button>}
              </div></div>
              <div className="full-queue-scroll"><div className="full-queue-section-label">Now playing</div>{renderQueueRow(nowPlayingTrack, Math.max(0, queueIndex), true)}
                {upcomingTracks.length > 0 && <><div className="full-queue-section-label">Next up &middot; {upcomingTracks.length}</div>{upcomingTracks.slice(0, 48).map(({track,index})=>renderQueueRow(track,index,false))}</>}
                {earlierTracks.length > 0 && <><div className="full-queue-section-label">Earlier &middot; {earlierTracks.length}</div>{earlierTracks.slice(-16).map(({track,index})=>renderQueueRow(track,index,false))}</>}
              </div>
            </div>}
          </div>}
        </>}
      </div>
      <footer className="immersive-transport">
        {(cinema || showingVideo) && <div className="immersive-transport-track"><strong>{song.title}</strong><span>{song.artist}</span></div>}
        <div className="immersive-transport-quality">
          {qualitySummary && <WarmTooltip label={qualitySummary}><button className="icon-btn" type="button" onClick={onOpenSignalPath} aria-label="Inspect audio signal path"><LosslessWaveMark size={19}/></button></WarmTooltip>}
        </div>
          <div className="dock-transport">
            <WarmTooltip label="Shuffle"><button type="button" className={`icon-btn${shuffled ? " lit" : ""}`} aria-label="Shuffle" aria-pressed={shuffled} onClick={onToggleShuffle}><Shuffle size={17}/></button></WarmTooltip>
            <WarmTooltip label="Previous"><button type="button" className="dock-transport-glyph-btn" aria-label="Previous" onClick={()=>onStepQueue(-1)}><TransportPrevGlyph size={21}/></button></WarmTooltip>
            <WarmTooltip label={buffering ? "Buffering, pause" : playbackFailed ? "Retry playback" : playing ? "Pause" : "Play"}><button type="button" className={`dock-transport-play-btn${buffering ? " transport-buffering" : ""}`} aria-label={buffering ? "Pause buffering track" : playbackFailed ? "Retry playback" : playing ? "Pause" : "Play"} onClick={onTogglePlay}>{playbackFailed ? <RefreshCw size={20}/> : playing ? <TransportPauseGlyph size={24}/> : <TransportPlayGlyph size={24}/>}</button></WarmTooltip>
            <WarmTooltip label="Next"><button type="button" className="dock-transport-glyph-btn" aria-label="Next" onClick={()=>onStepQueue(1)}><TransportNextGlyph size={21}/></button></WarmTooltip>
            <WarmTooltip label={`Repeat: ${repeatMode}`}><button type="button" className={`icon-btn${repeatMode !== "off" ? " lit" : ""}`} aria-pressed={repeatMode !== "off"} aria-label={`Repeat: ${repeatMode}`} onClick={onCycleRepeat}>{repeatMode === "one" ? <Repeat1 size={17}/> : <Repeat size={17}/>}</button></WarmTooltip>
          </div>
        <div className="immersive-transport-volume">
          <div className="volume-wrap"><WarmTooltip label={(muted ?? volume === 0) ? "Unmute" : "Mute"}><button type="button" className={`icon-btn${(muted ?? volume === 0) ? " lit" : ""}`} aria-pressed={muted ?? volume === 0} aria-label={(muted ?? volume === 0) ? "Unmute" : "Mute"} onClick={onToggleMute}>{(muted ?? volume === 0) ? <VolumeX size={17}/> : <Volume2 size={17}/>}</button></WarmTooltip><ElasticSlider ariaLabel="Volume" min={0} max={100} step={1} wheelControl value={Math.round(volume)} formatValueBubble={v=>`${Math.round(v)}%`} onChange={(v)=>onVolumeChange(Math.round(v))}/></div>
        </div>
        <div className="fullscreen-dock-progress"><span className="scrub-time">{formatDuration(displaySec)}</span><ElasticSlider ariaLabel="Playback position" formatValueBubble={formatDuration} min={0} max={durationSec || 1} step={.25} value={Math.min(currentSec,durationSec || 1)} disabled={durationSec <= 0} playing={playing} commitOnRelease onPreviewChange={setScrubPreviewSec} onChange={onSeekSec}/><span className="scrub-time">{durationSec > 0 ? formatDuration(durationSec) : "Live"}</span></div>
      </footer>
    </motion.div>
  );
};
