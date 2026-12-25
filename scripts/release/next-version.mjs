#!/usr/bin/env node
// Prints the next 3-part semver version (X.Y.Z) for Sonora.
// Usage: node scripts/release/next-version.mjs [patch|minor|major] [--json]
//
// Sonora reset its own version line to 0.5.0 while legacy upstream tags v1.0.1..v1.2.0
// remain in git history. We anchor on the current repo version in app/build.gradle.kts
// (or launcher/package.json / Cargo.toml) and advance from the higher of current version
// and tags sharing the same major series, skipping any colliding tag.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const SEMVER_RE = /^(\d+)\.(\d+)\.(\d+)$/;

function parseSemver(raw) {
  const cleaned = String(raw || "").trim().replace(/^v/, "");
  const m = SEMVER_RE.exec(cleaned);
  if (!m) return null;
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

function cmpSemver(a, b) {
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] - b[i];
  }
  return 0;
}

function fmtSemver(t) {
  return `${t[0]}.${t[1]}.${t[2]}`;
}

function readCurrentVersion(root) {
  const gradlePath = path.join(root, "app", "build.gradle.kts");
  if (fs.existsSync(gradlePath)) {
    const m = fs.readFileSync(gradlePath, "utf8").match(/versionName\s*=\s*"([^"]+)"/);
    const parsed = m && parseSemver(m[1]);
    if (parsed) return parsed;
  }
  const pkgPath = path.join(root, "launcher", "package.json");
  if (fs.existsSync(pkgPath)) {
    const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
    const parsed = parseSemver(pkg.version);
    if (parsed) return parsed;
  }
  const cargoPath = path.join(root, "Cargo.toml");
  if (fs.existsSync(cargoPath)) {
    const m = fs.readFileSync(cargoPath, "utf8").match(/\[workspace\.package\][\s\S]*?version\s*=\s*"([^"]+)"/);
    const parsed = m && parseSemver(m[1]);
    if (parsed) return parsed;
  }
  return [0, 5, 0];
}

function listAllTags(root) {
  try {
    const out = execFileSync("git", ["tag", "--list", "v*"], {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    });
    return out
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean);
  } catch {
    return [];
  }
}

function bumpTuple(base, bump) {
  const [maj, min, pat] = base;
  if (bump === "major") return [maj + 1, 0, 0];
  if (bump === "minor") return [maj, min + 1, 0];
  return [maj, min, pat + 1];
}

function main() {
  const args = process.argv.slice(2);
  if (args.includes("--help") || args.includes("-h")) {
    console.log("Usage: node scripts/release/next-version.mjs [patch|minor|major] [--json]");
    process.exit(0);
  }
  const asJson = args.includes("--json");
  const bump = args.find((a) => !a.startsWith("-")) || "patch";
  if (!["patch", "minor", "major"].includes(bump)) {
    console.error(`Invalid bump '${bump}'. Expected patch, minor, or major.`);
    process.exit(1);
  }

  const root = process.cwd();
  const current = readCurrentVersion(root);
  const allTags = listAllTags(root);
  const tagSet = new Set(allTags);

  // Only compare against tags in the same major line so legacy upstream v1.x tags
  // do not cause an unintended jump from 0.5.x to 1.2.x.
  let base = current;
  for (const tag of allTags) {
    const parsed = parseSemver(tag);
    if (!parsed) continue;
    if (parsed[0] === current[0] && cmpSemver(parsed, base) > 0) {
      base = parsed;
    }
  }

  let next = bumpTuple(base, bump);
  while (tagSet.has(`v${fmtSemver(next)}`)) {
    next = [next[0], next[1], next[2] + 1];
  }

  const version = fmtSemver(next);
  const tag = `v${version}`;
  if (asJson) {
    console.log(JSON.stringify({ current: fmtSemver(current), base: fmtSemver(base), version, tag, bump }));
  } else {
    console.log(version);
  }
}

main();
