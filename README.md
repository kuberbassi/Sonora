<p align="center">
  <img src="site/img/sonora-logo-current.png" alt="Sonora" width="128" height="128">
</p>

<h1 align="center">Sonora</h1>

<p align="center">
  Fast, ad-free music player built on a shared Rust core, Windows Tauri desktop client, and Kotlin Android app.
</p>

<p align="center">
  <a href="https://github.com/kuberbassi/Sonora/releases/latest"><img src="https://img.shields.io/github/v/release/kuberbassi/Sonora?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/Rust-Cargo%20%2B%20Tauri%20v2-orange" alt="Rust and Tauri v2">
  <img src="https://img.shields.io/badge/Android-Kotlin%20Compose-green" alt="Android Kotlin Compose">
</p>

---

## Platforms

- **Windows Desktop**: Native Rust workspace paired with a React + TypeScript Tauri v2 launcher (WASAPI playback, synced lyrics, Win32 taskbar controls, system tray, Connect, Backup v2, and Ed25519-verified auto-updates).
- **Android & Android TV**: Kotlin + Jetpack Compose universal APK (`:app`, `:core`, `:shared`) with `libsonora_core.so` JNI bridge, certificate-pinned release builds, offline downloads, live radio, podcasts, and Listen Together.
- **Web Player & Extension**: Standalone browser companion under `web/` deployed to GitHub Pages.

## Architecture

| Path | Stack | Role |
|---|---|---|
| `crates/sonora-core` | Rust | Shared runtime, queue/playback state, backup v2, sync, Connect/Together crypto, C ABI + JNI |
| `crates/sonora-audio-core`, `sonora-dsp`, `sonora-mix`, `sonora-spatial`, `sonora-wasapi` | Rust | Decode, resample, EQ/DSP, mixing, binaural spatial, and Windows WASAPI output |
| `crates/sonora-model`, `sonora-config`, `sonora-db`, `sonora-ytm` | Rust + SQLite | Domain models, settings, library DB, InnerTube, lyrics, Spotify matcher, podcasts, audiobooks |
| `launcher/` | Tauri v2 + React/TS | Windows desktop UI and Win32 platform adapters |
| `app/`, `core/`, `shared/` | Kotlin + Compose | Android UI, native media/platform adapters, and remaining Kotlin migration surface |
| `web/` | TypeScript + React + WXT | Browser player, extension, and Electron companion |
| `services/lossless-addon/` | JS Worker / Node | Optional self-hosted lossless add-on backend |

## Building

### Windows Desktop

Requirements: Rust (`cargo`), Node.js 22+, WebView2 Runtime.

```powershell
cd launcher
npm install
npm run build
cd ..
cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline
cargo test --workspace --offline --locked
```

### Android

Requirements: JDK 21, Android SDK 37, NDK 27.2.12479018, and Rust Android targets (plus TDLib artifacts; see [third_party/tdlib/README.md](third_party/tdlib/README.md)).

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-android-core.ps1
.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest --offline
.\gradlew.bat :app:assembleDebug --offline
```

## Releases & CI

Pushes to the `release` branch (outside docs-only paths) run `.github/workflows/release.yml`, which builds, tests, signs, and publishes both the universal Android APK and Windows x64 installers (`.exe`, `.msi`, portable) with `checksums-sha256.txt` and its Ed25519 signature (`keys/desktop-update-ed25519.pem`). Regular development pushes to `main` do not trigger release builds; when ready to deploy, push to both `main` and `release`. Manual workflows provide validation (`ci.yml`), signed test APKs (`preview.yml`), desktop-only rebuilds (`desktop-release.yml`), and web builds (`pages.yml`, `web-preview.yml`). See [docs/releases.md](docs/releases.md).

## Documentation

- [AGENTS.md](AGENTS.md) - repository rules and safety constraints
- [docs/tracker.md](docs/tracker.md) - live status, P0-P4 backlog, and changelog
- [docs/roadmap.md](docs/roadmap.md) - long-term engineering roadmap
- [docs/quality.md](docs/quality.md) - folder/script inventory, monolith split plan, style audit, and comment cleanup plan
- [docs/migration.md](docs/migration.md) - package-by-package Kotlin-to-Rust migration matrix and wave history
- [docs/releases.md](docs/releases.md) - release pipeline, signing, updater standard, and integration checklist

## Privacy

- Zero telemetry or hidden remote config polling (`telemetry_enabled = false`).
- Updates point strictly to `kuberbassi/Sonora` and verify SHA-256 + Ed25519 signatures.
- Optional integrations (Last.fm using only the 4 free-tier endpoints `auth.getToken`, `auth.getSession`, `track.updateNowPlaying`, and `track.scrobble`; ListenBrainz; Discord IPC; self-hosted add-ons) are user-controlled.

## License & Attribution

Licensed under the **GNU General Public License v3.0 (GPLv3)**. See [LICENSE](LICENSE) (kept verbatim per FSF terms).

Sonora is maintained by Kuber Bassi and incorporates open-source GPL-3.0 code derived from the OpenTune / InnerTune ecosystem; original upstream copyright and license terms remain preserved. Sonora is not affiliated with YouTube, Google, or Spotify.
