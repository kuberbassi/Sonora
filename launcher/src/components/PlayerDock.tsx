import React from "react";
import {
  ListPlus,
  Maximize2,
  Mic2,
  Moon,
  Music,
  Radio,
  RefreshCw,
  Repeat,
  Repeat1,
  Shuffle,
  SlidersHorizontal,
  Smartphone,
  Volume2,
  VolumeX,
} from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration } from "../audio/AudioEngine";
import { CoverArt } from "./CoverArt";
import { ElasticSlider } from "./ElasticSlider";
import { PulseHeart } from "./PulseHeart";
import {
  LosslessWaveMark,
  TransportNextGlyph,
  TransportPauseGlyph,
  TransportPlayGlyph,
  TransportPrevGlyph,
} from "./TransportGlyphs";
import { WarmTooltip } from "./WarmTooltip";
import type { RadioStation, StreamPlaybackInfo, Track } from "../types";

export type PlayerDockProps = {
  activeRadio: RadioStation | null;
  currentSong: Track | null;
  currentLiked: boolean;
  streamInfo: StreamPlaybackInfo | null;
  remoteDeviceName: string | null;
  connectDeviceCount: number;
  effectivePlaying: boolean;
  effectiveBuffering: boolean;
  playbackFailed: boolean;
  effectiveShuffled: boolean;
  effectiveRepeatMode: "off" | "all" | "one";
  effectiveCurrentSec: number;
  effectiveDurationSec: number;
  scrubPreviewSec: number | null;
  effectiveVolume: number;
  effectiveMuted: boolean;
  inspectorOpen: boolean;
  panelKind: "inspector" | "together";
  inspectorTab: string;
  eqPopoverOpen: boolean;
  sleepEndAt: number | null;
  connectPopoverOpen: boolean;
  fullscreenOpen: boolean;
  onDockContextMenu: (e: React.MouseEvent) => void;
  onOpenFullscreen: () => void;
  onOpenConnectPopover: () => void;
  onOpenSignalPath: () => void;
  onOpenArtist: (name: string, browseId?: string | null) => void;
  onToggleLike: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  onToggleShuffle: () => void;
  onStepQueue: (delta: -1 | 1) => void;
  onTogglePlay: () => void;
  onCycleRepeat: () => void;
  onScrubPreview: (v: number | null) => void;
  onSeekSec: (sec: number) => void;
  onToggleLyrics: () => void;
  onToggleEqPopover: () => void;
  onToggleSleepPopover: () => void;
  onToggleConnectPopover: () => void;
  onToggleMute: () => void;
  onVolumeChange01: (v01: number) => void;
};

export const PlayerDock: React.FC<PlayerDockProps> = ({
  activeRadio,
  currentSong,
  currentLiked,
  streamInfo,
  remoteDeviceName,
  connectDeviceCount,
  effectivePlaying,
  effectiveBuffering,
  playbackFailed,
  effectiveShuffled,
  effectiveRepeatMode,
  effectiveCurrentSec,
  effectiveDurationSec,
  scrubPreviewSec,
  effectiveVolume,
  effectiveMuted,
  inspectorOpen,
  panelKind,
  inspectorTab,
  eqPopoverOpen,
  sleepEndAt,
  connectPopoverOpen,
  fullscreenOpen,
  onDockContextMenu,
  onOpenFullscreen,
  onOpenConnectPopover,
  onOpenSignalPath,
  onOpenArtist,
  onToggleLike,
  onAddToPlaylist,
  onToggleShuffle,
  onStepQueue,
  onTogglePlay,
  onCycleRepeat,
  onScrubPreview,
  onSeekSec,
  onToggleLyrics,
  onToggleEqPopover,
  onToggleSleepPopover,
  onToggleConnectPopover,
  onToggleMute,
  onVolumeChange01,
}) => (
  <footer
    className={`player-dock${remoteDeviceName ? " is-remote-target" : ""}`}
    onContextMenu={onDockContextMenu}
  >
    <div className="dock-left">
      {activeRadio ? (
        <>
          <div className="dock-cover" style={{ display: "grid", placeItems: "center" }}>
            {activeRadio.favicon ? (
              <img className="dock-cover" src={activeRadio.favicon} alt="" />
            ) : (
              <Radio size={18} />
            )}
          </div>
          <div className="dock-meta">
            <div className="dock-title-row">
              <div className="dock-title">{activeRadio.name}</div>
              <span className="audio-tier-tag">LIVE</span>
            </div>
            <div className="dock-artist">{activeRadio.country || "Live radio"}</div>
          </div>
        </>
      ) : currentSong ? (
        <>
          <button
            type="button"
            className="dock-cover-btn"
            onClick={onOpenFullscreen}
            title="Open fullscreen player"
          >
            <CoverArt
              src={currentSong.thumbnail_url}
              videoId={currentSong.id}
              fallbackArtist={currentSong.artist}
              title={currentSong.title}
              className="dock-cover"
              sizePx={240}
            />
          </button>
          <div className="dock-meta">
            <div className="dock-title-row">
              <div className="dock-title" onClick={onOpenFullscreen}>
                {currentSong.title}
              </div>
              {remoteDeviceName ? (
                <button
                  type="button"
                  className="audio-tier-tag is-remote"
                  onClick={onOpenConnectPopover}
                  title={`Playing on ${remoteDeviceName}`}
                >
                  <Smartphone size={10} />
                  <span>{remoteDeviceName}</span>
                </button>
              ) : (
                streamInfo && (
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
                          : streamInfo.source_label.startsWith("LIVE") ||
                              streamInfo.mime_type.toLowerCase().includes("mpegurl")
                            ? "Live"
                            : "Hi-Res"}
                    </span>
                  </button>
                )
              )}
            </div>
            <div className="dock-artist">
              <ArtistLinks
                artist={currentSong.artist}
                artistId={currentSong.artist_id}
                onOpenArtist={onOpenArtist}
              />
            </div>
          </div>
          <div className="dock-left-actions">
            <WarmTooltip label={currentLiked ? "Remove from Liked" : "Save to Liked"}>
              <PulseHeart
                liked={currentLiked}
                onToggle={() => onToggleLike(currentSong)}
                size={18}
                compactInline
                label={currentLiked ? "Unlike" : "Like"}
              />
            </WarmTooltip>
            <WarmTooltip label="Add to playlist">
              <button
                type="button"
                className="icon-btn"
                onClick={() => onAddToPlaylist(currentSong)}
                aria-label="Add to playlist"
              >
                <ListPlus size={17} />
              </button>
            </WarmTooltip>
          </div>
        </>
      ) : (
        <div style={{ display: "flex", alignItems: "center", gap: 10, color: "#343941" }}>
          <Music size={16} />
          <span style={{ fontSize: 13 }}>Select a track to play</span>
        </div>
      )}
    </div>

    <div className="dock-center">
      <div className="dock-transport">
        <WarmTooltip label={effectiveShuffled ? "Disable shuffle" : "Shuffle"}>
          <button
            type="button"
            className={`icon-btn${effectiveShuffled ? " lit" : ""}`}
            aria-pressed={effectiveShuffled}
            onClick={onToggleShuffle}
            aria-label="Shuffle"
          >
            <Shuffle size={17} />
          </button>
        </WarmTooltip>
        <WarmTooltip label="Previous">
          <button
            type="button"
            className="dock-transport-glyph-btn"
            onClick={() => onStepQueue(-1)}
            aria-label="Previous"
          >
            <TransportPrevGlyph size={22} />
          </button>
        </WarmTooltip>
        <WarmTooltip
          label={
            effectiveBuffering
              ? "Buffering, pause"
              : playbackFailed
                ? "Retry playback"
                : effectivePlaying
                  ? "Pause"
                  : "Play"
          }
        >
          <button
            type="button"
            className={`dock-transport-play-btn${effectiveBuffering ? " transport-buffering" : ""}`}
            onClick={onTogglePlay}
            aria-label={
              effectiveBuffering
                ? "Pause buffering track"
                : playbackFailed
                  ? "Retry playback"
                  : effectivePlaying
                    ? "Pause"
                    : "Play"
            }
          >
            {playbackFailed ? (
              <RefreshCw size={23} />
            ) : effectivePlaying ? (
              <TransportPauseGlyph size={26} />
            ) : (
              <TransportPlayGlyph size={26} />
            )}
          </button>
        </WarmTooltip>
        <WarmTooltip label="Next">
          <button
            type="button"
            className="dock-transport-glyph-btn"
            onClick={() => onStepQueue(1)}
            aria-label="Next"
          >
            <TransportNextGlyph size={22} />
          </button>
        </WarmTooltip>
        <WarmTooltip label={`Repeat: ${effectiveRepeatMode}`}>
          <button
            type="button"
            className={`icon-btn${effectiveRepeatMode !== "off" ? " lit" : ""}`}
            aria-pressed={effectiveRepeatMode !== "off"}
            onClick={onCycleRepeat}
            aria-label={`Repeat: ${effectiveRepeatMode}`}
          >
            {effectiveRepeatMode === "one" ? <Repeat1 size={17} /> : <Repeat size={17} />}
          </button>
        </WarmTooltip>
      </div>

      <div className="dock-scrub">
        {activeRadio ? (
          <span className="live-broadcast-indicator">
            <span /> Live broadcast
          </span>
        ) : (
          <>
            <span className="scrub-time">{formatDuration(scrubPreviewSec ?? effectiveCurrentSec)}</span>
            <ElasticSlider
              ariaLabel="Playback position"
              formatValueBubble={formatDuration}
              min={0}
              max={effectiveDurationSec > 0 ? effectiveDurationSec : 1}
              step={0.25}
              value={Math.min(effectiveCurrentSec, effectiveDurationSec || 1)}
              disabled={!currentSong || effectiveDurationSec <= 0}
              playing={effectivePlaying}
              commitOnRelease
              onPreviewChange={onScrubPreview}
              onChange={onSeekSec}
            />
            <span className="scrub-time">{formatDuration(effectiveDurationSec)}</span>
          </>
        )}
      </div>
    </div>

    <div className="dock-right">
      <div className="dock-tool-cluster">
        <WarmTooltip label="Lyrics">
          <button
            type="button"
            className={`icon-btn${inspectorOpen && panelKind === "inspector" && inspectorTab === "lyrics" ? " lit" : ""}`}
            aria-pressed={inspectorOpen && panelKind === "inspector" && inspectorTab === "lyrics"}
            aria-label="Lyrics"
            onClick={onToggleLyrics}
          >
            <Mic2 size={17} />
          </button>
        </WarmTooltip>

        <WarmTooltip label="Sound & equalizer">
          <button
            type="button"
            className={`icon-btn${eqPopoverOpen ? " lit" : ""}`}
            aria-pressed={eqPopoverOpen}
            aria-label="Sound & equalizer"
            onClick={onToggleEqPopover}
          >
            <SlidersHorizontal size={17} />
          </button>
        </WarmTooltip>

        <WarmTooltip label={sleepEndAt ? "Sleep timer active" : "Sleep timer"}>
          <button
            type="button"
            className={`icon-btn${sleepEndAt ? " lit" : ""}`}
            aria-pressed={Boolean(sleepEndAt)}
            aria-label="Sleep timer"
            onClick={onToggleSleepPopover}
          >
            <Moon size={17} />
          </button>
        </WarmTooltip>

        <WarmTooltip
          label={
            remoteDeviceName ? `Listening on ${remoteDeviceName}` : "Connect to a device"
          }
        >
          <button
            type="button"
            className={`icon-btn dock-connect-btn${connectPopoverOpen || Boolean(remoteDeviceName) ? " lit" : ""}`}
            aria-pressed={connectPopoverOpen || Boolean(remoteDeviceName)}
            aria-label="Connect to a device"
            onClick={onToggleConnectPopover}
          >
            <Smartphone size={17} />
            {connectDeviceCount > 0 && <span className="dock-connect-dot" />}
          </button>
        </WarmTooltip>
      </div>

      <span className="dock-right-divider" aria-hidden="true" />

      <div className="volume-wrap">
        <WarmTooltip label={effectiveMuted ? "Unmute" : "Mute"}>
          <button
            type="button"
            className={`icon-btn${effectiveMuted ? " lit" : ""}`}
            aria-pressed={effectiveMuted}
            onClick={onToggleMute}
            aria-label={effectiveMuted ? "Unmute" : "Mute"}
          >
            {effectiveMuted ? <VolumeX size={17} /> : <Volume2 size={17} />}
          </button>
        </WarmTooltip>
        <ElasticSlider
          ariaLabel="Volume"
          min={0}
          max={100}
          step={1}
          wheelControl
          formatValueBubble={(v) => `${Math.round(v)}%`}
          value={Math.round(effectiveVolume)}
          onChange={(v) => onVolumeChange01(Math.round(v) / 100)}
        />
      </div>

      {currentSong && (
        <WarmTooltip label="Fullscreen player">
          <button
            type="button"
            className={`icon-btn${fullscreenOpen ? " lit" : ""}`}
            aria-pressed={fullscreenOpen}
            aria-label="Fullscreen player"
            onClick={onOpenFullscreen}
          >
            <Maximize2 size={17} />
          </button>
        </WarmTooltip>
      )}
    </div>
  </footer>
);
