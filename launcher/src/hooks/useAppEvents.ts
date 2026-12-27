import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type {
  BrowsePage,
  ConnectSessionView,
  FollowedArtist,
  GeneratedMix,
  PlayEntry,
  PlaylistFolder,
  PlaylistSummary,
  SpotifyMix,
  SpotifySyncLink,
  SyncStatus,
} from "../types";

export type UseAppEventsArgs = {
  ytWorkerRef: React.RefObject<HTMLIFrameElement | null>;
  ytWorkerReadyRef: React.MutableRefObject<boolean>;
  ytWorkerQueueRef: React.MutableRefObject<unknown[]>;
  refreshIntegrations: () => Promise<void>;
  refreshListening: () => void;
  showToast: (message: string) => void;
  beginSpotifySync: (target: string) => boolean;
  endSpotifySync: () => void;
  setAccountOpen: (open: boolean) => void;
  setAccountQrOpen: (open: boolean) => void;
  setHomePage: (page: BrowsePage | null) => void;
  setRecent: (entries: PlayEntry[]) => void;
  setDailyMixes: (mixes: GeneratedMix[]) => void;
  setConnectView: (view: ConnectSessionView | null) => void;
  setSyncStatus: (status: SyncStatus | null) => void;
  setPlaylists: (playlists: PlaylistSummary[]) => void;
  setSpotifySyncs: (links: SpotifySyncLink[]) => void;
  setPlaylistFolders: (folders: PlaylistFolder[]) => void;
  setFollowedArtists: (artists: FollowedArtist[]) => void;
  setSpotifySyncProgress: (
    progress: { current: string; index: number; count: number } | null
  ) => void;
  setSpotifyMixes: (mixes: SpotifyMix[]) => void;
};

export function useAppEvents(args: UseAppEventsArgs): void {
  const {
    ytWorkerRef,
    ytWorkerReadyRef,
    ytWorkerQueueRef,
    refreshIntegrations,
    refreshListening,
    showToast,
    beginSpotifySync,
    endSpotifySync,
    setAccountOpen,
    setAccountQrOpen,
    setHomePage,
    setRecent,
    setDailyMixes,
    setConnectView,
    setSyncStatus,
    setPlaylists,
    setSpotifySyncs,
    setPlaylistFolders,
    setFollowedArtists,
    setSpotifySyncProgress,
    setSpotifyMixes,
  } = args;

  // Isolated WebView2 YouTube BotGuard & cipher worker bridge (0% CPU when idle)
  useEffect(() => {
    const onMessage = (ev: MessageEvent) => {
      const d = ev.data as
        | { __sonora_yt_worker_res?: boolean; id?: string; result?: unknown }
        | undefined;
      if (d?.__sonora_yt_worker_res && d.id) {
        api.submitYtWorkerResult(d.id, d.result).catch(() => {});
      }
    };
    window.addEventListener("message", onMessage);

    const unlistenPromise = listen<unknown>("sonora://yt-worker", (event) => {
      const win = ytWorkerRef.current?.contentWindow;
      if (win && ytWorkerReadyRef.current) {
        win.postMessage(event.payload, "*");
      } else {
        ytWorkerQueueRef.current.push(event.payload);
      }
    });

    return () => {
      window.removeEventListener("message", onMessage);
      unlistenPromise.then((u) => u());
    };
  }, [ytWorkerRef, ytWorkerReadyRef, ytWorkerQueueRef]);

  // Native Google YTM, Spotify & Phone QR Pairing event listeners
  useEffect(() => {
    const unlistenYtm = listen<boolean>("sonora://ytm-signed-in", async () => {
      await refreshIntegrations();
      showToast("Signed in to YouTube Music");
      const home = await api.browseYtm("FEmusic_home").catch(() => null);
      if (home) setHomePage(home);
    });
    const unlistenPhone = listen<
      | {
          ytm?: boolean;
          spotify?: boolean;
          lastfm?: boolean;
          discord?: boolean;
          connect?: boolean;
        }
      | boolean
    >("sonora://phone-paired", async (event) => {
      setAccountOpen(false);
      setAccountQrOpen(false);
      await refreshIntegrations();
      const p = event.payload;
      if (typeof p === "object" && p) {
        const extras = [
          "YouTube Music",
          p.spotify ? "Spotify" : null,
          p.lastfm ? "Last.fm" : null,
          p.discord ? "Discord" : null,
          p.connect ? "Your devices" : null,
        ].filter(Boolean);
        showToast(`Paired ${extras.join(", ")} from Sonora mobile`);
      } else {
        showToast("Paired account from Sonora mobile");
      }
      const home = await api.browseYtm("FEmusic_home").catch(() => null);
      if (home) setHomePage(home);
    });
    const unlistenConnect = listen<PlayEntry[]>(
      "sonora://connect-history-updated",
      (event) => {
        setRecent(event.payload);
        api
          .fetchHomeRecommendations()
          .then((result) => setDailyMixes(result.daily_mixes))
          .catch(() => {});
        void refreshIntegrations();
      }
    );
    const unlistenConnectView = listen<ConnectSessionView | null>(
      "sonora://connect-view",
      (event) => {
        setConnectView(event.payload ?? null);
      }
    );
    const unlistenSyncUpdated = listen<unknown>("sonora://sync-updated", () => {
      api.getSyncStatus().then(setSyncStatus).catch(() => {});
      refreshListening();
      api
        .fetchHomeRecommendations()
        .then((result) => setDailyMixes(result.daily_mixes))
        .catch(() => {});
      api
        .bootstrap()
        .then((b) => {
          setPlaylists(b.playlists);
          setSpotifySyncs(b.spotify_syncs);
          setRecent(b.recent);
        })
        .catch(() => {});
      api.listPlaylistFolders().then(setPlaylistFolders).catch(() => {});
      api.listFollowedArtists().then(setFollowedArtists).catch(() => {});
    });
    const unlistenSpProgress = listen<{
      current: string;
      index: number;
      count: number;
    }>("sonora://spotify-sync-progress", (event) => {
      setSpotifySyncProgress(event.payload);
    });
    const unlistenSp = listen<boolean>("sonora://spotify-connected", async () => {
      await refreshIntegrations();
      api.getSpotifyMixes().then(setSpotifyMixes).catch(() => {});
      showToast("Connected Spotify, syncing playlists");
      if (!beginSpotifySync("all")) return;
      try {
        const [pls, links] = await api.syncSpotifyAccount();
        setPlaylists(pls);
        setSpotifySyncs(links);
        showToast(`Synced ${links.length} Spotify playlists`);
      } catch (e) {
        showToast(String(e));
        api
          .bootstrap()
          .then((b) => {
            setPlaylists(b.playlists);
            setSpotifySyncs(b.spotify_syncs);
          })
          .catch(() => {});
      } finally {
        endSpotifySync();
      }
    });
    return () => {
      unlistenYtm.then((u) => u());
      unlistenPhone.then((u) => u());
      unlistenConnect.then((u) => u());
      unlistenConnectView.then((u) => u());
      unlistenSyncUpdated.then((u) => u());
      unlistenSpProgress.then((u) => u());
      unlistenSp.then((u) => u());
    };
  }, [refreshIntegrations, showToast, refreshListening]);
}
