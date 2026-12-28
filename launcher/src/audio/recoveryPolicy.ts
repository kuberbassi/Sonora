export type PlaybackFailureKind = "expired_url" | "transient" | "permanent";

export interface PlaybackRecoveryState {
  trackId: string | null;
  transientAttempts: number;
  expiredAttempts: number;
  liveAttempts: number;
  healthyAdvanceMs: number;
}

export interface RecoveryDecision {
  shouldRetry: boolean;
  delayMs: number;
  refreshUrl: boolean;
  kind: PlaybackFailureKind;
  nextState: PlaybackRecoveryState;
}

const TRANSIENT_DELAYS_MS = [600, 1800, 4000] as const;
const EXPIRED_DELAYS_MS = [400, 1500] as const;
const LIVE_DELAYS_MS = [800, 1600, 3000, 5000, 6000] as const;
export const RECOVERY_HEALTHY_RESET_MS = 15_000;

export function createRecoveryState(trackId: string | null = null): PlaybackRecoveryState {
  return {
    trackId,
    transientAttempts: 0,
    expiredAttempts: 0,
    liveAttempts: 0,
    healthyAdvanceMs: 0,
  };
}

/**
 * Classifies playback errors so permanent unplayable tracks fail/skip cleanly
 * while expired signed URLs and brief network drops get bounded retries.
 */
export function classifyPlaybackFailure(
  rawMessage: string,
  isPrematureEof = false,
): PlaybackFailureKind {
  const msg = rawMessage.toLowerCase();
  if (
    msg.includes("404") ||
    msg.includes("not found") ||
    msg.includes("video unavailable") ||
    msg.includes("track unavailable") ||
    msg.includes("private video") ||
    msg.includes("age-restricted") ||
    msg.includes("age restricted") ||
    msg.includes("removed") ||
    msg.includes("copyright") ||
    msg.includes("geo-blocked") ||
    msg.includes("country") ||
    msg.includes("unsupported codec") ||
    msg.includes("no supported source") ||
    msg.includes("not supported") ||
    msg.includes("members-only") ||
    msg.includes("music premium")
  ) {
    return "permanent";
  }
  if (
    msg.includes("403") ||
    msg.includes("410") ||
    msg.includes("forbidden") ||
    msg.includes("expired") ||
    msg.includes("signature") ||
    msg.includes("cipher") ||
    isPrematureEof
  ) {
    return "expired_url";
  }
  return "transient";
}

/**
 * Computes the next bounded recovery step without allowing infinite retry loops.
 */
export function nextRecoveryAction(
  current: PlaybackRecoveryState,
  trackId: string,
  rawMessage: string,
  options: { isPrematureEof?: boolean; isLive?: boolean } = {},
): RecoveryDecision {
  const base = current.trackId === trackId ? current : createRecoveryState(trackId);
  const kind = classifyPlaybackFailure(rawMessage, Boolean(options.isPrematureEof));

  if (options.isLive) {
    if (kind === "permanent" || base.liveAttempts >= LIVE_DELAYS_MS.length) {
      return {
        shouldRetry: false,
        delayMs: 0,
        refreshUrl: false,
        kind,
        nextState: base,
      };
    }
    const delayMs = LIVE_DELAYS_MS[base.liveAttempts];
    return {
      shouldRetry: true,
      delayMs,
      refreshUrl: kind === "expired_url",
      kind,
      nextState: { ...base, liveAttempts: base.liveAttempts + 1, healthyAdvanceMs: 0 },
    };
  }

  if (kind === "permanent") {
    return {
      shouldRetry: false,
      delayMs: 0,
      refreshUrl: false,
      kind,
      nextState: base,
    };
  }

  if (kind === "expired_url") {
    if (base.expiredAttempts >= EXPIRED_DELAYS_MS.length) {
      return {
        shouldRetry: false,
        delayMs: 0,
        refreshUrl: false,
        kind,
        nextState: base,
      };
    }
    const delayMs = EXPIRED_DELAYS_MS[base.expiredAttempts];
    return {
      shouldRetry: true,
      delayMs,
      refreshUrl: true,
      kind,
      nextState: { ...base, expiredAttempts: base.expiredAttempts + 1, healthyAdvanceMs: 0 },
    };
  }

  if (base.transientAttempts >= TRANSIENT_DELAYS_MS.length) {
    return {
      shouldRetry: false,
      delayMs: 0,
      refreshUrl: false,
      kind,
      nextState: base,
    };
  }
  const delayMs = TRANSIENT_DELAYS_MS[base.transientAttempts];
  return {
    shouldRetry: true,
    delayMs,
    refreshUrl: true,
    kind,
    nextState: { ...base, transientAttempts: base.transientAttempts + 1, healthyAdvanceMs: 0 },
  };
}

/**
 * Resets retry counters after sustained healthy advancing playback so a later
 * independent URL expiry in a long song can still recover cleanly.
 */
export function recordHealthyPlaybackProgress(
  current: PlaybackRecoveryState,
  trackId: string,
  advanceDeltaMs: number,
): PlaybackRecoveryState {
  if (advanceDeltaMs <= 0 || !Number.isFinite(advanceDeltaMs)) return current;
  const base = current.trackId === trackId ? current : createRecoveryState(trackId);
  if (base.transientAttempts === 0 && base.expiredAttempts === 0 && base.liveAttempts === 0) {
    return base;
  }
  const healthyAdvanceMs = base.healthyAdvanceMs + Math.min(2500, advanceDeltaMs);
  if (healthyAdvanceMs >= RECOVERY_HEALTHY_RESET_MS) {
    return createRecoveryState(trackId);
  }
  return { ...base, healthyAdvanceMs };
}
