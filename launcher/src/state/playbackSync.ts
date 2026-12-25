/**
 * Pure reconciliation helper aligning desktop UI playback state against the
 * authoritative Rust `PlayerSessionState` snapshot without allowing stale async
 * responses to overwrite newer skips or seeks.
 */
export type AuthoritativePlaybackStatus =
  | "Idle"
  | "Buffering"
  | "Playing"
  | "Paused"
  | "Error";

export interface AuthoritativePlayerSessionState {
  status: AuthoritativePlaybackStatus;
  epoch: number;
  position_ms: number;
  duration_ms?: number | null;
  last_error?: string | null;
}

export interface LocalPlaybackViewState {
  epoch: number;
  isPlaying: boolean;
  isBuffering: boolean;
  currentSec: number;
  durationSec: number;
  error: string | null;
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
