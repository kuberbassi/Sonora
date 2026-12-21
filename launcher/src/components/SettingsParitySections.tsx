import React, { useState } from "react";
import type { AppConfig, NormalizationLevel, SpatialMode } from "../types";
import { ElasticSlider } from "./ElasticSlider";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";

const SHORTCUTS: Array<{ keys: string; desc: string }> = [
  { keys: "Space", desc: "Play or pause" },
  { keys: "Ctrl + K", desc: "Search songs, albums, and artists" },
  { keys: "Ctrl + Left / Right", desc: "Previous or next track" },
  { keys: "Left / Right", desc: "Seek backward or forward 5 seconds" },
  { keys: "Ctrl + Up / Down", desc: "Adjust volume" },
];

export const SettingsParitySections: React.FC<{
  config: AppConfig;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onNotify: (msg: string) => void;
}> = ({ config, onUpdateConfig, onNotify }) => {
  const [addonUrl, setAddonUrl] = useState(config.endpoints.lossless_addon_url ?? "");
  const [sigUrl, setSigUrl] = useState(config.endpoints.artist_signature_api ?? "");

  const updateEndpoint = (patch: Partial<AppConfig["endpoints"]>) => {
    onUpdateConfig({ endpoints: { ...config.endpoints, ...patch } });
  };

  return (
    <>
      <h2 className="section-heading">Sync and history</h2>
      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-title">Two-way YouTube Music history</div>
            <div className="settings-desc">Report plays back to YouTube Music and merge remote history</div>
          </div>
          <SquishSwitch
            checked={config.yt_history_two_way_sync}
            onChange={(next) => onUpdateConfig({ yt_history_two_way_sync: next })}
            ariaLabel="Two-way YouTube Music history"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Auto-sync Spotify playlists</div>
            <div className="settings-desc">Keep linked Spotify playlists updated automatically in the background</div>
          </div>
          <SquishSwitch
            checked={config.spotify_auto_sync}
            onChange={(next) => onUpdateConfig({ spotify_auto_sync: next })}
            ariaLabel="Auto-sync Spotify playlists"
            width={44}
            height={24}
          />
        </div>
      </div>

      <h2 className="section-heading">Player, lyrics, and visuals</h2>
      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-title">Lyrics depth blur</div>
            <div className="settings-desc">Softly blur inactive lyric lines for focus while singing along</div>
          </div>
          <SquishSwitch
            checked={config.lyrics_blur_lines}
            onChange={(next) => onUpdateConfig({ lyrics_blur_lines: next })}
            ariaLabel="Lyrics depth blur"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Audio visualizer</div>
            <div className="settings-desc">Enable subtle reactive motion elements where supported</div>
          </div>
          <SquishSwitch
            checked={config.visualizer_enabled}
            onChange={(next) => onUpdateConfig({ visualizer_enabled: next })}
            ariaLabel="Audio visualizer"
            width={44}
            height={24}
          />
        </div>
      </div>

      <h2 className="section-heading">Sound processing and playback</h2>
      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-title">Volume normalization</div>
            <div className="settings-desc">Keep loudness consistent across tracks and sources</div>
          </div>
          <SquishSwitch
            checked={config.normalize_volume}
            onChange={(next) => onUpdateConfig({ normalize_volume: next })}
            ariaLabel="Volume normalization"
            width={44}
            height={24}
          />
        </div>

        {config.normalize_volume && (
          <div className="settings-row">
            <div>
              <div className="settings-title">Normalization target</div>
              <div className="settings-desc">Choose quieter dynamics, balanced, or louder output</div>
            </div>
            <RubberSegment<NormalizationLevel>
              size="sm"
              aria-label="Normalization target"
              value={config.normalization_level}
              onChange={(lvl) => onUpdateConfig({ normalization_level: lvl })}
              items={[
                { value: "Quiet", label: "Quiet" },
                { value: "Normal", label: "Normal" },
                { value: "Loud", label: "Loud" },
              ]}
            />
          </div>
        )}

        <div className="settings-row">
          <div>
            <div className="settings-title">DAC direct passthrough</div>
            <div className="settings-desc">Bypass software resampling when an exclusive hardware device is selected</div>
          </div>
          <SquishSwitch
            checked={config.dac_passthrough}
            onChange={(next) => onUpdateConfig({ dac_passthrough: next })}
            ariaLabel="DAC direct passthrough"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Per-output equalizer memory</div>
            <div className="settings-desc">Automatically recall saved EQ settings for each headphone or speaker</div>
          </div>
          <SquishSwitch
            checked={config.auto_device_eq ?? true}
            onChange={(next) => onUpdateConfig({ auto_device_eq: next })}
            ariaLabel="Per-output equalizer memory"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Playback speed</div>
            <div className="settings-desc">Current speed: {(config.playback_speed || 1).toFixed(2)}x</div>
          </div>
          <RubberSegment<string>
            size="sm"
            aria-label="Playback speed"
            value={String(config.playback_speed || 1)}
            onChange={(v) => onUpdateConfig({ playback_speed: Number(v) })}
            items={[
              { value: "0.75", label: "0.75x" },
              { value: "1", label: "1x" },
              { value: "1.25", label: "1.25x" },
              { value: "1.5", label: "1.5x" },
              { value: "2", label: "2x" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Crossfade</div>
            <div className="settings-desc">
              {config.crossfade_ms > 0
                ? `Blend tracks over ${Math.round(config.crossfade_ms / 1000)} seconds`
                : "Gapless straight transition"}
            </div>
          </div>
          <div style={{ width: 170 }}>
            <ElasticSlider
              ariaLabel="Crossfade seconds"
              min={0}
              max={12}
              step={1}
              value={Math.round((config.crossfade_ms ?? 0) / 1000)}
              onChange={(s) => onUpdateConfig({ crossfade_ms: s * 1000 })}
            />
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Spatial audio</div>
            <div className="settings-desc">Optional binaural soundstage processing</div>
          </div>
          <RubberSegment<SpatialMode>
            size="sm"
            equalSlots={false}
            aria-label="Spatial audio"
            value={config.spatial_mode}
            onChange={(m) => onUpdateConfig({ spatial_mode: m })}
            items={[
              { value: "Off", label: "Off" },
              { value: "Crossfeed", label: "Crossfeed" },
              { value: "Wide", label: "Wide" },
              { value: "BinauralStage", label: "Binaural" },
              { value: "DolbyStage", label: "Dolby" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Bass boost</div>
            <div className="settings-desc">{(config.bass_boost_db ?? 0).toFixed(1)} dB low-end shelf</div>
          </div>
          <div style={{ width: 170 }}>
            <ElasticSlider
              ariaLabel="Bass boost dB"
              min={0}
              max={9}
              step={0.5}
              value={config.bass_boost_db ?? 0}
              onChange={(v) => onUpdateConfig({ bass_boost_db: v })}
            />
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Stereo width</div>
            <div className="settings-desc">{Math.round((config.stereo_width ?? 1) * 100)}%</div>
          </div>
          <div style={{ width: 170 }}>
            <ElasticSlider
              ariaLabel="Stereo width"
              min={50}
              max={150}
              step={5}
              value={Math.round((config.stereo_width ?? 1) * 100)}
              onChange={(v) => onUpdateConfig({ stereo_width: v / 100 })}
            />
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Room ambience</div>
            <div className="settings-desc">{Math.round((config.reverb_level ?? 0) * 100)}% subtle reverb</div>
          </div>
          <div style={{ width: 170 }}>
            <ElasticSlider
              ariaLabel="Room ambience"
              min={0}
              max={100}
              step={5}
              value={Math.round((config.reverb_level ?? 0) * 100)}
              onChange={(v) => onUpdateConfig({ reverb_level: v / 100 })}
            />
          </div>
        </div>
      </div>

      <h2 className="section-heading">Lyrics and metadata sources</h2>
      <div className="settings-group">
        {([
          ["lrclib_enabled", "LRCLIB", "Open synced lyrics database"],
          ["simpmusic_enabled", "SimpMusic lyrics", "Fallback synced lyrics lookup"],
          ["better_lyrics_enabled", "Better Lyrics", "Word-by-word timed lyrics provider"],
          ["lyrics_plus_enabled", "LyricsPlus", "Multi-source karaoke lyric timings"],
          ["paxsenix_enabled", "Paxsenix lyrics", "Additional word-sync fallback"],
          ["jiosaavn_direct_enabled", "JioSaavn direct", "Direct high-bitrate AAC fallback when available"],
          ["apple_art_enabled", "Apple artwork upgrades", "Fetch crisp square album covers and artist portraits"],
          ["musicbrainz_enabled", "MusicBrainz metadata", "Canonical release and credit lookup"],
        ] as Array<[keyof AppConfig["endpoints"], string, string]>).map(([key, title, desc]) => (
          <div className="settings-row" key={key}>
            <div>
              <div className="settings-title">{title}</div>
              <div className="settings-desc">{desc}</div>
            </div>
            <SquishSwitch
              checked={Boolean(config.endpoints[key])}
              onChange={(next) => updateEndpoint({ [key]: next })}
              ariaLabel={title}
              width={44}
              height={24}
            />
          </div>
        ))}

        <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 8 }}>
          <div className="settings-title">Self-hosted endpoints</div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <input
              className="field-input"
              style={{ flex: 1, minWidth: 220 }}
              placeholder="Lossless add-on worker URL"
              value={addonUrl}
              onChange={(e) => setAddonUrl(e.target.value)}
            />
            <button
              type="button"
              className="pill-btn"
              onClick={() => {
                updateEndpoint({ lossless_addon_url: addonUrl.trim() || null });
                onNotify("Saved lossless add-on endpoint");
              }}
            >
              Save
            </button>
          </div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <input
              className="field-input"
              style={{ flex: 1, minWidth: 220 }}
              placeholder="Artist signature API URL (optional)"
              value={sigUrl}
              onChange={(e) => setSigUrl(e.target.value)}
            />
            <button
              type="button"
              className="pill-btn"
              onClick={() => {
                updateEndpoint({ artist_signature_api: sigUrl.trim() || null });
                onNotify("Saved artist signature endpoint");
              }}
            >
              Save
            </button>
          </div>
        </div>
      </div>

      <h2 className="section-heading">Keyboard shortcuts</h2>
      <div className="settings-group">
        {SHORTCUTS.map((sc) => (
          <div className="settings-row" key={sc.keys}>
            <div className="settings-desc">{sc.desc}</div>
            <span className="quality-pill">{sc.keys}</span>
          </div>
        ))}
      </div>
    </>
  );
};
