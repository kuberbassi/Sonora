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

- **Windows Desktop**: Native Rust workspace (`sonora-model`, `sonora-config`, `sonora-db`, `sonora-ytm`) paired with a lightweight TypeScript + Tauri v2 desktop launcher featuring a phone-inspired Liquid Glass floating dock, Win32 taskbar preview controls, custom system tray integration, high-resolution artwork, clickable multi-artist credits, two-way YT Music history sync, and zero-key public Spotify playlist syncing.
- **Android**: Kotlin & Jetpack Compose universal APK (`:app`, `:core`, `:shared`).

---

## Architecture

| Module | Stack | Role |
|---|---|---|
| `crates/sonora-model` | Rust | Domain models (`Track`, `LyricLine`, artist parsing) |
| `crates/sonora-config` | Rust | Explicit local & self-hosted service configuration |
| `crates/sonora-db` | Rust + SQLite | Persistent library, plays, playlists, and Spotify sync links (`~/.sonora/library.db`) |
| `crates/sonora-ytm` | Rust | Direct Innertube (`WEB_REMIX`), 544px artwork upscaler, and public Spotify embed sync |
| `launcher/` | Tauri v2 + TypeScript + React | Desktop UI shell, Win32 taskbar toolbar (`ITaskbarList3`), and system tray |
| `app/`, `core/`, `shared/` | Kotlin + Jetpack Compose | Android application & shared core logic |

---

## Building

### Desktop (Windows)

Requirements: Rust (`cargo`), Node.js 22+, and WebView2 Runtime (built into Windows 11).

```powershell
cd launcher
npm install
npm run build
cd ..
cargo build -p sonora-launcher --release
# Output: target/release/sonora-launcher.exe
```

For hot-reload development:

```powershell
cd launcher
npm run tauri:dev
```

Run Rust workspace tests:

```powershell
cargo test --workspace
```

### Android

Requirements: JDK 17+ and Android SDK 37.

```powershell
./gradlew assembleDebug
./gradlew :shared:jvmTest :core:testDebugUnitTest
```

---

## Privacy & Independence

- Zero third-party telemetry or hidden remote config polling (`telemetry_enabled = false`, `remote_config_url = None` in `sonora-config`).
- Updates point strictly to `kuberbassi/Sonora`.
- Optional integrations (lyrics providers, self-hosted audio addons, Last.fm, Discord RPC) stay explicitly user-controlled.

---

## License

Licensed under the **GNU General Public License v3.0 (GPLv3)**. See [LICENSE](LICENSE).
