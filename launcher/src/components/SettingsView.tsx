import React, { useState } from "react";
import { ExternalLink, RefreshCw } from "lucide-react";
import { api } from "../api";
import type { AppConfig, IntegrationsStatus, UpdateCheckResult } from "../types";
import { EqualizerPanel } from "./EqualizerPanel";

const ACCENTS = [
  0xffe53935,
  0xfff4511e,
  0xff43a047,
  0xff00897b,
  0xff1e88e5,
  0xff3949ab,
  0xff8e24aa,
  0xffd81b60,
];

function argbToHex(argb: number): string {
  return "#" + (argb & 0xffffff).toString(16).padStart(6, "0");
}

export const SettingsView: React.FC<{
  config: AppConfig;
  integrations: IntegrationsStatus | null;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onRefreshIntegrations: () => Promise<void>;
  onNotify: (msg: string) => void;
}> = ({ config, integrations, onUpdateConfig, onRefreshIntegrations, onNotify }) => {
  const [lbDraft, setLbDraft] = useState("");
  const [lfmKey, setLfmKey] = useState("");
  const [lfmSecret, setLfmSecret] = useState("");
  const [lfmToken, setLfmToken] = useState<string | null>(null);
  const [addonUrlDraft, setAddonUrlDraft] = useState(config.endpoints.lossless_addon_url ?? "");
  const [discordAppDraft, setDiscordAppDraft] = useState(config.discord_app_id ?? "");
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [busy, setBusy] = useState(false);

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Settings</h1>
      </div>

      {/* Connected Accounts */}
      <h2 className="section-heading">Connected services</h2>
      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-title">YouTube Music</div>
            <div className="settings-desc">
              {integrations?.ytm_signed_in
                ? "Signed in — private playlists and two-way listening history active"
                : "Sign in with Google to sync YouTube Music history and library"}
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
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

        <div className="settings-row">
          <div>
            <div className="settings-title">Spotify account</div>
            <div className="settings-desc">
              {integrations?.spotify_connected
                ? "Connected via Spotify web session (auto-sync enabled)"
                : "Connect Spotify to mirror all your playlists automatically"}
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
          <div style={{ flex: 1, marginRight: 16 }}>
            <div className="settings-title">ListenBrainz</div>
            <div className="settings-desc">
              {integrations?.listenbrainz_user
                ? `Scrobbling as ${integrations.listenbrainz_user}`
                : "Free open-source scrobbling. Paste your user token from listenbrainz.org/settings"}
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
                  Save
                </button>
              </>
            )}
          </div>
        </div>

        <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 10 }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <div>
              <div className="settings-title">Last.fm scrobbling</div>
              <div className="settings-desc">
                {integrations?.lastfm_user
                  ? `Signed in as ${integrations.lastfm_user}`
                  : integrations?.lastfm_has_keys
                  ? "API credentials available — authorize in your browser"
                  : "Optionally enter your Last.fm API key and secret to sign in"}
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
              ) : (
                <>
                  {!lfmToken ? (
                    <button
                      type="button"
                      className="pill-btn primary"
                      disabled={!integrations?.lastfm_has_keys}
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
                      Sign in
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
                  )}
                </>
              )}
            </div>
          </div>

          {!integrations?.lastfm_user && (
            <div style={{ display: "flex", gap: 8 }}>
              <input
                className="field-input"
                placeholder="Last.fm API key"
                value={lfmKey}
                onChange={(e) => setLfmKey(e.target.value)}
              />
              <input
                className="field-input"
                type="password"
                placeholder="Shared secret"
                value={lfmSecret}
                onChange={(e) => setLfmSecret(e.target.value)}
              />
              <button
                type="button"
                className="pill-btn"
                onClick={async () => {
                  await api.setLastfmKeys(lfmKey, lfmSecret);
                  await onRefreshIntegrations();
                  onNotify("Saved Last.fm API credentials");
                }}
              >
                Save keys
              </button>
            </div>
          )}
        </div>

        <div className="settings-row">
          <div style={{ flex: 1, marginRight: 16 }}>
            <div className="settings-title">Discord Rich Presence</div>
            <div className="settings-desc">
              Shows active song on Discord desktop client via native IPC
            </div>
          </div>
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <input
              className="field-input"
              style={{ width: 176 }}
              placeholder="Discord App ID (optional)"
              value={discordAppDraft}
              onChange={(e) => setDiscordAppDraft(e.target.value)}
            />
            <button
              type="button"
              className="pill-btn"
              onClick={() => {
                onUpdateConfig({ discord_app_id: discordAppDraft.trim() || null });
                onNotify("Saved Discord App ID");
              }}
            >
              Set ID
            </button>
            <button
              type="button"
              className={`pill-btn${config.discord_rpc_enabled ? " primary" : ""}`}
              onClick={() => onUpdateConfig({ discord_rpc_enabled: !config.discord_rpc_enabled })}
            >
              {config.discord_rpc_enabled ? "On" : "Off"}
            </button>
          </div>
        </div>
      </div>

      {/* Appearance & Desktop Chrome */}
      <h2 className="section-heading">Appearance and window</h2>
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
            <div className="settings-title">Pure black</div>
            <div className="settings-desc">OLED black background surfaces in dark mode</div>
          </div>
          <button
            type="button"
            className={`pill-btn${config.pure_black ? " primary" : ""}`}
            onClick={() => onUpdateConfig({ pure_black: !config.pure_black })}
          >
            {config.pure_black ? "On" : "Off"}
          </button>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Ambient artwork tint</div>
            <div className="settings-desc">Soft color wash from the currently playing cover</div>
          </div>
          <button
            type="button"
            className={`pill-btn${config.color_from_artwork ? " primary" : ""}`}
            onClick={() => onUpdateConfig({ color_from_artwork: !config.color_from_artwork })}
          >
            {config.color_from_artwork ? "On" : "Off"}
          </button>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Accent color</div>
            <div className="settings-desc">Selection, scrub bar, and active indicators</div>
          </div>
          <div className="swatch-row">
            {ACCENTS.map((argb) => (
              <button
                key={argb}
                type="button"
                className={`swatch${config.accent_argb === argb ? " active" : ""}`}
                style={{ background: argbToHex(argb) }}
                onClick={() => onUpdateConfig({ accent_argb: argb })}
              />
            ))}
          </div>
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
            <div className="settings-title">Glass material</div>
            <div className="settings-desc">Translucent chrome blur intensity</div>
          </div>
          <div className="seg-group">
            {(["Liquid", "Frosted", "Solid"] as const).map((g) => (
              <button
                key={g}
                type="button"
                className={`seg-btn${config.glass_style === g ? " active" : ""}`}
                onClick={() => onUpdateConfig({ glass_style: g })}
              >
                {g}
              </button>
            ))}
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">Reduce motion</div>
            <div className="settings-desc">Disable view transitions and animated surfaces</div>
          </div>
          <button
            type="button"
            className={`pill-btn${config.reduce_motion ? " primary" : ""}`}
            onClick={() => onUpdateConfig({ reduce_motion: !config.reduce_motion })}
          >
            {config.reduce_motion ? "On" : "Off"}
          </button>
        </div>
      </div>

      {/* Audio & Equalizer */}
      <h2 className="section-heading">Audio and playback</h2>
      <EqualizerPanel config={config} onUpdateConfig={onUpdateConfig} />

      <div className="settings-group" style={{ marginTop: 12 }}>
        <div className="settings-row">
          <div style={{ flex: 1, marginRight: 16 }}>
            <div className="settings-title">Lossless add-on URL</div>
            <div className="settings-desc">Your deployed Cloudflare Worker or compatible add-on host</div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <input
              className="field-input"
              style={{ width: 290 }}
              placeholder="https://sonora-lossless-addon.kuber-bassi.workers.dev"
              value={addonUrlDraft}
              onChange={(e) => setAddonUrlDraft(e.target.value)}
            />
            <button
              type="button"
              className="pill-btn primary"
              onClick={() => {
                onUpdateConfig({
                  endpoints: {
                    ...config.endpoints,
                    lossless_addon_url: addonUrlDraft.trim() || null,
                  },
                });
                onNotify("Saved lossless add-on endpoint");
              }}
            >
              Save
            </button>
          </div>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">SponsorBlock skip segments</div>
            <div className="settings-desc">Skip non-music intros, outros, and off-topic breaks</div>
          </div>
          <button
            type="button"
            className={`pill-btn${config.endpoints.sponsorblock_enabled ? " primary" : ""}`}
            onClick={() =>
              onUpdateConfig({
                endpoints: {
                  ...config.endpoints,
                  sponsorblock_enabled: !config.endpoints.sponsorblock_enabled,
                },
              })
            }
          >
            {config.endpoints.sponsorblock_enabled ? "On" : "Off"}
          </button>
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-title">AutoPlay similar radio</div>
            <div className="settings-desc">Keep playing related tracks when queue finishes</div>
          </div>
          <button
            type="button"
            className={`pill-btn${config.auto_play_radio ? " primary" : ""}`}
            onClick={() => onUpdateConfig({ auto_play_radio: !config.auto_play_radio })}
          >
            {config.auto_play_radio ? "On" : "Off"}
          </button>
        </div>
      </div>

      {/* Updates & About */}
      <h2 className="section-heading">Updates and version</h2>
      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-title">Sonora Desktop 0.0.1</div>
            <div className="settings-desc">
              {updateResult
                ? `Latest GitHub release: ${updateResult.tag_name}`
                : config.endpoints.update_check_url ?? "Updates disabled"}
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
