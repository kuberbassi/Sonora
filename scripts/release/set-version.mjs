#!/usr/bin/env node
// Stamps a 3-part semver version (X.Y.Z) across every Sonora version file.
// Usage: node scripts/release/set-version.mjs <X.Y.Z> [--dry-run] [--root <dir>]

import fs from "node:fs";
import path from "node:path";

const SEMVER_RE = /^(\d+)\.(\d+)\.(\d+)$/;

function computeVersionCode(major, minor, patch) {
  return major * 1_000_000 + minor * 1_000 + patch;
}

function replaceOnce(content, regex, replacer, label) {
  const next = content.replace(regex, replacer);
  if (next === content) {
    throw new Error(`Pattern not found while updating ${label}`);
  }
  return next;
}

function updateFile(root, relPath, transform, dryRun) {
  const fullPath = path.join(root, relPath);
  if (!fs.existsSync(fullPath)) {
    throw new Error(`Missing version file: ${relPath}`);
  }
  const before = fs.readFileSync(fullPath, "utf8");
  const after = transform(before);
  if (after === before) {
    console.log(`[unchanged] ${relPath}`);
    return;
  }
  if (dryRun) {
    console.log(`[dry-run]   would update ${relPath}`);
  } else {
    fs.writeFileSync(fullPath, after, "utf8");
    console.log(`[updated]   ${relPath}`);
  }
}

function main() {
  const args = process.argv.slice(2);
  if (args.length === 0 || args.includes("--help") || args.includes("-h")) {
    console.log("Usage: node scripts/release/set-version.mjs <X.Y.Z> [--dry-run] [--root <dir>]");
    process.exit(args.length === 0 ? 1 : 0);
  }
  const dryRun = args.includes("--dry-run");
  const rootIdx = args.indexOf("--root");
  const root = rootIdx >= 0 && args[rootIdx + 1] ? path.resolve(args[rootIdx + 1]) : process.cwd();
  const rawVersion = args.find((a, i) => !a.startsWith("-") && (rootIdx < 0 || i !== rootIdx + 1));
  const version = String(rawVersion || "").trim().replace(/^v/, "");
  const m = SEMVER_RE.exec(version);
  if (!m) {
    console.error(`Invalid version '${rawVersion}'. Expected strict 3-part semver X.Y.Z.`);
    process.exit(1);
  }
  const major = Number(m[1]);
  const minor = Number(m[2]);
  const patch = Number(m[3]);
  const versionCode = computeVersionCode(major, minor, patch);

  updateFile(
    root,
    "Cargo.toml",
    (s) => replaceOnce(s, /(\[workspace\.package\][\s\S]*?^version\s*=\s*)"[^"]+"/m, `$1"${version}"`, "Cargo.toml"),
    dryRun
  );

  updateFile(
    root,
    "launcher/src-tauri/Cargo.toml",
    (s) => replaceOnce(s, /(\[package\][\s\S]*?^version\s*=\s*)"[^"]+"/m, `$1"${version}"`, "launcher/src-tauri/Cargo.toml"),
    dryRun
  );

  updateFile(
    root,
    "launcher/src-tauri/tauri.conf.json",
    (s) => replaceOnce(s, /("version"\s*:\s*)"[^"]+"/, `$1"${version}"`, "launcher/src-tauri/tauri.conf.json"),
    dryRun
  );

  updateFile(
    root,
    "launcher/package.json",
    (s) => replaceOnce(s, /("version"\s*:\s*)"[^"]+"/, `$1"${version}"`, "launcher/package.json"),
    dryRun
  );

  const lockPath = path.join(root, "launcher", "package-lock.json");
  if (fs.existsSync(lockPath)) {
    updateFile(
      root,
      "launcher/package-lock.json",
      (s) => {
        const doc = JSON.parse(s);
        doc.version = version;
        if (doc.packages && doc.packages[""]) {
          doc.packages[""].version = version;
        }
        return JSON.stringify(doc, null, 2) + "\n";
      },
      dryRun
    );
  }

  const cargoLockPath = path.join(root, "Cargo.lock");
  if (fs.existsSync(cargoLockPath)) {
    updateFile(
      root,
      "Cargo.lock",
      (s) => {
        const wsMembers = [
          "sonora-audio-core",
          "sonora-config",
          "sonora-core",
          "sonora-db",
          "sonora-dsp",
          "sonora-launcher",
          "sonora-mix",
          "sonora-model",
          "sonora-spatial",
          "sonora-wasapi",
          "sonora-ytm",
        ];
        const eol = s.includes("\r\n") ? "\r\n" : "\n";
        let next = s;
        for (const name of wsMembers) {
          const re = new RegExp(`(\\[\\[package\\]\\]\\r?\\nname = "${name}"\\r?\\nversion = )"[^"]+"`, "g");
          next = next.replace(re, `$1"${version}"`);
        }
        return next.replace(/\r?\n/g, eol);
      },
      dryRun
    );
  }

  updateFile(
    root,
    "app/build.gradle.kts",
    (s) => {
      let next = replaceOnce(s, /(\bversionCode\s*=\s*)\d+/, `$1${versionCode}`, "app/build.gradle.kts versionCode");
      next = replaceOnce(next, /(\bversionName\s*=\s*)"[^"]+"/, `$1"${version}"`, "app/build.gradle.kts versionName");
      return next;
    },
    dryRun
  );

  const settingsPath = path.join(root, "launcher", "src", "components", "SettingsView.tsx");
  if (fs.existsSync(settingsPath)) {
    updateFile(
      root,
      "launcher/src/components/SettingsView.tsx",
      (s) => s.replace(/Sonora Desktop \d+\.\d+\.\d+/g, `Sonora Desktop ${version}`),
      dryRun
    );
  }

  console.log(`Target version: ${version} (Android versionCode=${versionCode})${dryRun ? " [dry-run]" : ""}`);
}

main();
