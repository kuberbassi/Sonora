import { useEffect } from "react";
import { api } from "../api";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import { RoomCode, roomIdentity } from "../together/crypto";
import { RoomSession, type RoomPlayer, type RoomView } from "../together/session";
import type { AppConfig, StreamPlaybackInfo, Track } from "../types";
import { fromRoomTrack, toRoomTrack, type PlaybackContextRef } from "../utils/appHelpers";
import type { PendingTransferState } from "./useConnectSync";

export type UseTogetherRoomArgs = {
  localSong: Track | null;
  queue: Track[];
  queueIndex: number;
  playing: boolean;
  seekEpoch: number;
  streamInfo: StreamPlaybackInfo | null;
  config: AppConfig | null;
  remoteTargetId: string | null;
  roomStarting: boolean;
  roomRef: React.MutableRefObject<RoomSession | null>;
  roomPlayerRef: React.MutableRefObject<RoomPlayer | null>;
  playingRef: React.MutableRefObject<boolean>;
  currentSecRef: React.MutableRefObject<number>;
  restoredAwaitingPlayRef: React.MutableRefObject<boolean>;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  seekLockUntilRef: React.MutableRefObject<number>;
  pendingTransferRef: React.MutableRefObject<PendingTransferState | null>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  applyCoreResult: (res: any) => unknown;
  playFromList: (
    tracks: Track[],
    index: number,
    opts?: {
      forceLocal?: boolean;
      preserveShuffleOrder?: boolean;
      context?: PlaybackContextRef | null;
    }
  ) => Promise<void> | void;
  appendToQueue: (track: Track) => void;
  stepQueue: (delta: number, autoEnded?: boolean) => Promise<void> | void;
  setCurrentSec: (sec: number) => void;
  setSeekEpoch: React.Dispatch<React.SetStateAction<number>>;
  setPlaying: (playing: boolean) => void;
  setRoomView: (view: RoomView | null) => void;
  setRoomStarting: (starting: boolean) => void;
  showToast: (message: string) => void;
};

export function useTogetherRoom(args: UseTogetherRoomArgs) {
  const {
    localSong,
    queue,
    queueIndex,
    playing,
    seekEpoch,
    streamInfo,
    config,
    remoteTargetId,
    roomStarting,
    roomRef,
    roomPlayerRef,
    playingRef,
    currentSecRef,
    restoredAwaitingPlayRef,
    nativeAudioActiveRef,
    seekLockUntilRef,
    pendingTransferRef,
    engineRef,
    applyCoreResult,
    playFromList,
    appendToQueue,
    stepQueue,
    setCurrentSec,
    setSeekEpoch,
    setPlaying,
    setRoomView,
    setRoomStarting,
    showToast,
  } = args;

  const roomSeek = (ms: number) => {
    const sec = Math.max(0, ms / 1000);
    seekLockUntilRef.current = Date.now() + 550;
    if (nativeAudioActiveRef.current) void api.audioControl("seek", sec * 1000).catch(() => {});
    else engineRef.current?.seek(sec);
    currentSecRef.current = sec;
    setCurrentSec(sec);
    setSeekEpoch((e) => e + 1);
    api
      .coreSetPlaybackStatus(playingRef.current ? "Playing" : "Paused", Math.round(sec * 1000))
      .catch(() => {});
  };

  const roomPlay = (on: boolean) => {
    restoredAwaitingPlayRef.current = false;
    if (nativeAudioActiveRef.current) {
      void api.audioControl(on ? "resume" : "pause").catch(() => {});
    } else if (on) {
      void engineRef.current?.play().catch(() => {});
    } else {
      engineRef.current?.pause();
    }
    playingRef.current = on;
    setPlaying(on);
    api
      .coreSetPlaybackStatus(on ? "Playing" : "Paused", Math.round(currentSecRef.current * 1000))
      .catch(() => {});
  };

  roomPlayerRef.current = {
    currentId: () => localSong?.id ?? null,
    current: () => toRoomTrack(localSong),
    upcoming: () =>
      queue
        .slice(queueIndex + 1)
        .map(toRoomTrack)
        .filter((track): track is NonNullable<typeof track> => Boolean(track)),
    upcomingIds: () => queue.slice(queueIndex + 1).map((track) => track.id),
    playing: () => playingRef.current,
    buffering: () => Boolean(pendingTransferRef.current) || Boolean(localSong && !streamInfo),
    positionMs: () => currentSecRef.current * 1000,
    setRate: (rate) => {
      if (!nativeAudioActiveRef.current) {
        engineRef.current?.setSpeed(rate * (config?.playback_speed || 1));
      }
    },
    play: () => roomPlay(true),
    pause: () => roomPlay(false),
    seekTo: roomSeek,
    load: (tracks, startMs, shouldPlay) => {
      const list = tracks.filter((t) => /^[A-Za-z0-9_-]{11}$/.test(t.id)).map(fromRoomTrack);
      if (!list.length) return;
      pendingTransferRef.current = {
        trackId: list[0].id,
        seekSec: startMs / 1000,
        shouldPlay,
        projectionStartedAt: Date.now(),
      };
      void playFromList(list, 0, {
        forceLocal: true,
        preserveShuffleOrder: true,
        context: null,
      });
    },
    replaceUpcoming: (tracks) => {
      const valid = tracks.filter((t) => /^[A-Za-z0-9_-]{11}$/.test(t.id)).map(fromRoomTrack);
      api
        .coreReplaceUpcoming(valid)
        .then((res) => applyCoreResult(res))
        .catch(() => {});
    },
    addToQueue: (track) => {
      if (/^[A-Za-z0-9_-]{11}$/.test(track.id)) appendToQueue(fromRoomTrack(track));
    },
    playNow: (track) => {
      if (/^[A-Za-z0-9_-]{11}$/.test(track.id)) {
        void playFromList([fromRoomTrack(track), ...queue.slice(queueIndex + 1)], 0);
      }
    },
    skipNext: () => {
      void stepQueue(1);
    },
    skipPrevious: () => {
      void stepQueue(-1);
    },
  };

  useEffect(() => {
    roomRef.current?.playerChanged();
  }, [localSong?.id, queue, playing, seekEpoch]);

  useEffect(() => () => roomRef.current?.stop(false), []);

  const leaveRoom = () => {
    roomRef.current?.stop(true);
    roomRef.current = null;
    setRoomView(null);
  };

  const startRoom = async (name: string, codeText: string | null, askToJoin: boolean) => {
    if (roomStarting || roomRef.current) return;
    if (remoteTargetId) {
      showToast("Switch playback to this computer to listen together");
      return;
    }
    setRoomStarting(true);
    try {
      const hosting = codeText === null;
      const code = hosting ? RoomCode.generate() : RoomCode.parse(codeText);
      if (!code) throw new Error("Enter a valid 12-character room code");
      const identity = await roomIdentity();
      const proxy = new Proxy({} as RoomPlayer, {
        get: (_, key) => (...callArgs: unknown[]) => {
          const player = roomPlayerRef.current;
          if (!player) return;
          const method = player[key as keyof RoomPlayer] as (...values: unknown[]) => unknown;
          return method(...callArgs);
        },
      });
      const room = new RoomSession(
        identity,
        await RoomCode.of(code),
        name.trim().slice(0, 40) || "Listener",
        hosting,
        proxy,
        setRoomView,
        showToast,
        askToJoin
      );
      roomRef.current = room;
      setRoomView(room.view);
      await room.start();
    } catch (error) {
      roomRef.current?.stop(false);
      roomRef.current = null;
      setRoomView(null);
      showToast(String(error));
    } finally {
      setRoomStarting(false);
    }
  };

  return { leaveRoom, startRoom };
}
