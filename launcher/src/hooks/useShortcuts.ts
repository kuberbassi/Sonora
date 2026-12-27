import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import { applyRemoteConnectVolume, type LocalVolumeState } from "../audio/volumePolicy";
import {
  toRustRepeatMode,
  type AuthoritativePlayerSessionState,
  type QueueSnapshotDto,
} from "../state/playbackSync";
import type { AppConfig, ConnectCTrack, Track } from "../types";
import { localTrack } from "../utils/appHelpers";
import type { InspectorTab } from "../components/InspectorPane";

type PendingTransfer = {
  trackId: string;
  seekSec: number;
  shouldPlay: boolean;
  sourceDeviceId?: string;
  projectionStartedAt?: number;
};

export type ShortcutContext = {
  togglePlay: () => void;
  stepQueue: (delta: -1 | 1) => void;
  currentSong: Track | null;
  handleToggleLike: (track: Track) => void;
  fullscreenOpen: boolean;
  ctxMenu: unknown;
  navigate: (next: never) => void;
  seekSecSynced: (sec: number) => void;
  inspectorTab: InspectorTab;
  panelKind: "inspector" | "together";
  playFromList: (
    tracks: Track[],
    index: number,
    opts?: { forceLocal?: boolean }
  ) => Promise<void> | void;
  applyVolume01: (v01: number) => void;
  commitLocalVolumeState: (next: LocalVolumeState, immediate: boolean) => void;
  effectiveCurrentSec: number;
  effectiveDurationSec: number;
  effectiveVolume: number;
  remoteStateParsed: unknown;
  appendToQueue: (track: Track) => void;
  insertPlayNext: (track: Track) => void;
  selectQueueIndex: (index: number) => Promise<void> | void;
  removeQueueItem: (index: number) => Promise<void> | void;
  moveQueueItem: (from: number, to: number) => Promise<void> | void;
  showToast: (message: string) => void;
  toggleMute: () => void;
  toggleShuffle: () => void;
  cycleRepeat: () => void;
};

export type UseShortcutsArgs = {
  context: Omit<ShortcutContext, "navigate"> & { navigate: (next: any) => void };
  playingRef: React.MutableRefObject<boolean>;
  volumeRef: React.MutableRefObject<number>;
  mutedRef: React.MutableRefObject<boolean>;
  preMuteVolumeRef: React.MutableRefObject<number>;
  shuffledRef: React.MutableRefObject<boolean>;
  queueIndexRef: React.MutableRefObject<number>;
  queueRef: React.MutableRefObject<Track[]>;
  pendingTransferRef: React.MutableRefObject<PendingTransfer | null>;
  nativeAudioActiveRef: React.MutableRefObject<boolean>;
  engineRef: React.MutableRefObject<SonoraAudioEngine | null>;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  applyCoreResult: (
    result: { queue?: QueueSnapshotDto; player?: AuthoritativePlayerSessionState } | null | undefined
  ) => unknown;
  updateCfgRef: React.MutableRefObject<(patch: Partial<AppConfig>) => Promise<void> | void>;
  setRemoteTargetId: (id: string | null) => void;
  setRemoteOptimistic: (value: null) => void;
  setPlaying: (playing: boolean) => void;
  setArtworkLightbox: (value: null) => void;
  setConnectPopoverOpen: (open: boolean) => void;
  setInspectorTab: (tab: InspectorTab) => void;
  setInspectorOpen: React.Dispatch<React.SetStateAction<boolean>>;
  setPanelKind: (kind: "inspector" | "together") => void;
  setFullscreenOpen: React.Dispatch<React.SetStateAction<boolean>>;
  setCtxMenu: (value: null) => void;
};

export function useShortcuts(args: UseShortcutsArgs): void {
  const {
    playingRef,
    volumeRef,
    mutedRef,
    preMuteVolumeRef,
    shuffledRef,
    queueIndexRef,
    queueRef,
    pendingTransferRef,
    nativeAudioActiveRef,
    engineRef,
    searchInputRef,
    applyCoreResult,
    updateCfgRef,
    setRemoteTargetId,
    setRemoteOptimistic,
    setPlaying,
    setArtworkLightbox,
    setConnectPopoverOpen,
    setInspectorTab,
    setInspectorOpen,
    setPanelKind,
    setFullscreenOpen,
    setCtxMenu,
  } = args;

  const shortcutCtxRef = useRef(args.context);
  shortcutCtxRef.current = args.context;

  // Taskbar / SMTC Media Events & Keyboard Shortcuts (registered once; zero per-tick churn)
  useEffect(() => {
    let disposed = false;
    const unlistenPromise = listen<string>("sonora://media-action", (event) => {
      const ctx = shortcutCtxRef.current;
      switch (event.payload) {
        case "play":
          if (!playingRef.current) ctx.togglePlay();
          break;
        case "pause":
          if (playingRef.current) ctx.togglePlay();
          break;
        case "toggle":
          ctx.togglePlay();
          break;
        case "previous":
          ctx.stepQueue(-1);
          break;
        case "next":
          ctx.stepQueue(1);
          break;
        case "like":
          if (ctx.currentSong) ctx.handleToggleLike(ctx.currentSong);
          break;
      }
    });

    const unlistenConnectCmd = listen<{
      from?: string;
      id?: string;
      action?: string;
      pos?: number;
      value?: number;
      index?: number | null;
      mode?: string | null;
      track?: ConnectCTrack | null;
      tracks?: ConnectCTrack[];
    }>("sonora://connect-command", async (event) => {
      const ctx = shortcutCtxRef.current;
      const cmd = event.payload;
      if (!cmd?.action) return;
      let ok = true;
      let reason: string | null = null;
      try {
        if (ctx.remoteStateParsed) throw new Error("Playback is on another device");
        switch (cmd.action) {
          case "play":
            if (!playingRef.current) ctx.togglePlay();
            break;
          case "pause":
            if (playingRef.current) ctx.togglePlay();
            break;
          case "toggle":
            ctx.togglePlay();
            break;
          case "next":
            void ctx.stepQueue(1);
            break;
          case "previous":
          case "prev":
            ctx.stepQueue(-1);
            break;
          case "seek":
            if (typeof cmd.pos === "number") {
              ctx.seekSecSynced(Math.max(0, cmd.pos / 1000));
            }
            break;
          case "volume":
            if (typeof cmd.value === "number") {
              const pct = Math.max(0, Math.min(100, Math.round(cmd.value * 100)));
              const next = applyRemoteConnectVolume(
                {
                  volume: volumeRef.current,
                  muted: mutedRef.current,
                  preMuteVolume: preMuteVolumeRef.current,
                },
                pct
              );
              ctx.commitLocalVolumeState(next, false);
            }
            break;
          case "shuffle":
            if (shuffledRef.current !== (Number(cmd.value) > 0.5)) ctx.toggleShuffle();
            break;
          case "repeat":
            if (cmd.mode !== "off" && cmd.mode !== "all" && cmd.mode !== "one") {
              throw new Error("Invalid repeat mode");
            }
            applyCoreResult(await api.coreSetRepeat(toRustRepeatMode(cmd.mode)));
            break;
          case "autoplay":
            await updateCfgRef.current({ auto_play_radio: Number(cmd.value) > 0.5 });
            break;
          case "playTrack":
            if (!cmd.track || !/^[A-Za-z0-9_-]{11}$/.test(cmd.track.id)) {
              throw new Error("Track unavailable");
            }
            await ctx.playFromList([localTrack(cmd.track)], 0, { forceLocal: true });
            break;
          case "addToQueue":
          case "playNext": {
            const tracks = (cmd.tracks ?? []).filter((track) =>
              /^[A-Za-z0-9_-]{11}$/.test(track.id)
            );
            if (!tracks.length) throw new Error("No playable tracks received");
            for (const track of tracks) {
              if (cmd.action === "playNext") ctx.insertPlayNext(localTrack(track));
              else ctx.appendToQueue(localTrack(track));
            }
            break;
          }
          case "jump":
          case "remove":
          case "move": {
            const index = queueIndexRef.current + 1 + Number(cmd.pos);
            const track = queueRef.current[index];
            if (
              !Number.isInteger(index) ||
              index <= queueIndexRef.current ||
              !track ||
              track.id !== cmd.track?.id
            ) {
              throw new Error("Queue changed; try again");
            }
            if (cmd.action === "jump") await ctx.selectQueueIndex(index);
            else if (cmd.action === "remove") await ctx.removeQueueItem(index);
            else {
              const destination = queueIndexRef.current + 1 + Number(cmd.value);
              if (
                !Number.isInteger(destination) ||
                destination <= queueIndexRef.current ||
                destination >= queueRef.current.length
              ) {
                throw new Error("Queue changed; try again");
              }
              await ctx.moveQueueItem(index, destination);
            }
            break;
          }
          default:
            ok = false;
            reason = `Unsupported action: ${cmd.action}`;
        }
      } catch (err) {
        ok = false;
        reason = String(err);
      }
      if (cmd.from && cmd.id) {
        api.connectAckCommand(cmd.from, cmd.id, ok, reason).catch(() => {});
      }
    });

    const unlistenConnectTransfer = listen<{
      transfer?: {
        queue?: ConnectCTrack[];
        index?: number | null;
        playing?: boolean;
        from?: string;
        id?: string;
      };
      adjusted_pos_ms?: number;
    }>("sonora://connect-transfer", async (event) => {
      const ctx = shortcutCtxRef.current;
      const tr = event.payload?.transfer;
      if (!tr?.queue || tr.queue.length === 0) return;
      const mapped: Track[] = tr.queue.map((ct) => ({
        id: ct.id,
        title: ct.title,
        artist: ct.artist || "",
        album_name: ct.album ?? null,
        thumbnail_url: ct.thumb ?? null,
        duration_text: ct.length ?? null,
        is_explicit: false,
      }));
      const idx = Math.max(0, Math.min(mapped.length - 1, tr.index ?? 0));
      const targetSec =
        typeof event.payload?.adjusted_pos_ms === "number" && event.payload.adjusted_pos_ms > 0
          ? event.payload.adjusted_pos_ms / 1000
          : 0;
      pendingTransferRef.current = {
        trackId: mapped[idx].id,
        seekSec: targetSec,
        shouldPlay: tr.playing !== false,
      };
      setRemoteTargetId(null);
      setRemoteOptimistic(null);
      await ctx.playFromList(mapped, idx, { forceLocal: true });
      if (tr.from && tr.id) api.connectAckCommand(tr.from, tr.id, true).catch(() => {});
      ctx.showToast(`Switched "${mapped[idx].title}" to desktop`);
    });

    const unlistenConnectYield = listen<unknown>("sonora://connect-yield", () => {
      const ctx = shortcutCtxRef.current;
      if (playingRef.current) {
        if (nativeAudioActiveRef.current) {
          api.audioControl("pause").catch(() => {});
        } else {
          engineRef.current?.pause();
        }
        setPlaying(false);
        ctx.showToast("Playback moved to another device");
      }
    });

    if ("mediaSession" in navigator) {
      navigator.mediaSession.setActionHandler("play", () => {
        if (!playingRef.current) shortcutCtxRef.current.togglePlay();
      });
      navigator.mediaSession.setActionHandler("pause", () => {
        if (playingRef.current) shortcutCtxRef.current.togglePlay();
      });
      navigator.mediaSession.setActionHandler("previoustrack", () =>
        shortcutCtxRef.current.stepQueue(-1)
      );
      navigator.mediaSession.setActionHandler("nexttrack", () =>
        shortcutCtxRef.current.stepQueue(1)
      );
    }

    // Clear sticky focus left on titlebar window controls after minimize/restore so Space plays/pauses.
    const onWindowFocus = () => {
      const active = document.activeElement as HTMLElement | null;
      if (active?.closest(".win-btn, .mac-dot")) {
        active.blur();
      }
    };

    const onKeyDown = (e: KeyboardEvent) => {
      const ctx = shortcutCtxRef.current;
      const target = e.target as HTMLElement | null;
      const typing = target?.closest("input, textarea, select, [contenteditable=true], [role=textbox]");
      const mod = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();

      if (e.key === "Escape") {
        setArtworkLightbox(null);
        setConnectPopoverOpen(false);
      }
      if (mod && k === "k") {
        e.preventDefault();
        ctx.navigate("search");
        setTimeout(() => searchInputRef.current?.focus(), 40);
        return;
      }
      if (
        e.defaultPrevented ||
        typing ||
        target?.closest('[role="dialog"], [role="menu"], [role="listbox"]') ||
        document.querySelector('[aria-modal="true"]')
      ) {
        return;
      }
      if (
        (e.code === "Space" || e.key.startsWith("Arrow")) &&
        target?.closest('button, a, [role="slider"], [role="tab"], [role="switch"]')
      ) {
        return;
      }

      if (e.code === "Space") {
        e.preventDefault();
        if (!e.repeat) ctx.togglePlay();
      } else if ((mod || e.altKey) && e.key === "ArrowRight") {
        e.preventDefault();
        ctx.stepQueue(1);
      } else if ((mod || e.altKey) && e.key === "ArrowLeft") {
        e.preventDefault();
        ctx.stepQueue(-1);
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        if (ctx.effectiveDurationSec > 0) {
          ctx.seekSecSynced(Math.min(ctx.effectiveDurationSec, ctx.effectiveCurrentSec + 5));
        }
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        if (ctx.effectiveDurationSec > 0) {
          ctx.seekSecSynced(Math.max(0, ctx.effectiveCurrentSec - 5));
        }
      } else if (mod && e.key === "ArrowUp") {
        e.preventDefault();
        const base = ctx.remoteStateParsed ? ctx.effectiveVolume : volumeRef.current;
        ctx.applyVolume01(Math.min(100, base + 5) / 100);
      } else if (mod && e.key === "ArrowDown") {
        e.preventDefault();
        const base = ctx.remoteStateParsed ? ctx.effectiveVolume : volumeRef.current;
        ctx.applyVolume01(Math.max(0, base - 5) / 100);
      } else if (k === "m" && !e.repeat) {
        e.preventDefault();
        ctx.toggleMute();
      } else if (mod && k === "s") {
        e.preventDefault();
        ctx.toggleShuffle();
      } else if (mod && k === "r") {
        e.preventDefault();
        ctx.cycleRepeat();
      } else if (mod && e.shiftKey && k === "l") {
        e.preventDefault();
        if (ctx.currentSong) ctx.handleToggleLike(ctx.currentSong);
      } else if (k === "l" && !e.repeat) {
        e.preventDefault();
        setInspectorTab("lyrics");
        setInspectorOpen((o) => (ctx.panelKind === "inspector" && ctx.inspectorTab === "lyrics" ? !o : true));
        setPanelKind("inspector");
      } else if (k === "q" && !e.repeat) {
        e.preventDefault();
        setInspectorTab("queue");
        setInspectorOpen((o) => (ctx.panelKind === "inspector" && ctx.inspectorTab === "queue" ? !o : true));
        setPanelKind("inspector");
      } else if (k === "f" && !e.repeat) {
        e.preventDefault();
        if (ctx.currentSong) setFullscreenOpen((o) => !o);
      } else if (e.key === "Escape") {
        if (ctx.ctxMenu) setCtxMenu(null);
        else if (ctx.fullscreenOpen) setFullscreenOpen(false);
      }
    };
    window.addEventListener("focus", onWindowFocus);
    window.addEventListener("keydown", onKeyDown);

    return () => {
      disposed = true;
      void unlistenPromise.then((u) => {
        if (disposed) u();
      });
      void unlistenConnectCmd.then((u) => {
        if (disposed) u();
      });
      void unlistenConnectTransfer.then((u) => {
        if (disposed) u();
      });
      void unlistenConnectYield.then((u) => {
        if (disposed) u();
      });
      window.removeEventListener("focus", onWindowFocus);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, []);
}
