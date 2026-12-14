import React from "react";
import { EQ_FREQUENCIES, EQ_PRESETS } from "../audio/AudioEngine";
import type { AppConfig, NormalizationLevel, SpatialMode } from "../types";

function formatHz(hz: number): string {
  return hz >= 1000 ? `${hz / 1000}k` : `${hz}`;
}

export const EqualizerPanel: React.FC<{
  config: AppConfig;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
}> = ({ config, onUpdateConfig }) => {
  const eqEnabled = config.eq_enabled ?? true;
  const bands = config.eq_bands?.length === 10 ? config.eq_bands : EQ_PRESETS.Flat;
  const crossfadeSec = Math.round((config.crossfade_ms ?? 0) / 1000);

  const setPreset = (name: string) => {
    const preset = EQ_PRESETS[name] ?? EQ_PRESETS.Flat;
    onUpdateConfig({ eq_enabled: true, eq_preset: name, eq_bands: [...preset] });
  };

  const setBand = (index: number, db: number) => {
    const next = [...bands];
    next[index] = db;
    onUpdateConfig({ eq_enabled: true, eq_preset: "Custom", eq_bands: next });
  };

  return (
    <div className="eq-panel">
      <div className="eq-header">
        <div>
          <div className="settings-title">10-band equalizer</div>
          <div className="settings-desc">
            {eqEnabled ? "Shape output frequencies in real time" : "Equalizer bypassed (flat response)"}
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
          <button
            type="button"
            className={`pill-btn${eqEnabled ? " primary" : ""}`}
            onClick={() => onUpdateConfig({ eq_enabled: !eqEnabled })}
          >
            {eqEnabled ? "On" : "Off"}
          </button>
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

      <div className="settings-group" style={{ marginTop: 16 }}>
        <div className="settings-row">
          <div>
            <div className="settings-title">Playback speed</div>
            <div className="settings-desc">Adjust tempo without restarting track</div>
          </div>
          <div className="seg-group">
            {[0.75, 1.0, 1.25, 1.5].map((spd) => (
              <button
                key={spd}
                type="button"
                className={`seg-btn${Math.abs(config.playback_speed - spd) < 0.02 ? " active" : ""}`}
                onClick={() => onUpdateConfig({ playback_speed: spd })}
              >
                {spd}x
              </button>
            ))}
          </div>
        </div>

        <div className="settings-row">
          <div style={{ flex: 1 }}>
            <div className="settings-title">Crossfade tracks</div>
            <div className="settings-desc">
              {crossfadeSec > 0 ? `Smooth ${crossfadeSec}s transition between songs` : "Off - gapless transition"}
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10, width: 190 }}>
            <input
              type="range"
              className="scrub-range"
              min={0}
              max={12}
              step={1}
              value={crossfadeSec}
              onChange={(e) => onUpdateConfig({ crossfade_ms: Number(e.target.value) * 1000 })}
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
              <div className="seg-group">
                {(["Quiet", "Normal", "Loud"] as NormalizationLevel[]).map((lvl) => (
                  <button
                    key={lvl}
                    type="button"
                    className={`seg-btn${config.normalization_level === lvl ? " active" : ""}`}
                    onClick={() => onUpdateConfig({ normalization_level: lvl })}
                  >
                    {lvl}
                  </button>
                ))}
              </div>
            )}
            <button
              type="button"
              className={`pill-btn${config.normalize_volume ? " primary" : ""}`}
              onClick={() => onUpdateConfig({ normalize_volume: !config.normalize_volume })}
            >
              {config.normalize_volume ? "On" : "Off"}
            </button>
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Spatial soundstage</div>
            <div className="settings-desc">Binaural crossfeed and studio early reflections (Dolby-style stage)</div>
          </div>
          <div className="seg-group">
            {(
              [
                ["Off", "Off"],
                ["Wide", "Wide"],
                ["DolbyStage", "Dolby Stage"],
              ] as [SpatialMode, string][]
            ).map(([mode, label]) => (
              <button
                key={mode}
                type="button"
                className={`seg-btn${(config.spatial_mode ?? "Off") === mode ? " active" : ""}`}
                onClick={() => onUpdateConfig({ spatial_mode: mode })}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">DAC bit-accurate bypass</div>
            <div className="settings-desc">Bypass EQ, normalization, and spatial DSP for uncolored output</div>
          </div>
          <button
            type="button"
            className={`pill-btn${config.dac_passthrough ? " primary" : ""}`}
            onClick={() => onUpdateConfig({ dac_passthrough: !config.dac_passthrough })}
          >
            {config.dac_passthrough ? "On" : "Off"}
          </button>
        </div>
      </div>
    </div>
  );
};
