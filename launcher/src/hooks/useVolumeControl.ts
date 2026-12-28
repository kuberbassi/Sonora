import { useCallback } from "react";
import { api } from "../api";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import {
  applySliderVolume,
  applyToggleMute,
  type LocalVolumeState,
} from "../audio/volumePolicy";
import type { AppConfig, ConnectRemoteDevice } from "../types";
import type { RemoteOptimisticState } from "./useConnectSync";

export type UseVolumeControlArgs = {
  effectiveVolume: number;
  remoteStateParsed: { dev: ConnectRemoteDevice } | null;
  configRef: React.MutableRefObject<AppConfig | null>;
  volumeRef: React.MutableRefObject<number>;
  mutedRef: React.MutableRefObject<boolean>;
  preMuteVolumeRef: React.MutableRefObject<number>;
  volumePersistTimerRef: React.MutableRefObject<number | null>;
  remoteVolTimerRef: React.MutableRefObject<number | null>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  setConfig: React.Dispatch<React.SetStateAction<AppConfig | null>>;
  setVolume: React.Dispatch<React.SetStateAction<number>>;
  setMuted: React.Dispatch<React.SetStateAction<boolean>>;
  setRemoteOptimistic: React.Dispatch<React.SetStateAction<RemoteOptimisticState | null>>;
};

export function useVolumeControl(args: UseVolumeControlArgs) {
  const {
    effectiveVolume,
    remoteStateParsed,
    configRef,
    volumeRef,
    mutedRef,
    preMuteVolumeRef,
    volumePersistTimerRef,
    remoteVolTimerRef,
    engineRef,
    setConfig,
    setVolume,
    setMuted,
    setRemoteOptimistic,
  } = args;

  const persistLocalVolume = useCallback(
    (next: LocalVolumeState, immediate = false) => {
      if (volumePersistTimerRef.current !== null) {
        window.clearTimeout(volumePersistTimerRef.current);
        volumePersistTimerRef.current = null;
      }
      const write = () => {
        const cfg = configRef.current;
        if (!cfg) return;
        api
          .saveConfig({ ...cfg, volume_pct: next.volume, muted: next.muted })
          .then(setConfig)
          .catch(() => {});
      };
      if (immediate) write();
      else volumePersistTimerRef.current = window.setTimeout(write, 180);
    },
    [configRef, setConfig, volumePersistTimerRef],
  );

  const commitLocalVolumeState = useCallback(
    (next: LocalVolumeState, immediatePersist = false) => {
      preMuteVolumeRef.current = next.preMuteVolume;
      volumeRef.current = next.volume;
      mutedRef.current = next.muted;
      setVolume(next.volume);
      setMuted(next.muted);
      // Push to both engines regardless of nativeAudioActiveRef so volume/mute
      // changes during buffering, device switch, or track start are never dropped.
      api.audioControl("volume", next.volume / 100).catch(() => {});
      api.audioControl("mute", next.muted ? 1 : 0).catch(() => {});
      engineRef.current?.setVolume(next.volume / 100);
      engineRef.current?.setMuted(next.muted);
      persistLocalVolume(next, immediatePersist);
    },
    [engineRef, mutedRef, persistLocalVolume, preMuteVolumeRef, setMuted, setVolume, volumeRef],
  );

  const applyVolume01 = useCallback(
    (v01: number) => {
      if (remoteStateParsed) {
        const pct = Math.round(Math.max(0, Math.min(1, v01)) * 100);
        setRemoteOptimistic((prev) => ({
          devId: remoteStateParsed.dev.id,
          ...(prev && prev.devId === remoteStateParsed.dev.id ? prev : {}),
          volumePct: pct,
          at: Date.now(),
        }));
        if (remoteVolTimerRef.current !== null) window.clearTimeout(remoteVolTimerRef.current);
        remoteVolTimerRef.current = window.setTimeout(() => {
          api
            .connectSendCommand({
              to: remoteStateParsed.dev.id,
              action: "volume",
              value: Math.max(0, Math.min(1, v01)),
            })
            .catch(() => {});
        }, 70);
        return;
      }
      const next = applySliderVolume(
        { volume: volumeRef.current, muted: mutedRef.current, preMuteVolume: preMuteVolumeRef.current },
        v01 * 100,
      );
      commitLocalVolumeState(next, false);
    },
    [commitLocalVolumeState, mutedRef, preMuteVolumeRef, remoteStateParsed, remoteVolTimerRef, setRemoteOptimistic, volumeRef],
  );

  const toggleMute = useCallback(() => {
    if (remoteStateParsed) {
      if (effectiveVolume > 0) {
        preMuteVolumeRef.current = effectiveVolume;
        applyVolume01(0);
      } else {
        const restore = preMuteVolumeRef.current > 0 ? preMuteVolumeRef.current : 80;
        applyVolume01(restore / 100);
      }
      return;
    }
    const next = applyToggleMute({
      volume: volumeRef.current,
      muted: mutedRef.current,
      preMuteVolume: preMuteVolumeRef.current,
    });
    commitLocalVolumeState(next, true);
  }, [applyVolume01, commitLocalVolumeState, effectiveVolume, mutedRef, preMuteVolumeRef, remoteStateParsed, volumeRef]);

  return { persistLocalVolume, commitLocalVolumeState, applyVolume01, toggleMute };
}
