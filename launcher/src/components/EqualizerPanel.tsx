import React from "react";
import { EQ_FREQUENCIES, EQ_PRESETS } from "../audio/AudioEngine";
import type { AppConfig } from "../types";

function formatHz(hz: number): string {
  return hz >= 1000 ? `${hz / 1000}k` : `${hz}`;
}

export const EqualizerPanel: React.FC<{
  config: AppConfig;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
}> = ({ config, onUpdateConfig }) => {
  const bands = config.eq_bands?.length === 10 ? config.eq_bands : EQ_PRESETS.Flat;

  const setPreset = (name: string) => {
    const preset = EQ_PRESETS[name] ?? EQ_PRESETS.Flat;
    onUpdateConfig({ eq_preset: name, eq_bands: [...preset] });
  };

  const setBand = (index: number, db: number) => {
    const next = [...bands];
    next[index] = db;
    onUpdateConfig({ eq_preset: "Custom", eq_bands: next });
  };

  return (
    <div className="eq-panel">
      <div className="eq-header">
        <div>
          <div className="settings-title">10-band equalizer</div>
          <div className="settings-desc">Shape output frequencies in real time</div>
        </div>
        <div className="chip-row" style={{ marginBottom: 0 }}>
          {Object.keys(EQ_PRESETS).map((name) => (
            <button
              key={name}
              type="button"
              className={`chip${config.eq_preset === name ? " active" : ""}`}
              onClick={() => setPreset(name)}
            >
              {name}
            </button>
          ))}
        </div>
      </div>

      <div className="eq-sliders">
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
          <div>
            <div className="settings-title">Volume normalization</div>
            <div className="settings-desc">Keep perceived loudness steady across tracks</div>
          </div>
          <button
            type="button"
            className={`pill-btn${config.normalize_volume ? " primary" : ""}`}
            onClick={() => onUpdateConfig({ normalize_volume: !config.normalize_volume })}
          >
            {config.normalize_volume ? "On" : "Off"}
          </button>
        </div>
      </div>
    </div>
  );
};
