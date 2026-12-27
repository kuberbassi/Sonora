import { useEffect } from "react";
import { api } from "../api";
import { EQ_PRESETS, SonoraAudioEngine, formatDuration } from "../audio/AudioEngine";
import { shouldReportYouTubePlay } from "../audio/historyThreshold";
import { nextRecoveryAction, recordHealthyPlaybackProgress, type PlaybackRecoveryState } from "../audio/recoveryPolicy";
import { effectiveVolume01 } from "../audio/volumePolicy";
import type { AppConfig, RadioStation, SkipSegment, StreamPlaybackInfo, Track } from "../types";

export type UseAudioBridgeArgs = {
  config: AppConfig | null;
  volume: number;
  proxyPort: number;
  streamInfo: StreamPlaybackInfo | null;
  configRef: React.MutableRefObject<AppConfig | null>;
  volumeRef: React.MutableRefObject<number>;
  mutedRef: React.MutableRefObject<boolean>;
  preMuteVolumeRef: React.MutableRefObject<number>;
  currentSongRef: React.MutableRefObject<Track | null>;
  playingRef: React.MutableRefObject<boolean>;
  currentSecRef: React.MutableRefObject<number>;
  durationSecRef: React.MutableRefObject<number>;
  skipSegmentsRef: React.MutableRefObject<SkipSegment[]>;
  lastHeardPosition: React.MutableRefObject<number | null>;
  lastSkipCheckRef: React.MutableRefObject<number>;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  activeRadioRef: React.MutableRefObject<RadioStation | null>;
  streamInfoRef: React.MutableRefObject<StreamPlaybackInfo | null>;
  isScrubbingRef: React.MutableRefObject<boolean>;
  pendingSeekRef: React.MutableRefObject<number | null>;
  seekLockUntilRef: React.MutableRefObject<number>;
  lastTickWallMsRef: React.MutableRefObject<number>;
  playHeardMsRef: React.MutableRefObject<number>;
  playStartWallRef: React.MutableRefObject<number>;
  ytmReportedRef: React.MutableRefObject<string | null>;
  scrobbledCurrentRef: React.MutableRefObject<string | null>;
  audioReadyRef: React.MutableRefObject<boolean>;
  playbackEpochRef: React.MutableRefObject<number>;
  streamGuardRef: React.MutableRefObject<number>;
  recoveryStateRef: React.MutableRefObject<PlaybackRecoveryState>;
  recoveryTimerRef: React.MutableRefObject<number | null>;
  recoveryInFlightRef: React.MutableRefObject<boolean>;
  liveReconnectTimerRef: React.MutableRefObject<number | null>;
  stepQueueRef: React.MutableRefObject<(delta: number, autoEnded?: boolean) => void>;
  clearRecoveryTimer: () => void;
  applyResolvedDurations: (map: Record<string, string>) => void;
  showToast: (message: string) => void;
  setNativeAudioActive: (active: boolean) => void;
  setCurrentSec: (sec: number) => void;
  setDurationSec: (sec: number) => void;
  setStreamInfo: (info: StreamPlaybackInfo | null) => void;
  setAudioReady: (ready: boolean) => void;
  setStreamBuffering: (buffering: boolean) => void;
  setPlaybackError: (err: string | null) => void;
  setPlaying: (playing: boolean) => void;
};

export function useAudioBridge(args: UseAudioBridgeArgs): void {
  const {
    config,
    volume,
    proxyPort,
    streamInfo,
    configRef,
    volumeRef,
    mutedRef,
    preMuteVolumeRef,
    currentSongRef,
    playingRef,
    currentSecRef,
    durationSecRef,
    skipSegmentsRef,
    lastHeardPosition,
    lastSkipCheckRef,
    nativeAudioActiveRef,
    engineRef,
    activeRadioRef,
    streamInfoRef,
    isScrubbingRef,
    pendingSeekRef,
    seekLockUntilRef,
    lastTickWallMsRef,
    playHeardMsRef,
    playStartWallRef,
    ytmReportedRef,
    scrobbledCurrentRef,
    audioReadyRef,
    playbackEpochRef,
    streamGuardRef,
    recoveryStateRef,
    recoveryTimerRef,
    recoveryInFlightRef,
    liveReconnectTimerRef,
    stepQueueRef,
    clearRecoveryTimer,
    applyResolvedDurations,
    showToast,
    setNativeAudioActive,
    setCurrentSec,
    setDurationSec,
    setStreamInfo,
    setAudioReady,
    setStreamBuffering,
    setPlaybackError,
    setPlaying,
  } = args;

  // Apply AudioEngine settings whenever config changes
  useEffect(() => {
    const eng = engineRef.current;
    if (!eng || !config) return;
    eng.setSpeed(config.playback_speed || 1.0);
    eng.setCrossfadeMs(config.crossfade_ms || 0);
    eng.setNormalization(config.normalize_volume, config.normalization_level || "Normal");
    eng.setEqEnabled(Boolean(config.eq_enabled ?? true) && !config.ab_bypass_matched);
    eng.setEqualizer(config.eq_bands?.length === 10 ? config.eq_bands : EQ_PRESETS.Flat);
    eng.setBassBoost(config.bass_boost_db || 0);
    eng.setStereoWidth(config.stereo_width || 1.0);
    eng.setReverbLevel(config.reverb_level || 0);
    eng.setPitchLinked(config.pitch_linked ?? true);
    eng.setEightDSpeed(config.eight_d_speed || "Off");
    eng.setSpace3DSpeed(config.space_3d_speed || "Off");
    eng.setSpatialMode(config.spatial_mode || "Off");
    eng.setDacPassthrough(Boolean(config.dac_passthrough));
    eng.setOutputDevice(config.output_device_id ?? null).catch(() => {});
    if (nativeAudioActiveRef.current) {
      const needsWebAudio =
        !config.dac_passthrough &&
        (Math.abs((config.playback_speed || 1.0) - 1.0) >= 0.01 ||
          (config.reverb_level || 0) >= 0.02 ||
          (config.eight_d_speed || "Off") !== "Off" ||
          (config.space_3d_speed || "Off") !== "Off");
      if (needsWebAudio && streamInfo?.stream_url && currentSongRef.current) {
        const resumeAt = currentSecRef.current;
        const wasPlaying = playingRef.current;
        nativeAudioActiveRef.current = false;
        setNativeAudioActive(false);
        api.audioControl("stop").catch(() => {});
        eng.setVolume(volumeRef.current / 100);
        eng.setMuted(mutedRef.current);
        eng
          .loadAndPlay(streamInfo.stream_url, config.playback_speed || 1.0)
          .then(() => {
            if (resumeAt > 0.5) eng.seek(resumeAt);
            if (!wasPlaying) eng.pause();
            eng.setVolume(volumeRef.current / 100);
            eng.setMuted(mutedRef.current);
            eng.setSpeed(config.playback_speed || 1.0);
            eng.setPitchLinked(config.pitch_linked ?? true);
            eng.setBassBoost(config.bass_boost_db || 0);
            eng.setStereoWidth(config.stereo_width || 1.0);
            eng.setReverbLevel(config.reverb_level || 0);
            eng.setEightDSpeed(config.eight_d_speed || "Off");
            eng.setSpace3DSpeed(config.space_3d_speed || "Off");
            eng.setSpatialMode(config.spatial_mode || "Off");
          })
          .catch(() => {});
      } else {
        api
          .audioSyncProcessing(
            effectiveVolume01({
              volume: volumeRef.current,
              muted: mutedRef.current,
              preMuteVolume: preMuteVolumeRef.current,
            }),
            streamInfo?.loudness_db ?? null
          )
          .catch(() => {});
      }
    }
  }, [
    config?.playback_speed,
    config?.pitch_linked,
    config?.eight_d_speed,
    config?.space_3d_speed,
    config?.crossfade_ms,
    config?.normalize_volume,
    config?.normalization_level,
    config?.eq_enabled,
    config?.ab_bypass_matched,
    config?.eq_bands,
    config?.spatial_mode,
    config?.audio_backend,
    config?.bass_boost_db,
    config?.stereo_width,
    config?.reverb_level,
    config?.dac_passthrough,
    config?.output_device_id,
    volume,
    streamInfo?.loudness_db,
  ]);

  // Initialize singleton WebAudio engine
  useEffect(() => {
    const engine = new SonoraAudioEngine({
      onTimeUpdate: (cur, dur) => {
        if (activeRadioRef.current) {
          setCurrentSec(cur);
          return;
        }
        if (
          !isScrubbingRef.current &&
          pendingSeekRef.current === null &&
          Date.now() >= seekLockUntilRef.current
        ) {
          setCurrentSec(cur);
        }
        if (dur > 0 && Number.isFinite(dur)) setDurationSec(dur);

        const nowWall = Date.now();
        const previousPosition = lastHeardPosition.current;
        if (
          playingRef.current &&
          previousPosition !== null &&
          cur > previousPosition &&
          nowWall >= seekLockUntilRef.current &&
          lastTickWallMsRef.current > 0
        ) {
          const deltaMs = nowWall - lastTickWallMsRef.current;
          if (deltaMs > 0 && deltaMs < 2500) {
            playHeardMsRef.current += Math.min(
              deltaMs,
              ((cur - previousPosition) * 1000) /
                Math.max(0.25, configRef.current?.playback_speed || 1)
            );
            const curSongId = currentSongRef.current?.id;
            if (curSongId) {
              recoveryStateRef.current = recordHealthyPlaybackProgress(
                recoveryStateRef.current,
                curSongId,
                deltaMs
              );
            }
          }
        }
        lastHeardPosition.current = cur;
        lastTickWallMsRef.current = nowWall;

        const ms = cur * 1000;
        if (Date.now() - lastSkipCheckRef.current > 400) {
          lastSkipCheckRef.current = Date.now();
          for (const seg of skipSegmentsRef.current) {
            if (ms >= seg.start_ms && ms < seg.end_ms - 500) {
              engine.seek(seg.end_ms / 1000);
              showToast(`Skipped ${seg.category.replace("_", " ")}`);
              break;
            }
          }
        }

        const song = currentSongRef.current;
        if (song && dur > 0 && Number.isFinite(dur)) {
          if (!song.duration_text || !song.duration_ms) {
            const secInt = Math.round(dur);
            if (secInt > 0) {
              const fmt = formatDuration(secInt);
              api.updateTrackDuration(song.id, secInt).catch(() => {});
              applyResolvedDurations({ [song.id]: fmt });
            }
          }
          if (
            shouldReportYouTubePlay(song.id, playHeardMsRef.current, dur * 1000) &&
            ytmReportedRef.current !== `${song.id}:${playStartWallRef.current}`
          ) {
            ytmReportedRef.current = `${song.id}:${playStartWallRef.current}`;
            api.reportYtmPlay(song.id, Math.floor(playHeardMsRef.current / 1000)).catch(() => {});
          }
        }
        if (song && dur > 30 && scrobbledCurrentRef.current !== song.id) {
          if (cur >= Math.min(dur * 0.5, 240)) {
            scrobbledCurrentRef.current = song.id;
            api
              .scrobbleEvent(song, true, playStartWallRef.current, Math.round(dur * 1000))
              .catch(() => {});
          }
        }
      },
      onEnded: () => {
        const liveStation = activeRadioRef.current;
        if (liveStation) {
          const decision = nextRecoveryAction(
            recoveryStateRef.current,
            `radio:${liveStation.id}`,
            "live stream ended",
            { isLive: true }
          );
          recoveryStateRef.current = decision.nextState;
          if (!decision.shouldRetry) {
            setPlaying(false);
            showToast(`Station disconnected: ${liveStation.name}`);
            return;
          }
          clearRecoveryTimer();
          const streamTarget =
            proxyPort > 0
              ? `http://127.0.0.1:${proxyPort}/radio?url=${encodeURIComponent(liveStation.stream_url)}`
              : liveStation.stream_url;
          recoveryTimerRef.current = window.setTimeout(() => {
            recoveryTimerRef.current = null;
            if (activeRadioRef.current?.id !== liveStation.id) return;
            engineRef.current?.loadAndPlay(streamTarget, 1.0).catch(() => {
              if (activeRadioRef.current?.id === liveStation.id) {
                setPlaying(false);
              }
            });
          }, decision.delayMs);
          return;
        }
        const activeInfo = streamInfoRef.current;
        if (
          activeInfo?.source_label?.startsWith("LIVE") ||
          activeInfo?.mime_type?.toLowerCase().includes("mpegurl")
        ) {
          const liveSong = currentSongRef.current;
          const liveSongId = liveSong?.id ?? "live";
          const liveEpoch = playbackEpochRef.current;
          const liveGuard = streamGuardRef.current;
          const decision = nextRecoveryAction(
            recoveryStateRef.current,
            liveSongId,
            "live stream ended",
            { isLive: true }
          );
          recoveryStateRef.current = decision.nextState;
          if (!decision.shouldRetry) {
            setPlaying(false);
            api
              .coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000))
              .catch(() => {});
            showToast("Live stream paused after repeated drops");
            return;
          }
          if (liveReconnectTimerRef.current !== null) {
            window.clearTimeout(liveReconnectTimerRef.current);
          }
          liveReconnectTimerRef.current = window.setTimeout(() => {
            liveReconnectTimerRef.current = null;
            if (
              playbackEpochRef.current !== liveEpoch ||
              streamGuardRef.current !== liveGuard ||
              currentSongRef.current?.id !== liveSongId
            ) {
              return;
            }
            engineRef.current?.loadAndPlay(activeInfo.stream_url, 1.0).catch(() => {
              if (playbackEpochRef.current === liveEpoch && streamGuardRef.current === liveGuard) {
                setPlaying(false);
                api
                  .coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000))
                  .catch(() => {});
              }
            });
          }, decision.delayMs);
          return;
        }
        const eofSong = currentSongRef.current;
        const eofDur = durationSecRef.current;
        const eofCur = currentSecRef.current;
        if (eofSong && eofDur >= 15 && eofCur > 0.5 && eofCur < eofDur - 5) {
          if (recoveryInFlightRef.current) return;
          const decision = nextRecoveryAction(
            recoveryStateRef.current,
            eofSong.id,
            "premature EOF",
            { isPrematureEof: true }
          );
          recoveryStateRef.current = decision.nextState;
          if (decision.shouldRetry) {
            recoveryInFlightRef.current = true;
            const recoverEpoch = playbackEpochRef.current;
            const recoverGuard = streamGuardRef.current;
            clearRecoveryTimer();
            recoveryTimerRef.current = window.setTimeout(() => {
              recoveryTimerRef.current = null;
              if (
                recoverEpoch !== playbackEpochRef.current ||
                recoverGuard !== streamGuardRef.current ||
                currentSongRef.current?.id !== eofSong.id
              ) {
                recoveryInFlightRef.current = false;
                return;
              }
              api
                .resolveStreamInfo(eofSong.id, eofSong.title, eofSong.artist, decision.refreshUrl)
                .then(async (fresh) => {
                  if (
                    recoverEpoch !== playbackEpochRef.current ||
                    recoverGuard !== streamGuardRef.current ||
                    currentSongRef.current?.id !== eofSong.id
                  ) {
                    return;
                  }
                  setStreamInfo(fresh);
                  await engineRef.current?.loadAndPlay(
                    fresh.stream_url,
                    configRef.current?.playback_speed || 1.0
                  );
                  if (
                    recoverEpoch !== playbackEpochRef.current ||
                    recoverGuard !== streamGuardRef.current
                  ) {
                    return;
                  }
                  engineRef.current?.seek(eofCur);
                  if (!playingRef.current) engineRef.current?.pause();
                  audioReadyRef.current = true;
                  setAudioReady(true);
                })
                .catch(() => {
                  if (
                    recoverEpoch === playbackEpochRef.current &&
                    recoverGuard === streamGuardRef.current
                  ) {
                    const retryAgain = nextRecoveryAction(
                      recoveryStateRef.current,
                      eofSong.id,
                      "premature EOF retry failed",
                      { isPrematureEof: true }
                    );
                    if (!retryAgain.shouldRetry) {
                      showToast(`Skipped "${eofSong.title}": stream unavailable`);
                      stepQueueRef.current(1, true);
                    }
                  }
                })
                .finally(() => {
                  recoveryInFlightRef.current = false;
                });
            }, decision.delayMs);
            return;
          }
          showToast(`Skipped "${eofSong.title}": stream could not recover`);
        }
        stepQueueRef.current(1, true);
      },
      onPlayState: (isPlaying) => {
        if (audioReadyRef.current || activeRadioRef.current) {
          playingRef.current = isPlaying;
          setPlaying(isPlaying);
          if (!activeRadioRef.current) {
            api
              .coreSetPlaybackStatus(
                isPlaying ? "Playing" : "Paused",
                Math.round(currentSecRef.current * 1000)
              )
              .catch(() => {});
          }
        }
      },
      onBuffering: setStreamBuffering,
      onError: async (msg) => {
        if (activeRadioRef.current) {
          setPlaying(false);
          showToast(`Station stream failed: ${msg}`);
          return;
        }
        const song = currentSongRef.current;
        const epoch = playbackEpochRef.current;
        const guard = streamGuardRef.current;
        if (song && !recoveryInFlightRef.current) {
          const decision = nextRecoveryAction(recoveryStateRef.current, song.id, msg);
          recoveryStateRef.current = decision.nextState;
          if (decision.shouldRetry) {
            recoveryInFlightRef.current = true;
            const resumePosition = pendingSeekRef.current ?? currentSecRef.current;
            audioReadyRef.current = false;
            setAudioReady(false);
            engine.stopImmediate();
            clearRecoveryTimer();
            recoveryTimerRef.current = window.setTimeout(async () => {
              recoveryTimerRef.current = null;
              try {
                if (
                  epoch !== playbackEpochRef.current ||
                  guard !== streamGuardRef.current ||
                  currentSongRef.current?.id !== song.id
                ) {
                  return;
                }
                const fresh = await api.resolveStreamInfo(
                  song.id,
                  song.title,
                  song.artist,
                  decision.refreshUrl
                );
                if (
                  epoch !== playbackEpochRef.current ||
                  guard !== streamGuardRef.current ||
                  currentSongRef.current?.id !== song.id
                ) {
                  return;
                }
                setStreamInfo(fresh);
                await engine.loadAndPlay(
                  fresh.stream_url,
                  configRef.current?.playback_speed || 1.0
                );
                if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
                engine.seek(pendingSeekRef.current ?? resumePosition);
                pendingSeekRef.current = null;
                if (!playingRef.current) engine.pause();
                audioReadyRef.current = true;
                setAudioReady(true);
                setPlaybackError(null);
              } catch (retryErr) {
                if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
                const errText = String(retryErr);
                const exhausted = !nextRecoveryAction(recoveryStateRef.current, song.id, errText)
                  .shouldRetry;
                if (exhausted) {
                  engine.pause();
                  audioReadyRef.current = false;
                  setAudioReady(false);
                  setStreamBuffering(false);
                  setPlaybackError(errText);
                  playingRef.current = false;
                  setPlaying(false);
                  api
                    .coreSetPlaybackStatus("Error", Math.round(currentSecRef.current * 1000))
                    .catch(() => {});
                  showToast(errText);
                }
              } finally {
                recoveryInFlightRef.current = false;
              }
            }, decision.delayMs);
            return;
          }
        }
        if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
        engine.pause();
        audioReadyRef.current = false;
        setAudioReady(false);
        setStreamBuffering(false);
        setPlaybackError(msg);
        playingRef.current = false;
        setPlaying(false);
        api
          .coreSetPlaybackStatus("Error", Math.round(currentSecRef.current * 1000))
          .catch(() => {});
        showToast(msg);
      },
    });
    engine.setVolume(volumeRef.current / 100);
    engine.setMuted(mutedRef.current);
    engineRef.current = engine;
    return () => {
      clearRecoveryTimer();
      engine.destroy();
    };
  }, []);
}
