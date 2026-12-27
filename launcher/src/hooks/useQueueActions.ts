import { useCallback, useRef } from "react";
import { api } from "../api";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { PlaybackRecoveryState } from "../audio/recoveryPolicy";
import type {
  AppConfig,
  ConnectCTrack,
  ConnectRemoteDevice,
  PlayEntry,
  PlaylistSummary,
  RadioStation,
  Track,
} from "../types";
import {
  connectTrack,
  toRoomTrack,
  type PlaybackContextRef,
} from "../utils/appHelpers";
import type { RoomSession } from "../together/session";
import type { RemoteOptimisticState } from "./useConnectSync";

export type UseQueueActionsArgs = {
  config: AppConfig | null;
  playlists: PlaylistSummary[];
  effectiveQueue: Track[];
  effectiveQueueIndex: number;
  effectivePlaying: boolean;
  effectiveCurrentSec: number;
  remoteStateParsed: { dev: ConnectRemoteDevice; track: ConnectCTrack | null } | null;
  roomPicksPlayNow: boolean;
  roomRef: React.MutableRefObject<RoomSession | null>;
  activeRadioRef: React.MutableRefObject<RadioStation | null>;
  audioReadyRef: React.MutableRefObject<boolean>;
  playingRef: React.MutableRefObject<boolean>;
  currentSecRef: React.MutableRefObject<number>;
  currentSongRef: React.MutableRefObject<Track | null>;
  queueRef: React.MutableRefObject<Track[]>;
  queueIndexRef: React.MutableRefObject<number>;
  repeatModeRef: React.MutableRefObject<"off" | "all" | "one">;
  shuffledRef: React.MutableRefObject<boolean>;
  playbackEpochRef: React.MutableRefObject<number>;
  streamGuardRef: React.MutableRefObject<number>;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  scrobbledCurrentRef: React.MutableRefObject<string | null>;
  ytmReportedRef: React.MutableRefObject<string | null>;
  playStartWallRef: React.MutableRefObject<number>;
  recordedPlayAtRef: React.MutableRefObject<number>;
  playHeardMsRef: React.MutableRefObject<number>;
  lastHeardPosition: React.MutableRefObject<number | null>;
  lastTickWallMsRef: React.MutableRefObject<number>;
  stepQueueRef: React.MutableRefObject<(delta: number, autoEnded?: boolean) => void>;
  recoveryStateRef: React.MutableRefObject<PlaybackRecoveryState>;
  resetPlaybackRecovery: (trackId: string | null) => void;
  applyCoreResult: (res: any) => { currentIndex: number; tracks: Track[] } | null;
  beginLocalTrackTransition: (song: Track) => void;
  rememberPlaybackContext: (ctx: PlaybackContextRef | null) => void;
  reportCompletedListen: (excludeNextIdx?: number) => void;
  reportCompletedListenRef: React.MutableRefObject<(excludeNextIdx?: number) => void>;
  seekSecSynced: (sec: number) => void;
  togglePlay: () => void;
  touchPlaylist: (id: string) => void;
  setRemoteOptimistic: React.Dispatch<React.SetStateAction<RemoteOptimisticState | null>>;
  setPlaylists: (pls: PlaylistSummary[]) => void;
  setRecent: (entries: PlayEntry[]) => void;
  setCurrentSec: (sec: number) => void;
  setSeekEpoch: React.Dispatch<React.SetStateAction<number>>;
  setNativeAudioActive: (active: boolean) => void;
  setAudioReady: (ready: boolean) => void;
  setPlaying: (playing: boolean) => void;
  showToast: (message: string) => void;
};

export function useQueueActions(args: UseQueueActionsArgs) {
  const {
    config,
    playlists,
    effectiveQueue,
    effectiveQueueIndex,
    effectivePlaying,
    effectiveCurrentSec,
    remoteStateParsed,
    roomPicksPlayNow,
    roomRef,
    activeRadioRef,
    audioReadyRef,
    playingRef,
    currentSecRef,
    currentSongRef,
    queueRef,
    queueIndexRef,
    repeatModeRef,
    shuffledRef,
    playbackEpochRef,
    streamGuardRef,
    nativeAudioActiveRef,
    engineRef,
    scrobbledCurrentRef,
    ytmReportedRef,
    playStartWallRef,
    recordedPlayAtRef,
    playHeardMsRef,
    lastHeardPosition,
    lastTickWallMsRef,
    stepQueueRef,
    resetPlaybackRecovery,
    applyCoreResult,
    beginLocalTrackTransition,
    rememberPlaybackContext,
    reportCompletedListen,
    reportCompletedListenRef,
    seekSecSynced,
    togglePlay,
    touchPlaylist,
    setRemoteOptimistic,
    setPlaylists,
    setRecent,
    setCurrentSec,
    setSeekEpoch,
    setNativeAudioActive,
    setAudioReady,
    setPlaying,
    showToast,
  } = args;

  const playFromList = useCallback(
    async (
      list: Track[],
      index: number,
      opts?: {
        forceLocal?: boolean;
        preserveAutoplayIds?: boolean;
        preserveShuffleOrder?: boolean;
        pushPrevToHistory?: boolean;
        prependToBackStack?: Track[];
        context?: PlaybackContextRef | null;
      }
    ) => {
      const song = list[index];
      if (!song) return;
      if (
        !opts?.forceLocal &&
        roomRef.current &&
        !roomRef.current.hosting &&
        roomRef.current.view.phase === "live"
      ) {
        const shared = toRoomTrack(song);
        if (shared) roomRef.current.suggest(shared, roomPicksPlayNow);
        else showToast("This track cannot be shared in a room");
        return;
      }
      if (opts && "context" in opts) {
        rememberPlaybackContext(opts.context ?? null);
      }
      if (!opts?.forceLocal && remoteStateParsed) {
        const cTracks: ConnectCTrack[] = list.slice(index, index + 60).map((t) => ({
          id: t.id,
          title: t.title,
          artist: t.artist,
          thumb: t.thumbnail_url ?? null,
          length: t.duration_text ?? null,
          album: t.album_name ?? null,
        }));
        setRemoteOptimistic({
          devId: remoteStateParsed.dev.id,
          track: cTracks[0],
          queue: cTracks.slice(1),
          playing: true,
          posSec: 0,
          at: Date.now(),
        });
        api
          .connectTransferTo(remoteStateParsed.dev.id, cTracks, 0, 0, true)
          .catch((e) => showToast(String(e)));
        return;
      }
      if (!opts?.preserveAutoplayIds) {
        reportCompletedListen();
      }
      streamGuardRef.current += 1;
      const preserveShuffle = !opts?.preserveShuffleOrder && shuffledRef.current;
      try {
        const res = await api.corePlayTracks(list, index, opts?.context?.id ?? null, false, {
          preserveShuffle,
          seed: Date.now(),
        });
        const projected = applyCoreResult(res);
        if (!projected || projected.currentIndex < 0) return;
        const active = projected.tracks[projected.currentIndex] ?? res.active ?? song;
        beginLocalTrackTransition(active);
      } catch (e) {
        showToast(String(e));
      }
    },
    [
      reportCompletedListenRef,
      applyCoreResult,
      beginLocalTrackTransition,
      rememberPlaybackContext,
      remoteStateParsed,
      roomPicksPlayNow,
      showToast,
    ]
  );

  const playShuffled = useCallback(
    async (list: Track[], context?: PlaybackContextRef | null) => {
      if (list.length === 0) return;
      if (context !== undefined) rememberPlaybackContext(context ?? null);
      reportCompletedListen();
      streamGuardRef.current += 1;
      try {
        const res = await api.corePlayTracks(list, 0, context?.id ?? null, false, {
          startShuffled: true,
          seed: Date.now(),
        });
        const projected = applyCoreResult(res);
        if (!projected || projected.currentIndex < 0) return;
        const active = projected.tracks[projected.currentIndex] ?? res.active;
        if (active) beginLocalTrackTransition(active);
      } catch (e) {
        showToast(String(e));
      }
    },
    [
      rememberPlaybackContext,
      reportCompletedListen,
      applyCoreResult,
      beginLocalTrackTransition,
      showToast,
    ]
  );

  const selectQueueIndex = useCallback(
    async (idx: number) => {
      if (remoteStateParsed) {
        if (idx === 0 && remoteStateParsed.track) {
          if (!effectivePlaying) togglePlay();
          return;
        }
        const track = effectiveQueue[idx];
        if (!track) return;
        await api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: "jump",
            pos: idx - effectiveQueueIndex - 1,
            track: {
              id: track.id,
              title: track.title,
              artist: track.artist,
              thumb: track.thumbnail_url,
              length: track.duration_text,
              album: track.album_name,
            },
          })
          .catch((error) => showToast(String(error)));
        return;
      }
      if (idx < 0 || idx >= queueRef.current.length) return;
      if (idx === queueIndexRef.current) {
        if (!effectivePlaying) togglePlay();
        return;
      }
      reportCompletedListen(idx);
      streamGuardRef.current += 1;
      try {
        const res = await api.coreJumpToIndex(idx);
        const projected = applyCoreResult(res);
        if (!projected || projected.currentIndex < 0) return;
        const active = projected.tracks[projected.currentIndex] ?? res.track;
        if (active) beginLocalTrackTransition(active);
      } catch (e) {
        showToast(String(e));
      }
    },
    [
      effectivePlaying,
      togglePlay,
      reportCompletedListen,
      applyCoreResult,
      beginLocalTrackTransition,
      remoteStateParsed,
      effectiveQueue,
      effectiveQueueIndex,
      showToast,
    ]
  );

  const insertPlayNext = useCallback(
    (track: Track) => {
      if (roomRef.current && !roomRef.current.hosting && roomRef.current.view.phase === "live") {
        const shared = toRoomTrack(track);
        if (shared) roomRef.current.suggest(shared, false);
        else showToast("This track cannot be shared in a room");
        return;
      }
      if (remoteStateParsed) {
        api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: "playNext",
            tracks: [
              {
                id: track.id,
                title: track.title,
                artist: track.artist,
                thumb: track.thumbnail_url,
                length: track.duration_text,
                album: track.album_name,
              },
            ],
          })
          .catch((error) => showToast(String(error)));
        return;
      }
      if (queueRef.current.length === 0 || queueIndexRef.current < 0) {
        void playFromList([track], 0);
        return;
      }
      api
        .coreEnqueueNext([track])
        .then((res) => {
          applyCoreResult(res);
          showToast(`Playing "${track.title}" next`);
        })
        .catch((e) => showToast(String(e)));
    },
    [remoteStateParsed, applyCoreResult, playFromList, showToast]
  );

  const appendToQueue = useCallback(
    (track: Track) => {
      if (roomRef.current && !roomRef.current.hosting && roomRef.current.view.phase === "live") {
        const shared = toRoomTrack(track);
        if (shared) roomRef.current.suggest(shared, false);
        else showToast("This track cannot be shared in a room");
        return;
      }
      if (remoteStateParsed) {
        api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: "addToQueue",
            tracks: [
              {
                id: track.id,
                title: track.title,
                artist: track.artist,
                thumb: track.thumbnail_url,
                length: track.duration_text,
                album: track.album_name,
              },
            ],
          })
          .catch((error) => showToast(String(error)));
        return;
      }
      if (queueRef.current.length === 0 || queueIndexRef.current < 0) {
        void playFromList([track], 0);
        return;
      }
      api
        .coreEnqueueLast([track])
        .then((res) => {
          applyCoreResult(res);
          showToast(`Added "${track.title}" to queue`);
        })
        .catch((e) => showToast(String(e)));
    },
    [remoteStateParsed, applyCoreResult, playFromList, showToast]
  );

  const removeQueueItem = useCallback(
    async (index: number) => {
      if (remoteStateParsed) {
        const track = effectiveQueue[index];
        if (!track || index <= effectiveQueueIndex) return;
        await api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: "remove",
            pos: index - effectiveQueueIndex - 1,
            track: connectTrack(track),
          })
          .catch((error) => showToast(String(error)));
        return;
      }
      const current = queueIndexRef.current;
      if (index <= current || index >= queueRef.current.length) return;
      try {
        const res = await api.coreRemoveQueueItem(index);
        const projected = applyCoreResult(res);
        if (
          projected &&
          res.changed !== null &&
          res.changed !== undefined &&
          projected.currentIndex >= 0
        ) {
          const active = projected.tracks[projected.currentIndex];
          if (active) beginLocalTrackTransition(active);
        }
      } catch (e) {
        showToast(String(e));
      }
    },
    [
      remoteStateParsed,
      effectiveQueue,
      effectiveQueueIndex,
      applyCoreResult,
      beginLocalTrackTransition,
      showToast,
    ]
  );

  const moveQueueItem = useCallback(
    async (from: number, to: number) => {
      if (remoteStateParsed) {
        const track = effectiveQueue[from];
        if (!track || from <= effectiveQueueIndex || to <= effectiveQueueIndex) return;
        await api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: "move",
            pos: from - effectiveQueueIndex - 1,
            value: to - effectiveQueueIndex - 1,
            track: connectTrack(track),
          })
          .catch((error) => showToast(String(error)));
        return;
      }
      const current = queueIndexRef.current;
      if (
        from <= current ||
        to <= current ||
        from >= queueRef.current.length ||
        to >= queueRef.current.length
      ) {
        return;
      }
      try {
        const res = await api.coreMoveQueueItem(from, to);
        applyCoreResult(res);
      } catch (e) {
        showToast(String(e));
      }
    },
    [remoteStateParsed, effectiveQueue, effectiveQueueIndex, applyCoreResult, showToast]
  );

  const clearUpcoming = useCallback(async () => {
    if (remoteStateParsed) {
      try {
        for (let index = effectiveQueue.length - 1; index > effectiveQueueIndex; index--) {
          await api.connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: "remove",
            pos: index - effectiveQueueIndex - 1,
            track: connectTrack(effectiveQueue[index]),
          });
        }
      } catch (error) {
        showToast(String(error));
      }
      return;
    }
    try {
      const res = await api.coreClearUpcoming();
      applyCoreResult(res);
    } catch (e) {
      showToast(String(e));
    }
  }, [remoteStateParsed, effectiveQueue, effectiveQueueIndex, applyCoreResult, showToast]);

  const saveQueuePlaylist = useCallback(async () => {
    if (!effectiveQueue.length) return;
    const name = `Queue \u00b7 ${new Date().toLocaleDateString()}`;
    try {
      const existing = new Set(playlists.map((playlist) => playlist.id));
      const updated = await api.createPlaylist(name);
      const created = updated.find(
        (playlist) => !existing.has(playlist.id) && playlist.name === name
      );
      if (!created) throw new Error("Couldn't identify the new playlist");
      for (const track of effectiveQueue) await api.addTrackToPlaylist(created.id, track);
      setPlaylists((await api.bootstrap()).playlists);
      touchPlaylist(created.id);
      showToast(`Saved "${name}"`);
    } catch (error) {
      showToast(String(error));
    }
  }, [effectiveQueue, playlists, touchPlaylist, showToast]);

  const radioRequestEpochRef = useRef<number>(0);
  const startRadioFor = useCallback(
    async (seed: Track) => {
      const radioEpoch = ++radioRequestEpochRef.current;
      const contextSnapshot = queueRef.current;
      await playFromList([seed], 0, { preserveShuffleOrder: true });
      const activeEpoch = playbackEpochRef.current;
      const activeGuard = streamGuardRef.current;
      showToast(`Starting radio from ${seed.title}`);
      try {
        const nextTracks = await api.fetchRecommendedUpNext(seed, contextSnapshot);
        if (
          radioRequestEpochRef.current !== radioEpoch ||
          playbackEpochRef.current !== activeEpoch ||
          streamGuardRef.current !== activeGuard ||
          currentSongRef.current?.id !== seed.id
        ) {
          return;
        }
        const res = await api.coreAppendAutoplay(nextTracks, Date.now());
        applyCoreResult(res);
        if (res.added === 0) {
          showToast("No additional radio tracks found");
          return;
        }
        showToast(`Radio ready (${res.added} up next)`);
      } catch (e) {
        if (radioRequestEpochRef.current === radioEpoch) {
          showToast(String(e));
        }
      }
    },
    [playFromList, applyCoreResult, showToast]
  );

  const lastManualStepAtRef = useRef(0);
  const stepQueue = useCallback(
    async (delta: number, autoEnded = false) => {
      if (activeRadioRef.current) return;
      if (autoEnded && !audioReadyRef.current) return;
      if (!autoEnded) {
        const now = performance.now();
        if (now - lastManualStepAtRef.current < 160) return;
        lastManualStepAtRef.current = now;
      } else {
        audioReadyRef.current = false;
      }
      if (roomRef.current && !roomRef.current.hosting && roomRef.current.view.phase === "live") {
        if (!autoEnded) roomRef.current.intercept({ kind: delta >= 0 ? "next" : "previous" });
        return;
      }
      if (!autoEnded && remoteStateParsed) {
        if (delta < 0 && effectiveCurrentSec > 3.0) {
          seekSecSynced(0);
          return;
        }
        setRemoteOptimistic((prev) => ({
          devId: remoteStateParsed.dev.id,
          ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
          posSec: 0,
          at: Date.now(),
        }));
        api
          .connectSendCommand({
            to: remoteStateParsed.dev.id,
            action: delta >= 0 ? "next" : "previous",
          })
          .catch(() => {});
        return;
      }
      const curQueue = queueRef.current;
      const curIdx = queueIndexRef.current;
      const activeSong = curIdx >= 0 ? curQueue[curIdx] ?? null : null;
      if (curQueue.length === 0) return;

      if (autoEnded && repeatModeRef.current === "one") {
        reportCompletedListen();
        resetPlaybackRecovery(activeSong?.id ?? null);
        scrobbledCurrentRef.current = null;
        ytmReportedRef.current = null;
        playStartWallRef.current = Date.now();
        recordedPlayAtRef.current = Math.max(Date.now(), recordedPlayAtRef.current + 1);
        const res = await api.coreNextTrack(true).catch(() => null);
        if (res) applyCoreResult(res);
        if (activeSong) {
          api.recordPlay(activeSong, null, recordedPlayAtRef.current).then(setRecent).catch(() => {});
        }
        playHeardMsRef.current = 0;
        lastHeardPosition.current = null;
        lastTickWallMsRef.current = Date.now();
        setCurrentSec(0);
        setSeekEpoch((e) => e + 1);
        if (nativeAudioActiveRef.current) {
          nativeAudioActiveRef.current = false;
          setNativeAudioActive(false);
          if (activeSong) beginLocalTrackTransition(activeSong);
          return;
        }
        if (engineRef.current) {
          engineRef.current
            .restartCurrent()
            .then(() => {
              audioReadyRef.current = true;
              setAudioReady(true);
              api.coreSetPlaybackStatus("Playing", 0).catch(() => {});
            })
            .catch(() => {
              if (activeSong) beginLocalTrackTransition(activeSong);
            });
        } else if (activeSong) {
          beginLocalTrackTransition(activeSong);
        }
        return;
      }

      if (!autoEnded && delta < 0) {
        const res = await api
          .corePreviousTrack(Math.round(currentSecRef.current * 1000))
          .catch(() => null);
        if (!res) return;
        const projected = applyCoreResult(res);
        if (!projected) return;
        if (res.restarted) {
          seekSecSynced(0);
          return;
        }
        if (res.track) {
          reportCompletedListen();
          streamGuardRef.current += 1;
          beginLocalTrackTransition(res.track);
        }
        return;
      }

      reportCompletedListen(curIdx + 1);
      const nextRes = await api.coreNextTrack(autoEnded).catch(() => null);
      if (!nextRes) return;
      const nextProjected = applyCoreResult(nextRes);
      if (!nextProjected) return;
      if (nextRes.track) {
        streamGuardRef.current += 1;
        beginLocalTrackTransition(nextRes.track);
        return;
      }

      if (config?.auto_play_radio && activeSong) {
        const epoch = playbackEpochRef.current;
        const guard = streamGuardRef.current;
        try {
          const more = await api.fetchRecommendedUpNext(activeSong, queueRef.current);
          if (epoch !== playbackEpochRef.current || guard !== streamGuardRef.current) return;
          if (queueRef.current.length > queueIndexRef.current + 1) {
            void stepQueueRef.current(1, autoEnded);
            return;
          }
          const appendRes = await api.coreAppendAutoplay(more, Date.now());
          const appendedProjected = applyCoreResult(appendRes);
          if (!appendedProjected) return;
          if (appendRes.added > 0) {
            const advanceRes = await api.coreNextTrack(autoEnded);
            const advProjected = applyCoreResult(advanceRes);
            if (advProjected && advanceRes.track) {
              streamGuardRef.current += 1;
              beginLocalTrackTransition(advanceRes.track);
              return;
            }
          }
          playingRef.current = false;
          setPlaying(false);
          api
            .coreSetPlaybackStatus("Ended", Math.round(currentSecRef.current * 1000))
            .catch(() => {});
        } catch {
          if (epoch === playbackEpochRef.current && guard === streamGuardRef.current) {
            playingRef.current = false;
            setPlaying(false);
            api
              .coreSetPlaybackStatus("Ended", Math.round(currentSecRef.current * 1000))
              .catch(() => {});
          }
        }
      } else {
        playingRef.current = false;
        setPlaying(false);
        api
          .coreSetPlaybackStatus("Ended", Math.round(currentSecRef.current * 1000))
          .catch(() => {});
      }
    },
    [
      config?.auto_play_radio,
      applyCoreResult,
      beginLocalTrackTransition,
      reportCompletedListenRef,
      seekSecSynced,
      remoteStateParsed,
      effectiveCurrentSec,
    ]
  );
  stepQueueRef.current = stepQueue;

  return {
    playFromList,
    playShuffled,
    selectQueueIndex,
    insertPlayNext,
    appendToQueue,
    removeQueueItem,
    moveQueueItem,
    clearUpcoming,
    saveQueuePlaylist,
    startRadioFor,
    stepQueue,
  };
}
