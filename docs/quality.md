# Sonora Engineering Quality, Cleanup & Architecture Audit

**Audited:** 2026-12-27 +0530
**Scope:** Full workspace layout, `kuberbassi/` cleanup, `.agents/skills/` standardization, unused folder/script inventory, remaining Kotlin-to-Rust backend migration, monolith decomposition, centralized styles/colors/fonts/components, and an evidence-backed code quality assessment.
**Companion docs:**
- Package-by-package Rust migration status: [migration.md](migration.md)
- Live tracker & rules: [tracker.md](tracker.md), [roadmap.md](roadmap.md), [../AGENTS.md](../AGENTS.md)
- Release pipeline & signing standard: [releases.md](releases.md)

---

## 1. Cleanup & Organization Executed (`kuberbassi/` Removed)

The untracked `kuberbassi/` scratch folder (~128 MB) was verified to contain zero keys, keystores, `.env` files, or source references (`git grep`), then removed after preserving useful artifacts:

### Preserved & Promoted
- **Key findings consolidated into this doc** (superseded Dec 18-19 snapshots `SETTINGS_AUDIO_AUDIT.md`, `SETTINGS_INVENTORY.md`, and `SYNC_HANDOFF.md` were later removed during the outdated-docs cleanup pass below so only live documentation remains).
- **15 curated workspace skills promoted to `.agents/skills/`:**
  - Cataloged in [../.agents/skills/README.md](../.agents/skills/README.md).
  - Includes Sonora's own `rust-audio-core` skill plus 14 focused Rust/Android/Compose/architecture skills.
  - Note: `.agents/` is Antigravity's standard workspace discovery path and is locally excluded via `.git/info/exclude`.

### Removed Trash (~128 MB)
- `kuberbassi/installer-4b7e1c27/` (47.79 MB stale Dec 23 launcher executable + bundle)
- `kuberbassi/shots/` (77.48 MB old screenshots and Perfetto traces)
- `kuberbassi/edge-tmp/` (browser Crashpad temporary directory)
- `kuberbassi/compare.html`, `live_launcher_shot.png`, `logo_curves.json`, `logo_mask_512.txt` (Dec 13 logo tracing scratch files)
- `kuberbassi/spotify-match-{candidate,source,video}-audit.json` (2.71 MB stale Dec 22 audit dumps)
- `kuberbassi/Guide-KB.md` (superseded `justshivv/Opentune` Kotlin-Multiplatform `:desktop` guide; unrelated to Sonora's Rust/Tauri desktop launcher)
- `kuberbassi/skills-lock.json` and 61 duplicated/irrelevant skills (21 already in `~/.gemini/config/skills/`, 40 unrelated domains or generic Rust tutorial modules)

Note: `kuberbassi/` remains listed in `.gitignore` as a guardrail against accidentally re-adding scratch folders.

---

## 2. Folder, Fastlane & Script Inventory

### Top-Level Folders
| Folder | Tracked Files | Build/CI Refs | Purpose | Verdict |
|---|---:|---:|---|---|
| `app/` | 851 | Active | Android Jetpack Compose UI & platform adapters | Active (core app) |
| `core/` | 670 | Active | Legacy Android Kotlin backend + `RustCore.kt` JNI bridge | Active (shrinking toward Rust) |
| `crates/` | 78 | Active | Authoritative shared Rust backend (10 crates) | Active (core backend) |
| `launcher/` | 102 | Active | Windows Tauri v2 desktop client (React/TS + Rust adapter) | Active (core app) |
| `web/` | 412 | 5 | Web player (`web/app`), Electron desktop (`web/desktop`), browser extension (`web/extension`), patches/scripts | Active (separate web surface) |
| `site/` | 88 | 6 | Marketing/docs website deployed by `pages.yml` | Active |
| `services/` | 25 | 2 | Cloudflare Worker/server lossless add-on backend (`services/lossless-addon`) | Active (optional server component) |
| `shared/` | 12 | 5 | Small Kotlin Multiplatform shared module (`:shared:jvmTest`) | Active |
| `third_party/` | 11 | 6 | Build scripts/licenses for TDLib, FFmpeg Dolby, Outfit, DM Sans | Active |
| `docs/` | 5 | Reference | `tracker.md`, `roadmap.md`, `migration.md`, `releases.md`, `quality.md`, plus `brand/` SVGs | Active |
| `scripts/` | 20 | Active | Build, release, i18n, regex, and verification helpers | Mixed (see table below) |
| `keys/` | 1 | 3 | Committed public Ed25519 verification key (`desktop-update-ed25519.pem`) | Active (required in Git) |
| `gradle/` | 2 | 10 | Gradle wrapper jar/properties | Active |
| `.github/` | 7 | CI | Workflows: `release.yml`, `desktop-release.yml`, `preview.yml`, `ci.yml`, `pages.yml`, `tdlib.yml`, `web-preview.yml` | Active |
| `fastlane/` | 5 | 2 | **Store/F-Droid metadata and per-`versionCode` changelogs** | **KEEP (used, not dead)** |

### What Is `fastlane/` and Are We Using It?
**Fastlane** is an open-source mobile release automation convention. Even when you do not run the `fastlane` CLI, Android app stores (especially F-Droid and IzzyOnDroid) and build scripts expect its standard `fastlane/metadata/android/en-US/` directory layout for app title, descriptions, icon, and numbered changelogs (`changelogs/<versionCode>.txt`).

**Yes, Sonora uses it in two places:**
1. `app/build.gradle.kts:27` reads `fastlane/metadata/android/en-US/changelogs/$versionCode.txt`.
2. `.github/workflows/pages.yml:65` reads the same changelog file when deploying the website.

Only `changelogs/1.txt` currently exists (436 B), so if you want per-release website/APK changelogs to stay current, add numbered changelog files matching `versionCode` (or leave `fastlane/` untouched as the lightweight 5-file metadata source it already is).

### `scripts/` Inventory (Used vs Manual/Unreferenced)
| Script | Ref Count | Status | Purpose |
|---|---:|---|---|
| `scripts/build-android-core.ps1` | 5 | Active | Windows PowerShell NDK build of `libsonora_core.so` (note: line 2 has a hardcoded default `<USER_HOME>` NDK path; prefer `$env:ANDROID_NDK_HOME` fallback) |
| `scripts/build-android-core.sh` | 4 | Active (CI) | Linux/CI NDK build used by `release.yml` and `preview.yml` |
| `scripts/release/next-version.mjs` | 5 | Active (CI) | Semver calculation for `release.yml` |
| `scripts/release/set-version.mjs` | 5 | Active (CI) | Version stamping across 6 files |
| `scripts/release/sign-update-sums.sh` | 4 | Active (CI) | Ed25519 detached signature generation for desktop checksums |
| `scripts/release/new-desktop-update-key.sh` | 1 | Manual (rare) | Generates a new Ed25519 key pair for deliberate key rotation only |
| `scripts/check-social-preview.py` | 1 | Active (CI) | Validates OpenGraph card locally/deployed in `pages.yml` |
| `scripts/stamp-site-assets.py` | 1 | Active (CI) | Adds content hashes to website CSS/JS URLs in `pages.yml` |
| `scripts/check-app-controls.py` | 0 | Manual tool | Tests the VPS add-on control server with a temporary DB |
| `scripts/check-room-invite.py` | 0 | Manual tool | Playwright check for mobile room-invite layout |
| `scripts/check-spotify-callback.cjs` | 0 | Manual test | Node test for Spotify callback handling |
| `scripts/check-website.py` | 0 | Manual tool | Local Playwright browser regression checks for `site/` |
| `scripts/probe-audio-addons.py` | 0 | Manual probe | Read-only add-on protocol probe |
| `scripts/android-regex/{check.sh,extract.py,icu_check.c}` | 0 | Manual audit | Checks Kotlin regex literals against Android 9's ICU 60 engine |
| `scripts/i18n/{extract.py,keys.json,kt_strings.py,merge.py}` | 0 | Manual workflow | Extracts and merges UI translation strings (`124 KB` `keys.json`) |

All 0-ref scripts are legitimate manual developer/maintainer utilities, not broken code. Grouping manual verification scripts under `scripts/checks/` later is optional.

### Local Generated Build Caches (Disk Usage, Untracked)
| Directory | Size | Notes |
|---|---:|---|
| `target/debug/` | **46,125.4 MB (45.0 GB)** | Largest disk hog; stale incremental debug artifacts |
| `target/release/` | 4,200.9 MB (4.1 GB) | Contains `sonora-launcher.exe` |
| `target/{aarch64,x86_64,armv7}-linux-android*` | 3,167.2 MB (3.1 GB) | Cross-compiled Android Rust core |
| `app/build/` | 2,461.8 MB (2.4 GB) | Gradle Android outputs |
| `core/build/` | 661.6 MB | Gradle core outputs |
| `build/` | 201.9 MB | Root Gradle build outputs |
| `.gradle/` | 70.5 MB | Local Gradle cache |

Running `Remove-Item target\debug -Recurse -Force` (when no Cargo process is running) reclaims ~45 GB without touching release binaries or source code. None of these directories were deleted automatically.

---

## 3. Remaining Kotlin Backend Code to Port to Rust

Full package-by-package mapping is maintained in [migration.md](migration.md). Current `core/src/main/java/com/sonora/` snapshot measured directly from source:

| Package | Files | Lines | Files Calling `RustCore` | Priority | Notes |
|---|---:|---:|---:|---|---|
| `playback` | 49 | 13,476 | 1 | Split native vs shared | Keep Media3/MediaSession/AudioFocus/foreground service native; move remaining queue/autoplay/sleep orchestration |
| `data/innertube` | 11 | 7,231 | 0 | High (Wave 7) | Primary remaining duplicate of `sonora-ytm`; cut over after live PoToken WebView + HLS device verification |
| `data` | 33 | 3,749 | 2 | High | Includes `MusicRepository.kt` and shared orchestration helpers |
| `data/lyrics` | 17 | 3,035 | 0 | High (Wave 6) | 12 Kotlin providers vs 4 Rust providers (+ YTM fallback) |
| `data/connect` | 10 | 2,818 | 4 | Medium | Crypto/guards migrated; relay transport & state machine remain |
| `data/library` | 13 | 2,758 | 1 | High | `LibraryDocument` restore still v1 (omits `folders`, `spotify_syncs`, `followed_artists`, `liked_timestamps`) |
| `data/lossless` | 12 | 2,253 | 0 | Medium | Add-on resolution/verification still independent from Rust |
| `data/reco` | 14 | 2,135 | 1 | Medium | Scoring logic still local alongside `sonora-ytm/src/reco.rs` |
| `playback/mix` | 5 | 1,992 | 0 | Medium | Analyzer overlaps `sonora-mix` |
| `data/telegram` | 14 | 1,945 | 1 | Low | Key validation migrated; TDLib JNI/cache remain |
| `data/together` | 7 | 1,944 | 1 | Medium | Voice framing/crypto migrated; session loop remains |
| `data/spotify` | 12 | 1,759 | 0 | High (Wave 6) | Pagination/strict matcher already strong in `sonora-ytm` |
| `data/settings` | 1 | 1,582 | 0 | Medium | `AppSettings.kt` overlaps `sonora-config` |
| `data/download` | 9 | 1,581 | 1 | Medium | Smart rules in Rust; orchestration/WorkManager in Kotlin |
| `data/history` | 14 | 1,405 | 1 | Medium | Merge delegated; Replay/Wrapped/DailyMixes remain duplicated |
| `data/covers` | 6 | 875 | 0 | Medium | Overlaps `sonora-ytm/src/covers.rs` |
| `data/metadata` | 8 | 773 | 0 | Medium | Deezer/Apple/MusicBrainz helpers overlap `sonora-ytm` |
| `data/radio` | 2 | 453 | 0 | Low | `fetch_radio_stations` already in Rust |
| `data/config` | 2 | 255 | 0 | Low | Remote flags/config not yet unified in `sonora-config` |
| `playback/dsp` | 4 | 1,204 | 0 | **Protected** | Contains **`AudioDsp.kt` (do not modify)** |

**Already cleanly migrated (or platform-native):** `audiobooks`, `autoeq`, `comments`, `podcasts`, `subsonic`, `links`, `lastfm` (now strictly 4 free endpoints on both platforms), `listenbrainz`, `sponsorblock`, `discord`, `cast`, `potoken`, `i18n`, `tips`.

---

## 4. Monolith Files & Decomposition Plan

Measured across **1,101 production source files** (excluding tests, build dirs, `target/`, `node_modules/`, `i18n/`):
- **46 files >= 1,000 lines**
- **124 files >= 500 lines**

### Top 25 Largest Production Files & Split Targets
| Lines | File | Recommended Module Split |
|---:|---|---|
| 11,056 | `launcher/src/styles.css` | Split into `styles/tokens.css`, `base.css`, `layout.css`, `player-dock.css`, `fullscreen.css`, `shelves.css`, `settings.css`, `lyrics.css`, `wrapped.css`, `modals.css`, `themes.css`; eliminate `!important` overrides (`503` today) |
| 8,724 | `launcher/src/App.tsx` | Extract `hooks/usePlaybackController.ts`, `hooks/useLibraryActions.ts`, `hooks/useShortcuts.ts`, `hooks/useSyncEvents.ts`, `hooks/useFullscreenState.ts`, `components/Sidebar.tsx`, `components/TopBar.tsx`, `components/PlayerDock.tsx`, `views/HomeView.tsx`, `views/LibraryView.tsx`, `views/SearchView.tsx` |
| 4,296 | `core/src/main/java/com/sonora/playback/PlaybackService.kt` | Separate `MediaSessionAdapter.kt`, `AudioFocusController.kt`, `NotificationBuilder.kt`, `QueueOrchestrator.kt` (backed by RustCore) |
| 3,609 | `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt` | Extract controls bar, artwork stage, top bar, gesture container, bottom sheets |
| 3,330 | `crates/sonora-core/src/runtime.rs` | Split by domain: `runtime/{library,playback,sync,backup,reco,history}.rs` |
| 2,926 | `crates/sonora-ytm/src/social.rs` | Split into `social/{spotify,lastfm,listenbrainz}.rs` |
| 2,810 | `crates/sonora-db/src/lib.rs` | Split into `schema.rs`, `playlists.rs`, `history.rs`, `settings.rs`, `backup.rs`, `spotify_links.rs` |
| 2,625 | `crates/sonora-ytm/src/lib.rs` | Split `browse.rs`, `search.rs`, `home.rs`, `artists.rs`, `radio.rs` |
| 2,573 | `core/src/main/java/com/sonora/data/innertube/StreamResolver.kt` | Retire incrementally into `sonora-ytm::stream` after device PoToken verification |
| 2,477 | `app/src/main/java/com/sonora/ui/library/LibraryHome.kt` | Split Home shelves vs Library tabs vs Mix cards |
| 2,415 | `app/src/main/java/com/sonora/ui/settings/SettingsScreen.kt` | Split per section (`AudioSettings`, `AppearanceSettings`, `AccountSettings`, `StorageBackupSettings`) |
| 2,409 | `app/src/main/java/com/sonora/ui/player/PlayerParts.kt` | Split transport controls, artwork header, queue preview, signal-path badges |
| 2,304 | `crates/sonora-ytm/src/stream.rs` | Split `clients.rs`, `formats.rs`, `live_hls.rs`, `addons.rs` |
| 2,297 | `crates/sonora-core/src/ffi.rs` | Split dispatch tables by domain (`ffi/{playback,library,integrations,sync,backup}.rs`) |
| 1,916 | `crates/sonora-ytm/src/lyrics.rs` | Split `parsers/{lrc,ttml,qrc}.rs`, `providers.rs`, `romanize.rs` |
| 1,902 | `core/src/main/java/com/sonora/data/innertube/InnertubeParser.kt` | Retire with `StreamResolver.kt` during Wave 7 |
| 1,868 | `launcher/src-tauri/src/integrations.rs` | Split `commands/{library,integrations,lyrics,audio,media,updates}.rs` |
| 1,852 | `crates/sonora-wasapi/src/engine.rs` | Split `device.rs`, `render_loop.rs`, `volume.rs`, `resample.rs` |
| 1,807 | `launcher/src/components/SubViews.tsx` | Split one view per file (`ArtistView`, `AlbumView`, `PlaylistView`, `RadioView`, `PodcastView`, `WrappedView`) |
| 1,766 | `crates/sonora-ytm/src/spotify_matcher.rs` | Split `normalize.rs`, `score.rs`, `fallback.rs` |
| 1,700 | `app/src/main/java/com/sonora/ui/browse/BrowseScreens.kt` | Split Artist, Album, Playlist, Charts screens |
| 1,662 | `crates/sonora-core/src/connect_session.rs` | Split `state.rs`, `commands.rs`, `transport.rs` |
| 1,662 | `core/src/main/java/com/sonora/data/innertube/Innertube.kt` | Retire with Wave 7 |
| 1,581 | `core/src/main/java/com/sonora/data/settings/AppSettings.kt` | Group schema models vs migration logic vs SharedPreferences adapter |
| 1,563 | `app/src/main/java/com/sonora/ui/BottomChrome.kt` | Split mini-player, bottom nav bar, dock lens effects |

Note on `launcher/src/App.tsx`: it currently holds **118 `useState`**, **37 `useEffect`**, **68 `useRef`**, **46 `useCallback`**, and **10 `useMemo`** hooks inside one file. Splitting state into domain hooks is the single highest-impact maintainability improvement in the entire repository.

---

## 5. Centralized Styles, Colors, Fonts & Reusable Components Audit

### Hardcoded Colors Outside Theme / Token Files
- **TypeScript & CSS (`launcher/src/`, `web/`):** **1,678 occurrences across 54 files**
  - `launcher/src/styles.css`: **1,297** (`505` hex + `795` `rgba()`, alongside **`503` `!important`**, vs only `100` CSS custom property definitions and `910` `var(--...)` uses)
  - `web/app/src/styles/sonora.css`: 157
  - `launcher/src/components/SubViews.tsx`: 30
  - `web/app/src/pages/SettingsPage.tsx`: 29
  - `web/extension/entrypoints/popup/style.css`: 18
  - `web/app/src/pages/ArtistPage.tsx`: 13
  - `launcher/src/components/ShelfCard.tsx`: 12
  - `web/app/src/state/appearance.ts`: 11
  - `launcher/src/components/Aurora.tsx`: 8
  - `launcher/src/components/RubberSegment.css`: 7
- **Android Kotlin (`app/src/main/`, `core/src/main/`):** **94 `Color(0x...)` calls across 33 files outside `ui/theme/`**
  - `PlayerParts.kt`: 13
  - `PlayerDesigns.kt`: 7
  - `BottomChrome.kt`: 6
  - `AutomixView.kt`: 5
  - `ConnectionBanner.kt`: 5
  - `AccountCards.kt`: 4, `SongSheets.kt`: 4, `LibraryHome.kt`: 4

### Fonts & Typography Declarations
- **38 `font-family`/`fontFamily`/`FontFamily(` declarations across 13 files** (`styles.css`: 10, `FontSettingsSheet.kt`: 8, `Theme.kt`: 5, `AppText.kt`: 5, plus 9 scattered UI files including `TogetherScreen.kt`, `WrappedSlides.kt`, `LyricsView.kt`, `LandscapePlayer.kt`).
- **Font assets in repo:**
  - `app/src/main/res/font/outfit_variable.ttf` (110,884 B)
  - `launcher/public/fonts/Outfit-Variable.ttf` (110,884 B, exact duplicate of Android asset)
  - `launcher/public/fonts/Geist-Variable.woff2` (56,800 B)
  - `site/assets/outfit.woff2` (45,176 B)
- Target: define one canonical language-neutral design-token source (e.g., `tokens/sonora.tokens.json`) feeding CSS variables (`styles/tokens.css`, `web/app/src/styles/tokens.css`) and Android `ui/theme/Tokens.kt` (surfaces, text roles, borders, prism accents, radii, spacing scale, type ramp).

### Reusable UI Components Check
- **Desktop (`launcher/src/components/`, 36 files):** Good foundation of reusable primitives (`TrackRow`, `ShelfCard`, `ShelfSection`, `CustomSelect`, `GlideSelect`, `ElasticSlider`, `FuseButton`, `HoldButton`, `SquishSwitch`, `SwipeToast`, `WarmTooltip`, `RubberSegment`, `CoverArt`, `PulseHeart`, `PageChrome`), **but** `SubViews.tsx` (1,807 lines) and `App.tsx` (8,724 lines) still inline many view-specific controls, modals, and duplicate styling rules.
- **Android (`app/src/main/java/com/sonora/ui/`):** Strong component directory (`AccountButton`, `ChoiceSheet`, `Glass`, `PageButtons`, `PlayerSheet`, `SongSelection`, `Theme.kt`, `AppText.kt`, `AppIcons.kt`), though `PlayerParts.kt` (2,409 lines) and `BottomChrome.kt` (1,563 lines) accumulate inline `Color(0x...)` and bespoke styling.
- **Web (`web/app/src/`):** Separate copies of `Toast`, `AccountButton`, `FavoriteButton`, `LyricsPanel`, `liquidGlass.ts`, `tokens.css` (297 lines). Intentional for standalone web bundling, though visual tokens should stay generated from a single source.

---

## 6. Honest Code Quality Assessment (vs "Older Devs" and "AI Code")

### Verdict in One Sentence
**Sonora is NOT "slop AI code" at its engineering core, and NOT cleanly modular either: it is a strong, surprisingly well-tested Rust + Android system wearing a heavily overgrown AI-accelerated UI/CSS shell.**

### What Actually Holds Up (Better Than Average)
1. **Production Rust safety:** Across 10 Rust crates, there are only **3 `.unwrap()` calls in non-test production code** (`crates/sonora-wasapi/src/engine.rs`: 2, `crates/sonora-core/src/queue.rs`: 1) compared with **476 in tests**. That is genuine production discipline.
2. **TypeScript type hygiene:** Only **5 `: any` / `as any`** occurrences across the TypeScript frontend.
3. **Testing density:** **54 Rust modules with `#[cfg(test)]`**, **492 Kotlin test files**, and **82 JS/TS test files**, including real integration tests (SQLite backup integrity, Ed25519 manifest tampering, Android cert pinning, protocol crypto, lyrics timing, matcher precision).
4. **Security & release engineering:** DPAPI secret storage, Ed25519 update signature verification, mandatory Android certificate SHA-256 pinning, atomic temp-file writes, pre-restore SQLite integrity checks, zero committed private keys.
5. **Clear architectural direction:** One authoritative Rust backend (`sonora-core`) replacing duplicated platform logic incrementally rather than rewriting everything blindly.

### Where AI-Speed Development Actually Hurt (Real Risks)
1. **Working-memory overload (cognitive load):**
   - Software-engineering psychology (Cowan's ~4-chunk working-memory limit, Miller's Law, and classic empirical code-comprehension research) shows humans debug by holding a small mental model of state transitions in active memory.
   - A file with **8,724 lines, 118 `useState`, 37 `useEffect`, and 68 `useRef`** (`App.tsx`) defeats human working memory completely: nobody can safely predict how editing effect #14 interacts with ref #52. That is the exact mechanism behind "fixed A, broke B" regressions (focus/Space-bar, hover overlays, stale async races).
2. **Change amplification & cascade debt:**
   - `launcher/src/styles.css` at **11,057 lines** with **503 `!important` flags** and **1,297 raw hex/`rgba()` values** is classic append-only patching: instead of finding and fixing the original rule or token, successive edits stacked stronger overrides at the bottom of the file. Every visual tweak gets slower and riskier.
3. **Duplicated sources of truth (mental-model splitting):**
   - Carrying `data/innertube`, `data/lyrics`, `data/spotify`, `data/settings`, and `data/library` in Kotlin *alongside* `crates/sonora-ytm` / `sonora-core` / `sonora-config` forces contributors to remember which platform owns which edge case.
4. **Silent-error / cancellation hazard in Kotlin:**
   - **779 `runCatching { ... }`** calls exist across Kotlin production files; a quick heuristic spotted **86 `suspend fun` blocks containing `runCatching` without a visible `CancellationException` rethrow**. Swallowing `CancellationException` breaks structured coroutine cancellation and can leave stale jobs running after screens close. (Each site needs inspection rather than blind search-and-replace.)
5. **Oversized review units (46 files >= 1,000 lines):**
   - Human code review effectiveness drops sharply once a file or diff exceeds ~300-400 lines. That matches why the "AI code feels unmaintainable" critique exists: AI can generate correct-in-isolation logic very quickly, yet **without strict decomposition gates, it compounds file size, CSS specificity, and state coupling faster than humans can refactor it.**

### How Sonora Compares to "Older Devs (No AI)" vs "Typical AI Code"
- **Where it beats typical AI output:** real Rust domain modeling, near-zero prod `.unwrap()`/`any`, 628 test files, cryptographic release hardening, honest error classification, and working cross-platform features most solo projects never ship.
- **Where it matches the worst AI critique:** append-only CSS (`503` `!important`), God components (`App.tsx` 8.7k lines, `PlaybackService.kt` 4.3k lines, `PlayerScreen.kt` 3.6k lines), `779` broad `runCatching` blocks, and dual Kotlin/Rust implementations still mid-migration.
- **Bottom line:** AI did **not** ruin Sonora's correctness or architecture; it accelerated **feature velocity past the repository's refactoring budget**. The cure is not rewriting Sonora from scratch. It is enforcing simple, mechanical guardrails and peeling off one small module per task.

---

## 7. Prioritized Practical Refactor Plan

1. **Quick wins (low risk, high relief):**
   - **Done (2026-12-27):** Reclaimed ~50.2 GiB (`53.9 GB`) by removing stale `target/debug/` cache.
   - **Done (2026-12-27):** Replaced the hardcoded default NDK path in `scripts/build-android-core.ps1` with `$env:ANDROID_NDK_HOME` / `$env:ANDROID_NDK_ROOT` / `$env:ANDROID_HOME` / `$env:LOCALAPPDATA` fallback.
   - **Done (2026-12-27):** Eliminated the last 3 non-test `.unwrap()` calls across all 10 Rust crates (`crates/sonora-wasapi/src/engine.rs` 2, `crates/sonora-core/src/queue.rs` 1; `REMAINING_RS_PROD_UNWRAP=0`).
   - **Done (2026-12-28):** Added zero-dependency `scripts/check-size-ratchet.mjs` guarding `26` decomposed/tracked file ceilings (`PASS`).
2. **Design-system centralization:**
   - **In progress (2026-12-27):** Added `--paper-light`, `--prism-sky`, and 17 `rgba()` tokens (`--offwhite-a*`, `--white-a*`, `--shadow-a*`) to `launcher/src/styles/tokens.css`, replacing `73` raw hex + `144` repeated `rgba()` literals (`217` total) across `launcher/src/styles/*.css`. Remaining: secondary hex and less-frequent `rgba()` values.
   - **Done (2026-12-27):** Moved all hardcoded Kotlin `Color(0x...)` calls in `app/src/main/java/com/sonora/ui/` outside `ui/theme/` into `app/src/main/java/com/sonora/ui/theme/Colors.kt` (`object SonoraColors`, `REMAINING_UI_COLOR_LITERALS=0`).
   - **Done (2026-12-28, Batch 27):** Added `--font-sans`, `--font-display`, 16 hex tokens, and 20 `rgba()` tokens in `launcher/src/styles/tokens.css`, replacing `189` literals (`83` hex, `104` `rgba()`, `2` font stacks) across `launcher/src/styles/*.css`; Android `FontFamily(` confirmed already centralized in `Theme.kt` (`2` declarations). Remaining: secondary CSS hex/`rgba()` values and `477` `!important` flags (deferred pending visual pass).
3. **Incremental monolith splitting (behavior-preserving, one slice per commit):**
   - **Done (2026-12-27):** Split `launcher/src/styles.css` (11,056 lines) into 10 byte-exact ordered modules under `launcher/src/styles/` with short names (`tokens`, `layout`, `panels`, `dock`, `player`, `wrapped`, `hero`, `discover`, `surfaces`, `polish`). `styles.css` is now an 11-line `@import` manifest (`BYTE_EQ=True`; `npm --prefix launcher run build` and `15/15` contract tests pass).
   - **Done (2026-12-27):** Split `launcher/src/components/SubViews.tsx` (1,807 lines) into `components/views/{radio,replay,downloads,search}.tsx` plus a 4-line barrel re-export.
   - **Done (2026-12-27):** Split `crates/sonora-ytm/src/social.rs` (2,926 -> 2,499 lines) into `social/{lastfm,listenbrainz,radio,tests}.rs`.
   - **Done (2026-12-27):** Split `launcher/src-tauri/src/integrations.rs` (1,868 -> 1,417 lines) into `integrations/{browse,library,local}.rs` (`109`, `220`, `144` lines; `0` warnings, `19/19` tests pass, `1` ignored).
   - **Done (2026-12-27):** Split `crates/sonora-db/src/lib.rs` (2,810 -> 837 lines) into `history.rs` (`487`), `playlists.rs` (`710`), `backup.rs` (`336`), and `tests.rs` (`450`) (`13/13` tests pass).
   - **Done (2026-12-27):** Split `crates/sonora-core/src/runtime.rs` (3,330 -> 1,905 lines) into `runtime/{playlists,subsonic,sync_backup,tests}.rs` (`214`, `158`, `689`, `378` lines; `73/73` tests pass).
   - **Done (2026-12-27):** Split `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt` (3,423 -> 2,677 lines) into `PlayerChrome.kt` (`895`), `LibraryHome.kt` (2,477 -> 1,384) into `LibraryPages.kt` (`1,218`), `PlayerParts.kt` (2,197 -> 1,460) into `PlayerWidgets.kt` (`897`), `BottomChrome.kt` (1,563 -> 1,105) into `BottomDockParts.kt` (`565`), and `BrowseScreens.kt` (1,700 -> 1,025) into `BrowseCollection.kt` (`798`).
   - **Done (2026-12-27):** Split `crates/sonora-ytm/src/lib.rs` (2,625 -> 601) into `parse.rs` + `tests.rs`, `social.rs` (2,498 -> 2,100) into `social/parse.rs`, `stream.rs` (2,304 -> 1,498) into `stream/{select,tests}.rs`, `lyrics.rs` (1,916 -> 605) into `lyrics/{parse,tests}.rs`, `spotify_matcher.rs` (1,766 -> 1,545) into `spotify_precision_tests.rs`, `sonora-wasapi/src/engine.rs` (1,852 -> 1,532) into `engine/pcm.rs`, `sonora-core/src/ffi.rs` (2,297 -> 1,984) into `ffi/tests.rs`, `connect_session.rs` (1,662 -> 1,418) into `tests.rs`, and `audio_proxy.rs` (1,500 -> 1,290) into `tests.rs`.
   - **Done (2026-12-27):** Split `crates/sonora-ytm/src/social.rs` (`2,100` -> `1,075` lines) into `social/extras.rs` (`1,030`), `crates/sonora-core/src/ffi.rs` (`1,984` -> `1,441` lines) into `ffi/args.rs` (`322`) + `ffi/exports.rs` (`227`), and `crates/sonora-core/src/runtime.rs` (`1,905` -> `1,158` lines) into `runtime/media.rs` (`751`). Every Rust file across all 10 crates is now under ~`1,550` lines (`cargo test -p sonora-ytm -p sonora-core --offline`: `69/69` with 1 ignored + `73/73`, 0 warnings).
   - **Done (2026-12-27):** Extracted pure helpers + `toRoomTrack`/`fromRoomTrack` into `launcher/src/utils/appHelpers.ts` (`179` lines), lazy-loaded `FullscreenPlayer`, `SettingsView`, `TogetherView`, and `ReplayView` with function `manualChunks` (`index` `909.97` -> `434.08 kB`, zero Vite chunk warnings), extracted 9 desktop view modules under `launcher/src/components/views/`, extracted shell/dock/overlay modules (`TopBar.tsx` `239`, `Sidebar.tsx` `135`, `PlayerDock.tsx` `441`, `AppOverlays.tsx` `839`), and extracted 3 domain hooks (`useAppEvents.ts` `207`, `useShortcuts.ts` `452`, `useConnectSync.ts` `321`), dropping `launcher/src/App.tsx` from `8,724` -> `5,032` lines (`tsc --noEmit`, `vite build`, and `15/15` contract tests pass).
   - **Done (2026-12-27):** Split Android `SettingsScreen.kt` (`2,415` -> `1,845` lines) into `SettingsHelpers.kt` (`165`) + `SettingsDialogs.kt` (`525`, state holder + ~35 dialogs), `PlayerScreen.kt` (`2,677` -> `2,557` lines) into `PlayerState.kt` (`123`), and `PlaybackService.kt` (`3,920` -> `3,871` lines) into `PlaybackDiscord.kt` (`50`) (`:app:compileDebugKotlin` green).
   - **Done (2026-12-28):** Extracted `useAudioBridge.ts` (`552` lines) and `useLibraryActions.ts` (`502` lines) from `launcher/src/App.tsx` (`5,032` -> `4,431` lines, `-4,293` from original `8,724`; `tsc --noEmit`, `vite build`, and `15/15` contract tests pass).
   - **Done (2026-12-28):** Split Android `SettingsScreen.kt` (`1,845` -> `1,362` lines, `-1,053` from original `2,415`) into `SettingsAppearance.kt` (`557` lines; `:app:compileDebugKotlin` green, 0 warnings).
   - **Done (2026-12-28):** Dependabot rescan after `33e564a9` dropped open alerts from `39` -> `30` (`0` critical; remaining: `domutils` 6, `minimatch` 2, `tar` 22, all under `web/pnpm-lock.yaml`). Physical device check on `CPH2707` (Android 17, `arm64-v8a`) confirmed installed `com.sonora` `0.5.1` (`5001`) matches `SONORA_KEYSTORE_SHA256` (`5F8470FA7EE60FAE0728C610DAEC0527B9EAF5F3EF4C87B51D14329387E41A29`) and `PoTokenWebView` runs cleanly on Android 17 (`supported=true`, integrity token `43200s`, tokens `529B`/`87B`, zero errors).
   - **Done (2026-12-28):** Extracted `useTrackLoader.ts` (`441` lines) and `useNativeAudioPoll.ts` (`433` lines) from `launcher/src/App.tsx` (`4,431` -> `3,977` lines, `-4,747` from original `8,724`; `tsc --noEmit`, `vite build`, and `15/15` contract tests pass).
   - **Done (2026-12-28):** Wired debug-only `RustCore`-first stream resolution (`BuildConfig.DEBUG`) in `StreamResolver.kt` with bounded `rustHeaders` and automatic fallback to `InnerTubeX`/`own`/`NewPipe`; verified on `CPH2707` via side-by-side `com.sonora.debug` (`Wave7RustPlay: SERVED id=-IrHSWo-MIY ms=3019 source=OPUS · 160 kbps mime=audio/webm hasPot=true`).
   - **Done (2026-12-28):** Extracted `useQueueActions.ts` (`709` lines) and `useTogetherRoom.ts` (`224` lines) from `launcher/src/App.tsx` (`3,977` -> `3,538` lines, `-5,186` / `-59.4%` from original `8,724`; `tsc --noEmit`, `vite build`, and `15/15` contract tests pass).
   - **Done (2026-12-28, Batch 24):** Further decomposed 5 top monoliths without behavior change: `stream.rs` (`1,764` -> `1,172` non-empty lines via `stream/{probe,fallback}.rs`), `App.tsx` (`3,416` -> `2,852` non-empty lines via `hooks/{useVolumeControl,useConfigActions,useShelfActions,useMediaSyncEffects}.ts` + `utils/homeDerived.ts`), `integrations.rs` (`1,320` -> `826` non-empty lines via `integrations/{spotify,social}.rs`), `PlayerScreen.kt` (`2,523` -> `2,382` non-empty lines via `PlayerOverlaySheets` in existing `PlayerSheets.kt`), and `SettingsView.tsx` (`1,386` -> `746` non-empty lines via `components/settings/{AccountsSection,SyncBackupSection}.tsx`).
   - **Done (2026-12-28, Batch 25):** Decomposed 10 more monoliths verbatim to under `1,000` non-empty lines each: `parse.rs` (`1,472` -> `908` via `parse/items.rs`), `spotify_matcher.rs` (`1,461` -> `998` via `spotify_matcher/resolve.rs`), `connect_session.rs` (`1,343` -> `830` via `connect_session/protocol.rs`), `audio_proxy.rs` (`1,210` -> `828` via `audio_proxy/hls.rs`), `features.rs` (`1,222` -> `752` via `features/analysis.rs`), `queue.rs` (`1,369` -> `980` via `queue/{ordering,tests}.rs`), `PlayerParts.kt` (`1,464` -> `967` via `PlayerSeekBar.kt`), `SmartPlaylistScreens.kt` (`1,365` -> `708` via `SmartPlaylistEditor.kt`), `LyricsView.kt` (`1,359` -> `851` via `LyricsLineView.kt`), and `VideoFullScreen.kt` (`1,286` -> `844` via `VideoFullScreenControls.kt`).
   - **Done (2026-12-28, Batch 26 - monolith phase closed):** Decomposed 11 more monoliths verbatim across Kotlin, Rust, and CSS: `TogetherScreen.kt` (`1,395` -> `550` via `TogetherRoomView.kt`), `LibraryHome.kt` (`1,383` -> `820` via `LibraryHomeCards.kt`), `PlayerPanes.kt` (`1,252` -> `733` via `PlayerPills.kt`), `BottomChrome.kt` (`1,105` -> `710` via `BottomDockPill.kt`), `WrappedSlides.kt` (`1,082` -> `678` via `WrappedRankSlides.kt`), `Components.kt` (`1,046` -> `689` via `ComponentsFeedback.kt`), `AppSettings.kt` (`1,408` -> `364` via `AppSettingsModels.kt`), `engine.rs` (`1,532` -> `1,186` via `engine/render.rs`), `runtime.rs` (`1,170` -> `824` via `runtime/reco.rs`), `discover.css` (`2,095` -> `1,049` via `discover-more.css`), and `polish.css` (`1,707` -> `856` via `polish-more.css`). Remaining `>= 1,050` non-empty line files dropped from `46` (original `>= 1,000` scan) to `22` (mostly Wave 7 retirement candidates, contract-pinned `ffi.rs`/`RustCore.kt`, `PlaybackService.kt`, `App.tsx`, `PlayerScreen.kt`, `SettingsScreen.kt`, `AppRoot.kt`, and 3 CSS modules).
   - **Remaining non-Rust monoliths (non-empty lines, 2026-12-28):** `PlaybackService.kt` (`3,752`: tightly coupled Android `MediaLibraryService`), `App.tsx` (`2,852`: already `-67.3%` from `8,724`), `PlayerScreen.kt` (`2,382`: `PlayerLayout`), `SettingsScreen.kt` (`1,354`: single `settingsSections` builder), `AppRoot.kt` (`1,330`: single `NavHost` graph), `LibraryPages.kt` (`1,196`), `MixAnalysis.kt` (`1,128`), `MusicRepository.kt` (`1,083`), `StreamResolver.kt` (`2,575`), `InnertubeParser.kt` (`1,778`), `Innertube.kt` (`1,552`), and `RustCore.kt` (`1,378`: nested DTOs under `object RustCore`). Live `CPH2707` playback logs confirmed `Wave7PoTokenShadow` resolved `cL0KKSPjZf8` in `490ms` (`hasPot=true`) while `InnerTubeX` `EjsChallengeSolver` failed (`solved=0`, `9,780ms`).
   - **In progress (2026-12-27):** Fixed 30 real `CancellationException`-swallowing `runCatching` sites across `AccountStore.kt` (3), `Cast.kt` (3), `MusicRepository.kt` (6), `LrcRed.kt` (3), `JapaneseReadings.kt` (2), `Podcasts.kt` (2), `Radio.kt` (2), `Recognizer.kt` (2), `UpdateLock.kt` (2), `PlaybackService.kt` (2), `AutoEq.kt` (1), `LibraryArtwork.kt` (1), and `SponsorBlock.kt` (1). Remaining heuristic sites are mostly sync cleanup calls needing case-by-case review.
4. **Complete remaining RustCore waves:**
   - Finish `lyrics`, `spotify`, `settings`, and `library` v2 schema parity before Wave 7 (`Innertube` / `StreamResolver` cutover).

---

## 8. Follow-Up Tasks Added (2026-12-27)

### Follow-Up A - Phased Comment Cleanup & Crisp Style Standard
Measured across `296,090` production lines (excluding tests, `target/`, `build/`, `node_modules/`, `i18n/`, `yt_worker.js`): **`31,429` comment lines (`10.6%`)**. Several inherited upstream Kotlin files hold 25% to 53% multi-paragraph essay comments, em dashes, and old project names.

**Standard (crisp style):**
- One short sentence stating *why*, never *what* the code already shows.
- **Keep mandatory safety/legal items:** `// SAFETY:` comments on `unsafe` Rust/JNI, license/copyright headers, and non-obvious invariants (for example `setVideoId`, `isVideoOrigin`, `Locale.ROOT`, `sddefault` 404).
- **Do not** run blind repo-wide regex comment stripping and **do not** modify protected `AudioDsp.kt`.

**Top comment-heavy production files (queue for phased slices):**
| Comment Lines | % of File | Total Lines | File | Status |
|---:|---:|---:|---|---|
| 309 | 53.3% | 580 | `shared/src/jvmMain/kotlin/com/sonora/data/model/Models.kt` | **Cleaned (Slice #1, 245 lines)** |
| 1,188 | 46.2% | 2,573 | `core/src/main/java/com/sonora/data/innertube/StreamResolver.kt` | Queued (or retire in Wave 7) |
| 408 | 43.2% | 945 | `core/src/main/java/com/sonora/data/lossless/TrackMatcher.kt` | **Cleaned (Slice #2, 477 lines)** |
| 623 | 37.5% | 1,662 | `core/src/main/java/com/sonora/data/innertube/Innertube.kt` | Queued (or retire in Wave 7) |
| 644 | 33.9% | 1,902 | `core/src/main/java/com/sonora/data/innertube/InnertubeParser.kt` | Queued (or retire in Wave 7) |
| 182 | 29.8% | 611 | `core/src/main/java/com/sonora/playback/AudioLevels.kt` | **Cleaned (Slice #2, 406 lines)** |
| 457 | 28.9% | 1,581 | `core/src/main/java/com/sonora/data/settings/AppSettings.kt` | **Cleaned (Slice #3, 1,408 lines)** |
| 406 | 28.7% | 1,414 | `core/src/main/java/com/sonora/playback/mix/MixAnalysis.kt` | **Cleaned (Slice #3, 1,215 lines)** |
| 216 | 26.8% | 806 | `core/src/main/java/com/sonora/data/library/LibraryStore.kt` | **Cleaned (Slice #2, 507 lines)** |
| 297 | 25.5% | 1,166 | `core/src/main/java/com/sonora/playback/PlayerConnection.kt` | **Cleaned (Slice #3, 1,020 lines)** |
| 203 | 25.5% | 797 | `app/src/main/java/com/sonora/ui/player/PlayerVideo.kt` | **Cleaned (Slice #3, 693 lines)** |
| 283 | 24.4% | 1,162 | `core/src/main/java/com/sonora/playback/Crossfade.kt` | **Cleaned (Slice #3, 1,036 lines)** |
| 882 | 20.5% | 4,296 | `core/src/main/java/com/sonora/playback/PlaybackService.kt` | **Cleaned (Slice #4, 3,918 lines)** |
| 559 | 15.5% | 3,609 | `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt` | **Cleaned (Slice #4, 3,423 lines)** |
| 444 | 18.4% | 2,409 | `app/src/main/java/com/sonora/ui/player/PlayerParts.kt` | **Cleaned (Slice #4, 2,197 lines)** |

### Follow-Up B - Outdated Docs Removal, README, License Attribution & Landing Page
- **Removed outdated `.md` files:** `docs/archive/{SETTINGS_AUDIO_AUDIT,SETTINGS_INVENTORY,SYNC_HANDOFF}.md` and 5 unreferenced `web/docs/` scratch notes (`app-parity.md`, `lyrics.md`, `queue-and-player.md`, `spotify-and-discord.md`, `youtube-signin.md`, which contained stale `BitChord` / Claude scratch notes).
- **Kept 3 `web/docs/` files still cited by code comments:** `apple-music-dom.md`, `kira-notes.md`, `youtube-playback.md` (retire only when the referencing `web/` comments are updated).
- **Updated [../README.md](../README.md):** corrected release automation wording (`release.yml` runs on push to `main`), added `web/` and `services/lossless-addon/` to Architecture, documented the 4 free-tier Last.fm endpoints + Ed25519 updates, linked active docs, and added GPL-3.0 upstream attribution (`OpenTune` / `InnerTune`).
- **License note (`LICENSE`):** kept verbatim GNU GPL-3.0 text per FSF rules ("changing it is not allowed"); attribution and modification notice belong in `README.md` / `NOTICE`, not inside `LICENSE`.
- **Updated landing page (`site/index.html`, `site/assets/site.css`):** fixed JSON-LD platform list (removed unshipped macOS/Linux desktop claim) and removed internal theme jargon (`Matt Brushed Metal`) from public copy and stylesheet header.
- **Remaining:** keep `fastlane/metadata/android/en-US/changelogs/<versionCode>.txt` updated per release; root markdown is now reduced to `README.md` + `AGENTS.md` (tool-discovered rules), and all 5 project docs live cleanly under `docs/{tracker,roadmap,migration,releases,quality}.md`.
