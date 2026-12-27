import { useCallback, useEffect, useRef } from "react";
import { api } from "../api";
import { loadSmartMix } from "../components/SmartPlaylistsPanel";
import type { ArtistViewState } from "../components/views/artist";
import type { BrowseDetailState } from "../components/views/browse";
import type { ActivePlaylistState } from "../components/views/playlist";
import type {
  GeneratedMix,
  PlaylistSummary,
  SearchBundle,
  SpotifyMix,
  SpotifySyncLink,
  Track,
} from "../types";
import {
  RECENT_CONTEXTS_STORAGE_KEY,
  cleanShelfArtist,
  type PlaybackContextRef,
} from "../utils/appHelpers";

export type UseLibraryActionsArgs = {
  dailyMixes: GeneratedMix[];
  playlists: PlaylistSummary[];
  spotifySyncs: SpotifySyncLink[];
  spotifySyncByLocalId: Map<string, SpotifySyncLink>;
  downloadedIds: Set<string>;
  downloadingIds: Set<string>;
  navigate: (tab: any) => void;
  showToast: (message: string) => void;
  beginSpotifySync: (target: string) => boolean;
  endSpotifySync: () => void;
  touchPlaylist: (id: string) => void;
  hydrateTrackListDurations: (tracks: Track[]) => void;
  setFullscreenOpen: (open: boolean) => void;
  setArtistView: React.Dispatch<React.SetStateAction<ArtistViewState | null>>;
  setActivePlaylist: React.Dispatch<React.SetStateAction<ActivePlaylistState | null>>;
  setPlaylistRenameDraft: (val: string | null) => void;
  setPlaylistEditOpen: (open: boolean) => void;
  setPlaylistMenuOpen: (open: boolean) => void;
  setPlaylistSelectMode: (val: boolean) => void;
  setPlaylistSelectedPos: (val: number[]) => void;
  setRecentContexts: React.Dispatch<React.SetStateAction<PlaybackContextRef[]>>;
  setDailyMixes: (mixes: GeneratedMix[]) => void;
  setPlaylists: (pls: PlaylistSummary[]) => void;
  setSpotifySyncs: React.Dispatch<React.SetStateAction<SpotifySyncLink[]>>;
  setSpotifyMixes: (mixes: SpotifyMix[]) => void;
  setBrowseDetail: (detail: BrowseDetailState | null) => void;
  setSearching: (val: boolean) => void;
  setSearchBundle: (bundle: SearchBundle | null) => void;
  setDownloadingIds: React.Dispatch<React.SetStateAction<Set<string>>>;
  setDownloads: (items: any[]) => void;
};

export function useLibraryActions(args: UseLibraryActionsArgs) {
  const {
    dailyMixes,
    playlists,
    spotifySyncs,
    spotifySyncByLocalId,
    downloadedIds,
    downloadingIds,
    navigate,
    showToast,
    beginSpotifySync,
    endSpotifySync,
    touchPlaylist,
    hydrateTrackListDurations,
    setFullscreenOpen,
    setArtistView,
    setActivePlaylist,
    setPlaylistRenameDraft,
    setPlaylistEditOpen,
    setPlaylistMenuOpen,
    setPlaylistSelectMode,
    setPlaylistSelectedPos,
    setRecentContexts,
    setDailyMixes,
    setPlaylists,
    setSpotifySyncs,
    setSpotifyMixes,
    setBrowseDetail,
    setSearching,
    setSearchBundle,
    setDownloadingIds,
    setDownloads,
  } = args;

  const openArtist = async (name: string, browseId?: string | null) => {
    navigate("artist");
    setFullscreenOpen(false);
    setArtistView({ name, browseId: browseId ?? null, page: null, heroUrl: null });
    try {
      let resolvedId = browseId && browseId.startsWith("UC") ? browseId : null;
      let page;
      if (resolvedId) {
        page = await api.browseYtm(resolvedId);
      } else {
        const artistMatch = await api.resolveArtist(name);
        if (artistMatch?.browse_id) {
          resolvedId = artistMatch.browse_id;
          page = await api.browseYtm(resolvedId);
        } else {
          const all = await api.searchAll(name);
          page = { title: name, sections: [], tracks: all.songs };
        }
      }
      const displayName = page.title || name;
      setArtistView({ name: displayName, browseId: resolvedId, page, heroUrl: null });

      const titles = [
        ...page.tracks.map((t) => t.title),
        ...page.sections.flatMap((s) => s.items.map((it) => it.title)),
      ].slice(0, 40);
      api
        .getArtistHeroArt(displayName, resolvedId || displayName, titles)
        .then((hero) => {
          if (hero?.hero_url) {
            setArtistView((cur) =>
              cur && cur.name === displayName ? { ...cur, heroUrl: hero.hero_url } : cur
            );
          }
        })
        .catch(() => {});
    } catch {
      setArtistView({
        name,
        browseId: browseId ?? null,
        page: { title: name, sections: [], tracks: [] },
        heroUrl: null,
      });
    }
  };

  const openDailyMix = useCallback(
    (mix: GeneratedMix) => {
      const covers = Array.from(
        new Set(
          mix.tracks
            .map((track) => track.thumbnail_url)
            .filter((v): v is string => Boolean(v))
        )
      ).slice(0, 4);
      setActivePlaylist({
        summary: {
          id: mix.id,
          name: mix.title,
          position: 0,
          track_count: mix.tracks.length,
          cover_url: covers[0] ?? null,
          collage_urls: covers,
          description: mix.subtitle,
          source: "sonora-mix",
          is_editable: false,
        },
        tracks: mix.tracks,
      });
      setPlaylistRenameDraft(null);
      setPlaylistEditOpen(false);
      setPlaylistMenuOpen(false);
      setPlaylistSelectMode(false);
      setPlaylistSelectedPos([]);
      navigate("playlist");
    },
    [navigate]
  );

  useEffect(() => {
    setActivePlaylist((previous) => {
      if (
        !previous ||
        previous.summary.source !== "sonora-mix" ||
        previous.summary.id.startsWith("smart:")
      ) {
        return previous;
      }
      const mix = dailyMixes.find((entry) => entry.id === previous.summary.id);
      if (!mix?.tracks.length) return previous;
      const covers = Array.from(
        new Set(
          mix.tracks
            .map((track) => track.thumbnail_url)
            .filter((url): url is string => Boolean(url))
        )
      ).slice(0, 4);
      return {
        summary: {
          ...previous.summary,
          name: mix.title,
          description: mix.subtitle,
          track_count: mix.tracks.length,
          cover_url: covers[0] ?? null,
          collage_urls: covers,
        },
        tracks: mix.tracks,
      };
    });
    setRecentContexts((previous) => {
      let changed = false;
      const updated = previous.map((context) => {
        const mix = dailyMixes.find(
          (item) => context.id === `mix:${item.id}` || context.playlistId === item.id
        );
        if (!mix?.tracks.length) return context;
        const cover = mix.tracks.find((track) => track.thumbnail_url)?.thumbnail_url ?? null;
        const subtitle = `${mix.tracks.length} songs`;
        if (
          context.cover === cover &&
          context.title === mix.title &&
          context.subtitle === subtitle
        ) {
          return context;
        }
        changed = true;
        return { ...context, cover, title: mix.title, subtitle };
      });
      if (changed) {
        try {
          localStorage.setItem(RECENT_CONTEXTS_STORAGE_KEY, JSON.stringify(updated));
        } catch {}
      }
      return changed ? updated : previous;
    });
  }, [dailyMixes]);

  const resolveGeneratedMix = useCallback(
    async (id: string) => {
      if (id.startsWith("smart:")) return loadSmartMix(id);
      const known = dailyMixes.find((mix) => mix.id === id);
      if (known?.tracks.length) return known;
      const refreshed = await api.fetchHomeRecommendations();
      setDailyMixes(refreshed.daily_mixes);
      return refreshed.daily_mixes.find((mix) => mix.id === id) ?? null;
    },
    [dailyMixes]
  );

  const openLocalPlaylistById = useCallback(
    async (localId: string, fallbackMeta?: Partial<PlaylistSummary>) => {
      if (/^(smart:|daily-|mix-)/.test(localId) || dailyMixes.some((mix) => mix.id === localId)) {
        const mix = await resolveGeneratedMix(localId);
        if (mix) openDailyMix(mix);
        return;
      }
      const [freshPlaylists, tracks] = await Promise.all([
        api
          .bootstrap()
          .then((b) => b.playlists)
          .catch(() => null),
        api.getPlaylistTracks(localId),
      ]);
      if (freshPlaylists) setPlaylists(freshPlaylists);
      const matchedSummary = (freshPlaylists ?? playlists).find((p) => p.id === localId);
      if (!matchedSummary && !tracks.length && !spotifySyncByLocalId.has(localId)) {
        const mix = await resolveGeneratedMix(localId).catch(() => null);
        if (mix) {
          openDailyMix(mix);
          return;
        }
        showToast("This playlist is no longer available");
        return;
      }
      touchPlaylist(localId);
      const spMeta = spotifySyncByLocalId.get(localId);
      const summary: PlaylistSummary = {
        ...fallbackMeta,
        ...matchedSummary,
        id: localId,
        name: matchedSummary?.name ?? fallbackMeta?.name ?? spMeta?.title ?? "Playlist",
        position: matchedSummary?.position ?? 0,
        track_count: tracks.length || matchedSummary?.track_count || 0,
        cover_url:
          matchedSummary?.cover_url || spMeta?.cover_url || fallbackMeta?.cover_url || null,
        collage_urls: matchedSummary?.collage_urls ?? fallbackMeta?.collage_urls ?? [],
        source: matchedSummary?.source || fallbackMeta?.source || (spMeta ? "spotify" : null),
        folder_name:
          matchedSummary?.folder_name ?? fallbackMeta?.folder_name ?? spMeta?.folder_name ?? null,
        owner_name:
          matchedSummary?.owner_name ?? fallbackMeta?.owner_name ?? spMeta?.owner_name ?? null,
        spotify_revision:
          matchedSummary?.spotify_revision ??
          fallbackMeta?.spotify_revision ??
          spMeta?.revision ??
          null,
      };
      setActivePlaylist({ summary, tracks });
      setPlaylistRenameDraft(null);
      setPlaylistEditOpen(false);
      setPlaylistMenuOpen(false);
      setPlaylistSelectMode(false);
      setPlaylistSelectedPos([]);
      setFullscreenOpen(false);
      navigate("playlist");
      hydrateTrackListDurations(tracks);
    },
    [
      playlists,
      spotifySyncByLocalId,
      navigate,
      hydrateTrackListDurations,
      dailyMixes,
      resolveGeneratedMix,
      openDailyMix,
      touchPlaylist,
      showToast,
    ]
  );

  const syncAllSpotify = async () => {
    if (!beginSpotifySync("all")) return;
    try {
      const [pls, links] = await api.syncSpotifyAccount();
      setPlaylists(pls);
      setSpotifySyncs(links);
      api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
      showToast(`Synced ${links.length} Spotify playlists`);
    } catch (error) {
      showToast(String(error));
      api
        .bootstrap()
        .then((result) => {
          setPlaylists(result.playlists);
          setSpotifySyncs(result.spotify_syncs);
        })
        .catch(() => {});
    } finally {
      endSpotifySync();
    }
  };

  const openSpotifyMixOrPlaylist = useCallback(
    async (mix: { id: string; title: string; cover_url?: string | null }) => {
      const existingLink = spotifySyncs.find(
        (s) => s.id === mix.id || s.source_url.includes(mix.id)
      );
      if (existingLink && existingLink.track_count > 0) {
        await openLocalPlaylistById(existingLink.local_playlist_id, {
          name: existingLink.title,
          cover_url: existingLink.cover_url ?? mix.cover_url,
          source: "spotify",
          folder_name: existingLink.folder_name,
          owner_name: existingLink.owner_name,
        });
        return;
      }
      if (!beginSpotifySync(mix.id)) return;
      showToast(`Syncing ${mix.title}`);
      try {
        const res = await api.syncSpotifyPlaylist(
          `https://open.spotify.com/playlist/${mix.id}`,
          true
        );
        setSpotifySyncs((prev) => [...prev.filter((x) => x.id !== res.link.id), res.link]);
        await openLocalPlaylistById(res.link.local_playlist_id, {
          name: res.link.title,
          cover_url: res.link.cover_url ?? mix.cover_url,
          source: "spotify",
          folder_name: res.link.folder_name,
          owner_name: res.link.owner_name,
        });
        if (res.matched_tracks.length === 0) {
          showToast(`Synced "${res.link.title}" (no playable matches found)`);
        } else {
          showToast(`Opened "${res.link.title}" (${res.matched_tracks.length} tracks)`);
        }
      } catch (e) {
        showToast(String(e));
      } finally {
        endSpotifySync();
      }
    },
    [spotifySyncs, openLocalPlaylistById, showToast]
  );

  const browseRequestRef = useRef(0);
  const openBrowse = async (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    initialThumb?: string | null,
    artist?: string | null
  ) => {
    const request = ++browseRequestRef.current;
    navigate("browse");
    setFullscreenOpen(false);
    setBrowseDetail({
      title,
      browseId,
      initialThumb: initialThumb ?? null,
      artist: artist ?? null,
      page: null,
    });
    try {
      let page = params
        ? await api.browseYtmParams(browseId, params)
        : await api.browseYtm(browseId);
      const mixPid = playlistId || browseId.replace(/^VL/, "");
      if (page.tracks.length === 0 && (mixPid.startsWith("RD") || Boolean(playlistId))) {
        const mixTracks = await api.fetchMixQueue(mixPid).catch(() => []);
        if (mixTracks.length > 0) {
          page = {
            ...page,
            playlist_id: page.playlist_id ?? mixPid,
            thumbnail_url: page.thumbnail_url ?? initialThumb ?? mixTracks[0]?.thumbnail_url,
            tracks: mixTracks,
          };
        }
      }
      if (request !== browseRequestRef.current) return;
      const resolvedArtist =
        artist || page.tracks[0]?.artist || cleanShelfArtist(page.subtitle) || null;
      setBrowseDetail({
        title: page.title || title,
        browseId,
        initialThumb: initialThumb ?? page.thumbnail_url ?? null,
        artist: resolvedArtist,
        page,
      });
    } catch (e) {
      const mixPid = playlistId || browseId.replace(/^VL/, "");
      if (mixPid.startsWith("RD") || Boolean(playlistId)) {
        try {
          const mixTracks = await api.fetchMixQueue(mixPid);
          if (request !== browseRequestRef.current) return;
          setBrowseDetail({
            title,
            browseId,
            initialThumb: initialThumb ?? mixTracks[0]?.thumbnail_url ?? null,
            artist: artist ?? mixTracks[0]?.artist ?? null,
            page: {
              title,
              playlist_id: mixPid,
              thumbnail_url: initialThumb ?? mixTracks[0]?.thumbnail_url,
              sections: [],
              tracks: mixTracks,
            },
          });
          return;
        } catch {
          // fall through to toast
        }
      }
      if (request !== browseRequestRef.current) return;
      showToast(String(e));
      setBrowseDetail({
        title,
        browseId,
        initialThumb: initialThumb ?? null,
        artist: artist ?? null,
        page: { title, sections: [], tracks: [] },
      });
    }
  };

  const searchRequestRef = useRef(0);
  const runSearch = async (q: string) => {
    if (!q.trim()) return;
    const request = ++searchRequestRef.current;
    setSearching(true);
    navigate("search");
    try {
      const bundle = await api.searchAll(q);
      if (request !== searchRequestRef.current) return;
      setSearchBundle(bundle);
    } catch (e) {
      if (request !== searchRequestRef.current) return;
      showToast(String(e));
    } finally {
      if (request === searchRequestRef.current) setSearching(false);
    }
  };

  const handleDownload = async (track: Track) => {
    if (downloadedIds.has(track.id) || downloadingIds.has(track.id)) return;
    setDownloadingIds((s) => new Set([...s, track.id]));
    try {
      const list = await api.downloadTrack(track);
      setDownloads(list);
      showToast(`Downloaded ${track.title}`);
    } catch (e) {
      showToast(`Download failed: ${String(e)}`);
    } finally {
      setDownloadingIds((s) => {
        const n = new Set(s);
        n.delete(track.id);
        return n;
      });
    }
  };

  return {
    openArtist,
    openDailyMix,
    resolveGeneratedMix,
    openLocalPlaylistById,
    syncAllSpotify,
    openSpotifyMixOrPlaylist,
    openBrowse,
    runSearch,
    handleDownload,
  };
}
