import React from "react";
import { Library, Plus, RefreshCw } from "lucide-react";
import { api } from "../../api";
import { cleanShelfArtist, type PlaybackContextRef } from "../../utils/appHelpers";
import { EmptyState, PageHeader } from "../PageChrome";
import { PlaylistFoldersPanel } from "../PlaylistFoldersPanel";
import { ShelfCard } from "../ShelfCard";
import { ShelfSection } from "../ShelfSection";
import { SmartPlaylistsPanel } from "../SmartPlaylistsPanel";
import type {
  FollowedArtist,
  GeneratedMix,
  PlayEntry,
  PlaylistFolder,
  PlaylistSummary,
  ShelfItem,
  SpotifySyncLink,
  Track,
  YtmLibraryBundle,
} from "../../types";

type LibraryViewProps = {
  navigation: React.ReactNode;
  libraryView: "overview" | "playlists" | "artists" | "smart";
  ytmSignedIn: boolean;
  busy: boolean;
  hasLibraryOverview: boolean;
  recent: PlayEntry[];
  playlists: PlaylistSummary[];
  localLibraryPlaylists: PlaylistSummary[];
  playlistFolders: PlaylistFolder[];
  spotifySyncs: SpotifySyncLink[];
  regularSpotifySyncs: SpotifySyncLink[];
  spotifySyncByLocalId: Map<string, SpotifySyncLink>;
  ytmPlaylistCards: React.ReactNode[];
  ytmLibrary: YtmLibraryBundle | null;
  followedArtists: FollowedArtist[];
  smartRevision: string;
  effectiveContextId: string | null;
  effectivePlaying: boolean;
  onSyncYtm: () => Promise<void>;
  onSetLibraryView: (view: "overview" | "playlists" | "artists" | "smart") => void;
  onNavigateSpotify: () => void;
  onNavigateReleases: () => void;
  onSetPlaylists: (pls: PlaylistSummary[]) => void;
  onSetPlaylistFolders: (folders: PlaylistFolder[]) => void;
  onOpenLocalPlaylist: (
    id: string,
    meta?: { name?: string; cover_url?: string | null; source?: string | null }
  ) => void;
  onOpenPlaylistContextMenu: (e: React.MouseEvent, playlist: PlaylistSummary) => void;
  onOpenDailyMix: (mix: GeneratedMix) => void;
  onOpenTrackAlbum: (track: Track) => void;
  onOpenArtist: (name: string, browseId?: string | null) => void;
  onOpenBrowse: (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    initialThumb?: string | null,
    artist?: string | null
  ) => void;
  onOpenTrackMenu: (e: React.MouseEvent, track: Track) => void;
  onOpenCollectionMenu: (e: React.MouseEvent, item: ShelfItem) => void;
  onPlayList: (tracks: Track[], index: number, opts?: { context?: PlaybackContextRef }) => void;
  onPlayShelfItem: (item: ShelfItem) => void;
  onTogglePlay: () => void;
  onNotify: (msg: string) => void;
};

export const LibraryView: React.FC<LibraryViewProps> = ({
  navigation,
  libraryView,
  ytmSignedIn,
  busy,
  hasLibraryOverview,
  recent,
  playlists,
  localLibraryPlaylists,
  playlistFolders,
  spotifySyncs,
  regularSpotifySyncs,
  spotifySyncByLocalId,
  ytmPlaylistCards,
  ytmLibrary,
  followedArtists,
  smartRevision,
  effectiveContextId,
  effectivePlaying,
  onSyncYtm,
  onSetLibraryView,
  onNavigateSpotify,
  onNavigateReleases,
  onSetPlaylists,
  onSetPlaylistFolders,
  onOpenLocalPlaylist,
  onOpenPlaylistContextMenu,
  onOpenDailyMix,
  onOpenTrackAlbum,
  onOpenArtist,
  onOpenBrowse,
  onOpenTrackMenu,
  onOpenCollectionMenu,
  onPlayList,
  onPlayShelfItem,
  onTogglePlay,
  onNotify,
}) => (
  <div className="view-enter">
    <PageHeader
      title="Your library"
      tabs={navigation}
      actions={
        <>
          {ytmSignedIn && libraryView !== "smart" && (
            <button type="button" className="pill-btn" disabled={busy} onClick={() => void onSyncYtm()}>
              <RefreshCw size={14} />
              <span>Sync</span>
            </button>
          )}
          {(libraryView === "playlists" || libraryView === "overview") && (
            <button
              type="button"
              className="pill-btn primary"
              onClick={async () => {
                const name = `Playlist ${playlists.length + 1}`;
                onSetPlaylists(await api.createPlaylist(name));
              }}
            >
              <Plus size={14} />
              <span>New playlist</span>
            </button>
          )}
        </>
      }
    />
    {libraryView === "overview" && (
      <>
        {!hasLibraryOverview && (
          <EmptyState
            icon={<Library size={32} />}
            title="Your library is waiting"
            description="Save playlists, follow artists or play some music to see them here."
          />
        )}
        {recent.length > 0 && (
          <ShelfSection title="Recently played">
            {recent.slice(0, 18).map((entry) => (
              <ShelfCard
                key={entry.track.id}
                title={entry.track.title}
                subtitle={entry.track.artist}
                coverUrl={entry.track.thumbnail_url}
                videoId={entry.track.id}
                onOpen={() => void onOpenTrackAlbum(entry.track)}
                onPlay={() =>
                  onPlayList(
                    recent.map((r) => r.track),
                    recent.indexOf(entry)
                  )
                }
                onContextMenu={(e) => onOpenTrackMenu(e, entry.track)}
              />
            ))}
          </ShelfSection>
        )}
        <ShelfSection
          title="Playlists"
          action={
            <button type="button" className="pill-btn" onClick={() => onSetLibraryView("playlists")}>
              View all
            </button>
          }
        >
          {ytmPlaylistCards.slice(0, 18)}
          {localLibraryPlaylists.slice(0, 12).map((p) => (
            <ShelfCard
              key={p.id}
              title={p.name}
              subtitle={`${p.track_count} songs`}
              coverUrl={p.cover_url}
              collageUrls={p.collage_urls}
              onOpen={() => onOpenLocalPlaylist(p.id, p)}
              onPlay={() =>
                api.getPlaylistTracks(p.id).then((tracks) =>
                  onPlayList(tracks, 0, {
                    context: {
                      id: `playlist:${p.id}`,
                      kind: "playlist",
                      title: p.name,
                      subtitle: `${tracks.length} songs`,
                      cover: p.cover_url ?? null,
                      playlistId: p.id,
                      trackIds: tracks.map((t) => t.id),
                    },
                  })
                )
              }
              onContextMenu={(e) => onOpenPlaylistContextMenu(e, p)}
            />
          ))}
        </ShelfSection>
        {spotifySyncs.length > 0 && (
          <ShelfSection
            title="Spotify playlists"
            action={
              <button type="button" className="pill-btn" onClick={onNavigateSpotify}>
                View all
              </button>
            }
          >
            {regularSpotifySyncs.slice(0, 14).map((link) => (
              <ShelfCard
                key={link.id}
                title={link.title}
                subtitle={`${link.track_count} songs`}
                coverUrl={link.cover_url}
                onOpen={() =>
                  onOpenLocalPlaylist(link.local_playlist_id, {
                    name: link.title,
                    cover_url: link.cover_url,
                    source: "spotify",
                  })
                }
                onPlay={() =>
                  api.getPlaylistTracks(link.local_playlist_id).then((tracks) =>
                    onPlayList(tracks, 0, {
                      context: {
                        id: `playlist:${link.local_playlist_id}`,
                        kind: "playlist",
                        title: link.title,
                        subtitle: `${tracks.length} songs`,
                        cover: link.cover_url ?? null,
                        playlistId: link.local_playlist_id,
                        trackIds: tracks.map((t) => t.id),
                      },
                    })
                  )
                }
              />
            ))}
          </ShelfSection>
        )}
      </>
    )}
    {libraryView === "smart" && (
      <SmartPlaylistsPanel
        revision={smartRevision}
        onOpen={onOpenDailyMix}
        onPlay={(mix) =>
          onPlayList(mix.tracks, 0, {
            context: {
              id: `mix:${mix.id}`,
              kind: "mix",
              title: mix.title,
              subtitle: mix.subtitle,
              cover: mix.tracks[0]?.thumbnail_url ?? null,
              trackIds: mix.tracks.map((t) => t.id),
            },
          })
        }
        onNotify={onNotify}
      />
    )}
    {libraryView === "playlists" && (
      <PlaylistFoldersPanel
        onContextMenuPlaylist={onOpenPlaylistContextMenu}
        playlists={localLibraryPlaylists}
        folders={playlistFolders}
        activeSourceId={effectiveContextId}
        playing={effectivePlaying}
        spotifySyncByLocalId={spotifySyncByLocalId}
        onOpenPlaylist={(id, p) => onOpenLocalPlaylist(id, p)}
        onPlayPlaylist={(id) => {
          const pl = playlists.find((x) => x.id === id);
          const spCover = spotifySyncByLocalId.get(id)?.cover_url;
          api.getPlaylistTracks(id).then((ts) => {
            if (ts.length > 0) {
              onPlayList(ts, 0, {
                context: {
                  id: `playlist:${id}`,
                  kind: "playlist",
                  title: pl?.name ?? "Playlist",
                  subtitle: `${ts.length} songs`,
                  cover: pl?.cover_url || spCover || ts[0]?.thumbnail_url || null,
                  playlistId: id,
                  trackIds: ts.map((t) => t.id),
                },
              });
            }
          });
        }}
        onTogglePlay={onTogglePlay}
        onCreateFolder={async (name, parentId) => {
          onSetPlaylistFolders(await api.createPlaylistFolder(name, parentId));
          onNotify(`Created folder "${name}"`);
        }}
        onRenameFolder={async (id, name) => {
          onSetPlaylistFolders(await api.renamePlaylistFolder(id, name));
        }}
        onDeleteFolder={async (id) => {
          const [nextFolders, nextPlaylists] = await api.deletePlaylistFolder(id);
          onSetPlaylistFolders(nextFolders);
          onSetPlaylists(nextPlaylists);
          onNotify("Folder deleted; playlists kept");
        }}
        onMovePlaylistToFolder={async (playlistId, folderId) => {
          onSetPlaylists(await api.movePlaylistToFolder(playlistId, folderId));
          onSetPlaylistFolders(await api.listPlaylistFolders());
        }}
        onTogglePin={async (playlistId, nextPinned) => {
          onSetPlaylists(await api.setPlaylistPinned(playlistId, nextPinned));
          onNotify(nextPinned ? "Pinned playlist" : "Unpinned playlist");
        }}
        onReorderPlaylists={async (ids) => {
          const ordered = [...ids];
          const remaining = playlists.filter((playlist) => !ordered.includes(playlist.id));
          onSetPlaylists(
            await api.reorderPlaylists([...ordered, ...remaining.map((playlist) => playlist.id)])
          );
        }}
        onDuplicatePlaylist={async (playlistId) => {
          onSetPlaylists(await api.duplicatePlaylist(playlistId));
          onSetPlaylistFolders(await api.listPlaylistFolders());
          onNotify("Duplicated playlist");
        }}
        onDeletePlaylist={async (playlistId) => {
          onSetPlaylists(await api.deletePlaylist(playlistId));
          onSetPlaylistFolders(await api.listPlaylistFolders());
          onNotify("Deleted playlist");
        }}
      />
    )}

    {libraryView === "playlists" && ytmLibrary && ytmLibrary.playlists.length > 0 && (
      <ShelfSection title="YouTube Music playlists" layout="carousel">
        {ytmPlaylistCards}
      </ShelfSection>
    )}

    {libraryView === "playlists" && ytmLibrary && ytmLibrary.albums.length > 0 && (
      <ShelfSection title="Saved albums" layout="carousel">
        {ytmLibrary.albums.map((item, idx) => (
          <ShelfCard
            key={`ytmalb-${item.browse_id ?? idx}`}
            title={item.title}
            onContextMenu={(e) => onOpenCollectionMenu(e, item)}
            subtitle={item.subtitle}
            coverUrl={item.thumbnail_url}
            sizePx={480}
            onOpen={() =>
              item.browse_id &&
              onOpenBrowse(
                item.title,
                item.browse_id,
                item.params,
                item.playlist_id,
                item.thumbnail_url,
                cleanShelfArtist(item.subtitle)
              )
            }
            onPlay={() => onPlayShelfItem(item)}
          />
        ))}
      </ShelfSection>
    )}

    {(libraryView === "artists" || libraryView === "overview") && (() => {
      const seen = new Set<string>();
      const merged: Array<{
        key: string;
        name: string;
        browse_id: string | null;
        subtitle: string;
        thumbnail_url: string | null;
        item: ShelfItem;
      }> = [];
      for (const artist of followedArtists) {
        const idKey = artist.browse_id?.trim().toLowerCase() || "";
        const nameKey = artist.name.trim().toLowerCase();
        if ((idKey && seen.has(`id:${idKey}`)) || seen.has(`name:${nameKey}`)) continue;
        if (idKey) seen.add(`id:${idKey}`);
        seen.add(`name:${nameKey}`);
        merged.push({
          key: `fol-${artist.browse_id || nameKey}`,
          name: artist.name,
          browse_id: artist.browse_id,
          subtitle: "Artist",
          thumbnail_url: artist.thumbnail_url ?? null,
          item: {
            title: artist.name,
            subtitle: "Artist",
            browse_id: artist.browse_id,
            thumbnail_url: artist.thumbnail_url,
            is_artist: true,
            is_explicit: false,
          },
        });
      }
      for (const item of ytmLibrary?.artists ?? []) {
        const idKey = item.browse_id?.trim().toLowerCase() || "";
        const nameKey = item.title.trim().toLowerCase();
        if ((idKey && seen.has(`id:${idKey}`)) || seen.has(`name:${nameKey}`)) continue;
        if (idKey) seen.add(`id:${idKey}`);
        seen.add(`name:${nameKey}`);
        merged.push({
          key: `ytm-${item.browse_id || nameKey}`,
          name: item.title,
          browse_id: item.browse_id ?? null,
          subtitle: item.subtitle || "Artist",
          thumbnail_url: item.thumbnail_url ?? null,
          item,
        });
      }
      if (!merged.length) return null;
      return (
        <ShelfSection
          title="Followed artists"
          action={
            <button className="pill-btn" type="button" onClick={onNavigateReleases}>
              View all
            </button>
          }
          layout={libraryView === "overview" ? "carousel" : "grid"}
        >
          {merged.map((entry) => (
            <ShelfCard
              key={entry.key}
              title={entry.name}
              subtitle={entry.subtitle}
              coverUrl={entry.thumbnail_url}
              round
              artistFallback
              sizePx={480}
              onContextMenu={(e) => onOpenCollectionMenu(e, entry.item)}
              onOpen={() => onOpenArtist(entry.name, entry.browse_id)}
              onPlay={() => onPlayShelfItem(entry.item)}
            />
          ))}
        </ShelfSection>
      );
    })()}
  </div>
);
