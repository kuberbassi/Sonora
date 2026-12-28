import React, { useRef, useState } from "react";
import { api } from "../../api";
import type {
  AppConfig,
  BackupPreviewReport,
  ConnectCTrack,
  ConnectRemoteDevice,
  ConnectSessionView,
  IntegrationsStatus,
  SyncStatus,
} from "../../types";
import { ConnectDevicesCard } from "../ConnectDevicesCard";
import { SquishSwitch } from "../SquishSwitch";

export type SettingsConfirmModal = {
  title: string;
  body: string;
  confirmLabel: string;
  onConfirm: () => Promise<void> | void;
};

export const SyncBackupSection: React.FC<{
  config: AppConfig;
  integrations: IntegrationsStatus | null;
  connectView: ConnectSessionView | null;
  syncStatus: SyncStatus | null;
  activeConnectTargetId: string | null;
  currentQueue: ConnectCTrack[];
  currentIndex: number;
  positionMs: number;
  playing: boolean;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onRefreshIntegrations: () => Promise<void>;
  onRefreshConnect?: () => Promise<void>;
  onSelectLocalTarget?: (pullFromDevice?: ConnectRemoteDevice | null) => void;
  onSelectRemoteTarget?: (dev: ConnectRemoteDevice) => void;
  onPullFromDevice?: (dev: ConnectRemoteDevice) => void;
  onTransferredAway?: () => void;
  onBackupRestored?: () => Promise<void>;
  onConfirm: (modal: SettingsConfirmModal) => void;
  onNotify: (msg: string) => void;
}> = ({
  config,
  integrations,
  connectView,
  syncStatus,
  activeConnectTargetId,
  currentQueue,
  currentIndex,
  positionMs,
  playing,
  onUpdateConfig,
  onRefreshIntegrations,
  onRefreshConnect,
  onSelectLocalTarget,
  onSelectRemoteTarget,
  onPullFromDevice,
  onTransferredAway,
  onBackupRestored,
  onConfirm,
  onNotify,
}) => {
  const [backupBusy, setBackupBusy] = useState(false);
  const [backupStatus, setBackupStatus] = useState<string | null>(null);
  const [backupPreview, setBackupPreview] = useState<{
    raw: string;
    filename: string;
    report: BackupPreviewReport;
  } | null>(null);
  const backupFileInputRef = useRef<HTMLInputElement | null>(null);
  const [syncingFullHistory, setSyncingFullHistory] = useState(false);

  return (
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
                  onConfirm({
                    title: "Sync full listening history?",
                    body: "Include your older local listening history in this encrypted paired device group so all Wrapped years stay synced across devices.",
                    confirmLabel: "Sync full history",
                    onConfirm: async () => {
                      setSyncingFullHistory(true);
                      try {
                        const received = await api.syncFullHistory();
                        await onRefreshConnect?.();
                        onNotify(
                          received > 0
                            ? `Synced full history (${received} plays imported)`
                            : "Full listening history synced",
                        );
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
                    onConfirm({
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
  );
};
