import { api } from "../api";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { CollectionContextState, TrackContextState } from "../components/ContextMenu";
import type { SwipeToastVariant } from "../components/SwipeToast";
import type {
  DownloadedTrack,
  LocalLibraryBundle,
  LyricsBundle,
  PlaylistSummary,
  RadioStation,
  ShelfItem,
  SkipSegment,
  StreamPlaybackInfo,
  Track,
} from "../types";
import { cleanShelfArtist, isArtistCard, type PlaybackContextRef } from "../utils/appHelpers";

export type UseShelfActionsArgs<TTab extends string> = {
  proxyPort: number;
  radioStations: RadioStation[];
  activePlaylist: { summary: PlaylistSummary; tracks: Track[] } | null;
  streamGuardRef: React.MutableRefObject<number>;
  restoredAwaitingPlayRef: React.MutableRefObject<boolean>;
  pendingSeekRef: React.MutableRefObject<number | null>;
  activeRadioRef: React.MutableRefObject<RadioStation | null>;
  playHeardMsRef: React.MutableRefObject<number>;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  reportCompletedListen: (excludeNextIdx?: number) => void;
  rememberPlaybackContext: (ctx: PlaybackContextRef | null) => void;
  navigate: (next: TTab) => void;
  openArtist: (name: string, browseId?: string | null) => Promise<void> | void;
  openBrowse: (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    thumb?: string | null,
    artist?: string | null,
  ) => Promise<void>;
  openLocalPlaylistById: (id: string, summary?: PlaylistSummary) => Promise<void>;
  playFromList: (
    tracks: Track[],
    index: number,
    opts?: {
      forceLocal?: boolean;
      preserveShuffleOrder?: boolean;
      context?: PlaybackContextRef | null;
    },
  ) => Promise<void> | void;
  playShuffled: (tracks: Track[], context?: PlaybackContextRef | null) => Promise<void> | void;
  showToast: (
    msg: string,
    undo?: { label?: string; onUndo: () => void; variant?: SwipeToastVariant } | SwipeToastVariant,
  ) => void;
  setPlaybackError: React.Dispatch<React.SetStateAction<string | null>>;
  setCurrentSec: React.Dispatch<React.SetStateAction<number>>;
  setDurationSec: React.Dispatch<React.SetStateAction<number>>;
  setFullscreenOpen: React.Dispatch<React.SetStateAction<boolean>>;
  setLyrics: React.Dispatch<React.SetStateAction<LyricsBundle | null>>;
  setSkipSegments: React.Dispatch<React.SetStateAction<SkipSegment[]>>;
  setRemoteTargetId: React.Dispatch<React.SetStateAction<string | null>>;
  setNativeAudioActive: React.Dispatch<React.SetStateAction<boolean>>;
  setActiveRadio: React.Dispatch<React.SetStateAction<RadioStation | null>>;
  setPlaying: React.Dispatch<React.SetStateAction<boolean>>;
  setStreamInfo: React.Dispatch<React.SetStateAction<StreamPlaybackInfo | null>>;
  setLikedTracks: React.Dispatch<React.SetStateAction<Track[]>>;
  setDownloads: React.Dispatch<React.SetStateAction<DownloadedTrack[]>>;
  setLocalLibrary: React.Dispatch<React.SetStateAction<LocalLibraryBundle>>;
  setRadioLoading: React.Dispatch<React.SetStateAction<boolean>>;
  setRadioStations: React.Dispatch<React.SetStateAction<RadioStation[]>>;
  setCtxMenu: React.Dispatch<React.SetStateAction<TrackContextState | null>>;
  setCollectionMenu: React.Dispatch<React.SetStateAction<CollectionContextState | null>>;
  setPlaylists: React.Dispatch<React.SetStateAction<PlaylistSummary[]>>;
  setActivePlaylist: React.Dispatch<
    React.SetStateAction<{ summary: PlaylistSummary; tracks: Track[] } | null>
  >;
  setPlaylistRenameDraft: React.Dispatch<React.SetStateAction<string | null>>;
  setPlaylistDescDraft: React.Dispatch<React.SetStateAction<string>>;
  setPlaylistCoverDraft: React.Dispatch<React.SetStateAction<string>>;
  setPlaylistFolderDraft: React.Dispatch<React.SetStateAction<string>>;
  setPlaylistEditOpen: React.Dispatch<React.SetStateAction<boolean>>;
};

export function useShelfActions<TTab extends string>(args: UseShelfActionsArgs<TTab>) {
  const {
    proxyPort,
    radioStations,
    activePlaylist,
    streamGuardRef,
    restoredAwaitingPlayRef,
    pendingSeekRef,
    activeRadioRef,
    playHeardMsRef,
    nativeAudioActiveRef,
    engineRef,
    reportCompletedListen,
    rememberPlaybackContext,
    navigate,
    openArtist,
    openBrowse,
    openLocalPlaylistById,
    playFromList,
    playShuffled,
    showToast,
    setPlaybackError,
    setCurrentSec,
    setDurationSec,
    setFullscreenOpen,
    setLyrics,
    setSkipSegments,
    setRemoteTargetId,
    setNativeAudioActive,
    setActiveRadio,
    setPlaying,
    setStreamInfo,
    setLikedTracks,
    setDownloads,
    setLocalLibrary,
    setRadioLoading,
    setRadioStations,
    setCtxMenu,
    setCollectionMenu,
    setPlaylists,
    setActivePlaylist,
    setPlaylistRenameDraft,
    setPlaylistDescDraft,
    setPlaylistCoverDraft,
    setPlaylistFolderDraft,
    setPlaylistEditOpen,
  } = args;

  const playRadioStation = async (station: RadioStation) => {
    streamGuardRef.current += 1;
    restoredAwaitingPlayRef.current = false;
    pendingSeekRef.current = null;
    setPlaybackError(null);
    api.audioControl("stop").catch(() => {});
    reportCompletedListen();
    activeRadioRef.current = station;
    playHeardMsRef.current = 0;
    setCurrentSec(0);
    setDurationSec(0);
    setFullscreenOpen(false);
    setLyrics(null);
    setSkipSegments([]);
    setRemoteTargetId(null);
    engineRef.current?.stopImmediate();
    if (nativeAudioActiveRef.current) {
      nativeAudioActiveRef.current = false;
      setNativeAudioActive(false);
      api.audioControl("stop").catch(() => {});
    }
    rememberPlaybackContext({
      id: `radio:${station.stream_url}`,
      kind: "radio",
      title: station.name,
      subtitle: station.country || "Live radio",
      cover: station.favicon ?? null,
      stationUrl: station.stream_url,
      trackIds: [],
    });
    setActiveRadio(station);
    setPlaying(true);
    const streamTarget =
      proxyPort > 0
        ? `http://127.0.0.1:${proxyPort}/radio?url=${encodeURIComponent(station.stream_url)}`
        : station.stream_url;
    setStreamInfo({
      stream_url: streamTarget,
      mime_type: "audio/mpeg",
      bitrate_kbps: station.bitrate || 128,
      source_label: `Live Radio · ${station.bitrate || 128} kbps`,
      lossless: false,
      offline: false,
    });
    try {
      await engineRef.current?.loadAndPlay(streamTarget, 1.0);
    } catch (e) {
      if (activeRadioRef.current?.id === station.id) {
        setPlaying(false);
        showToast(`Station stream failed: ${String(e)}`);
      }
    }
  };

  const onNavClick = async (key: TTab) => {
    navigate(key);
    if (key === "liked") setLikedTracks(await api.listLiked());
    if (key === "downloads") {
      const [dlRes, localRes] = await Promise.allSettled([
        api.listDownloads(),
        api.listLocalLibrary(),
      ]);
      if (dlRes.status === "fulfilled") setDownloads(dlRes.value);
      if (localRes.status === "fulfilled") setLocalLibrary(localRes.value);
    }
    if (key === "radio" && radioStations.length === 0) {
      setRadioLoading(true);
      api
        .fetchRadioStations(null)
        .then(setRadioStations)
        .catch((error) => showToast(String(error)))
        .finally(() => setRadioLoading(false));
    }
  };

  const openTrackAlbum = async (track: Track) => {
    try {
      const resolved =
        track.album_id && track.album_name ? track : await api.resolveTrackAlbum(track);
      if (resolved?.album_id && resolved.album_name) {
        await openBrowse(
          resolved.album_name,
          resolved.album_id,
          null,
          null,
          resolved.thumbnail_url,
          resolved.artist,
        );
      } else {
        showToast("No album is available for this track");
      }
    } catch (error) {
      showToast(String(error));
    }
  };

  const openShelfItem = (item: ShelfItem, fallbackArtist?: string) => {
    const cleanedArtist = cleanShelfArtist(item.subtitle) || fallbackArtist || "";
    if (isArtistCard(item) && item.browse_id) {
      openArtist(item.title, item.browse_id);
    } else if (item.playlist_id && !item.browse_id) {
      const targetBrowse =
        item.playlist_id.startsWith("VL") || item.playlist_id.startsWith("RD")
          ? item.playlist_id
          : `VL${item.playlist_id}`;
      openBrowse(
        item.title,
        targetBrowse,
        item.params,
        item.playlist_id,
        item.thumbnail_url,
        cleanedArtist || null,
      );
    } else if (item.browse_id && !item.browse_id.startsWith("UC")) {
      openBrowse(
        item.title,
        item.browse_id,
        item.params,
        item.playlist_id,
        item.thumbnail_url,
        cleanedArtist || null,
      );
    } else if (item.playlist_id) {
      const targetBrowse =
        item.playlist_id.startsWith("VL") || item.playlist_id.startsWith("RD")
          ? item.playlist_id
          : `VL${item.playlist_id}`;
      openBrowse(
        item.title,
        targetBrowse,
        null,
        item.playlist_id,
        item.thumbnail_url,
        cleanedArtist || null,
      );
    } else if (item.video_id) {
      void openTrackAlbum({
        id: item.video_id,
        title: item.title,
        artist: cleanedArtist,
        thumbnail_url: item.thumbnail_url,
        is_explicit: item.is_explicit,
      });
    }
  };

  const playShelfItem = async (item: ShelfItem, fallbackArtist?: string, shuffle = false) => {
    const cleanedArtist = cleanShelfArtist(item.subtitle) || fallbackArtist || "";
    const artist = isArtistCard(item);
    const contextId = item.browse_id ?? item.playlist_id;
    const play = (tracks: Track[]) => {
      const context: PlaybackContextRef | null = contextId
        ? {
            id: `${artist ? "artist" : "album"}:${contextId}`,
            kind: artist ? "artist" : "album",
            title: item.title,
            subtitle: cleanedArtist || (artist ? "Artist" : "Collection"),
            cover: item.thumbnail_url ?? null,
            browseId: item.browse_id ?? (item.playlist_id ? `VL${item.playlist_id}` : null),
            trackIds: tracks.map((t) => t.id),
          }
        : null;
      return shuffle ? playShuffled(tracks, context) : playFromList(tracks, 0, { context });
    };
    try {
      if (item.playlist_id) {
        const tracks = await api.fetchMixQueue(item.playlist_id).catch(() => []);
        if (tracks.length) {
          await play(tracks);
          return;
        }
      }
      if (contextId) {
        const bid =
          item.browse_id ??
          (contextId.startsWith("VL") || contextId.startsWith("RD")
            ? contextId
            : `VL${contextId}`);
        const page = item.params
          ? await api.browseYtmParams(bid, item.params)
          : await api.browseYtm(bid);
        if (page.tracks.length) {
          await play(page.tracks);
          return;
        }
        const pid = page.playlist_id || bid.replace(/^VL/, "");
        if (pid.startsWith("RD") || pid.startsWith("PL")) {
          const tracks = await api.fetchMixQueue(pid).catch(() => []);
          if (tracks.length) {
            await play(tracks);
            return;
          }
        }
      }
      if (item.video_id) {
        await play([
          {
            id: item.video_id,
            title: item.title,
            artist: cleanedArtist,
            thumbnail_url: item.thumbnail_url,
            is_explicit: item.is_explicit,
            is_video: Boolean(item.is_video),
          },
        ]);
      }
    } catch (e) {
      showToast(String(e));
    }
  };

  const openCollectionMenu = (e: React.MouseEvent, item: ShelfItem, fallbackArtist?: string) => {
    if (!item.browse_id && !item.playlist_id) return;
    e.preventDefault();
    e.stopPropagation();
    setCtxMenu(null);
    const link = item.playlist_id
      ? `https://music.youtube.com/playlist?list=${encodeURIComponent(item.playlist_id.replace(/^VL/, ""))}`
      : `https://music.youtube.com/browse/${encodeURIComponent(item.browse_id!)}`;
    setCollectionMenu({
      x: e.clientX,
      y: e.clientY,
      title: item.title,
      subtitle: item.subtitle,
      coverUrl: item.thumbnail_url,
      round: isArtistCard(item),
      onOpen: () => openShelfItem(item, fallbackArtist),
      onPlay: () => void playShelfItem(item, fallbackArtist),
      onShuffle: () => void playShelfItem(item, fallbackArtist, true),
      onCopyLink: () =>
        navigator.clipboard
          .writeText(link)
          .then(() => showToast("Copied link"))
          .catch((err) => showToast(String(err))),
    });
  };

  const openPlaylistContextMenu = (e: React.MouseEvent, p: PlaylistSummary) => {
    e.preventDefault();
    e.stopPropagation();
    setCtxMenu(null);
    const play = async (shuffle: boolean) => {
      try {
        const tracks = await api.getPlaylistTracks(p.id);
        if (!tracks.length) return;
        const context: PlaybackContextRef = {
          id: `playlist:${p.id}`,
          kind: "playlist",
          title: p.name,
          subtitle: `${tracks.length} songs`,
          cover: p.cover_url ?? null,
          playlistId: p.id,
          trackIds: tracks.map((t) => t.id),
        };
        if (shuffle) await playShuffled(tracks, context);
        else await playFromList(tracks, 0, { context });
      } catch (error) {
        showToast(String(error));
      }
    };
    const editable = p.is_editable !== false;
    setCollectionMenu({
      x: e.clientX,
      y: e.clientY,
      title: p.name,
      subtitle: `${p.track_count} songs`,
      coverUrl: p.cover_url,
      onOpen: () => void openLocalPlaylistById(p.id, p),
      onPlay: () => void play(false),
      onShuffle: () => void play(true),
      pinned: p.pinned,
      onTogglePin: () =>
        api
          .setPlaylistPinned(p.id, !p.pinned)
          .then(setPlaylists)
          .catch((error) => showToast(String(error))),
      onEdit: editable
        ? async () => {
            try {
              await openLocalPlaylistById(p.id, p);
              setPlaylistRenameDraft(p.name);
              setPlaylistDescDraft(p.description ?? "");
              setPlaylistCoverDraft(p.cover_url ?? "");
              setPlaylistFolderDraft(p.folder_id ?? "");
              setPlaylistEditOpen(true);
            } catch (error) {
              showToast(String(error));
            }
          }
        : undefined,
      onDuplicate: () =>
        api
          .duplicatePlaylist(p.id)
          .then(setPlaylists)
          .catch((error) => showToast(String(error))),
      onDelete: editable
        ? () =>
            api
              .deletePlaylist(p.id)
              .then((updated) => {
                setPlaylists(updated);
                if (activePlaylist?.summary.id === p.id) navigate("library" as TTab);
                showToast("Deleted playlist");
              })
              .catch((error) => showToast(String(error)))
        : undefined,
    });
  };

  const addTrackWithUndoToast = async (playlistId: string, playlistName: string, track: Track) => {
    const before = await api.getPlaylistTracks(playlistId).catch(() => []);
    if (before.some((t) => t.id === track.id)) {
      showToast(`Already in ${playlistName}`, "info");
      return;
    }
    const updated = await api.addTrackToPlaylist(playlistId, track);
    setPlaylists(updated);
    const removeIdx = before.length;
    showToast(`Added to ${playlistName}`, {
      label: "Undo",
      onUndo: () => {
        api
          .removePlaylistTrack(playlistId, removeIdx)
          .then((nextTracks) => {
            setActivePlaylist((prev) =>
              prev && prev.summary.id === playlistId ? { ...prev, tracks: nextTracks } : prev,
            );
            api
              .bootstrap()
              .then((b) => setPlaylists(b.playlists))
              .catch(() => {});
          })
          .catch(() => {});
      },
    });
  };

  return {
    playRadioStation,
    onNavClick,
    openTrackAlbum,
    openShelfItem,
    playShelfItem,
    openCollectionMenu,
    openPlaylistContextMenu,
    addTrackWithUndoToast,
  };
}
