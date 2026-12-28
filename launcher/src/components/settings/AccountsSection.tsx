import React, { useEffect, useState } from "react";
import { QrCode, RefreshCw, Server } from "lucide-react";
import { api } from "../../api";
import type {
  AccountProfile,
  AppConfig,
  ChannelOption,
  IntegrationsStatus,
} from "../../types";
import { GlideSelect } from "../GlideSelect";
import { PhoneQrCard } from "../PhoneQrCard";
import { SquishSwitch } from "../SquishSwitch";

export const AccountsSection: React.FC<{
  config: AppConfig;
  integrations: IntegrationsStatus | null;
  profile: AccountProfile | null;
  spotifySyncTarget: string | null;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onRefreshIntegrations: () => Promise<void>;
  onSyncSpotify: () => Promise<void>;
  onNotify: (msg: string) => void;
  onOpenSubsonic?: () => void;
}> = ({
  config,
  integrations,
  profile,
  spotifySyncTarget,
  onUpdateConfig,
  onRefreshIntegrations,
  onSyncSpotify,
  onNotify,
  onOpenSubsonic,
}) => {
  const [showQr, setShowQr] = useState(false);
  const [lbDraft, setLbDraft] = useState("");
  const [lfmPending, setLfmPending] = useState<{ token: string; authUrl: string } | null>(null);
  const [lfmChecking, setLfmChecking] = useState(false);
  const [channels, setChannels] = useState<ChannelOption[]>([]);

  useEffect(() => {
    if (!integrations?.ytm_signed_in) {
      setChannels([]);
      return;
    }
    api.getYtmChannels().then(setChannels).catch(() => {});
  }, [integrations?.ytm_signed_in]);

  // Auto-poll Last.fm authorization while waiting for browser approval.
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

  return (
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
                <button
                  type="button"
                  className="pill-btn"
                  disabled={spotifySyncTarget !== null}
                  onClick={() => api.openSpotifyLogin().catch((e) => onNotify(String(e)))}
                >
                  Reconnect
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
                        if (
                          msg.toLowerCase().includes("waiting for last.fm") ||
                          msg.toLowerCase().includes("not been authorized")
                        ) {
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
  );
};
