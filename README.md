<p align="center">
  <img src="site/img/sonora-logo-current.png" alt="Sonora" width="128" height="128">
</p>

<h1 align="center">Sonora</h1>

<p align="center">
  Fast, low-overhead music player built on a Rust core, TypeScript desktop launcher, and Kotlin Android app.
</p>

<p align="center">
  <a href="https://github.com/kuberbassi/Sonora/releases/latest"><img src="https://img.shields.io/github/v/release/kuberbassi/Sonora?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/Rust-Cargo%20%2B%20Tauri%20v2-orange" alt="Rust and Tauri v2">
  <img src="https://img.shields.io/badge/Android-Kotlin%20Compose-green" alt="Android Kotlin Compose">
</p>

---

## Platforms

- **Windows Desktop**: Native Rust workspace (`sonora-model`, `sonora-config`, `sonora-db`, `sonora-ytm`) paired with a lightweight TypeScript + Tauri v2 desktop launcher featuring a phone-inspired Liquid Glass floating dock, Win32 taskbar preview controls, custom system tray integration, high-resolution artwork, clickable multi-artist credits, YouTube Music history integration, and public Spotify playlist imports.
- **Android**: Kotlin and Jetpack Compose universal APK (`:app`, `:core`, `:shared`). The shared Rust backend migration is in progress; Android remains the feature benchmark.

---

## Architecture

| Module | Stack | Role |
|---|---|---|
| `crates/sonora-core` | Rust | Shared application runtime, C ABI, account history, library and Connect integration |
| `crates/sonora-audio-core`, `sonora-dsp`, `sonora-mix`, `sonora-spatial` | Rust | Audio processing, mixing and spatial audio components |
| `crates/sonora-model` | Rust | Domain models (`Track`, `LyricLine`, artist parsing) |
| `crates/sonora-config` | Rust | Explicit local & self-hosted service configuration |
| `crates/sonora-db` | Rust + SQLite | Persistent library, plays, playlists, and Spotify sync links (`~/.sonora/library.db`) |
| `crates/sonora-ytm` | Rust | Direct Innertube (`WEB_REMIX`), 544px artwork upscaler, and public Spotify embed sync |
| `launcher/` | Tauri v2 + TypeScript + React | Desktop UI shell, Win32 taskbar toolbar (`ITaskbarList3`), and system tray |
| `app/`, `core/`, `shared/` | Kotlin + Jetpack Compose | Android UI, platform integration and remaining Kotlin backend |

---

## Building

### Desktop (Windows)

Requirements: Rust (`cargo`), Node.js 22+, and WebView2 Runtime (built into Windows 11).

```powershell
cd launcher
npm install
npm run build
cd ..
cargo build -p sonora-launcher --release --offline --locked
# Output: target/release/sonora-launcher.exe
```

For hot-reload development:

```powershell
cd launcher
npm run tauri:dev
```

Run Rust workspace tests:

```powershell
cargo test --workspace --offline --locked
```

### Android

Requirements: JDK 21, Android SDK 37 and NDK 27.2.12479018. Install the Rust Android targets and prepare the pinned native dependencies described in [TDLib](third_party/tdlib/README.md).

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-android-core.ps1
.\gradlew.bat :app:assembleDebug
.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest
```

For local performance testing or daily development use, `.\gradlew.bat :app:assembleLocalPerformance --offline` builds a non-debuggable, R8-optimized APK signed with the development key. It uses the existing production optimization rules and can update a debug installation signed with the same certificate. Official release builds still use the release signing and native dependency checks.

---

## Development and release automation

Routine branch pushes do not start builds or publish releases. In GitHub Actions, run **CI** for validation, **Test APK (no release)** for a signed test artifact, and **Web preview** for the browser build. Run **Release** explicitly or push an intentional version tag to publish Android release APKs. The existing desktop and website release workflows handle subsequent publishing, with manual entry points for rebuilding an existing release or updating the website.

The shared backend and cross-device library/settings synchronization are still under development. Local Android data must be preserved during migration and testing. Use unit tests or a disposable test device for instrumentation.

---

## Privacy & Independence

- Zero third-party telemetry or hidden remote config polling (`telemetry_enabled = false`, `remote_config_url = None` in `sonora-config`).
- Updates point strictly to `kuberbassi/Sonora`.
- Optional integrations (lyrics providers, self-hosted audio addons, Last.fm, Discord RPC) stay explicitly user-controlled.

---

## License

Licensed under the **GNU General Public License v3.0 (GPLv3)**. See [LICENSE](LICENSE).
