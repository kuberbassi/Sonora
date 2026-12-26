/**
 * Pure reconciliation helpers aligning desktop UI playback and queue state
 * against the authoritative Rust `PlayerSessionState` and `QueueSnapshot`
 * without allowing stale async responses to overwrite newer skips, seeks, or
 * queue mutations.
 */
import type { Track } from "../types";

export type AuthoritativePlaybackStatus =
  | "Idle"
  | "Buffering"
  | "Playing"
  | "Paused"
  | "Ended"
  | "Error";

export type RustRepeatMode = "Off" | "All" | "One";
export type UiRepeatMode = "off" | "all" | "one";
export type ShuffleMode = "Off" | "On" | "Smart";
export type QueueTier = "Context" | "User" | "Autoplay";

export type SleepTimerState =
  | { kind: "Off" }
  | { kind: "UntilEpochMs"; ends_at_ms: number; started_at_ms: number }
  | { kind: "EndOfTrack" };

export interface AuthoritativePlayerSessionState {
  status: AuthoritativePlaybackStatus;
  epoch: number;
  position_ms: number;
  duration_ms?: number | null;
  last_error?: string | null;
  sleep_timer?: SleepTimerState;
}

export interface QueuedTrackDto {
  queue_item_id: number;
  track: Track;
  tier: QueueTier;
  smart_shuffle: boolean;
}

export interface QueueSnapshotDto {
  items: QueuedTrackDto[];
  current_index: number | null;
  repeat: RustRepeatMode;
  shuffle_mode: ShuffleMode;
  smart_available: boolean;
  origin_playlist_id: string | null;
  kept_smart_ids: string[];
  epoch: number;
  revision?: number;
}

export interface CorePlaybackSnapshotDto {
  player: AuthoritativePlayerSessionState;
  queue: QueueSnapshotDto;
}

export interface LocalPlaybackViewState {
  epoch: number;
  isPlaying: boolean;
  isBuffering: boolean;
  currentSec: number;
  durationSec: number;
  error: string | null;
}

export interface LocalQueueCursor {
  epoch: number;
  revision: number;
}

export interface ProjectedQueueView {
  epoch: number;
  revision: number;
  tracks: Track[];
  currentIndex: number;
  repeatMode: UiRepeatMode;
  shuffleMode: ShuffleMode;
  shuffled: boolean;
  autoplayIds: Set<string>;
}

export function fromRustRepeatMode(mode: RustRepeatMode): UiRepeatMode {
  if (mode === "All") return "all";
  if (mode === "One") return "one";
  return "off";
}

export function toRustRepeatMode(mode: UiRepeatMode): RustRepeatMode {
  if (mode === "all") return "All";
  if (mode === "one") return "One";
  return "Off";
}

export function sleepTimerEndsAtMs(timer?: SleepTimerState | null): number | null {
  if (timer && timer.kind === "UntilEpochMs") return timer.ends_at_ms;
  return null;
}

export function projectQueueSnapshot(snap: QueueSnapshotDto): ProjectedQueueView {
  const tracks: Track[] = [];
  const autoplayIds = new Set<string>();
  for (const item of snap.items) {
    const t = item.track;
    tracks.push(t.queue_item_id === item.queue_item_id ? t : { ...t, queue_item_id: item.queue_item_id });
    if (item.tier === "Autoplay") autoplayIds.add(t.id);
  }
  const rawIdx = snap.current_index;
  const currentIndex =
    tracks.length === 0 || rawIdx === null || rawIdx === undefined
      ? -1
      : Math.max(0, Math.min(tracks.length - 1, rawIdx));
  return {
    epoch: snap.epoch,
    revision: snap.revision ?? 0,
    tracks,
    currentIndex,
    repeatMode: fromRustRepeatMode(snap.repeat),
    shuffleMode: snap.shuffle_mode,
    shuffled: snap.shuffle_mode !== "Off",
    autoplayIds,
  };
}

/**
 * Accepts `incoming` only if it is not superseded by `cursor` (monotonic on
 * `(epoch, revision)`). Prevents out-of-order async IPC replies from rolling
 * back rapid consecutive queue mutations or track skips.
 */
export function isSnapshotFresh(
  cursor: LocalQueueCursor,
  incoming: Pick<QueueSnapshotDto, "epoch" | "revision">,
): boolean {
  const incRev = incoming.revision ?? 0;
  if (incoming.epoch < cursor.epoch) return false;
  if (incoming.epoch > cursor.epoch) return true;
  return incRev >= cursor.revision;
}

export function reconcileQueueSnapshot(
  cursor: LocalQueueCursor,
  incoming: QueueSnapshotDto,
): ProjectedQueueView | null {
  if (!isSnapshotFresh(cursor, incoming)) return null;
  return projectQueueSnapshot(incoming);
}

export function peekNextQueueIndex(params: {
  queueLen: number;
  queueIndex: number;
  repeatMode: UiRepeatMode;
}): { nextIdx: number } | null {
  const { queueLen, queueIndex, repeatMode } = params;
  if (queueLen === 0 || repeatMode === "one") return null;
  const rawNext = queueIndex + 1;
  if (rawNext < queueLen) return { nextIdx: rawNext };
  if (repeatMode === "all" && queueLen >= 1) return { nextIdx: 0 };
  return null;
}

export function reconcilePlayerSession(
  local: LocalPlaybackViewState,
  remote: AuthoritativePlayerSessionState,
): LocalPlaybackViewState {
  // Reject stale snapshots from superseded track transitions.
  if (remote.epoch < local.epoch) {
    return local;
  }
  const sameEpoch = remote.epoch === local.epoch;
  const durationSec =
    remote.duration_ms && remote.duration_ms > 0
      ? remote.duration_ms / 1000
      : local.durationSec;
  const remoteSec = Math.max(0, remote.position_ms / 1000);
  // Preserve smooth local playhead progress within 1.5s inside the same epoch.
  const currentSec =
    sameEpoch && Math.abs(remoteSec - local.currentSec) < 1.5
      ? local.currentSec
      : remoteSec;
  return {
    epoch: remote.epoch,
    isPlaying: remote.status === "Playing",
    isBuffering: remote.status === "Buffering",
    currentSec,
    durationSec,
    error: remote.status === "Error" ? (remote.last_error ?? "Playback error") : null,
  };
}
