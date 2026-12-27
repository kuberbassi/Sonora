import React from "react";
import { Check, Library, RefreshCw, Trash2 } from "lucide-react";
import { api } from "../../api";
import {
  isRegularSpotifyPlaylist,
  type PlaybackContextRef,
} from "../../utils/appHelpers";
import { HoldButton } from "../HoldButton";
import { EmptyState, PageHeader } from "../PageChrome";
import { ShelfCard } from "../ShelfCard";
import { WarmTooltip } from "../WarmTooltip";
import type {
  PlaylistSummary,
  SpotifyMix,
  SpotifySyncLink,
  Track,
} from "../../types";

type SpotifyViewProps = {
  navigation: React.ReactNode;
  spotifyConnected: boolean;
  spotifySyncs: SpotifySyncLink[];
  spotifyMixes: SpotifyMix[];
  spotifyFolderFilter: string;
  spotifySyncTarget: string | null;
  spotifySyncProgress: { current: string; index: number; count: number } | null;
  spotifyUrlDraft: string;
  playlists: PlaylistSummary[];
  effectiveContextId: string | null;
  effectivePlaying: boolean;
  onSetFolderFilter: (filter: string) => void;
  onSetUrlDraft: (draft: string) => void;
  onSetSpotifySyncs: React.Dispatch<React.SetStateAction<SpotifySyncLink[]>>;
  onSetPlaylists: (pls: PlaylistSummary[]) => void;
  onSyncAllSpotify: () => void;
  onBeginSpotifySync: (target: string) => boolean;
  onEndSpotifySync: () => void;
  onOpenLocalPlaylist: (
    id: string,
    meta?: { name?: string; cover_url?: string | null; source?: string; folder_name?: string | null; owner_name?: string | null }
  ) => Promise<void> | void;
  onOpenSpotifyMixOrPlaylist: (mix: SpotifyMix) => Promise<void> | void;
  onOpenPlaylistContextMenu: (e: React.MouseEvent, playlist: PlaylistSummary) => void;
  onOpenMixFallbackMenu: (e: React.MouseEvent, mix: SpotifyMix) => void;
  onPlayList: (tracks: Track[], index: number, opts?: { context?: PlaybackContextRef }) => void;
  onTogglePlay: () => void;
  onNotify: (msg: string) => void;
};

export const SpotifyView: React.FC<SpotifyViewProps> = ({
  navigation,
  spotifyConnected,
  spotifySyncs,
  spotifyMixes,
  spotifyFolderFilter,
  spotifySyncTarget,
  spotifySyncProgress,
  spotifyUrlDraft,
  playlists,
  effectiveContextId,
  effectivePlaying,
  onSetFolderFilter,
  onSetUrlDraft,
  onSetSpotifySyncs,
  onSetPlaylists,
  onSyncAllSpotify,
  onBeginSpotifySync,
  onEndSpotifySync,
  onOpenLocalPlaylist,
  onOpenSpotifyMixOrPlaylist,
  onOpenPlaylistContextMenu,
  onOpenMixFallbackMenu,
  onPlayList,
  onTogglePlay,
  onNotify,
}) => {
  const folderNames = Array.from(
    new Set(
      spotifySyncs
        .map((s) => s.folder_name?.trim())
        .filter((f): f is string => Boolean(f))
    )
  );
  const filteredSpotifySyncs = spotifySyncs.filter((s) => {
    if (spotifyFolderFilter === "all") return true;
    if (spotifyFolderFilter === "__created__") {
      return isRegularSpotifyPlaylist(s);
    }
    return (s.folder_name ?? "") === spotifyFolderFilter;
  });

  return (
    <div className="view-enter">
      <PageHeader
        title="Your library"
        tabs={navigation}
        actions={
          spotifyConnected ? (
            <button
              type="button"
              className="pill-btn primary"
              disabled={spotifySyncTarget !== null}
              onClick={onSyncAllSpotify}
            >
              <RefreshCw size={14} className={spotifySyncTarget === "all" ? "spin" : undefined} />
              <span>Sync</span>
            </button>
          ) : (
            <button
              type="button"
              className="pill-btn primary"
              onClick={() => api.openSpotifyLogin()}
            >
              Connect Spotify account
            </button>
          )
        }
      />

      {spotifySyncProgress && (
        <div className="settings-group" style={{ marginBottom: 18, padding: "12px 16px" }}>
          <div className="settings-title">
            Syncing {spotifySyncProgress.current} ({spotifySyncProgress.index} of{" "}
            {spotifySyncProgress.count})
          </div>
          <div
            style={{
              height: 4,
              marginTop: 8,
              borderRadius: 99,
              background: "rgba(255,255,255,0.1)",
              overflow: "hidden",
            }}
          >
            <div
              style={{
                height: "100%",
                width: `${Math.min(
                  100,
                  Math.round(
                    (spotifySyncProgress.index / Math.max(1, spotifySyncProgress.count)) * 100
                  )
                )}%`,
                background: "var(--accent, #fff)",
                transition: "width 200ms ease",
              }}
            />
          </div>
        </div>
      )}

      {spotifyMixes.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Your Spotify mixes</h2>
          <div className="shelf-grid">
            {spotifyMixes.map((mix) => (
              <ShelfCard
                key={mix.id}
                title={mix.title}
                subtitle={mix.description || "Personalized mix"}
                coverUrl={mix.cover_url}
                sizePx={480}
                onOpen={() => onOpenSpotifyMixOrPlaylist(mix)}
                onContextMenu={(e) => {
                  const link = spotifySyncs.find(
                    (s) => s.id === mix.id || s.source_url.includes(mix.id)
                  );
                  const p = playlists.find((pl) => pl.id === link?.local_playlist_id);
                  if (p) onOpenPlaylistContextMenu(e, p);
                  else onOpenMixFallbackMenu(e, mix);
                }}
              />
            ))}
          </div>
        </section>
      )}

      <form
        onSubmit={async (e) => {
          e.preventDefault();
          if (!spotifyUrlDraft.trim()) return;
          if (!onBeginSpotifySync("url")) return;
          try {
            const res = await api.syncSpotifyPlaylist(spotifyUrlDraft, true);
            onSetSpotifySyncs((prev) => [
              ...prev.filter((x) => x.id !== res.link.id),
              res.link,
            ]);
            onSetUrlDraft("");
            await onOpenLocalPlaylist(res.link.local_playlist_id, {
              name: res.link.title,
              cover_url: res.link.cover_url,
              source: "spotify",
              folder_name: res.link.folder_name,
              owner_name: res.link.owner_name,
            });
            onNotify(`Synced ${res.matched_tracks.length} of ${res.source_count} tracks`);
          } catch (err) {
            onNotify(String(err));
          } finally {
            onEndSpotifySync();
          }
        }}
        className="inline-form"
      >
        <input
          className="field-input"
          placeholder="Or paste any public Spotify playlist URL"
          value={spotifyUrlDraft}
          onChange={(e) => onSetUrlDraft(e.target.value)}
        />
        <button
          type="submit"
          className="pill-btn primary"
          disabled={spotifySyncTarget !== null}
          aria-label="Sync Spotify playlist from URL"
        >
          <RefreshCw size={14} className={spotifySyncTarget === "url" ? "spin" : undefined} />
          <span>Sync</span>
        </button>
      </form>

      {(folderNames.length > 0 || spotifySyncs.length > 0) && (
        <div className="chip-row" style={{ marginBottom: 16 }}>
          <button
            type="button"
            className={`chip${spotifyFolderFilter === "all" ? " active" : ""}`}
            onClick={() => onSetFolderFilter("all")}
          >
            All ({spotifySyncs.length})
          </button>
          <button
            type="button"
            className={`chip${spotifyFolderFilter === "__created__" ? " active" : ""}`}
            onClick={() => onSetFolderFilter("__created__")}
          >
            Created & Liked
          </button>
          {folderNames.map((fname) => (
            <button
              key={fname}
              type="button"
              className={`chip${spotifyFolderFilter === fname ? " active" : ""}`}
              onClick={() => onSetFolderFilter(fname)}
            >
              {fname}
            </button>
          ))}
        </div>
      )}

      {filteredSpotifySyncs.length === 0 ? (
        <EmptyState
          icon={<Library size={28} />}
          title={
            spotifySyncs.length ? "No playlists in this filter" : "Connect your Spotify library"
          }
          description={
            spotifySyncs.length
              ? "Choose another collection to see more playlists."
              : "Connect Spotify or paste a playlist link to sync your music."
          }
          action={
            spotifySyncs.length ? (
              <button
                type="button"
                className="pill-btn"
                onClick={() => onSetFolderFilter("all")}
              >
                Show all playlists
              </button>
            ) : undefined
          }
        />
      ) : (
        <div className="shelf-grid">
          {filteredSpotifySyncs.map((s) => (
            <ShelfCard
              key={s.id}
              onContextMenu={(e) => {
                const p = playlists.find((pl) => pl.id === s.local_playlist_id);
                if (p) onOpenPlaylistContextMenu(e, p);
              }}
              title={s.title}
              subtitle={[
                s.source_count && s.source_count > s.track_count
                  ? `${s.track_count} of ${s.source_count} songs`
                  : `${s.track_count} songs`,
                s.folder_name,
                s.owner_name ? `by ${s.owner_name}` : null,
              ]
                .filter(Boolean)
                .join(" · ")}
              coverUrl={s.cover_url}
              active={effectiveContextId === `playlist:${s.local_playlist_id}`}
              playing={effectivePlaying}
              sizePx={480}
              onOpen={() =>
                onOpenLocalPlaylist(s.local_playlist_id, {
                  name: s.title,
                  cover_url: s.cover_url,
                  source: "spotify",
                  folder_name: s.folder_name,
                  owner_name: s.owner_name,
                })
              }
              onPlay={() =>
                api.getPlaylistTracks(s.local_playlist_id).then((ts) => {
                  if (ts.length > 0) {
                    onPlayList(ts, 0, {
                      context: {
                        id: `playlist:${s.local_playlist_id}`,
                        kind: "playlist",
                        title: s.title,
                        subtitle: `${ts.length} songs`,
                        cover: s.cover_url || ts[0]?.thumbnail_url || null,
                        playlistId: s.local_playlist_id,
                        trackIds: ts.map((t) => t.id),
                      },
                    });
                  }
                })
              }
              onTogglePlay={onTogglePlay}
              cornerTools={
                <>
                  <WarmTooltip label="Sync now" placement="bottom">
                    <button
                      type="button"
                      className="shelf-corner-btn shelf-sync-btn"
                      aria-label={`Sync ${s.title}`}
                      disabled={spotifySyncTarget !== null}
                      onClick={async () => {
                        if (!onBeginSpotifySync(s.id)) return;
                        onNotify(`Syncing ${s.title}`);
                        try {
                          const res = await api.syncSpotifyPlaylist(s.source_url, true);
                          onSetSpotifySyncs((prev) => [
                            ...prev.filter((x) => x.id !== res.link.id),
                            res.link,
                          ]);
                          onSetPlaylists(await api.bootstrap().then((b) => b.playlists));
                          onNotify(`Synced ${res.matched_tracks.length} of ${res.source_count} tracks`);
                        } catch (err) {
                          onNotify(String(err));
                        } finally {
                          onEndSpotifySync();
                        }
                      }}
                    >
                      <RefreshCw
                        size={13}
                        className={spotifySyncTarget === s.id ? "spin" : undefined}
                      />
                      <span>Sync</span>
                    </button>
                  </WarmTooltip>
                  <HoldButton
                    size="sm"
                    radius={999}
                    holdTime={600}
                    doneLabel=""
                    title="Hold to remove sync"
                    icon={<Trash2 size={12} />}
                    doneIcon={<Check size={12} />}
                    onHold={async () => onSetSpotifySyncs(await api.removeSpotifySync(s.id))}
                  >
                    {""}
                  </HoldButton>
                </>
              }
            />
          ))}
        </div>
      )}
    </div>
  );
};
