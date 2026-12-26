/**
 * Canonical desktop volume & mute policy shared by React controls, keyboard
 * shortcuts, Connect remote commands, WebAudio, and native WASAPI sync.
 *
 * `muted` is decoupled from `volume` so:
 * - muting produces actual silence (effective volume 0) without losing volume,
 * - unmuting restores the last non-zero volume,
 * - dragging the slider or receiving a Connect remote volume while muted
 *   updates the saved target level without silently unmuting,
 * - zero volume and mute both persist cleanly across restarts.
 */
export interface LocalVolumeState {
  /** Saved slider percentage in 0..=100. */
  volume: number;
  /** Independent mute switch. */
  muted: boolean;
  /** Last positive slider percentage used when unmuting from volume 0. */
  preMuteVolume: number;
}

export const DEFAULT_VOLUME_PCT = 80;

export function clampVolumePct(pct: number): number {
  if (!Number.isFinite(pct)) return DEFAULT_VOLUME_PCT;
  return Math.max(0, Math.min(100, Math.round(pct)));
}

export function effectiveVolumePct(state: LocalVolumeState): number {
  return state.muted ? 0 : clampVolumePct(state.volume);
}

export function effectiveVolume01(state: LocalVolumeState): number {
  return effectiveVolumePct(state) / 100;
}

export function isEffectivelyMuted(state: LocalVolumeState): boolean {
  return state.muted || clampVolumePct(state.volume) === 0;
}

export function fromConfigVolume(cfg?: {
  volume_pct?: number;
  muted?: boolean;
} | null): LocalVolumeState {
  const volume =
    typeof cfg?.volume_pct === "number" && Number.isFinite(cfg.volume_pct)
      ? clampVolumePct(cfg.volume_pct)
      : DEFAULT_VOLUME_PCT;
  const muted = Boolean(cfg?.muted);
  return {
    volume,
    muted,
    preMuteVolume: volume > 0 ? volume : DEFAULT_VOLUME_PCT,
  };
}

export function applyToggleMute(state: LocalVolumeState): LocalVolumeState {
  const curVol = clampVolumePct(state.volume);
  const fallback = state.preMuteVolume > 0 ? clampVolumePct(state.preMuteVolume) : DEFAULT_VOLUME_PCT;
  if (!state.muted && curVol > 0) {
    return {
      volume: curVol,
      muted: true,
      preMuteVolume: curVol,
    };
  }
  const restore = curVol > 0 ? curVol : fallback;
  return {
    volume: restore,
    muted: false,
    preMuteVolume: restore,
  };
}

/** Updates slider level without unmuting when currently muted. */
export function applySliderVolume(state: LocalVolumeState, pct: number): LocalVolumeState {
  const next = clampVolumePct(pct);
  return {
    volume: next,
    muted: state.muted,
    preMuteVolume: next > 0 ? next : state.preMuteVolume,
  };
}

/** Applies a remote Connect volume update without overriding local mute. */
export function applyRemoteConnectVolume(state: LocalVolumeState, pct: number): LocalVolumeState {
  return applySliderVolume(state, pct);
}
