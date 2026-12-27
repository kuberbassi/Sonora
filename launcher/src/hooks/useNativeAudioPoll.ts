import { useEffect } from "react";
import { api } from "../api";
import { shouldReportYouTubePlay } from "../audio/historyThreshold";
import {
  nextRecoveryAction,
  recordHealthyPlaybackProgress,
  type PlaybackRecoveryState,
} from "../audio/recoveryPolicy";
import { effectiveVolume01 } from "../audio/volumePolicy";
import { peekNextQueueIndex } from "../state/playbackSync";
import type { PlayEntry, SkipSegment, StreamPlaybackInfo, Track } from "../types";

export type GaplessQueuedRef = { currentId: string; nextId: string; nextIdx: number } | null;

export type UseNativeAudioPollArgs = {
  nativeAudioActive: boolean;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  currentSongRef: React.MutableRefObject<Track | null>;
  playingRef: React.MutableRefObject<boolean>;
  currentSecRef: React.MutableRefObject<number>;
  durationSecRef: React.MutableRefObject<number>;
  queueRef: React.MutableRefObject<Track[]>;
  queueIndexRef: React.MutableRefObject<number>;
  repeatModeRef: React.MutableRefObject<"off" | "all" | "one">;
  configRef: React.MutableRefObject<{ playback_speed?: number } | null>;
  volumeRef: React.MutableRefObject<number>;
  mutedRef: React.MutableRefObject<boolean>;
  preMuteVolumeRef: React.MutableRefObject<number>;
  skipSegmentsRef: React.MutableRefObject<SkipSegment[]>;
  isScrubbingRef: React.MutableRefObject<boolean>;
  seekLockUntilRef: React.MutableRefObject<number>;
  lastHeardPosition: React.MutableRefObject<number | null>;
  lastTickWallMsRef: React.MutableRefObject<number>;
  lastSkipCheckRef: React.MutableRefObject<number>;
  playHeardMsRef: React.MutableRefObject<number>;
  playStartWallRef: React.MutableRefObject<number>;
  recordedPlayAtRef: React.MutableRefObject<number>;
  ytmReportedRef: React.MutableRefObject<string | null>;
  scrobbledCurrentRef: React.MutableRefObject<string | null>;
  lastGaplessCountRef: React.MutableRefObject<number>;
  gaplessHandoffIdRef: React.MutableRefObject<string | null>;
  gaplessSkipStopRef: React.MutableRefObject<boolean>;
  gaplessQueuedForRef: React.MutableRefObject<GaplessQueuedRef>;
  gaplessResolvingKeyRef: React.MutableRefObject<string | null>;
  gaplessNextStreamMapRef: React.MutableRefObject<Map<string, StreamPlaybackInfo>>;
  recoveryStateRef: React.MutableRefObject<PlaybackRecoveryState>;
  recoveryInFlightRef: React.MutableRefObject<boolean>;
  recoveryTimerRef: React.MutableRefObject<number | null>;
  playbackEpochRef: React.MutableRefObject<number>;
  streamGuardRef: React.MutableRefObject<number>;
  stepQueueRef: React.MutableRefObject<(delta: number, autoEnded?: boolean) => void>;
  clearRecoveryTimer: () => void;
  reportCompletedListenRef: React.MutableRefObject<(excludeNextIdx?: number) => void>;
  applyCoreResult: (res: any) => { currentIndex: number; tracks: Track[] } | null;
  setPlaySeq: React.Dispatch<React.SetStateAction<number>>;
  setCurrentSec: (sec: number) => void;
  setDurationSec: (sec: number) => void;
  setRecent: (entries: PlayEntry[]) => void;
  setStreamInfo: (info: StreamPlaybackInfo | null) => void;
  setNativeAudioActive: (active: boolean) => void;
  showToast: (message: string) => void;
};

export function useNativeAudioPoll(args: UseNativeAudioPollArgs): void {
  const {
    nativeAudioActive,
    nativeAudioActiveRef,
    currentSongRef,
    playingRef,
    currentSecRef,
    durationSecRef,
    queueRef,
    queueIndexRef,
    repeatModeRef,
    configRef,
    volumeRef,
    mutedRef,
    preMuteVolumeRef,
    skipSegmentsRef,
    isScrubbingRef,
    seekLockUntilRef,
    lastHeardPosition,
    lastTickWallMsRef,
    lastSkipCheckRef,
    playHeardMsRef,
    playStartWallRef,
    recordedPlayAtRef,
    ytmReportedRef,
    scrobbledCurrentRef,
    lastGaplessCountRef,
    gaplessHandoffIdRef,
    gaplessSkipStopRef,
    gaplessQueuedForRef,
    gaplessResolvingKeyRef,
    gaplessNextStreamMapRef,
    recoveryStateRef,
    recoveryInFlightRef,
    recoveryTimerRef,
    playbackEpochRef,
    streamGuardRef,
    stepQueueRef,
    clearRecoveryTimer,
    reportCompletedListenRef,
    applyCoreResult,
    setPlaySeq,
    setCurrentSec,
    setDurationSec,
    setRecent,
    setStreamInfo,
    setNativeAudioActive,
    showToast,
  } = args;

  // Poll native WASAPI playback clock, gapless pre-buffering/handoff & telemetry
  useEffect(() => {
    if (!nativeAudioActive) return;
    let alive = true;
    let polling = false;
    let lastUiClock = 0;
    const id = window.setInterval(async () => {
      if (polling) return;
      polling = true;
      try {
        const st = await api.audioControl("state");
        if (!alive || !nativeAudioActiveRef.current) return;
        const cur = st.position_ms / 1000;
        const dur = st.duration_ms > 0 ? st.duration_ms / 1000 : durationSecRef.current;

        const song = currentSongRef.current;
        const gwCount = st.gapless_transitions ?? 0;
        const transitioned =
          Boolean(song) &&
          ((Boolean(st.current_track_id) && st.current_track_id !== song!.id) ||
            gwCount > lastGaplessCountRef.current) &&
          gaplessHandoffIdRef.current !== st.current_track_id;

        if (transitioned && song) {
          const target = peekNextQueueIndex({
            queueLen: queueRef.current.length,
            queueIndex: queueIndexRef.current,
            repeatMode: repeatModeRef.current,
          });
          const nextTrack = target ? queueRef.current[target.nextIdx] : null;
          if (
            target &&
            nextTrack &&
            (!st.current_track_id || st.current_track_id === nextTrack.id)
          ) {
            lastGaplessCountRef.current = gwCount;
            reportCompletedListenRef.current(target.nextIdx);
            gaplessHandoffIdRef.current = nextTrack.id;
            gaplessSkipStopRef.current = true;
            gaplessQueuedForRef.current = null;
            gaplessResolvingKeyRef.current = null;
            scrobbledCurrentRef.current = null;
            ytmReportedRef.current = null;
            playStartWallRef.current = Date.now();
            playHeardMsRef.current = 0;
            lastHeardPosition.current = cur;
            lastTickWallMsRef.current = Date.now();
            streamGuardRef.current += 1;
            const res = await api.coreNextTrack(true).catch(() => null);
            if (!alive || !res) return;
            const projected = applyCoreResult(res);
            if (!projected || projected.currentIndex < 0) return;
            const authoritativeNext = projected.tracks[projected.currentIndex] ?? nextTrack;
            currentSongRef.current = authoritativeNext;
            setPlaySeq((s) => s + 1);
            setCurrentSec(cur);
            if (st.duration_ms > 0) setDurationSec(dur);
            api.coreSetPlaybackStatus("Playing", Math.round(cur * 1000)).catch(() => {});
            recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
            api
              .recordPlay(authoritativeNext, null, recordedPlayAtRef.current)
              .then(setRecent)
              .catch(() => {});
            return;
          }
        }

        const clockNow = Date.now();
        if (!isScrubbingRef.current && clockNow >= seekLockUntilRef.current) {
          currentSecRef.current = cur;
          if (st.paused || clockNow - lastUiClock >= 235) {
            lastUiClock = clockNow;
            setCurrentSec(cur);
          }
        }
        if (st.duration_ms > 0) setDurationSec(dur);

        const nowWall = Date.now();
        const previousPosition = lastHeardPosition.current;
        if (
          !st.paused &&
          previousPosition !== null &&
          cur > previousPosition &&
          nowWall >= seekLockUntilRef.current &&
          lastTickWallMsRef.current > 0
        ) {
          const deltaMs = nowWall - lastTickWallMsRef.current;
          if (deltaMs > 0 && deltaMs < 2500) {
            playHeardMsRef.current += Math.min(deltaMs, (cur - previousPosition) * 1000);
            if (song) {
              recoveryStateRef.current = recordHealthyPlaybackProgress(
                recoveryStateRef.current,
                song.id,
                deltaMs
              );
            }
          }
        }
        lastHeardPosition.current = cur;
        lastTickWallMsRef.current = nowWall;

        const segs = skipSegmentsRef.current;
        if (segs.length > 0 && !st.paused && nowWall - lastSkipCheckRef.current > 700) {
          const hit = segs.find(
            (s) => st.position_ms >= s.start_ms && st.position_ms < s.end_ms - 600
          );
          if (hit) {
            lastSkipCheckRef.current = nowWall;
            api.audioControl("seek", hit.end_ms).catch(() => {});
          }
        }

        if (song && dur > 0) {
          if (
            shouldReportYouTubePlay(song.id, playHeardMsRef.current, dur * 1000) &&
            ytmReportedRef.current !== `${song.id}:${playStartWallRef.current}`
          ) {
            ytmReportedRef.current = `${song.id}:${playStartWallRef.current}`;
            api.reportYtmPlay(song.id, Math.floor(playHeardMsRef.current / 1000)).catch(() => {});
          }
          if (
            dur > 30 &&
            scrobbledCurrentRef.current !== song.id &&
            cur >= Math.min(dur * 0.5, 240)
          ) {
            scrobbledCurrentRef.current = song.id;
            api
              .scrobbleEvent(song, true, playStartWallRef.current, Math.round(dur * 1000))
              .catch(() => {});
          }
        }

        const nextTarget = peekNextQueueIndex({
          queueLen: queueRef.current.length,
          queueIndex: queueIndexRef.current,
          repeatMode: repeatModeRef.current,
        });
        const nextTrack = nextTarget ? queueRef.current[nextTarget.nextIdx] : null;
        const pairKey =
          song && nextTrack && nextTarget
            ? `${song.id}:${queueIndexRef.current}->${nextTrack.id}:${nextTarget.nextIdx}`
            : null;
        if (
          song &&
          nextTrack &&
          nextTarget &&
          pairKey &&
          !st.paused &&
          !st.ended &&
          (cur >= 4 || (dur > 0 && cur >= dur * 0.35)) &&
          gaplessResolvingKeyRef.current !== pairKey &&
          gaplessQueuedForRef.current?.nextId !== nextTrack.id &&
          Math.abs((configRef.current?.playback_speed || 1.0) - 1.0) < 0.01
        ) {
          gaplessResolvingKeyRef.current = pairKey;
          const capturedSongId = song.id;
          const capturedNextIdx = nextTarget.nextIdx;
          api
            .resolveStreamInfo(nextTrack.id, nextTrack.title, nextTrack.artist)
            .then(async (nextInfo) => {
              if (
                !alive ||
                !nativeAudioActiveRef.current ||
                currentSongRef.current?.id !== capturedSongId
              ) {
                return;
              }
              const nextMap = gaplessNextStreamMapRef.current;
              nextMap.delete(nextTrack.id);
              nextMap.set(nextTrack.id, nextInfo);
              while (nextMap.size > 4) {
                const oldest = nextMap.keys().next().value;
                if (oldest === undefined) break;
                nextMap.delete(oldest);
              }
              await api.audioQueueNext({
                videoId: nextTrack.id,
                streamUrl: nextInfo.stream_url,
                mimeType: nextInfo.mime_type,
                bitrateKbps: nextInfo.bitrate_kbps,
                sourceLabel: nextInfo.source_label,
                loudnessDb: nextInfo.loudness_db ?? null,
                volume: effectiveVolume01({
                  volume: volumeRef.current,
                  muted: mutedRef.current,
                  preMuteVolume: preMuteVolumeRef.current,
                }),
              });
              if (
                alive &&
                nativeAudioActiveRef.current &&
                currentSongRef.current?.id === capturedSongId
              ) {
                gaplessQueuedForRef.current = {
                  currentId: capturedSongId,
                  nextId: nextTrack.id,
                  nextIdx: capturedNextIdx,
                };
              }
            })
            .catch(() => {
              if (gaplessResolvingKeyRef.current === pairKey) {
                gaplessResolvingKeyRef.current = null;
              }
            });
        }

        if (st.ended) {
          const isPremature = Boolean(song) && dur >= 15 && cur > 0.5 && cur < dur - 5;
          if (isPremature && song) {
            if (recoveryInFlightRef.current) return;
            const decision = nextRecoveryAction(
              recoveryStateRef.current,
              song.id,
              "premature EOF",
              { isPrematureEof: true }
            );
            recoveryStateRef.current = decision.nextState;
            if (decision.shouldRetry) {
              recoveryInFlightRef.current = true;
              const recoverEpoch = playbackEpochRef.current;
              const recoverGuard = streamGuardRef.current;
              const resumeSec = cur;
              clearRecoveryTimer();
              recoveryTimerRef.current = window.setTimeout(() => {
                recoveryTimerRef.current = null;
                if (
                  !alive ||
                  recoverEpoch !== playbackEpochRef.current ||
                  recoverGuard !== streamGuardRef.current ||
                  currentSongRef.current?.id !== song.id
                ) {
                  recoveryInFlightRef.current = false;
                  return;
                }
                api
                  .resolveStreamInfo(song.id, song.title, song.artist, decision.refreshUrl)
                  .then(async (fresh) => {
                    if (
                      !alive ||
                      recoverEpoch !== playbackEpochRef.current ||
                      recoverGuard !== streamGuardRef.current ||
                      currentSongRef.current?.id !== song.id
                    ) {
                      return;
                    }
                    setStreamInfo(fresh);
                    await api.audioStartTrack({
                      videoId: song.id,
                      streamUrl: fresh.stream_url,
                      mimeType: fresh.mime_type,
                      bitrateKbps: fresh.bitrate_kbps,
                      sourceLabel: fresh.source_label,
                      loudnessDb: fresh.loudness_db ?? null,
                      volume: effectiveVolume01({
                        volume: volumeRef.current,
                        muted: mutedRef.current,
                        preMuteVolume: preMuteVolumeRef.current,
                      }),
                    });
                    if (
                      !alive ||
                      recoverEpoch !== playbackEpochRef.current ||
                      recoverGuard !== streamGuardRef.current
                    ) {
                      return;
                    }
                    await api.audioControl("seek", resumeSec * 1000).catch(() => {});
                    if (!playingRef.current) await api.audioControl("pause").catch(() => {});
                  })
                  .catch(() => {
                    if (
                      !alive ||
                      recoverEpoch !== playbackEpochRef.current ||
                      recoverGuard !== streamGuardRef.current
                    ) {
                      return;
                    }
                    const nextCheck = nextRecoveryAction(
                      recoveryStateRef.current,
                      song.id,
                      "native premature EOF retry failed",
                      { isPrematureEof: true }
                    );
                    if (!nextCheck.shouldRetry) {
                      nativeAudioActiveRef.current = false;
                      setNativeAudioActive(false);
                      showToast(`Skipped "${song.title}": stream unavailable`);
                      stepQueueRef.current(1, true);
                    }
                  })
                  .finally(() => {
                    recoveryInFlightRef.current = false;
                  });
              }, decision.delayMs);
              return;
            }
            showToast(`Skipped "${song.title}": stream could not recover`);
          }
          const isRepeatOne = repeatModeRef.current === "one";
          if (isRepeatOne) {
            stepQueueRef.current(1, true);
          } else {
            nativeAudioActiveRef.current = false;
            setNativeAudioActive(false);
            stepQueueRef.current(1, true);
          }
        }
      } catch {
        // ignore transient IPC error
      } finally {
        polling = false;
      }
    }, 125);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [nativeAudioActive]);
}
