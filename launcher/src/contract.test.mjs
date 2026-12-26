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
  assert.ok(coreCmds.length >= 8, `Expected >= 8 core_* commands, got ${coreCmds.length}`);
  const missing = coreCmds.filter((cmd) => !apiTs.includes(`"${cmd}"`));
  assert.deepEqual(missing, [], `core_* commands missing in api.ts: ${missing.join(", ")}`);
});
