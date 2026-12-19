import React, { useEffect, useState } from "react";
import { ExternalLink, MessageCircle, QrCode, RefreshCw } from "lucide-react";
import { api } from "../api";
import type {
  AccountProfile,
  AppConfig,
  AudioBackend,
  AudioQuality,
  ChannelOption,
  DeviceCapabilities,
  DeviceEndpointInfo,
  GlassStyle,
  IntegrationsStatus,
  ThemeMode,
  UpdateCheckResult,
  WindowControlStyle,
} from "../types";
import { EqualizerPanel } from "./EqualizerPanel";
import { GlideSelect } from "./GlideSelect";
import { PhoneQrCard } from "./PhoneQrCard";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";

export const SettingsView: React.FC<{
  config: AppConfig;
  integrations: IntegrationsStatus | null;
  profile: AccountProfile | null;
  hardwareSampleRateHz: number | null;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onRefreshIntegrations: () => Promise<void>;
  onNotify: (msg: string) => void;
}> = ({
  config,
  integrations,
  profile,
  hardwareSampleRateHz,
  onUpdateConfig,
  onRefreshIntegrations,
  onNotify,
}) => {
  const [showQr, setShowQr] = useState(false);
  const [lbDraft, setLbDraft] = useState("");
  const [lfmToken, setLfmToken] = useState<string | null>(null);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [channels, setChannels] = useState<ChannelOption[]>([]);
  const [outputDevices, setOutputDevices] = useState<MediaDeviceInfo[]>([]);
  const [wasapiDevices, setWasapiDevices] = useState<DeviceEndpointInfo[]>([]);
  const [probedCaps, setProbedCaps] = useState<DeviceCapabilities | null>(null);
  const [probingDevice, setProbingDevice] = useState(false);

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

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Settings</h1>
      </div>

      {/* Connected Accounts & Phone Pairing */}
      <h2 className="section-heading">Account and connected services</h2>
      <div className="settings-group">
        <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 12 }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 16 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
              {profile?.avatar_url && (
                <img className="account-avatar-lg" src={profile.avatar_url} alt="" />
              )}
              <div>
                <div className="settings-title">
                  {profile ? profile.name : "YouTube Music"}
                </div>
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
                <span>{showQr ? "Hide QR" : "Phone QR login"}</span>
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
          {integrations?.connect_history_linked && (
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
              <div>
                <div className="settings-title">Your devices</div>
                <div className="settings-desc">{integrations.connect_history_last_contact ? `Last relay contact ${new Date(integrations.connect_history_last_contact).toLocaleString()}` : "Waiting for first history sync"}</div>
              </div>
              <button type="button" className="pill-btn" onClick={async () => {
                await api.unlinkConnectHistory();
                await onRefreshIntegrations();
              }}>Unlink</button>
            </div>
          )}
          {channels.length > 1 && (
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12, paddingTop: 4 }}>
              <span className="settings-desc">Active YouTube Music channel</span>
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
                  onNotify(`Switched channel to ${chosen.name}`);
                }}
              />
            </div>
          )}
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Spotify account</div>
            <div className="settings-desc">
              {integrations?.spotify_connected
                ? "Connected via Spotify web session - playlists and personal mixes stay synced"
                : "Connect Spotify to mirror all your playlists and personalized mixes"}
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            {integrations?.spotify_connected ? (
              <>
                <button
                  type="button"
                  className="pill-btn primary"
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      const [, links] = await api.syncSpotifyAccount();
                      onNotify(`Synced ${links.length} Spotify playlists`);
                    } catch (e) {
                      onNotify(String(e));
                    } finally {
                      setBusy(false);
                    }
                  }}
                >
                  <RefreshCw size={13} />
                  <span>{busy ? "Syncing" : "Sync now"}</span>
                </button>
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
            <div className="settings-title">Sync likes with Spotify</div>
            <div className="settings-desc">Save or remove tracks in your Spotify Liked Songs when toggling likes here</div>
          </div>
          <SquishSwitch
            checked={config.spotify_save_likes ?? true}
            onChange={(next) => onUpdateConfig({ spotify_save_likes: next })}
            ariaLabel="Sync likes with Spotify"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Last.fm scrobbling</div>
            <div className="settings-desc">
              {integrations?.lastfm_user
                ? `Signed in as ${integrations.lastfm_user}`
                : integrations?.lastfm_has_keys
                ? "Ready for 1-click Last.fm sign-in or phone QR transfer"
                : "Sign in on your phone and pair via QR to transfer your Last.fm session"}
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
              !lfmToken ? (
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={async () => {
                    try {
                      const init = await api.startLastfmAuth();
                      setLfmToken(init.token);
                      window.open(init.auth_url, "_blank");
                      onNotify("Approve Sonora on Last.fm, then click Complete sign in");
                    } catch (e) {
                      onNotify(String(e));
                    }
                  }}
                >
                  Sign in with Last.fm
                </button>
              ) : (
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={async () => {
                    try {
                      const user = await api.finishLastfmAuth(lfmToken);
                      setLfmToken(null);
                      await onRefreshIntegrations();
                      onNotify(`Signed in to Last.fm as ${user}`);
                    } catch (e) {
                      onNotify(String(e));
                    }
                  }}
                >
                  Complete sign in
                </button>
              )
            ) : (
              <button
                type="button"
                className="pill-btn"
                onClick={() => setShowQr(true)}
              >
                Pair via phone QR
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
                : "Free open-source scrobbling via listenbrainz.org user token"}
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
                  style={{ width: 210 }}
                  type="password"
                  placeholder="ListenBrainz token"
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
                      onNotify(user ? `Connected ListenBrainz as ${user}` : "Cleared ListenBrainz");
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
              {integrations?.discord_app_id_configured
                ? "Broadcasts now-playing cover and timer to Discord desktop automatically"
                : "Rich Presence enabled (active automatically in release builds)"}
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
      </div>

      {/* Appearance & Desktop Window */}
      <h2 className="section-heading">Appearance and layout</h2>
      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-title">Theme</div>
            <div className="settings-desc">System, light, or dark appearance</div>
          </div>
          <RubberSegment<ThemeMode>
            size="sm"
            aria-label="Theme"
            value={config.theme_mode}
            onChange={(m) => onUpdateConfig({ theme_mode: m })}
            items={[
              { value: "System", label: "System" },
              { value: "Light", label: "Light" },
              { value: "Dark", label: "Dark" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">AMOLED Black</div>
            <div className="settings-desc">True pixel-off #000000 black surfaces in dark mode</div>
          </div>
          <SquishSwitch
            checked={config.pure_black}
            onChange={(next) => onUpdateConfig({ pure_black: next })}
            ariaLabel="AMOLED Black"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Ambient artwork tint</div>
            <div className="settings-desc">Soft color wash from the currently playing cover</div>
          </div>
          <SquishSwitch
            checked={config.color_from_artwork}
            onChange={(next) => onUpdateConfig({ color_from_artwork: next })}
            ariaLabel="Ambient artwork tint"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Window controls</div>
            <div className="settings-desc">Top-right macOS dots or Windows Glass buttons</div>
          </div>
          <RubberSegment<WindowControlStyle>
            size="sm"
            equalSlots={false}
            aria-label="Window controls"
            value={config.window_controls}
            onChange={(wc) => onUpdateConfig({ window_controls: wc })}
            items={[
              { value: "MacOsTrafficLights", label: "macOS" },
              { value: "WindowsGlass", label: "Windows Glass" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Surface material</div>
            <div className="settings-desc">Specular Liquid Glass, native Windows Acrylic, or opaque Solid</div>
          </div>
          <RubberSegment<GlassStyle>
            size="sm"
            aria-label="Surface material"
            value={config.glass_style}
            onChange={(g) => onUpdateConfig({ glass_style: g })}
            items={[
              { value: "Liquid", label: "Glass" },
              { value: "Frosted", label: "Acrylic" },
              { value: "Solid", label: "Solid" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Compact library rows</div>
            <div className="settings-desc">Spotify-style dense track lists to fit more songs on screen</div>
          </div>
          <SquishSwitch
            checked={config.compact_rows}
            onChange={(next) => onUpdateConfig({ compact_rows: next })}
            ariaLabel="Compact library rows"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Close window to system tray</div>
            <div className="settings-desc">Keep music playing in background tray when closing main window</div>
          </div>
          <SquishSwitch
            checked={config.close_to_tray}
            onChange={(next) => onUpdateConfig({ close_to_tray: next })}
            ariaLabel="Close window to system tray"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Reduce motion</div>
            <div className="settings-desc">Disable view transitions and animated surfaces</div>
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
            <div className="settings-title">Catalog region</div>
            <div className="settings-desc">Country code used for home shelves and discovery charts</div>
          </div>
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <RubberSegment
              size="sm"
              aria-label="Catalog region"
              value={config.country_code || "US"}
              onChange={(code) => onUpdateConfig({ country_code: code })}
              items={[
                { value: "US", label: "US" },
                { value: "IN", label: "IN" },
                { value: "GB", label: "GB" },
                { value: "CA", label: "CA" },
                { value: "JP", label: "JP" },
                { value: "DE", label: "DE" },
              ]}
            />
            <button
              type="button"
              className="pill-btn"
              onClick={() => onUpdateConfig({ onboarding_done: false })}
            >
              Setup wizard
            </button>
          </div>
        </div>
      </div>

      {/* Audio Quality, Equalizer & Playback */}
      <h2 className="section-heading">Audio quality and playback</h2>
      <div className="settings-group" style={{ marginBottom: 16 }}>
        <div className="settings-row">
          <div>
            <div className="settings-title">Streaming quality</div>
            <div className="settings-desc">
              Prefer OPUS web streams or Hi-Fi FLAC lossless when available
              {hardwareSampleRateHz ? ` · DAC output ${(hardwareSampleRateHz / 1000).toFixed(1)} kHz` : ""}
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
              { value: "Lossless", label: "Lossless FLAC" },
            ]}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Windows audio output engine</div>
            <div className="settings-desc">
              Use native Symphonia + WASAPI Exclusive/Shared or Chromium WebAudio
            </div>
          </div>
          <RubberSegment<AudioBackend>
            size="sm"
            equalSlots={false}
            aria-label="Windows audio output engine"
            value={config.audio_backend ?? "Auto"}
            onChange={(b) => onUpdateConfig({ audio_backend: b })}
            items={[
              { value: "Auto", label: "Auto WASAPI" },
              { value: "WasapiShared", label: "WASAPI Shared" },
              { value: "WasapiExclusive", label: "WASAPI Exclusive" },
              { value: "WebAudio", label: "WebAudio" },
            ]}
          />
        </div>

        {(wasapiDevices.length > 0 || outputDevices.length > 0) && (
          <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 10 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12 }}>
              <div>
                <div className="settings-title">Audio output device</div>
                <div className="settings-desc">Route playback to USB DAC, headphones, HDMI receiver, or speakers</div>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <GlideSelect
                  style={{ width: 260 }}
                  menuWidth={260}
                  align="right"
                  value={config.output_device_id ?? ""}
                  onChange={(val) => {
                    onUpdateConfig({ output_device_id: val || null });
                    setProbedCaps(null);
                  }}
                  options={[
                    { value: "", label: "System default output" },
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
                        onNotify(`Probe failed: ${String(e)}`);
                      } finally {
                        setProbingDevice(false);
                      }
                    }}
                  >
                    <RefreshCw size={13} className={probingDevice ? "spin" : ""} />
                    <span>{probingDevice ? "Probing" : "Probe hardware"}</span>
                  </button>
                )}
              </div>
            </div>
            {probedCaps && (
              <div
                style={{
                  padding: "10px 12px",
                  borderRadius: 10,
                  background: "rgba(255,255,255,0.04)",
                  border: "1px solid rgba(255,255,255,0.09)",
                  fontSize: 12,
                  lineHeight: 1.5,
                }}
              >
                <div>
                  <strong>{probedCaps.endpoint.name}</strong> · Mix {probedCaps.endpoint.mix_sample_rate_hz / 1000} kHz ·{" "}
                  {probedCaps.endpoint.mix_channel_layout} ·{" "}
                  {probedCaps.exclusive_supported ? "WASAPI Exclusive Supported" : "Shared Mixer Only"}
                </div>
                <div style={{ opacity: 0.78 }}>{probedCaps.endpoint.spatial.detail}</div>
                {probedCaps.supported_exclusive_formats.length > 0 && (
                  <div style={{ opacity: 0.78, marginTop: 4 }}>
                    Exclusive formats:{" "}
                    {Array.from(
                      new Set(
                        probedCaps.supported_exclusive_formats.map(
                          (f) => `${f.valid_bits}-bit/${(f.sample_rate_hz / 1000).toFixed(1).replace(".0", "")}k ${f.channel_layout}`
                        )
                      )
                    )
                      .slice(0, 8)
                      .join(", ")}
                  </div>
                )}
              </div>
            )}
          </div>
        )}

        <div className="settings-row">
          <div>
            <div className="settings-title">SponsorBlock skip segments</div>
            <div className="settings-desc">Skip non-music intros, outros, and off-topic breaks</div>
          </div>
          <SquishSwitch
            checked={config.endpoints.sponsorblock_enabled}
            onChange={(next) =>
              onUpdateConfig({
                endpoints: {
                  ...config.endpoints,
                  sponsorblock_enabled: next,
                },
              })
            }
            ariaLabel="SponsorBlock skip segments"
            width={44}
            height={24}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">AutoPlay similar radio</div>
            <div className="settings-desc">Keep playing related tracks when queue finishes</div>
          </div>
          <SquishSwitch
            checked={config.auto_play_radio}
            onChange={(next) => onUpdateConfig({ auto_play_radio: next })}
            ariaLabel="AutoPlay similar radio"
            width={44}
            height={24}
          />
        </div>
      </div>

      <EqualizerPanel config={config} onUpdateConfig={onUpdateConfig} />

      {/* Updates & About */}
      <h2 className="section-heading" style={{ marginTop: 24 }}>Updates and version</h2>
      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-title">Sonora Desktop 0.0.1</div>
            <div className="settings-desc">
              {updateResult
                ? `Latest GitHub release: ${updateResult.tag_name}`
                : "Checks official kuberbassi/Sonora GitHub releases"}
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
                  if (!res) onNotify("No published releases found yet");
                } catch (e) {
                  onNotify(String(e));
                }
              }}
            >
              Check updates
            </button>
          </div>
        </div>
      </div>

      {/* About & Community */}
      <h2 className="section-heading" style={{ marginTop: 24 }}>About and community</h2>
      <div className="settings-group">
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
          <a
            className="pill-btn"
            href="https://github.com/kuberbassi"
            target="_blank"
            rel="noreferrer"
          >
            <ExternalLink size={13} />
            <span>GitHub</span>
          </a>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Discord community</div>
            <div className="settings-desc">Join the Sonora Discord server for updates, support, and feedback</div>
          </div>
          <a
            className="pill-btn primary"
            style={{ background: "#5865F2", color: "#fff", borderColor: "rgba(88,101,242,0.5)" }}
            href="https://discord.gg/nt9EJJUxXy"
            target="_blank"
            rel="noreferrer"
          >
            <MessageCircle size={13} />
            <span>Join Discord</span>
          </a>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Open source</div>
            <div className="settings-desc">github.com/kuberbassi/Sonora · GNU GPL v3</div>
          </div>
          <a
            className="pill-btn"
            href="https://github.com/kuberbassi/Sonora"
            target="_blank"
            rel="noreferrer"
          >
            <ExternalLink size={13} />
            <span>Source code</span>
          </a>
        </div>
      </div>
    </div>
  );
};
