import React from "react";
import { EQ_FREQUENCIES, EQ_PRESETS } from "../audio/AudioEngine";
import type { AppConfig, NormalizationLevel, SpatialMode } from "../types";
import { ElasticSlider } from "./ElasticSlider";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";

function formatHz(hz: number): string {
  return hz >= 1000 ? `${hz / 1000}k` : `${hz}`;
}

export const EqualizerPanel: React.FC<{
  config: AppConfig;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onOpenSignalPath?: () => void;
}> = ({ config, onUpdateConfig, onOpenSignalPath }) => {
  const eqEnabled = config.eq_enabled ?? true;
  const bands = config.eq_bands?.length === 10 ? config.eq_bands : EQ_PRESETS.Flat;
  const crossfadeSec = Math.round((config.crossfade_ms ?? 0) / 1000);

  const setPreset = (name: string) => {
    const preset = EQ_PRESETS[name] ?? EQ_PRESETS.Flat;
    const devKey = config.output_device_id || "default";
    const nextProfiles =
      config.auto_device_eq !== false
        ? {
            ...(config.device_eq_profiles ?? {}),
            [devKey]: {
              eq_enabled: true,
              eq_preset: name,
              eq_bands: [...preset],
              bass_boost_db: config.bass_boost_db ?? 0,
              stereo_width: config.stereo_width ?? 1.0,
            },
          }
        : config.device_eq_profiles;
    onUpdateConfig({
      eq_enabled: true,
      ab_bypass_matched: false,
      eq_preset: name,
      eq_bands: [...preset],
      device_eq_profiles: nextProfiles,
    });
  };

  const setBand = (index: number, db: number) => {
    const next = [...bands];
    next[index] = db;
    const devKey = config.output_device_id || "default";
    const nextProfiles =
      config.auto_device_eq !== false
        ? {
            ...(config.device_eq_profiles ?? {}),
            [devKey]: {
              eq_enabled: true,
              eq_preset: "Custom",
              eq_bands: next,
              bass_boost_db: config.bass_boost_db ?? 0,
              stereo_width: config.stereo_width ?? 1.0,
            },
          }
        : config.device_eq_profiles;
    onUpdateConfig({
      eq_enabled: true,
      ab_bypass_matched: false,
      eq_preset: "Custom",
      eq_bands: next,
      device_eq_profiles: nextProfiles,
    });
  };

  return (
    <div className="eq-panel">
      <details>
      <summary className="settings-title">Advanced equalizer</summary>
      <div className="eq-header">
        <div>
          <div className="settings-title">10-band equalizer</div>
          <div className="settings-desc">
            {eqEnabled ? "Shape output frequencies in real time" : "Equalizer bypassed (flat response)"}
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
          <SquishSwitch
            checked={eqEnabled}
            onChange={(next) => onUpdateConfig({ eq_enabled: next })}
            label={eqEnabled ? "On" : "Off"}
            width={44}
            height={24}
          />
          <div className="chip-row" style={{ marginBottom: 0 }}>
            {Object.keys(EQ_PRESETS).map((name) => (
              <button
                key={name}
                type="button"
                className={`chip${eqEnabled && config.eq_preset === name ? " active" : ""}`}
                onClick={() => setPreset(name)}
              >
                {name}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className={`eq-sliders${!eqEnabled ? " disabled" : ""}`}>
        {EQ_FREQUENCIES.map((hz, i) => {
          const val = bands[i] ?? 0;
          return (
            <div key={hz} className="eq-band-col">
              <span className="eq-db">{val > 0 ? `+${val}` : val}</span>
              <input
                type="range"
                min={-10}
                max={10}
                step={0.5}
                value={val}
                disabled={!eqEnabled}
                className="eq-range-vert"
                onChange={(e) => setBand(i, Number(e.target.value))}
              />
              <span className="eq-hz">{formatHz(hz)}</span>
            </div>
          );
        })}
      </div>

      </details>
      <div className="settings-group" style={{ marginTop: 16 }}>
        <div className="settings-row">
          <div>
            <div className="settings-title">Playback speed</div>
            <div className="settings-desc">Adjust tempo without restarting track</div>
          </div>
          <RubberSegment
            size="sm"
            aria-label="Playback speed"
            value={String(
              [0.75, 1.0, 1.25, 1.5].find((s) => Math.abs((config.playback_speed || 1) - s) < 0.02) ?? 1.0
            )}
            onChange={(val) => onUpdateConfig({ playback_speed: Number(val) })}
            items={[
              { value: "0.75", label: "0.75x" },
              { value: "1", label: "1x" },
              { value: "1.25", label: "1.25x" },
              { value: "1.5", label: "1.5x" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div style={{ flex: 1 }}>
            <div className="settings-title">Crossfade tracks</div>
            <div className="settings-desc">
              {crossfadeSec > 0 ? `Smooth ${crossfadeSec}s transition between songs` : "Off (gapless transition)"}
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10, width: 190 }}>
            <ElasticSlider
              ariaLabel="Crossfade duration in seconds"
              min={0}
              max={12}
              step={1}
              value={crossfadeSec}
              onChange={(val) => onUpdateConfig({ crossfade_ms: Math.round(val) * 1000 })}
            />
            <span className="track-dur" style={{ minWidth: 28 }}>{crossfadeSec}s</span>
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Volume normalization</div>
            <div className="settings-desc">Keep perceived loudness steady across tracks</div>
          </div>
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            {config.normalize_volume && (
              <RubberSegment<NormalizationLevel>
                size="sm"
                aria-label="Normalization level"
                value={config.normalization_level || "Normal"}
                onChange={(lvl) => onUpdateConfig({ normalization_level: lvl })}
                items={[
                  { value: "Quiet", label: "Quiet" },
                  { value: "Normal", label: "Normal" },
                  { value: "Loud", label: "Loud" },
                ]}
              />
            )}
            <SquishSwitch
              checked={config.normalize_volume}
              onChange={(next) => onUpdateConfig({ normalize_volume: next })}
              ariaLabel="Volume normalization"
              width={44}
              height={24}
            />
          </div>
        </div>

        <details>
        <summary className="settings-title" style={{ padding: "16px" }}>Advanced sound options</summary>
        <div className="settings-row">
          <div>
            <div className="settings-title">Spatial Studio soundstage</div>
            <div className="settings-desc">Binaural crossfeed, width, and early reflections (not Dolby Atmos decoding)</div>
          </div>
          <RubberSegment<SpatialMode>
            size="sm"
            equalSlots={false}
            aria-label="Spatial Studio soundstage"
            value={config.spatial_mode === "DolbyStage" ? "BinauralStage" : config.spatial_mode ?? "Off"}
            onChange={(mode) => onUpdateConfig({ spatial_mode: mode })}
            items={[
              { value: "Off", label: "Off" },
              { value: "Crossfeed", label: "Crossfeed" },
              { value: "Wide", label: "Wide" },
              { value: "StudioSpace", label: "Studio" },
              { value: "ConcertHall", label: "Hall" },
              { value: "BinauralStage", label: "Binaural" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Studio Bass warmth &amp; width</div>
            <div className="settings-desc">
              {config.dac_passthrough
                ? "Bypassed in DAC Reference mode"
                : `Bass +${(config.bass_boost_db ?? 0).toFixed(1)} dB · Width ${Math.round((config.stereo_width ?? 1.0) * 100)}%`}
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 14, width: 280 }}>
            <ElasticSlider
              ariaLabel="Bass boost dB"
              min={0}
              max={9}
              step={0.5}
              disabled={config.dac_passthrough}
              value={config.bass_boost_db ?? 0}
              onChange={(v) => onUpdateConfig({ bass_boost_db: v })}
            />
            <ElasticSlider
              ariaLabel="Stereo width"
              min={0.6}
              max={1.4}
              step={0.05}
              disabled={config.dac_passthrough}
              value={config.stereo_width ?? 1.0}
              onChange={(v) => onUpdateConfig({ stereo_width: v })}
            />
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Instant A/B loudness-matched bypass</div>
            <div className="settings-desc">
              {config.dac_passthrough
                ? "Disabled while strict bit-perfect DAC bypass is active"
                : config.ab_bypass_matched
                ? "Comparing flat dry output at matched perceived loudness (zero-click fade)"
                : "Toggle seamlessly between processed DSP and matched dry output"}
            </div>
          </div>
          <RubberSegment<"dsp" | "bypass">
            size="sm"
            aria-label="A/B Reference compare"
            value={!config.dac_passthrough && config.ab_bypass_matched ? "bypass" : "dsp"}
            onChange={(mode) => {
              if (!config.dac_passthrough) {
                onUpdateConfig({ ab_bypass_matched: mode === "bypass" });
              }
            }}
            items={[
              { value: "dsp", label: "A: DSP" },
              { value: "bypass", label: "B: Bypass" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Remember EQ per output device</div>
            <div className="settings-desc">Auto-save and restore EQ, bass boost, and width per DAC or speaker</div>
          </div>
          <SquishSwitch
            checked={config.auto_device_eq !== false}
            onChange={(next) => onUpdateConfig({ auto_device_eq: next })}
            ariaLabel="Remember EQ per output device"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Reference DAC bypass</div>
            <div className="settings-desc">Bypass EQ, bass, loudness, and spatial DSP for uncolored output</div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            {onOpenSignalPath && (
              <button type="button" className="pill-btn" onClick={onOpenSignalPath}>
                Signal Path
              </button>
            )}
            <SquishSwitch
              checked={config.dac_passthrough}
              onChange={(next) => onUpdateConfig({ dac_passthrough: next })}
              ariaLabel="Reference DAC bypass"
              width={44}
              height={24}
            />
          </div>
        </div>
        </details>
      </div>
    </div>
  );
};
