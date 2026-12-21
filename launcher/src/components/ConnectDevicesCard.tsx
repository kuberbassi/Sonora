import React, { useEffect, useState } from "react";
import { Check, Laptop, RefreshCw, Smartphone } from "lucide-react";
import { api } from "../api";
import type { ConnectCTrack, ConnectRemoteDevice, ConnectSessionView, SyncStatus } from "../types";
import { CoverArt } from "./CoverArt";
import { WaveformBars } from "./TransportGlyphs";

export const ConnectDevicesCard: React.FC<{
  connectView: ConnectSessionView | null;
  syncStatus: SyncStatus | null;
  currentQueue: ConnectCTrack[];
  currentIndex: number;
  positionMs: number;
  playing: boolean;
  activeTargetId?: string | null;
  compactPopover?: boolean;
  onSelectLocalTarget?: (pullFromDevice?: ConnectRemoteDevice | null) => void;
  onSelectRemoteTarget?: (dev: ConnectRemoteDevice) => void;
  onPullFromDevice?: (dev: ConnectRemoteDevice) => void;
  onTransferredAway?: () => void;
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}> = ({
  connectView,
  syncStatus,
  currentQueue,
  currentIndex,
  positionMs,
  playing,
  activeTargetId = null,
  compactPopover = false,
  onSelectLocalTarget,
  onSelectRemoteTarget,
  onPullFromDevice,
  onTransferredAway,
  onRefresh,
  onNotify,
}) => {
  const [syncing, setSyncing] = useState(false);
  const [refreshing, setRefreshing] = useState(false);

  useEffect(() => {
    onRefresh().catch(() => {});
  }, []);

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      await onRefresh();
    } finally {
      window.setTimeout(() => setRefreshing(false), 320);
    }
  };

  const handleSyncNow = async () => {
    setSyncing(true);
    try {
      await api.triggerDeviceSync();
      onNotify("Library and playlists synced across devices");
      await onRefresh();
    } catch (e) {
      onNotify(`Sync failed: ${String(e)}`);
    } finally {
      setSyncing(false);
    }
  };

  const formatLastSync = (ms: number) => {
    if (!ms) return "Ready to sync automatically";
    return `Updated ${new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
  };

  const localTrack =
    currentIndex >= 0 && currentIndex < currentQueue.length ? currentQueue[currentIndex] : null;
  const activeRemoteDevice =
    connectView?.devices.find((d) => d.id === activeTargetId) ??
    connectView?.devices.find((d) => Boolean((d.state as { playing?: boolean } | null)?.playing)) ??
    null;

  const localSelected = !activeTargetId;

  const handleChooseLocal = () => {
    if (localSelected) return;
    if (onSelectLocalTarget) {
      onSelectLocalTarget(activeRemoteDevice);
      return;
    }
    if (activeRemoteDevice && onPullFromDevice) {
      onPullFromDevice(activeRemoteDevice);
    }
  };

  const handleChooseRemote = (dev: ConnectRemoteDevice) => {
    if (activeTargetId === dev.id) return;
    const st = (dev.state ?? {}) as {
      playing?: boolean;
      track?: { id?: string; title?: string } | null;
    };
    const devHasOwnMusic = Boolean(st.playing && st.track?.id);
    if (onSelectRemoteTarget) {
      onSelectRemoteTarget(dev);
      return;
    }
    if (!devHasOwnMusic && currentQueue.length > 0) {
      api
        .connectTransferTo(
          dev.id,
          currentQueue,
          Math.max(0, currentIndex),
          Math.max(0, Math.round(positionMs)),
          playing
        )
        .then(() => {
          onTransferredAway?.();
          onNotify(`Listening on ${dev.name}`);
        })
        .catch((e) => onNotify(String(e)));
    }
  };

  return (
    <div className={compactPopover ? "connect-menu-shell" : "settings-group"}>
      {!compactPopover && (
        <div className="settings-row" style={{ justifyContent: "space-between", gap: 16, flexWrap: "wrap" }}>
          <div>
            <div className="settings-title">Cross-device library sync</div>
            <div className="settings-desc">
              {syncStatus?.linked
                ? `Playlists, folders, and listening history stay in sync · ${formatLastSync(syncStatus.last_sync_ms)}`
                : "Pair Sonora on your phone with QR to sync library and control playback seamlessly."}
            </div>
          </div>
          <button
            type="button"
            className="pill-btn"
            disabled={!syncStatus?.linked || syncing}
            onClick={handleSyncNow}
          >
            <RefreshCw size={14} className={syncing ? "spin" : ""} />
            <span>{syncing ? "Syncing" : "Sync library"}</span>
          </button>
        </div>
      )}

      <div className={compactPopover ? "connect-menu-inner" : "settings-row connect-settings-block"}>
        <div className="connect-menu-head">
          <div className="connect-menu-head-left">
            <span className="connect-menu-title">Connect to a device</span>
          </div>
          {connectView && (
            <button
              type="button"
              className="connect-refresh-btn"
              title="Refresh devices"
              aria-label="Refresh devices"
              onClick={handleRefresh}
            >
              <RefreshCw size={13} className={refreshing ? "spin" : ""} />
            </button>
          )}
        </div>

        {/* Current / Local Computer Option */}
        {connectView && (
          <button
            type="button"
            className={`connect-picker-row${localSelected ? " is-selected" : ""}`}
            onClick={handleChooseLocal}
          >
            {localTrack?.thumb && localSelected ? (
              <CoverArt
                src={localTrack.thumb}
                title={localTrack.title}
                className="connect-device-thumb"
                sizePx={140}
              />
            ) : (
              <div className="connect-device-icon-tile">
                <Laptop size={17} />
              </div>
            )}
            <div className="connect-device-meta">
              <div className="connect-device-name-row">
                <span className="connect-device-name">This computer</span>
              </div>
              <div className="connect-device-track">
                {localSelected
                  ? playing && localTrack
                    ? `${localTrack.title}${localTrack.artist ? ` · ${localTrack.artist}` : ""}`
                    : "Listening on this computer"
                  : "Switch audio back here"}
              </div>
            </div>
            <div className="connect-picker-right">
              {localSelected && playing ? (
                <WaveformBars playing size="sm" />
              ) : localSelected ? (
                <span className="connect-check-pill">
                  <Check size={13} />
                </span>
              ) : null}
            </div>
          </button>
        )}

        {!connectView && (
          <div className="connect-empty-note">
            Scan the QR code in Settings from Sonora on your phone to switch playback between devices.
          </div>
        )}

        {connectView && connectView.devices.length === 0 && (
          <div className="connect-empty-note">
            Open Sonora on your paired phone to switch or control playback remotely.
          </div>
        )}

        {/* Paired Phone / Other Devices: clean Spotify-style single-click target selector */}
        {connectView?.devices.map((dev) => {
          const isSelected = activeTargetId === dev.id;
          const st = (dev.state ?? {}) as {
            playing?: boolean;
            track?: { title?: string; artist?: string; thumb?: string | null } | null;
          };
          const devPlaying = Boolean(st.playing);
          const subtitle = st.track?.title
            ? `${st.track.title}${st.track.artist ? ` · ${st.track.artist}` : ""}`
            : isSelected
              ? "Controlling from this computer"
              : "Available";

          return (
            <button
              key={dev.id}
              type="button"
              className={`connect-picker-row${isSelected ? " is-selected" : ""}`}
              onClick={() => handleChooseRemote(dev)}
            >
              {st.track?.thumb ? (
                <CoverArt
                  src={st.track.thumb}
                  title={st.track.title || dev.name}
                  className="connect-device-thumb"
                  sizePx={140}
                />
              ) : (
                <div className="connect-device-icon-tile">
                  {dev.form === "phone" ? <Smartphone size={17} /> : <Laptop size={17} />}
                </div>
              )}
              <div className="connect-device-meta">
                <div className="connect-device-name-row">
                  <span className="connect-device-name">{dev.name}</span>
                </div>
                <div className="connect-device-track">{subtitle}</div>
              </div>
              <div className="connect-picker-right">
                {(isSelected || devPlaying) && devPlaying ? (
                  <WaveformBars playing size="sm" />
                ) : isSelected ? (
                  <span className="connect-check-pill">
                    <Check size={13} />
                  </span>
                ) : null}
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
};
