import { useEffect } from "react";
import { api } from "../api";
import { formatDuration, type SonoraAudioEngine } from "../audio/AudioEngine";
import { nextRecoveryAction, type PlaybackRecoveryState } from "../audio/recoveryPolicy";
import { effectiveVolume01 } from "../audio/volumePolicy";
import type {
  AppConfig,
  LyricsBundle,
  RadioStation,
  SkipSegment,
  SongBio,
  StreamPlaybackInfo,
  Track,
} from "../types";
import { parseDurationTextSec } from "../utils/appHelpers";
import type { PendingTransferState } from "./useConnectSync";
import type { GaplessQueuedRef } from "./useNativeAudioPoll";

export type UseTrackLoaderArgs = {
  localSong: Track | null;
  playSeq: number;
  queue: Track[];
  queueIndex: number;
  config: AppConfig | null;
  configRef: React.MutableRefObject<AppConfig | null>;
  volumeRef: React.MutableRefObject<number>;
  mutedRef: React.MutableRefObject<boolean>;
  preMuteVolumeRef: React.MutableRefObject<number>;
  playingRef: React.MutableRefObject<boolean>;
  currentSecRef: React.MutableRefObject<number>;
  restoredAwaitingPlayRef: React.MutableRefObject<boolean>;
  playbackEpochRef: React.MutableRefObject<number>;
  streamGuardRef: React.MutableRefObject<number>;
  gaplessHandoffIdRef: React.MutableRefObject<string | null>;
  gaplessQueuedForRef: React.MutableRefObject<GaplessQueuedRef>;
  gaplessResolvingKeyRef: React.MutableRefObject<string | null>;
  gaplessNextStreamMapRef: React.MutableRefObject<Map<string, StreamPlaybackInfo>>;
  gaplessSkipStopRef: React.MutableRefObject<boolean>;
  lastGaplessCountRef: React.MutableRefObject<number>;
  activeRadioRef: React.MutableRefObject<RadioStation | null>;
  audioReadyRef: React.MutableRefObject<boolean>;
  pendingTransferRef: React.MutableRefObject<PendingTransferState | null>;
  pendingSeekRef: React.MutableRefObject<number | null>;
  seekLockUntilRef: React.MutableRefObject<number>;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  scrobbledCurrentRef: React.MutableRefObject<string | null>;
  ytmReportedRef: React.MutableRefObject<string | null>;
  playStartWallRef: React.MutableRefObject<number>;
  playHeardMsRef: React.MutableRefObject<number>;
  lastHeardPosition: React.MutableRefObject<number | null>;
  lastTickWallMsRef: React.MutableRefObject<number>;
  recoveryStateRef: React.MutableRefObject<PlaybackRecoveryState>;
  resetPlaybackRecovery: (trackId: string | null) => void;
  applyResolvedDurations: (map: Record<string, string>) => void;
  showToast: (message: string) => void;
  setActiveRadio: (station: RadioStation | null) => void;
  setLyrics: React.Dispatch<React.SetStateAction<LyricsBundle | null>>;
  setLyricsLoading: (loading: boolean) => void;
  setBio: (bio: SongBio | null) => void;
  setSkipSegments: (segs: SkipSegment[]) => void;
  setStreamInfo: (info: StreamPlaybackInfo | null) => void;
  setAudioReady: (ready: boolean) => void;
  setCurrentSec: (sec: number) => void;
  setDurationSec: (sec: number) => void;
  setNativeAudioActive: (active: boolean) => void;
  setSeekEpoch: React.Dispatch<React.SetStateAction<number>>;
  setPlaying: (playing: boolean) => void;
  setPlaybackError: (err: string | null) => void;
  setStreamBuffering: (buffering: boolean) => void;
};

export function useTrackLoader(args: UseTrackLoaderArgs): void {
  const {
    localSong,
    playSeq,
    queue,
    queueIndex,
    config,
    configRef,
    volumeRef,
    mutedRef,
    preMuteVolumeRef,
    playingRef,
    currentSecRef,
    restoredAwaitingPlayRef,
    playbackEpochRef,
    streamGuardRef,
    gaplessHandoffIdRef,
    gaplessQueuedForRef,
    gaplessResolvingKeyRef,
    gaplessNextStreamMapRef,
    gaplessSkipStopRef,
    lastGaplessCountRef,
    activeRadioRef,
    audioReadyRef,
    pendingTransferRef,
    pendingSeekRef,
    seekLockUntilRef,
    nativeAudioActiveRef,
    engineRef,
    scrobbledCurrentRef,
    ytmReportedRef,
    playStartWallRef,
    playHeardMsRef,
    lastHeardPosition,
    lastTickWallMsRef,
    recoveryStateRef,
    resetPlaybackRecovery,
    applyResolvedDurations,
    showToast,
    setActiveRadio,
    setLyrics,
    setLyricsLoading,
    setBio,
    setSkipSegments,
    setStreamInfo,
    setAudioReady,
    setCurrentSec,
    setDurationSec,
    setNativeAudioActive,
    setSeekEpoch,
    setPlaying,
    setPlaybackError,
    setStreamBuffering,
  } = args;

  const activeVideoKey = localSong ? `${localSong.id}:${localSong.queue_item_id ?? 0}:${playSeq}` : "";
  useEffect(() => {
    const currentSong = localSong;
    if (!currentSong) return;
    if (restoredAwaitingPlayRef.current) return;

    let cancelled = false;
    const epoch = playbackEpochRef.current;
    const guard = streamGuardRef.current;
    const stale = () =>
      cancelled || playbackEpochRef.current !== epoch || streamGuardRef.current !== guard;
    const isLocalTrack = currentSong.id.startsWith("local_");
    const isGaplessHandoff = gaplessHandoffIdRef.current === currentSong.id;
    gaplessHandoffIdRef.current = null;
    gaplessQueuedForRef.current = null;
    gaplessResolvingKeyRef.current = null;

    activeRadioRef.current = null;
    setActiveRadio(null);
    setLyrics(null);
    setBio(null);
    setSkipSegments([]);
    const optimisticDur = currentSong.duration_ms
      ? currentSong.duration_ms / 1000
      : parseDurationTextSec(currentSong.duration_text) ?? 0;

    if (!isGaplessHandoff) {
      setStreamInfo(null);
      audioReadyRef.current = false;
      setAudioReady(false);
      const pendingInit =
        pendingTransferRef.current?.trackId === currentSong.id
          ? pendingTransferRef.current.seekSec
          : pendingSeekRef.current ?? 0;
      setCurrentSec(pendingInit);
      setDurationSec(optimisticDur);
      lastGaplessCountRef.current = 0;
      engineRef.current?.stopImmediate();
      if (nativeAudioActiveRef.current) {
        nativeAudioActiveRef.current = false;
        setNativeAudioActive(false);
      }
      scrobbledCurrentRef.current = null;
      ytmReportedRef.current = null;
      resetPlaybackRecovery(currentSong.id);
      playStartWallRef.current = Date.now();
      playHeardMsRef.current = 0;
      lastHeardPosition.current = null;
      lastTickWallMsRef.current = Date.now();
    }

    const nextQueued =
      queueIndex >= 0 && queueIndex + 1 < queue.length ? queue[queueIndex + 1] : null;
    const prefetchTimer =
      nextQueued &&
      (configRef.current?.audio_backend === "WebAudio" ||
        Math.abs((configRef.current?.playback_speed || 1.0) - 1.0) >= 0.01)
        ? window.setTimeout(() => {
            api.prefetchStream(nextQueued.id, nextQueued.title, nextQueued.artist).catch(() => {});
          }, 8000)
        : null;

    const knownDurationS = currentSong.duration_ms
      ? Math.round(currentSong.duration_ms / 1000)
      : parseDurationTextSec(currentSong.duration_text);
    const handoffInfo = isGaplessHandoff
      ? gaplessNextStreamMapRef.current.get(currentSong.id) ?? null
      : null;
    let lyricRequest = 0;
    const requestLyrics = (duration?: number | null) => {
      const sequence = ++lyricRequest;
      setLyricsLoading(true);
      api
        .fetchLyrics(
          currentSong.id,
          currentSong.title,
          currentSong.artist,
          currentSong.album_name,
          duration ?? undefined
        )
        .then((result) => {
          if (!stale() && sequence === lyricRequest) setLyrics((previous) => result ?? previous);
        })
        .catch(() => {})
        .finally(() => {
          if (!stale() && sequence === lyricRequest) setLyricsLoading(false);
        });
    };

    if (isGaplessHandoff) {
      setAudioReady(true);
      gaplessNextStreamMapRef.current.delete(currentSong.id);
      if (handoffInfo) {
        setStreamInfo(handoffInfo);
        engineRef.current?.setTrackLoudnessDb(handoffInfo.loudness_db ?? null);
        if (handoffInfo.duration_sec && handoffInfo.duration_sec > 0) {
          setDurationSec(handoffInfo.duration_sec);
          applyResolvedDurations({ [currentSong.id]: formatDuration(handoffInfo.duration_sec) });
        }
        api
          .audioSyncProcessing(
            effectiveVolume01({
              volume: volumeRef.current,
              muted: mutedRef.current,
              preMuteVolume: preMuteVolumeRef.current,
            }),
            handoffInfo.loudness_db ?? null
          )
          .catch(() => {});
      }
      api
        .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
        .catch(() => {});
    } else {
      (async () => {
        try {
          const info = await api.resolveStreamInfo(
            currentSong.id,
            currentSong.title,
            currentSong.artist
          );
          if (stale()) return;
          setStreamInfo(info);
          if (
            info.source_label.startsWith("LIVE") ||
            info.mime_type.toLowerCase().includes("mpegurl")
          ) {
            setDurationSec(0);
          } else if (info.duration_sec && info.duration_sec > 0) {
            setDurationSec(info.duration_sec);
            applyResolvedDurations({ [currentSong.id]: formatDuration(info.duration_sec) });
            if (!knownDurationS) requestLyrics(info.duration_sec);
          }
          engineRef.current?.setTrackLoudnessDb(info.loudness_db ?? null);
          const isLiveSource =
            info.source_label.startsWith("LIVE") ||
            info.mime_type.toLowerCase().includes("mpegurl");
          const canNative =
            !isLiveSource &&
            config?.audio_backend !== "WebAudio" &&
            Math.abs((config?.playback_speed || 1.0) - 1.0) < 0.01 &&
            typeof (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !==
              "undefined";
          let usedNative = false;
          if (canNative) {
            try {
              await api.audioStartTrack({
                videoId: currentSong.id,
                streamUrl: info.stream_url,
                mimeType: info.mime_type,
                bitrateKbps: info.bitrate_kbps,
                sourceLabel: info.source_label,
                loudnessDb: info.loudness_db ?? null,
                volume: effectiveVolume01({
                  volume: volumeRef.current,
                  muted: mutedRef.current,
                  preMuteVolume: preMuteVolumeRef.current,
                }),
              });
              if (stale()) return;
              nativeAudioActiveRef.current = true;
              setNativeAudioActive(true);
              usedNative = true;
            } catch {
              if (stale()) return;
              usedNative = false;
            }
          }
          if (!usedNative) {
            nativeAudioActiveRef.current = false;
            setNativeAudioActive(false);
            await engineRef.current?.loadAndPlay(info.stream_url, config?.playback_speed || 1.0);
          }
          if (stale()) return;
          const requestedSeek = pendingSeekRef.current;
          pendingSeekRef.current = null;
          if (requestedSeek !== null) {
            if (usedNative) await api.audioControl("seek", requestedSeek * 1000);
            else engineRef.current?.seek(requestedSeek);
            currentSecRef.current = requestedSeek;
            setCurrentSec(requestedSeek);
          }
          if (stale()) return;
          if (!playingRef.current) {
            if (usedNative) await api.audioControl("pause").catch(() => {});
            else engineRef.current?.pause();
          }
          if (stale()) return;
          audioReadyRef.current = true;
          setAudioReady(true);
          if (pendingTransferRef.current?.trackId === currentSong.id) {
            const xfer = pendingTransferRef.current;
            pendingTransferRef.current = null;
            const projected =
              xfer.seekSec +
              (xfer.shouldPlay && xfer.projectionStartedAt
                ? Math.max(0, Date.now() - xfer.projectionStartedAt) / 1000
                : 0);
            const target = Math.min(optimisticDur || Number.MAX_SAFE_INTEGER, projected);
            if (target > 0) {
              seekLockUntilRef.current = Date.now() + 550;
              if (usedNative) {
                await api.audioControl("seek", target * 1000).catch(() => {});
              } else {
                engineRef.current?.seek(target);
              }
              setCurrentSec(target);
              setSeekEpoch((e) => e + 1);
            }
            if (xfer.sourceDeviceId && xfer.shouldPlay) {
              api
                .connectSendCommand({ to: xfer.sourceDeviceId, action: "pause" })
                .catch((error) => showToast(String(error)));
            }
            if (!xfer.shouldPlay) {
              if (usedNative) {
                await api.audioControl("pause").catch(() => {});
              } else {
                engineRef.current?.pause();
              }
              playingRef.current = false;
              setPlaying(false);
              api.coreSetPlaybackStatus("Paused", Math.round(target * 1000)).catch(() => {});
            }
          }
          api
            .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
            .catch(() => {});
        } catch (e) {
          const msg = String(e).replace(/^invalid response payload:\s*/i, "");
          if (stale() || msg.includes("AbortError")) return;
          const decision = nextRecoveryAction(recoveryStateRef.current, currentSong.id, msg);
          recoveryStateRef.current = decision.nextState;
          if (!decision.shouldRetry) {
            setPlaying(false);
            playingRef.current = false;
            setPlaybackError(msg);
            setStreamBuffering(false);
            setAudioReady(false);
            showToast(`Playback failed: ${msg}`);
            return;
          }
          try {
            const retryInfo = await api.resolveStreamInfo(
              currentSong.id,
              currentSong.title,
              currentSong.artist,
              decision.refreshUrl
            );
            if (stale()) return;
            setStreamInfo(retryInfo);
            engineRef.current?.setTrackLoudnessDb(retryInfo.loudness_db ?? null);
            await engineRef.current?.loadAndPlay(
              retryInfo.stream_url,
              config?.playback_speed || 1.0
            );
            if (stale()) return;
            if (pendingSeekRef.current !== null) engineRef.current?.seek(pendingSeekRef.current);
            pendingSeekRef.current = null;
            if (!playingRef.current) engineRef.current?.pause();
            audioReadyRef.current = true;
            setAudioReady(true);
            api
              .scrobbleEvent(currentSong, false, playStartWallRef.current, currentSong.duration_ms)
              .catch(() => {});
          } catch (retryErr) {
            const retryMsg = String(retryErr).replace(/^invalid response payload:\s*/i, "");
            if (!stale() && !retryMsg.includes("AbortError")) {
              setPlaying(false);
              playingRef.current = false;
              setPlaybackError(retryMsg);
              setStreamBuffering(false);
              setAudioReady(false);
              showToast(`Playback failed: ${retryMsg}`);
            }
          }
        }
      })();
    }

    requestLyrics(handoffInfo?.duration_sec ?? knownDurationS);

    if (!isLocalTrack) {
      api
        .fetchSponsorblock(currentSong.id)
        .then((segs) => {
          if (!stale()) setSkipSegments(segs);
        })
        .catch(() => {});
    }

    api
      .fetchSongBio(currentSong.title, currentSong.artist)
      .then((b) => {
        if (!stale()) setBio(b);
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (prefetchTimer !== null) window.clearTimeout(prefetchTimer);
      engineRef.current?.stopImmediate();
      if (nativeAudioActiveRef.current) {
        if (gaplessSkipStopRef.current) {
          gaplessSkipStopRef.current = false;
        } else {
          nativeAudioActiveRef.current = false;
          setNativeAudioActive(false);
          api.audioControl("stop").catch(() => {});
        }
      }
    };
  }, [activeVideoKey]);
}
