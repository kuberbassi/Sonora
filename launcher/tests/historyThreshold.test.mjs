import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import ts from "typescript";

const source = await readFile(new URL("../src/audio/historyThreshold.ts", import.meta.url), "utf8");
const javascript = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ES2022 } }).outputText;
const { shouldReportYouTubePlay } = await import(`data:text/javascript;base64,${Buffer.from(javascript).toString("base64")}`);
const id = "abcdefghijk";

test("long tracks require 30 seconds actually heard", () => {
  assert.equal(shouldReportYouTubePlay(id, 5_000, 240_000), false);
  assert.equal(shouldReportYouTubePlay(id, 29_999, 240_000), false);
  assert.equal(shouldReportYouTubePlay(id, 30_000, 240_000), true);
});

test("short tracks require half their duration", () => {
  assert.equal(shouldReportYouTubePlay(id, 9_999, 20_000), false);
  assert.equal(shouldReportYouTubePlay(id, 10_000, 20_000), true);
});

test("unknown duration uses 30 seconds and non-YouTube identities are rejected", () => {
  assert.equal(shouldReportYouTubePlay(id, 29_999, NaN), false);
  assert.equal(shouldReportYouTubePlay(id, 30_000, 0), true);
  assert.equal(shouldReportYouTubePlay("local_track", 60_000, 180_000), false);
  assert.equal(shouldReportYouTubePlay(id, NaN, 180_000), false);
});
