import React, { useCallback, useRef, useState } from "react";
import { Activity, RotateCcw } from "lucide-react";
import { EQ_FREQUENCIES, EQ_PRESETS } from "../audio/AudioEngine";
import type { AppConfig, NormalizationLevel, SpatialMode } from "../types";
import { ElasticSlider } from "./ElasticSlider";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";

function formatHz(hz: number): string {
  return hz >= 1000 ? `${hz / 1000}k` : `${hz}`;
}

const VerticalBandFader: React.FC<{
  hzLabel: string;
  db: number;
  disabled: boolean;
  onChange: (db: number) => void;
}> = ({ hzLabel, db, disabled, onChange }) => {
  const trackRef = useRef<HTMLDivElement | null>(null);

  const updateFromClientY = useCallback(
    (clientY: number) => {
      const el = trackRef.current;
      if (!el || disabled) return;
      const rect = el.getBoundingClientRect();
      if (rect.height <= 0) return;
      const ratio = 1 - Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
      const raw = -10 + ratio * 20;
      const snapped = Math.max(-10, Math.min(10, Math.round(raw * 2) / 2));
      onChange(snapped);
    },
    [disabled, onChange]
  );

  const pct = Math.max(0, Math.min(100, ((db + 10) / 20) * 100));
  const zeroPct = 50;
  const barBottom = db >= 0 ? zeroPct : pct;
  const barHeight = Math.abs(pct - zeroPct);

  return (
    <div className={`metal-eq-band${disabled ? " is-disabled" : ""}`}>
      <span className="metal-eq-db">
        {db > 0 ? `+${db % 1 === 0 ? db : db.toFixed(1)}` : db === 0 ? "0" : db % 1 === 0 ? db : db.toFixed(1)}
      </span>
      <div
        ref={trackRef}
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label={`${hzLabel} Hz gain`}
        aria-valuemin={-10}
        aria-valuemax={10}
        aria-valuenow={db}
        className="metal-eq-fader-slot"
        onDoubleClick={() => !disabled && onChange(0)}
        onWheel={(e) => {
          if (disabled) return;
          e.preventDefault();
          const step = e.shiftKey ? 0.5 : 1;
          const next = Math.max(-10, Math.min(10, db + (e.deltaY < 0 ? step : -step)));
          onChange(next);
        }}
        onPointerDown={(e) => {
          if (disabled) return;
          e.preventDefault();
          e.currentTarget.setPointerCapture(e.pointerId);
          updateFromClientY(e.clientY);
        }}
        onPointerMove={(e) => {
          if (!disabled && e.currentTarget.hasPointerCapture(e.pointerId)) {
            updateFromClientY(e.clientY);
          }
        }}
        onPointerUp={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) {
            e.currentTarget.releasePointerCapture(e.pointerId);
          }
        }}
        onKeyDown={(e) => {
          if (disabled) return;
          if (e.key === "ArrowUp") {
            e.preventDefault();
            onChange(Math.min(10, db + 0.5));
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            onChange(Math.max(-10, db - 0.5));
          }
        }}
      >
        <div className="metal-eq-rail">
          <span className="metal-eq-zero-tick" />
          <div
            className="metal-eq-fill"
            style={{ bottom: `${barBottom}%`, height: `${barHeight}%` }}
          />
          <span className="metal-eq-knob" style={{ bottom: `${pct}%` }} />
        </div>
      </div>
      <span className="metal-eq-hz">{hzLabel}</span>
    </div>
  );
};

export const EqualizerPanel: React.FC<{
  config: AppConfig;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onOpenSignalPath?: () => void;
}> = ({ config, onUpdateConfig, onOpenSignalPath }) => {
  const eqEnabled = (config.eq_enabled ?? true) && !config.dac_passthrough;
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
      dac_passthrough: false,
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
      dac_passthrough: false,
      ab_bypass_matched: false,
      eq_preset: "Custom",
      eq_bands: next,
      device_eq_profiles: nextProfiles,
    });
  };

  const [panelMode, setPanelMode] = useState<"eq" | "remix">("eq");
  const remixPresets: Array<{ label: string; speed: number; bassDb: number; spatial: SpatialMode; width: number }> = [
    { label: "Normal", speed: 1.0, bassDb: 0, spatial: "Off", width: 1.0 },
    { label: "Slowed + reverb", speed: 0.85, bassDb: 2.0, spatial: "StudioSpace", width: 1.25 },
    { label: "Nightcore", speed: 1.25, bassDb: 1.0, spatial: "Off", width: 1.05 },
    { label: "Sped up", speed: 1.18, bassDb: 0.5, spatial: "Off", width: 1.0 },
    { label: "Daycore", speed: 0.9, bassDb: 1.5, spatial: "Crossfeed", width: 1.1 },
    { label: "Vaporwave", speed: 0.78, bassDb: 3.0, spatial: "ConcertHall", width: 1.35 },
    { label: "Bass boosted", speed: 1.0, bassDb: 7.0, spatial: "Off", width: 1.1 },
    { label: "8D", speed: 1.0, bassDb: 1.0, spatial: "BinauralStage", width: 1.45 },
    { label: "3D", speed: 1.0, bassDb: 1.0, spatial: "Wide", width: 1.5 },
  ];

  return (
    <div className="metal-sound-panel">
      <div className="metal-sound-top">
        <div>
          <div className="metal-sound-heading">{panelMode === "remix" ? "Remix" : "Sound & Equalizer"}</div>
          <div className="metal-sound-sub">
            {config.dac_passthrough
              ? "Bit-perfect reference bypass active"
              : panelMode === "remix"
              ? `${(config.playback_speed || 1).toFixed(2)}x · ${config.spatial_mode || "Off"}`
              : eqEnabled
              ? `${config.eq_preset || "Custom"} curve · 10-band studio EQ`
              : "Equalizer bypassed (flat response)"}
          </div>
        </div>
        <div className="metal-sound-top-actions">
          <RubberSegment<"eq" | "remix">
            size="sm"
            aria-label="Sound panel mode"
            value={panelMode}
            onChange={setPanelMode}
            items={[
              { value: "eq", label: "EQ" },
              { value: "remix", label: "Remix" },
            ]}
          />
          {onOpenSignalPath && (
            <button
              type="button"
              className="metal-sound-ActionBtn"
              onClick={onOpenSignalPath}
              title="Inspect live audio signal path"
            >
              <Activity size={13} />
              <span>Signal path</span>
            </button>
          )}
          <SquishSwitch
            checked={Boolean(config.eq_enabled ?? true)}
            onChange={(next) => onUpdateConfig({ eq_enabled: next, dac_passthrough: false })}
            ariaLabel="Toggle 10-band equalizer"
            width={42}
            height={23}
          />
        </div>
      </div>

      {panelMode === "remix" && (
        <div className="remix-sheet-body">
          <div className="remix-preset-grid">
            {remixPresets.map((preset) => {
              const active =
                Math.abs((config.playback_speed || 1) - preset.speed) < 0.02 &&
                Math.abs((config.bass_boost_db || 0) - preset.bassDb) < 0.5 &&
                (config.spatial_mode || "Off") === preset.spatial;
              return (
                <button
                  key={preset.label}
                  type="button"
                  className={`remix-preset-chip${active ? " is-active" : ""}`}
                  onClick={() =>
                    onUpdateConfig({
                      playback_speed: preset.speed,
                      bass_boost_db: preset.bassDb,
                      spatial_mode: preset.spatial,
                      stereo_width: preset.width,
                      dac_passthrough: false,
                    })
                  }
                >
                  {preset.label}
                </button>
              );
            })}
          </div>
          <div className="remix-slider-row">
            <div className="remix-slider-head">
              <span>Speed</span>
              <strong>{(config.playback_speed || 1).toFixed(2)}x</strong>
            </div>
            <ElasticSlider
              ariaLabel="Remix playback speed"
              min={0.5}
              max={1.75}
              step={0.01}
              wheelControl
              value={config.playback_speed || 1}
              formatValueBubble={(v) => `${v.toFixed(2)}x`}
              onChange={(val) => onUpdateConfig({ playback_speed: Number(val.toFixed(2)), dac_passthrough: false })}
            />
          </div>
          <div className="remix-slider-row">
            <div className="remix-slider-head">
              <span>Bass boost</span>
              <strong>{Math.round(((config.bass_boost_db || 0) / 10) * 100)}%</strong>
            </div>
            <ElasticSlider
              ariaLabel="Remix bass boost"
              min={0}
              max={10}
              step={0.5}
              wheelControl
              value={config.bass_boost_db || 0}
              formatValueBubble={(v) => `${Math.round((v / 10) * 100)}%`}
              onChange={(val) => onUpdateConfig({ bass_boost_db: val, dac_passthrough: false })}
            />
          </div>
          <div className="remix-slider-row">
            <div className="remix-slider-head">
              <span>Stereo width &amp; stage</span>
              <strong>{Math.round((config.stereo_width || 1) * 100)}%</strong>
            </div>
            <ElasticSlider
              ariaLabel="Remix stereo width"
              min={0.5}
              max={1.8}
              step={0.05}
              wheelControl
              value={config.stereo_width || 1}
              formatValueBubble={(v) => `${Math.round(v * 100)}%`}
              onChange={(val) => onUpdateConfig({ stereo_width: val, dac_passthrough: false })}
            />
          </div>
          <div className="remix-actions-row">
            <button
              type="button"
              className="pill-btn"
              onClick={() =>
                onUpdateConfig({
                  playback_speed: 1.0,
                  bass_boost_db: 0,
                  spatial_mode: "Off",
                  stereo_width: 1.0,
                })
              }
            >
              <RotateCcw size={13} />
              <span>Reset</span>
            </button>
          </div>
        </div>
      )}

      {panelMode === "eq" && (
      <>

      <div className="metal-eq-presets-row">
        {Object.keys(EQ_PRESETS).map((name) => (
          <button
            key={name}
            type="button"
            className={`metal-eq-preset-pill${eqEnabled && config.eq_preset === name ? " is-active" : ""}`}
            onClick={() => setPreset(name)}
          >
            {name}
          </button>
        ))}
        {config.eq_preset === "Custom" && (
          <button
            type="button"
            className="metal-eq-preset-pill"
            title="Reset all bands to 0 dB"
            onClick={() => setPreset("Flat")}
          >
            <RotateCcw size={11} />
            <span>Reset</span>
          </button>
        )}
      </div>

      <div className="metal-eq-faders-grid">
        {EQ_FREQUENCIES.map((hz, i) => (
          <VerticalBandFader
            key={hz}
            hzLabel={formatHz(hz)}
            db={bands[i] ?? 0}
            disabled={!eqEnabled}
            onChange={(val) => setBand(i, val)}
          />
        ))}
      </div>

      <div className="metal-sound-controls-card">
        <div className="metal-sound-row">
          <div className="metal-sound-row-copy">
            <span className="metal-sound-label">Spatial stage</span>
            <span className="metal-sound-hint">Crossfeed &amp; acoustic width</span>
          </div>
          <RubberSegment<SpatialMode>
            size="sm"
            equalSlots={false}
            aria-label="Spatial soundstage"
            value={config.spatial_mode === "DolbyStage" ? "BinauralStage" : config.spatial_mode ?? "Off"}
            onChange={(mode) => onUpdateConfig({ spatial_mode: mode, dac_passthrough: false })}
            items={[
              { value: "Off", label: "Off" },
              { value: "Crossfeed", label: "Crossfeed" },
              { value: "Wide", label: "Wide" },
              { value: "StudioSpace", label: "Studio" },
              { value: "BinauralStage", label: "Binaural" },
            ]}
          />
        </div>

        <div className="metal-sound-row">
          <div className="metal-sound-row-copy">
            <span className="metal-sound-label">Bass &amp; stereo width</span>
            <span className="metal-sound-hint">
              +{ (config.bass_boost_db ?? 0).toFixed(1) } dB · {Math.round((config.stereo_width ?? 1.0) * 100)}% width
            </span>
          </div>
          <div className="metal-sound-dual-sliders">
            <ElasticSlider
              ariaLabel="Bass warmth dB"
              min={0}
              max={9}
              step={0.5}
              wheelControl
              disabled={config.dac_passthrough}
              value={config.bass_boost_db ?? 0}
              formatValueBubble={(v) => `+${v.toFixed(1)} dB`}
              onChange={(v) => onUpdateConfig({ bass_boost_db: v })}
            />
            <ElasticSlider
              ariaLabel="Stereo width"
              min={0.6}
              max={1.4}
              step={0.05}
              wheelControl
              disabled={config.dac_passthrough}
              value={config.stereo_width ?? 1.0}
              formatValueBubble={(v) => `${Math.round(v * 100)}%`}
              onChange={(v) => onUpdateConfig({ stereo_width: v })}
            />
          </div>
        </div>

        <div className="metal-sound-row">
          <div className="metal-sound-row-copy">
            <span className="metal-sound-label">Loudness normalization</span>
            <span className="metal-sound-hint">Consistent volume across songs</span>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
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
              ariaLabel="Loudness normalization"
              width={40}
              height={22}
            />
          </div>
        </div>

        <div className="metal-sound-row">
          <div className="metal-sound-row-copy">
            <span className="metal-sound-label">Crossfade</span>
            <span className="metal-sound-hint">
              {config.dac_passthrough
                ? "Bypassed while Reference DAC bypass is active"
                : crossfadeSec > 0
                  ? `${crossfadeSec}s smooth blend between tracks`
                  : "Gapless straight transition"}
            </span>
          </div>
          <div className="metal-crossfade-controls">
            <div className="metal-crossfade-slider">
              <ElasticSlider
                ariaLabel="Crossfade seconds"
                min={0}
                max={12}
                step={1}
                wheelControl
                disabled={config.dac_passthrough}
                value={crossfadeSec}
                formatValueBubble={(v) => (v === 0 ? "Off" : `${Math.round(v)}s`)}
                onChange={(val) => onUpdateConfig({ crossfade_ms: Math.round(val) * 1000 })}
              />
            </div>
          </div>
        </div>

        <div className="metal-sound-row">
          <div className="metal-sound-row-copy">
            <span className="metal-sound-label">Reference DAC bypass</span>
            <span className="metal-sound-hint">Uncolored bit-accurate output</span>
          </div>
          <SquishSwitch
            checked={config.dac_passthrough}
            onChange={(next) => onUpdateConfig({ dac_passthrough: next })}
            ariaLabel="Reference DAC bypass"
            width={40}
            height={22}
          />
        </div>
      </div>
      </>
      )}
    </div>
  );
};
