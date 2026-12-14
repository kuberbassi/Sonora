import React, { useEffect, useState } from "react";
import { ExternalLink, QrCode, RefreshCw } from "lucide-react";
import { api } from "../api";
import type {
  AccountProfile,
  AppConfig,
  AudioQuality,
  ChannelOption,
  IntegrationsStatus,
  UpdateCheckResult,
} from "../types";
import { EqualizerPanel } from "./EqualizerPanel";
import { GlideSelect } from "./GlideSelect";
import { PhoneQrCard } from "./PhoneQrCard";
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

  useEffect(() => {
    if (!integrations?.ytm_signed_in) {
      setChannels([]);
      return;
    }
    api.getYtmChannels().then(setChannels).catch(() => {});
  }, [integrations?.ytm_signed_in]);

  useEffect(() => {
    if (!navigator.mediaDevices?.enumerateDevices) return;
    const loadDevices = () => {
      navigator.mediaDevices
        .enumerateDevices()
        .then((list) => setOutputDevices(list.filter((d) => d.kind === "audiooutput")))
        .catch(() => {});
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
                      ? `Connected (${profile.handle}) - personalized home & history sync`
                      : "Signed in - private playlists and two-way listening history active"
                    : "Sign in with Google or scan the pairing QR from Sonora on your phone"}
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
              {integrations?.ytm_signed_in ? (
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
              ) : (
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={() => api.openYtmLogin()}
                >
                  Sign in with Google
                </button>
              )}
            </div>
          </div>

          {showQr && <PhoneQrCard />}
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
          <div className="seg-group">
            {(["System", "Light", "Dark"] as const).map((m) => (
              <button
                key={m}
                type="button"
                className={`seg-btn${config.theme_mode === m ? " active" : ""}`}
                onClick={() => onUpdateConfig({ theme_mode: m })}
              >
                {m}
              </button>
            ))}
          </div>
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
          <div className="seg-group">
            <button
              type="button"
              className={`seg-btn${config.window_controls === "MacOsTrafficLights" ? " active" : ""}`}
              onClick={() => onUpdateConfig({ window_controls: "MacOsTrafficLights" })}
            >
              macOS
            </button>
            <button
              type="button"
              className={`seg-btn${config.window_controls === "WindowsGlass" ? " active" : ""}`}
              onClick={() => onUpdateConfig({ window_controls: "WindowsGlass" })}
            >
              Windows Glass
            </button>
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Surface material</div>
            <div className="settings-desc">Specular Liquid Glass, native Windows Acrylic, or opaque Solid</div>
          </div>
          <div className="seg-group">
            {(
              [
                ["Liquid", "Glass"],
                ["Frosted", "Acrylic"],
                ["Solid", "Solid"],
              ] as const
            ).map(([g, label]) => (
              <button
                key={g}
                type="button"
                className={`seg-btn${config.glass_style === g ? " active" : ""}`}
                onClick={() => onUpdateConfig({ glass_style: g })}
              >
                {label}
              </button>
            ))}
          </div>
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
            <div className="seg-group">
              {(["US", "IN", "GB", "CA", "JP", "DE"] as const).map((code) => (
                <button
                  key={code}
                  type="button"
                  className={`seg-btn${(config.country_code || "US") === code ? " active" : ""}`}
                  onClick={() => onUpdateConfig({ country_code: code })}
                >
                  {code}
                </button>
              ))}
            </div>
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
          <div className="seg-group">
            {(["Auto", "High", "Lossless"] as AudioQuality[]).map((q) => (
              <button
                key={q}
                type="button"
                className={`seg-btn${config.audio_quality === q ? " active" : ""}`}
                onClick={() => onUpdateConfig({ audio_quality: q })}
              >
                {q === "Lossless" ? "Lossless FLAC" : q}
              </button>
            ))}
          </div>
        </div>

        {outputDevices.length > 0 && (
          <div className="settings-row">
            <div>
              <div className="settings-title">Audio output device</div>
              <div className="settings-desc">Route playback to an external USB DAC, headphones, or speakers</div>
            </div>
            <GlideSelect
              style={{ width: 260 }}
              menuWidth={260}
              align="right"
              value={config.output_device_id ?? ""}
              onChange={(val) => onUpdateConfig({ output_device_id: val || null })}
              options={[
                { value: "", label: "System default output" },
                ...outputDevices.map((dev, idx) => ({
                  value: dev.deviceId,
                  label: dev.label || `Audio Device ${idx + 1}`,
                })),
              ]}
            />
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
    </div>
  );
};
