import React, { useEffect, useRef, useState } from "react";
import {
  ExternalLink,
  Keyboard,
  QrCode,
  RefreshCw,
  Server,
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
  BackupPreviewReport,
  ChannelOption,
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
import { ConnectDevicesCard } from "./ConnectDevicesCard";
import { EqualizerPanel } from "./EqualizerPanel";
import { GlideSelect } from "./GlideSelect";
import { deviceRegion, regionOptions } from "../regions";
import { PhoneQrCard } from "./PhoneQrCard";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";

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
  const [showQr, setShowQr] = useState(false);
  const [lbDraft, setLbDraft] = useState("");
  const [lfmPending, setLfmPending] = useState<{ token: string; authUrl: string } | null>(null);
  const [lfmChecking, setLfmChecking] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [channels, setChannels] = useState<ChannelOption[]>([]);
  const [outputDevices, setOutputDevices] = useState<MediaDeviceInfo[]>([]);
  const [wasapiDevices, setWasapiDevices] = useState<DeviceEndpointInfo[]>([]);
  const [probedCaps, setProbedCaps] = useState<DeviceCapabilities | null>(null);
  const [probingDevice, setProbingDevice] = useState(false);
  const [showShortcuts, setShowShortcuts] = useState(false);
  const [autostartEnabled, setAutostartEnabled] = useState<boolean>(config.launch_at_login ?? true);
  const [backupBusy, setBackupBusy] = useState(false);
  const [backupStatus, setBackupStatus] = useState<string | null>(null);
  const [backupPreview, setBackupPreview] = useState<{ raw: string; filename: string; report: BackupPreviewReport } | null>(null);
  const backupFileInputRef = useRef<HTMLInputElement | null>(null);
  const [syncingFullHistory, setSyncingFullHistory] = useState(false);
  const [confirmModal, setConfirmModal] = useState<{
    title: string;
    body: string;
    confirmLabel: string;
    onConfirm: () => Promise<void> | void;
  } | null>(null);

  const updateEndpoint = (patch: Partial<AppConfig["endpoints"]>) => {
    onUpdateConfig({ endpoints: { ...config.endpoints, ...patch } });
  };

  useEffect(() => {
    api.getAutostartEnabled().then(setAutostartEnabled).catch(() => {});
  }, []);

  useEffect(() => {
    if (!integrations?.ytm_signed_in) {
      setChannels([]);
      return;
    }
    api.getYtmChannels().then(setChannels).catch(() => {});
  }, [integrations?.ytm_signed_in]);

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

  // Auto-poll Last.fm authorization while waiting for browser approval
  useEffect(() => {
    if (!lfmPending) return;
    let cancelled = false;
    let attempts = 0;
    const timer = window.setInterval(async () => {
      if (cancelled) return;
      attempts += 1;
      if (attempts > 48) {
        window.clearInterval(timer);
        return;
      }
      try {
        const user = await api.finishLastfmAuth(lfmPending.token);
        if (cancelled) return;
        window.clearInterval(timer);
        setLfmPending(null);
        await onRefreshIntegrations();
        onNotify(`Signed in to Last.fm as ${user}`);
      } catch (e) {
        const msg = String(e).toLowerCase();
        if (!msg.includes("waiting for last.fm") && !msg.includes("not been authorized")) {
          window.clearInterval(timer);
          setLfmPending(null);
          onNotify(String(e));
        }
      }
    }, 2500);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [lfmPending, onRefreshIntegrations, onNotify]);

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
        <section id="settings-accounts" className="settings-anchor-section">
          <div className="settings-section-kicker">
            <span className="settings-section-num">01</span>
            <h2 className="section-heading">Accounts &amp; integrations</h2>
          </div>
          <div className="settings-group">
            <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 12 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 16 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                  {profile?.avatar_url && (
                    <img className="account-avatar-lg" src={profile.avatar_url} alt="" />
                  )}
                  <div>
                    <div className="settings-title">{profile ? profile.name : "YouTube Music"}</div>
                    <div className="settings-desc">
                      {integrations?.ytm_signed_in
                        ? profile?.handle
                          ? `Connected (${profile.handle})`
                          : "Signed in to YouTube Music"
                        : "Scan the pairing QR from Sonora on your phone"}
                    </div>
                  </div>
                </div>
                <div style={{ display: "flex", gap: 8 }}>
                  <button
                    type="button"
                    className={`pill-btn${showQr ? " primary" : ""}`}
                    onClick={() => setShowQr((q) => !q)}
                  >
                    <QrCode size={14} />
                    <span>{showQr ? "Hide QR" : "Pair phone"}</span>
                  </button>
                  {integrations?.ytm_signed_in && (
                    <button
                      type="button"
                      className="pill-btn"
                      onClick={async () => {
                        await api.signOutYtm();
                        await onRefreshIntegrations();
                        onNotify("Signed out of YouTube Music");
                      }}
                    >
                      Sign out
                    </button>
                  )}
                </div>
              </div>

              {showQr && <PhoneQrCard />}
              {channels.length > 1 && (
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 12,
                    paddingTop: 4,
                  }}
                >
                  <span className="settings-desc">Active YouTube Music profile</span>
                  <GlideSelect
                    value={channels.find((c) => c.selected)?.page_id ?? channels[0]?.page_id ?? ""}
                    options={channels.map((ch, idx) => ({
                      value: ch.page_id ?? `idx:${idx}`,
                      label: ch.handle ? `${ch.name} (${ch.handle})` : ch.name,
                    }))}
                    onChange={async (val) => {
                      const chosen = channels.find(
                        (ch, idx) => (ch.page_id ?? `idx:${idx}`) === val
                      );
                      if (!chosen) return;
                      await api.selectYtmChannel(
                        chosen.page_id,
                        chosen.data_sync_id,
                        chosen.auth_user
                      );
                      setChannels((prev) =>
                        prev.map((c) => ({
                          ...c,
                          selected: (c.page_id ?? "") === (chosen.page_id ?? ""),
                        }))
                      );
                      await onRefreshIntegrations();
                      onNotify(`Switched profile to ${chosen.name}`);
                    }}
                  />
                </div>
              )}
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Spotify</div>
                <div className="settings-desc">
                  {integrations?.spotify_connected
                    ? "Connected - playlists, folders, and mixes stay mirrored"
                    : "Mirror your Spotify playlists, folders, and personal mixes"}
                </div>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                {integrations?.spotify_connected ? (
                  <>
                    <button
                      type="button"
                      className="pill-btn primary"
                      disabled={spotifySyncTarget !== null}
                      onClick={onSyncSpotify}
                    >
                      <RefreshCw size={13} className={spotifySyncTarget === "all" ? "spin" : ""} />
                      <span>Sync</span>
                    </button>
                    <button type="button" className="pill-btn" disabled={spotifySyncTarget !== null} onClick={() => api.openSpotifyLogin().catch((e)=>onNotify(String(e)))}>Reconnect</button>
                    <button
                      type="button"
                      className="pill-btn"
                      onClick={async () => {
                        await api.signOutSpotify();
                        await onRefreshIntegrations();
                        onNotify("Disconnected Spotify");
                      }}
                    >
                      Disconnect
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    className="pill-btn primary"
                    onClick={() => api.openSpotifyLogin()}
                  >
                    Connect Spotify
                  </button>
                )}
              </div>
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Last.fm</div>
                <div className="settings-desc">
                  {integrations?.lastfm_user
                    ? `Scrobbling as ${integrations.lastfm_user}`
                    : lfmPending
                      ? "Waiting for approval in your browser. Click Allow access on Last.fm to connect automatically."
                      : integrations?.lastfm_has_keys
                        ? "Connect your Last.fm account to scrobble listens automatically"
                        : "Sign in on Sonora mobile and pair via QR to transfer Last.fm"}
                </div>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                {integrations?.lastfm_user ? (
                  <button
                    type="button"
                    className="pill-btn"
                    onClick={async () => {
                      await api.signOutLastfm();
                      await onRefreshIntegrations();
                      onNotify("Signed out of Last.fm");
                    }}
                  >
                    Sign out
                  </button>
                ) : integrations?.lastfm_has_keys ? (
                  !lfmPending ? (
                    <button
                      type="button"
                      className="pill-btn primary"
                      onClick={async () => {
                        try {
                          const init = await api.startLastfmAuth();
                          setLfmPending({ token: init.token, authUrl: init.auth_url });
                          try {
                            await api.openExternalUrl(init.auth_url);
                          } catch {
                            window.open(init.auth_url, "_blank");
                          }
                          onNotify("Opened Last.fm in your browser. Approve Sonora to finish connecting.");
                        } catch (e) {
                          onNotify(String(e));
                        }
                      }}
                    >
                      Connect Last.fm
                    </button>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="pill-btn"
                        onClick={async () => {
                          try {
                            await api.openExternalUrl(lfmPending.authUrl);
                          } catch {
                            window.open(lfmPending.authUrl, "_blank");
                          }
                        }}
                      >
                        Open browser
                      </button>
                      <button
                        type="button"
                        className="pill-btn primary"
                        disabled={lfmChecking}
                        onClick={async () => {
                          setLfmChecking(true);
                          try {
                            const user = await api.finishLastfmAuth(lfmPending.token);
                            setLfmPending(null);
                            await onRefreshIntegrations();
                            onNotify(`Signed in to Last.fm as ${user}`);
                          } catch (e) {
                            const msg = String(e);
                            if (msg.toLowerCase().includes("waiting for last.fm") || msg.toLowerCase().includes("not been authorized")) {
                              onNotify("Waiting for approval in your browser. Click Allow access on Last.fm first.");
                            } else {
                              onNotify(msg);
                            }
                          } finally {
                            setLfmChecking(false);
                          }
                        }}
                      >
                        {lfmChecking ? "Checking..." : "Complete sign in"}
                      </button>
                      <button
                        type="button"
                        className="pill-btn"
                        onClick={() => setLfmPending(null)}
                      >
                        Cancel
                      </button>
                    </>
                  )
                ) : (
                  <button type="button" className="pill-btn" onClick={() => setShowQr(true)}>
                    Pair via QR
                  </button>
                )}
              </div>
            </div>

            <div className="settings-row">
              <div style={{ flex: 1, marginRight: 16 }}>
                <div className="settings-title">ListenBrainz</div>
                <div className="settings-desc">
                  {integrations?.listenbrainz_user
                    ? `Scrobbling as ${integrations.listenbrainz_user}`
                    : "Open-source listening history via your ListenBrainz token"}
                </div>
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                {integrations?.listenbrainz_user ? (
                  <button
                    type="button"
                    className="pill-btn"
                    onClick={async () => {
                      await api.setListenBrainzToken("");
                      await onRefreshIntegrations();
                      onNotify("Disconnected ListenBrainz");
                    }}
                  >
                    Disconnect
                  </button>
                ) : (
                  <>
                    <input
                      className="field-input"
                      style={{ width: 200 }}
                      type="password"
                      placeholder="User token"
                      value={lbDraft}
                      onChange={(e) => setLbDraft(e.target.value)}
                    />
                    <button
                      type="button"
                      className="pill-btn primary"
                      onClick={async () => {
                        try {
                          const user = await api.setListenBrainzToken(lbDraft);
                          setLbDraft("");
                          await onRefreshIntegrations();
                          onNotify(
                            user ? `Connected ListenBrainz as ${user}` : "Cleared ListenBrainz"
                          );
                        } catch (e) {
                          onNotify(String(e));
                        }
                      }}
                    >
                      Connect
                    </button>
                  </>
                )}
              </div>
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Discord Rich Presence</div>
                <div className="settings-desc">
                  Show current song, album artwork, and progress on your Discord profile
                </div>
              </div>
              <SquishSwitch
                checked={config.discord_rpc_enabled}
                onChange={(next) => onUpdateConfig({ discord_rpc_enabled: next })}
                ariaLabel="Discord Rich Presence"
                width={44}
                height={24}
              />
            </div>

            {onOpenSubsonic && (
              <div className="settings-row">
                <div>
                  <div className="settings-title">Personal media server</div>
                  <div className="settings-desc">
                    Connect a self-hosted Navidrome, Subsonic, or Jellyfin library
                  </div>
                </div>
                <button type="button" className="pill-btn" onClick={onOpenSubsonic}>
                  <Server size={13} />
                  <span>Open server</span>
                </button>
              </div>
            )}
          </div>
        </section>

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
        <section id="settings-sync" className="settings-anchor-section">
          <div className="settings-section-kicker">
            <span className="settings-section-num">04</span>
            <h2 className="section-heading">Devices, library &amp; sync</h2>
          </div>
          <ConnectDevicesCard
            connectView={connectView}
            syncStatus={syncStatus}
            activeTargetId={activeConnectTargetId}
            currentQueue={currentQueue}
            currentIndex={currentIndex}
            positionMs={positionMs}
            playing={playing}
            onSelectLocalTarget={onSelectLocalTarget}
            onSelectRemoteTarget={onSelectRemoteTarget}
            onPullFromDevice={onPullFromDevice}
            onTransferredAway={onTransferredAway}
            onRefresh={onRefreshConnect ?? (async () => {})}
            onNotify={onNotify}
          />
          <div className="settings-group" style={{ marginTop: 14 }}>
            <div className="settings-row">
              <div>
                <div className="settings-title">Two-way YouTube Music history</div>
                <div className="settings-desc">
                  Keep your YouTube Music listening history synced across mobile and desktop
                </div>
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
                <div className="settings-desc">
                  Refresh linked Spotify playlists and folders automatically in the background
                </div>
              </div>
              <SquishSwitch
                checked={config.spotify_auto_sync}
                onChange={(next) => onUpdateConfig({ spotify_auto_sync: next })}
                ariaLabel="Auto-sync Spotify playlists"
                width={44}
                height={24}
              />
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-title">Sync likes with Spotify</div>
                <div className="settings-desc">
                  Mirror liked songs back to your Spotify Liked Songs library
                </div>
              </div>
              <SquishSwitch
                checked={config.spotify_save_likes ?? true}
                onChange={(next) => onUpdateConfig({ spotify_save_likes: next })}
                ariaLabel="Sync likes with Spotify"
                width={44}
                height={24}
              />
            </div>

            {integrations?.connect_history_linked && (
              <div className="settings-row">
                <div>
                  <div className="settings-title">Paired device group</div>
                  <div className="settings-desc">
                    Unlink this computer from your paired Sonora phone group
                  </div>
                </div>
                <div className="settings-inline-actions">
                <button
                  type="button"
                  className="pill-btn"
                  disabled={syncingFullHistory}
                  onClick={() => {
                    setConfirmModal({
                      title: "Sync full listening history?",
                      body: "Include your older local listening history in this encrypted paired device group so all Wrapped years stay synced across devices.",
                      confirmLabel: "Sync full history",
                      onConfirm: async () => {
                        setSyncingFullHistory(true);
                        try {
                          const received = await api.syncFullHistory();
                          await onRefreshConnect?.();
                          onNotify(received > 0 ? `Synced full history (${received} plays imported)` : "Full listening history synced");
                        } catch (error) {
                          onNotify(String(error));
                        } finally {
                          setSyncingFullHistory(false);
                        }
                      },
                    });
                  }}
                >
                  {syncingFullHistory ? "Syncing..." : "Sync full history"}
                </button>
                <button
                  type="button"
                  className="pill-btn"
                  onClick={async () => {
                    await api.unlinkConnectHistory();
                    await onRefreshIntegrations();
                    onNotify("Unlinked paired device group");
                  }}
                >
                  Unlink device
                </button>
                </div>
              </div>
            )}
            <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 12 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 16, flexWrap: "wrap" }}>
                <div>
                  <div className="settings-title">Backup &amp; restore</div>
                  <div className="settings-desc">
                    Export a SHA-256 verified backup of playlists, folders, likes, Spotify links, settings, and full multi-year Wrapped history. Logins and downloaded audio files stay local.
                  </div>
                </div>
                <div className="settings-inline-actions">
                  <input
                    ref={backupFileInputRef}
                    type="file"
                    accept=".json,application/json"
                    style={{ display: "none" }}
                    onChange={async (e) => {
                      const file = e.target.files?.[0];
                      e.target.value = "";
                      if (!file) return;
                      setBackupBusy(true);
                      setBackupStatus(null);
                      try {
                        const raw = await file.text();
                        const report = await api.previewBackupJson(raw);
                        setBackupPreview({ raw, filename: file.name, report });
                      } catch (err) {
                        setBackupPreview(null);
                        const msg = `Invalid backup: ${String(err)}`;
                        setBackupStatus(msg);
                        onNotify(msg);
                      } finally {
                        setBackupBusy(false);
                      }
                    }}
                  />
                  <button
                    type="button"
                    className="pill-btn"
                    disabled={backupBusy}
                    onClick={async () => {
                      setBackupBusy(true);
                      setBackupStatus(null);
                      try {
                        const targetPath = await api.defaultBackupPath();
                        const summary = await api.exportBackupFile(targetPath);
                        const msg = `Exported to ${targetPath} (${summary.playlist_count} playlists, ${summary.liked_count} liked, ${summary.play_history_count} plays)`;
                        setBackupStatus(msg);
                        onNotify("Backup exported with SHA-256 verification");
                      } catch (err) {
                        const msg = `Export failed: ${String(err)}`;
                        setBackupStatus(msg);
                        onNotify(msg);
                      } finally {
                        setBackupBusy(false);
                      }
                    }}
                  >
                    Export backup
                  </button>
                  <button
                    type="button"
                    className="pill-btn"
                    disabled={backupBusy}
                    onClick={() => backupFileInputRef.current?.click()}
                  >
                    Import backup
                  </button>
                </div>
              </div>

              {backupPreview && (
                <div
                  style={{
                    padding: "12px 14px",
                    borderRadius: 12,
                    background: "rgba(255, 255, 255, 0.04)",
                    border: "1px solid rgba(255, 255, 255, 0.09)",
                    display: "flex",
                    flexDirection: "column",
                    gap: 10,
                  }}
                >
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12, flexWrap: "wrap" }}>
                    <div className="settings-title" style={{ fontSize: 13 }}>
                      Preview: {backupPreview.filename} (v{backupPreview.report.incoming.schema_version}
                      {backupPreview.report.incoming.checksum_verified ? " · SHA-256 verified" : " · No checksum"})
                    </div>
                  </div>
                  <div className="settings-desc" style={{ lineHeight: 1.55 }}>
                    Playlists: {backupPreview.report.incoming.playlist_count} (current {backupPreview.report.current_playlist_count}) ·
                    Folders: {backupPreview.report.incoming.folder_count} (current {backupPreview.report.current_folder_count}) ·
                    Liked: {backupPreview.report.incoming.liked_count} (current {backupPreview.report.current_liked_count}) ·
                    History plays: {backupPreview.report.incoming.play_history_count} (current {backupPreview.report.current_play_history_count}) ·
                    Spotify links: {backupPreview.report.incoming.spotify_sync_count} ·
                    Wrapped: {backupPreview.report.incoming_wrapped_minutes} min (current {backupPreview.report.current_wrapped_minutes} min)
                  </div>
                  {backupPreview.report.incoming.warnings.length > 0 && (
                    <div className="settings-desc" style={{ opacity: 0.78 }}>
                      {backupPreview.report.incoming.warnings.join(" ")}
                    </div>
                  )}
                  <div className="settings-inline-actions" style={{ justifyContent: "flex-end" }}>
                    <button
                      type="button"
                      className="pill-btn"
                      disabled={backupBusy}
                      onClick={() => setBackupPreview(null)}
                    >
                      Cancel
                    </button>
                    <button
                      type="button"
                      className="pill-btn primary"
                      disabled={backupBusy}
                      onClick={async () => {
                        setBackupBusy(true);
                        try {
                          const res = await api.importBackupJson(backupPreview.raw, false);
                          setBackupPreview(null);
                          await onBackupRestored?.();
                          const msg = `Merged backup (+${res.playlists_applied} playlists, +${res.liked_applied} liked, +${res.play_history_applied} plays, ${res.skipped_duplicates} skipped; Wrapped ${res.wrapped_minutes_before} -> ${res.wrapped_minutes_after} min)`;
                          setBackupStatus(msg);
                          onNotify("Backup merged safely");
                        } catch (err) {
                          const msg = `Merge failed: ${String(err)}`;
                          setBackupStatus(msg);
                          onNotify(msg);
                        } finally {
                          setBackupBusy(false);
                        }
                      }}
                    >
                      Merge
                    </button>
                    <button
                      type="button"
                      className="pill-btn"
                      disabled={backupBusy}
                      onClick={() => {
                        const raw = backupPreview.raw;
                        setConfirmModal({
                          title: "Replace local library?",
                          body: "Replace your local playlists, folders, likes, followed artists, and listening history with this backup. A pre-restore snapshot is saved automatically, and logins plus downloaded audio files are kept.",
                          confirmLabel: "Replace",
                          onConfirm: async () => {
                            setBackupBusy(true);
                            try {
                              const res = await api.importBackupJson(raw, true);
                              setBackupPreview(null);
                              await onBackupRestored?.();
                              const msg = `Restored backup (${res.playlists_applied} playlists, ${res.liked_applied} liked, ${res.play_history_applied} plays; Wrapped ${res.wrapped_minutes_before} -> ${res.wrapped_minutes_after} min)`;
                              setBackupStatus(msg);
                              onNotify("Backup restored with pre-restore snapshot");
                            } catch (err) {
                              const msg = `Restore failed: ${String(err)}`;
                              setBackupStatus(msg);
                              onNotify(msg);
                            } finally {
                              setBackupBusy(false);
                            }
                          },
                        });
                      }}
                    >
                      Replace
                    </button>
                  </div>
                </div>
              )}

              {backupStatus && (
                <div className="settings-desc" style={{ opacity: 0.9 }}>
                  {backupStatus}
                </div>
              )}
            </div>
          </div>
        </section>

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
                <div className="settings-title">Sonora Desktop 0.5.0</div>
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
