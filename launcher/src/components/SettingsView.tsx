import React, { useEffect, useState } from "react";
import {
  ExternalLink,
  Keyboard,
  RefreshCw,
} from "lucide-react";

const GitHubMarkSvg: React.FC<{ size?: number }> = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <path d="M12 1.27a11 11 0 0 0-3.48 21.46c.55.09.73-.28.73-.55v-1.84c-3.03.64-3.67-1.46-3.67-1.46-.55-1.29-1.28-1.65-1.28-1.65-.92-.65.1-.65.1-.65 1.1 0 1.73 1.1 1.73 1.1.92 1.65 2.57 1.2 3.21.92a2.16 2.16 0 0 1 .64-1.47c-2.47-.27-5.04-1.19-5.04-5.5 0-1.1.46-2.1 1.2-2.84a3.76 3.76 0 0 1 .09-2.76s.91-.28 3.11 1.1c1.8-.49 3.7-.49 5.5 0 2.1-1.38 3.02-1.1 3.02-1.1a3.76 3.76 0 0 1 .1 2.76c.83.74 1.2 1.74 1.2 2.84 0 4.31-2.58 5.23-5.06 5.5.45.37.82 1.1.82 2.2v3.03c0 .27.19.64.74.55A11 11 0 0 0 12 1.27Z" />
  </svg>
);

const DiscordMarkSvg: React.FC<{ size?: number }> = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <path d="M20.32 4.37a19.79 19.79 0 0 0-4.89-1.51.07.07 0 0 0-.07.04c-.21.37-.44.86-.61 1.25a18.27 18.27 0 0 0-5.49 0 12.64 12.64 0 0 0-.62-1.25.08.08 0 0 0-.07-.04 19.74 19.74 0 0 0-4.89 1.51.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.05 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.22-2a.08.08 0 0 0-.04-.11 13.1 13.1 0 0 1-1.87-.89.08.08 0 0 1-.01-.13c.13-.09.25-.19.37-.29a.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01c.12.1.25.2.37.29a.08.08 0 0 1-.01.13c-.6.35-1.22.65-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.37 1.22 2a.08.08 0 0 0 .08.03 19.83 19.83 0 0 0 6-3.03.08.08 0 0 0 .03-.05c.5-5.18-.84-9.68-3.55-13.66a.06.06 0 0 0-.03-.03ZM8.02 15.33c-1.18 0-2.16-1.08-2.16-2.42 0-1.33.96-2.42 2.16-2.42 1.21 0 2.18 1.09 2.16 2.42 0 1.34-.96 2.42-2.16 2.42Zm7.97 0c-1.18 0-2.16-1.08-2.16-2.42 0-1.33.96-2.42 2.16-2.42 1.21 0 2.18 1.09 2.16 2.42 0 1.34-.95 2.42-2.16 2.42Z" />
  </svg>
);
import { api } from "../api";
import type {
  AccountProfile,
  AppConfig,
  AudioBackend,
  AudioQuality,
  ConnectCTrack,
  ConnectRemoteDevice,
  ConnectSessionView,
  DeviceCapabilities,
  DeviceEndpointInfo,
  IntegrationsStatus,
  SyncStatus,
  UpdateCheckResult,
  WindowControlStyle,
} from "../types";
import { EqualizerPanel } from "./EqualizerPanel";
import { GlideSelect } from "./GlideSelect";
import { deviceRegion, regionOptions } from "../regions";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";
import { AccountsSection } from "./settings/AccountsSection";
import { SyncBackupSection, type SettingsConfirmModal } from "./settings/SyncBackupSection";

const SHORTCUTS: Array<{ keys: string; desc: string }> = [
  { keys: "Space", desc: "Play or pause" },
  { keys: "Ctrl + K", desc: "Open Search & Discover" },
  { keys: "Ctrl + Left / Right", desc: "Previous or next track" },
  { keys: "Left / Right", desc: "Seek backward or forward 5 seconds" },
  { keys: "Ctrl + Up / Down", desc: "Adjust volume" },
  { keys: "L / Q / F", desc: "Toggle lyrics, queue, or fullscreen player" },
];

const SETTINGS_SECTIONS = [
  { id: "settings-accounts", num: "01", label: "Accounts" },
  { id: "settings-playback", num: "02", label: "Playback & Audio" },
  { id: "settings-sound", num: "03", label: "Sound & EQ" },
  { id: "settings-sync", num: "04", label: "Library & Sync" },
  { id: "settings-lyrics", num: "05", label: "Lyrics & Metadata" },
  { id: "settings-interface", num: "06", label: "Interface" },
  { id: "settings-about", num: "07", label: "About" },
] as const;

export const SettingsView: React.FC<{
  config: AppConfig;
  integrations: IntegrationsStatus | null;
  profile: AccountProfile | null;
  hardwareSampleRateHz: number | null;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onRefreshIntegrations: () => Promise<void>;
  onSyncSpotify: () => Promise<void>;
  spotifySyncTarget: string | null;
  onNotify: (msg: string) => void;
  connectView?: ConnectSessionView | null;
  syncStatus?: SyncStatus | null;
  activeConnectTargetId?: string | null;
  currentQueue?: ConnectCTrack[];
  currentIndex?: number;
  positionMs?: number;
  playing?: boolean;
  onRefreshConnect?: () => Promise<void>;
  onSelectLocalTarget?: (pullFromDevice?: ConnectRemoteDevice | null) => void;
  onSelectRemoteTarget?: (dev: ConnectRemoteDevice) => void;
  onPullFromDevice?: (dev: ConnectRemoteDevice) => void;
  onTransferredAway?: () => void;
  onOpenSubsonic?: () => void;
  onBackupRestored?: () => Promise<void>;
}> = ({
  config,
  integrations,
  profile,
  hardwareSampleRateHz,
  onUpdateConfig,
  onRefreshIntegrations,
  onSyncSpotify,
  spotifySyncTarget,
  onNotify,
  connectView = null,
  syncStatus = null,
  activeConnectTargetId = null,
  currentQueue = [],
  currentIndex = -1,
  positionMs = 0,
  playing = false,
  onRefreshConnect,
  onSelectLocalTarget,
  onSelectRemoteTarget,
  onPullFromDevice,
  onTransferredAway,
  onOpenSubsonic,
  onBackupRestored,
}) => {
  const [activeAnchor, setActiveAnchor] = useState<string>(SETTINGS_SECTIONS[0].id);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [outputDevices, setOutputDevices] = useState<MediaDeviceInfo[]>([]);
  const [wasapiDevices, setWasapiDevices] = useState<DeviceEndpointInfo[]>([]);
  const [probedCaps, setProbedCaps] = useState<DeviceCapabilities | null>(null);
  const [probingDevice, setProbingDevice] = useState(false);
  const [showShortcuts, setShowShortcuts] = useState(false);
  const [autostartEnabled, setAutostartEnabled] = useState<boolean>(config.launch_at_login ?? true);
  const [confirmModal, setConfirmModal] = useState<SettingsConfirmModal | null>(null);

  const updateEndpoint = (patch: Partial<AppConfig["endpoints"]>) => {
    onUpdateConfig({ endpoints: { ...config.endpoints, ...patch } });
  };

  useEffect(() => {
    api.getAutostartEnabled().then(setAutostartEnabled).catch(() => {});
  }, []);

  useEffect(() => {
    const loadWasapi = () => {
      api.audioListDevices().then(setWasapiDevices).catch(() => {});
    };
    loadWasapi();
    if (!navigator.mediaDevices?.enumerateDevices) return;
    const loadDevices = () => {
      navigator.mediaDevices
        .enumerateDevices()
        .then((list) => setOutputDevices(list.filter((d) => d.kind === "audiooutput")))
        .catch(() => {});
      loadWasapi();
    };
    loadDevices();
    navigator.mediaDevices.addEventListener?.("devicechange", loadDevices);
    return () => navigator.mediaDevices.removeEventListener?.("devicechange", loadDevices);
  }, []);

  useEffect(() => {
    const scroller = document.querySelector(".main-scroll");
    if (!scroller) return;
    const onScroll = () => {
      const topLine = scroller.getBoundingClientRect().top + 140;
      let current: string = SETTINGS_SECTIONS[0].id;
      for (const sec of SETTINGS_SECTIONS) {
        const el = document.getElementById(sec.id);
        if (el && el.getBoundingClientRect().top <= topLine) {
          current = sec.id;
        }
      }
      setActiveAnchor(current);
    };
    scroller.addEventListener("scroll", onScroll, { passive: true });
    onScroll();
    return () => scroller.removeEventListener("scroll", onScroll);
  }, []);

  const jumpToSection = (id: string) => {
    setActiveAnchor(id);
    const el = document.getElementById(id);
    if (el) {
      el.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  };

  return (
    <div className="view-enter settings-workspace">
      <div className="settings-main-col">
        <div className="hero-header" style={{ marginBottom: 16 }}>
          <div>
            <div className="home-metal-eyebrow">Preferences &amp; System</div>
            <h1 className="hero-title">Settings</h1>
          </div>
        </div>

        {/* 01. ACCOUNTS */}
        <AccountsSection
          config={config}
          integrations={integrations}
          profile={profile}
          spotifySyncTarget={spotifySyncTarget}
          onUpdateConfig={onUpdateConfig}
          onRefreshIntegrations={onRefreshIntegrations}
          onSyncSpotify={onSyncSpotify}
          onNotify={onNotify}
          onOpenSubsonic={onOpenSubsonic}
        />

        {/* 02. PLAYBACK & AUDIO */}
        <section id="settings-playback" className="settings-anchor-section">
          <div className="settings-section-kicker">
            <span className="settings-section-num">02</span>
            <h2 className="section-heading">Playback &amp; audio output</h2>
          </div>
          <div className="settings-group">
            <div className="settings-row">
              <div>
                <div className="settings-title">Streaming quality</div>
                <div className="settings-desc">
                  Choose automatic adaptive quality, high bitrate, or lossless FLAC
                  {hardwareSampleRateHz
                    ? ` · Active output ${(hardwareSampleRateHz / 1000).toFixed(1)} kHz`
                    : ""}
                </div>
              </div>
              <RubberSegment<AudioQuality>
                size="sm"
                equalSlots={false}
                aria-label="Streaming quality"
                value={config.audio_quality}
                onChange={(q) => onUpdateConfig({ audio_quality: q })}
                items={[
                  { value: "Auto", label: "Auto" },
                  { value: "High", label: "High" },
                  { value: "Lossless", label: "Lossless" },
                ]}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Audio engine</div>
                <div className="settings-desc">
                  Native Windows WASAPI audio engine or standard system mixer
                </div>
              </div>
              <RubberSegment<AudioBackend>
                size="sm"
                equalSlots={false}
                aria-label="Audio engine"
                value={config.audio_backend ?? "Auto"}
                onChange={(b) => onUpdateConfig({ audio_backend: b })}
                items={[
                  { value: "Auto", label: "Auto" },
                  { value: "WasapiShared", label: "Shared" },
                  { value: "WasapiExclusive", label: "Exclusive" },
                  { value: "WebAudio", label: "System" },
                ]}
              />
            </div>

            {(wasapiDevices.length > 0 || outputDevices.length > 0) && (
              <div
                className="settings-row"
                style={{ flexDirection: "column", alignItems: "stretch", gap: 10 }}
              >
                <div
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    gap: 12,
                  }}
                >
                  <div>
                    <div className="settings-title">Output device</div>
                    <div className="settings-desc">
                      Select headphones, speakers, or external USB DAC
                    </div>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <GlideSelect
                      style={{ width: 256 }}
                      menuWidth={256}
                      align="right"
                      value={config.output_device_id ?? ""}
                      onChange={(val) => {
                        onUpdateConfig({ output_device_id: val || null });
                        setProbedCaps(null);
                      }}
                      options={[
                        { value: "", label: "System default" },
                        ...(wasapiDevices.length > 0
                          ? wasapiDevices.map((dev) => ({
                              value: dev.id,
                              label: `${dev.name}${dev.is_default ? " (Default)" : ""}`,
                            }))
                          : outputDevices.map((dev, idx) => ({
                              value: dev.deviceId,
                              label: dev.label || `Audio Device ${idx + 1}`,
                            }))),
                      ]}
                    />
                    {wasapiDevices.length > 0 && (
                      <button
                        type="button"
                        className="pill-btn"
                        disabled={probingDevice}
                        onClick={async () => {
                          setProbingDevice(true);
                          try {
                            const caps = await api.audioProbeDevice(config.output_device_id ?? null);
                            setProbedCaps(caps);
                          } catch (e) {
                            onNotify(`Check failed: ${String(e)}`);
                          } finally {
                            setProbingDevice(false);
                          }
                        }}
                      >
                        <RefreshCw size={13} className={probingDevice ? "spin" : ""} />
                        <span>{probingDevice ? "Checking" : "Check"}</span>
                      </button>
                    )}
                  </div>
                </div>
                {probedCaps && (
                  <div className="settings-probe-summary">
                    <div>
                      <strong>{probedCaps.endpoint.name}</strong> ·{" "}
                      {probedCaps.endpoint.mix_sample_rate_hz / 1000} kHz ·{" "}
                      {probedCaps.endpoint.mix_channel_layout} ·{" "}
                      {probedCaps.exclusive_supported ? "Exclusive supported" : "Shared mixer"}
                    </div>
                  </div>
                )}
              </div>
            )}

            <div className="settings-row">
              <div>
                <div className="settings-title">Direct DAC passthrough</div>
                <div className="settings-desc">
                  Bypass optional DSP processing when using an exclusive hardware output
                </div>
              </div>
              <SquishSwitch
                checked={config.dac_passthrough}
                onChange={(next) => onUpdateConfig({ dac_passthrough: next })}
                ariaLabel="Direct DAC passthrough"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">AutoPlay similar music</div>
                <div className="settings-desc">
                  Continue playing related tracks automatically when your queue finishes
                </div>
              </div>
              <SquishSwitch
                checked={config.auto_play_radio}
                onChange={(next) => onUpdateConfig({ auto_play_radio: next })}
                ariaLabel="AutoPlay similar music"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Skip non-music segments</div>
                <div className="settings-desc">
                  Automatically skip intros, outros, and silence using SponsorBlock
                </div>
              </div>
              <SquishSwitch
                checked={config.endpoints.sponsorblock_enabled}
                onChange={(next) => updateEndpoint({ sponsorblock_enabled: next })}
                ariaLabel="Skip non-music segments"
                width={44}
                height={24}
              />
            </div>
          </div>
        </section>

        {/* 03. SOUND & EQ */}
        <section id="settings-sound" className="settings-anchor-section">
          <div className="settings-section-kicker">
            <span className="settings-section-num">03</span>
            <h2 className="section-heading">Sound &amp; equalizer</h2>
          </div>
          <EqualizerPanel config={config} onUpdateConfig={onUpdateConfig} />
          <div className="settings-group" style={{ marginTop: 14 }}>
            <div className="settings-row">
              <div>
                <div className="settings-title">Remember EQ per output device</div>
                <div className="settings-desc">
                  Automatically restore saved EQ settings for each headphone or speaker
                </div>
              </div>
              <SquishSwitch
                checked={config.auto_device_eq ?? true}
                onChange={(next) => onUpdateConfig({ auto_device_eq: next })}
                ariaLabel="Remember EQ per output device"
                width={44}
                height={24}
              />
            </div>
          </div>
        </section>

        {/* 04. LIBRARY & SYNC */}
        <SyncBackupSection
          config={config}
          integrations={integrations}
          connectView={connectView}
          syncStatus={syncStatus}
          activeConnectTargetId={activeConnectTargetId}
          currentQueue={currentQueue}
          currentIndex={currentIndex}
          positionMs={positionMs}
          playing={playing}
          onUpdateConfig={onUpdateConfig}
          onRefreshIntegrations={onRefreshIntegrations}
          onRefreshConnect={onRefreshConnect}
          onSelectLocalTarget={onSelectLocalTarget}
          onSelectRemoteTarget={onSelectRemoteTarget}
          onPullFromDevice={onPullFromDevice}
          onTransferredAway={onTransferredAway}
          onBackupRestored={onBackupRestored}
          onConfirm={setConfirmModal}
          onNotify={onNotify}
        />

        {/* 05. LYRICS & METADATA */}
        <section id="settings-lyrics" className="settings-anchor-section">
          <div className="settings-section-kicker">
            <span className="settings-section-num">05</span>
            <h2 className="section-heading">Lyrics &amp; metadata</h2>
          </div>
          <div className="settings-group">
            <div className="settings-row">
              <div>
                <div className="settings-title">Lyrics depth focus</div>
                <div className="settings-desc">
                  Softly defocus surrounding lyric lines so the active verse stands out clearly
                </div>
              </div>
              <SquishSwitch
                checked={config.lyrics_blur_lines}
                onChange={(next) => onUpdateConfig({ lyrics_blur_lines: next })}
                ariaLabel="Lyrics depth focus"
                width={44}
                height={24}
              />
            </div>

            {(
              [
                ["better_lyrics_enabled", "Word-by-word timed lyrics", "High-precision syllable and word sync"],
                ["lrclib_enabled", "LRCLIB synced lyrics", "Community synced lyric lines"],
                ["lyrics_plus_enabled", "LyricsPlus timings", "Multi-catalogue karaoke timings"],
                ["simpmusic_enabled", "Fallback synced lyrics", "Secondary lyric timing lookup"],
                ["apple_art_enabled", "High-resolution artwork", "Upgrade album covers and artist portraits automatically"],
                ["musicbrainz_enabled", "Canonical release credits", "Match official album titles and release dates"],
                ["jiosaavn_direct_enabled", "High-bitrate regional catalogue", "Use direct high-bitrate streams where available"],
              ] as Array<[keyof AppConfig["endpoints"], string, string]>
            ).map(([key, title, desc]) => (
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
          </div>
        </section>

        {/* 06. INTERFACE */}
        <section id="settings-interface" className="settings-anchor-section">
          <div className="settings-section-kicker">
            <span className="settings-section-num">06</span>
            <h2 className="section-heading">Interface &amp; window</h2>
          </div>
          <div className="settings-group">
            <div className="settings-row">
              <div>
                <div className="settings-title">Window controls</div>
                <div className="settings-desc">Choose top-right traffic lights or standard Windows controls</div>
              </div>
              <RubberSegment<WindowControlStyle>
                size="sm"
                equalSlots={false}
                aria-label="Window controls"
                value={config.window_controls}
                onChange={(wc) => onUpdateConfig({ window_controls: wc })}
                items={[
                  { value: "MacOsTrafficLights", label: "macOS" },
                  { value: "WindowsGlass", label: "Windows" },
                ]}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Compact track rows</div>
                <div className="settings-desc">Denser row spacing for large playlists and albums</div>
              </div>
              <SquishSwitch
                checked={config.compact_rows}
                onChange={(next) => onUpdateConfig({ compact_rows: next })}
                ariaLabel="Compact track rows"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Keep in system tray</div>
                <div className="settings-desc">
                  Keep Sonora running and music playing when the window closes. Turn off to quit when closed.
                </div>
              </div>
              <SquishSwitch
                checked={config.close_to_tray}
                onChange={(next) => onUpdateConfig({ close_to_tray: next })}
                ariaLabel="Keep in system tray"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Launch at login</div>
                <div className="settings-desc">
                  Start Sonora minimized to the system tray when you sign in to Windows.
                </div>
              </div>
              <SquishSwitch
                checked={autostartEnabled}
                onChange={async (next) => {
                  try {
                    const actual = await api.setAutostartEnabled(next);
                    setAutostartEnabled(actual);
                    onUpdateConfig({ launch_at_login: actual });
                    onNotify(actual ? "Launch at login enabled" : "Launch at login disabled");
                  } catch (e) {
                    onNotify(String(e));
                  }
                }}
                ariaLabel="Launch at login"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Automatic updates</div>
                <div className="settings-desc">
                  Check on startup and every 6 hours, verify SHA-256 checksums, and install silently while keeping your library.
                </div>
              </div>
              <SquishSwitch
                checked={config.auto_update ?? true}
                onChange={(next) => onUpdateConfig({ auto_update: next })}
                ariaLabel="Automatic updates"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Reduce motion</div>
                <div className="settings-desc">Minimize transitions and animated indicators</div>
              </div>
              <SquishSwitch
                checked={config.reduce_motion}
                onChange={(next) => onUpdateConfig({ reduce_motion: next })}
                ariaLabel="Reduce motion"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Catalogue region</div>
                <div className="settings-desc">Country used for charts and discovery shelves</div>
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                <GlideSelect ariaLabel="Catalogue region" align="right" value={config.country_code || "US"} options={[...regionOptions, {value: "ZZ", label: "Global"}]} onChange={code => onUpdateConfig({country_code:code})} />
                {deviceRegion() !== null && deviceRegion() !== config.country_code && <button type="button" className="pill-btn" onClick={() => {const region = deviceRegion(); if (region) onUpdateConfig({country_code:region});}}>Use device region</button>}
                <button
                  type="button"
                  className="pill-btn"
                  onClick={() => onUpdateConfig({ onboarding_done: false })}
                >
                  Taste setup
                </button>
              </div>
            </div>

            <div
              className="settings-row"
              style={{ flexDirection: "column", alignItems: "stretch", gap: 12 }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <div>
                  <div className="settings-title">Keyboard shortcuts</div>
                  <div className="settings-desc">Desktop playback and navigation hotkeys</div>
                </div>
                <button
                  type="button"
                  className="pill-btn"
                  onClick={() => setShowShortcuts((v) => !v)}
                >
                  <Keyboard size={13} />
                  <span>{showShortcuts ? "Hide" : "View shortcuts"}</span>
                </button>
              </div>
              {showShortcuts && (
                <div className="settings-shortcuts-grid">
                  {SHORTCUTS.map((sc) => (
                    <div className="settings-shortcut-item" key={sc.keys}>
                      <span>{sc.desc}</span>
                      <kbd className="settings-kbd">{sc.keys}</kbd>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </section>

        {/* 07. ABOUT */}
        <section id="settings-about" className="settings-anchor-section">
          <div className="settings-section-kicker">
            <span className="settings-section-num">07</span>
            <h2 className="section-heading">About Sonora</h2>
          </div>
          <div className="settings-group">
            <div className="settings-row">
              <div>
                <div className="settings-title">Sonora Desktop 0.5.1</div>
                <div className="settings-desc">
                  {updateResult
                    ? `Latest release: ${updateResult.tag_name}`
                    : "Official desktop client"}
                </div>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                {updateResult && (
                  <a
                    className="pill-btn primary"
                    href={updateResult.html_url}
                    target="_blank"
                    rel="noreferrer"
                  >
                    <ExternalLink size={13} />
                    <span>Open release</span>
                  </a>
                )}
                <button
                  type="button"
                  className="pill-btn"
                  onClick={async () => {
                    try {
                      const res = await api.checkAppUpdate();
                      setUpdateResult(res);
                      if (!res) {
                        onNotify("You are on the latest version");
                      } else if (config.auto_update ?? true) {
                        onNotify(`Downloading Sonora ${res.tag_name}...`);
                        await api.installAvailableUpdate();
                      }
                    } catch (e) {
                      onNotify(String(e));
                    }
                  }}
                >
                  Check updates
                </button>
              </div>
            </div>

            <div className="settings-row">
              <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                <img
                  className="account-avatar-lg"
                  src="https://avatars.githubusercontent.com/u/110771545?v=4"
                  alt="Kuber Bassi"
                />
                <div>
                  <div className="settings-title">Kuber Bassi</div>
                  <div className="settings-desc">Creator and maintainer of Sonora</div>
                </div>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <a
                  className="pill-btn no-underline-btn"
                  href="https://github.com/kuberbassi/Sonora"
                  target="_blank"
                  rel="noreferrer"
                >
                  <GitHubMarkSvg size={14} />
                  <span>GitHub</span>
                </a>
                <a
                  className="pill-btn primary no-underline-btn"
                  href="https://discord.gg/nt9EJJUxXy"
                  target="_blank"
                  rel="noreferrer"
                >
                  <DiscordMarkSvg size={15} />
                  <span>Discord</span>
                </a>
              </div>
            </div>
          </div>
        </section>
      </div>

      {/* Right-Hand Sticky Quick Navigation Rail */}
      <aside className="settings-rail" aria-label="Settings sections">
        <div className="settings-rail-card">
          <div className="settings-rail-title">On this page</div>
          <nav className="settings-rail-nav">
            {SETTINGS_SECTIONS.map((sec) => {
              const active = activeAnchor === sec.id;
              return (
                <button
                  key={sec.id}
                  type="button"
                  className={`settings-rail-link${active ? " is-active" : ""}`}
                  onClick={() => jumpToSection(sec.id)}
                >
                  <span className="settings-rail-num">{sec.num}</span>
                  <span className="settings-rail-label">{sec.label}</span>
                </button>
              );
            })}
          </nav>
        </div>
      </aside>

      {confirmModal && (
        <div
          className="sonora-confirm-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={confirmModal.title}
          onClick={() => setConfirmModal(null)}
        >
          <div className="sonora-confirm-card" onClick={(e) => e.stopPropagation()}>
            <div className="sonora-confirm-title">{confirmModal.title}</div>
            <div className="sonora-confirm-body">{confirmModal.body}</div>
            <div className="sonora-confirm-actions">
              <button type="button" className="pill-btn" onClick={() => setConfirmModal(null)}>
                Cancel
              </button>
              <button
                type="button"
                className="pill-btn primary"
                onClick={() => {
                  const action = confirmModal.onConfirm;
                  setConfirmModal(null);
                  void action();
                }}
              >
                {confirmModal.confirmLabel}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
