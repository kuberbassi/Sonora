import { useCallback, useEffect } from "react";
import { api } from "../api";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type {
  ConnectCTrack,
  ConnectRemoteDevice,
  ConnectSessionView,
  Track,
} from "../types";
import { parseDurationTextSec } from "../utils/appHelpers";

export type RemoteOptimisticState = {
  devId: string;
  playing?: boolean;
  track?: ConnectCTrack;
  queue?: ConnectCTrack[];
  posSec?: number;
  volumePct?: number;
  shuffle?: boolean;
  repeat?: "off" | "all" | "one";
  at: number;
};

export type PendingTransferState = {
  trackId: string;
  seekSec: number;
  shouldPlay: boolean;
  sourceDeviceId?: string;
  projectionStartedAt?: number;
};

export type UseConnectSyncArgs = {
  connectView: ConnectSessionView | null;
  localSong: Track | null;
  playing: boolean;
  currentSec: number;
  seekEpoch: number;
  queue: Track[];
  queueIndex: number;
  volume: number;
  shuffled: boolean;
  repeatMode: "off" | "all" | "one";
  remoteStateParsed: { dev: ConnectRemoteDevice; track: ConnectCTrack | null; playing: boolean } | null;
  remoteOptimistic: RemoteOptimisticState | null;
  effectiveCurrentSec: number;
  effectivePlaying: boolean;
  roomPhase: string | undefined;
  playingRef: React.MutableRefObject<boolean>;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  currentSecRef: React.MutableRefObject<number>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  pendingTransferRef: React.MutableRefObject<PendingTransferState | null>;
  playFromList: (
    tracks: Track[],
    index: number,
    opts?: { forceLocal?: boolean }
  ) => Promise<void> | void;
  showToast: (message: string) => void;
  setRemoteTargetId: (id: string | null) => void;
  setRemoteOptimistic: (val: RemoteOptimisticState | null) => void;
  setConnectPopoverOpen: (open: boolean) => void;
  setPlaying: (playing: boolean) => void;
};

export function useConnectSync(args: UseConnectSyncArgs) {
  const {
    connectView,
    localSong,
    playing,
    currentSec,
    seekEpoch,
    queue,
    queueIndex,
    volume,
    shuffled,
    repeatMode,
    remoteStateParsed,
    remoteOptimistic,
    effectiveCurrentSec,
    effectivePlaying,
    roomPhase,
    playingRef,
    nativeAudioActiveRef,
    currentSecRef,
    engineRef,
    pendingTransferRef,
    playFromList,
    showToast,
    setRemoteTargetId,
    setRemoteOptimistic,
    setConnectPopoverOpen,
    setPlaying,
  } = args;

  // Report local playback state to Your devices (Connect) when enrolled
  useEffect(() => {
    if (!connectView) return;
    const timer = window.setTimeout(() => {
      const snapshot = {
        track: localSong
          ? {
              id: localSong.id,
              title: localSong.title,
              artist: localSong.artist,
              thumb: localSong.thumbnail_url ?? null,
              length: localSong.duration_text ?? null,
              album: localSong.album_name ?? null,
            }
          : null,
        playing,
        pos: Math.max(0, Math.round(currentSec * 1000)),
        queue: queue
          .slice(Math.max(0, queueIndex + 1), Math.max(0, queueIndex + 1) + 40)
          .map((t) => ({
            id: t.id,
            title: t.title,
            artist: t.artist,
            thumb: t.thumbnail_url ?? null,
            length: t.duration_text ?? null,
            album: t.album_name ?? null,
          })),
        volume: Math.max(0, Math.min(1, volume / 100)),
        shuffle: shuffled,
        repeat: repeatMode,
      };
      api.connectReportLocalState(snapshot).catch(() => {});
    }, 140);
    return () => window.clearTimeout(timer);
  }, [
    Boolean(connectView),
    localSong?.id,
    playing,
    Math.floor(currentSec / 3),
    seekEpoch,
    queue.length,
    volume,
    shuffled,
    repeatMode,
  ]);

  const pullPlaybackFromDevice = useCallback(
    async (dev: ConnectRemoteDevice) => {
      const st = (dev.state ?? {}) as {
        track?: ConnectCTrack | null;
        queue?: ConnectCTrack[];
        pos?: number;
        playing?: boolean;
        volume?: number;
      };
      const shown = remoteStateParsed?.dev.id === dev.id ? remoteStateParsed : null;
      const optimistic =
        remoteOptimistic?.devId === dev.id &&
        remoteOptimistic.track?.id === shown?.track?.id
          ? remoteOptimistic
          : null;
      const transferTrack = optimistic?.track ?? st.track;
      if (!transferTrack?.id) {
        setRemoteTargetId(null);
        setRemoteOptimistic(null);
        setConnectPopoverOpen(false);
        showToast("Switched output to this computer");
        return;
      }
      const tail = optimistic?.queue ?? st.queue ?? [];
      const rawQueue = [
        transferTrack,
        ...(tail[0]?.id === transferTrack.id ? tail.slice(1) : tail),
      ];
      const mapped: Track[] = rawQueue.map((ct) => ({
        id: ct.id,
        title: ct.title,
        artist: ct.artist || "",
        album_name: ct.album ?? null,
        thumbnail_url: ct.thumb ?? null,
        duration_text: ct.length ?? null,
        is_explicit: false,
      }));
      const idx = 0;
      const basePosMs = typeof st.pos === "number" ? Math.max(0, st.pos) : 0;
      const elapsedMs =
        st.playing && dev.received_at > 0
          ? Math.max(0, Date.now() - dev.received_at)
          : 0;
      const durationMs = (parseDurationTextSec(transferTrack.length) ?? 0) * 1000;
      const projectedSec = shown
        ? effectiveCurrentSec
        : Math.min(durationMs || Number.MAX_SAFE_INTEGER, basePosMs + elapsedMs) / 1000;

      setRemoteTargetId(null);
      setRemoteOptimistic(null);
      pendingTransferRef.current = {
        trackId: mapped[idx].id,
        seekSec: projectedSec,
        shouldPlay: shown?.playing ?? Boolean(st.playing),
        sourceDeviceId: dev.id,
        projectionStartedAt: Date.now(),
      };
      await playFromList(mapped, idx, { forceLocal: true });
      setConnectPopoverOpen(false);
      showToast("Listening on this computer");
    },
    [playFromList, showToast, remoteStateParsed, remoteOptimistic, effectiveCurrentSec]
  );

  const handleSelectRemoteTarget = useCallback(
    async (dev: ConnectRemoteDevice) => {
      if (roomPhase === "live") {
        showToast("Leave the listening room to switch devices");
        return;
      }
      if (remoteStateParsed?.dev.id === dev.id) return;
      const remoteSnapshot = remoteStateParsed?.dev.state as
        | { track?: ConnectCTrack; queue?: ConnectCTrack[] }
        | undefined;
      const source = remoteSnapshot?.track
        ? [
            remoteSnapshot.track,
            ...(remoteSnapshot.queue ?? []).filter(
              (t) => t.id !== remoteSnapshot.track!.id
            ),
          ]
        : queue.slice(Math.max(0, queueIndex)).map((t) => ({
            id: t.id,
            title: t.title,
            artist: t.artist,
            thumb: t.thumbnail_url ?? null,
            length: t.duration_text ?? null,
            album: t.album_name ?? null,
          }));
      const transferAt = Date.now();
      try {
        if (source.length) {
          await api.connectTransferTo(
            dev.id,
            source.slice(0, 60),
            0,
            Math.max(0, Math.round(effectiveCurrentSec * 1000)),
            effectivePlaying
          );
          if (remoteStateParsed) {
            await api.connectSendCommand({
              to: remoteStateParsed.dev.id,
              action: "pause",
            });
          } else if (playingRef.current) {
            if (nativeAudioActiveRef.current) await api.audioControl("pause");
            else engineRef.current?.pause();
            playingRef.current = false;
            setPlaying(false);
            api
              .coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000))
              .catch(() => {});
          }
        }
        setRemoteTargetId(dev.id);
        setRemoteOptimistic(
          source[0]
            ? {
                devId: dev.id,
                track: source[0],
                queue: source.slice(1, 60),
                playing: effectivePlaying,
                posSec: effectiveCurrentSec,
                at: transferAt,
              }
            : null
        );
        setConnectPopoverOpen(false);
        showToast(`Listening on ${dev.name}`);
      } catch (error) {
        showToast(String(error));
      }
    },
    [
      roomPhase,
      remoteStateParsed,
      queue,
      queueIndex,
      effectiveCurrentSec,
      effectivePlaying,
      showToast,
    ]
  );

  const handleSelectLocalTarget = useCallback(
    async (pullFrom?: ConnectRemoteDevice | null) => {
      if (pullFrom) {
        await pullPlaybackFromDevice(pullFrom);
        return;
      }
      setRemoteTargetId(null);
      setRemoteOptimistic(null);
      setConnectPopoverOpen(false);
      showToast("Listening on this computer");
    },
    [pullPlaybackFromDevice, showToast]
  );

  const handleTransferredAway = useCallback(() => {
    if (playingRef.current) {
      if (nativeAudioActiveRef.current) {
        api.audioControl("pause").catch(() => {});
      } else {
        engineRef.current?.pause();
      }
      playingRef.current = false;
      setPlaying(false);
      api
        .coreSetPlaybackStatus("Paused", Math.round(currentSecRef.current * 1000))
        .catch(() => {});
    }
    setConnectPopoverOpen(false);
  }, []);

  return {
    pullPlaybackFromDevice,
    handleSelectRemoteTarget,
    handleSelectLocalTarget,
    handleTransferredAway,
  };
}
