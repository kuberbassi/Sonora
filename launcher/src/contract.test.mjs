import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import {
  CONTRACT_VERSION,
  CORE_ERROR_CODES,
  createEpochGuard,
  isRetryableErrorCode,
} from "./contract.ts";

const rustContractPath = path.resolve(
  import.meta.dirname,
  "../../crates/sonora-core/src/contract.rs",
);

test("TS contract version and error codes match RustCore contract.rs", () => {
  const rustSrc = fs.readFileSync(rustContractPath, "utf8");
  const versionMatch = rustSrc.match(/pub const CONTRACT_VERSION:\s*u32\s*=\s*(\d+);/);
  assert.ok(versionMatch, "CONTRACT_VERSION constant missing in contract.rs");
  assert.equal(CONTRACT_VERSION, Number(versionMatch[1]));

  const rustCodes = [...rustSrc.matchAll(/CoreErrorCode::[A-Za-z]+\s*=>\s*"([a-z_]+)"/g)].map(
    (m) => m[1],
  );
  assert.deepEqual([...CORE_ERROR_CODES], rustCodes);
});

test("Retryable error codes match Rust CoreErrorCode::is_retryable", () => {
  const retryable = CORE_ERROR_CODES.filter((c) => isRetryableErrorCode(c));
  assert.deepEqual(retryable, ["network", "rate_limited", "unavailable"]);
});

test("Epoch guard increases monotonically and rejects superseded epochs", () => {
  const guard = createEpochGuard();
  assert.equal(guard.isCurrent(0), false);
  const e1 = guard.next();
  assert.equal(guard.current(), e1);
  assert.equal(guard.isCurrent(e1), true);
  const e2 = guard.next();
  assert.equal(e2, e1 + 1);
  assert.equal(guard.isCurrent(e1), false);
  assert.equal(guard.isCurrent(e2), true);
  guard.reset();
  assert.equal(guard.isCurrent(e2), false);
});

test("Desktop Together room code constants match RustCore together.rs", () => {
  const togetherRs = fs.readFileSync(
    path.resolve(import.meta.dirname, "../../crates/sonora-core/src/together.rs"),
    "utf8",
  );
  const cryptoTs = fs.readFileSync(
    path.resolve(import.meta.dirname, "./together/crypto.ts"),
    "utf8",
  );
  const rsAlpha = togetherRs.match(/pub const ROOM_CODE_ALPHABET:\s*&str\s*=\s*"([^"]+)"/)?.[1];
  const rsLen = Number(togetherRs.match(/pub const ROOM_CODE_LEN:\s*usize\s*=\s*(\d+)/)?.[1]);
  const tsAlpha = cryptoTs.match(/export const ALPHABET\s*=\s*'([^']+)'/)?.[1];
  const tsLen = Number(cryptoTs.match(/export const CODE_LENGTH\s*=\s*(\d+)/)?.[1]);
  assert.ok(rsAlpha && tsAlpha);
  assert.equal(tsAlpha, rsAlpha);
  assert.equal(tsLen, rsLen);
  assert.equal(rsLen, 12);
});

test("Desktop EQ_PRESETS match Rust sonora-dsp GRAPHIC_EQ_PRESETS", () => {
  const eqRs = fs.readFileSync(
    path.resolve(import.meta.dirname, "../../crates/sonora-dsp/src/eq.rs"),
    "utf8",
  );
  const audioTs = fs.readFileSync(
    path.resolve(import.meta.dirname, "./audio/AudioEngine.ts"),
    "utf8",
  );
  const rsEntries = Object.fromEntries(
    [...eqRs.matchAll(/\("([^"]+)",\s*\[([^\]]+)\]\)/g)].map((m) => [
      m[1],
      m[2].split(",").map((n) => Number(n.trim())),
    ]),
  );
  const tsBlock = audioTs.match(/export const EQ_PRESETS:[^=]+=\s*\{([\s\S]*?)\};/)?.[1];
  assert.ok(tsBlock);
  const tsEntries = Object.fromEntries(
    [...tsBlock.matchAll(/(?:"([^"]+)"|([A-Za-z]+)):\s*\[([^\]]+)\]/g)].map((m) => [
      m[1] ?? m[2],
      m[3].split(",").map((n) => Number(n.trim())),
    ]),
  );
  assert.deepEqual(tsEntries, rsEntries);
});

test("Desktop historyThreshold matches canonical YouTube play threshold rules", async () => {
  const { shouldReportYouTubePlay } = await import("./audio/historyThreshold.ts");
  assert.equal(shouldReportYouTubePlay("dQw4w9WgXcQ", 30_000, 212_000), true);
  assert.equal(shouldReportYouTubePlay("dQw4w9WgXcQ", 29_999, 212_000), false);
  assert.equal(shouldReportYouTubePlay("dQw4w9WgXcQ", 10_000, 20_000), true);
  assert.equal(shouldReportYouTubePlay("dQw4w9WgXcQ", 9_999, 20_000), false);
  assert.equal(shouldReportYouTubePlay("dQw4w9WgXcQ", 30_000, 0), true);
  assert.equal(shouldReportYouTubePlay("local_12345", 60_000, 120_000), false);
  assert.equal(shouldReportYouTubePlay("too_short", 60_000, 120_000), false);
  assert.equal(shouldReportYouTubePlay("dQw4w9WgXcQ", -1, 120_000), false);
});

test("Every top-level RustCore ffi.rs action is wired in Android RustCore.kt", () => {
  const ffiRs = fs.readFileSync(
    path.resolve(import.meta.dirname, "../../crates/sonora-core/src/ffi.rs"),
    "utf8",
  );
  const rustCoreKt = fs.readFileSync(
    path.resolve(import.meta.dirname, "../../core/src/main/java/com/sonora/core/RustCore.kt"),
    "utf8",
  );
  const ffiActions = [...new Set([...ffiRs.matchAll(/^        "([a-z0-9_]+)" =>/gm)].map((m) => m[1]))].sort();
  const ktLiterals = new Set([...rustCoreKt.matchAll(/"([a-z0-9_]+)"/g)].map((m) => m[1]));
  const unwired = ffiActions.filter((action) => !ktLiterals.has(action));
  assert.deepEqual(unwired, [], `Unwired ffi.rs actions in RustCore.kt: ${unwired.join(", ")}`);
  assert.ok(ffiActions.length >= 135, `Expected >= 135 ffi actions, found ${ffiActions.length}`);
});

test("Desktop playbackSync reconciles PlayerSessionState and rejects stale epochs", async () => {
  const { reconcilePlayerSession } = await import("./state/playbackSync.ts");
  const local = {
    epoch: 5,
    isPlaying: true,
    isBuffering: false,
    currentSec: 42.2,
    durationSec: 200,
    error: null,
  };
  const stale = reconcilePlayerSession(local, {
    status: "Paused",
    epoch: 4,
    position_ms: 0,
    duration_ms: 180_000,
  });
  assert.deepEqual(stale, local);

  const driftSmall = reconcilePlayerSession(local, {
    status: "Playing",
    epoch: 5,
    position_ms: 42_900,
    duration_ms: 200_000,
  });
  assert.equal(driftSmall.currentSec, 42.2);

  const nextTrack = reconcilePlayerSession(local, {
    status: "Buffering",
    epoch: 6,
    position_ms: 0,
    duration_ms: 180_000,
  });
  assert.equal(nextTrack.epoch, 6);
  assert.equal(nextTrack.isBuffering, true);
  assert.equal(nextTrack.isPlaying, false);
  assert.equal(nextTrack.durationSec, 180);
  assert.equal(nextTrack.currentSec, 0);
});

test("Desktop api.ts exposes every core_* playback Tauri command", () => {
  const libRs = fs.readFileSync(
    path.resolve(import.meta.dirname, "../src-tauri/src/lib.rs"),
    "utf8",
  );
  const apiTs = fs.readFileSync(path.resolve(import.meta.dirname, "./api.ts"), "utf8");
  const coreCmds = [...new Set([...libRs.matchAll(/^\s+(core_[a-z0-9_]+),/gm)].map((m) => m[1]))].sort();
  assert.ok(coreCmds.length >= 19, `Expected >= 19 core_* commands, got ${coreCmds.length}`);
  const missing = coreCmds.filter((cmd) => !apiTs.includes(`"${cmd}"`));
  assert.deepEqual(missing, [], `core_* commands missing in api.ts: ${missing.join(", ")}`);
});

test("Desktop queue projection, stale snapshot rejection, and sleep timer helpers are deterministic", async () => {
  const {
    fromRustRepeatMode,
    toRustRepeatMode,
    peekNextQueueIndex,
    reconcileQueueSnapshot,
    sleepTimerEndsAtMs,
  } = await import("./state/playbackSync.ts");

  assert.equal(fromRustRepeatMode("Off"), "off");
  assert.equal(fromRustRepeatMode("All"), "all");
  assert.equal(fromRustRepeatMode("One"), "one");
  assert.equal(toRustRepeatMode("off"), "Off");
  assert.equal(toRustRepeatMode("all"), "All");
  assert.equal(toRustRepeatMode("one"), "One");

  assert.equal(sleepTimerEndsAtMs({ kind: "Off" }), null);
  assert.equal(sleepTimerEndsAtMs({ kind: "EndOfTrack" }), null);
  assert.equal(
    sleepTimerEndsAtMs({ kind: "UntilEpochMs", ends_at_ms: 999_000, started_at_ms: 100_000 }),
    999_000,
  );

  assert.deepEqual(peekNextQueueIndex({ queueLen: 3, queueIndex: 0, repeatMode: "off" }), { nextIdx: 1 });
  assert.equal(peekNextQueueIndex({ queueLen: 3, queueIndex: 2, repeatMode: "off" }), null);
  assert.deepEqual(peekNextQueueIndex({ queueLen: 3, queueIndex: 2, repeatMode: "all" }), { nextIdx: 0 });
  assert.equal(peekNextQueueIndex({ queueLen: 3, queueIndex: 0, repeatMode: "one" }), null);

  const mkSnap = (epoch, revision, ids, curIdx = 0, repeat = "All", shuffle = "On") => ({
    items: ids.map((id, i) => ({
      queue_item_id: 100 + i,
      track: { id, title: id, artist: "A", is_explicit: false },
      tier: id.startsWith("ap") ? "Autoplay" : "Context",
      smart_shuffle: false,
    })),
    current_index: curIdx,
    repeat,
    shuffle_mode: shuffle,
    smart_available: false,
    origin_playlist_id: null,
    kept_smart_ids: [],
    epoch,
    revision,
  });

  const cursor = { epoch: 5, revision: 12 };
  // Stale lower epoch rejected
  assert.equal(reconcileQueueSnapshot(cursor, mkSnap(4, 99, ["a"])), null);
  // Stale lower revision inside same epoch rejected
  assert.equal(reconcileQueueSnapshot(cursor, mkSnap(5, 11, ["a"])), null);
  // Newer revision inside same epoch accepted
  const updated = reconcileQueueSnapshot(cursor, mkSnap(5, 13, ["a", "ap1"], 1));
  assert.ok(updated);
  assert.equal(updated.epoch, 5);
  assert.equal(updated.revision, 13);
  assert.equal(updated.currentIndex, 1);
  assert.equal(updated.repeatMode, "all");
  assert.equal(updated.shuffled, true);
  assert.equal(updated.tracks[0].queue_item_id, 100);
  assert.equal(updated.autoplayIds.has("ap1"), true);
  assert.equal(updated.autoplayIds.has("a"), false);
  // Higher epoch accepted even with lower revision
  assert.ok(reconcileQueueSnapshot(cursor, mkSnap(6, 1, ["b"])));
});

test("App.tsx delegates queue/session ownership to RustCore with no competing local state", () => {
  const appTsx = fs.readFileSync(path.resolve(import.meta.dirname, "./App.tsx"), "utf8");
  for (const forbidden of [
    "sessionBackStackRef",
    "unshuffledUpcomingRef",
    "playNextItemsRef",
    "fisherYates",
    "identifyQueueTracks",
    "computeNextQueueTarget",
    "replaceQueue(",
    "playbackEpochRef.current +=",
  ]) {
    assert.equal(appTsx.includes(forbidden), false, `Forbidden competing state owner in App.tsx: ${forbidden}`);
  }
  for (const setter of ["setQueue(", "setQueueIndex(", "setRepeatMode(", "setShuffled("]) {
    const count = appTsx.split(setter).length - 1;
    assert.equal(count, 1, `Expected ${setter} only inside applyCoreQueueSnapshot, found ${count}`);
  }
});

test("Desktop effective-volume policy satisfies mute, slider, remote, and restart invariants", async () => {
  const {
    applyRemoteConnectVolume,
    applySliderVolume,
    applyToggleMute,
    effectiveVolume01,
    effectiveVolumePct,
    fromConfigVolume,
    isEffectivelyMuted,
  } = await import("./audio/volumePolicy.ts");

  // 1. Default hydration and persisted zero volume / muted state.
  const def = fromConfigVolume({});
  assert.equal(def.volume, 80);
  assert.equal(def.muted, false);
  const zero = fromConfigVolume({ volume_pct: 0, muted: false });
  assert.equal(zero.volume, 0);
  assert.equal(effectiveVolume01(zero), 0);
  assert.equal(isEffectivelyMuted(zero), true);
  const savedMuted = fromConfigVolume({ volume_pct: 42, muted: true });
  assert.equal(savedMuted.volume, 42);
  assert.equal(savedMuted.muted, true);
  assert.equal(effectiveVolume01(savedMuted), 0);

  // 2. Muting produces 0 effective volume; unmuting restores last non-zero volume.
  const mutedState = applyToggleMute({ volume: 65, muted: false, preMuteVolume: 65 });
  assert.equal(mutedState.muted, true);
  assert.equal(effectiveVolumePct(mutedState), 0);
  assert.equal(mutedState.volume, 65);
  const unmuted = applyToggleMute(mutedState);
  assert.equal(unmuted.muted, false);
  assert.equal(unmuted.volume, 65);
  assert.equal(effectiveVolume01(unmuted), 0.65);

  // 3. Slider adjustment while muted updates target without unmuting.
  const adjustedWhileMuted = applySliderVolume(mutedState, 30);
  assert.equal(adjustedWhileMuted.muted, true);
  assert.equal(adjustedWhileMuted.volume, 30);
  assert.equal(effectiveVolume01(adjustedWhileMuted), 0);
  assert.equal(effectiveVolumePct(applyToggleMute(adjustedWhileMuted)), 30);

  // 4. Remote Connect volume never overrides local mute.
  const remoteWhileMuted = applyRemoteConnectVolume(adjustedWhileMuted, 77);
  assert.equal(remoteWhileMuted.muted, true);
  assert.equal(remoteWhileMuted.volume, 77);
  assert.equal(effectiveVolume01(remoteWhileMuted), 0);

  // 5. Unmuting from saved zero volume restores fallback non-zero level.
  const unmutedFromZero = applyToggleMute({ volume: 0, muted: false, preMuteVolume: 55 });
  assert.equal(unmutedFromZero.muted, false);
  assert.equal(unmutedFromZero.volume, 55);
  assert.equal(effectiveVolumePct(unmutedFromZero), 55);
});

test("SMTC play/pause, tray clean shutdown, and App.tsx togglePlay avoid stale state flips", () => {
  const smtcRs = fs.readFileSync(
    path.resolve(import.meta.dirname, "../src-tauri/src/smtc.rs"),
    "utf8",
  );
  assert.match(smtcRs, /SystemMediaTransportControlsButton::Play\s*=>\s*Some\("play"\)/);
  assert.match(smtcRs, /SystemMediaTransportControlsButton::Pause\s*=>\s*Some\("pause"\)/);

  const libRs = fs.readFileSync(
    path.resolve(import.meta.dirname, "../src-tauri/src/lib.rs"),
    "utf8",
  );
  const trayRs = fs.readFileSync(
    path.resolve(import.meta.dirname, "../src-tauri/src/tray.rs"),
    "utf8",
  );
  assert.ok(libRs.includes("pub fn shutdown_cleanly("));
  assert.ok(trayRs.includes("crate::shutdown_cleanly(app);"));

  const appTsx = fs.readFileSync(path.resolve(import.meta.dirname, "./App.tsx"), "utf8");
  const shortcutsTs = fs.readFileSync(path.resolve(import.meta.dirname, "./hooks/useShortcuts.ts"), "utf8");
  assert.ok(appTsx.includes("const nextPlaying = !playingRef.current;"));
  assert.match(shortcutsTs, /case "play":\s+if \(!playingRef\.current\) ctx\.togglePlay\(\);/);
  assert.match(shortcutsTs, /case "pause":\s+if \(playingRef\.current\) ctx\.togglePlay\(\);/);
  // Sleep timer must disarm audioReadyRef immediately on expiry so Repeat One cannot restart during fade-out.
  assert.ok(appTsx.includes("audioReadyRef.current = false;\r\n        playingRef.current = false;") || appTsx.includes("audioReadyRef.current = false;\n        playingRef.current = false;"));
});

test("Playback recovery policy classifies errors and bounds retries with healthy reset", async () => {
  const {
    classifyPlaybackFailure,
    createRecoveryState,
    nextRecoveryAction,
    recordHealthyPlaybackProgress,
  } = await import("./audio/recoveryPolicy.ts");

  assert.equal(classifyPlaybackFailure("HTTP 403 Forbidden"), "expired_url");
  assert.equal(classifyPlaybackFailure("network timeout"), "transient");
  assert.equal(classifyPlaybackFailure("Video unavailable in your country"), "permanent");
  assert.equal(classifyPlaybackFailure("stream ended", true), "expired_url");

  // Permanent failures never retry.
  const perm = nextRecoveryAction(createRecoveryState("v1"), "v1", "Video unavailable");
  assert.equal(perm.shouldRetry, false);
  assert.equal(perm.kind, "permanent");

  // Expired signed URL refreshes at most twice with bounded backoff.
  let st = createRecoveryState("v2");
  const e1 = nextRecoveryAction(st, "v2", "403 expired");
  assert.equal(e1.shouldRetry, true);
  assert.equal(e1.delayMs, 400);
  const e2 = nextRecoveryAction(e1.nextState, "v2", "403 expired");
  assert.equal(e2.shouldRetry, true);
  assert.equal(e2.delayMs, 1500);
  const e3 = nextRecoveryAction(e2.nextState, "v2", "403 expired");
  assert.equal(e3.shouldRetry, false);

  // Healthy advancing playback for 15s resets retry budget cleanly.
  st = e2.nextState;
  for (let i = 0; i < 6; i += 1) {
    st = recordHealthyPlaybackProgress(st, "v2", 2500);
  }
  assert.equal(st.expiredAttempts, 0);
  assert.equal(nextRecoveryAction(st, "v2", "403 expired").shouldRetry, true);

  // Transient errors stop after 3 attempts; live streams stop after 5 reconnects.
  let tr = createRecoveryState("v3");
  for (let i = 0; i < 3; i += 1) {
    const d = nextRecoveryAction(tr, "v3", "connection reset");
    assert.equal(d.shouldRetry, true);
    tr = d.nextState;
  }
  assert.equal(nextRecoveryAction(tr, "v3", "connection reset").shouldRetry, false);

  let live = createRecoveryState("live1");
  for (let i = 0; i < 5; i += 1) {
    const d = nextRecoveryAction(live, "live1", "live stream ended", { isLive: true });
    assert.equal(d.shouldRetry, true);
    live = d.nextState;
  }
  assert.equal(nextRecoveryAction(live, "live1", "live stream ended", { isLive: true }).shouldRetry, false);
});

test("Desktop Space-bar focus, tray restore, MediaSession, and BeautifulLyrics EOF safeguards", () => {
  const appTsx = fs.readFileSync(path.resolve(import.meta.dirname, "./App.tsx"), "utf8");
  const shortcutsTs = fs.readFileSync(path.resolve(import.meta.dirname, "./hooks/useShortcuts.ts"), "utf8");
  const topBarTsx = fs.readFileSync(path.resolve(import.meta.dirname, "./components/TopBar.tsx"), "utf8");
  const trayRs = fs.readFileSync(path.resolve(import.meta.dirname, "../src-tauri/src/tray.rs"), "utf8");
  const lyricsTsx = fs.readFileSync(path.resolve(import.meta.dirname, "./components/BeautifulLyrics.tsx"), "utf8");

  // Window control buttons blur on click and on focus restore so Space never re-minimizes.
  assert.ok(topBarTsx.includes("e.currentTarget.blur();\n              onMinimize();") ||
    topBarTsx.includes("e.currentTarget.blur();\r\n              onMinimize();"));
  assert.ok(appTsx.includes("onMinimize={() => void appWindow.minimize()}"));
  assert.ok(shortcutsTs.includes('active?.closest(".win-btn, .mac-dot")'));
  // Auto-repeat Space must not flip playback repeatedly.
  assert.ok(shortcutsTs.includes("if (!e.repeat) ctx.togglePlay();"));
  // Dedicated MediaSession play/pause never blindly toggle.
  assert.ok(shortcutsTs.includes('setActionHandler("play", () => {\n        if (!playingRef.current) shortcutCtxRef.current.togglePlay();') ||
    shortcutsTs.includes('setActionHandler("play", () => {\r\n        if (!playingRef.current) shortcutCtxRef.current.togglePlay();'));
  assert.ok(shortcutsTs.includes('setActionHandler("pause", () => {\n        if (playingRef.current) shortcutCtxRef.current.togglePlay();') ||
    shortcutsTs.includes('setActionHandler("pause", () => {\r\n        if (playingRef.current) shortcutCtxRef.current.togglePlay();'));
  // Keydown + Tauri listener effect runs once on mount (zero per-tick teardown).
  assert.ok(shortcutsTs.includes("window.addEventListener(\"focus\", onWindowFocus);"));
  // Tray restores minimized windows instead of hiding them.
  assert.ok(trayRs.includes("let _ = win.unminimize();"));
  assert.ok(trayRs.includes("should_hide_on_tray_click(visible, minimized)"));

  // BeautifulLyrics defaults to original provider script and clears active highlight at EOF / track change.
  assert.ok(lyricsTsx.includes('localStorage.getItem("sonora:lyrics-translation") ?? ""'));
  assert.ok(!lyricsTsx.includes('fallbackMs < 12_000'));
  assert.ok(lyricsTsx.includes("const activeIndex = atTrackEnd ? -1 : lo - 1;"));
  assert.ok(lyricsTsx.includes("lastTrackKeyRef.current !== trackKey"));
});
