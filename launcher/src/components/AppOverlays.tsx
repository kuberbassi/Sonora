import React from "react";
import { AnimatePresence, motion } from "motion/react";
import { Check, Pencil, Plus, QrCode, X } from "lucide-react";
import { api } from "../api";
import { ConnectDevicesCard } from "./ConnectDevicesCard";
import {
  CollectionContextMenu,
  ContextMenu,
  type CollectionContextState,
  type TrackContextState,
} from "./ContextMenu";
import { CoverArt } from "./CoverArt";
import { EqualizerPanel } from "./EqualizerPanel";
import { GlideSelect } from "./GlideSelect";
import { OnboardingView } from "./OnboardingView";
import { PhoneQrCard } from "./PhoneQrCard";
import { EditorialMixArtwork } from "./ShelfCard";
import { SignalPathModal } from "./SignalPathModal";
import { SwipeToast, type SwipeToastVariant } from "./SwipeToast";
import type {
  AccountProfile,
  AppConfig,
  ConnectCTrack,
  ConnectRemoteDevice,
  ConnectSessionView,
  IntegrationsStatus,
  PlaylistFolder,
  PlaylistSummary,
  StreamPlaybackInfo,
  SyncStatus,
  Track,
} from "../types";
import type { ActivePlaylistState } from "./views/playlist";

export type ArtworkLightboxState = {
  url: string;
  title: string;
  subtitle?: string;
  mix?: { covers: string[]; paletteIndex: number };
};

export type AppToastState = {
  key: number;
  message: string;
  variant?: SwipeToastVariant;
  undoLabel?: string;
  onUndo?: () => void;
};

export type AppOverlaysProps = {
  reducedMotion: boolean;
  config: AppConfig | null;
  profile: AccountProfile | null;
  integrations: IntegrationsStatus | null;
  accountOpen: boolean;
  accountQrOpen: boolean;
  eqPopoverOpen: boolean;
  signalPathOpen: boolean;
  nativeAudioActive: boolean;
  webaudioRateHz: number | null;
  streamInfo: StreamPlaybackInfo | null;
  volume: number;
  durationSec: number;
  connectPopoverOpen: boolean;
  connectView: ConnectSessionView | null;
  syncStatus: SyncStatus | null;
  activeRemoteTargetId: string | null;
  queue: Track[];
  queueIndex: number;
  currentSec: number;
  playing: boolean;
  artworkLightbox: ArtworkLightboxState | null;
  sleepPopoverOpen: boolean;
  sleepEndAt: number | null;
  playlistPickerTrack: Track | null;
  newPlaylistDraft: string;
  showCreateInPicker: boolean;
  playlistFilterDraft: string;
  pickerExistingIds: Set<string>;
  playlists: PlaylistSummary[];
  playlistFolders: PlaylistFolder[];
  activePlaylist: ActivePlaylistState | null;
  playlistEditOpen: boolean;
  playlistEditSaving: boolean;
  playlistImageLoading: boolean;
  playlistRenameDraft: string | null;
  playlistDescDraft: string;
  playlistCoverDraft: string;
  playlistFolderDraft: string;
  playlistUploadRef: React.RefObject<HTMLInputElement | null>;
  collectionMenu: CollectionContextState | null;
  ctxMenu: TrackContextState | null;
  toast: AppToastState | null;
  onCloseAccount: () => void;
  onToggleAccountQr: () => void;
  onSignOutYtm: () => Promise<void>;
  onOpenSettings: () => void;
  onCloseEq: () => void;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onOpenSignalPath: () => void;
  onCloseSignalPath: () => void;
  onCloseConnect: () => void;
  onSelectLocalTarget: () => void;
  onSelectRemoteTarget: (dev: ConnectRemoteDevice) => void;
  onPullFromDevice: (dev: ConnectRemoteDevice) => void;
  onTransferredAway: () => void;
  onRefreshConnect: () => Promise<void>;
  onCloseArtworkLightbox: () => void;
  onCloseSleep: () => void;
  onSetSleepTimer: (mode: "minutes" | "off", minutes?: number) => void;
  onClosePlaylistPicker: () => void;
  onSetNewPlaylistDraft: (v: string) => void;
  onSetShowCreateInPicker: (v: boolean) => void;
  onSetPlaylistFilterDraft: (v: string) => void;
  onSetPlaylists: (pls: PlaylistSummary[]) => void;
  onSetPlaylistFolders: (folders: PlaylistFolder[]) => void;
  onSetActivePlaylist: React.Dispatch<React.SetStateAction<ActivePlaylistState | null>>;
  onAddTrackWithUndoToast: (playlistId: string, name: string, track: Track) => Promise<void>;
  onSetPlaylistEditOpen: (open: boolean) => void;
  onSetPlaylistEditSaving: (saving: boolean) => void;
  onSetPlaylistImageLoading: (loading: boolean) => void;
  onSetPlaylistRenameDraft: (v: string | null) => void;
  onSetPlaylistDescDraft: (v: string) => void;
  onSetPlaylistCoverDraft: (v: string) => void;
  onSetPlaylistFolderDraft: (v: string) => void;
  onCloseCollectionMenu: () => void;
  onCloseCtxMenu: () => void;
  onPlayNow: (t: Track) => void;
  onPlayNext: (t: Track) => void;
  onAddQueue: (t: Track) => void;
  onStartRadio: (t: Track) => void;
  onOpenArtist: (name: string, browseId?: string | null) => void;
  onOpenAlbum: (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    initialThumb?: string | null,
    artist?: string | null
  ) => Promise<void> | void;
  onToggleLike: (t: Track) => void;
  onDownload: (t: Track) => void;
  onOpenPlaylistPickerForTrack: (t: Track) => void;
  onNotify: (msg: string) => void;
  onClearToast: () => void;
};

export const AppOverlays: React.FC<AppOverlaysProps> = ({
  reducedMotion,
  config,
  profile,
  integrations,
  accountOpen,
  accountQrOpen,
  eqPopoverOpen,
  signalPathOpen,
  nativeAudioActive,
  webaudioRateHz,
  streamInfo,
  volume,
  durationSec,
  connectPopoverOpen,
  connectView,
  syncStatus,
  activeRemoteTargetId,
  queue,
  queueIndex,
  currentSec,
  playing,
  artworkLightbox,
  sleepPopoverOpen,
  sleepEndAt,
  playlistPickerTrack,
  newPlaylistDraft,
  showCreateInPicker,
  playlistFilterDraft,
  pickerExistingIds,
  playlists,
  playlistFolders,
  activePlaylist,
  playlistEditOpen,
  playlistEditSaving,
  playlistImageLoading,
  playlistRenameDraft,
  playlistDescDraft,
  playlistCoverDraft,
  playlistFolderDraft,
  playlistUploadRef,
  collectionMenu,
  ctxMenu,
  toast,
  onCloseAccount,
  onToggleAccountQr,
  onSignOutYtm,
  onOpenSettings,
  onCloseEq,
  onUpdateConfig,
  onOpenSignalPath,
  onCloseSignalPath,
  onCloseConnect,
  onSelectLocalTarget,
  onSelectRemoteTarget,
  onPullFromDevice,
  onTransferredAway,
  onRefreshConnect,
  onCloseArtworkLightbox,
  onCloseSleep,
  onSetSleepTimer,
  onClosePlaylistPicker,
  onSetNewPlaylistDraft,
  onSetShowCreateInPicker,
  onSetPlaylistFilterDraft,
  onSetPlaylists,
  onSetPlaylistFolders,
  onSetActivePlaylist,
  onAddTrackWithUndoToast,
  onSetPlaylistEditOpen,
  onSetPlaylistEditSaving,
  onSetPlaylistImageLoading,
  onSetPlaylistRenameDraft,
  onSetPlaylistDescDraft,
  onSetPlaylistCoverDraft,
  onSetPlaylistFolderDraft,
  onCloseCollectionMenu,
  onCloseCtxMenu,
  onPlayNow,
  onPlayNext,
  onAddQueue,
  onStartRadio,
  onOpenArtist,
  onOpenAlbum,
  onToggleLike,
  onDownload,
  onOpenPlaylistPickerForTrack,
  onNotify,
  onClearToast,
}) => {
  const connectQueue: ConnectCTrack[] = queue.map((t) => ({
    id: t.id,
    title: t.title,
    artist: t.artist,
    thumb: t.thumbnail_url ?? null,
    length: t.duration_text ?? null,
    album: t.album_name ?? null,
  }));

  return (
    <>
      <AnimatePresence initial={false}>
        {accountOpen && (
          <React.Fragment key="account-popover">
            <div className="popover-backdrop" onClick={onCloseAccount} />
            <motion.div
              className="floating-popover left-popover account-popover"
              initial={reducedMotion ? false : { opacity: 0, y: -6, scale: 0.98 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={reducedMotion ? { opacity: 0 } : { opacity: 0, y: -5, scale: 0.98 }}
              transition={{ duration: reducedMotion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
            >
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 10,
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                  {profile?.avatar_url && (
                    <img className="account-avatar-lg" src={profile.avatar_url} alt="" />
                  )}
                  <div>
                    <div className="settings-title">
                      {profile
                        ? profile.name
                        : integrations?.ytm_signed_in
                          ? "YouTube Music connected"
                          : "Sign in to Sonora"}
                    </div>
                    {profile?.handle && <div className="settings-desc">{profile.handle}</div>}
                  </div>
                </div>
                <button type="button" className="icon-btn" onClick={onCloseAccount}>
                  <X size={15} />
                </button>
              </div>

              <p className="settings-desc" style={{ marginTop: 8 }}>
                Scan a pairing QR code from Sonora on your phone.
              </p>

              <div className="account-popover-actions">
                {integrations?.ytm_signed_in && (
                  <button
                    type="button"
                    className="pill-btn"
                    onClick={() => void onSignOutYtm()}
                  >
                    Sign out
                  </button>
                )}

                <button
                  type="button"
                  className={`pill-btn${accountQrOpen ? " primary" : ""}`}
                  onClick={onToggleAccountQr}
                >
                  <QrCode size={14} />
                  <span>{accountQrOpen ? "Hide QR" : "Phone QR"}</span>
                </button>

                <button type="button" className="pill-btn" onClick={onOpenSettings}>
                  All services
                </button>
              </div>

              {accountQrOpen && (
                <div style={{ marginTop: 12 }}>
                  <PhoneQrCard />
                </div>
              )}
            </motion.div>
          </React.Fragment>
        )}
      </AnimatePresence>

      {eqPopoverOpen && config && (
        <>
          <div className="popover-backdrop" onClick={onCloseEq} />
          <div className="floating-popover eq-popover">
            <EqualizerPanel
              config={config}
              onUpdateConfig={onUpdateConfig}
              onOpenSignalPath={() => {
                onCloseEq();
                onOpenSignalPath();
              }}
            />
          </div>
        </>
      )}

      <SignalPathModal
        open={signalPathOpen}
        onClose={onCloseSignalPath}
        nativeActive={nativeAudioActive}
        webaudioRateHz={webaudioRateHz}
        streamInfo={streamInfo}
        softwareVolume01={volume / 100}
        durationSec={durationSec}
      />

      {connectPopoverOpen && (
        <>
          <div className="popover-backdrop" onClick={onCloseConnect} />
          <div className="floating-popover connect-dock-popover">
            <ConnectDevicesCard
              compactPopover
              connectView={connectView}
              syncStatus={syncStatus}
              activeTargetId={activeRemoteTargetId}
              currentQueue={connectQueue}
              currentIndex={queueIndex}
              positionMs={Math.round(currentSec * 1000)}
              playing={playing}
              onSelectLocalTarget={onSelectLocalTarget}
              onSelectRemoteTarget={onSelectRemoteTarget}
              onPullFromDevice={onPullFromDevice}
              onTransferredAway={onTransferredAway}
              onRefresh={onRefreshConnect}
              onNotify={onNotify}
            />
          </div>
        </>
      )}

      {artworkLightbox && (
        <div
          className="artwork-lightbox-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={artworkLightbox.title}
          onClick={onCloseArtworkLightbox}
        >
          <div className="artwork-lightbox-stage" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              className="artwork-lightbox-close"
              aria-label="Close artwork"
              onClick={onCloseArtworkLightbox}
            >
              <X size={18} />
            </button>
            {artworkLightbox.mix ? (
              <EditorialMixArtwork
                title={artworkLightbox.title}
                coverUrl={artworkLightbox.url}
                collageUrls={artworkLightbox.mix.covers}
                paletteIndex={artworkLightbox.mix.paletteIndex}
                className="mix-lightbox-art"
              />
            ) : (
              <img
                src={artworkLightbox.url}
                alt={artworkLightbox.title}
                className="artwork-lightbox-img"
              />
            )}
            <div className="artwork-lightbox-caption">
              <div className="artwork-lightbox-title">{artworkLightbox.title}</div>
              {artworkLightbox.subtitle && (
                <div className="artwork-lightbox-sub">{artworkLightbox.subtitle}</div>
              )}
            </div>
          </div>
        </div>
      )}

      {sleepPopoverOpen && (
        <>
          <div className="popover-backdrop" onClick={onCloseSleep} />
          <div className="floating-popover sleep-popover">
            <div className="settings-title" style={{ marginBottom: 10 }}>
              Sleep timer
            </div>
            <div className="chip-row" style={{ marginBottom: 0 }}>
              {[15, 30, 45, 60].map((m) => (
                <button
                  key={m}
                  type="button"
                  className="chip"
                  onClick={() => onSetSleepTimer("minutes", m)}
                >
                  {m} min
                </button>
              ))}
              {sleepEndAt && (
                <button type="button" className="chip active" onClick={() => onSetSleepTimer("off")}>
                  Off
                </button>
              )}
            </div>
          </div>
        </>
      )}

      {playlistPickerTrack && (
        <>
          <div className="popover-backdrop" onClick={onClosePlaylistPicker} />
          <div className="floating-popover center-modal playlist-picker-modal">
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                marginBottom: 10,
              }}
            >
              <span className="settings-title">Add to playlist</span>
              <button type="button" className="icon-btn" onClick={onClosePlaylistPicker}>
                <X size={15} />
              </button>
            </div>
            <p className="settings-desc" style={{ marginBottom: 12 }}>
              {playlistPickerTrack.title} · {playlistPickerTrack.artist}
            </p>
            {showCreateInPicker ? (
              <form
                className="inline-form"
                style={{ marginBottom: 10 }}
                onSubmit={async (e) => {
                  e.preventDefault();
                  const name = newPlaylistDraft.trim();
                  if (!name) return;
                  const pls = await api.createPlaylist(name);
                  const created = pls.find((p) => p.name === name) ?? pls[pls.length - 1];
                  if (created) {
                    const updated = await api.addTrackToPlaylist(created.id, playlistPickerTrack);
                    onSetPlaylists(updated);
                    onNotify(`Created "${name}" & added song`);
                  } else {
                    onSetPlaylists(pls);
                  }
                  onSetNewPlaylistDraft("");
                  onSetShowCreateInPicker(false);
                  onClosePlaylistPicker();
                }}
              >
                <input
                  className="field-input"
                  placeholder="New playlist name"
                  value={newPlaylistDraft}
                  onChange={(e) => onSetNewPlaylistDraft(e.target.value)}
                  autoFocus
                />
                <button type="submit" className="pill-btn primary">
                  <Plus size={14} />
                  <span>Create</span>
                </button>
              </form>
            ) : (
              <button
                type="button"
                className="nav-row playlist-picker-new-btn"
                style={{ marginBottom: 10, height: 40 }}
                onClick={() => onSetShowCreateInPicker(true)}
              >
                <Plus size={15} />
                <span style={{ flex: 1, textAlign: "left" }}>Create new playlist</span>
              </button>
            )}
            <input
              className="field-input"
              style={{ marginBottom: 10, width: "100%" }}
              placeholder="Find a playlist..."
              value={playlistFilterDraft}
              onChange={(e) => onSetPlaylistFilterDraft(e.target.value)}
            />
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 6,
                maxHeight: 260,
                overflowY: "auto",
              }}
            >
              {playlists.length === 0 ? (
                <div className="settings-desc" style={{ padding: "8px 4px" }}>
                  No playlists yet. Create one above to add this track.
                </div>
              ) : (
                playlists
                  .filter(
                    (p) =>
                      !playlistFilterDraft.trim() ||
                      p.name.toLowerCase().includes(playlistFilterDraft.trim().toLowerCase())
                  )
                  .map((p) => {
                    const alreadyAdded = pickerExistingIds.has(p.id);
                    return (
                      <button
                        key={p.id}
                        type="button"
                        disabled={alreadyAdded}
                        aria-disabled={alreadyAdded}
                        className={`nav-row playlist-picker-item${alreadyAdded ? " is-added" : ""}`}
                        style={{ height: 46 }}
                        onClick={async () => {
                          if (alreadyAdded) return;
                          await onAddTrackWithUndoToast(p.id, p.name, playlistPickerTrack);
                          onClosePlaylistPicker();
                          onSetPlaylistFilterDraft("");
                        }}
                      >
                        <CoverArt
                          src={p.cover_url}
                          collageUrls={p.collage_urls}
                          title={p.name}
                          className="queue-art"
                          sizePx={120}
                        />
                        <span
                          style={{
                            flex: 1,
                            textAlign: "left",
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                          }}
                        >
                          {p.name}
                        </span>
                        <span className="playlist-picker-meta">
                          {alreadyAdded ? (
                            <>
                              <Check size={13} />
                              <span>Added</span>
                            </>
                          ) : (
                            p.track_count
                          )}
                        </span>
                      </button>
                    );
                  })
              )}
            </div>
          </div>
        </>
      )}

      {playlistEditOpen && activePlaylist && (
        <div
          className="artwork-lightbox-backdrop"
          onClick={() => {
            if (!playlistEditSaving && !playlistImageLoading) onSetPlaylistEditOpen(false);
          }}
        >
          <form
            className="playlist-edit-modal"
            role="dialog"
            aria-modal="true"
            aria-label="Edit playlist"
            onClick={(e) => e.stopPropagation()}
            onSubmit={async (e) => {
              e.preventDefault();
              if (playlistEditSaving || playlistImageLoading) return;
              if (!playlistRenameDraft?.trim()) {
                onNotify("Enter a playlist name");
                return;
              }
              const cover = playlistCoverDraft.trim();
              if (cover && !cover.startsWith("data:image/")) {
                try {
                  const url = new URL(cover);
                  if (url.protocol !== "https:" && url.protocol !== "http:") {
                    throw new Error("Invalid image URL");
                  }
                } catch {
                  onNotify("Enter a valid HTTP or HTTPS image URL");
                  return;
                }
              }
              const id = activePlaylist.summary.id;
              onSetPlaylistEditSaving(true);
              try {
                let updated = await api.updatePlaylistDetails({
                  playlistId: id,
                  name: playlistRenameDraft?.trim(),
                  description: playlistDescDraft,
                  coverUrl: cover,
                });
                if ((activePlaylist.summary.folder_id ?? "") !== playlistFolderDraft) {
                  updated = await api.movePlaylistToFolder(id, playlistFolderDraft || null);
                  onSetPlaylistFolders(await api.listPlaylistFolders());
                }
                onSetPlaylists(updated);
                const summary = updated.find((p) => p.id === id);
                if (summary) {
                  onSetActivePlaylist((prev) =>
                    prev?.summary.id === id ? { ...prev, summary } : prev
                  );
                }
                onSetPlaylistEditOpen(false);
                onSetPlaylistRenameDraft(null);
                onNotify("Updated playlist details");
              } catch (error) {
                onNotify(String(error));
              } finally {
                onSetPlaylistEditSaving(false);
              }
            }}
          >
            <h2 className="section-heading">Edit playlist</h2>
            <div className="playlist-edit-cover-row">
              <button
                type="button"
                className="playlist-edit-cover"
                disabled={playlistImageLoading || playlistEditSaving}
                aria-label="Upload cover image"
                onClick={() => playlistUploadRef.current?.click()}
              >
                <CoverArt src={playlistCoverDraft} title={playlistRenameDraft} />
                <span className="playlist-art-hover">
                  <Pencil size={20} />
                  Change cover
                </span>
              </button>
              <div className="playlist-edit-cover-actions">
                <input
                  ref={playlistUploadRef}
                  hidden
                  type="file"
                  accept="image/*"
                  onChange={async (e) => {
                    const file = e.currentTarget.files?.[0];
                    e.currentTarget.value = "";
                    if (!file) return;
                    onSetPlaylistImageLoading(true);
                    const url = URL.createObjectURL(file);
                    try {
                      const image = new Image();
                      image.src = url;
                      await image.decode();
                      const scale = Math.min(1, 640 / Math.max(image.naturalWidth, image.naturalHeight));
                      const canvas = document.createElement("canvas");
                      canvas.width = Math.max(1, Math.round(image.naturalWidth * scale));
                      canvas.height = Math.max(1, Math.round(image.naturalHeight * scale));
                      const ctx = canvas.getContext("2d");
                      if (!ctx) throw new Error("Image processing unavailable");
                      ctx.fillStyle = "#17191b";
                      ctx.fillRect(0, 0, canvas.width, canvas.height);
                      ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
                      onSetPlaylistCoverDraft(canvas.toDataURL("image/jpeg", 0.88));
                    } catch (error) {
                      onNotify(String(error));
                    } finally {
                      URL.revokeObjectURL(url);
                      onSetPlaylistImageLoading(false);
                    }
                  }}
                />
                <button
                  type="button"
                  className="pill-btn"
                  disabled={playlistImageLoading || playlistEditSaving}
                  onClick={() => playlistUploadRef.current?.click()}
                >
                  {playlistImageLoading ? "Preparing image" : "Upload image"}
                </button>
                <button
                  type="button"
                  className="pill-btn"
                  disabled={playlistImageLoading || playlistEditSaving}
                  onClick={() => onSetPlaylistCoverDraft("")}
                >
                  Clear cover
                </button>
                <input
                  className="field-input"
                  disabled={playlistImageLoading || playlistEditSaving}
                  aria-label="Image URL"
                  placeholder="Or paste image URL"
                  value={playlistCoverDraft.startsWith("data:") ? "" : playlistCoverDraft}
                  onChange={(e) => onSetPlaylistCoverDraft(e.target.value)}
                />
              </div>
            </div>
            <label>
              Name
              <input
                className="field-input"
                required
                value={playlistRenameDraft ?? ""}
                onChange={(e) => onSetPlaylistRenameDraft(e.target.value)}
              />
            </label>
            <label>
              Description
              <textarea
                className="field-input"
                value={playlistDescDraft}
                onChange={(e) => onSetPlaylistDescDraft(e.target.value)}
              />
            </label>
            <label>
              Folder
              <GlideSelect
                ariaLabel="Folder"
                value={playlistFolderDraft}
                onChange={onSetPlaylistFolderDraft}
                placement="top"
                options={[
                  { value: "", label: "No folder" },
                  ...playlistFolders.map((f) => ({ value: f.id, label: f.name })),
                ]}
              />
            </label>
            <div className="playlist-edit-actions">
              <button
                type="button"
                className="pill-btn"
                disabled={playlistEditSaving || playlistImageLoading}
                onClick={() => onSetPlaylistEditOpen(false)}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="pill-btn primary"
                disabled={playlistEditSaving || playlistImageLoading}
              >
                {playlistEditSaving ? "Saving" : "Save details"}
              </button>
            </div>
          </form>
        </div>
      )}

      <CollectionContextMenu state={collectionMenu} onClose={onCloseCollectionMenu} />
      <ContextMenu
        state={ctxMenu}
        playlists={playlists}
        onClose={onCloseCtxMenu}
        onPlayNow={onPlayNow}
        onPlayNext={onPlayNext}
        onAddQueue={onAddQueue}
        onStartRadio={onStartRadio}
        onOpenArtist={onOpenArtist}
        onOpenAlbum={onOpenAlbum}
        onToggleLike={onToggleLike}
        onDownload={onDownload}
        onOpenPlaylistPicker={onOpenPlaylistPickerForTrack}
        onQuickAddPlaylist={async (pid, t) => {
          const plName = playlists.find((p) => p.id === pid)?.name ?? "playlist";
          await onAddTrackWithUndoToast(pid, plName, t);
        }}
        onCreatePlaylistWithTrack={async (name, t) => {
          const pls = await api.createPlaylist(name);
          const created = pls.find((p) => p.name === name) ?? pls[pls.length - 1];
          if (created) {
            onSetPlaylists(await api.addTrackToPlaylist(created.id, t));
            onNotify(`Created "${name}" & added song`);
          } else {
            onSetPlaylists(pls);
          }
        }}
        onCopyLink={(t) => {
          navigator.clipboard
            ?.writeText(`https://music.youtube.com/watch?v=${t.id}`)
            .then(() => onNotify("Copied YouTube Music link"))
            .catch(() => {});
        }}
      />

      {config && !config.onboarding_done && (
        <OnboardingView
          config={config}
          ytmSignedIn={integrations?.ytm_signed_in ?? false}
          spotifyConnected={integrations?.spotify_connected ?? false}
          onComplete={onUpdateConfig}
        />
      )}

      {toast && (
        <SwipeToast
          toastKey={toast.key}
          title={toast.message}
          variant={toast.variant}
          undoLabel={toast.undoLabel}
          onUndo={toast.onUndo}
          compact
          onClose={onClearToast}
        />
      )}
    </>
  );
};
