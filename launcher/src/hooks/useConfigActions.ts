import { useCallback } from "react";
import { api } from "../api";
import { EQ_PRESETS } from "../audio/AudioEngine";
import type {
  AccountProfile,
  AppConfig,
  BrowsePage,
  DeviceEqProfile,
  IntegrationsStatus,
  PlayEntry,
  RadioStation,
  SpotifyMix,
  Track,
  YtmLibraryBundle,
} from "../types";
import { parseDurationTextSec } from "../utils/appHelpers";

export type UseConfigActionsArgs = {
  config: AppConfig | null;
  applyCoreResult: (res: any) => unknown;
  setConfig: React.Dispatch<React.SetStateAction<AppConfig | null>>;
  setRecent: React.Dispatch<React.SetStateAction<PlayEntry[]>>;
  setTasteTracks: React.Dispatch<React.SetStateAction<Track[]>>;
  setLikedTracks: React.Dispatch<React.SetStateAction<Track[]>>;
  setLikedIds: React.Dispatch<React.SetStateAction<Set<string>>>;
  setYtmLibrary: React.Dispatch<React.SetStateAction<YtmLibraryBundle | null>>;
  setIntegrations: React.Dispatch<React.SetStateAction<IntegrationsStatus | null>>;
  setProfile: React.Dispatch<React.SetStateAction<AccountProfile | null>>;
  setSpotifyMixes: React.Dispatch<React.SetStateAction<SpotifyMix[]>>;
  setChartsCountry: React.Dispatch<React.SetStateAction<string>>;
  setRadioStations: React.Dispatch<React.SetStateAction<RadioStation[]>>;
  setHomePage: React.Dispatch<React.SetStateAction<BrowsePage | null>>;
  setExplorePage: React.Dispatch<React.SetStateAction<BrowsePage | null>>;
};

export function useConfigActions(args: UseConfigActionsArgs) {
  const {
    config,
    applyCoreResult,
    setConfig,
    setRecent,
    setTasteTracks,
    setLikedTracks,
    setLikedIds,
    setYtmLibrary,
    setIntegrations,
    setProfile,
    setSpotifyMixes,
    setChartsCountry,
    setRadioStations,
    setHomePage,
    setExplorePage,
  } = args;

  const applyResolvedDurations = useCallback(
    (map: Record<string, string>) => {
      const keys = Object.keys(map);
      if (keys.length === 0) return;
      const patchTrack = (t: Track): Track => {
        const txt = map[t.id];
        if (!txt || (t.duration_text && t.duration_text.trim().length > 0)) return t;
        const sec = parseDurationTextSec(txt);
        return {
          ...t,
          duration_text: txt,
          duration_ms: t.duration_ms ?? (sec ? sec * 1000 : null),
        };
      };
      const patches: Record<string, { duration_ms?: number | null; duration_text?: string | null }> = {};
      for (const id of keys) {
        const txt = map[id];
        if (!txt || !txt.trim()) continue;
        const sec = parseDurationTextSec(txt);
        patches[id] = { duration_ms: sec ? sec * 1000 : null, duration_text: txt };
      }
      if (Object.keys(patches).length > 0) {
        api.corePatchQueueTracks(patches).then(applyCoreResult).catch(() => {});
      }
      setRecent((prev) => prev.map((r) => ({ ...r, track: patchTrack(r.track) })));
      setTasteTracks((prev) => prev.map(patchTrack));
      setLikedTracks((prev) => prev.map(patchTrack));
    },
    [applyCoreResult, setLikedTracks, setRecent, setTasteTracks],
  );

  const hydrateTrackListDurations = useCallback(
    async (tracks: Track[]) => {
      const missing = tracks
        .filter((t) => (!t.duration_text || !t.duration_text.trim()) && t.id.length === 11)
        .map((t) => t.id);
      if (missing.length === 0) return;
      try {
        const res = await api.hydrateTrackDurations(missing);
        applyResolvedDurations(res);
      } catch {
        // ignore duration lookup errors
      }
    },
    [applyResolvedDurations],
  );

  const syncYtmSignedInData = useCallback(async () => {
    try {
      const [lib, likedRes] = await Promise.allSettled([
        api.fetchYtmLibrary(),
        api.syncYtmLiked(),
      ]);
      if (lib.status === "fulfilled") setYtmLibrary(lib.value);
      if (likedRes.status === "fulfilled") {
        setLikedIds(new Set(likedRes.value.liked_ids));
        setLikedTracks(likedRes.value.liked_tracks);
      }
    } catch {
      // ignore network errors
    }
  }, [setLikedIds, setLikedTracks, setYtmLibrary]);

  const refreshIntegrations = useCallback(async () => {
    try {
      const integ = await api.getIntegrationsStatus();
      setIntegrations(integ);
      if (integ.ytm_signed_in) {
        api.getAccountProfile().then(setProfile).catch(() => {});
        syncYtmSignedInData();
      } else {
        setProfile(null);
        setYtmLibrary(null);
      }
      if (integ.spotify_connected) {
        api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
      } else {
        setSpotifyMixes([]);
      }
    } catch {
      // ignore
    }
  }, [setIntegrations, setProfile, setSpotifyMixes, setYtmLibrary, syncYtmSignedInData]);

  const updateCfg = async (patch: Partial<AppConfig>) => {
    if (!config) return;
    const regionChanged = patch.country_code && patch.country_code !== config.country_code;
    const prevDevKey = config.output_device_id || "default";
    const autoDevEq = (patch.auto_device_eq ?? config.auto_device_eq) !== false;
    let nextPatch: Partial<AppConfig> = patch;
    if (autoDevEq) {
      const profiles: Record<string, DeviceEqProfile> = {
        ...(config.device_eq_profiles ?? {}),
        ...(patch.device_eq_profiles ?? {}),
      };
      if (patch.output_device_id !== undefined && patch.output_device_id !== config.output_device_id) {
        profiles[prevDevKey] = {
          eq_enabled: config.eq_enabled ?? true,
          eq_preset: config.eq_preset || "Flat",
          eq_bands: config.eq_bands?.length === 10 ? [...config.eq_bands] : [...EQ_PRESETS.Flat],
          bass_boost_db: config.bass_boost_db ?? 0,
          stereo_width: config.stereo_width ?? 1.0,
        };
        const nextDevKey = patch.output_device_id || "default";
        const restored = profiles[nextDevKey];
        if (restored) {
          nextPatch = {
            ...patch,
            eq_enabled: restored.eq_enabled,
            eq_preset: restored.eq_preset,
            eq_bands: restored.eq_bands?.length === 10 ? [...restored.eq_bands] : [...EQ_PRESETS.Flat],
            bass_boost_db: restored.bass_boost_db,
            stereo_width: restored.stereo_width,
            device_eq_profiles: profiles,
          };
        } else {
          nextPatch = { ...patch, device_eq_profiles: profiles };
        }
      } else if (
        patch.device_eq_profiles === undefined &&
        (patch.eq_enabled !== undefined ||
          patch.eq_preset !== undefined ||
          patch.eq_bands !== undefined ||
          patch.bass_boost_db !== undefined ||
          patch.stereo_width !== undefined)
      ) {
        const bandsSrc = patch.eq_bands ?? config.eq_bands;
        profiles[prevDevKey] = {
          eq_enabled: patch.eq_enabled ?? config.eq_enabled ?? true,
          eq_preset: patch.eq_preset ?? config.eq_preset ?? "Flat",
          eq_bands: bandsSrc?.length === 10 ? [...bandsSrc] : [...EQ_PRESETS.Flat],
          bass_boost_db: patch.bass_boost_db ?? config.bass_boost_db ?? 0,
          stereo_width: patch.stereo_width ?? config.stereo_width ?? 1.0,
        };
        nextPatch = { ...patch, device_eq_profiles: profiles };
      }
    }
    const saved = await api.saveConfig({ ...config, ...nextPatch });
    setConfig(saved);
    if (regionChanged) {
      setChartsCountry(saved.country_code || "US");
      setRadioStations([]);
      Promise.allSettled([api.browseYtm("FEmusic_home"), api.browseYtm("FEmusic_explore")]).then(
        ([homeRes, expRes]) => {
          if (homeRes.status === "fulfilled") setHomePage(homeRes.value);
          if (expRes.status === "fulfilled") setExplorePage(expRes.value);
        },
      );
    }
  };

  return {
    applyResolvedDurations,
    hydrateTrackListDurations,
    syncYtmSignedInData,
    refreshIntegrations,
    updateCfg,
  };
}
