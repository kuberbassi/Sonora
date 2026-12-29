# Sonora Implementation Tracker

**Last updated:** 2026-12-29 23:23 +0530
**Current version:** v0.5.1 (latest release tag `v0.5.1`, `a0a76667`)
**Latest pushed commit:** `df411cc9` (`origin/main`)
**Renamed from:** `kuberbassi/CODEX_HANDOFF.md` (2026-12-26 01:41 +0530; full history preserved below)

> Related documents:
> - Long-term plan and phase definitions: [SONORA_COMPLETION_ROADMAP.md](SONORA_COMPLETION_ROADMAP.md)
> - Permanent AI agent engineering rules: [AGENTS.md](AGENTS.md)
> - Release & signing runbook: [docs/RELEASING.md](docs/RELEASING.md)

---

## Incident-Prevention Checklist

- [ ] Read handoff (`SONORA_IMPLEMENTATION_TRACKER.md`) and `AGENTS.md` before editing.
- [ ] Identify active shell (PowerShell 5.1 vs Git Bash), OS, tools, and environment.
- [ ] Inspect `git status --short` and working tree before editing.
- [ ] Confirm exact, real file paths (never supply placeholders as real paths).
- [ ] Classify credentials before touching them (never assume unrelated files belong to Sonora).
- [ ] Verify signing-key identity cryptographically (never rely on provenance or visual PEM checks alone).
- [ ] Validate actual command exit codes (cache `$process.Handle` before reading `$process.ExitCode` in PowerShell 5.1).
- [ ] Confirm cleanup of all temporary keys, APKs, manifests, and downloads.
- [ ] Separate local test evidence from CI evidence, and fresh reruns from historical results.
- [ ] Preserve all unrelated uncommitted and untracked changes.
- [ ] Obtain explicit user approval before commits, pushes, tags, releases, installs, or uninstalls.

## Permanent Operating Rules for Future Sessions

1. Read this canonical handoff (`SONORA_IMPLEMENTATION_TRACKER.md`) and `AGENTS.md` before making changes.
2. Inspect the current working tree (`git status --short`) before editing.
3. Establish the actual shell, paths, tools, and environment before issuing commands.
4. Preserve all existing uncommitted and untracked changes (including `RELEASE_STANDARD.md`, `RELEASE_INTEGRATION_GUIDE.md`, `AudioDsp.kt`, and `Cargo.lock`).
5. Prefer targeted, minimal changes over broad rewrites.
6. Distinguish verified facts, assumptions, historical evidence, and outstanding work.
7. Never print, commit, upload, or expose secrets or private signing material.
8. Never generate or rotate production signing keys without explicit authorization.
9. Never perform destructive Git operations (`reset --hard`, `checkout --`, directory-wide restore) without explicit authorization.
10. Never commit, push, tag, release, install, or uninstall without explicit approval.
11. Verify the exact resulting state after every important operation (exit status, diff hygiene, cleanup, zero em dashes).
12. Update this handoff and timestamped log with new lessons whenever a meaningful failure or correction occurs.

## Lessons Learned & Operational Safeguards

### A. Shell and Command Compatibility
- Do not hand Git Bash commands to a user running Windows PowerShell 5.1 without adapting syntax.
- Windows PowerShell 5.1 does not support `&&`, `||`, Unix `mkdir -p`, or Bash `\` line continuations; chain with `;` and check `$LASTEXITCODE`.
- Use native PowerShell syntax and careful quoting (avoid passing `${{` or nested double quotes directly inside `python -c "..."`; pipe single-quoted here-strings `@' ... '@` to `python -` or Git Bash `-s`).
- Never assume `openssl` is in `PATH`. On this Windows machine, Git Bash OpenSSL is at `C:\Program Files\Git\usr\bin\openssl.exe` and Git Bash is at `C:\Program Files\Git\bin\bash.exe`.
- Never present placeholder paths as if they were real paths; confirm actual shell and paths first.

### B. Public Key vs Private Key Confusion
- `keys/desktop-update-ed25519.pem` is the **public verification key** (safe and required in Git; embedded into Windows release builds by `launcher/src-tauri/build.rs`).
- `DESKTOP_UPDATE_SIGNING_KEY` is the **private signing key** (stored strictly in GitHub Actions Secrets).
- Never place private keys in Git, ordinary project folders, chat messages, logs, or distributed binaries.
- A public-key fingerprint is **not** the public key file itself.
- A valid-looking PEM public key is **not** proof that it matches the current private signing key.
- Historical provenance is supporting evidence, never a substitute for cryptographic signature verification.

### C. Historical Key Recovery
- When `keys/` was found empty (deleted in `0b27c2f2`), Git history still contained `keys/desktop-update-ed25519.pem` in commit `f0af50d5` (*chore: update desktop update Ed25519 public key*, 113 bytes LF / 116 bytes CRLF).
- Recover selectively without touching unrelated files:
  `git restore --source=f0af50d5 -- keys/desktop-update-ed25519.pem`
- Do not restore entire directories or reset unrelated working-tree changes.
- Always verify any recovered public key cryptographically against a signature produced by the live private key (or via a controlled CI verification job).

### D. GitHub Secrets Are Write-Only
- `gh secret list` shows only secret names and updated timestamps, never values.
- Never claim to have read a GitHub secret when only its existence was checked.
- Never repeatedly attempt unsupported GitHub APIs to retrieve secret values.
- If a private key exists only in GitHub Secrets and no signed release artifact exists to verify against, derive only the public key inside an approved GitHub Actions runner, output only the public key or MATCH/MISMATCH result, remove temp files with `if: always()`, and never log, upload, or cache private material.
- Never rotate an existing signing identity merely because the private key is not locally accessible.

### E. Avoid Searching Unrelated Credentials
- Broad local file searches previously surfaced unrelated credentials: a Vibeflow SSH key, ControlON signing files, Semester signing files, and Windows SDK certificates.
- Never assume a `.key`, `.pem`, `.p12`, or `.pfx` file belongs to Sonora based on extension or size.
- Do not inspect, move, modify, or repurpose credentials from other projects without independent proof and explicit reason.

### F. Avoid Unnecessary & Unreliable Download Operations
- Full `gh run download` attempts for `Sonora-preview-signed` hung/timed out, and single-stream Azure Blob downloads throttled to ~67 KB/s.
- Parallel byte-range downloads introduced PowerShell 5.1 handle/exit-code complications.
- Check artifact availability, auth, exact size (`gh api .../artifacts`), and range support before starting large downloads; always pass `-n <artifact-name>` to avoid fetching unrelated artifacts (`tdlib-android`).
- Prefer the shortest reliable evidence route (for example, checking tiny `<1 KB` release checksums/signatures before downloading multi-tens-of-MB artifacts).
- Always delete temp download directories and confirm deletion (`Test-Path` returns `False`).

### G. PowerShell Process & Test-Result Handling
- In PowerShell 5.1, `Start-Process -PassThru` can leave `$process.ExitCode` empty unless `$null = $process.Handle` is cached right after launch.
- Verify explicit exit codes and exact output byte counts instead of inferring success from partial output.
- Always separate: local vs CI test results, fresh reruns vs historical baselines, emulator vs physical-device evidence, and canceled/incomplete runs (never report canceled runs as passed).

## Current Verified Release-Security State (2026-12-28 17:30 +0530)

### Android Signing
- **Rotated to `sonora-release-v2.jks` (`2026-12-28`)** because the original `sonora-release.jks` password was permanently lost (old `sonora-release.jks` with cert `5f8470fa...` remains archived untouched in `C:\Users\me\Documents\Dev\Android Dev\keystores\`).
- New keystore location (outside Git, user-only ACL): `C:\Users\me\Documents\Dev\Android Dev\keystores\sonora-release-v2.jks` (`4408` B, `PKCS12`, `RSA 4096`, `SHA384withRSA`, alias `sonora-release`, DN `CN=Sonora, OU=App, O=Kuber Bassi, L=IN, ST=IN, C=IN`, valid until `2054-05-15`).
- All 5 GitHub Actions secrets updated via LF dotenv (`gh secret set -f`, `2026-12-28T11:59Z`+): `SONORA_KEYSTORE_BASE64`, `SONORA_KEYSTORE_PASSWORD`, `SONORA_KEY_ALIAS`, `SONORA_KEY_PASSWORD`, and `SONORA_KEYSTORE_SHA256`:
  `16480a00c3acd82f8950fea627ab9c268d5c40673a706f8c96b3f13201f70f85`
- Both `.github/workflows/release.yml` and `.github/workflows/preview.yml` enforce mandatory pinning against `secrets.SONORA_KEYSTORE_SHA256` (no hardcoded old hash in workflows).
- **Important transition impact:** Existing phone installs of `com.sonora` (signed with old `5f8470fa...`) cannot upgrade in-place to APKs signed with `sonora-release-v2.jks` (`16480a00...`); export Backup v2 from `com.sonora` first, verify restore on `com.sonora.debug`, then uninstall old `com.sonora` and install the new signed APK. Also update any pinned Android release cert SHA-256 on the Cloudflare Worker (`sonora-lossless-addon.kuber-bassi.workers.dev`) if it validates `5f8470fa...`.

### Windows Ed25519 Signing
- **Rotated (`2026-12-28`, Batch 17):** `keys/desktop-update-ed25519.pem` (`113` B LF, SPKI SHA-256 `3c:50:22:7a:e8:83:3b:f4:0b:1e:11:66:5e:5b:a5:0b:16:94:1d:db:97:42:84:b5:61:c9:06:d3:1b:f9:ea:32`, raw `33:2a:be:b1:32:0f:b8:7b:34:48:9c:67:86:d5:0e:8a:7b:81:99:96:cf:d9:77:8d:e7:07:6d:a9:e3:9c:cf:d9`); **uncommitted locally** above `e518f6cf` alongside updated `launcher/src-tauri/src/updater.rs`. Private key saved to Bitwarden and local copy deleted; `DESKTOP_UPDATE_SIGNING_KEY` updated (`2026-12-28T09:47:58Z`).
- Previous `f0af50d5` public key (`af:a3:5d:47:...`) signed `v0.5.0`/`v0.5.1`; existing desktop installs require one manual download of the next release.
- Fail-closed enforcement active in `scripts/release/sign-update-sums.sh`, `.github/workflows/release.yml`, `.github/workflows/desktop-release.yml`, `launcher/src-tauri/build.rs`, `launcher/src-tauri/src/updater.rs`, and `Updater.kt`.

---

## Live Status Snapshot (2026-12-26 01:41 +0530)

| Phase | Area | Status | Notes |
|---|---|---|---|
| Phase 0 | Repository & Architecture Audit | IN PROGRESS | Oversized files (`App.tsx`, `styles.css`, `AppRoot.kt`, `BottomChrome.kt`, `BrowseScreens.kt`) and remaining Kotlin backend classes still need full formal inventory |
| Phase 1 | Codebase Organization & Decomposition | NOT STARTED | Directory/module split and ESLint/Detekt/Clippy baseline pending |
| Phase 2 | AI Engineering Governance | IN PROGRESS | Root `AGENTS.md` and nested `crates/`, `launcher/`, `app/`, `web/` `AGENTS.md` created; automated lint/boundary CI gates pending |
| Phase 3 | Kotlin Backend Migration to Rust | PARTIAL | Waves 1-2 fallbacks removed (`04757e9a`) with host-JVM JNI bridge passing; remaining Kotlin backend modules still active |
| Phase 4 | Cross-Platform Application Contracts | PARTIAL | Core DTOs, backup v2, and connect/together wire formats aligned; full error/command contract matrix pending |
| Phase 5 | Complete Feature Parity | PARTIAL | Desktop v0.5.0 + mobile parity passes landed; live two-device verification and remaining Wave 4/feature matrix audits open |
| Phase 6 | Sonora Design System & Tokens | PARTIAL | Matt Brushed Metal / graphite + Prism Silver applied across desktop and Android; canonical language-neutral token source pending |
| Phase 7 | Windows Desktop Final Client | FUNCTIONAL (VERIFYING) | 6 reported bugs fixed (`f5a712ac`), local release exe built; user manual verification pending before next release workflow |
| Phase 8 | Android Design Convergence | PARTIAL | Wave 4 parity & Matte tokens applied; deeper Home/Now Playing/Landscape convergence pending |
| Phase 9 | Backup, Restore, DB & Sync | TESTED | BackupDocument v2, atomic writes, PRAGMA integrity check, pre-restore safety copy, and full-history sync landed (`cf53eb60`) |
| Phase 10 | Playback & Audio Reliability | FUNCTIONAL (VERIFYING) | Live HLS-to-AAC relay, strict anti-remix matching, instant radio with timeouts/epochs, double-skip guard, and drag-reorder landed |
| Phase 11 | Provider & Integration Reliability | PARTIAL | Last.fm desktop browser/auto-poll auth fixed (`c2e25394`); Spotify unlimited pagination & strict matcher landed; live audit of remaining providers open |
| Phase 12 | System-Wide Testing & Regression | PARTIAL | `sonora-ytm` 68/68, `sonora-core` 62/62, `audio_proxy` 2/2, desktop build, and Android Waves 1-2 Gradle suite pass; full E2E/live tests pending |
| Phase 13 | Performance & Resource Optimization | PARTIAL | `content-visibility: auto`, hidden-tab animation freeze, removed panel `backdrop-filter` jitter, and WebView2 RAM reductions landed; formal baselines pending |
| Phase 14 | Release & Distribution Hardening | FUNCTIONAL | `v0.5.0` Windows release workflow succeeded (run `51801235830`: signed `.exe`, `.msi`, portable, SHA256SUMS + `.sig`); no new run triggered yet |

## Prioritized Known Limitations & Follow-Ups

Sorted by priority and dependency. Status values: `confirmed`, `implemented`, `unverified`, `blocked`, `deferred`. Historical audit logs below are preserved verbatim.

### P0 - Release blockers
| Issue / Task | Status | Evidence | Required Next Action | Dependencies |
|---|---|---|---|---|
| Commit & push hardened release-security edits + `keys/desktop-update-ed25519.pem` + backup/sync consolidation | implemented | `5a82d494..230e0d27` already pushed; the 6 backup/sync consolidation edits + tracker update are being committed and pushed per user approval | Verify the push-triggered `Release` workflow builds fresh desktop + APK artifacts cleanly | GitHub Actions completion |
| Live CI release pipeline verification | implemented | `Release` run `52001048950` (`5a80ba0f`) **succeeded** and published `Sonora v0.5.1` (`6` assets + Ed25519 `.sig`); `Website` run `52003881953` succeeded. Prior manual `preview.yml` (`52002977008`, `230e0d27`) `apk=in_progress`; `ci.yml` (`52002980321`, `230e0d27`) `android-ui=success`, `tdlib=success`, `rust-core=in_progress`, `build=failure` (logs pending completion) | Monitor the new push-triggered `Release` run for fresh desktop + APK builds and inspect `ci.yml` `build` failure logs once complete | GitHub Actions completion |
| Rebuild local Windows release exe with latest fixes | implemented | Fresh `target/release/sonora-launcher.exe` built (`32,727,040` B, `2026-12-26T20:16:51.2389659Z`, `ProductVersion=0.5.0`, `EMBEDDED_PEM_RAW=True`, `EMBEDDED_PEM_CRLF=True`, `EMBEDDED_PUBKEY_BODY=True`); includes all 6 consolidation edits. Installed `<LOCALAPPDATA>\Sonora\sonora-launcher.exe` (PID `22780`, `30,929,920` B, `d255013a`) left untouched | Close PID `22780` manually before testing the new exe or installer | User action |

### P1 - Runtime reliability
| Issue / Task | Status | Evidence | Required Next Action | Dependencies |
|---|---|---|---|---|
| Desktop Space-bar re-minimizing window, tray restore, `mediaSession` toggle, and per-tick listener churn | implemented | Pushed in `d35f83c1` (`App.tsx`, `tray.rs`); `launcher/src-tauri` tests `19/19` and `npm --prefix launcher test` `15/15` pass | Manually test all 9 rapid minimize/restore/focus/Space/media-key scenarios in a real window | Manual acceptance |
| Bounded playback failure recovery & auto-skip avoidance | implemented | Pushed in `d35f83c1` (`launcher/src/audio/recoveryPolicy.ts` wired into `App.tsx`); `npm --prefix launcher test` `15/15` pass | Reproduce network drop, expired URL, and live radio flaps in isolated runtime test | Manual acceptance |
| Backup v2 & sync hardening (unique atomic temp/paths, bounded Android import, offline relay error, playlist metadata diff) | implemented | 6 uncommitted local edits (`backup.rs`, `runtime.rs`, `device_connect.rs`, `BackupWrite.kt`, `SettingsScreen.kt`, `BackupWriteTest.kt`); `sonora-core` `73/73`, `sonora-db` `13/13`, `launcher/src-tauri` `19/19`, Android `:core` backup/sync `163/163`, `BackupWriteTest` `4/4` | User approval to commit/push; wire `"sonora://sync-error"` banner in `App.tsx` (manual **Sync now** already surfaces errors) | User approval |
| Cross-platform backup schema asymmetry (Desktop v2 vs Android v1 `LibraryDocument`) | confirmed | `normalizeBackupForAndroid` preserves playlists, likes, and full play history when importing Desktop v2; `folders`, `spotify_syncs`, `followed_artists`, and `liked_timestamps` are not in Android's v1 schema | Extend Android `LibraryDocument` restore schema when full folder/Spotify-link parity is scheduled | P3 schema alignment |
| Cross-platform lyrics normalization, EOF clear, and Hindi/Hinglish default alignment | implemented | Pushed in `d35f83c1` (`crates/sonora-ytm/src/lyrics.rs`, `BeautifulLyrics.tsx`); `sonora-ytm` `69/69`, Android lyrics `137/137` | Wire remaining shared provider selection & disk cache ownership into `sonora-core` | P3 RustCore migration |
| Android vs Windows lyrics provider-set divergence (4 Rust vs 12 Kotlin providers) | confirmed | `crates/sonora-ytm/src/lyrics.rs` queries 4 providers (+ YTM fallback); `LyricsRepository.kt` queries 12 providers with user-ordered settings & `LyricsQuality.wordsTrusted` | Align provider list, user source order, and variant/script selection behind `sonora-core` FFI (with `RustCore.kt` wiring and live provider parity tests) | Shared contract design |
| `check_app_update` manual metadata path lacks Ed25519 signature check | deferred | `launcher/src-tauri/src/integrations.rs:1176` returns GitHub metadata link only; unattended install strictly uses `updater.rs` (Ed25519 + SHA-256 verified) | Decide whether manual notification UI should surface signature status from `updater.rs` | None |

### P2 - Performance and quality
| Issue / Task | Status | Evidence | Required Next Action | Dependencies |
|---|---|---|---|---|
| Vite single large frontend chunk | confirmed | `npm --prefix launcher run build` emits warning: `dist/assets/index-BDKjQf6N.js` is `909.97 kB` (`271.90 kB` gzip) | Code-split heavy views via dynamic `import()` / `manualChunks` in a dedicated pass | None |
| Live populated-library memory/CPU profiling | unverified | Idle baseline recorded (`2026-12-26 22:07 +0530`: ~70 MB WS idle isolated vs ~695 MB WS live tree on old `d255013a` PID `22780`); `rAF` pause + N+1 query + cache caps implemented | Profile populated library, 30m+ playback, hidden tray, and fullscreen `Aurora` + lyrics | Manual acceptance |

### P3 - Maintenance and engineering improvements
| Issue / Task | Status | Evidence | Required Next Action | Dependencies |
|---|---|---|---|---|
| `ci.yml` `build` job omits Rust host/Android ABI compilation | confirmed | `.github/workflows/ci.yml` `android-ui` builds host `sonora-core` and `preview.yml`/`release.yml` build Android ABIs + host lib, whereas `ci.yml` `build` runs `testDebugUnitTest` / `assembleRelease` without building Rust `.so` libs | Add Rust host/ABI steps to `ci.yml` `build` if that job fails on `RustCoreTest` or packaging | Observe `52002980321` |
| Multi-app release standard docs (`RELEASE_STANDARD.md`, `RELEASE_INTEGRATION_GUIDE.md`) | implemented | Em dashes removed; committed and pushed in `230e0d27` | None | None |
| Local `app/build.gradle.kts:62` debug-signing fallback & older gitignored APKs | confirmed | Local `assembleRelease` falls back to debug cert without `SONORA_KEYSTORE` (blocked in CI by `SONORA_KEYSTORE_SHA256` + debug rejection); local `:app:assembleRelease` also blocked without `third_party/tdlib/out/jniLibs` | Add optional `-PrequireReleaseSigning=true` guard and avoid distributing local `build/` APKs | None |
| `launcher/package-lock.json` root version metadata drift (`0.0.1` vs `0.5.0`) | deferred | `npm ci` passes (lockfileVersion 3 checks dep specs); `Cargo.lock` already `0.5.0` | Optionally sync root version in future cleanup | None |
| Rust CI caching (`swatinem/rust-cache@v2`), Clippy/ESLint/Detekt gates, `actionlint` | deferred | No workflow currently uses `swatinem/rust-cache@v2`; all non-reusable jobs have `timeout-minutes`; `PyYAML`/`actionlint`/`gitleaks`/`cargo-audit`/`syft` absent locally | Add only after hardened pipeline passes clean CI baseline | P0 live CI pass |
| Oversized file decomposition & Wave 3+ Kotlin fallback removal | deferred | `App.tsx` (~8.7k lines), `PlaybackService.kt`, `integrations.rs`, `sonora-db/src/lib.rs`, and remaining Kotlin providers | Execute incrementally in dedicated milestones with regression tests | P1 stability |
| Pre-existing tracked `.env.secrets.example` machine-path comment | deferred | Contains example Windows path comment (no secrets); `git diff` has `0` machine paths | Replace with `<USER_HOME>` placeholder when next editing example env | None |

### P4 - Manual acceptance and external verification
| Issue / Task | Status | Evidence | Required Next Action | Dependencies |
|---|---|---|---|---|
| Manual audible desktop acceptance test (`0.5.0` local exe) | unverified | Prior isolated test verified tray/SQLite only; acoustic mute, Space/window restore, live HLS/radio, and recovery need real output | Close installed PID `22780` first, then run full audible + keyboard + tray + streaming acceptance matrix on rebuilt `target/release/sonora-launcher.exe` | User action |
| Physical Android certificate pin re-check (`26630a25`) & `0.5.x` hardware matrix | blocked | `SONORA_KEYSTORE_SHA256` (`5f8470fa...`) configured from official CI `Sonora-preview-signed` (`51593970069`); phone disconnected during checks | Reconnect phone (do not uninstall/clear data) and verify `apksigner` cert match, Bluetooth/USB-DAC, PoToken, live HLS, Connect, and Listen Together voice | Physical device attached |
| Live two-device Connect, Listen Together & cross-platform lyrics provider verification | unverified | Unit/fixture tests pass (`sonora-ytm` `69/69`, Android lyrics `137/137`, backup/sync suites green), but live Hindi/Hinglish provider responses and real-relay sync need two-device testing | Verify same track across Windows + Android live providers, Connect handoff/volume, full-history sync, and fMP4 live stations | Physical device + rebuilt exe |

---

## Timestamped Progress Log (2026-12-22 to 2026-12-28)

Updates added since the last archive entry (`6ec0f1b1`, 2026-12-22 18:05 +0530):

### 2026-12-29 23:23 +0530 | Android UI Matt Brushed Metal Phase 5: Device-Screenshot Parity Pass (Pushed to `main` Only)
- Inspected live `com.sonora.debug` screenshots and `shared_prefs/settings.xml` on `CPH2707` (`pageLayout = "POSTER"`, `glassStyle = "MATTE"`, `font = "OUTFIT"`, `frostedTopEdge = true`), uncovering and fixing 7 visual defects:
  - `app/src/main/java/com/sonora/ui/components/Glass.kt`: `PageHeader` now prioritizes `matte` over `posterLayout()` (`24.dp x 2.dp` silver rule, `FontWeight.Medium`, `-0.8.sp`, `AluminumLight`); `TopEdgeFrost` removes the solid `#23262C` dark seam across the status bar using `hazeEffect` with `backgroundColor = Color.Transparent` (`22.dp` progressive blur) and a soft `SlateDeep` fade.
  - `app/src/main/java/com/sonora/ui/theme/MetalSurface.kt`: added subtle layered circular brushed-silver machined arcs inside `metalCanvas()` matching desktop `.metal-shell-arcs`.
  - `app/src/main/java/com/sonora/ui/BottomDockParts.kt`, `app/src/main/java/com/sonora/ui/BottomDockPill.kt`, `app/src/main/java/com/sonora/ui/AppRoot.kt`: switched `DockPill`, `SearchOrb`, and `TabOrb` from `matteChrome = true` to dark smoked gunmetal (`matteChrome = false`) so the mini player remains the single signature brushed-aluminium instrument; updated `dockInk()` / `dockHighlight()` and the resting `hops` lens branch so the active tab renders as a crisp brushed-silver pill (`InkDark`); added a bottom `SlateDeep` fade scrim behind `BottomChrome` so scrolled text never bleeds between bars.
  - `app/src/main/java/com/sonora/ui/theme/Theme.kt`: `rememberAppTypography` caps matte display/headline/title weights at `500` (`Medium`, unless user raised `textWeight.minimum` above `500`) with tightened editorial tracking.
  - `app/src/main/java/com/sonora/ui/components/SettingsComponents.kt`, `app/src/main/java/com/sonora/ui/home/HomeScreen.kt`, `app/src/main/java/com/sonora/ui/search/SearchScreen.kt`, `app/src/main/java/com/sonora/ui/podcasts/PodcastsScreen.kt`: prioritized `matteMetallicLook()` ahead of `posterLayout()` so gunmetal cards, metal rules, uppercase eyebrows, and gunmetal search bars render even when `POSTER` layout is selected; `HomeScreen` signed-out eyebrow reads `SONORA` above `Late night`.
  - `app/src/main/java/com/sonora/ui/home/SpeedDial.kt`: added desktop `.metal-section-rule` gradient hairline extending next to `Speed dial` with `Medium` heading weight.
  - `app/src/main/java/com/sonora/ui/explore/ExploreScreen.kt`: desaturated matte `MoodTile` washes into deep slate with `satinRim`.
  - `app/src/main/java/com/sonora/ui/library/LibraryShortcuts.kt`, `app/src/main/java/com/sonora/ui/library/LibraryHomeCards.kt`: unified matte `LeadTile` icon badges (`Gunmetal` tile + `PrismPink` / `AluminumLight` glyph, calmer `0.06f` wash), tightened `QuietTile` height to `54.dp`, and tightened `SwitchPill` horizontal padding (`15.dp`) / label size.
  - `app/src/main/java/com/sonora/ui/components/AccountMenu.kt`: styled matte popup with `gunmetalPanel(..., raised = true)` and hairline divider.
  - `app/src/main/java/com/sonora/ui/player/PlayerParts.kt`: boosted matte `fullCover` top scrim (`0.64f` -> `0f`) so `Playing from ...` stays legible over bright artwork.
- Verification:
  - Pre-`TopEdgeFrost`-blur targeted suite: `DockScreenshotTest` `7/7`, `DockNarrowTest` `3/3`, `HomePicksTest` `1/1`, `ExploreBoardTest` `1/1`, `SettingsScreenshotTest` `5/5`, `SourceBarScreenshotTest` `1/1`, `AccountMenuTest` `3/3`, `TabPillTest` `2/2` (`23/23` passed, `0` failed, `0` skipped).
  - Post-`BottomDockPill` / `HomeScreen` fix: `DockScreenshotTest` `7/7`, `HomePicksTest` `1/1` (`BUILD SUCCESSFUL`).
  - Final `:app:assembleDebug --offline --no-daemon --console=plain` (including `TopEdgeFrost` progressive blur): `BUILD SUCCESSFUL in 41s`, `ASSEMBLE_EC=0`; `adb install -r` succeeded (`INSTALL_EC=0`, both `com.sonora.debug` and `com.sonora` intact).
  - Visual phone screenshots verified: `Home` (`SONORA` / `Late night`, arcs, brushed-silver active `Home` pill, single aluminium mini player, zero bottom bleed), `Radio`, `Podcasts`, `Library`, `Search`, `Settings`, and `Player` (`Playing from Daily Mix 1` legible). Final `TopEdgeFrost` progressive blur tweak installed cleanly and pending your visual check while scrolled (device switched to recents before scrolled screenshot).
  - `git diff --check` exit `0`; `ADDED_EM_DASH_HITS=0`.

### 2026-12-29 22:42 +0530 | Android UI Matt Brushed Metal Phase 4, SectionHeader Fix & Full Suite (Pushed to `main` Only)
- Polished secondary pages strictly behind `matteMetallicLook()` (leaving `WrappedScreen` artwork story washes intact):
  - `app/src/main/java/com/sonora/ui/settings/EqualizerScreen.kt`: matte EQ graph/fader panel uses `gunmetalPanel(AppShapes.extraLarge, raised = false)`; `EqGroup` `FilterChip` uses `AluminumBase`/`InkDark` selected and `GunmetalSolid`/`SatinOutline` idle; `PresetCard` uses `gunmetalPanel(..., raised = selected)` with `AluminumLight` response curve; `Fader` uses `AluminumBase` fill and `PrismWhite` knob.
  - `app/src/main/java/com/sonora/ui/together/TogetherScreen.kt`: matte primary `Join` / `Join a room` buttons use `AluminumBase` / `InkDark`.
  - `app/src/main/java/com/sonora/ui/podcasts/PodcastsScreen.kt`: matte search `TextField` uses `gunmetalPanel(CircleShape, raised = false)` when `!poster`.
  - `app/src/main/java/com/sonora/ui/radio/RadioScreen.kt`: matte search `TextField` uses `gunmetalPanel(AppShapes.large, raised = false)`; filter chips use `AluminumBase`/`InkDark` selected and `GunmetalSolid`/`SatinOutline` idle.
  - `app/src/main/java/com/sonora/ui/library/ReplayPage.kt`: matte `PlayCard` uses `satinRim(AppShapes.extraLarge)` while keeping its dynamic wash; `Section` adds the `16.dp x 2.dp` silver rule accent and `AluminumLight` / `Titanium` hierarchy.
- Fixed vertical alignment bug caught by full suite in `app/src/main/java/com/sonora/ui/components/Components.kt` (`SectionHeader`): moved the matte `20.dp x 2.dp` metal rule above the `Row` (matching `posterLayout()` and honoring `rule = false`) so headings align vertically with trailing action icons.
- Verification:
  - Full `:app:testDebugUnitTest --offline --no-daemon --console=plain`: `1,137` completed, `1` failed (`HomePicksTest.picksLeadHomeAndHistoryIsOneTapAway`), `14` skipped (`ReadmeScreenshotTest` only).
  - After `SectionHeader` fix: `HomePicksTest` `1/1`, `HomeBannerTest` `4/4`, `FreshPicksTest` `4/4` (`0` failed, `0` errors, `0` skipped).
  - `:app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 14s` (`app/build/outputs/apk/debug/app-debug.apk`, `119,922,881` bytes).
  - `git diff --check` exit `0`, zero em dashes in added diff lines (4 pre-existing untouched comments in `AppRoot.kt` left alone).
  - Verified `com.sonora.debug` package ID before side-by-side install on `CPH2707` (`3C15B4007BH00000`); production `com.sonora` untouched.

### 2026-12-29 03:11 +0530 | Android UI Matt Brushed Metal Phase 3: Screens, Chips & Sheets (Local Uncommitted)
- Overhauled Home, Explore, Library, Search, Settings, and shared header/control/sheet primitives strictly behind `matteMetallicLook()` (leaving `expressiveLook()`, `posterLayout()`, and default themes untouched):
  - `app/src/main/java/com/sonora/ui/theme/MetalSurface.kt`: added shared `Modifier.satinRim(shape, topAlpha, midAlpha, bottomAlpha)` helper to avoid repeating vertical bevel gradients across cards and artwork frames.
  - `app/src/main/java/com/sonora/ui/components/Glass.kt`: matte `PageHeader` renders the `20.dp x 2.dp` silver rule above the large `AluminumLight` title with tight `-0.4.sp` tracking.
  - `app/src/main/java/com/sonora/ui/components/SettingsComponents.kt`: matte `GroupLabel` renders the `16.dp x 2.dp` silver rule + uppercase tracked `Titanium` eyebrow; matte `GroupCard` uses `gunmetalPanel(AppShapes.extraLarge, raised = false)`; matte `RowDivider` uses `SatinOutlineVariant`; matte `NavRow` badge uses `GunmetalRaised` + `satinRim`; matte `AppSwitch` uses brushed `AluminumBase` / `InkDark` when on and `GunmetalRaised` / `Titanium` when off; matte `PillSegmented` uses `gunmetalPanel` track + `brushedAluminium` active pill (`InkDark`).
  - `app/src/main/java/com/sonora/ui/components/ChoiceSheet.kt`: matte `Options` tray uses `gunmetalPanel`, sliding lens uses translucent `AluminumBase` satin gradient + `satinRim`, and radio check fills with `AluminumBase` / `InkDark`.
  - `app/src/main/java/com/sonora/ui/home/HomeScreen.kt`: matte greeting header adds `20.dp x 2.dp` silver rule + uppercase tracked `Titanium` eyebrow + `AluminumLight` display name; matte `DaylistHero` adds `GunmetalSolid` base, `satinRim`, brushed-aluminium Play pill (`InkDark`), and `satinRim` on collage; matte `StreakPills` use `gunmetalPanel(..., raised = true)`; matte `MixesShelf` and `MixCard` use `AluminumLight` / `Titanium` / `TextSecondary`, `satinRim`, and `AluminumBase` foot bar.
  - `app/src/main/java/com/sonora/ui/explore/ExploreScreen.kt`: matte `ArtistPill` uses `gunmetalPanel(..., raised = true)` with satin-rimmed avatar; matte `FilterPill` uses `brushedAluminium` (`InkDark`) when selected and `gunmetalPanel` (`TextSecondary`) when idle; matte `BoardCard` and `MoodTile` add `satinRim` framing and `AluminumLight` / `Titanium` hierarchy.
  - `app/src/main/java/com/sonora/ui/library/LibraryHomeCards.kt`: matte `SwitchPill` uses `brushedAluminium` (`InkDark`) when selected; matte `GroupLabel` uses the `16.dp x 2.dp` metal rule + uppercase tracked `Titanium` eyebrow; matte `ActionTile` uses `gunmetalPanel` (or `satinRim` over custom gradients); matte `PlaylistTile` and `RecentTile` add `satinRim`.
  - `app/src/main/java/com/sonora/ui/library/LibraryShortcuts.kt`: matte `LeadTile` uses `gunmetalPanel(..., raised = true)` beneath its subtle corner wash; matte `QuietTile` uses `gunmetalPanel(..., raised = false)` with `GunmetalRaised` icon chip, `AluminumLight` icon/title, and `Titanium` subtitle.
  - `app/src/main/java/com/sonora/ui/search/SearchScreen.kt`: matte search `TextField` uses `gunmetalPanel(CircleShape, raised = focused)`; matte `FilterChip` uses `AluminumBase`/`InkDark` selected and `GunmetalSolid`/`SatinOutline` idle; matte `OpenLinkRow` and `TopResult` use `gunmetalPanel(..., raised = true)` (with brushed-aluminium Play circle and `satinRim` artwork); matte `SourceBar` uses `gunmetalPanel` track + `brushedAluminium` sliding pill (`InkDark`).
  - `app/src/main/java/com/sonora/ui/settings/SettingsScreen.kt`: matte search settings `TextField` uses `gunmetalPanel(AppShapes.large, raised = false)`.
- Verification: `.\gradlew.bat :app:testDebugUnitTest --tests ... --offline --no-daemon --console=plain` (`BUILD SUCCESSFUL in 1m 29s`, `GRADLE_EC=0`; JUnit XML: `ExploreBoardTest` `1/1`, `SourceBarScreenshotTest` `1/1`, `SearchLeadingIconTest` `1/1`, `SegmentedSettingsTest` `1/1`, `ChoiceTransitionTest` `3/3`, `SettingsScreenshotTest` `5/5`, `SettingsLayoutTest` `4/4`, `TabPillTest` `2/2`; **`18/18` passed, `0` failed, `0` errors, `0` skipped**), only pre-existing warnings (`Glass.kt:488`, `SearchScreen.kt:270`), `git diff --check` exit `0`, `UTF8_EM_DASH_HITS=0`. Not yet visually checked on device; not committed or pushed.

### 2026-12-29 02:52 +0530 | Android UI Matt Brushed Metal Phase 2: Now Playing (Local Uncommitted)
- Overhauled Now Playing chrome strictly behind `matteMetallicLook()` so non-matte themes, `SeekBar` `PLAIN` geometry, `liveLocked` (`● LIVE` / `Station`), `PlayerMorph`, `videoSurface`, and swipe gestures stay unchanged:
  - `app/src/main/java/com/sonora/ui/theme/MetalSurface.kt`: extracted shared `internal fun brushedAluminiumBrush(size)` and `internal fun brushedRimBrush(rimAlpha)` so `brushedAluminium` and `PlayerButtons` share one `104deg` brushed-aluminium source of truth.
  - `app/src/main/java/com/sonora/ui/player/PlayerParts.kt`: `PlayerBackdrop` now paints `Modifier.metalCanvas()` in matte mode (matching desktop `--shell-bg`); `ArtworkPane` uses `MetalMotion.DetentSpring` (`0.90f` paused / `1f` playing), deeper matte shadow (`22.dp`), and a `1.dp` satin vertical bevel rim inside the clipped layer so it moves with swipe, scale, and droplet morph.
  - `app/src/main/java/com/sonora/ui/player/PlayerButtons.kt`: matte `EchoPlay`, `BloomPlay`, `CapsulePlay`, and `MorphPlay` use `brushedAluminiumBrush` + `brushedRimBrush` with `InkDark` glyphs; `OrbitPlay` uses a `MattePrismColors` sweep arc over a raised gunmetal core disc; `BloomSkip`, `CapsuleSkip`, and `MorphSkip` use `AluminumLight` glyphs and gunmetal satin discs; `pressAmount` release uses `MetalMotion.SnappySpring`.
  - `app/src/main/java/com/sonora/ui/player/PlayerSeekBar.kt`: matte track uses `AluminumBase` `0.14f` / `0.26f` (buffered) and `AluminumLight` `0.68f` marks; matte gradient thumb uses `PrismWhite` with subtle dark stroke; elapsed/total/Station time labels use `Titanium` and `LIVE` uses `AluminumLight`. `PLAIN` thick-line `clipRect` and `maxOf(48.dp, base * 6f)` touch bounds remain intact.
  - `app/src/main/java/com/sonora/ui/player/PlayerPanes.kt`: matte `PaneLabel` renders the `16.dp x 2.dp` silver rule + uppercase tracked eyebrow in `Titanium`; matte `QueueRow` renders a gunmetal satin `isCurrent` pill with `1.dp` vertical bevel rim, `0.5.dp` bottom hairline on non-current rows, `AluminumLight` titles, and `TextSecondary` artists.
  - `app/src/main/java/com/sonora/ui/player/PlayerPills.kt`: matte `GlassToggle` uses `brushedAluminium(CircleShape)` + `InkDark` when selected and `gunmetalPanel(CircleShape, raised = true)` + `AluminumLight` when idle; matte `MorphPill` paints gunmetal `RailTop -> RailBot` with a `1.dp` satin rim while preserving the exact morph sweep clock; matte `ModesPill` uses `gunmetalPanel(shape, raised = true)`; active `PillButton` and `PillSegment` fills use `AluminumBase` `0.90f` + `InkDark` with `AluminumBase` `0.16f` dividers.
  - `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt`: matched `MorphPill` `first`-slot `VerticalDivider` hairlines to `AluminumBase` `0.16f` in matte mode.
- Verification: `.\gradlew.bat :app:testDebugUnitTest --tests ... --offline --no-daemon --console=plain` (`BUILD SUCCESSFUL in 1m 30s`, `GRADLE_EC=0`; JUnit XML: `SeekBarTouchTest` `2/2`, `SignalPathScreenshotTest` `3/3`, `SourceQualityBadgeTest` `6/6`, `PaneTransitionTest` `6/6`, `SettingsLayoutTest` `4/4`, `AppIconTest` `2/2`; **`23/23` passed, `0` failed, `0` errors, `0` skipped**), only pre-existing `PlayerScreen.kt:214` warning, `git diff --check` exit `0`, `EM_DASH_HITS=0`. Not yet visually checked on device; not committed or pushed.

### 2026-12-28 22:47 +0530 | Android UI Matt Brushed Metal Phase 1 (Local Uncommitted)
- Tagged baseline UI locally at `android-ui-pre-metal-2026-12-28` (`d0ec20cc`, not pushed). Chose in-place overhaul over archiving/rewriting all `232` UI files (`74,448` non-empty lines, `232` tests).
- `app/src/main/java/com/sonora/ui/theme/Colors.kt`: added exact desktop `tokens.css` Matt Brushed Metal stops (slate canvas `#4B505A` / `#2F333B` / `#1E2026` / `#23262C`, gunmetal surfaces, `104deg` brushed-aluminium stops, satin outlines, text roles, and `--prism-line` stops).
- `app/src/main/java/com/sonora/ui/theme/MetalSurface.kt` (new): shared `MetalMotion` (`Ease`, `SnappySpring`, `DetentSpring`, `TRACK_SWAP_MS`), `Modifier.metalCanvas()`, `Modifier.brushedAluminium()`, `Modifier.gunmetalPanel()`, `Modifier.prismProgressLine()`, and `Modifier.metalPressScale()`.
- `app/src/main/java/com/sonora/ui/theme/Theme.kt`: aligned `matteMetallicScheme` and `MattePrismColors` to desktop tokens.
- `app/src/main/java/com/sonora/ui/components/Glass.kt`: matte chrome now uses `brushedAluminium(shape)`; matte dark cards use `gunmetalPanel(shape, raised = true)`.
- `app/src/main/java/com/sonora/ui/AppRoot.kt`: root backdrop paints `metalCanvas()` in matte mode.
- `app/src/main/java/com/sonora/ui/BottomDockParts.kt`: upgraded matte `dockInk()` to brushed-aluminium active pill stops and machined `dockHighlight()` bevel.
- `app/src/main/java/com/sonora/ui/player/PlayerWidgets.kt`: added draw-phase `prismProgressLine(progress)` along the bottom of `MiniRow` (hidden on live stations to keep the red/gray live ring pure) and vertical-slide/fade `MetalMotion.Ease` track swap animation.
- `app/src/main/java/com/sonora/ui/components/Components.kt`: upgraded `SongListItem` (matte hairline + `isCurrent` satin pill), `ItemCard` (machined satin cover rim), and `SectionHeader` (desktop `20.dp x 2.dp` metal rule + uppercase tracked eyebrow).
- Verification: `.\gradlew.bat :app:testDebugUnitTest` (`SeekBarTouchTest` `2/2`, `SignalPathScreenshotTest` `3/3`, `SourceQualityBadgeTest` `6/6`, `AppIconTest` `2/2`, `SettingsLayoutTest` `4/4`; `17/17` passed, `0` failed, `0` skipped, `BUILD SUCCESSFUL in 3m 10s`), zero new warnings, `git diff --check` exit `0`, zero em dashes in touched/new files. Not yet committed/pushed; not yet visually checked on device.

### 2026-12-28 22:37 +0530 | Batch 27: CSS Token/Font Centralization & Size Ratchet (Pushed to `main` Only)
- Committed and pushed Batches 24-26 (`63` files) to `origin/main` as `9a504f79` (`origin/release` untouched at `524ab16e`).
- Added canonical palette, opacity, and font tokens (`--font-sans`, `--font-display`, 16 hex tokens, 20 `rgba()` tokens) to `launcher/src/styles/tokens.css`, replacing `189` literals across `launcher/src/styles/*.css` (`83` hex, `104` `rgba()`, `2` font stacks). Verified Android `FontFamily(` is already centralized in `Theme.kt` (`2` declarations total).
- Added zero-dependency `scripts/check-size-ratchet.mjs` enforcing non-empty line ceilings on the `26` decomposed/tracked files (`PASS size ratchet: 26 tracked files within ceiling.`).
- Note: CSS `!important` flags (`477`) were left intact to avoid unverified cascade regressions without a live visual pass.
- Verification: `npm --prefix launcher run build` (`BUILD_EC=0`), `npm --prefix launcher test` (`15/15` passed, `186.45ms`), `node scripts/check-size-ratchet.mjs` (exit `0`), `git diff --check` (exit `0`), `EM_DASH_HITS=0` (`13` files).

### 2026-12-28 22:32 +0530 | Monolith Split Batch 26 (11 More Files Decomposed, Phase Complete, Local Uncommitted)
- Decomposed 11 more monoliths verbatim across Kotlin, Rust, and CSS with zero behavior change (original **46 files >= 1,000 lines** reduced to **22 files >= 1,050 non-empty lines**, mostly Wave 7 retirement candidates, contract-pinned `ffi.rs`/`RustCore.kt`, `PlaybackService.kt`, `App.tsx`, `PlayerScreen.kt`, and 3 CSS modules):
  - `app/src/main/java/com/sonora/ui/together/TogetherScreen.kt` (`1,395` -> `550`) + `TogetherRoomView.kt` (`987`).
  - `app/src/main/java/com/sonora/ui/library/LibraryHome.kt` (`1,383` -> `820`) + `LibraryHomeCards.kt` (`688`; widened `LOOSE_FACE`, `ActionTile`, and shared helpers to `internal`; cleared 3 moved em dashes).
  - `app/src/main/java/com/sonora/ui/player/PlayerPanes.kt` (`1,252` -> `733`) + `PlayerPills.kt` (`632`; cleared 2 moved em dashes).
  - `app/src/main/java/com/sonora/ui/BottomChrome.kt` (`1,105` -> `710`) + `BottomDockPill.kt` (`503`).
  - `app/src/main/java/com/sonora/ui/wrapped/WrappedSlides.kt` (`1,082` -> `678`) + `WrappedRankSlides.kt` (`495`).
  - `app/src/main/java/com/sonora/ui/components/Components.kt` (`1,046` -> `689`) + `ComponentsFeedback.kt` (`470`).
  - `core/src/main/java/com/sonora/data/settings/AppSettings.kt` (`1,408` -> `364`) + `AppSettingsModels.kt` (`1,067`).
  - `crates/sonora-wasapi/src/engine.rs` (`1,532` -> `1,186` raw / `1,102` non-empty) + `engine/render.rs` (`349`; kept `#[cfg(windows)]` on both `run_windows_playback_worker` and `shared_mix_negotiated`; trimmed EOF blank line).
  - `crates/sonora-core/src/runtime.rs` (`1,170` -> `824`) + `runtime/reco.rs` (`351`).
  - `launcher/src/styles/discover.css` (`2,095` -> `1,049`) + `discover-more.css` (`1,046`), and `polish.css` (`1,707` -> `856`) + `polish-more.css` (`851`), wired in `styles.css` at exact top-level rule boundaries.
- Verification (all executed locally, `Cargo.lock` restored clean):
  - `cargo test -p sonora-core --offline`: `73 passed; 0 failed; 0 ignored` (`1.51s`).
  - `cargo test -p sonora-wasapi --offline`: `7 passed; 0 failed; 0 ignored` (`0.57s`).
  - `npm --prefix launcher run build` (`build:worker` + `tsc --noEmit` + `vite build`): exit `0` (`dist/assets/index-CVNolKgF.css` byte-for-byte identical at `261.68 kB`).
  - `npm --prefix launcher test`: `15/15` passed (`198.45ms`).
  - `.\gradlew.bat :core:compileDebugKotlin :app:compileDebugKotlin --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 3m 37s` (zero new warnings from split files).
  - `git diff --check`: exit `0`; em-dash scan across all 63 touched/new files after final cleanup: `0` hits remaining.
- Intentionally left intact (avoiding risky or redundant rewrites): `PlaybackService.kt` (`3,752`: tightly coupled `MediaLibraryService`), `App.tsx` (`2,852`: already `-67.3%` from `8,724`), `PlayerScreen.kt` (`2,382`: `PlayerLayout` orchestration), Wave 7 retirement files (`StreamResolver.kt`, `InnertubeParser.kt`, `Innertube.kt`), contract-pinned `ffi.rs` (`1,452`) and `RustCore.kt` (`1,378`), `lib.rs` (`1,198`), `SettingsScreen.kt` (`1,354`: single `settingsSections` builder), `AppRoot.kt` (`1,330`: single `NavHost` graph), and protected `AudioDsp.kt`.

### 2026-12-28 22:20 +0530 | Monolith Split Batch 25 (10 More Files Under 1,000 Non-Empty Lines, Local Uncommitted)
- Decomposed 10 more top monoliths verbatim (6 Rust + 4 Android Kotlin) with zero behavior change, bringing every one of them under `1,000` non-empty lines:
  - `crates/sonora-ytm/src/parse.rs` (`1,472` -> `908`) + `parse/items.rs` (`599` raw lines).
  - `crates/sonora-ytm/src/spotify_matcher.rs` (`1,461` -> `998`) + `spotify_matcher/resolve.rs` (`488` raw lines).
  - `crates/sonora-core/src/connect_session.rs` (`1,343` -> `830`) + `connect_session/protocol.rs` (`549` raw lines).
  - `launcher/src-tauri/src/audio_proxy.rs` (`1,210` -> `828`) + `audio_proxy/hls.rs` (`413` raw lines).
  - `crates/sonora-mix/src/features.rs` (`1,222` -> `752`) + `features/analysis.rs` (`495` raw lines).
  - `crates/sonora-core/src/queue.rs` (`1,369` -> `980`) + `queue/ordering.rs` (`165` raw lines) + `queue/tests.rs` (`265` raw lines).
  - `app/src/main/java/com/sonora/ui/player/PlayerParts.kt` (`1,464` -> `967`) + `PlayerSeekBar.kt` (`663` raw lines).
  - `app/src/main/java/com/sonora/ui/library/SmartPlaylistScreens.kt` (`1,365` -> `708`) + `SmartPlaylistEditor.kt` (`804` raw lines; widened `RuleSheet` and `SmartCover` + `SmartSource`/`SmartSort` extensions to `internal`).
  - `app/src/main/java/com/sonora/ui/player/LyricsView.kt` (`1,359` -> `851`) + `LyricsLineView.kt` (`656` raw lines; widened `LyricRow` and shared helpers to `internal`).
  - `app/src/main/java/com/sonora/ui/player/VideoFullScreen.kt` (`1,286` -> `844`) + `VideoFullScreenControls.kt` (`563` raw lines; replaced 5 moved em dashes).
- Verification (all executed locally, `Cargo.lock` restored clean):
  - `cargo test -p sonora-core --offline`: `73 passed; 0 failed; 0 ignored`.
  - `cargo test -p sonora-ytm --offline`: `73 passed; 0 failed; 2 ignored` (`0.06s`).
  - `cargo test -p sonora-mix --offline`: `9 passed; 0 failed; 0 ignored` (`0.20s`).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --lib --offline`: `19 passed; 0 failed; 1 ignored` (`0.08s`).
  - `.\gradlew.bat :app:compileDebugKotlin --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 3m 34s` (zero new warnings from split files).
  - `git diff --check`: exit `0`; trimmed 6 trailing blank EOF lines; `VideoFullScreenControls.kt` em dashes cleaned (`EM_DASH_LEFT=0`).
- Note: `launcher` TypeScript/React files were untouched in Batch 25 (still verified from Batch 24: `vite build` exit `0`, `15/15` contract tests).
- Largest remaining non-Wave-7 files (non-empty lines): `PlaybackService.kt` (`3,752`), `App.tsx` (`2,852`), `PlayerScreen.kt` (`2,382`), `discover.css` (`1,843`), `polish.css` (`1,491`), `ffi.rs` (`1,452`, pinned by `contract.test.mjs`), `engine.rs` (`1,418`), `RustCore.kt` (`1,378`), `TogetherScreen.kt` (`1,354`), `SettingsScreen.kt` (`1,354`), `AppRoot.kt` (`1,330`), `LibraryHome.kt` (`1,318`), `AppSettings.kt` (`1,289`), `PlayerPanes.kt` (`1,203`), `lib.rs` (`1,198`).

### 2026-12-28 21:52 +0530 | Monolith Split Batch 24 (5 Top Files Decomposed, Local Uncommitted)
- Confirmed Release run `52301521108` (`524ab16e`) finished with `conclusion: "success"`.
- Resumed monolith decomposition after re-measuring current non-empty line counts across `crates/`, `launcher/`, `core/src/main/`, `app/src/main/`, and `web/app/src/` (skipping `AudioDsp.kt` and Wave 7 retirement candidates `StreamResolver.kt`, `InnertubeParser.kt`, `Innertube.kt`):
  - `crates/sonora-ytm/src/stream.rs` (`1,764` -> `1,172` non-empty lines): extracted `stream/probe.rs` (`ProbeReachability`, `fetch_track_player_meta`, `fetch_track_duration_sec`, `hydrate_durations_batch`, `verify_hls_manifest_playable`, `probe_stream_reachability`, `verify_stream_url_playable`) and `stream/fallback.rs` (`find_free_youtube_alternate`, `try_lossless_addon`, `try_jiosaavn`).
  - `launcher/src/App.tsx` (`3,416` -> `2,852` non-empty lines; `-67.3%` from original `8,724`): extracted `hooks/useVolumeControl.ts`, `hooks/useConfigActions.ts`, `hooks/useShelfActions.ts`, `hooks/useMediaSyncEffects.ts`, and `utils/homeDerived.ts`, preserving all `contract.test.mjs` single-setter and sleep-timer invariants.
  - `launcher/src-tauri/src/integrations.rs` (`1,320` -> `826` non-empty lines): extracted `integrations/spotify.rs` and `integrations/social.rs` using the existing `pub use self::...::*;` re-export pattern.
  - `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt` (`2,523` -> `2,382` non-empty lines): moved the overlay/sheet host block into existing `PlayerSheets.kt` (`PlayerOverlaySheets`), avoiding a duplicate file.
  - `launcher/src/components/SettingsView.tsx` (`1,386` -> `746` non-empty lines): extracted `components/settings/AccountsSection.tsx` and `components/settings/SyncBackupSection.tsx` with section-local state (`showQr`, `lbDraft`, `lfmPending`, `channels`, `backup*`, `syncingFullHistory`).
- Verification (all executed locally, `Cargo.lock` restored clean):
  - `cargo test -p sonora-ytm --offline`: `73 passed; 0 failed; 2 ignored` (`0.82s`).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --lib --offline`: `19 passed; 0 failed; 1 ignored` (`0.04s`).
  - `npm --prefix launcher run build` (`build:worker` + `tsc --noEmit` + `vite build`): exit `0` (`index` `447.27 kB`, zero chunk warnings).
  - `npm --prefix launcher test`: `15/15` passed (`203.75ms`).
  - `.\gradlew.bat :app:compileDebugKotlin --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 3s` (1 pre-existing warning at `PlayerScreen.kt:214`).
  - `git diff --check`: exit `0`; em-dash scan across all 17 touched/new files: `EM_DASH_HITS=0`.
- Remaining top non-Wave-7 monoliths (non-empty lines): `PlaybackService.kt` (`3,752`), `App.tsx` (`2,852`), `PlayerScreen.kt` (`2,382`), `discover.css` (`1,843`), `polish.css` (`1,491`), `parse.rs` (`1,472`), `PlayerParts.kt` (`1,464`), `spotify_matcher.rs` (`1,461`), `ffi.rs` (`1,452`, top-level match arms pinned by `contract.test.mjs`), `engine.rs` (`1,418`), `RustCore.kt` (`1,378`), `queue.rs` (`1,369`), `SmartPlaylistScreens.kt` (`1,365`), `LyricsView.kt` (`1,359`), `TogetherScreen.kt` (`1,354`), `SettingsScreen.kt` (`1,354`), `connect_session.rs` (`1,343`), `AppRoot.kt` (`1,330`), `LibraryHome.kt` (`1,318`), `AppSettings.kt` (`1,289`), `VideoFullScreen.kt` (`1,286`), `features.rs` (`1,222`), `audio_proxy.rs` (`1,210`), `PlayerPanes.kt` (`1,203`), `lib.rs` (`1,198`).
- Next safe slices: `App.tsx` remaining inline callbacks/bootstrap/views, `PlayerScreen.kt` (`PlayerLayout` inner panes), `PlaybackService.kt` stateless helpers (`averageKbps`/stats/preload), `crates/sonora-ytm/src/parse.rs`, and `crates/sonora-mix/src/features.rs`.

### 2026-12-27 22:50 +0530 | Monolith Split Batch 2 (8 Files) & Dependabot Triage (Pushed to `main` Only)
- Split 8 more monoliths without behavioral changes:
  - `crates/sonora-ytm/src/social.rs`: `2,498` -> `2,100` lines + `social/parse.rs` (`402`; 10 `pub(super)` helpers + moved doc comment).
  - `crates/sonora-ytm/src/stream.rs`: `2,304` -> `1,498` lines + `stream/select.rs` (`585`; 2 `pub(super)` helpers) + `stream/tests.rs` (`225`).
  - `crates/sonora-ytm/src/lyrics.rs`: `1,916` -> `605` lines + `lyrics/parse.rs` (`1,142`; 16 `pub(super)` helpers, 3 test-only gated behind `#[cfg(test)]`) + `lyrics/tests.rs` (`174`).
  - `crates/sonora-ytm/src/spotify_matcher.rs`: `1,766` -> `1,545` lines + `spotify_matcher/spotify_precision_tests.rs` (`220`).
  - `crates/sonora-core/src/connect_session.rs`: `1,662` -> `1,418` lines + `connect_session/tests.rs` (`243`).
  - `launcher/src-tauri/src/audio_proxy.rs`: `1,500` -> `1,290` lines + `audio_proxy/tests.rs` (`209`).
  - `app/src/main/java/com/sonora/ui/BottomChrome.kt`: `1,563` -> `1,105` lines + `BottomDockParts.kt` (`565`; widened `TabOrb` and `MINI_ROW` to `internal`).
  - `app/src/main/java/com/sonora/ui/browse/BrowseScreens.kt`: `1,700` -> `1,025` lines + `BrowseCollection.kt` (`798`; widened `LIST_PARALLAX` to `internal`, replaced 2 moved em dashes).
- Triaged all `39` open Dependabot alerts via `gh api`: **100% live in `web/pnpm-lock.yaml`** (`1` critical, `27` high, `11` medium across `css-what`, `domutils`, `happy-dom`, `minimatch`, `react-router`, `semver`, `tar`, `vite`). Zero alerts in Rust `Cargo.lock`, Android Gradle, or desktop `launcher/package-lock.json`.
- Verified: `cargo test -p sonora-ytm -p sonora-core --offline` (**0 warnings; `69/69` (1 ignored), `73/73`**); `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib` (**`19/19` (1 ignored)**; `Cargo.lock` restored clean); `.\gradlew.bat :app:compileDebugKotlin --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL**, `2m 19s`, 0 warnings on touched files). Pushed to `origin/main` only (no `release` build triggered).

### 2026-12-27 22:30 +0530 | `release` Branch Workflow & 6 More Monolith Splits `[skip ci]`
- Switched `.github/workflows/release.yml` `on.push.branches` from `["main"]` to `["release"]`, updated version-stamp pushback to `release` (also staging `Cargo.lock` and `launcher/package-lock.json` so lockfiles stay aligned with `set-version.mjs`), and updated `desktop-release.yml`, `pages.yml`, `docs/releases.md`, and `README.md` to match. Everyday development pushes to `main` no longer trigger Windows/Android release builds; push/fast-forward `release` when ready to ship.
- Noted earlier CI run `52128591979` (`240f94a1`) passed `1,578/1,579` Android tests; the sole failure was the recurring timing flake `ConnectSessionTest > aPausedDeviceStartingConnectAgainDoesntTakeTheMusicBack`.
- Split 6 more monoliths cleanly without behavioral changes:
  - `app/src/main/java/com/sonora/ui/library/LibraryHome.kt`: `2,477` -> `1,384` lines + `LibraryPages.kt` (`1,218`; widened `PlaylistRow` and `SaveToAccountDialog` to `internal`).
  - `app/src/main/java/com/sonora/ui/player/PlayerParts.kt`: `2,197` -> `1,460` lines + `PlayerWidgets.kt` (`897`; widened 7 shared declarations to `internal`).
  - `crates/sonora-ytm/src/lib.rs`: `2,625` -> `601` lines + `parse.rs` (`1,547`, `pub(crate) struct PageCredit` + 3 `pub(crate)` test helpers) + `tests.rs` (`481`).
  - `crates/sonora-wasapi/src/engine.rs`: `1,852` -> `1,532` lines + `engine/pcm.rs` (`323`).
  - `crates/sonora-core/src/ffi.rs`: `2,297` -> `1,984` lines + `ffi/tests.rs` (`312`, adjusted `../../../../web/` vector paths).
  - `launcher/src/App.tsx`: `8,626` -> `8,502` lines + `components/views/{explore,history,liked}.tsx` (`118`, `103`, `106` lines; removed unused `regionOptions` import).
- Verified: `cargo test -p sonora-ytm -p sonora-wasapi -p sonora-core --offline` (**0 warnings; `69/69` (1 ignored), `7/7`, `73/73`**; `Cargo.lock` restored clean); `.\gradlew.bat :app:compileDebugKotlin --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL**, `2m 32s`, pre-existing warnings only); `npm --prefix launcher run build` (**exit 0, 0 chunk warnings**, `index` `418.95 kB`) + `npm --prefix launcher test` (**`15/15` passed**); `NEW_DIFF_EM=0`.

### 2026-12-27 20:44 +0530 | Cache Cleanup, Vite Zero-Warning Split, `PlayerChrome.kt` Split, CSS `rgba()` Tokens & 24 More `CancellationException` Fixes
- Deleted stale `target/debug/` cache (`53,938,574,118` B / ~`50.2 GiB` reclaimed; verified `EXISTS=False`).
- Added 17 `rgba()` custom properties (`--offwhite-a08..a28`, `--white-a08..a72`, `--shadow-a22..a52`) to `launcher/src/styles/tokens.css` and replaced `144` repeated `rgba()` literals across `discover.css` (`62`), `polish.css` (`23`), `layout.css` (`13`), `surfaces.css` (`13`), `player.css` (`12`), `hero.css` (`10`), `dock.css` (`7`), `panels.css` (`2`), and `wrapped.css` (`2`).
- Moved `toRoomTrack` / `fromRoomTrack` into `launcher/src/utils/appHelpers.ts` (`179` lines), lazy-loaded `FullscreenPlayer`, `SettingsView`, `TogetherView`, and `ReplayView` (`./components/views/replay`) via `React.lazy` + `React.Suspense`, and switched `launcher/vite.config.ts` to function-based `manualChunks` (`react`, `motion`, `icons`). Cleared the Vite `500 kB` chunk warning completely: `index` `417.55 kB` (`120.91 kB` gzip), `react` `223.24 kB`, `motion` `185.25 kB`, `replay` `43.65 kB`, `icons` `36.56 kB`, `SettingsView` `34.37 kB`, `FullscreenPlayer` `14.02 kB`, `TogetherView` `10.49 kB`.
- Split `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt` (`3,423` -> `2,677` lines) into `PlayerChrome.kt` (`895` lines), widening 22 shared symbols (including `holdTouches()`) to `internal`.
- Fixed `24` additional genuine `CancellationException`-swallowing `runCatching` sites across `core/`: `MusicRepository.kt` (6), `LrcRed.kt` (3), `JapaneseReadings.kt` (2), `Podcasts.kt` (2), `Radio.kt` (2), `Recognizer.kt` (2), `UpdateLock.kt` (2), `PlaybackService.kt` (2), `AutoEq.kt` (1), `LibraryArtwork.kt` (1), `SponsorBlock.kt` (1).
- Verified: `npm --prefix launcher run build` (**exit 0, 0 chunk warnings**) + `npm --prefix launcher test` (**`15/15` passed**); `.\gradlew.bat :core:compileDebugKotlin :app:compileDebugKotlin --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL**, `core` in earlier run + `app` in `55s`); `NEW_DIFF_EM=0`; protected paths (`.env*`, `.vscode`, `kuberbassi`, `Cargo.lock`, `AudioDsp.kt`) clean.

### 2026-12-27 20:31 +0530 | `sonora-db` & `runtime.rs` Splits, CSS Hex Tokens, Vite Chunks & `CancellationException` Fixes (Uncommitted Local)
- Split `crates/sonora-db/src/lib.rs` (`2,810` -> `837` lines) into `history.rs` (`487`), `playlists.rs` (`710`), `backup.rs` (`336`), and `tests.rs` (`450`).
- Split `crates/sonora-core/src/runtime.rs` (`3,330` -> `1,905` lines) into `runtime/{playlists,subsonic,sync_backup,tests}.rs` (`214`, `158`, `689`, `378` lines), marking `SubsonicStatus::{from_config, disconnected}` `pub(super)`.
- Added `--paper-light` (`#f7f7f5`) and `--prism-sky` (`#38bdf8`) to `launcher/src/styles/tokens.css` and replaced `73` repeated raw hex occurrences across `discover.css` (`37`), `surfaces.css` (`18`), `polish.css` (`8`), `layout.css` (`6`), and `hero.css` (`4`) with canonical `var(--...)` tokens (`--graphite`, `--offwhite`, `--paper-light`, `--prism-sky`).
- Added vendor `manualChunks` (`react`, `motion`, `icons`) in `launcher/vite.config.ts`, reducing main bundle `index` from `909.97 kB` (`271.86 kB` gzip) to `756.62 kB` (`222.67 kB` gzip).
- Fixed 6 real `CancellationException`-swallowing `runCatching` sites around suspending calls in `core/src/main/java/com/sonora/data/account/AccountStore.kt` (lines 92, 94, 289) and `core/src/main/java/com/sonora/cast/Cast.kt` (lines 201, 212, 221) using the repo's `.onFailure { if (it is kotlinx.coroutines.CancellationException) throw it }` pattern.
- Verified: `cargo test -p sonora-db --offline` (**0 warnings; `13 passed; 0 failed`**); `cargo test -p sonora-core --offline` (**0 warnings; `73 passed; 0 failed`**; `Cargo.lock` restored clean); `npm --prefix launcher run build` (**exit 0**) + `npm --prefix launcher test` (**`15/15` passed**); `.\gradlew.bat :core:compileDebugKotlin --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL** in `26s`, 1 pre-existing unrelated warning in `Cast.kt:327`). `EM_DASH=0`. No commits or pushes performed.

### 2026-12-27 20:23 +0530 | `integrations/` Split, Android `SonoraColors` Centralization & `App.tsx` Helpers Slice #1 (Uncommitted Local)
- Verified `launcher/src-tauri/src/integrations.rs` (`1,868` -> `1,417` lines) split into `launcher/src-tauri/src/integrations/{browse,library,local}.rs` (`109`, `220`, `144` lines): added missing `fill_missing_track_durations` / `format_duration_sec` imports in `library.rs`, removed 6 unused imports across `integrations.rs`, `library.rs`, and `local.rs`, and trimmed the trailing blank line at EOF in `integrations.rs`.
- Created `app/src/main/java/com/sonora/ui/theme/Colors.kt` (`80` lines, `object SonoraColors`) and centralized all hardcoded `Color(0x...)` literals across `app/src/main/java/com/sonora/ui/` outside `ui/theme/` (`REMAINING_UI_COLOR_LITERALS=0`): initial 5 files (`BottomChrome.kt`, `ConnectionBanner.kt`, `Glass.kt`, `PlayerParts.kt`, `AccountCards.kt`) plus remaining 28 files (`PlayerDesigns.kt`, `AutomixView.kt`, `SongSheets.kt`, `CommunityBanner.kt`, `Replay.kt`, `SignalPath.kt`, `AudioAddonsSheet.kt`, `SignInPage.kt`, `AudiobooksScreen.kt`, `LibraryHome.kt`, `LibraryShortcuts.kt`, `FloatingCard.kt`, `PlayerScreen.kt`, `TelegramScreen.kt`, `TogetherScreen.kt`, `DiscordLoginScreen.kt`, `BrowseScreens.kt`, `OpeningReveal.kt`, `PageButtons.kt`, `PlaylistCover.kt`, `PlaylistPicker.kt`, `Poster.kt`, `UpdateDot.kt`, `LibraryScreens.kt`, `PlaylistTools.kt`, `ReplayPage.kt`, `LyricsView.kt`, `RadioMixesScreen.kt`). Existing `internal val` aliases were preserved pointing to `SonoraColors.*` to avoid touching unrelated callers.
- Extracted 13 pure helpers/constants from `launcher/src/App.tsx` (`8,724` -> `8,615` lines) into `launcher/src/utils/appHelpers.ts` (`148` lines): `RECENT_CONTEXTS_STORAGE_KEY`, `PlaybackContextRef`, `isRegularSpotifyPlaylist`, `mixSortRank`, `sortMixItemsByNumber`, `formatRuntimeSummary`, `cleanShelfArtist`, `isArtistCard`, `inferToastVariant`, `parseDurationTextSec`, `connectTrack`, `localTrack`, `loadStoredContexts`.
- Verified: `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib` (**0 errors, 0 warnings; `19 passed; 0 failed; 1 ignored`**; `Cargo.lock` restored clean); `.\gradlew.bat :app:compileDebugKotlin --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL** in 1m 52s; 5 pre-existing unrelated warnings); `npm --prefix launcher run build` (**exit 0**, `index-BOUWkTzA.js` `909.97 kB` / `271.86 kB` gzip, `index-C3N1aShy.css` `259.74 kB` / `50.12 kB` gzip); `npm --prefix launcher test` (**`15/15` passed**); `REMAINING_UI_COLOR_LITERALS=0`; `EM_DASH_HITS=0`. No commits or pushes performed.

### 2026-12-27 20:15 +0530 | Simple CSS Names, `SubViews.tsx` & `social.rs` Splits (Uncommitted Local)
- Renamed all 10 `launcher/src/styles/*.css` modules to short lowercase names (`tokens.css`, `layout.css`, `panels.css`, `dock.css`, `player.css`, `wrapped.css`, `hero.css`, `discover.css`, `surfaces.css`, `polish.css`) and updated `launcher/src/styles.css` manifest + `launcher/AGENTS.md`.
- Split `launcher/src/components/SubViews.tsx` (`1,807` lines) into `launcher/src/components/views/{radio,replay,downloads,search}.tsx` (`106`, `839`, `218`, `653` lines) plus a 4-line barrel re-export.
- Split `crates/sonora-ytm/src/social.rs` (`2,926` -> `2,499` lines) into `social/{lastfm,listenbrainz,radio,tests}.rs` (`140`, `68`, `104`, `139` lines), removing 3 now-unused imports from `social.rs`.
- Verified: `npm --prefix launcher run build` (`BUILD_EC=0`), `npm --prefix launcher test` (`15/15`), `cargo test -p sonora-ytm --offline` (`69 passed, 0 failed, 1 ignored`). No commits or pushes performed.

### 2026-12-27 20:11 +0530 | Split `styles.css`, Sync Lockfiles in `set-version.mjs` & Comment Cleanup Slice #4 (Uncommitted Local)
- Split `launcher/src/styles.css` (`11,056` lines) into 10 brace-safe, byte-exact ordered CSS modules under `launcher/src/styles/01-tokens-and-base.css`..`10-ambient-analytics-and-polish.css` (`BYTE_EQ=True`); `styles.css` is now an 11-line `@import` manifest. Updated `launcher/AGENTS.md`.
- Updated `scripts/release/set-version.mjs` to also stamp `launcher/package-lock.json` (`version` + `packages[""].version`) and the 11 `sonora-*` workspace crate entries in `Cargo.lock` so future releases do not drift lockfiles.
- Completed Comment Cleanup Slice #4 (zero non-comment lines touched, total `-776` lines; Slices #1-#4 grand total `-2,831` lines):
  - `core/src/main/java/com/sonora/playback/PlaybackService.kt`: `4,296` -> `3,918` (`-378`).
  - `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt`: `3,609` -> `3,423` (`-186`).
  - `app/src/main/java/com/sonora/ui/player/PlayerParts.kt`: `2,409` -> `2,197` (`-212`).
- Verified: `npm --prefix launcher run build` (**passed**, `index-C3N1aShy.css` `259.74 kB` / `50.12 kB` gzip); `npm --prefix launcher test` (**15/15 passed**); `set-version.mjs` temp fixture (`LOCK_VER=0.5.2`, `ROOT_PKG_VER=0.5.2`, `cargoLockMatches=11`, dry-run `exit 0`); `.\gradlew.bat :core:compileDebugKotlin :app:compileDebugKotlin --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL**, also covering `PlayerConnection.kt:127`). No commits or pushes performed.

### 2026-12-27 20:03 +0530 | Zero Rust Prod `.unwrap()`, Portable NDK Script & Comment Cleanup Slice #3 (Uncommitted Local)
- Eliminated the last 3 non-test `.unwrap()` calls across all 10 Rust crates (`REMAINING_RS_PROD_UNWRAP=0`): `crates/sonora-core/src/queue.rs` (1) and `crates/sonora-wasapi/src/engine.rs` (2).
- Replaced hardcoded default NDK path in `scripts/build-android-core.ps1` with `$env:ANDROID_NDK_HOME` / `$env:ANDROID_NDK_ROOT` / `$env:ANDROID_HOME` / `$env:LOCALAPPDATA` fallback.
- Completed Comment Cleanup Slice #3 (zero logic changes; verified with token-equality checks and comment-only diff inspection, total `-748` lines):
  - `core/src/main/java/com/sonora/data/settings/AppSettings.kt`: `1,581` -> `1,408` (`-173`).
  - `core/src/main/java/com/sonora/playback/mix/MixAnalysis.kt`: `1,414` -> `1,215` (`-199`).
  - `core/src/main/java/com/sonora/playback/PlayerConnection.kt`: `1,166` -> `1,020` (`-146`).
  - `core/src/main/java/com/sonora/playback/Crossfade.kt`: `1,162` -> `1,036` (`-126`).
  - `app/src/main/java/com/sonora/ui/player/PlayerVideo.kt`: `797` -> `693` (`-104`).
- Verified: `cargo test -p sonora-wasapi -p sonora-core --offline` (`sonora-core` 73/73, `sonora-wasapi` 7/7, 0 failed); `.\gradlew.bat :core:testDebugUnitTest --tests '*Settings*' --tests '*MixAnalysis*' --tests '*Crossfade*' --tests '*PlayerConnection*' :app:compileDebugKotlin --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL**, `MixAnalysisTest` 22/22 passed, 0 failed, 0 skipped; note `*Settings*`/`*Crossfade*`/`*PlayerConnection*` matched no test classes in `:core`, covered by compilation). No commits or pushes performed.

### 2026-12-27 19:58 +0530 | Docs Consolidation to `docs/` & Comment Cleanup Slice #2 (Uncommitted Local)
- Reorganized all project markdown docs under `docs/` with minimal lowercase names (leaving only `README.md` + tool-discovered `AGENTS.md` at repo root):
  - Merged `docs/RELEASING.md` + `RELEASE_STANDARD.md` + `RELEASE_INTEGRATION_GUIDE.md` into `docs/releases.md`.
  - Merged `docs/RUSTCORE_MIGRATION_MATRIX.md` + `docs/SONORA_MIGRATION_TRACKER.md` into `docs/migration.md`.
  - Moved/renamed `SONORA_IMPLEMENTATION_TRACKER.md` -> `docs/tracker.md`, `SONORA_COMPLETION_ROADMAP.md` -> `docs/roadmap.md`, `docs/ENGINEERING_QUALITY_AND_CLEANUP_AUDIT.md` -> `docs/quality.md`.
  - Updated references in `AGENTS.md`, `README.md`, `docs/quality.md`, `.github/workflows/release.yml`, and `launcher/src-tauri/src/updater.rs`.
- Completed Comment Cleanup Slice #2 (zero logic changes; GPL-3.0 upstream credit and non-obvious invariants preserved):
  - `core/src/main/java/com/sonora/data/lossless/TrackMatcher.kt`: `945` -> `477` lines.
  - `core/src/main/java/com/sonora/data/library/LibraryStore.kt`: `806` -> `507` lines.
  - `core/src/main/java/com/sonora/playback/AudioLevels.kt`: `611` -> `406` lines.
- Verified: `.\gradlew.bat :core:testDebugUnitTest --tests '*TrackMatcher*' --tests '*AudioLevels*' --tests '*LibrarySnapshot*' --tests '*LikedMerge*' --tests '*PlaylistSync*' --offline --no-daemon --console=plain` -> **BUILD SUCCESSFUL** (5 suites, **51 passed, 0 failed, 0 errors, 0 skipped**: `TrackMatcherTest` 10, `AudioLevelsTest` 12, `LibrarySnapshotTest` 1, `LikedMergeTest` 7, `PlaylistSyncTest` 21). No commits or pushes performed; uncommitted Last.fm changes remain intact.

### 2026-12-27 19:49 +0530 | Outdated Docs Cleanup, README/Site/License Audit & First Comment-Cleanup Slice (Uncommitted Local)
- Added two follow-up workstreams to `docs/ENGINEERING_QUALITY_AND_CLEANUP_AUDIT.md` (Section 8): (A) phased comment cleanup & crisp style rewrite (measured `31,429` comment lines across `296,090` prod lines = `10.6%`; mandatory safety/license headers preserved, `AudioDsp.kt` protected) and (B) docs/README/license attribution/landing page maintenance.
- Removed outdated `.md` files: `docs/archive/{SETTINGS_AUDIO_AUDIT,SETTINGS_INVENTORY,SYNC_HANDOFF}.md` and 5 unreferenced `web/docs/` scratch notes (`app-parity.md`, `lyrics.md`, `queue-and-player.md`, `spotify-and-discord.md`, `youtube-signin.md`). Retained the 3 `web/docs/` notes still cited in code comments (`apple-music-dom.md`, `kira-notes.md`, `youtube-playback.md`).
- Updated `README.md` (fixed release CI description for `release.yml` on push to `main`, added `web/` & `services/lossless-addon/`, documented 4 free-tier Last.fm endpoints + Ed25519 updates, linked active docs, added GPL-3.0 upstream `OpenTune`/`InnerTune` attribution). Kept `LICENSE` verbatim per GPL-3.0 FSF terms.
- Updated `site/index.html` (corrected JSON-LD platform list to remove unshipped macOS/Linux desktop claim; removed internal `Matt Brushed Metal` jargon) and `site/assets/site.css` header comment.
- Completed Comment Cleanup Slice #1 on `shared/src/jvmMain/kotlin/com/sonora/data/model/Models.kt` (`580` -> `245` lines; removed essay KDocs, em dashes, and stale `BitChord` mention while keeping non-obvious invariants).
- Checks executed: `python scripts/check-social-preview.py` -> `Social preview valid: 1200x630, 124,990 bytes` (`SOCIAL_EC=0`); `.\gradlew.bat :shared:jvmTest --offline --no-daemon --console=plain` -> **BUILD SUCCESSFUL** (`12` passed, `0` failed, `0` errors, `0` skipped). No commits or pushes performed; uncommitted Last.fm changes remain intact.

### 2026-12-27 19:24 +0530 | `kuberbassi/` Cleanup, Skill Standardization & Engineering Quality Audit (Uncommitted Local)
- Verified zero keys, keystores, `.env` files, or source references inside the untracked `kuberbassi/` folder (~128 MB), archived 3 clean Sonora audit docs to `docs/archive/` (`SETTINGS_AUDIO_AUDIT.md`, `SETTINGS_INVENTORY.md`, sanitized `SYNC_HANDOFF.md`), promoted 15 curated Sonora skills (including `rust-audio-core`) into `.agents/skills/` with `.agents/skills/README.md`, and deleted `kuberbassi/` (`Test-Path kuberbassi` -> `False`).
- Added comprehensive evidence-backed audit at `docs/ENGINEERING_QUALITY_AND_CLEANUP_AUDIT.md` covering folder/`fastlane/`/`scripts/` inventory (confirming `fastlane/` is actively referenced by `app/build.gradle.kts:27` and `.github/workflows/pages.yml:65`), `target/debug/` disk usage (`45.0 GB`), remaining Kotlin-to-Rust packages, top 25 monolith files + split plans, centralized styles/colors/fonts/components metrics (`1,678` hardcoded TS/CSS colors, `503` `!important` in `styles.css`, `94` Kotlin `Color(0x...)` outside `ui/theme/`, `38` font declarations), and an honest code quality evaluation (`RS_PROD_UNWRAP=3`, `ts_any=5`, `628` test files, `86` heuristic `suspend` `runCatching` sites).
- Kept existing uncommitted Last.fm browser-auth changes untouched (`RustCore.kt`, `LastFm.kt`, `LastFmDialog.kt`, `LastFmTest.kt`). No commits, pushes, builds, or deletes outside `kuberbassi/` occurred.

### 2026-12-27 17:18 +0530 | Switch Android Last.fm Sign-In to Free-Tier Browser Token Flow (Uncommitted Local)
- Removed `auth.getMobileSession` (in-app username/password sign-in) and disabled live `track.getInfo` requests on Android so both Windows and Android strictly call only Last.fm's 4 free-tier-exempt endpoints (`auth.getToken`, `auth.getSession`, `track.updateNowPlaying`, `track.scrobble`).
- Updated files (uncommitted locally pending user's new Last.fm API key configuration):
  - `core/src/main/java/com/sonora/core/RustCore.kt`: added `lastFmStartAuthResult` and `lastFmFinishAuthResult` wrappers over `dispatchContract` so error messages (including `"Waiting for Last.fm approval..."`) propagate cleanly.
  - `core/src/main/java/com/sonora/data/lastfm/LastFm.kt`: replaced `signIn(username, password)` with `startAuth(): Result<AuthChallenge>` and `finishAuth(token): Result<String>` backed by `RustCore` (with signed HTTPS GET fallback when `!RustCore.available`), strict `https://www.last.fm/api/auth/` URL validation, automatic scrobble queue flush on completion, preserved existing `K_KEY`/`K_SECRET`/`K_SESSION`/`K_USER` sessions, and disabled `trackWiki` (`return null`; Wikipedia continues supplying song write-ups in `SongInfo.kt`).
  - `app/src/main/java/com/sonora/ui/settings/LastFmDialog.kt`: replaced username/password fields with desktop-matching browser approval UX ("Continue with Last.fm", 2.5s auto-polling up to 48 attempts, "Open browser again", manual "I allowed access", error/status feedback, and Cancel cleanup).
  - `core/src/test/java/com/sonora/data/lastfm/LastFmTest.kt`: added `browserAuthHelpersValidateUrlAndPendingApproval` and `trackWikiStaysDisabledWithoutCallingProEndpoints`.
- Verification executed:
  - `.\gradlew.bat :core:testDebugUnitTest --tests '*LastFmTest' --tests '*SongWikiTest' :app:compileDebugKotlin --offline --no-daemon --console=plain`: **BUILD SUCCESSFUL** (`LastFmTest` 5/5 passed, `SongWikiTest` 4/4 passed, 0 failures, 0 skipped).
  - `git grep` across `crates/`, `launcher/`, `app/`, `core/`, and `web/desktop/`: confirmed 0 live calls to `auth.getMobileSession` or `track.getInfo` remain.
- CI status check on earlier runs:
  - `Release` run `52004268639` (`df411cc9`): `prepare=success`, `tdlib / build=success`, `windows=success`, `android=failure` (`1577` tests, 1 timing failure at `ConnectSessionTest.kt:643` `aPausedDeviceStartingConnectAgainDoesntTakeTheMusicBack`).
  - Earlier manual `Test APK (no release)` run `52002977008` (`230e0d27`): **succeeded** (`Sonora-v0.5.0-preview-android` uploaded).
  - Earlier manual `CI` run `52002980321` (`230e0d27`): `android-ui=success`, `tdlib / build=success`, `rust-core=success` (`sonora-tauri-windows` uploaded), `build=failure`.

### 2026-12-27 01:58 +0530 | Commit & Push Consolidation Fixes for Fresh v0.5.2 Desktop + APK Builds
- Confirmed `Release` run `52001048950` (`5a80ba0f`) completed with `success` and published `Sonora v0.5.1` (`https://github.com/kuberbassi/Sonora/releases/tag/v0.5.1`) with all 6 standardized assets (`Sonora-0.5.1-android-universal.apk` `128,265,397` B, `Sonora-0.5.1-windows-x64-setup.exe` `8,126,350` B, `Sonora-0.5.1-windows-x64.msi` `11,710,464` B, `Sonora-0.5.1-windows-x64-portable.exe` `32,586,240` B, `checksums-sha256.txt` `401` B, `checksums-sha256.txt.sig` `88` B), stamping `a0a76667` (`chore(release): v0.5.1 [skip ci]`), followed by `Website` run `52003881953` (`success`).
- Also noted on manual `CI` run `52002980321` (`230e0d27`): `android-ui=success`, `tdlib / build=success`, `rust-core=in_progress`, `build=failure` (logs unavailable until completion).
- Per user approval, committing the 6 backup/sync consolidation edits plus this tracker update, rebasing onto `origin/main` (`a0a76667`), and pushing to trigger fresh GitHub Actions desktop + APK builds (`release.yml`).

### 2026-12-27 01:48 +0530 | Final Consolidation Pass: Backup/Sync Hardening, Release Exe Rebuild & CI Builds Triggered (6 Uncommitted Local Edits)
- Commits `5a82d494`, `d35f83c1`, `730fd3e9`, `5a80ba0f`, and `230e0d27` are pushed on `origin/main` (including `keys/desktop-update-ed25519.pem`, release hardening, Space-bar/tray/recovery/lyrics fixes, Discord RPC alignment, and `RELEASE_STANDARD.md` / `RELEASE_INTEGRATION_GUIDE.md`). No new commits, pushes, tags, releases, installs, or uninstalls were performed in this pass.
- Applied 6 targeted uncommitted local consolidation fixes:
  - `crates/sonora-core/src/backup.rs`: unique sibling temp/backup names (`PID + AtomicU64 seq + subsec_nanos`) in `write_file_atomic`; added `backup_handles_empty_and_large_multi_year_datasets` (empty round-trip, 5,000 play-history rows with checksum + exact 10,000 min Wrapped total, mid-stream truncation rejection).
  - `crates/sonora-core/src/runtime.rs`: `sync_library_and_settings` tracks `relays_reachable` and returns `CoreError::Io(ErrorKind::NotConnected, ...)` without advancing `last_sync_ms` when no relay is reachable; playlist merge diffs `name`, `description`, `cover_url`, `folder_id`, and `pinned` before writing so unchanged rows preserve ordering; strengthened `backup_v2_exports_restores_clean_and_merges_idempotently_with_wrapped_totals` to open and `verify_integrity()` on the pre-restore SQLite snapshot.
  - `launcher/src-tauri/src/device_connect.rs`: background sync failure now emits `"sonora://sync-error"`; `default_backup_path` uses `unique_backup_path(dir, ts_ms)` (`Sonora-backup-v2-{day}-{sec_of_day:05}.json`, appending `-2`, `-3`, ... on collision) + unit test `default_backup_path_avoids_overwriting_existing_file`.
  - `app/src/main/java/com/sonora/ui/settings/BackupWrite.kt`, `SettingsScreen.kt`, `BackupWriteTest.kt`: added `MAX_BACKUP_IMPORT_BYTES` (64 MiB) and chunked `readBackupBounded(input, maxBytes)` wired into the Android backup import picker, plus `boundedReaderAcceptsValidBackupAndRejectsOversizedOrMissing`.
- Fresh local verification executed:
  - `cargo test -p sonora-db --offline`: 13 passed, 0 failed, 0 ignored.
  - `cargo test -p sonora-ytm --offline`: 69 passed, 0 failed, 1 ignored.
  - `cargo test -p sonora-core --offline`: 73 passed, 0 failed, 0 ignored.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: 19 passed, 0 failed, 1 ignored.
  - `cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`: passed (`target/release/sonora-launcher.exe`, `32,727,040` B, `2026-12-26T20:16:51.2389659Z`, `ProductVersion=0.5.0`, `EMBEDDED_PEM_RAW=True`, `EMBEDDED_PEM_CRLF=True`, `EMBEDDED_PUBKEY_BODY=True`). Installed `<LOCALAPPDATA>\Sonora\sonora-launcher.exe` (PID `22780`, `30,929,920` B, `d255013a`) untouched.
  - `npm --prefix launcher test`: 15 passed, 0 failed.
  - `npm --prefix launcher run build`: passed (`index-BDKjQf6N.js` `909.97 kB` / `271.90 kB` gzip, pre-existing Vite chunk warning).
  - Android Gradle backup/sync tests (`--offline --no-daemon --console=plain`): `:core:testDebugUnitTest` 22 suites / 163 tests passed, 0 failed, 0 skipped; `:app:testDebugUnitTest` (`BackupWriteTest`) 4 passed, 0 failed, 0 skipped.
  - `git diff --check`: exit 0; Python em-dash/secret/machine-path scan on the 6 modified files: clean.
- GitHub Actions builds (non-publishing runs triggered against `230e0d27`, so they do NOT include the 6 uncommitted local edits):
  - `Test APK (no release)` (`preview.yml`): run `52002977008` (`https://github.com/kuberbassi/Sonora/actions/runs/52002977008`), `tdlib / build=success`, `apk=queued` (artifact `Sonora-v0.5.0-preview-android`).
  - `CI` (`ci.yml`): run `52002980321` (`https://github.com/kuberbassi/Sonora/actions/runs/52002980321`), `android-ui`/`tdlib / build`/`rust-core` `in_progress` (Windows artifact `sonora-tauri-windows`).
  - Prior push-triggered `Release` run `52001048950` (`5a80ba0f`, `https://github.com/kuberbassi/Sonora/actions/runs/52001048950`): `prepare=success`, `tdlib / build=success` (`tdlib-android` `28,387,419` B), `windows=success` (`release-windows` `31,393,816` B), `android=in_progress`.
- Known gaps: `:app:lintDebug` not re-run locally; local `:app:assembleRelease` blocked by absent `third_party/tdlib/out/jniLibs`; `ci.yml` `build` job omits Rust host/ABI build steps; Android `LibraryDocument` restore schema omits desktop-only `folders`, `spotify_syncs`, `followed_artists`, and `liked_timestamps`; `App.tsx` lacks a dedicated background `"sonora://sync-error"` banner; physical phone (`26630a25`) and manual audible desktop acceptance remain pending.

### 2026-12-27 01:31 +0530 | Align Discord Rich Presence Across Android & Web Desktop (Uncommitted Local)
- Removed `large_text` from `core/src/main/java/com/sonora/data/discord/DiscordRpc.kt` and `web/desktop/src/main/discord.ts` (matching Windows `discord_ipc.rs`; `web/extension/lib/discord.ts` already sent `large_text: null`).
- Aligned `LOGO_URL` on Android and Web Desktop to `https://raw.githubusercontent.com/kuberbassi/Sonora/main/site/img/sonora-logo-current.png` (matching Windows desktop).
- Updated `core/src/test/java/com/sonora/data/discord/DiscordRpcTest.kt` and `web/desktop/src/main/rules.test.ts` to assert `large_text` is omitted/null.
- Verified: `node --test web/desktop/src/main/rules.test.ts` (**9/9 passed**); `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.discord.DiscordRpcTest" --offline --no-daemon --console=plain` (**BUILD SUCCESSFUL**; pre-existing warning at `DiscordRpc.kt:306` untouched); `git diff --check` exit `0`.

### 2026-12-27 01:27 +0530 | Fix Duplicate Song Title on Desktop Discord Rich Presence (Uncommitted Local)
- Removed `"large_text": details` from `launcher/src-tauri/src/discord_ipc.rs` (Discord renders `assets.large_text` as line 3 of Listening `type: 2` cards, duplicating the bold song title underneath the artist). Extracted `build_presence_payload` and added `presence_payload_omits_duplicate_large_text`.
- Verified: `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib discord_ipc` -> **1 passed, 0 failed** (`TEST_EC=0`); `git diff --check -- launcher/src-tauri/src/discord_ipc.rs` exit `0`.
- Note: Android (`DiscordRpc.kt:276`, sets `large_text` only when `album` is non-blank) and Web desktop (`web/desktop/src/main/discord.ts:91`, falls back `album ?? title`) were left untouched. Live Discord card updates after rebuilding and running the new desktop exe.

### 2026-12-27 00:18 +0530 | Cross-Platform Playback & Lyrics Reliability Audit (Uncommitted Local, No Commit / Push)
- **Version forensics (installed exe left untouched, PID `22780` running):**
  - Installed desktop exe: `<LOCALAPPDATA>\Sonora\sonora-launcher.exe` (`30,929,920` B, mtime `2026-12-25 20:19:08 +05:30`, `ProductVersion=0.5.0`) matches GitHub `v0.5.0` **prerelease** (`isPrerelease=true`, published `2026-12-25T14:40:49Z`, `targetCommitish=d255013ad1e42ceb65b1df9cefadc4e8b6d3f7e1`, portable size `30,929,920` B; Windows assets only, no APK). Installed binary is **17 commits behind `03dd9b22`** plus uncommitted local edits.
  - Local release exe: `target/release/sonora-launcher.exe` (`32,748,544` B, mtime `2026-12-26 22:45:19 +05:30`, `ProductVersion=0.5.0`, built prior to this pass).
- **Root causes found & fixed (minimal changes, zero DSP/audio-quality edits, zero commits/pushes):**
  1. **Desktop Space-bar re-minimize, tray restore, `mediaSession`, and listener churn:**
     - `launcher/src/App.tsx`: added `e.currentTarget.blur()` to `.win-btn` / `.mac-dot` titlebar buttons plus `window` `focus` handler blurring sticky window-control focus so Space never re-minimizes after restore; ignored `e.repeat` on `Space`/`m`/`l`/`q`/`f` (preserving inputs, dialogs, menus, and buttons); fixed `navigator.mediaSession` `"play"`/`"pause"` to check `playingRef.current`; moved `keydown` + 4 Tauri `listen(...)` + `mediaSession` into a mount-only `useEffect` reading `shortcutCtxRef` with a `disposed` guard.
     - `launcher/src-tauri/src/tray.rs`: added `restore_main_window` (`unminimize()` + `show()` + `set_focus()`) and `should_hide_on_tray_click(is_visible, is_minimized)` (unit-tested) so clicking the tray icon on a minimized window restores instead of hiding it.
  2. **Bounded playback recovery & auto-skip avoidance:**
     - Added pure `launcher/src/audio/recoveryPolicy.ts` (`classifyPlaybackFailure`, `nextRecoveryAction`, `recordHealthyPlaybackProgress`: `expired_url` 2x `400/1500ms`, `transient` 3x `600/1800/4000ms`, `permanent` 0x, `live` 5x `800..6000ms`, 15s healthy-advance reset).
     - Wired into `App.tsx` replacing single-shot `streamRetryRef` across `onTimeUpdate`, `onEnded` (radio, live HLS, premature EOF), `onError`, `activeVideoKey` catch, native WASAPI `st.ended` premature EOF, and Repeat One.
  3. **Canonical lyrics normalization, EOF clear & script alignment:**
     - `crates/sonora-ytm/src/lyrics.rs`: added `parse_lrc_with_duration` (`[offset:±ms]`, gap-marker end capping, duration clamping), hardened `parse_lrc_timestamp` (`secs < 60`, ASCII-digit fraction check), hardened `clean_bundle` (strips stray `[mm:ss.xx]` tags and `\r\n` / `\n{3,}` in `plain_lyrics`, demotes all-zero untimed "synced" lines to `plain_lyrics`, rejects last-line-past-duration even for `< 4` lines), cleaned QRC candidates, aligned `align_constant_shift` thresholds with Android (`700..10_000ms`, spread `350ms`, min matched `5`), added deterministic `bundle_sort_key`, `detect_lyrics_script`, and `active_lyric_index`, plus 10-fixture parity test.
     - `launcher/src/components/BeautifulLyrics.tsx`, `FullscreenPlayer.tsx`, `InspectorPane.tsx`: defaulted translation target to `""` (original provider script; Romanize toggle remains explicit so Windows does not silently swap Hindi to Hinglish while Android shows Hindi), added `trackKey` & `durationMs` props, reset clock on track change, removed broken `< 12_000` mid-song load cap, normalized `plain_lyrics`, and cleared `activeIndex` past final line / EOF.
- **Confirmed architectural gap still open (documented in P1):** Rust queries 4 lyrics providers (+ YTM fallback) whereas Android `LyricsRepository.kt` queries 12 providers with user-configured source ordering and `LyricsQuality.wordsTrusted`. Unifying provider selection/caching in `sonora-core` remains a follow-up.
- **Tracker reorganized:** replaced unstructured `Active Blockers` with prioritized **P0 / P1 / P2 / P3 / P4** tables preserving all historical entries verbatim.
- **Fresh verification executed:**
  - `cargo test -p sonora-ytm --offline`: **69 passed, 0 failed, 1 ignored** (`0.08s`; includes new 10-fixture lyrics test).
  - `cargo test -p sonora-core --offline`: **72 passed, 0 failed, 0 ignored** (`0.21s`).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: **17 passed, 0 failed, 1 ignored** (`0.04s`; includes `tray_click_restores_hidden_or_minimized_window` and `updater::tests` 4/4).
  - `npm --prefix launcher test`: **15 passed, 0 failed** (`248.3 ms`).
  - `npm --prefix launcher run build`: **passed** (`yt_worker.js` `482.1 kB`, `tsc --noEmit` exit 0, Vite `8.76s`, `index-BDKjQf6N.js` `909.97 kB` / `271.90 kB` gzip).
  - `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.lyrics.*" --offline --no-daemon --console=plain`: **20 suites, 137 tests, 0 failures, 0 errors, 0 skipped** (`54s`).
- **Not executed / still pending:** local `cargo build --release` rebuild after this pass, live audible desktop Space/window/tray/network-drop tests, live Hindi/Hinglish provider comparison across Windows + Android, and physical Android device testing. No commit, push, tag, release, secret change, key rotation, uninstall, or device install performed.

### 2026-12-26 22:50 +0530 | Targeted Release-Audit Fixes (Uncommitted Local, No Commit / Push)
- **Changes applied (strictly limited to requested evidence-backed items; no frontend splitting, no commit/push/tag/release/secret/key/device changes):**
  1. `.github/workflows/desktop-release.yml` checksum pattern fix: `checksums` job now strips the leading `v` (`ver="${TAG#v}"`), downloads `--pattern "Sonora-${ver}-*.sha256"` (matching the `desktop` job output names), asserts all 3 expected `.sha256` sidecars exist and are non-empty, sorts into `Sonora-$TAG-desktop-SHA256SUMS.txt` (preserving `v0.5.0` naming accepted by `updater.rs`), and updates the header comment from `checksums-sha256.txt` to `Sonora-{tag}-desktop-SHA256SUMS.txt` (+ `.sig`).
  2. `.github/workflows/desktop-release.yml` upfront key check: `release` job now validates `git show "${ref}:keys/desktop-update-ed25519.pem"` exists, is non-empty, and passes `openssl pkey -pubin -text -noout | grep -q "ED25519 Public-Key"` **before** creating any prerelease or starting the `windows-latest` runner.
  3. `scripts/release/set-version.mjs` inspection (no change required): all 11 `sonora-*` entries in `Cargo.lock` are already `0.5.0` (Cargo updates automatically on build; no workflow passes `--locked`). `launcher/package-lock.json` root `version` / `packages[""].version` remain `0.0.1` while `launcher/package.json` is `0.5.0`, which does not break `npm ci` (lockfileVersion 3 checks dependency specs, and CI `windows` passed on run `51974347660`). Left `set-version.mjs`, `Cargo.lock`, and `launcher/package-lock.json` untouched per minimal-change rule.
  4. Job timeouts & Rust caching review: added `timeout-minutes: 10` on `release.yml:prepare` and `desktop-release.yml:{release,checksums}`, and `timeout-minutes: 15` on `release.yml:release` (`android`/`windows`/`desktop` already `60`, `tdlib` `300`). Every non-reusable job across `release.yml`, `preview.yml`, `desktop-release.yml`, and `ci.yml` now has an explicit timeout. Did **not** add `swatinem/rust-cache@v2` (no workflow currently uses it, and multi-target Android NDK + host + Windows builds with embedded `CARGO_PKG_VERSION` / `update_pubkey.pem` add unnecessary cache invalidation complexity).
  5. `docs/RELEASING.md:62`: updated wording from "`keys/desktop-update-ed25519.pem` is committed" to "`keys/desktop-update-ed25519.pem` is present locally (recovered from `f0af50d5` and verified against the `v0.5.0` release signature, pending commit to Git)".
- **Validation executed (fresh, temp fixtures auto-cleaned):**
  - Manual desktop checksum + upfront pubkey fixture (`Git Bash`): old `Sonora-$TAG-*.sha256` matched `0` sidecars; new `Sonora-${ver}-*.sha256` matched `3`; end-to-end `sign-update-sums.sh` + `sha256sum -c` passed; missing sidecar rejected; `git show` pubkey check rejected missing (`rc=1`), invalid PEM (`rc=2`), non-Ed25519 EC key (`rc=2`), accepted valid Ed25519 (`rc=0`); workspace `keys/desktop-update-ed25519.pem` passed `ED25519 Public-Key` check (`FIXTURE_EC=0`).
  - Release scripts: `node scripts/release/next-version.mjs patch --json` -> `0.5.1` (`exit 0`); `set-version.mjs 0.5.1 --dry-run` (`exit 0`, `versionCode=5001`); `set-version.mjs bad-version --dry-run` rejected (`exit 1`).
  - Android cert pin matrix: **7/7 passed** (`PIN_EC=0`).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib updater`: **4/4 passed** (`UPDATER_TEST_EC=0`).
  - Structural YAML checks (`release.yml`, `preview.yml`, `desktop-release.yml`, `ci.yml`): 0 tabs, 0 em dashes, `missing_needs=[]`, `missing_timeouts=[]`.
  - `git diff --check`: exit 0. Preserved all existing uncommitted/untracked files (`AudioDsp.kt`, `Cargo.lock`, `RELEASE_STANDARD.md`, `RELEASE_INTEGRATION_GUIDE.md`, `keys/desktop-update-ed25519.pem`).

### 2026-12-26 22:45 +0530 | Comprehensive Pre-Commit Audit (Read-Only Verification, No Commit / Push)
- **Working tree reconciled:** 22 paths total (20 modified tracked + 2 untracked: `keys/desktop-update-ed25519.pem`, `RELEASE_INTEGRATION_GUIDE.md`); `962 insertions(+), 147 deletions(-)` prior to this entry. `AudioDsp.kt` and `Cargo.lock` untouched; `git ls-files` confirms zero tracked `.jks`/`.keystore`/`.p12`/`.pfx`/`.key`/`.pem`/`.env` (only `.env.secrets.example`); only ignored sensitive file is `!! .env`.
- **Fresh local verification executed (separate from historical runs and CI run `51974347660`):**
  - `cargo test -p sonora-db --offline`: **13 passed, 0 failed, 0 ignored**.
  - `cargo test -p sonora-core --offline`: **72 passed, 0 failed, 0 ignored**.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: **16 passed, 0 failed, 1 ignored** (`live_proxy_streams_audio_and_radio_with_cors_pna`; `updater::tests` 4/4).
  - `cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`: **passed** (`1m 57s`, 0 warnings; `32,748,544` B, `2026-12-26 22:45:19 +05:30`, `ProductVersion=0.5.0`, `EMBEDDED_IN_RELEASE_EXE=True`).
  - `npm --prefix launcher test`: **13 passed, 0 failed**.
  - `npm --prefix launcher run build`: **passed** (`yt_worker.js` `482.1 kB`, `tsc --noEmit` exit 0, Vite `9.02s`; chunk warning `index-CP9sX3uy.js` `902.41 kB` / `269.86 kB` gzip).
  - Targeted Android unit tests (`.\gradlew.bat ... --offline --no-daemon --console=plain`, `1m 36s`): **18/18 passed** (`UpdateCheckTest` 8/8, `RustCoreTest` 2/2, `SeekBarTouchTest` 2/2, `ImportedFontsTest` 5/5, `ListeningHistoryPlaceTest` 1/1). Note: full 2,712-test suite (`1,576` core + `1,136` app) is from earlier `21:32 +0530` run, not re-run in this audit.
  - Release scripts: `node scripts/release/set-version.mjs 0.5.1 --dry-run` exit 0 (`versionCode=5001`, 6 files); `sign-update-sums.sh` matrix **9/9 passed**; Android pin matrix **7/7 passed**.
  - Structural YAML checks (`release.yml`, `preview.yml`, `desktop-release.yml`, `ci.yml`): 0 tabs, 0 em dashes, 0 duplicate jobs, 0 broken `needs:`. (`PyYAML`/`actionlint` absent locally.)
  - `git diff --check`: exit 0. Full-file and diff secret scan: **0** private keys or token hits.
- **New audit findings / lessons recorded:**
  1. `keys/desktop-update-ed25519.pem` is **still untracked (`??`)** (`git ls-files keys/` empty); `docs/RELEASING.md:59` says it "is committed" (becomes true only after the release-security commit).
  2. `RELEASE_STANDARD.md` is tracked-modified (`M`, previously mislabeled untracked in `Active Blockers`), with **1 em dash** in added line 44; untracked `RELEASE_INTEGRATION_GUIDE.md` has **2 em dashes** (lines 1, 133). Both preserved untouched for separate handling.
  3. **Latent bug in manual fallback `.github/workflows/desktop-release.yml`:** lines 130-132/159 produce `Sonora-$ver-windows-x64-*.sha256` (`ver` without `v`), while line 190 downloads `--pattern "Sonora-$TAG-*.sha256"` (`TAG` with `v`); header comment says `checksums-sha256.txt` while line 191 writes `Sonora-$TAG-desktop-SHA256SUMS.txt` (both names accepted by `updater.rs`); lacks `timeout-minutes` on `release`/`checksums` and upfront pubkey check.
  4. `release.yml` line 117 (`node scripts/release/set-version.mjs "$VERSION"`) is safe (`ubuntu-latest` bash), while Windows line 268-269 uses `shell: pwsh` + `"$env:VERSION"`; `prepare` and `release` jobs still lack `timeout-minutes`; `swatinem/rust-cache@v2` not yet added.
  5. Pre-existing tracker line `22:07 +0530` contained a machine-specific path (redacted here to `%USERPROFILE%\.sonora`). Note pre-existing tracked `.env.secrets.example` also contains an example Windows user path comment (left untouched).
  6. Older gitignored local APKs exist under `build/` and `app/build/outputs/apk/` (including `0.0.1` debug-signed `build/installed-sonora-audit.apk` and `app/build/outputs/apk/release/app-release.apk`); do not distribute.
  7. `check_app_update` (`integrations.rs:1176`) returns manual release metadata only (no Ed25519 check); unattended install strictly uses `updater.rs`. `app/build.gradle.kts:62` retains debug-signing fallback for local dev when `SONORA_KEYSTORE` is absent (blocked in CI by `SONORA_KEYSTORE_SHA256` and `CN=Android Debug` rejection). `set-version.mjs` does not update `launcher/package-lock.json` or `Cargo.lock`.
  8. Prior CI run `51974347660` (`03dd9b22`) had `prepare`, `tdlib / build`, and `windows` green with 0 `RustCore` failures, and `android` failed on 59 `MavenArtifactFetcher` / `HttpURLConnection` errors (unpopulated Robolectric cache).
- No commit, push, tag, release, install, or uninstall executed.

### 2026-12-26 22:39 +0530 | Permanent Handoff Update: Lessons, Mistakes & Operational Safeguards (Docs Only, Uncommitted Local)
- Added top-level **Incident-Prevention Checklist**, **Permanent Operating Rules for Future Sessions**, **Lessons Learned & Operational Safeguards** (sections A-G: shell compatibility, public vs private key distinction, `f0af50d5` selective recovery, write-only GitHub Secrets, avoiding unrelated credentials, download reliability, and PowerShell handle/exit-code and evidence-separation discipline), and **Current Verified Release-Security State** snapshot to this canonical handoff (`SONORA_IMPLEMENTATION_TRACKER.md`, renamed from `kuberbassi/CODEX_HANDOFF.md`).
- Reconciled Windows Ed25519 status accurately against the latest verified state (`2026-12-26 22:37 +0530`: verified against live `v0.5.0` signature + fail-closed enforcement added locally, still pending commit/push and live CI run before claiming production-ready).
- Documentation only: zero application code, workflows, keys, or secrets touched; no commit or push.

### 2026-12-26 22:37 +0530 | Windows Ed25519 Signing Recovery Verified & Fail-Closed Release Hardening Complete (Uncommitted Local)
- **Recovered public key provenance & cryptographic proof (zero temporary workflows, zero secret exposure, zero key rotation):**
  - `keys/desktop-update-ed25519.pem` (`116` B, valid `ED25519 Public-Key`, `pub: af:a3:5d:47:44:1a:db:10:e1:59:e8:95:25:16:5f:7b:33:e3:fb:bc:bf:29:e7:b2:39:04:08:e6:d9:32:26:6b`) matches `git show f0af50d5:keys/desktop-update-ed25519.pem` verbatim (`EXACT_MATCH_f0af50d5=True`; committed `2026-12-14 00:08:06 +0530`, 9s after `DESKTOP_UPDATE_SIGNING_KEY` secret upload, later deleted in `0b27c2f2`).
  - Downloaded `Sonora-v0.5.0-desktop-SHA256SUMS.txt` and `Sonora-v0.5.0-desktop-SHA256SUMS.txt.sig` (`88` b64 chars / `64` bytes) from GitHub Release `v0.5.0` (signed `2026-12-25T14:40:49Z` using the live `DESKTOP_UPDATE_SIGNING_KEY` secret) and verified with `openssl pkeyutl -verify -pubin -inkey keys/desktop-update-ed25519.pem -rawin`: **`Signature Verified Successfully` (`VERIFY_EC=0`)** (temp files deleted).
- **Fail-closed hardening applied:**
  - `scripts/release/sign-update-sums.sh`: fails closed on missing args, missing/empty manifest, missing `DESKTOP_UPDATE_SIGNING_KEY`, missing/invalid/non-Ed25519 `keys/desktop-update-ed25519.pem`, private/public key mismatch (`openssl pkey -pubout` + `cmp -s`), OpenSSL sign failure, or signature verification failure. Writes private key inside `mktemp -d` with `umask 077` + `chmod 600` and `trap 'rm -rf "$work"' EXIT`; moves `$sums.sig` into place only after verification passes.
  - `.github/workflows/release.yml`: renamed step to `Sign checksums for in-app updates` and fails hard (`exit 1`) if `DESKTOP_UPDATE_SIGNING_KEY` or `keys/desktop-update-ed25519.pem` is missing or invalid (no warning-and-continue path). Android mandatory `SONORA_KEYSTORE_SHA256`, debug-cert rejection, package/version check, loop over all APKs, and `if: always()` cleanup preserved untouched in both `release.yml` and `preview.yml`.
  - `launcher/src-tauri/build.rs`: fails `release` builds if `keys/desktop-update-ed25519.pem` is missing, empty, or lacks PEM `BEGIN`/`END PUBLIC KEY` markers.
  - `launcher/src-tauri/src/updater.rs`: marked `parse_expected_sha256` `#[cfg(test)]` (clears dead_code warning) and added tests verifying embedded `UPDATE_PUBLIC_KEY_PEM` matches the 32-byte `f0af50d5` key, empty signature rejection, and malformed SHA-256 rejection.
  - `docs/RELEASING.md`: updated `DESKTOP_UPDATE_SIGNING_KEY` and `SONORA_KEYSTORE_SHA256` status to required (fail-closed) and recorded the recovered/verified public key state.
- **Verification executed:**
  - Real `v0.5.0` OpenSSL verification: **`Signature Verified Successfully` (`VERIFY_EC=0`)**.
  - Fail-closed `sign-update-sums.sh` matrix (ephemeral temp keys, auto-deleted): **8/8 passed** (`S1_VALID`, `S2_MODIFIED_MANIFEST_REJECTED`, `S3_MISSING_PRIVATE_KEY_REJECTED`, `S4_MISSING_PUBLIC_KEY_REJECTED`, `S5_INVALID_PUBLIC_KEY_REJECTED`, `S6_MISMATCHED_KEY_REJECTED`, `S7_INVALID_PRIVATE_KEY_REJECTED`, `S8_EMPTY_MANIFEST_REJECTED`).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib updater`: **4/4 passed** (0 warnings, 0 errors; covers valid sig, modified manifest, wrong key, empty/malformed/wrong-length sig, conflicting duplicates, malformed SHA-256, digest mismatch, draft/prerelease rejection, embedded key == `f0af50d5`).
  - `cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`: **passed** (`1m 31s`, 0 warnings, `32,748,544` B, `2026-12-26 22:37:45`).
  - Structural YAML validation: `release.yml` (`415` lines, `errors=[]`) and `preview.yml` (`163` lines, `errors=[]`).
- **Status summary:** (1) Public key recovered: **YES**; (2) Private/public match verified against live `v0.5.0` sig: **YES**; (3) Signing script fail-closed: **YES**; (4) Release workflow fail-closed: **YES**; (5) Rust updater verification passed: **YES**; (6) Full signing pipeline passed locally: **YES**; (7) Overall production release readiness: **NOT YET** (changes still uncommitted locally; live CI run with Robolectric cache populated + manual audible desktop and physical Android `0.5.x` acceptance matrices remain pending).
- No commit, push, tag, or release triggered; `AudioDsp.kt`, `Cargo.lock`, `RELEASE_STANDARD.md`, and `RELEASE_INTEGRATION_GUIDE.md` untouched.

### 2026-12-26 22:25 +0530 | Android Release Certificate Pin Configured & Mandatory Pinning Enforced (Uncommitted Local)
- **Full SHA-256 certificate fingerprint extracted from official CI-signed artifact (`Sonora-preview-signed`, artifact `17771264378`, run `51593970069`, `2026-12-24T13:36:15Z`; temp files auto-deleted):**
  - APK: `app-release.apk` (`84,798,415` B), `package='com.sonora'`, `versionCode='1'`, `versionName='0.0.1-preview'`.
  - Signer #1 DN: `CN=Sonora, OU=App, O=Kuber Bassi, L=IN, ST=IN, C=IN` (NOT `CN=Android Debug`).
  - **Signer #1 SHA-256:** `5f8470fa7ee60fae0728c610daec0527b9eaf5f3ef4c87b51d14329387e41a29`
  - Signer #1 SHA-1: `37650cf07ea97f7d203efbee6d88bdf84875552d`
  - Signer #1 MD5: `9c6bf13005d5437f45a2558cb863fad4`
  - Provenance match: `SONORA_KEYSTORE_BASE64` was uploaded `2026-12-24T13:23:10Z` (4s before run `51593970069` started), and the same `0.0.1-preview` (`versionCode=1`) APK was installed on the phone at `2026-12-24 19:25:48 +05:30` (`13:55:48Z`). Note: direct `keytool` inspection of the write-only GitHub secret is impossible, and the phone was disconnected during this turn; the PowerShell `Signature.hashCode()` check hit an `Int32` overflow during signed cast after temp cleanup, so `26630a25` equality was not independently recomputed here.
- **GitHub Actions secret configured:** `SONORA_KEYSTORE_SHA256` set via `gh secret set` (`2026-12-26T16:55:39Z`); verified via `gh secret list` that no other secret was modified.
- **Workflows hardened (`.github/workflows/release.yml`, `.github/workflows/preview.yml`):**
  - Made `SONORA_KEYSTORE_SHA256` **mandatory** (fail-fast in `Decode release keystore` / `Prepare signed test build` AND verified after build; fails on missing, malformed, or mismatched pin).
  - Changed verification in both workflows to loop over **every** generated APK (`for apk in "${apks[@]}"`), checking `apksigner verify --print-certs`, rejecting `CN=Android Debug`, normalizing expected/actual digests to lowercase 64-hex, checking `package: name='com.sonora'` and expected `versionName` (`$VERSION` / `*-preview`), and enforcing `${#apks[@]} -eq 1` when staging the universal APK.
  - Deduplicated `if: always()` cleanup in `preview.yml` into a single step removing `$RUNNER_TEMP/preview.keystore` and `$RUNNER_TEMP/apk-version.txt`.
- **Checks executed:**
  - Structural YAML check: `release.yml` (`414` lines, `errors=[]`) and `preview.yml` (`163` lines, `errors=[]`).
  - Fingerprint pinning matrix via Git Bash (`PIN_MATRIX=ALL_7_PASSED`): lowercase 64-hex accepted, colon-separated uppercase accepted, wrong hash rejected, empty/missing rejected, partial `26630a25` rejected, non-hex rejected, `CN=Android Debug` rejected.
  - Prior `UpdateCheckTest` (`8/8`) and `RustCoreTest` (`2/2`) remain unchanged since no Kotlin/Rust code changed in this turn.
- **Remaining blockers:** commit and push local changes when approved; `keys/desktop-update-ed25519.pem` still missing for Windows Ed25519 auto-updates; optional `adb` re-check of `26630a25` on physical phone once reconnected; live CI verification once pushed; manual desktop/Android acceptance matrices.
- No commit, push, release, key rotation, or device installation performed.

### 2026-12-26 22:07 +0530 | Performance, Resource Management & Loading Reliability Audit (Uncommitted Local)
- **Environment:** ASUS Zenbook 14 UX3405CA (15.4 GB RAM, Windows). Installed process PID `22780` and `%USERPROFILE%\.sonora` left untouched; all benchmarks ran read-only or in isolated temp `SONORA_DATA_DIR`. No commit, push, tag, or release triggered.
- **Measured baselines (real, observed):**
  - Live installed desktop tree (`PID 22780` + 8 Sonora `msedgewebview2.exe` processes): **~695 MB WS, ~1,513 MB PM, ~21,094s cumulative CPU** (`sonora-launcher.exe`: `95.6 MB` WS / `92.0 MB` PM / `4.38%` of 1 core over 5s; renderer `22816`: `468.7 MB` WS / `692.8 MB` PM / `11,400.3s` CPU; GPU `23036`: `57.4 MB` WS / `576.0 MB` PM / `7,765.17s` CPU).
  - Isolated release exe before fixes (`target/release/sonora-launcher.exe`, empty profile): cold launch `940 ms` (first) / `237 ms` (warm OS cache); settled 10s idle `WS 70.6-71.5 MB`, `PM 29.5 MB`, `1.41%` of 1 core, `47` threads, `745` handles.
  - Isolated release exe after fixes (`32,748,544` B, built `2026-12-26 22:06:51`): cold launch `754 ms`; settled 10s idle `WS 69.6-71.7 MB`, `PM 26.0 MB`, `1.88%` of 1 core, `45` threads, `738` handles (note: single-sample 10s idle CPU variation is within noise; populated-library/hidden-playback savings require manual testing).
- **Confirmed bottlenecks fixed (zero speculative rewrites; `AudioDsp.kt`, `Cargo.lock`, `RELEASE_STANDARD.md`, `RELEASE_INTEGRATION_GUIDE.md` untouched):**
  1. **N+1 playlist-membership fetch storm (`App.tsx:1066-1091`):** opening the Add-to-playlist picker issued `Promise.all(playlists.map(p => api.getPlaylistTracks(p.id)))`. Replaced with a single indexed SQLite query `list_playlist_ids_containing_track` (`playlist_songs_by_id ON playlist_songs(id)`) in `crates/sonora-db/src/lib.rs` -> `SonoraCore::playlist_ids_for_track` (`runtime.rs`) -> Tauri `list_playlists_for_track` (`launcher/src-tauri/src/lib.rs`) -> `api.listPlaylistsForTrack` (`api.ts`).
  2. **Stale search race (`App.tsx:4061-4073`):** `runSearch` lacked an epoch/request guard, letting older slower searches overwrite `searchBundle` and clear `searching` prematurely. Added `searchRequestRef`.
  3. **Blank-card artwork stall (`CoverArt.tsx:168`):** valid `i.ytimg.com/vi/` thumbnails waited behind `resolveCover` (`MAX_LOOKUPS = 4`) with `activeSrc = null`, causing blank loading monograms. Changed `waiting = shouldResolve && !raw && !resolvedAvailable` so existing thumbnails display immediately while higher-res covers resolve in the background.
  4. **Unbounded caches:** capped `replayArtistCache` (`SubViews.tsx`) at `200`, `Aurora` color-parse `cache` (`Aurora.tsx`) at `128`, and `gaplessNextStreamMapRef` (`App.tsx`) at `4` entries. (Verified `duration_cache` capped at `2000`, `artist_hero_cache`/`track_cover_cache` capped at `MAX_CACHE_ENTRIES`, `spotify_radio_cache` capped at `128`, `audio_proxy.cache` capped at `64` with TTL eviction, and `CoverArt` capped at `1200`.)
  5. **Background `rAF` burn while hidden (`BeautifulLyrics.tsx`):** added `document.hidden` guard plus `visibilitychange` resume so synced-lyrics `rAF` pauses when minimized/hidden in taskbar or tray.
- **Confirmed already-healthy subsystems / remaining issues:**
  - `sonora-db` already uses `WAL`, `synchronous = NORMAL`, `busy_timeout = 5s`, and 6 indexes (now including `playlist_songs_by_id`).
  - Android `SonoraApp.kt` already bounds Coil (`20%` memory, `100 MB` disk, `OneFetchPerImage` deduplication), and `HomeDerived` runs off the main thread (`limitedParallelism(2)`).
  - Windows `dist/assets/index-CP9sX3uy.js` is a single `902.41 kB` (`269.86 kB` gzip) bundle (code-splitting opportunity left as follow-up).
  - Compiler warning noted (non-blocking): `launcher/src-tauri/src/updater.rs:269` `parse_expected_sha256` dead_code warning after switching `resolve_verified_manifest_sha256` to `parse_expected_sha256_strict`.
  - Read-only check of CI run `51974347660` (`03dd9b22`): `prepare`, `tdlib / build`, and `windows` passed; **0 `RustCore` failures**; `android` failed with `1,291 tests completed, 59 failed, 1 skipped` all due to `MavenArtifactFetcher` / `HttpURLConnection` on unpopulated Robolectric cache.
- **Tests executed:** `sonora-db` **13/13** (including new `lists_playlist_ids_containing_track_without_full_playlist_scan`), `sonora-core` **72/72**, `npm --prefix launcher test` **13/13**, `npm --prefix launcher run build` **passed** (`tsc --noEmit` + Vite + esbuild worker), `cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline` **passed** (`2m 44s`, 1 dead_code warning).
- **Still unverified manually / remaining limitations:** live populated-library startup, extended 30m+ playback/idle RAM growth, WebView2 renderer/GPU CPU under fullscreen `Aurora` + lyrics, search/track-transition latency with real network, live audio-device switching, sleep/wake, and Android physical-device/emulator profiling.

### 2026-12-26 21:57 +0530 | Release Signing, Update Integrity & Distribution Security Audit (Uncommitted Local)
- **Rules honored:** no commit, push, tag, or release triggered; no private keys/secrets invented or committed; `AudioDsp.kt`, `Cargo.lock`, `RELEASE_STANDARD.md`, and `RELEASE_INTEGRATION_GUIDE.md` left untouched.
- **Phase 1 (Android signing integrity in `.github/workflows/release.yml` and `.github/workflows/preview.yml`):**
  - Added non-empty decoded keystore check (`test -s`).
  - `Verify APK signing identity and version` now prints full `apksigner` certificate output unconditionally, records `Signer #1 SHA-256` into `$GITHUB_STEP_SUMMARY`, explicitly rejects `CN=Android Debug` in release and preview workflows, normalizes uppercase/colon-separated `SONORA_KEYSTORE_SHA256` and validates strict 64-hex format before pinning match, and checks `package: name='com.sonora'` alongside `versionName='$VERSION'`.
  - `Stage standardized APK` now fails if `${#apks[@]} -ne 1` instead of taking `head -n 1`.
  - Added `if: always()` keystore removal to `preview.yml` and `$RUNNER_TEMP/apk-version.txt` cleanup to `release.yml`.
- **Phase 2 (Windows updater Ed25519 signature verification in `launcher/src-tauri/build.rs`, `launcher/src-tauri/src/updater.rs`, `launcher/src/types.ts`):**
  - Fixed major gap: `launcher/src-tauri/src/updater.rs` previously had **zero** Ed25519 signature verification (`checksums-sha256.txt.sig` was ignored, and `keys/desktop-update-ed25519.pem` was never embedded).
  - Embedded `keys/desktop-update-ed25519.pem` (empty when absent) into `OUT_DIR/update_pubkey.pem` at build time using existing `ring = "0.17"` and `base64 = "0.22"` deps (zero new crates, `Cargo.lock` untouched).
  - Implemented `parse_ed25519_public_key_pem` (strict SPKI ASN.1 prefix + 32-byte key), `verify_checksum_signature` (`ring::signature::ED25519`, 64-byte base64 sig), `parse_expected_sha256_strict` (rejects invalid hex and conflicting duplicates), `resolve_verified_manifest_sha256` (cross-checks GitHub `digest` against signed manifest), `1 MiB` manifest/sig size cap, `draft`/`prerelease` rejection, and `UpdaterSnapshot.{signature_key_present, signature_verified}`.
  - Fail-closed policy: when `keys/desktop-update-ed25519.pem` is absent (current state), unattended silent auto-install is **refused** with a clear message pointing users to the official release page; once committed, both `checksums-sha256.txt` and matching `checksums-sha256.txt.sig` must verify over exact raw bytes before installation.
- **Phase 3 (Release artifact integrity in `release.yml` and `core/src/main/java/com/sonora/data/Updater.kt`):**
  - `release.yml` `Write checksums-sha256.txt` now asserts all 4 expected versioned artifacts exist and are non-empty, runs `sha256sum -c checksums-sha256.txt` immediately, emits `::warning::` when `DESKTOP_UPDATE_SIGNING_KEY` is set without `keys/desktop-update-ed25519.pem`, and asserts `dist/checksums-sha256.txt.sig` is non-empty when created.
  - `Updater.kt` now enforces strict 64-hex `expectedSha256` (rejecting conflicting duplicates) and cross-checks GitHub `digest` against `checksums-sha256.txt` when both exist.
- **Phase 4 (Docs & verification):**
  - Updated `docs/RELEASING.md` with required/optional secrets, `keys/desktop-update-ed25519.pem` placement, key rotation procedures, local verification commands, and credential-rotation recovery.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib updater`: **4/4 passed** (0 warnings, including valid Ed25519, tampered manifest, tampered sig, wrong key, malformed PEM/base64/length, empty key, conflicting duplicate manifest entries, GitHub digest mismatch, draft/prerelease rejection, and corrupt/partial installer removal).
  - `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.UpdateCheckTest" --offline --no-daemon --console=plain`: **8/8 passed** (0 failures, 0 errors, 0 skipped).
  - Ephemeral OpenSSL Ed25519 suite via Git Bash (`scripts/release/sign-update-sums.sh` + `sha256sum -c` + `openssl pkeyutl -verify`): **6/6 passed** (valid sign/verify, tampered artifact rejected, tampered manifest rejected, tampered sig rejected, mismatched public key rejected, colon-separated uppercase `SONORA_KEYSTORE_SHA256` normalization verified; temp keys deleted).
  - `npx --prefix launcher tsc --noEmit -p launcher/tsconfig.json`: **exit 0**.
  - Structural YAML check: `release.yml` (`405` lines, `errors=[]`) and `preview.yml` (`133` lines, `errors=[]`).
  - CI run `51974347660` (`03dd9b22`) was `in_progress` at inspection (`prepare` and `tdlib / build` passed; `windows` and `android` running).
- **User-provided credentials still missing:** `keys/desktop-update-ed25519.pem` (matching the existing `DESKTOP_UPDATE_SIGNING_KEY` secret, or rotate pair together), `SONORA_KEYSTORE_SHA256` (recommended pin matching installed phone cert `26630a25`), and optional `WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD` (Authenticode signing intentionally skipped).

### 2026-12-26 21:32 +0530 | Final RustCore Host-JVM CI Fix & Full Android Test Suite Green (Uncommitted Local)
- **Exact `RustCoreTest.kt:24` failure root cause on run `51926781011` (`f740d915`):**
  - `android Stamp version` logged `Target version: 0.5.1 (Android versionCode=5001)`.
  - `crates/sonora-core/src/ffi.rs:16` defines `CORE_VERSION = concat!(env!("CARGO_PKG_VERSION"), "\0")`, returned by `sonora_core_version()` (`ffi.rs:1758`) and `RustCore.version()` (`RustCore.kt:533`), so `RustCore.version()` returned `"0.5.1"`.
  - `core/src/test/java/com/sonora/core/RustCoreTest.kt:24` hardcoded `assertEquals("0.5.0", RustCore.version())`, throwing `org.junit.ComparisonFailure`.
  - **Fix (already applied, retained):** `assertEquals(com.sonora.core.BuildConfig.VERSION_NAME, RustCore.version())`. `core/build.gradle.kts:16-17,48` reads `versionName` from `app/build.gradle.kts`, which `scripts/release/set-version.mjs` stamps alongside `Cargo.toml`, preserving the exact Rust/Android version-parity contract across every release bump.
- **`ListeningHistoryPlaceTest.kt:41` async race fixed (zero arbitrary sleeps, zero production changes):**
  - Root cause: `ListeningHistoryScreen.kt:31` computes `history:ordered` off the main thread via `rememberHomeDerived(..., initial = null)` (`HomeDerived.kt:37-52`), and `compose.waitForIdle()` returned before `HomeDerived.dispatcher` completed, leaving `LazyColumn` at 1 item (`[0, 1)`) before `performScrollToIndex(20)` and risking a vacuous pass after `importJson(listens(41))`.
  - **Fix:** Added `awaitDerived(expectedCount)` in `app/src/test/java/com/sonora/ui/library/ListeningHistoryPlaceTest.kt` using `compose.waitUntil(timeoutMillis = 5_000)` to confirm `HomeDerived.entry("history:ordered")` matches the current `History.records.value` snapshot and expected count (`40` then `41`) followed by `compose.waitForIdle()`.
- **Full verification executed (`.\gradlew.bat :core:testDebugUnitTest :app:testDebugUnitTest --offline --no-daemon --console=plain`, `BUILD SUCCESSFUL in 16m 11s`):**
  - `:core:testDebugUnitTest`: **271 suites, 1,576 tests, 0 failures, 0 errors, 1 skipped** (`RustCoreTest` 2/2).
  - `:app:testDebugUnitTest`: **251 suites, 1,136 tests, 0 failures, 0 errors, 14 skipped** (`ListeningHistoryPlaceTest` 1/1, `SeekBarTouchTest` 2/2, `ImportedFontsTest` 5/5).
  - Targeted pre-run (`task-12768`): `BUILD SUCCESSFUL in 1m 16s`.
- **Remaining CI / release blockers:** uncommitted local changes (`.github/workflows/release.yml` Robolectric cache, `PlayerParts.kt`, `ImportedFonts.kt`, `ImportedFontsTest.kt`, `RustCoreTest.kt`, `ListeningHistoryPlaceTest.kt`, `SONORA_IMPLEMENTATION_TRACKER.md`); local `:app:assembleRelease` still gated on absent `third_party/tdlib/out/jniLibs`; optional `SONORA_KEYSTORE_SHA256` and `keys/desktop-update-ed25519.pem`; manual audible desktop and physical Android `0.5.x` hardware matrices.
- No commit, push, tag, or release triggered. `AudioDsp.kt`, `Cargo.lock`, and unrelated local files (`RELEASE_STANDARD.md`, `RELEASE_INTEGRATION_GUIDE.md`) left untouched.

### 2026-12-26 15:10 +0530 | Android Test Fixes, CI Run `51926781011` Verification & Robolectric Cache (Uncommitted Local)
- **Live CI run `51926781011` (`f740d915`) result:**
  - `prepare`: **success**; `tdlib / build`: **success**; `windows`: **success** (first green Windows release build via `shell: pwsh` + `"$env:VERSION"`).
  - `android`: **failed** at `:core:testDebugUnitTest` with **1,576 tests, 1 failed, 1 skipped** (down from 106 failures!), proving `cargo build -p sonora-core --offline` works cleanly on Linux CI. Single failure: `RustCoreTest.kt:24` asserted hardcoded `"0.5.0"` while CI stamped `0.5.1`.
  - `release`: **skipped** (correctly gated by `android`).
- **Fixes applied locally (no commit, push, tag, or release):**
  1. **`app/src/main/java/com/sonora/ui/player/PlayerParts.kt:1149` (`SeekBar` / `SeekBarTouchTest`):** removed `matte ||` so `val gradient = look.seekbarColor == SeekbarColor.GRADIENT`. Commit `6c8a9719` had forced `MattePrismColors` even when users chose `SeekbarColor.PLAIN` or `ACCENT` in default `GlassStyle.MATTE` mode (`AppSettings.kt:726` already defaults `seekbarColor` to `GRADIENT`, so the default Matte prism bar is preserved). `SeekBarTouchTest.kt` was left untouched (zero loosened assertions).
  2. **`app/src/main/java/com/sonora/ui/theme/ImportedFonts.kt` + `ImportedFontsTest.kt`:** added `ImportedFonts.sanitizeDisplayName()` (strips `/` and `\` prefixes including Windows paths, removes ISO control chars, trims, enforces `.ttf`/`.otf` extension and non-empty stem, caps at 100 chars while preserving extension), guarded `OpenableColumns.DISPLAY_NAME` query (`getColumnIndex`, `isNull`, `runCatching`), and switched API 29+ font validation to direct `ByteBuffer` (`Font.Builder(buf)` + `FontFamily.Builder` + `Typeface.CustomFallbackBuilder`) so native font parsing does not hold a file mapping lock preventing `ImportedFonts.remove()` from deleting on Windows. Added tests for `content://` URIs, missing `DISPLAY_NAME`, Windows/Unix paths, Unicode/control chars, long names, and malformed inputs.
  3. **`core/src/test/java/com/sonora/core/RustCoreTest.kt:24`:** changed hardcoded `"0.5.0"` assertion to `com.sonora.core.BuildConfig.VERSION_NAME` so Rust/Android version parity passes on every stamped release version (`0.5.1`, etc.).
  4. **`.github/workflows/release.yml:130-135` (Phase 3):** added `actions/cache@v4` for `~/.m2/repository/org/robolectric` keyed on `${{ runner.os }}-robolectric-${{ hashFiles('app/build.gradle.kts', 'core/build.gradle.kts') }}` with `restore-keys: ${{ runner.os }}-robolectric-` (no retries or hidden failures).
- **Local verification executed:**
  - `SeekBarTouchTest`: **2/2 passed** (0 failures, 0 errors, 0 skipped).
  - `ImportedFontsTest`: **5/5 passed** (0 failures, 0 errors, 0 skipped).
  - `RustCoreTest`: **2/2 passed** (`BUILD SUCCESSFUL in 33s`, 0 failures, 0 errors, 0 skipped).
  - Prior targeted `RustCoreContractTest` (3/3) + `RustCoreRegressionTest` (2/2) passed in `task-12684` (and full `:core:testDebugUnitTest` passed 1,576/0/0/1 skipped before the 1-line `RustCoreTest.kt:24` update).
  - Full `.\gradlew.bat :app:testDebugUnitTest --offline --no-daemon --console=plain`: **1,136 tests, 1 failed, 14 skipped** (251 XML suites):
    - Single failure: `ListeningHistoryPlaceTest.aNewListenDoesNotMoveTheRowsInView` (`ListeningHistoryPlaceTest.kt:41`, `Can't scroll to index 20, it is out of bounds [0, 1)`). Root cause: pre-existing async race because `ListeningHistoryScreen.kt:31` computes `history:ordered` off the main thread via `rememberHomeDerived(..., initial = null)` and `compose.waitForIdle()` returns before the coroutine emits (test passed on the prior run). Left unmodified as out of scope.
  - Structural YAML check (`release.yml`, 354 lines): 0 tabs, 0 odd indents, 0 em dashes, balanced `${{ }}`, valid `needs:` graph (`release` gated on `prepare`, `android`, `windows`), signing checks intact, no secret values echoed (`PyYAML`/`actionlint` unavailable locally).
  - Local `:app:assembleRelease` NOT attempted because `third_party/tdlib/out/jniLibs/{arm64-v8a,armeabi-v7a,x86_64}/libtdjsonjava.so` are absent locally (per `checkTdlibLibraries` gate).
  - Protected `AudioDsp.kt` and `Cargo.lock` untouched; desktop PID `22780` and physical phone `3C15B4007BH00000` untouched.

### 2026-12-26 14:37 +0530 | GitHub Actions Release Pipeline Repairs (Uncommitted Local)
- **Changes in `.github/workflows/release.yml` (+4/-1 lines, zero app code modified, nothing committed/pushed/tagged/released):**
  1. **Bug 1 (`windows` job `Stamp version`, line 218):** added `shell: pwsh` and changed `"$VERSION"` to `"$env:VERSION"`, matching every other `windows` step. Previously ran under `pwsh` with empty `$VERSION`, causing `Invalid version ''. Expected strict 3-part semver X.Y.Z.`
  2. **Bug 2 (`android` job, line 136):** added `Build Rust sonora-core host JNI library` running `cargo build -p sonora-core --offline` right after `bash scripts/build-android-core.sh`. Previously cross-compiled only Android NDK ABIs without building host Linux `target/debug/libsonora_core.so`, causing 106 `RustCore`-backed test failures in `:core:testDebugUnitTest` (`core/build.gradle.kts:69-74` sets `sonora.host.jni=true` and `java.library.path=target/debug:target/release`).
  - Dependency-tree check confirmed `x86_64-unknown-linux-gnu` and `aarch64-linux-android` resolve identical 206 crates for `sonora-core`, so `--offline` after `scripts/build-android-core.sh` has zero missing Linux-only crates. `ffi.rs:1839` gates host JNI exports with `#[cfg(not(target_os = "android"))]`.
- **Job dependency graph verified:** `tdlib` (`needs: prepare`), `android` (`needs: [prepare, tdlib]`), `windows` (`needs: prepare`), `release` (`needs: [prepare, android, windows]`). Both `android` and `windows` gate publishing atomically.
- **Local validation executed:**
  - Structural YAML check (stdlib Python; `PyYAML` and `actionlint` not installed locally): 348 lines, 0 tabs, 0 odd indents, balanced `${{ }}`, valid `needs:` graph, 0 em dashes.
  - `scripts/release/set-version.mjs` with `pwsh` `$env:VERSION="0.5.1"`: `--dry-run` exit `0`; isolated `--root` real stamp exit `0` aligned `Cargo.toml`, `launcher/src-tauri/Cargo.toml`, `launcher/src-tauri/tauri.conf.json`, `launcher/package.json`, `app/build.gradle.kts` (`versionCode = 5001`, `versionName = "0.5.1"`), and `launcher/src/components/SettingsView.tsx`; invalid inputs `""`, `"0.5"`, `"0.5.1-beta"`, `"abc"` all exited `1`.
  - `cargo build -p sonora-core --offline`: **passed** (`46.35s`, `target/debug/sonora_core.dll` `21,852,160` B, mtime `2026-12-26 14:16:51`).
  - Android NDK ABIs verified intact (`core/src/main/jniLibs/{arm64-v8a,armeabi-v7a,x86_64}/libsonora_core.so`: `15,830,320` / `11,681,848` / `15,781,192` B from `2026-12-26 14:08-14:10`; not recompiled since no Rust sources changed).
  - Full `.\gradlew.bat testDebugUnitTest --offline --console=plain`:
    - `:core:testDebugUnitTest`: **1,576 tests, 0 failures, 0 errors, 1 skipped** (271 XML suites; confirms host RustCore JNI bridge works, vs 106 failures on CI run `51921046716`).
    - `:app:testDebugUnitTest`: **1,133 tests, 2 failures, 14 skipped** (251 XML suites):
      1. `SeekBarTouchTest.thickLineHandleMeetsTheFillWithoutARoundedShoulder` (`SeekBarTouchTest.kt:68`): fill pixel assertion failed; likely to also fail on Linux CI unless fixed.
      2. `ImportedFontsTest.copiesARealFontAndDoesNotDependOnTheOriginalDocument` (`ImportedFonts.kt:21-22`): `.take(100)` truncates long Windows temp `uri.lastPathSegment` before `.ttf` (platform-specific path length).
  - `:shared` prior XML check: 3 suites, 12/12 passing (`AlbumMatchTest` 4, `VideoThumbnailTest` 6, `RoomKeyTest` 2).
  - `:app:checkTdlibLibraries --offline --console=plain`: failed as expected because `third_party/tdlib/out/jniLibs/{arm64-v8a,armeabi-v7a,x86_64}/libtdjsonjava.so` is not built locally, so local `:app:assembleRelease` cannot complete (CI downloads `tdlib-android` artifact).
- **CI run `51922170582` (`41c28ad1`) confirmed completed/failed:** `windows` failed at `Stamp version` (`Invalid version ''`); `android` failed with `1282 tests completed, 137 failed, 1 skipped` (same `RustCore` failures plus transient Robolectric `MavenArtifactFetcher` / `HttpURLConnection` fetch error on `ubuntu-latest`).
- **Remaining workflow risks / missing optional signing values:**
  - `SeekBarTouchTest.thickLineHandleMeetsTheFillWithoutARoundedShoulder` may fail on CI once `:core:testDebugUnitTest` goes green.
  - Robolectric `android-all` downloads into `~/.m2` are not cached by `gradle/actions/setup-gradle`, leaving transient Maven Central flakiness possible.
  - `release` job `git push origin HEAD:main` for `chore(release): vX.Y.Z [skip ci]` can hit non-fast-forward rejection if `main` advances during the build.
  - Optional missing signing items: `SONORA_KEYSTORE_SHA256` secret (fingerprint pinning skipped during `apksigner` check), `keys/desktop-update-ed25519.pem` (clients cannot verify detached signature even though `DESKTOP_UPDATE_SIGNING_KEY` secret is present), and `WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD` (Windows Authenticode signing intentionally skipped). All 4 required Android keystore secrets remain present.
  - Running desktop process PID `22780` and physical phone `3C15B4007BH00000` were left completely untouched.

### 2026-12-26 14:11 +0530 | Release Candidate Validation: Android Packaging, Debug APK Verification & GitHub Actions Audit (Uncommitted Tracker Update Only)
- **Overall verdict: NOT release-ready yet** (two confirmed CI failures in `.github/workflows/release.yml`, unexecuted manual audible desktop checks, and unexecuted physical Android `0.5.0` hardware checks). No commit, push, tag, or release triggered.
- **Phase 1 (Source & build audit):**
  - Only `SONORA_IMPLEMENTATION_TRACKER.md` modified; `core/src/main/java/com/sonora/playback/dsp/AudioDsp.kt` and `Cargo.lock` untouched.
  - Version alignment confirmed at `0.5.0` across `launcher/package.json`, `launcher/src-tauri/Cargo.toml`, `launcher/src-tauri/tauri.conf.json`, and `app/build.gradle.kts` (`versionCode = 2`).
  - Release exe confirmed: `target/release/sonora-launcher.exe` (`32,396,800` B, mtime `2026-12-26 14:04:26`, `ProductVersion=0.5.0`).
  - User's installed desktop process left untouched: PID `22780` (`C:\Users\me\AppData\Local\Sonora\sonora-launcher.exe`, started `2026-12-26 12:09:53`).
- **Phase 3 (Android Rust `.so` rebuild, tests, debug APK verification; phone untouched):**
  - `powershell -ExecutionPolicy Bypass -File scripts/build-android-core.ps1`: **passed** (`2m 1s`), all 3 gitignored ABIs rebuilt:
    - `core/src/main/jniLibs/arm64-v8a/libsonora_core.so`: `15,830,320` B (`2026-12-26 14:08:50`)
    - `core/src/main/jniLibs/armeabi-v7a/libsonora_core.so`: `11,681,848` B (`2026-12-26 14:09:29`)
    - `core/src/main/jniLibs/x86_64/libsonora_core.so`: `15,781,192` B (`2026-12-26 14:10:07`)
  - Gradle `:core:testDebugUnitTest` (7 targeted classes) + `:app:assembleDebug --offline --console=plain`: **BUILD SUCCESSFUL** (`1m 3s`, 18 executed / 67 up-to-date). Note `stripDebugDebugSymbols` packaged `libsonora_core.so` unstripped as-is.
  - Exact XML counts (`core/build/test-results/testDebugUnitTest/TEST-*.xml`, mtime `14:10:56`): **25/25 passed, 0 failures, 0 errors, 0 skipped** (`RustCoreContractTest` 3, `RustCoreRegressionTest` 2, `BackupRestoreTest` 2, `BackupValidationTest` 4, `LastFmTest` 3, `ListenBrainzTest` 4, `SponsorBlockTest` 7).
  - Debug APK verified read-only (`app/build/outputs/apk/debug/app-debug.apk`, `135,350,305` B, mtime `2026-12-26 14:11:18`):
    - `aapt dump badging`: `package='com.sonora'`, `versionCode='2'`, `versionName='0.5.0'`, `minSdkVersion='26'`, `compileSdkVersion='37'`.
    - Packaged native libs inside APK zip match rebuilt sizes verbatim (`lib/arm64-v8a/libsonora_core.so` `15,830,320` B, `lib/armeabi-v7a/libsonora_core.so` `11,681,848` B, `lib/x86_64/libsonora_core.so` `15,781,192` B).
    - `apksigner verify --print-certs`: `CN=Android Debug`, SHA-256 `8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db` (debug cert, NOT release keystore).
  - Attached physical phone `3C15B4007BH00000` left completely untouched: `com.sonora` `versionName=0.0.1-preview`, `versionCode=1`, `lastUpdateTime=2026-12-24 19:25:48`, `signatures=[26630a25]`. In-place upgrade without clearing data requires matching signing certificate `26630a25` (release-signed APK, not debug-signed) plus explicit backup and user approval.
- **Phase 4 (GitHub Actions workflow audit; read-only, no fixes pushed or runs triggered):**
  - 8 repo secrets confirmed present (names only): `DESKTOP_UPDATE_SIGNING_KEY`, `DISCORD_APP_ID`, `LASTFM_API_KEY`, `LASTFM_API_SECRET`, `SONORA_KEYSTORE_BASE64`, `SONORA_KEYSTORE_PASSWORD`, `SONORA_KEY_ALIAS`, `SONORA_KEY_PASSWORD`. Optional `SONORA_KEYSTORE_SHA256` and `keys/desktop-update-ed25519.pem` remain absent.
  - Latest 5 completed `Release` runs all failed (`51921046716` on `23a9a9cb`, `51919494082` on `74c236e9`, `51916642955` on `b98d3ea8`, `51915353334` on `dc3b17c3`, `51856205657` on `62c3126e`). Latest run `51922170582` on `41c28ad1` had `prepare` and `tdlib / build` succeed, `windows` fail at `Stamp version`, and `android` still `in_progress` at inspection time.
  - **Root cause 1 (`.github/workflows/release.yml:215`, `windows` job `Stamp version`):** runs `node scripts/release/set-version.mjs "$VERSION"` under `pwsh` on `windows-latest`, where `$VERSION` is empty. Exact error from run `51921046716`: `Invalid version ''. Expected strict 3-part semver X.Y.Z.` Fix: set `shell: bash` or use `$env:VERSION`.
  - **Root cause 2 (`.github/workflows/release.yml:134-156`, `android` job `Build and test release APK`):** only cross-compiles Android NDK ABIs (`bash scripts/build-android-core.sh`) and never builds host Linux `target/debug/libsonora_core.so`, while `core/build.gradle.kts:69-74` sets `sonora.host.jni=true` and `java.library.path=target/debug:target/release`. Exact result from run `51921046716`: `1576 tests completed, 106 failed, 1 skipped` (`RustCore`-backed unit tests failing with `IllegalStateException`). Fix: build host `libsonora_core.so` (`cargo build -p sonora-core`) on Linux before `./gradlew ... testDebugUnitTest assembleRelease`.

### 2026-12-26 14:06 +0530 | Final Desktop Release Build & Isolated Acceptance Smoke Tests (Uncommitted Tracker Update Only)
- **Status: NOT release-ready yet** (pending manual audible desktop acceptance matrix + physical Android `0.5.0` acceptance matrix).
- **Latest desktop release executable built (from `41c28ad1`):**
  - `cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`: **passed** (`1m 28s`, 0 warnings, 0 errors).
  - Binary: `target/release/sonora-launcher.exe` (`32,396,800` B, built `2026-12-26 14:04:26`; embeds `launcher/dist/assets/index-CUg3CsCP.js`, `901,854` B).
- **Isolated desktop runtime acceptance tests (user's installed PID `22780` and `C:\Users\me\.sonora` left untouched):**
  - **Test A (`close_to_tray = true` default):** PID `19624`, `TITLE=Sonora`, `48.0 MB` WS, `SQLite format 3` created, `CloseMainWindow()` hid to tray (`EXITED_AFTER_CLOSE=False`).
  - **Test B (`close_to_tray = false`, pre-seeded `volume_pct: 0, muted: true`):** PID `24016`, `TITLE=Sonora`, `47.8 MB` WS, `CloseMainWindow()` triggered `shutdown_cleanly` and exited cleanly (`EXITED_AFTER_CLOSE=True`, `EXIT_CODE=0`), `config.json` preserved `volume_pct=0, muted=True, close_to_tray=False`, `DB_HEADER=SQLite format 3`.
- **Read-only physical Android inspection (`3C15B4007BH00000`, `CPH2707`, Android 17 / SDK 37, `arm64-v8a`):**
  - Installed package is older `com.sonora` `versionName=0.0.1-preview` (`versionCode=1`, installed `2026-12-24 19:25:48`, not running, 0 recent crash lines in logcat). Left completely untouched per device-safety rules.
- **Automated test baseline (verified in `41c28ad1`, no source edits since):** `sonora-config` **2/2**, `sonora-wasapi` **7/7**, `sonora-db` **12/12**, `sonora-core` **72/72**, `sonora-launcher` **15/15 (+1 ignored)**, `npm test` **13/13**, `npm run build` passed, Android host-JVM **11/11** (`RustCoreContractTest` 3, `RustCoreRegressionTest` 2, `BackupRestoreTest` 2, `BackupValidationTest` 4).
- **Release blockers / still unverified manually:**
  - Desktop manual audible acceptance: WebAudio/WASAPI mute/unmute, slider drag while muted, mute during buffering/transitions/device switching, `Repeat One` loops & sleep expiry race, rapid Play/Pause & Spacebar, SMTC/Bluetooth AVRCP `Play`/`Pause`, seek during buffering, shuffle/unshuffle/enqueue/reorder/clear, persisted queue relaunch resume, Connect remote volume while muted, live YouTube/HLS stations, network drop recovery, expired URL refresh, tray Quit.
  - Physical Android `0.5.0` acceptance: rebuild Android `.so` (`scripts/build-android-core.ps1`), install `0.5.0` safely with user approval/backup, verify native `.so` load, playback, Bluetooth/USB-DAC, AudioFocus, PoToken WebView, live HLS, lyrics sync, Last.fm/ListenBrainz, Spotify, two-device Connect, and Listen Together voice.
  - No commit, push, tag, or publish triggered.

### 2026-12-26 13:58 +0530 | Fundamental Playback Controls & Lifecycle Reliability Audit (Uncommitted Local)
- **Confirmed defects found and fixed (no UI redesign, no new features):**
  1. **P1 (`togglePlay` & Connect stale `playing` state):** `launcher/src/App.tsx` read React `playing` inside `togglePlay` and `sonora://connect-command` `"play"`/`"pause"`, so rapid double-clicks/media bursts could fire duplicate pause/resume commands. Now reads `playingRef.current`, updates `playingRef.current` + `setPlaying` immediately on both WebAudio and WASAPI branches, and mirrors status to `api.coreSetPlaybackStatus`.
  2. **P1 (SMTC explicit Play/Pause mapped to toggle):** `launcher/src-tauri/src/smtc.rs` emitted `"toggle"` for both `Play` and `Pause` buttons (risking inverted state on Bluetooth/OS pause/play events). Now emits `"play"` / `"pause"` explicitly, handled against `playingRef.current` in `App.tsx`.
  3. **P1 (Abrupt exit skipped WASAPI stop & position flush):** `launcher/src-tauri/src/tray.rs` `"quit"` and `lib.rs` `CloseRequested` (`!close_to_tray`) exited directly without stopping `audio_engine` or flushing the active `position_ms` into `playback_queue_v1`. Added shared `pub fn shutdown_cleanly(app: &tauri::AppHandle)` in `lib.rs` (also removed now-unused `win32_taskbar` import in `tray.rs`).
  4. **P1 (Sleep timer 10s overshoot & Repeat One fade-out race):** Replaced 10s `setInterval` in `App.tsx` with a precise `setTimeout` (`Math.min(rem, 15_000)`), and disarmed `audioReadyRef.current = false` + `playingRef.current = false` immediately on expiry so `onEnded` during WebAudio's 1.8s fade-out cannot trigger a `Repeat One` restart.
  5. **P2 (Remote transfer pause state drift):** Updated `pendingTransferRef`, `handleSelectRemoteTarget`, and `handleTransferredAway` in `App.tsx` to keep `playingRef.current = false` and `api.coreSetPlaybackStatus("Paused", ...)` synchronized.
- **Phase 1 volume/mute bypass audit:** All local volume/mute paths in `App.tsx`, `AudioEngine.ts`, `FullscreenPlayer.tsx`, `native_audio.rs`, and `sonora-wasapi` route through `volumePolicy.ts` / `WasapiEngine` master state with zero bypasses found.
- **Phase 5 sleep timer ownership note:** Kept duration countdown in React (desktop host) synced to Rust `PlayerSessionState.sleep_timer`; moving countdown into Rust would duplicate fade coordination across WebAudio/WASAPI for little gain. `SleepTimerState::EndOfTrack` exists in Rust/Tauri (`core_set_sleep_timer("end_of_track")`) but has no desktop UI toggle yet (no feature added here).
- **Verification (2026-12-26 13:58 +0530), separated by layer:**
  - `cargo test -p sonora-config -p sonora-wasapi -p sonora-db -p sonora-core --offline --lib`: `sonora-config` **2/2**, `sonora-wasapi` **7/7**, `sonora-db` **12/12**, `sonora-core` **72/72** (0 failed, 0 ignored).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: **15 passed, 0 failed, 1 ignored** (re-checking warning-free after removing unused `win32_taskbar` import in `tray.rs`).
  - `npm.cmd --prefix launcher test`: **13 passed, 0 failed** (incl. SMTC/tray/togglePlay/sleep-timer regression check).
  - `npm.cmd --prefix launcher run build`: **passed** (`build:worker && tsc --noEmit && vite build`, `dist/assets/index-CUg3CsCP.js`).
  - Android host-JVM tests (Windows `sonora_core.dll`, not Android hardware): **11 passed, 0 failed, 0 skipped** (`RustCoreContractTest` 3, `RustCoreRegressionTest` 2, `BackupRestoreTest` 2, `BackupValidationTest` 4).
  - **Manual acoustic / live hardware verification:** **NOT executed** (audible silence, real Bluetooth/AVRCP `Play`/`Pause`, live HLS, `Repeat One` soak, sleep expiry, and tray Quit/relaunch position restore still require manual hardware testing). No commit, push, tag, or release triggered.

### 2026-12-26 13:45 +0530 | Audio Output, Mute/Volume Hardening & Remove Floating `"Unavailable"` Lyrics Label (Uncommitted Local)
- **Root causes traced for audio continuing while muted:**
  1. `launcher/src/App.tsx`: `api.audioStartTrack` (line 1984) and `api.audioSyncProcessing` (line 1574) captured stale React closure `volume / 100` instead of live refs/effective volume.
  2. `launcher/src/App.tsx`: `applyVolume01` skipped `api.audioControl("volume", ...)` whenever `nativeAudioActiveRef.current` was `false` (during buffering/stream open/device switch), dropping mute before WASAPI started.
  3. `crates/sonora-wasapi/src/engine.rs`: `WasapiEngine` stored volume only on per-track `SharedAtomics`, so `start_prepared` replaced it with stale `cfg.software_volume`; `audio_sync_processing` also overwrote `eng.set_volume(...)`; gapless handoff wrote stale `next.cfg.software_volume`.
  4. `launcher/src/App.tsx` + `crates/sonora-config/src/lib.rs`: `muted` was conflated with `volume === 0` (so dragging slider while muted unmuted, and Connect remote `"volume"` overrode local mute) and neither `volume_pct` nor `muted` was persisted across restarts (always reset to `80%`).
  5. `launcher/src/audio/AudioEngine.ts`: `primaryAudio.muted` / `directAudio.muted` were never set, `setTargetAtTime(0)` decayed asymptotically instead of snapping to digital zero, `setOutputDevice` did not sync `ctx.setSinkId` or re-apply effective gain, and `fadeOutAndPause` restored `startVol` even if muted mid-fade.
- **Fixes applied:**
  - Created canonical pure policy helper `launcher/src/audio/volumePolicy.ts` (`fromConfigVolume`, `applyToggleMute`, `applySliderVolume`, `applyRemoteConnectVolume`, `effectiveVolumePct`, `effectiveVolume01`, `isEffectivelyMuted`).
  - Added device-local `volume_pct: u8` (default `80`) and `muted: bool` (default `false`) to `crates/sonora-config/src/lib.rs` (kept off `SYNC_SETTINGS_ALLOWLIST`) and `launcher/src/types.ts`.
  - Added `master_volume_bits` and `master_muted` on `WasapiEngine` + `muted` on `SharedAtomics` (`crates/sonora-wasapi/src/engine.rs`), initialized from `AppConfig` in `launcher/src-tauri/src/lib.rs`; `start_prepared` always enforces `master_volume`/`master_muted`, `render_thread` writes literal zero bytes when muted and settled, and `pack_pcm_samples_slewed` short-circuits `target_gain == 0.0` to `out_bytes.fill(0)` (avoiding `-0.0` sign bit).
  - Added `"mute"` action to `audio_control` in `launcher/src-tauri/src/native_audio.rs` and `launcher/src/api.ts`; stopped `audio_sync_processing` from overwriting master volume/mute; `audio_start_track` and `audio_queue_next` read `eng.effective_volume()`.
  - Updated `AudioEngine.ts` with decoupled `muted` + `fadeMultiplier` + `applyEffectiveOutputGain`, hardware element `.muted = silent`, exact `setValueAtTime(0, ...)` zeroing, and `ctx.setSinkId` + gain reapply in `setOutputDevice`.
  - Wired `App.tsx` (all mute/slider/keyboard/Connect/device-switch/bootstrap/gapless/EOF paths) and `FullscreenPlayer.tsx` (`muted` prop) to the single policy; persisted `volume_pct`/`muted` via `api.saveConfig`.
  - Removed the floating `"Unavailable"` translation status label in `launcher/src/components/BeautifulLyrics.tsx` (only shows `"Translating"` while loading).
- **Verification (2026-12-26 13:45 +0530):**
  - `sonora-config`: **2 passed, 0 failed, 0 ignored**.
  - `sonora-wasapi`: **7 passed, 0 failed, 0 ignored** (incl. `master_mute_survives_volume_changes_and_outputs_zero_effective_gain` and `slewed_packing_zeros_samples_when_muted`; initial run caught IEEE-754 `-0.0` bytes from `-0.8 * 0.0`, fixed via `out_bytes.fill(0)`).
  - `sonora-launcher`: **15 passed, 0 failed, 1 ignored**.
  - `npm.cmd --prefix launcher test`: **12 passed, 0 failed** (incl. `volumePolicy.ts` invariants).
  - `npm.cmd --prefix launcher run build`: **passed** (`build:worker && tsc --noEmit && vite build`, `dist/assets/index-C3axfhvc.js`).
  - Rebuilding `target/release/sonora-launcher.exe` with the updated `dist/` and Rust crates.
  - **Acoustic / manual hardware verification:** **NOT executed** (unit tests cannot prove audible silence; test on a real audible output device across WebAudio, WASAPI, mute-during-buffering, device switching, track transitions, restart while muted, and Connect remote volume). No commit, push, tag, or release triggered.

### 2026-12-26 13:27 +0530 | Cross-Platform Runtime Reliability, Backup Integrity Audit & Release Exe Validation (Uncommitted Local)
- **Desktop release executable (`target/release/sonora-launcher.exe`, 32,681,472 B, `ProductVersion 0.5.0`):** Built cleanly with `cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline` (`4m 02s` incremental rebuild with backup fixes included). Isolated smoke test (`USERPROFILE` + `WEBVIEW2_USER_DATA_FOLDER` in temp dir; user PID `22780` untouched) launched PID `6220` (`TITLE=Sonora`, `44.8 MB` WS), created `library.db` + `-wal` + `-shm` (WAL mode), and hid to tray on `WM_CLOSE` as designed before clean cleanup.
- **5 real cross-platform backup/persistence defects fixed:**
  1. **Android-to-Windows restore missing (`crates/sonora-core/src/backup.rs`):** Added `parse_android_v1_backup` so Windows restores native Android v1 exports (`{"app":"Sonora","version":1,...}`), preserving liked tracks, playlists (`coverUrl`, `spotifyRevision`, `createdAt`), and play history (`fromAccount`, `device`, `listenedMs`, `albumName`, `durationText`) while preserving desktop settings intact and rejecting unsupported versions/missing sections/truncated JSON.
  2. **Android Desktop v2 checksum reporting/fallback (`core/src/main/java/com/sonora/data/backup/BackupValidation.kt`):** Propagated RustCore `checksum_verified` into `BackupPreviewSummary`, refused to silently accept checksummed Desktop v2 backups when `!RustCore.available`, and preserved `createdAt`, `spotifyRevision`, and `coverUrl` on normalized playlists.
  3. **Destructive pre-rename deletion (`crates/sonora-core/src/backup.rs::write_file_atomic`, `crates/sonora-db/src/lib.rs::create_snapshot`):** Replaced `remove_file(dest)` before `rename(&tmp, dest)` with `.bak` stage + rename + rollback on failure.
  4. **Explicit playlist `position: 0` overwritten (`crates/sonora-core/src/runtime.rs::restore_backup_json`):** Only falls back to `idx` when all playlists have `position == 0`.
  5. **Swallowed `save_config` errors (`crates/sonora-core/src/runtime.rs::restore_backup_json`):** Only increments `settings_applied` on `save_config` success and appends an explicit warning on failure/incompatibility.
- **Additional audited defect (not changed here):** Android `History.kt` caps local JSON history at `MAX_RECORDS = 10_000` (desktop SQLite keeps up to `500_000` in backups).
- **Release readiness audit:** All 4 version files aligned at `0.5.0` (`launcher/package.json`, `launcher/src-tauri/Cargo.toml`, `launcher/src-tauri/tauri.conf.json`, `app/build.gradle.kts` `versionCode = 2`).
- **Verification (2026-12-26 13:27 +0530), separated by layer:**
  - **Automated unit/integration tests:** `sonora-core` **72 passed, 0 failed, 0 ignored**; `sonora-db` **12 passed, 0 failed, 0 ignored**; `sonora-launcher` **15 passed, 0 failed, 1 ignored**; `BackupValidationTest` **4 passed, 0 failed, 0 skipped** (via live `sonora_core.dll`, incl. tampered Desktop v2 checksum rejection); `BackupRestoreTest` **2 passed, 0 failed, 0 skipped**.
  - **Desktop isolated release smoke:** PID `6220` launched (`44.8 MB` WS, window `"Sonora"`, SQLite WAL created, `WM_CLOSE` hid to tray; force-stopped cleanly afterward).
  - **Physical Android device tests:** **Not executed** (`adb devices -l` empty).
  - **Manual interactive desktop runtime tests (audio/HLS/Repeat One/shuffle UI/network drop/sleep expiry):** **Not executed** (user's installed PID `22780` was left running undisturbed; full interactive audio soak test requires user testing or dedicated session).
  - **Android `.so` rebuild:** Not rerun yet for the `backup.rs`/`sonora-db` changes; run `scripts/build-android-core.ps1` before packaging the next Android APK.
- **No commit, push, tag, or release triggered.**

### 2026-12-26 13:07 +0530 | Complete Desktop Playback & Queue State Unification (Uncommitted Local)
- Made `sonora-core` (`PlaybackQueueEngine` + `PlayerSessionState`) the single authoritative owner of desktop queue/playback state, adding `QueueSnapshot.revision` (`#[serde(default)]`), `PersistedQueueState` persisted in SQLite `settings` (`playback_queue_v1`, zero schema change, restored paused on startup), `replace_with_list_options` (`preserve_shuffle` / `start_shuffled`), `replace_upcoming`, `patch_tracks`, `set_repeat`, `set_shuffle_mode`, `append_autoplay`, `patch_queue_tracks`, `player_state`, internal queue steering in `record_listen_outcome`, and `Playing`/`Paused` preservation on `previous_track` `RestartCurrent`.
- Expanded thin Tauri `core_*` commands in `launcher/src-tauri/src/lib.rs` from 8 to **19** with atomic `{ ..., queue, player }` responses, typed DTOs and deterministic helpers in `launcher/src/state/playbackSync.ts`, and typed wrappers in `launcher/src/api.ts`.
- Refactored `launcher/src/App.tsx` to remove `sessionBackStackRef`, `unshuffledUpcomingRef`, `playNextItemsRef`, `fisherYates`, `identifyQueueTracks`, `computeNextQueueTarget`, `replaceQueue`, and local `playbackEpochRef += 1` increments. `setQueue`, `setQueueIndex`, `setRepeatMode`, `setShuffled`, and read-only `autoplayIdsRef` are updated exclusively through `applyCoreQueueSnapshot`; `activeVideoKey` keys on `queue_item_id` (no restart on index shifts); `streamGuardRef` isolates in-flight I/O aborts; `restoredAwaitingPlayRef` prevents auto-playing restored sessions on startup.
- **Verification (2026-12-26 13:07 +0530):**
  - `cargo test -p sonora-core --offline --lib`: **70 passed, 0 failed, 0 ignored**.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: **15 passed, 0 failed, 1 ignored**.
  - `cargo build --manifest-path launcher/src-tauri/Cargo.toml --offline`: **passed** (`dev` profile, `51.61s`).
  - `npm.cmd --prefix launcher test`: **11 passed, 0 failed** (incl. 19-cmd parity, deterministic projection/staleness tests, and static `App.tsx` zero-competing-state invariant).
  - `npm.cmd --prefix launcher run build`: **passed** (`build:worker && tsc --noEmit && vite build`).
  - **Not verified:** Live desktop audio/UI soak test against the rebuilt binary; no commit, push, tag, or release triggered.

### 2026-12-26 12:53 +0530 | `LastFmTest`, `App.tsx` Core Bridge Wiring, 3-ABI Android `.so` Rebuild & Android 17 Emulator Smoke Check (Uncommitted Local)
- Added `core/src/test/java/com/sonora/data/lastfm/LastFmTest.kt` (3 Robolectric tests covering wiki summary parsing/stripping, untrusted/short payload rejection, and scrobble queue lifecycle).
- Wired `launcher/src/App.tsx` to `reconcilePlayerSession` + `api.corePlaybackSnapshot()` on startup and mirrored `toggleShuffle` (`api.coreToggleShuffle`), `cycleRepeat` (`api.coreCycleRepeat`), and `playFromList` (`api.corePlayTracks` + `api.coreSetPlaybackStatus("Playing", 0)`).
- Rebuilt all 3 Android native ABIs via `scripts/build-android-core.ps1` so Android includes the `contract.rs` `missing field` classification fix (`arm64-v8a` 15,794,800 B, `armeabi-v7a` 11,537,648 B, `x86_64` 15,732,064 B).
- Built `:app:assembleDebug --offline` (`app/build/outputs/apk/debug/app-debug.apk`, 103,714,752 B) and verified on Android 17 emulator `Medium_Phone_API_37.0` (`emulator-5554`, `sdk_gphone64_x86_64`, API 37.0).
- **Verification (2026-12-26 12:53 +0530):**
  - `LastFmTest` XML: **3 passed, 0 failed, 0 skipped**.
  - `npm.cmd --prefix launcher test`: **9 passed, 0 failed**; `npm.cmd --prefix launcher run build`: passed (`build:worker && tsc --noEmit && vite build`).
  - `scripts/build-android-core.ps1`: passed for `arm64-v8a`, `armeabi-v7a`, `x86_64`.
  - `:app:assembleDebug --offline`: **BUILD SUCCESSFUL in 2m 55s**.
  - Emulator smoke & restart (`emulator-5554`): install **Success**; initial launch PID **5289** loaded `lib/x86_64/libsonora_core.so` and `lib/x86_64/libsonora_core_jni.so` (`ok`, 0 fatal/linker errors); force-stop + relaunch PID **5534** (0 crash/error/linker hits); shut down cleanly via `adb -s emulator-5554 emu kill`.
  - `git diff --check`: exit 0; 0 em dashes; `AudioDsp.kt` and `Cargo.lock` untouched. No commit, push, tag, or release triggered.
- **Still unverified / open:** Physical Android hardware checks (real audio playback, Bluetooth/USB-DAC, AudioFocus, live PoToken WebView, live HLS/YouTube stations, two-device Connect, Listen Together live talk), rebuilt desktop release exe soak test for live stations and long `Repeat One` loops, live `sp_dc` Spotify and Last.fm credential tests, full removal of remaining local `App.tsx` queue refs (`clearUpcoming` mirroring included), retirement of legacy Kotlin subsystems after hardware verification, and optional `SONORA_KEYSTORE_SHA256` / `keys/desktop-update-ed25519.pem`.

### 2026-12-26 12:45 +0530 | Fix Mid-Song Loop Restarts, Random Skips, Live HLS Stall & Live Badge (Uncommitted Local)
- **Mid-song loop restarts & random mid-song skips:**
  - `launcher/src-tauri/src/audio_proxy.rs`: lowered `CACHE_TTL` from 30 min to 15 min (prevents stale signed URLs during long `Repeat One` loops) and added a 2nd backoff retry (120 ms, 350 ms) before attempting mid-stream URL refresh.
  - `launcher/src-tauri/src/native_audio.rs`: added 3-attempt retry with backoff (120 ms, 240 ms) in `LoopbackRangeSource::fetch_page` instead of immediately failing with `UnexpectedEof`.
  - `launcher/src/App.tsx`: added premature-EOF recovery in both WebAudio `onEnded` and native WASAPI `st.ended` (`dur >= 15 && cur > 0.5 && cur < dur - 5` refreshes stream URL and resumes at `cur` instead of restarting/skipping), and reset `streamRetryRef` on clean `Repeat One` loops.
- **Live stations stuck buffering at `0:00 / 0:00` + wrong `HI-RES` badge:**
  - `launcher/src-tauri/src/audio_proxy.rs`: upgraded `handle_hls_live_proxy` to walk candidate media playlists (audio-only first, then lowest-bandwidth muxed variant), detect fMP4/CMAF (`#EXT-X-MAP` init segment + `ftyp`/`moof`/`styp` -> `audio/mp4`) vs ADTS AAC (`audio/aac`), retain PAT/PMT PIDs across segments via `TsDemuxState`, stop forwarding raw MPEG-TS garbage when zero ADTS frames are found, and fetch the first live-edge audio segment **before** writing `HTTP/1.1 200 OK` (fail fast with `502` instead of hanging WebView2 forever).
  - `launcher/src/App.tsx` and `launcher/src/components/FullscreenPlayer.tsx`: display `"Live"` instead of hardcoded `"Hi-Res"` for `LIVE` / `mpegurl` streams.
- **Verification (2026-12-26 12:45 +0530):**
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: **15 passed, 0 failed, 1 ignored** (includes new `hls_fmp4_and_candidate_fallback_helpers_work`; removed unused `demux_ts_to_adts_aac` test helper afterward).
  - `npm.cmd --prefix launcher test`: **9/9 passed**; `npm.cmd --prefix launcher run build`: passed (`build:worker && tsc --noEmit && vite build`).
  - `git diff --check`: exit 0; 0 em dashes; `AudioDsp.kt` and `Cargo.lock` untouched.
- **Unverified / Next:** Live YouTube station stream test (e.g. "The Romantic Station by Bruno Mars") and long-loop desktop playback still require running a rebuilt release exe (`cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`). No commit, push, tag, or release triggered.

### 2026-12-26 12:40 +0530 | Runtime Dependency Audit, Social Cutover, Core Playback Tauri Bridge & Contract Bug Fix (Uncommitted Local)
- Audited production coupling of `PlaybackService.kt` (4,296 lines, 0 `RustCore` refs), `AppSettings.kt` (1,581 lines, 114 callers, 104 tests), `StreamResolver.kt` (2,573 lines, 21 callers), `SpotifyWebPlayer.kt` (513 lines, 9 callers), `LyricsRepository.kt` (574 lines, 6 callers), `launcher/src/App.tsx` (8,290 lines, 0 `playbackSync` refs), and `launcher/src-tauri/src/` (0 prior `PlaybackQueueEngine`/`PlayerSessionState` refs). Full map in `docs/SONORA_MIGRATION_TRACKER.md`.
- Cut over `LastFm.kt::flush` scrobbles and `ListenBrainz.kt::{playingNow,flush}` single listens to `RustCore` when available (preserving offline retry queues and batch import).
- Exposed 8 authoritative `core_*` playback/queue Tauri commands in `launcher/src-tauri/src/lib.rs` and `api.core*` wrappers in `launcher/src/api.ts`.
- Fixed real error-classification bug in `crates/sonora-core/src/contract.rs`: `missing field` payload errors matched `missing ` (`not_found`) before `invalid_input`.
- Added `core/src/test/java/com/sonora/core/RustCoreRegressionTest.kt` (host-JVM JNI bridge matrix), `state::tests::core_playback_queue_contract_matrix`, and `core_*` command parity test in `launcher/src/contract.test.mjs`.
- **Verification (2026-12-26 12:40 +0530):**
  - Unit/contract: `sonora-core` **67/67**, `sonora-launcher` **14/14 (1 ignored)**, `npm.cmd --prefix launcher test` **9/9**, `npm.cmd --prefix launcher run build` passed.
  - Host-JVM JNI bridge integration (`sonora_core.dll`, NOT Android hardware): **18 passed, 0 failed, 0 skipped** (`RustCoreContractTest` 3, `RustCoreRegressionTest` 2, `RustCoreTest` 2, `ListenBrainzTest` 4, `SponsorBlockTest` 7) + `:app:compileDebugKotlin` succeeded.
  - Android device/emulator tests: **not executed** (`adb devices -l` empty; `Medium_Phone_API_37.0` AVD present).
  - `git diff --check`: exit 0; 0 em dashes; `AudioDsp.kt` and `Cargo.lock` untouched. No commit, push, tag, or release triggered.
- **Next:** Rebuild Android `.so` (`scripts/build-android-core.ps1`) for the `contract.rs` fix, run live checks on `Medium_Phone_API_37.0` / hardware, then incrementally switch `App.tsx` handlers onto `api.core*` + `reconcilePlayerSession`.

### 2026-12-26 03:46 +0530 | SkipSegment Parity, Social Cutover, Modular Splits & Push to `origin/main`
- Extended `sonora-model::SkipSegment` with optional `uuid` and `video_duration_ms`, populated them in `crates/sonora-ytm/src/lyrics.rs`, and retired Kotlin's JSON parser in `SponsorBlock.kt::parse` in favor of `RustCore.sponsorblockParsePrefix`.
- Cut over `LastFm.kt::nowPlaying` and `ListenBrainz.kt::signIn` to `RustCore` (adding `RustCore.trackJson`).
- Decomposed `crates/sonora-db/src/types.rs` out of `lib.rs`, extracted `launcher/src-tauri/src/media_sources.rs` (29 commands) out of `integrations.rs` (zero warnings), and added `launcher/src/state/playbackSync.ts` (`reconcilePlayerSession`) with unit tests.
- **Verification (2026-12-26 03:46 +0530):**
  - `cargo test --workspace --offline --lib`: **192 passed, 0 failed, 2 ignored** (all 11 crates); `sonora-launcher` re-verified warning-free (`13 passed, 0 failed, 1 ignored`).
  - `cargo build -p sonora-core --offline` and `scripts/build-android-core.ps1`: passed (`sonora_core.dll` + all 3 Android `.so` ABIs rebuilt).
  - `npm.cmd --prefix launcher test`: **8/8 passed**; `npm.cmd --prefix launcher run build`: passed.
  - `.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest ... :app:compileDebugKotlin --offline --console=plain`: **BUILD SUCCESSFUL in 54s** (XML: **77 passed, 0 failed, 0 skipped**).
- **Still open:** Live on-device verification before retiring `PlaybackService.kt`, `AppSettings.kt`, `StreamResolver.kt` (PoToken WebView), `SpotifyWebPlayer.kt`, and `LyricsRepository.kt`; deeper splits of `App.tsx`, `PlaybackService.kt`, and `MusicRepository.kt`; optional `SONORA_KEYSTORE_SHA256` and `keys/desktop-update-ed25519.pem`.

### 2026-12-26 03:34 +0530 | Phases 3B-3E Complete FFI Wiring, SponsorBlock Privacy Parity, Phase 4 Gate & Android .so Rebuild (Uncommitted Local)
- **Phase 3B (SponsorBlock privacy parity + Radio + Social):** Added `parse_sponsorblock_prefix_response` and `fetch_sponsorblock_by_prefix` (`crates/sonora-ytm/src/lyrics.rs`), `sponsorblock_hash_prefix` (`ring::digest::SHA256`, `crates/sonora-core/src/runtime.rs`), upgraded desktop `integrations.rs::fetch_sponsorblock` to SHA-256 4-hex prefix lookup (matching Android privacy), added 10 new FFI actions (`sponsorblock_hash_prefix`, `sponsorblock_parse_prefix`, `fetch_sponsorblock`, `fetch_radio_stations`, `lastfm_*`, `listenbrainz_*`), and delegated `SponsorBlock.kt::hashPrefix` to `RustCore`.
- **Phase 3C (Library, Backup v2, strict `AlbumMatch`):** Wired 21 library/playlist/folder/release/config/replay/EQ actions in `RustCore.kt`, routed desktop v1/v2 validation in `BackupValidation.kt` through Rust `backup_validate`, and removed all `?: AlbumMatch.*` fallback chains in `MusicRepository.kt`.
- **Phase 3D-3E (100% FFI coverage):** Wired all remaining playback/queue/download/local/audio/connect/subsonic/search/browse/home/stream/lyrics/cookie actions into `RustCore.kt` (renamed duplicate `setYtmCookie` overload to `persistYtmCookie`). **136/136** top-level `ffi.rs` actions are now wired in `RustCore.kt`.
- **Phase 4 (Test harness & parity gate):** Added `"test": "node --test src/contract.test.mjs"` to `launcher/package.json`, added automated **100% `ffi.rs` <-> `RustCore.kt` coverage gate**, and added `phase3aAnd3bHelpersExecuteOverLiveJni` in `RustCoreContractTest.kt`.
- **Android native rebuild:** Rebuilt `arm64-v8a`, `armeabi-v7a`, and `x86_64` `libsonora_core.so` via `scripts/build-android-core.ps1` (including Phase 2, 3A, and 3B-3E changes).
- **Verification (2026-12-26 03:34 +0530):**
  - `cargo test --workspace --offline --lib`: **192 passed, 0 failed, 2 ignored** (all 11 crates).
  - `cargo build -p sonora-core --offline`: passed (`sonora_core.dll` rebuilt).
  - `scripts/build-android-core.ps1`: passed for all 3 ABIs.
  - `npm.cmd --prefix launcher test`: **7/7 passed**.
  - `npm.cmd --prefix launcher run build`: passed (`build:worker && tsc --noEmit && vite build`).
  - `.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest ... :app:compileDebugKotlin --offline --console=plain`: **BUILD SUCCESSFUL in 1m 52s** (XML: **73 passed, 0 failed, 0 skipped**).
  - `git diff --check`: exit 0; em-dash count: 0; `AudioDsp.kt` and `Cargo.lock` untouched.
- **Open (requires live on-device verification / larger refactors):** Runtime cutover of Android `PlaybackService.kt`, `AppSettings.kt`, `StreamResolver.kt` (PoToken WebView), `SpotifyWebPlayer.kt`, `LyricsRepository.kt`, and `LastFm`/`ListenBrainz` callers onto the newly wired `RustCore` APIs; reconciling `App.tsx` local state against `PlayerSessionState`; decomposing oversized files (`App.tsx`, `integrations.rs`, `sonora-db/src/lib.rs`, `PlaybackService.kt`, `MusicRepository.kt`).

### 2026-12-26 03:23 +0530 | Phase 3A Low-Risk Unification & Together Room-Code Fix (Uncommitted Local)
- Fixed real cross-platform bug in `crates/sonora-core/src/together.rs`: `ROOM_CODE_LEN` was `6` (rejecting actual 12-char Android/desktop codes); updated to `12` with `ROOM_CODE_ALPHABET = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ"` and added `parse_room_code`.
- Added canonical Rust implementations (zero new deps): `GRAPHIC_EQ_PRESETS` (`crates/sonora-dsp/src/eq.rs`), `should_report_youtube_play` (`crates/sonora-core/src/account_history.rs`), and Unicode `album_{bare_title,same_title,from_title,shares_artist}` (`crates/sonora-model/src/lib.rs`).
- Wired 7 new FFI actions in `crates/sonora-core/src/ffi.rs`, `get_eq_presets` in `launcher/src-tauri/src/lib.rs`, 6 wrappers in `core/src/main/java/com/sonora/core/RustCore.kt`, and delegated `MusicRepository.kt` `AlbumMatch` lookups to `RustCore`.
- Added Phase 3A drift-prevention tests in `launcher/src/contract.test.mjs` verifying `together/crypto.ts`, `AudioEngine.ts` `EQ_PRESETS`, and `historyThreshold.ts` match Rust verbatim.
- Kept `:shared` KMP files intact (pure JVM module with no `:core` dependency) and kept `inviteQr.ts` as UI QR matrix rendering.
- **Verification (2026-12-26 03:23 +0530):**
  - `cargo test -p sonora-model -p sonora-dsp -p sonora-core --offline --lib`: `sonora-model` 3/3, `sonora-dsp` 5/5, `sonora-core` 67/67 passed (0 failed, 0 ignored).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib state::tests`: 1/1 passed.
  - `cargo build -p sonora-core --offline`: passed (`sonora_core.dll` rebuilt).
  - `node --test launcher/src/contract.test.mjs`: 6/6 passed.
  - `npm.cmd --prefix launcher run build`: passed.
  - `.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest --tests "com.sonora.core.RustCoreContractTest" --tests "com.sonora.core.RustCoreTest" :app:compileDebugKotlin --offline --console=plain`: BUILD SUCCESSFUL in 44s (XML: `RustCoreContractTest` 2/2, `RustCoreTest` 2/2, `AlbumMatchTest` 4/4, `VideoThumbnailTest` 6/6, `RoomKeyTest` 2/2).
  - `git diff --check`: exit 0; 0 em dashes; `AudioDsp.kt` and `Cargo.lock` untouched.

### 2026-12-26 03:17 +0530 | Phase 1 Audit & Phase 2 Shared Contracts (Uncommitted Local)
- Created [docs/SONORA_MIGRATION_TRACKER.md](docs/SONORA_MIGRATION_TRACKER.md) with full Phase 1 inventory across `crates/` (10 crates, 42,356 lines), `launcher/src-tauri/` (16 files, 161 commands), `launcher/src/` (TS backend duplicates & 0 prior tests), `core/` (310 `.kt`, 21 `RustCore` callers, 27 `SharedPreferences`), `app/` (230 `.kt`), and `shared/` (7 `.kt`).
- Implemented Phase 2 canonical RustCore contract across all 3 layers (zero new dependencies, `Cargo.lock` and `AudioDsp.kt` untouched):
  - `crates/sonora-core/src/contract.rs` + `lib.rs` + `ffi.rs`: `CONTRACT_VERSION = 1`, `CoreErrorCode` (12 variants), `ContractError`, backward-compatible `ContractEnvelope<T>`, `ContractDescriptor`, `extract_epoch`, `EpochGate`, and `"contract_info"` action with `_epoch` echo.
  - `launcher/src-tauri/src/{state,lib}.rs`: `map_core_error` and `get_core_contract` Tauri command.
  - `core/src/main/java/com/sonora/core/RustCore.kt`: typed contract DTOs, `contractInfo()`, and `dispatchContract(action, payloadJson, epoch)`.
  - `launcher/src/contract.ts`, `types.ts`, `api.ts`: matching constants/types, `isRetryableErrorCode`, `createEpochGuard()`, and `api.getCoreContract()`.
- Added cross-platform contract tests (`contract::tests` in Rust, `state::tests` in Tauri, `launcher/src/contract.test.mjs`, `core/src/test/java/com/sonora/core/RustCoreContractTest.kt`).
- **Verification (2026-12-26 03:17 +0530):**
  - `cargo test -p sonora-core --offline --lib`: 67 passed, 0 failed, 0 ignored.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib state::tests`: 1 passed, 0 failed.
  - `cargo build -p sonora-core --offline`: passed (host-JVM `sonora_core.dll` rebuilt).
  - `node --test launcher/src/contract.test.mjs`: 3 passed, 0 failed.
  - `npm.cmd --prefix launcher run build`: passed (`build:worker && tsc --noEmit && vite build`).
  - `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.RustCoreContractTest" --tests "com.sonora.core.RustCoreTest" :app:compileDebugKotlin --offline --console=plain`: BUILD SUCCESSFUL in 50s (XML: 4 passed, 0 failed, 0 skipped).
  - `git diff --check`: exit 0; 0 em dashes across diff and new files.
- **Secrets check:** Existing GitHub Secrets left untouched; Windows Authenticode cert skipped per user preference. Local APKs are signed with `CN=Android Debug` (`8569cac7...`), not the release keystore, so `SONORA_KEYSTORE_SHA256` was intentionally left unset to avoid breaking CI signing checks. No committed `keys/desktop-update-ed25519.pem` exists (write-only GitHub Secret `DESKTOP_UPDATE_SIGNING_KEY` cannot be reversed to recover its public key).
- **Unverified / Next:** Rebuild Android `.so` libs (`scripts/build-android-core.ps1`) after Phase 2 before packaging an Android APK. Ready for Phase 3A (low-risk TS/`shared/` duplicate removal).

### 2026-12-26 02:34 +0530 | Release Hardening, Updaters, Launch at Login & Wave 4 RustCore (Uncommitted Local)
- **Part A (Release workflow hardening):**
  - `.github/workflows/release.yml`: pinned `android`, `windows`, and `release` checkouts plus `target_commitish` to `needs.prepare.outputs.sha`; explicitly required all 4 Android signing values; added `shopt -s nullglob` and zero-APK failure guard; enforced `WINDOWS_CERT_PASSWORD` when signing; asserted exact artifact counts (`1` `.msi`, `1` NSIS `.exe`, `1` `sonora-launcher.exe`); avoided double-signing `portable.exe`; added `if: always()` `cert.pfx` cleanup; checked out `release-stamp` from `origin/main` before version-stamp commit.
  - `.github/workflows/desktop-release.yml`: aligned Windows signing password check, exact artifact count assertions, no double-sign on `portable.exe`, and `if: always()` `cert.pfx` cleanup.
  - Fixed `scripts/release/set-version.mjs` positional arg bug when `--root` is omitted; verified `next-version.mjs`, `set-version.mjs`, and `launcher/src-tauri/tauri.conf.json` via local Python validation script.
- **Part B & C (Windows background updater & launch at login, zero new Cargo deps):**
  - Added `auto_update` (default `true`) and `launch_at_login` in `crates/sonora-config/src/lib.rs`.
  - Added `launcher/src-tauri/src/autostart.rs` (HKCU `Run` via `reg.exe` with `CREATE_NO_WINDOW`, `--autostart` detection) and `launcher/src-tauri/src/updater.rs` (10s startup delay + 6h poll, strict semver comparison, trusted Sonora GitHub URL guard, `-windows-x64-setup.exe` selector, mandatory SHA-256 verification via `digest` or `checksums-sha256.txt` / `*-desktop-SHA256SUMS.txt`, `.part` download with 3 retries/timeouts/cancellation/atomic rename, silent NSIS `/S /UPDATE /R` + clean exit, stale installer cleanup).
  - Wired Tauri commands and settings toggles in `launcher/src-tauri/src/integrations.rs`, `launcher/src-tauri/src/lib.rs`, `launcher/src/types.ts`, `launcher/src/api.ts`, and `launcher/src/components/SettingsView.tsx`.
- **Part D (Android updater hardening):**
  - Updated `core/src/main/java/com/sonora/data/UpdateCheck.kt` to parse/persist GitHub `digest`, prefer standardized `Sonora-{version}-android-universal.apk` and `checksums-sha256.txt`, and align periodic checks to 6h.
  - Updated `core/src/main/java/com/sonora/data/Updater.kt` with trusted URL guard, free-space check (128 MB / `2x` APK), mandatory SHA-256 verification, `.part` cleanup on error, and `USER_ACTION_NOT_REQUIRED` on Android 12+ gated by `canInstall(context)` with existing interactive fallback.
  - Expanded `core/src/test/java/com/sonora/data/UpdateCheckTest.kt` (7/7 passed).
- **Wave 4 (Direct RustCore delegations & native rebuild):**
  - Delegated `SmartDownloads.smartDownloadAllowed`, `SongTraits.{tempoGap, keySteps, roughness}`, and `NewReleases.diff` directly to `sonora-core` via `crates/sonora-core/src/ffi.rs` and `core/src/main/java/com/sonora/core/RustCore.kt`.
  - Updated `core/src/test/java/com/sonora/data/releases/NewReleasesFallbackTest.kt` to assert active host-JVM `RustCore.available == true` (matching `SubsonicFallbackTest` and `PodcastFeedsTest`).
  - Rebuilt Android JNI `.so` libraries for `arm64-v8a`, `armeabi-v7a`, and `x86_64` via `scripts/build-android-core.ps1`.
- **Verification (2026-12-26 02:34 +0530):**
  - `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.UpdateCheckTest" --tests "com.sonora.data.download.SmartDownloadsTest" --tests "com.sonora.playback.mix.SongTraitsReadingTest" --tests "com.sonora.data.releases.*" --tests "com.sonora.data.links.MusicLinksTest" --tests "com.sonora.data.addons.AddonProtocolTest" --tests "com.sonora.data.telegram.TelegramSessionTest" :app:compileDebugKotlin --offline --console=plain`: BUILD SUCCESSFUL in 33s (XML totals: 45 passed, 0 failed, 0 skipped: `AddonProtocolTest` 10, `SmartDownloadsTest` 4, `MusicLinksTest` 4, `NewReleasesFallbackTest` 1, `NewReleasesTest` 4, `TelegramSessionTest` 12, `UpdateCheckTest` 7, `SongTraitsReadingTest` 3).
  - Earlier in same uncommitted working tree: `npm.cmd --prefix launcher run build` passed; `cargo test --workspace --offline --lib` passed (185 passed, 0 failed, 2 ignored); `cargo build -p sonora-core --offline` passed; `scripts/build-android-core.ps1` passed for all 3 ABIs; release-script validation script passed.
  - `git diff --check`: exit 0; `AudioDsp.kt` and `Cargo.lock` untouched; 0 em dashes in diff and new files.
- **Unverified / Open:** `PyYAML` absent locally (full YAML AST parse skipped); live GitHub Actions release run, silent NSIS `/S /UPDATE /R` upgrade, and on-device Android `PackageInstaller` unattended update not executed. Wave 5+ legacy Kotlin unification (`lyrics`, `spotify`, `lastfm`/`listenbrainz`, `radio`, `sponsorblock`, `innertube`, `MusicRepository.kt`) remains open. No commit, push, tag, or release triggered.

### 2026-12-26 02:23 +0530 | Milestone 2: RustCore Migration Matrix & Wave 3 (Uncommitted Local)
- Completed full Milestone 2 inventory across all 43 packages / 310 Kotlin files in `core/src/main/java/com/sonora/`, all 10 Rust crates in `crates/`, and all 14 Tauri adapter files in `launcher/src-tauri/src/`, documented in `docs/RUSTCORE_MIGRATION_MATRIX.md`.
- Completed Wave 3 direct RustCore delegations (zero duplicate fallback logic in Kotlin):
  - `core/src/main/java/com/sonora/data/links/MusicLinks.kt`: `linkIn`, `parseUniTune`, and `parsePlatforms` now delegate directly to `sonora_ytm::links` via `RustCore` (`external_link_in_text`, `parse_unitune_found`, `parse_unitune_platforms`).
  - `core/src/main/java/com/sonora/data/telegram/TelegramKeys.kt`: `validId` and `validHash` now delegate directly to `sonora_core::telegram` via `RustCore` (`tg_valid_id`, `tg_valid_hash`).
  - `core/src/main/java/com/sonora/data/addons/AddonModels.kt`: `AddonProtocol.manifest` now delegates directly to `sonora_core::addons::parse_manifest` (`addon_validate_manifest`) after adding exact `0`/`1`/`"0"`/`"1"` boolean flag and numeric quality option parity in `crates/sonora-core/src/addons.rs`.
- **Verification (2026-12-26 02:23 +0530):**
  - `cargo test -p sonora-core --offline --lib`: 62 passed, 0 failed, 0 ignored (including assertions for all 5 new FFI actions and `allowDownloads: 0` / `checkValidLossless: "1"`).
  - `cargo build -p sonora-core --offline`: passed in 17.06s (rebuilt host-JVM `sonora_core.dll`).
  - `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.links.MusicLinksTest" --tests "com.sonora.data.addons.AddonProtocolTest" --tests "com.sonora.data.telegram.TelegramSessionTest" --tests "com.sonora.core.RustCoreTest" :app:compileDebugKotlin --offline --console=plain`: BUILD SUCCESSFUL in 2m 5s.
  - `git diff --check` and em-dash scan: 0 issues, 0 em dashes. `AudioDsp.kt` untouched.
- **Note:** Kept uncommitted alongside the preceding `RELEASE_STANDARD.md` local changes (which requested no commit/push/tag).

### 2026-12-26 01:41 +0530 | Release Standard Integration (Uncommitted Local)
- Added zero-dependency semver scripts `scripts/release/next-version.mjs` (anchors on `0.5.x` line so legacy upstream `v1.0.1..v1.2.0` tags never cause an accidental jump) and `scripts/release/set-version.mjs` (stamps `Cargo.toml`, `launcher/src-tauri/Cargo.toml`, `launcher/src-tauri/tauri.conf.json`, `launcher/package.json`, `app/build.gradle.kts` with monotonic `versionCode = X*1000000 + Y*1000 + Z`, and `SettingsView.tsx`).
- Unified `.github/workflows/release.yml` to run `prepare -> tdlib + android + windows -> atomic release` with standardized artifact names (`Sonora-{version}-android-universal.apk`, `Sonora-{version}-windows-x64-setup.exe`, `Sonora-{version}-windows-x64.msi`, `Sonora-{version}-windows-x64-portable.exe`, `checksums-sha256.txt`) and `chore(release): vX.Y.Z [skip ci]` version-stamp commit back to `main`.
- Converted `.github/workflows/desktop-release.yml` to `workflow_dispatch`-only manual fallback (removed duplicate `workflow_run` auto-trigger) and aligned its filenames to omit the `v` prefix.
- Added `"windows": { "nsis": { "installMode": "currentUser" } }` in `launcher/src-tauri/tauri.conf.json` for UAC-free per-user NSIS installs.
- Added `docs/RELEASING.md` covering pipeline behavior, artifact naming, required/optional secrets, and remaining updater/autostart gaps.
- Left uncommitted per `RELEASE_STANDARD.md` section 7 (no commit, push, tag, or release triggered).

### 2026-12-26 01:41 +0530 | Documentation, Governance & Bug-Fix Checkpoint
- `f5a712ac` (2026-12-26 01:41:23 +0530): Fixed 6 desktop/core bugs:
  1. **Live streams & YouTube-only audio:** `fetch_track_player_meta` checks `is_live` and duration before lossless/JioSaavn mirrors; skips external substitution on primary and fallback paths when live or duration unknown. Added pure-Rust `handle_hls_live_proxy` (audio playlist selection, live-edge polling, 188-byte MPEG-TS to ADTS AAC demuxer) and routed `LIVE` / `mpegurl` streams through WebAudio `<audio>` with debounced 1.2s epoch-guarded reconnect.
  2. **Artist/Song radio latency:** `startRadioFor(seed)` now starts seed playback immediately, guards async recommendations with `radioRequestEpochRef`, appends deduplicated tracks after the seed, and uses bounded `tokio::time::timeout` guards in `SonoraCore::recommend_up_next`.
  3. **Track matching accuracy (Rasputin / remix hijack):** Expanded `title_variant_tags` and `strict_track_match_with_album`, preserved non-credit/non-remaster parentheticals in `core_track_title`, normalized artist punctuation, rejected unexpected lead collaborators (e.g. `Majestic, Boney M.` for `Boney M.`), and tightened duration tolerance to `<= 3s`.
  4. **Audio Signal Path modal:** Deduplicated `01 SOURCE` subline tokens (`Lossless · FLAC`) and suppressed contradictory `Spatial Audio` on `04 OUTPUT` when `reference_bypass` is active or `immersion === "OrdinaryStereo"`.
  5. **Queue/track row hover artifact:** Removed overflowing `WarmTooltip` inside `content-visibility: auto` track rows (replaced with native `title` + `aria-label`) and standardized `28px x 28px` inline action buttons with crisp light/dark hover pills.
  6. **Fullscreen Cinema lyrics centering:** Added high-specificity centering rules scoped to `.immersive-player.is-cinema .cinema-lyric-stage` without altering `Now playing` split mode.
- `04757e9a` (2026-12-26 01:41:23 +0530): Removed Android Kotlin fallbacks (Waves 1-2) across `VoiceFrames`, `ConnectGroup`, `PlayMail`, `ConnectMessages`, `ConnectSession`, `History`, `LibraryStore`, `Audiobooks`, `AutoEq`, `SongComments`, `PodcastFeeds`, and `Subsonic`. Added host-JVM JNI bridge in `crates/sonora-core/src/ffi.rs`, multi-instance `connect_guards` in `runtime.rs`, Robolectric sandbox loader in `RustCore.kt`, and CI Rust build step in `.github/workflows/ci.yml`.
- **Verification (2026-12-26 01:41 +0530):**
  - `npm.cmd --prefix launcher run build` (`build:worker && tsc --noEmit && vite build`): passed.
  - `cargo test -p sonora-ytm --offline --lib`: 68 passed, 0 failed, 1 ignored.
  - `cargo test -p sonora-core --offline --lib`: 62 passed, 0 failed, 0 ignored.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib audio_proxy::tests`: 2 passed, 0 failed, 1 ignored.
  - `.\gradlew.bat :core:testDebugUnitTest ... :app:compileDebugKotlin --offline --console=plain`: BUILD SUCCESSFUL in 1m 47s.
  - `cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`: passed in 3m 45s (`target/release/sonora-launcher.exe`, 31.6 MB).
  - `git diff --check` and em-dash scan: 0 issues, 0 em dashes added. `AudioDsp.kt` untouched.
- **Docs added (2026-12-26 01:41 +0530):** Created `SONORA_COMPLETION_ROADMAP.md`, root `AGENTS.md`, nested `{crates,launcher,app,web}/AGENTS.md`, and renamed `kuberbassi/CODEX_HANDOFF.md` to `SONORA_IMPLEMENTATION_TRACKER.md`.

### 2026-12-25 18:00 to 20:36 +0530 | Release v0.5.0, Backup v2, Last.fm, Remix Parity & Bridge
- `3a408102` (2026-12-25 20:36:39 +0530): Extend Android RustCore bridge, delegate VoiceFrames, and confirm history clear.
- `0d2554ff` (2026-12-25 20:32:39 +0530): Add mobile-parity Remix reverb/pitch/8D/3D effects, fix Reset pill, and replace native confirms.
- `c2e25394` (2026-12-25 20:29:29 +0530): Fix Last.fm desktop auth flow with system browser launch and auto-polling.
- `cbb8edf4` (2026-12-25 20:27:07 +0530): Align TV fullscreen audio badge with Up Next column width.
- `cf53eb60` (2026-12-25 20:25:12 +0530): Add Backup v2 UI, cross-platform restore harmony, and full history sync.
- `d255013a` (2026-12-25 20:10:27 +0530): Bump version to 0.5.0 and fix desktop-release checkout ref (Windows release run `51801235830` published signed `.exe`, `.msi`, portable, and SHA256SUMS + `.sig`).
- `c4d70338` (2026-12-25 20:04:18 +0530): Fix Remix DSP handoff, Speed Dial MIX badge, Replay shape, Search hover, Wave 4 Android parity, and desktop release workflow.
- `bcb96ca2` (2026-12-25 19:46:12 +0530): Add MIX/LIVE artwork badges, YouTube live HLS support, and Radio Mood Mixes Hub.
- `3bf20e0d` (2026-12-25 19:38:46 +0530): Use pointer-capture drag-and-drop for WebView2 queue reordering.
- `10505af9` (2026-12-25 19:36:11 +0530): Add mobile-parity Remix tab, track taste signals, and single-row EQ presets.
- `7b00a1a0` (2026-12-25 19:21:56 +0530): Sort YouTube Music, Spotify, and Home mixes numerically.
- `c7d68a21` (2026-12-25 19:17:52 +0530): Polish Wrapped branding/buttons/rows and reconnect live YouTube stations on premature end.
- `2999beb2` (2026-12-25 19:05:08 +0530): Remove background circles for plain depth wash, card-less Your listening, and single-row EQ presets.
- `5efabbca` (2026-12-25 18:58:27 +0530): Add queue drag-and-drop handles, double-skip guard, and smart default-on romanization.
- `f76e1b89` (2026-12-25 18:47:06 +0530): Add lyrics romanization, remove custom endpoints/tempo clutter, context duplicate guard, and fix sticky controls.
- `6db12898` (2026-12-25 18:30:50 +0530): Fix Discord song title/grey logo, Listening Clock ms-to-min, 4th stat card, and fullscreen clearance.
- `acf31e62` (2026-12-25 18:25:46 +0530): Add Last.fm runtime env fallback and gitignored secret backup template.
- `d9b1c55c` (2026-12-25 18:23:28 +0530): Fix fullscreen gap, shuffle-on-click tail, floating title color, and Discord logo URL.
- `37cff43c` (2026-12-25 18:13:06 +0530): Fix TrackRow artist strip double-click, smooth side panel open/close, and drop active row outline.
- `177dfa58` (2026-12-25 18:09:37 +0530): Rebalance fullscreen alignment, switch queue controls to icons, and cut WebView2 RAM.
- `1f09576e` (2026-12-25 18:03:46 +0530): Fix lyrics reset on start, readable white glass, gradual fades, and flush fullscreen strip.

### 2026-12-25 14:16 to 17:56 +0530 | Pipelines, UI Refinement, Lyrics & Perf Pass
- `d0341752` (2026-12-25 17:56:16 +0530): Tune 120fps perf, freeze animations when hidden, clean branding, unify artists, and collapse fullscreen pill.
- `014e61c9` (2026-12-25 17:41:03 +0530): Hide scrollbars except playlists/albums, add frosted glass popups, and scope shuffle strictly.
- `323e97fa` (2026-12-25 17:39:00 +0530): Tone down glows, remove parallax jitter, fix playlist picker duplicates, and add Listening Clock.
- `ecd8402a` (2026-12-25 17:29:41 +0530): Soften sconce glow edges, add parallax/bass pulse/rim tint, and animate fullscreen mesh.
- `ea9f396a` (2026-12-25 16:25:15 +0530): Add 3D backlit wall sconce circles with album-art cove glow.
- `a34586c9` (2026-12-25 16:22:43 +0530): Fix lyrics translation, noisy header gradients, artist dedupe, ignore unmatched, and buffering.
- `6c8a9719` (2026-12-25 15:29:24 +0530): Sync Android Matte palette and prism progress bar with desktop style.
- `28542b0e` (2026-12-25 15:23:00 +0530): Add playlist search, persisted sort, duplicate guard, full-strip clicks, and AutoPlay icon.
- `bea5a0bc` (2026-12-25 15:12:42 +0530): Keep video aspect ratio uncropped, add prism translucency, darken gray base, and match header icon sizes.
- `aea905d6` (2026-12-25 14:39:24 +0530): Refine translator dropdown, integer volume, glass contrast, prism bar, and hour chart.
- `f7dc5c67` (2026-12-25 14:16:44 +0530): Standardize versioned release pipelines, clean root clutter, and refresh landing page.

### 2026-12-22 22:56 to 2026-12-24 18:04 +0530 | Desktop Playback & History Alignment
- `ed4e97ab` (2026-12-24 18:04:40 +0530): Checkpoint commit noted as "ideal controls tuning left".
- `4b7e1c27` (2026-12-22 23:27:27 +0530): Refine fullscreen playback and animated listening stories.
- `78b0e6b3` (2026-12-22 23:14:52 +0530): Align linked listening history and reduce lyric rendering work.
- `ccccf3a1` (2026-12-22 22:56:21 +0530): Finalize desktop playback experience and library synchronization.

---

## Historical Handoff Archive (2026-12-15 to 2026-12-22)

> Preserved verbatim from the original `CODEX_HANDOFF.md` prior to renaming to `SONORA_IMPLEMENTATION_TRACKER.md`.

## Settings and data-preservation follow-up, 2026-12-18

- User explained the Kotlin app UI and features came from the open-source OpenTune project and wants a more intentional, simple Sonora experience. Preserve applicable licensing and attribution; do not claim the existing UI is independently authored. User wants working features preserved, complex or experimental audio options out of the way, and reliable automatic behavior where supported.
- Android settings now fold secondary rows and advanced sound controls, simplify selected quality descriptions, and put Backup and restore first on Downloads and storage. Existing values and functions are retained. USB DAC preference and float output were already default-on; exclusive/bit-perfect output was not silently enabled. Screen visually inspected on phone; not every state or route was verified.
- Backup export previously reported success if openOutputStream returned null. It now fails visibly; BackupWriteTest covers normal output, null destination and write errors. Export currently includes Kotlin settings, history and library, not all Rust-only data or downloads. Import validation and transactional recovery are not fully verified; do not claim a complete backup system.
- Added root Gradle task-graph guard for connected Android tests that may uninstall the app. :app:connectedDebugAndroidTest and connectedCheck dry runs fail without explicit `-PallowDeviceTestDataLoss=true`; the explicit-opt-in dry run passed without executing tests. This guard does not protect manual adb commands, other test systems, actual uninstall or every task type. Use a disposable device with no user data, never the user's installed app.
- Local SettingsLayoutTest, BackupWriteTest and SpeakerVolumeLimitTest with :app:assembleDebug passed. The final APK was installed using adb install -r; the phone firstInstallTime remained 2026-12-18 22:19:25 while lastUpdateTime changed. This confirms an update, not recovery of data erased earlier. The previously lost data remains unconfirmed after the failed restore attempt. No connected device test was run during this follow-up.

## Sonora recovery attempt, 2026-12-18

- User explicitly approved trying a package-only restore from the OnePlus Nord 5 backup. `adb -s <DEVICE_SERIAL> shell bmgr restore 3163151d8c08dd90 com.sonora --monitor` exited 0 and reported restoreFinished 0, but logcat showed only @pm@ metadata followed by no more packages, with no com.sonora restore. Preferences still appear freshly created. Do not claim old Sonora data was restored.
- Reinstalled and launched Sonora successfully after the test platform uninstalled it and likely erased local data. A read-only search of shared storage through depth five found no `sonora-backup*.json`. Other exports, cloud-synced account data, and backup locations were not ruled out. Do not overwrite existing backups or run connected Gradle tests on this phone without a preservation plan.

## Device test incident and settings cleanup, 2026-12-18

- IMPORTANT: `:app:connectedDebugAndroidTest` used the Android test platform with `uninstall_after_test: true` and uninstalled com.sonora from the user's phone after testing. The app was reinstalled, but it has a new first-install timestamp and freshly created preference files. Previous local app data was likely deleted. Apologize and do not run connected Gradle tests against the user's installed app again without a verified preservation plan.
- `bmgr list sets` lists a OnePlus Nord 5 restore set, but its Sonora contents and age are unknown. The user has been asked whether to try a package-only restore. Do not start a restore or overwrite current data without their approval. Rust library.db and related files were excluded from Android backup, so a backup may not contain them even if Sonora is present. Do not run backupnow or wipe backup sets.
- The phone-side SpeakerVolumeCurveTest passed (1 run, zero skipped), confirming finite, monotonic endpoint dB values from AudioManager for this model. It did not test real audio, the active routing, the volume broadcast, or acoustic distortion at max volume. The initial Gradle command failed due to an unquoted PowerShell option; the quoted retry passed.
- Settings categories fold less-used rows while retaining every option and search. SettingsLayoutTest and connected test passed, and app was reinstalled and launched. Audio preferences may have reset due to the incident, so do not claim the prior sound settings survived. UI has not been visually reviewed.

## Phone speaker volume ceiling, 2026-12-18

- User identified the clean speaker volume four button steps below maximum. ADB media volume reported 120 of 160 on OnePlus CPH2707, with ten internal units per button step. Added an app-only device-specific speaker gain trim above 75 percent using Android AudioManager.getStreamVolumeDb to compensate for the speaker volume curve. It does not change the device-wide volume or apply on other output routes or models. When Android cannot supply finite curve values the trim is skipped. The bit-perfect path is separate.
- The compensation is not an acoustically measured hardware limit: downstream system effects, device nonlinearities, output route tracking and volume broadcasts can change the result. The app does not guarantee no distortion or exact equivalence at max volume. User testing on this phone is required, including raising/lowering volume, changing routes and testing the speaker without affecting other apps. No automatic change to device-wide volume was made.
- SpeakerVolumeLimitTest failed to compile before implementation; the focused SpeakerVolumeLimitTest, SpeakerBassTest, OutputGainTest, DspAudioProcessorTest, PrecisionAudioSinkTest, LoudnessGainTest and OutputEqualizerTest plus :app:assembleDebug passed. A follow-up SpeakerVolumeLimitTest covering both 12/16 and 120/160 passed. APK installed and launched on device <DEVICE_SERIAL>. Changes remain uncommitted.

## EQ processing refinement, 2026-12-18

- User asked to strengthen any remaining EQ weaknesses without changing the sound. Removed the temporary boost list allocated by DspParams.preampGain on each processed buffer, preserving its prior largest-boost calculation. Added a combined-control regression test and clarified that overlapping boosts can exceed the largest individual boost, so the limiter is still needed. This does not make the entire audio path allocation-free or solve overlap/true-peak headroom.
- Focused SpeakerBassTest, DspAudioProcessorTest, ClarityTest, OutputGainTest, DspPipelineTest, PrecisionAudioSinkTest and LoudnessGainTest plus :app:assembleDebug passed. APK installed and launched on phone <DEVICE_SERIAL>. Changes remain uncommitted. No acoustic or true-peak measurements were performed.

## Final speaker check, 2026-12-18

- User reports the warmer speaker candidate is much better and asked to finalize without weakening it. No audible tuning was changed during this check. The user-approved sound is still uncommitted and already installed on phone <DEVICE_SERIAL>; preserve its working tree changes.
- Added `SpeakerBassTest.speakerProcessingKeepsStereoPeaksFiniteAndBounded`: exercises the actual float processor with a loud two-tone stereo signal at 44.1 and 48 kHz, checks finite samples below full scale and channel equality. The focused SpeakerBassTest, DspAudioProcessorTest, DspPipelineTest, PrecisionAudioSinkTest, LoudnessGainTest and OutputEqualizerTest passed. Earlier APK build and install passed. This synthetic test checks sample peaks only, not true peaks, acoustic distortion, all tracks, or all device routes.
- Outstanding: the protected default sound profile is not implemented; settings can still alter sound. Common Rust backend migration, true-peak assessment, device output and other previously noted parity/security tasks remain open.

## Warmer speaker candidate, 2026-12-18

- User says bass is perfect and cymbal/riser quality improved, but overall sound is still too bright. Changed only the speaker high shelf from -0.7 dB at 7 kHz to -1.2 dB at 5 kHz; kept the speaker bass, vocal bell, headroom and limiter as before. This is an uncommitted listening candidate, not measured device correction.
- Updated SpeakerBassTest failed before the change and focused SpeakerBassTest, DspAudioProcessorTest, DspPipelineTest, PrecisionAudioSinkTest, LoudnessGainTest and :app:assembleDebug passed afterward. APK installed and activity launched on device <DEVICE_SERIAL>. User listening feedback is needed; assistant did not acoustically verify.

## Speaker brightness candidate, 2026-12-18

- User says bass is perfect, but vocals and cymbals remain too bright and risers are not clear enough. The phone-speaker tuning retains the 150 Hz bass filter and headroom, changes the 3.2 kHz cut from 0.9 to 1.2 dB, and adds a 0.7 dB high-shelf cut at 7 kHz. This is a small listening candidate; it does not prove riser clarity or address physical speaker distortion. No compression or spatial effect was added.
- The updated SpeakerBassTest failed before the change and the focused SpeakerBassTest, DspAudioProcessorTest, DspPipelineTest, PrecisionAudioSinkTest and LoudnessGainTest plus :app:assembleDebug passed afterward. APK installed and launched on phone <DEVICE_SERIAL>. User listening feedback is needed; changes are uncommitted.

## Speaker bass and headroom candidate, 2026-12-18

- User asked for stronger, tighter bass and better quality at maximum volume. Speaker tuning now uses a 1.5 dB bell at 150 Hz and 2 dB speaker headroom, instead of 1 dB and 1 dB. This makes bass 0.5 dB stronger relative to other frequencies while reducing the output overall by 1 dB, including 0.5 dB at the center before any other effects. The 3.2 kHz cut and speaker sample limiter remain. This is an uncommitted listening candidate, not a measured acoustic fix or true-peak guarantee.
- SpeakerBassTest failed as expected before the change. SpeakerBassTest, DspAudioProcessorTest, DspPipelineTest, PrecisionAudioSinkTest and LoudnessGainTest plus :app:assembleDebug passed afterward. The APK installed and launched on phone <DEVICE_SERIAL>. No acoustic listening or full-scale true-peak measurement was performed by the assistant.
- Preserve existing float processing and conservative normalization. Decoder float output, true-peak limiting and device-specific resampling remain unverified. Do not claim Apple Music equivalence or promise undistorted sound at the physical maximum volume.

## Audio proposal review, 2026-12-18

- User supplied a float decode, LUFS, true-peak limiting, EQ, crossfeed and resampling proposal, asking for no large changes without evidence. No DSP behavior was changed for this review.
- Android PrecisionAudioSink converts supported PCM to float when processing, and float output is preferred by default when supported and not time-stretching. It cannot restore samples clipped by an integer decoder; actual Opus decoder format and output route need measurement on the phone. Normalization uses YouTube metadata when present and prevents positive gain, but speakerHold disables it on the built-in speaker by default. It is not verified integrated LUFS or Apple Sound Check parity.
- Both the current speaker soft limiter and Rust DynamicsProcessor operate on sample peaks without oversampling/lookahead; Rust LufsAndPeakMeter uses a short-term approximation and sample peaks. Neither establishes a true-peak guarantee or integrated loudness. Measure before changing the current sound. EBU describes oversampled true-peak measurement: https://tech.ebu.ch/docs/tech/tech3343v4_1.pdf
- Avoid assuming a universal Apple mastering EQ, mandatory -16 LUFS, guaranteed 136 kbps source, or that Android always uses linear resampling. The proposed presence/air boosts conflict with the user's reported sharpness. Crossfeed is headphone-specific and usually blends channels; it is not the same as HRTF spatial audio. Existing Windows shared audio has a Rubato FFT resampler; verify the actual route before changing resampling. Keep quality baseline and optional effects separate.

## Speaker transient adjustment, 2026-12-18

- User reported distorted beat hits and sharp overall brightness on the phone speaker. The basic speaker tuning now reduces 3.2 kHz by 0.9 dB instead of 0.6 dB, retaining the 150 Hz bass and headroom. Its speaker-only soft limiter leaves samples through 0.95 unchanged instead of shaping above 0.85, with a 0.995 sample ceiling. Existing limiter remains for other boosting effects. This is not a true-peak limiter and cannot prevent distortion in device processing or the physical speaker.
- `SpeakerBassTest.speakerLimiterKeepsNormalTransientsAndBoundsOverloads` failed to compile before implementation; focused SpeakerBassTest, AudioDspTest, DspPipelineTest, PrecisionAudioSinkTest, OutputEqualizerTest, LoudnessGainTest and :app:assembleDebug passed afterward. APK installed and activity launched on device <DEVICE_SERIAL>. Listening feedback, true-peak measurement and device output routing remain unverified. Changes are uncommitted; `1c92bed7` is the earlier bass baseline.

## Speaker vocal tuning, 2026-12-18

- User found vocals slightly sharp and asked for clearer instruments and depth without losing the baseline. Added an uncommitted speaker-only 0.6 dB cut centered at 3.2 kHz, retaining the prior 150 Hz bass filter and headroom. No new stereo widening or reverb was added. The cutoff is a listening hypothesis, not a measured acoustic correction or proof of Apple Music parity.
- `SpeakerBassTest.speakerTuningGentlyReducesVocalPresence` failed before the change and passed in the focused audio suite after it. The focused SpeakerBassTest, AudioDspTest, DspPipelineTest, PrecisionAudioSinkTest and OutputEqualizerTest plus :app:assembleDebug passed. The APK installed and launched on phone <DEVICE_SERIAL>. User listening feedback is still needed. Baseline commit `1c92bed7` allows comparison; do not overwrite unrelated changes.

## Simplified sound settings, 2026-12-18

- User requested simple Apple Music-like sound settings and protection of the sound they liked. Android groups advanced sound options behind a collapsed section; desktop hides equalizer and detailed effects behind expandable sections. This only changes presentation, not saved settings or DSP. It is not a real locked sound profile: advanced controls and some player controls remain usable and can alter sound. Design and test a genuine protected profile before claiming otherwise, without silently replacing users' existing settings.
- Speaker bass tweak committed as `1c92bed7`; earlier clean audio baseline is `529799e3`. User has not yet reported listening feedback on the bass tweak. No `kuberbassi/` files were committed.
- `npm.cmd --prefix launcher run build` passed. `.\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.settings.SettingsLayoutTest" :app:assembleDebug --console=plain` passed. The final APK installed on phone <DEVICE_SERIAL> and launched. Settings appearance, desktop interaction and actual audio were not verified by listening or visual review. The settings UI changes remain uncommitted.

## Speaker bass continuation, 2026-12-18

- User listened on the phone speaker and judged the previous sound close to Apple Music, with a little bass impact missing. The tested audio baseline was committed as `529799e3` (six audio files); other existing project changes remain uncommitted. No files from `kuberbassi/` were committed.
- Added an uncommitted speaker-only 1 dB peaking filter at 150 Hz with 1 dB extra headroom, enabled from OutputEqualizer's route flow. Bit-perfect USB bypasses it. The user has not yet heard or approved the adjustment, and actual acoustic impact or clipping cannot be inferred from the filter test. Other output routes rely on OutputEqualizer's route detection and need physical verification.
- The new SpeakerBassTest first failed to compile before implementation, then the targeted SpeakerBassTest, AudioDspTest, DspPipelineTest, PrecisionAudioSinkTest and OutputEqualizerTest plus :app:assembleDebug passed. APK installed on device <DEVICE_SERIAL> and activity launch succeeded. Ask the user for a side-by-side listening result before further tuning.

## Audio overload and UI direction, 2026-12-18

- User wants simple playback controls inspired by Apple Music, including straightforward enhancement and loudness options. Keep this direction for the later UI pass; avoid removing existing features without an equivalent.
- Fixed noise shaping after 16-bit saturation in Android `PrecisionAudioSink.kt` and `AudioDsp.kt`: quantization error is reset when the output saturates rather than accumulating and distorting subsequent samples. `PrecisionAudioSinkTest.ditherRecoversImmediatelyAfterOverload` failed before the fix, and the focused audio suite and `:app:assembleDebug` passed afterward. Tests cover positive and negative overload on Dither16; the equivalent AudioDsp path has not had a separate overload test.
- The phone reconnected: `adb -s <DEVICE_SERIAL> install -r app\build\outputs\apk\debug\app-debug.apk` succeeded, and `adb -s <DEVICE_SERIAL> shell am start -W -n com.sonora/.MainActivity` succeeded with process 13928. Playback and acoustic listening were not verified. This fix does not establish Apple Music parity or rule out downstream device effects and speaker distortion. Rust DSP labels its sample-peak limiter as true peak, but does not oversample; do not claim true-peak protection.

## Android audio continuation, 2026-12-18

- User reports distorted, overly loud playback on the phone speaker and wants clear, punchy bass. Android uses its Kotlin DspAudioProcessor and platform LoudnessEnhancer, not the desktop Rust DSP. The default Loud normalization previously allowed up to +9 dB; speakerHold could also boost quiet tracks despite speaker normalization being disabled. These are plausible contributors, not a proven complete diagnosis.
- `loudnessGainDb` now avoids positive normalization gain without peak metadata, returns unity for speakerHold and invalid metadata, and disables the enhancer at zero gain on main and crossfade tail. Loud still reduces loud tracks less than Normal. Setting summary updated. Existing playback behavior and settings should be tested by listening on the actual phone speaker, with effects both on and off. It is not confirmed that this resolves distortion or matches Apple Music.
- `LoudnessGainTest` first failed with 3 expected failures before the fix. The focused LoudnessGainTest, AudioDspTest, DspPipelineTest and PrecisionAudioSinkTest plus :app:assembleDebug passed. Phone installation failed because device <DEVICE_SERIAL> was no longer connected; listening remains unverified. Android developer documentation describes LoudnessEnhancer as compressing signals amplified beyond platform range: https://developer.android.com/reference/android/media/audiofx/LoudnessEnhancer
- Remaining: evaluate device system effects, DSP overlapping boosts and headroom, speaker acoustic limits, actual output and source quality; continue common Rust backend parity and security work. No fallback was removed.

## Backend URL parity continuation, 2026-12-18

- Rust `build_rest_url` now appends path segments to the parsed base URL, preserving a configured query and fragment. Previously it concatenated text after the query or fragment, sending requests to the wrong path. Kotlin `Subsonic.url` was characterized with `requestUrlPreservesBaseQueryAndFragment`; its Android test passed. The corresponding Rust `request_url_preserves_base_query_and_fragment` failed before the fix and passed afterwards. The focused Rust Subsonic suite passed all 5 tests.
- `cargo test --workspace --offline` passed, with two live tests ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for all three configured ABIs. No real server or phone test was performed for this change.
- Additional auth parity concern: Rust `generate_salt` derives its salt from the clock, whereas Kotlin `Subsonic.randomSalt` uses `SecureRandom`. This has not been changed or security-reviewed. Rust credential persistence, asynchronous server switching, integration and fallback removal also remain open.

## Rust skills and parity continuation, 2026-12-18

- The user requested morganlinton/BeautifulRust and actionbook/rust-skills. Installed 3 and 38 skills respectively in `kuberbassi/.agents/skills`, using project scope and copy mode. The BeautifulRust installer reported Snyk critical risk for rust-best-practices; its details page was inaccessible. Review the installed content and assessment before running any bundled scripts. The install copied a third-party evaluation fixture named Cargo.lock inside the skill directory; the project root Cargo.lock was unchanged. Do not modify any Cargo.lock.
- Rust port parity fix: Kotlin `Subsonic.album` uses `title` when `name` is null, while preserving a present empty name. Rust `map_album` now matches that behavior. Test mapping: Rust `album_title_falls_back_when_name_is_null` verifies both cases; focused Subsonic tests passed. No Kotlin fallback has been removed. The remaining differences and credential/server-switch concerns from prior notes still apply.
- `cargo clippy -p sonora-ytm --offline --all-targets -- -D warnings` failed with 122 library lint errors plus a test lint, across existing modules. `cargo fmt --all -- --check` failed on extensive existing formatting differences and did not modify files. The formatting command was inadvertently run without the required `--offline` flag; root Cargo.lock was checked unchanged. Avoid workspace-wide reformatting of unrelated work.
- `cargo test --workspace --offline` passed with two live tests ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for all three configured ABIs. The resulting APK was not rebuilt or installed for this change.

## Backend continuation, 2026-12-18

- User priority: finish and verify the common backend and Android/desktop parity before broad UI work. Preserve existing changes and fallbacks.
- Added shared Rust Subsonic getArtist, getPlaylist and getRandomSongs operations, exposed through SonoraCore, JSON FFI, Android RustCore wrappers and typed desktop Tauri commands. Existing Android Subsonic calls still use Kotlin; the new wrappers have not been wired into screens. Rust server configuration is synchronized asynchronously, so prevent stale-server reads and verify fallback behavior before routing callers. Desktop commands are not integrated into UI screens.
- A local mock HTTP server test verifies endpoint names, ids and random size, and maps artist/album, playlist entries and random song responses. It does not establish compatibility with real servers, full error parity, FFI integration or credential safety. Existing Rust credential persistence remains an open security issue.
- `cargo test -p sonora-ytm --offline subsonic::tests::fetches_artist_playlist_and_random_songs` passed (1 test). `cargo test --workspace --offline` passed, with one live test ignored. `.\gradlew.bat :core:compileDebugKotlin --console=plain` passed. `npm.cmd --prefix launcher run build` passed using the host environment after an initial sandbox access failure. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for all three configured ABIs.
- `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.subsonic.SubsonicFallbackTest" --tests "com.sonora.data.subsonic.SubsonicTest" :app:assembleDebug --console=plain` passed after the native build. No real Subsonic server or phone testing was performed for the new operations.

## Continuation update, 2026-12-18

- Tightened the discovery filter to avoid hiding legitimate titles containing
  `XXX movie song` or `full movie song`, while keeping the clear adult-signal
  check and full-film filtering. The regression was reproduced before the fix;
  focused Android and offline Rust filter tests passed after it.
- Rust Subsonic parsing now accepts numeric strings for song duration, album and
  playlist counts, artist album counts, year and server error code, matching the
  Kotlin path for those cases. Out-of-range values are rejected. The regression
  was reproduced before the fix and the focused offline Rust tests passed.
- This does not complete Subsonic routing or credential-storage parity. Do not
  claim device or end-to-end server verification based on parser tests alone.

Verification on 2026-12-18:
- `cargo test -p sonora-ytm --offline discovery_filter` and `cargo test -p sonora-ytm --offline subsonic::tests` passed. `cargo test --workspace --offline` passed; one live YouTube stream test was ignored.
- `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for arm64-v8a, armeabi-v7a and x86_64.
- `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.ContentFilterTest" --tests "com.sonora.data.subsonic.SubsonicFallbackTest" --tests "com.sonora.data.subsonic.SubsonicTest" :app:assembleDebug --console=plain` passed. A sandboxed attempt failed to download Gradle; the retry using the existing host cache passed.
- `adb -s <DEVICE_SERIAL> install -r app\build\outputs\apk\debug\app-debug.apk` succeeded. A cold launch of `com.sonora/.MainActivity` succeeded; `am start -S -W` reported 3684 ms in the recorded run. This is one run, not a benchmark or a Subsonic server test.
- A local Perfetto trace was recorded with the android-profiler skill. Main-thread trace slices included a 32.7 ms recomposition and a 20.6 ms measure. Android frame timeline data was absent, so smoothness, jank cause and 120 Hz behavior remain unverified. Trace files are temporary and may contain device data.
- `git diff --check` passed. `Cargo.lock` has no diff. Do not infer complete migration, image-content moderation, real Subsonic server parity or encrypted Rust credential storage from these checks.

## Continuation update, 2026-12-15

This section supersedes the earlier status and task results below. Work is uncommitted;
preserve all existing worktree changes, including the unrelated `.vscode/` directory.
The user supplied a larger Path B plan: port backend behavior to shared Rust first,
keep Android and desktop functional and visually intact, then pursue desktop parity
and any Android UI rewrite. The plan is a target, not evidence of full parity.
Do not remove Kotlin fallback paths until the Rust path has equivalent behavior.

Completed in the Codex continuation:
- Added a conservative discovery metadata filter in Android `DiscoveryFilter.kt`
  and Rust `discovery_filter.rs`. It targets specific adult-video or adult-site
  phrases and obvious non-music video formats. It does not inspect image pixels,
  block languages or regions, or treat the existing explicit-lyrics badge as porn.
  Android applies it to discovery search and shelves, and desktop Rust applies it
  to search results and the initial YouTube Music Home page. The two implementations
  are duplicated for now; unify through the bridge only after preserving Kotlin
  fallback behavior. False positives and false negatives remain possible.
- Removed the desktop Home rule that discarded entire regional language categories,
  including Bhojpuri and a Haryanvi-related label. Ordinary music, including remixes,
  is no longer removed simply because of its regional language or style.
- Added Android Rust bridge routes for podcast feeds, comment reads, followed artists,
  and Subsonic state, retaining Kotlin behavior as fallback or local state. Audiobook
  routes were present at handoff. Follow, cookie and Subsonic mirror requests now use
  an ordered queue. A custom comments counterpart callback still uses Kotlin.
- Added typed Tauri wrappers and model types for podcast, comments, artist follows,
  Subsonic and audiobook commands. The wrappers are not yet integrated into desktop
  screens, so this is not desktop feature parity.
- Podcast search passes Android's selected country to Rust. Rust feed responses have
  size limits. Android normalizes Rust feed dates and durations, sorting when all
  dates parse; a 1000-episode Rust result falls back to the full Kotlin feed parser.
  Rust now decodes XML entities in enclosure attributes and counts unique episodes
  toward the cap. The string-based Rust XML parser is not yet proven equivalent to
  Android's XML parser, and desktop date/order behavior remains unverified.
- The desktop stream proxy does not cache Subsonic URLs with embedded credentials;
  it resolves against the current server and returns an error when disconnected.
- Security parity remains open: Android's AccountStore seals its saved account, but
  the Rust `set_ytm_cookie` action writes the cookie to `rust_core/library.db`.
  Subsonic's Rust sync likewise persists token and salt in SQLite. Review the app's
  storage and backup protections and replace this duplication with a safe session
  design before claiming equivalent credential protection. Android backup and device
  transfer rules now exclude that database and its WAL, SHM and journal files; this
  does not encrypt the existing on-device copy or remove any prior backup. Do not
  print credentials. Excluding this database also excludes Rust-only data in it from
  Android backup, so verify migration and backup behavior when replacing the design.
- Added a Rust Subsonic cache/server-switch regression test, Rust tests using the
  existing Android comment fixtures, Rust feed entity and duplicate-limit tests,
  and Android fallback tests for RSS loading, Subsonic and followed artists.
  Fallback tests for every routed path are still incomplete.
- Changed the Android About developer card and icon picker previews, and corrected
  refresh-logo clipping bounds. The developer card was visually checked on the phone.
  Opening motion was restored to its prior durations and bounded frame advances,
  with a short wait for stable frames. Cold-start phone graphics statistics still
  showed substantial missed frames; smooth 120 Hz is not established.

Verification recorded before this update:
- On 2026-12-16, `cargo test --workspace --offline` passed after the discovery
  filter, with two ignored live tests. `:core:testDebugUnitTest` for ContentFilter,
  PodcastFeeds and SongComments plus `:app:assembleDebug` passed. The native build
  script passed for all three configured ABIs. The APK installed and launched on
  phone `<DEVICE_SERIAL>`; a Haryanvi search and the Videos tab displayed normal
  music results. This is a narrow smoke test, not proof of visual-image moderation.
- `cargo test --workspace --offline` passed after the latest RSS and comment tests,
  with zero failures and two ignored live tests.
- `cargo test -p sonora-ytm --offline` passed after the latest parser and fixture tests:
  29 passed, 0 failed, 1 ignored live test.
- `npm.cmd --prefix launcher run build` passed after the typed wrappers.
- `:core:testDebugUnitTest` for RustCore, SmartDownloads, Automix, PodcastFeeds,
  SongComments, SubsonicFallback and NewReleasesFallback and `:app:assembleDebug`
  passed after the latest feed normalization and backup-rule changes.
- `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed
  for arm64-v8a, armeabi-v7a and x86_64 after the latest Rust parser changes.
- In the previous device check, installation on `<DEVICE_SERIAL>` succeeded, and a cold
  launch completed in 7,981 ms with the app process running. Podcast search and a
  YouTube Music show page displayed; the existing queued track reached Android's
  PLAYING state and was returned to PAUSED. Audio was not verified by listening.
  RSS feed loading, backup restore, full parity, and opening-animation smoothness
  were not verified on-device. A remote-config request logged HTTP 404.

Remaining work: compare Rust behavior to Kotlin source and real fixtures for each
feature; add missing fallback and integration tests; wire and verify desktop screens;
investigate startup UI-thread stalls and animation frame pacing; measure on the phone.
Do not claim clean-room provenance, full parity, live playback, or smooth 120 Hz
based solely on passing builds or process launch. All Cargo commands must stay offline.

Workspace: `<USER_HOME>\Documents\Dev\Programs\NepTune` (Windows, PowerShell 5.1: use `;` not `&&`).
The `kuberbassi/` folder is gitignored. Never commit it, never push.

## Rules
- Cargo always with `--offline`. Do not change `Cargo.lock` or add crates.
- No em dashes (U+2014) in any file you create or edit, or in replies.
- Audio callbacks: no allocation, no locks, no I/O. All HTTP calls need explicit timeouts.
- Android `.so` files must be 16 KB aligned (the build script already does this).
- Do not change visuals or remove features. Port logic only.
- Do not run `git` history rewrites. No PRs.

## Architecture
- Shared Rust crates in `crates/` (`sonora-model`, `sonora-ytm`, `sonora-db`, `sonora-core`, `sonora-dsp`, `sonora-mix`, ...).
- Desktop: Tauri app in `launcher/` (`launcher/src-tauri` Rust, `launcher/src` TypeScript/React).
- Android: Kotlin `core/` + `app/`, bridged to Rust via `core/src/main/java/com/sonora/core/RustCore.kt` and JNI shim `core/src/main/cpp/sonora_core_jni.cpp`.
- C ABI: `crates/sonora-core/src/ffi.rs`, JSON actions dispatched through `sonora_core_dispatch_json`.

## State at handoff
Verified earlier today (all passing):
- `cargo test --workspace --offline` exit 0 after the stream proxy edit (last run, task output showed all suites ok, 2 ignored live tests).
- `npm --prefix launcher run build` exit 0 (before the latest Rust-only edits).
- Android debug APK built and installed on phone `<DEVICE_SERIAL>`, before the latest edits below.

Edited AFTER the last Android build and NOT yet compiled or tested:
1. `core/src/main/java/com/sonora/core/RustCore.kt`: added many DTOs and wrappers (podcasts, comments, follow artist, subsonic, audiobooks, `setYtmCookie`, `syncSubsonicConfig`).
2. `core/src/main/java/com/sonora/data/account/AccountStore.kt`: calls `RustCore.setYtmCookie(...)` on sign in, sign out, switch.
3. `core/src/main/java/com/sonora/data/audiobooks/Audiobooks.kt`: `urlOf`, `search`, `book` try `RustCore` first, then fall back to Kotlin.
4. `crates/sonora-core`: new `set_ytm_cookie` and `sync_subsonic_config` FFI actions and `SonoraCore::{set_ytm_cookie, sync_subsonic_config}`.
5. `launcher/src-tauri/src/audio_proxy.rs`: `StreamProxyState.subsonic_cfg` and `resolve_direct_non_ytm_stream` so `rss:`/`pod:`, `book:`, `subsonic:` ids stream directly. Wired in `lib.rs`, `state.rs`, `integrations.rs`.

## Tasks, in order
1. Compile Android: `.\gradlew.bat :core:compileDebugKotlin --console=plain`. Fix any errors in `RustCore.kt` (watch for: `Subsonic.Server` fields, `Audiobooks.Book` constructor, `SongComments.Thread/Page` constructors, `Song` fields like `isExplicit`).
2. Rebuild native libs: `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1`.
3. Run: `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.RustCoreTest" --tests "*SmartDownloadsTest" --tests "*AutomixPlanPropertiesTest" :app:assembleDebug --console=plain`.
4. Route remaining Kotlin callers to `RustCore` when `RustCore.available`, keeping the Kotlin path as fallback:
   - `PodcastFeeds.search/load` -> `RustCore.searchRssPodcasts/browsePodcastShow`
   - `SongComments.open/page` -> `RustCore.openCommentThread/fetchCommentPage`
   - `NewReleases.follow/unfollow` -> `RustCore.followArtist/unfollowArtist`
   - `Subsonic.connect` success -> `RustCore.syncSubsonicConfig(server)`; `Subsonic.disconnect` -> `syncSubsonicConfig(null)`; also call it once from `Subsonic.init` when a saved server exists.
5. Add a Kotlin unit test per routed path that checks the fallback still works when `RustCore.available == false`.
6. Desktop UI: add typed wrappers in `launcher/src/api.ts` and types in `launcher/src/types.ts` for the new Tauri commands (`browse_podcast_show`, `search_rss_podcasts`, `open_comment_thread`, `fetch_comment_page`, `follow_artist`, `unfollow_artist`, `list_followed_artists`, `check_followed_releases`, `subsonic_*`, `search_audiobooks`, `fetch_audiobook`, `audiobook_chapter_url`). Then `npm --prefix launcher run build`.
7. Final check: `cargo test --workspace --offline`, then install on phone with `adb -s <DEVICE_SERIAL> install -r app\build\outputs\apk\debug\app-debug.apk`, launch `com.sonora/.MainActivity`, confirm `pidof com.sonora`.

## Report format
Per task: command run, exact result, files changed. Do not claim a pass unless the run shows zero failures.

## Settings cleanup continuation
- User clarified that inherited DAC, bypass, effects and beta controls need product decisions, not an advanced dropdown. Android Sound and quality now offers Wi-Fi and mobile streaming quality, audio sources and loudness normalization. Removed the inherited DAC, bit-perfect, equalizer and effect rows from Settings. The DSP and saved settings were not changed; old saved effects or output modes can still affect playback and need a deliberate migration before claiming a locked Sonora sound. Equalizer and remix entry points elsewhere also remain. Review other settings categories and beta features individually; this is not complete.
- Focused verification: `.\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.settings.SettingsLayoutTest" --tests "com.sonora.ui.settings.BackupWriteTest" :core:testDebugUnitTest --tests "com.sonora.playback.SpeakerVolumeLimitTest" --tests "com.sonora.playback.dsp.SpeakerBassTest" :app:assembleDebug --console=plain` passed, BUILD SUCCESSFUL. A prior attempt failed due to a screenshot test calling the removed callback; the compatibility parameter was restored before the passing run.
- Installed debug APK with adb `install -r` on <DEVICE_SERIAL>; installation succeeded and firstInstallTime stayed 2026-12-18 22:19:25. No connected Android tests were run. The previous device-test uninstall caused data loss; never run connected Gradle device tests on this phone.
- Files changed for this continuation: app/src/main/java/com/sonora/ui/settings/SettingsLayout.kt, SettingsScreen.kt, app/src/main/java/com/sonora/ui/AppRoot.kt, app/src/test/java/com/sonora/ui/settings/SettingsLayoutTest.kt, and this handoff. Other existing changes remain in the working tree.

## Equalizer and automatic quality follow-up
- User clarified that individual features need assessment. Restored Equalizer to Android sound settings and its navigation. Wi-Fi and mobile streaming default to High for new settings; existing explicitly serialized choices are preserved. Added Auto streaming quality based on Android's connection bandwidth estimate when resolving a track, falling back to High if unknown. It does not adapt a playing stream. Auto is not offered for downloads. DSP tuning was not changed. Output and other inherited settings still need feature-by-feature review, and legacy hidden settings can still affect playback.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.settings.SettingsLayoutTest" :app:assembleDebug --console=plain` passed. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.settings.AutomaticAudioQualityTest" --console=plain` passed. Sandbox access to the existing Gradle cache required escalation.
- Installed using adb install -r on <DEVICE_SERIAL>; success and firstInstallTime remained 2026-12-18 22:19:25. No connected device tests run.

## Review of previously removed sound controls
User requested an individual decision on every removed control. Android decisions in this continuation:
- Equalizer: retained as a listener choice. Loudness normalization: retained; speaker normalization restored because its behavior differs by output. The old loudness target is offered as a conditional reset when non-default rather than exposing several targets.
- System audio effects: restored as Device sound effects, since a listener may want their device processing or need to turn it off.
- Lossless mobile restriction: restored as Lossless on mobile data when relevant. Lossless on phone speaker and lossless at other quality levels are shown when previously enabled so users can undo old choices. Source and quality choices remain available. No saved setting is changed automatically.
- Clarity and stereo widening: not added to the default choices because they add extra processing to the tuned sound; if previously enabled, the user can see and turn each off.
- Bit-perfect: not offered as a new default choice because it bypasses the tuned processing; an existing exclusive mode is shown so it can be turned off. Output precision and USB preference remain automatic for defaults; previously changed settings get conditional controls to restore defaults. These conditional controls disappear when restored.
- Quality upgrade: remains automatic by default. If previously disabled, a conditional control permits re-enabling it. This does not guarantee a better source is available.
- DSP and settings were not silently reset. Additional effects elsewhere in the app, equalizer choices, and platform or device processing can still change sound. The overall app settings and all beta features have not received a full review.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.settings.SettingsLayoutTest" :app:assembleDebug --console=plain` passed. Installed with adb install -r on <DEVICE_SERIAL>; success, firstInstallTime unchanged at 2026-12-18 22:19:25. No connected tests were used.

## Equalizer audit and device sound panel
- AutoEq profiles load model measurements and run independently of the EQ switch. Verified the current public index and an HD 650 profile format against the parser fixture, and ran AutoEq and DSP unit tests. This is optional coloration, not guaranteed neutrality, and has not been auditioned on a real pair of headphones. Changed the picker explanation to make this clear.
- Fixed disabling per-output EQ deleting saved output snapshots. Adjusted the headroom claim to avoid promising distortion is impossible.
- PhoneEqualizer now reports failure if there is no audio session and the UI shows a message if opening fails. Added a direct link to Android sound settings. The connected OnePlus advertises two audio effects activities but direct adb launches returned to Sonora without displaying a panel; vendor panel behavior with an active Sonora playback session remains unverified. Android activity start success alone cannot prove a vendor panel stayed open. Do not claim this issue fully fixed.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.autoeq.AutoEqTest" --tests "com.sonora.playback.dsp.*" --tests "com.sonora.playback.OutputEqualizerTest" :app:testDebugUnitTest --tests "com.sonora.ui.settings.SettingsLayoutTest" :app:assembleDebug --console=plain` passed. adb install -r succeeded on <DEVICE_SERIAL> with firstInstallTime unchanged. No connected device tests run.

## Dashboard greeting and typography
- The user reported excessive blur over the Home greeting and asked about uppercase headings. Home greeting started 16dp below the status bar while TopEdgeFrost extends 28dp below it. Increased the Home top spacing to 32dp in HomeScreen.kt; compileDebugKotlin passed. Visual verification is still needed. Settings GroupLabel uppercase was already present at HEAD, with no recent font change found in the working diff. No global typography was changed.
- No device installation or testing was performed for this edit. The settings and audio audit in SETTINGS_AUDIO_AUDIT.md remains preliminary and must be presented for review before implementation per the user request.

## Speaker volume cap removal
- User explicitly approved removing the OnePlus CPH2707 75 percent speaker-volume cap. Removed its PlaybackService trim and obsolete helper/test; retained the existing speaker EQ, 2 dB headroom and limiter. This restores the system's upper volume steps but does not guarantee that the physical speaker will not distort at maximum.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.playback.dsp.*" :app:assembleDebug --console=plain` passed.
- Before install, pulled only the installed APK and compared it with the new APK: both application ID com.sonora, version code 1, and signer SHA-256 8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db. adb install -r succeeded; firstInstallTime remained 2026-12-18 22:19:25. No uninstall, data clearing or connected device tests. Listening and actual speaker distortion remain unverified. Settings audit is still preliminary.

## Speaker bass follow-up
- User requested a little more depth. Increased the existing speaker-only 150 Hz bell from +1.5 dB to +1.8 dB. Retained 2 dB headroom, vocal/treble tuning and limiter. This is a small mid-bass change, not a claim of deeper physical sub-bass or an Apple Music match.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.playback.dsp.*" :app:assembleDebug --console=plain` passed. Compared installed and new APK package com.sonora and SHA-256 signer 8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db before adb install -r; update succeeded, firstInstallTime stayed 2026-12-18 22:19:25. No uninstall, data clearing or connected tests. Listening verification pending.

## Player artist text and audit inventory
- User reported uppercase artist text. Poster layout deliberately uppercased artist names and added 2.5sp letter spacing in PlayerScreen.kt; this existed at HEAD. Player now uses the original artist spelling and normal artist typography in that layout. The full settings/audio audit remains incomplete and requires decisions shown to the user before its implementation.
- Added SETTINGS_INVENTORY.md as a source index for 198 literal Entry declarations. References are heuristic leads, not validated behavior or a complete inventory of all UI controls.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.settings.SettingsLayoutTest" :app:assembleDebug --console=plain` passed. Before install compared installed and built APK package com.sonora and signer SHA-256 8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db. adb install -r succeeded, firstInstallTime stayed 2026-12-18 22:19:25. No uninstall, data clearing or connected tests. Visual check pending.

## App-wide heading capitalization
- User reported forced uppercase and unusual spacing throughout the app. Updated shared PosterCaps, GroupLabel and section subtitles, plus settings, speed dial, playlist, font preview, signal path, audio details and room-code labels to preserve ordinary text casing. Intentional acronyms, initials and actual room codes remain uppercase. No font family was changed. Visual verification across pages remains pending.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.settings.SettingsLayoutTest" :app:assembleDebug --console=plain` passed. Verified installed and new APK package com.sonora and signer SHA-256 8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db before adb install -r. Update succeeded, firstInstallTime stayed 2026-12-18 22:19:25. No uninstall, data clearing or connected tests. The settings/audio audit remains unfinished.

## Speaker bass focus
- At the user's request narrowed the existing speaker-only 150 Hz, +1.8 dB bell from Q 0.8 to 1.0. Center boost, 2 dB headroom, limiter and other tone filters remain unchanged. A DSP test verifies the same center gain with less 300 Hz boost. Subjective impact and speaker distortion still require listening.
- `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.playback.dsp.*" :app:assembleDebug --console=plain` passed. Verified com.sonora and signer SHA-256 8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db on installed and new APKs; adb install -r succeeded, firstInstallTime stayed 2026-12-18 22:19:25. No uninstall, data clearing or connected tests.

## Locked sound baseline and backend check
- User approved the current sound and requested a DSP commit. Commit 495f6391 contains only core/src/main/java/com/sonora/playback/dsp/AudioDsp.kt and core/src/test/java/com/sonora/playback/dsp/AudioDspTest.kt. Do not retune this baseline without an explicit user request. Previous DSP tests passed; this is a baseline, not proof of perfect acoustic output or all routes.
- `cargo test --workspace --offline --locked` passed; the sonora-ytm suite reported one ignored live test. Cargo.lock is unchanged. Kotlin fallbacks and desktop UI integration remain unfinished. Rust Subsonic salt is currently clock-derived, while Kotlin uses SecureRandom, and Rust mirrors credentials in SQLite; do not remove fallbacks or claim security parity. No backend behavior was changed in this continuation.
- The requested full settings/audio audit remains preliminary; SETTINGS_INVENTORY.md is an index only. The user requested decisions be presented before implementing that architecture. No device installation or connected tests occurred in this continuation.

## Rust backend continuation, 2026-12-19
- User requested full Rust backend and eventual removal of Kotlin fallbacks. This is not complete: RSS parsing and ordering, comments, Subsonic security and server switching, shared playback, desktop UI integration and other features still need parity work. Do not remove a fallback while its replacement can lose working behavior.
- Fixed Rust RSS text handling in crates/sonora-ytm/src/podcasts.rs: XML numeric entities decode and escaped entities are decoded once, while CDATA text stays literal. Regression test rss_titles_decode_xml_entities_once_and_preserve_cdata failed before the fix and passed afterward. This does not establish full XML parser equivalence; Android fallback remains.
- `cargo test -p sonora-ytm --offline --locked podcasts::tests` passed, 4 tests. `cargo test --workspace --offline --locked` passed with a live test ignored. `git diff --check -- crates/sonora-ytm/src/podcasts.rs` passed and Cargo.lock unchanged.
- `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` initially failed because the sandbox denied the Android NDK linker; retry with NDK access passed for arm64-v8a, armeabi-v7a and x86_64. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.podcasts.PodcastFeedsTest" --tests "com.sonora.core.RustCoreTest" :app:assembleDebug --console=plain` passed; Gradle reported libsonora_core.so could not be stripped and packaged it as-is. No installation or device tests. DSP commit 495f6391 remains unchanged.

## Rust RSS attribute parity, 2026-12-19
- Fixed Rust RSS enclosure parsing to recognize complete attribute names and whitespace around equals; previously `data-url` could be mistaken for `url`. Fixed start tag scanning so a greater-than character inside a quoted attribute does not prematurely close the tag. Added two regression tests that failed before the fixes. This remains a small string-based XML parser, not full XML parity, so the Kotlin fallback remains.
- `cargo test -p sonora-ytm --offline --locked podcasts::tests` passed, 6 tests. `cargo test --workspace --offline --locked` passed, with a live test ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed with NDK access for all three configured ABIs. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.podcasts.PodcastFeedsTest" --tests "com.sonora.core.RustCoreTest" :app:assembleDebug --console=plain` passed. No device installation or connected tests. Cargo.lock unchanged and DSP baseline unchanged.

## Rust Subsonic secure salt, 2026-12-19
- Replaced predictable clock-derived Rust Subsonic authentication salts with 12 bytes from the OS random source: BCryptGenRandom system preferred RNG on Windows, /dev/urandom on Unix including Android. Failure is returned as YtmError::Random and login does not proceed. Added deterministic encoding/error-injection tests and a live Windows RNG smoke test; do not interpret a uniqueness test as a proof of entropy. Existing stored credentials were not rewritten or removed. Android RNG behavior on an actual device and real server authentication are unverified.
- `cargo test -p sonora-ytm --offline --locked subsonic::tests` passed 7 tests. `cargo test --workspace --offline --locked` passed with two live tests ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for three ABIs. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.subsonic.SubsonicFallbackTest" --tests "com.sonora.data.subsonic.SubsonicTest" :app:assembleDebug --console=plain` passed. Gradle could not strip libsonora_core.so and packaged it as-is. `git diff --check` on changed Rust files passed; Cargo.lock unchanged. No installation, uninstall, data clearing or connected tests.
- Security and parity still open: Rust credential copies remain in SQLite, asynchronous server synchronization is not a verified replacement for Kotlin, and other backend migration remains incomplete. DSP commit 495f6391 unchanged.

## Account recovery protection, 2026-12-19
- AccountStore previously deleted the sealed account on any decryption error and deleted legacy readable credentials even if sealing failed. A failed update could also remove the last sealed copy. Changed this to retain the existing sealed copy and key on read failure, verify new ciphertext before replacing the old copy, restore the prior preference on failed write, and remove legacy readable data only after a verified migration succeeds. On a failed legacy migration the pre-existing plaintext credentials remain readable until a later successful retry; this is an explicit data-preservation tradeoff, not encrypted storage. A permanent key loss still requires sign-in, and reopening a failed saved account does not mean it is recoverable in every case.
- Three account recovery tests failed before the fix and passed after it. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.account.AccountStoreTest" --tests "com.sonora.data.account.SessionPairingTest" :app:assembleDebug --console=plain` passed. This uses isolated Robolectric data, no connected device tests or phone changes. Rust SQLite credential mirrors, desktop credential protection, backend parity and migration remain unresolved. DSP baseline and Cargo.lock unchanged.

## Android YouTube session isolation, 2026-12-19
- Added a process-only YouTube cookie override in SonoraCore. Android initializes the override signed out and its RustCore bridge sends the active account to `set_ytm_session_cookie`; this new path does not write the cookie to the Rust SQLite settings. Search, browse, stream resolution, snapshot, recommendations, podcast/comments and followed-release operations use the same session accessor. The explicit signed-out state does not fall back to an old database cookie. Desktop's existing persisted session behavior remains in place. Existing database copies and journals were not erased, so this is not a complete credential cleanup; Subsonic and desktop credential storage remain open. Android account sync uses an asynchronous queue, so startup and account switching must be verified on a device before claiming full parity.
- `cargo test -p sonora-core --offline --locked` passed 17 tests including session persistence/sign-out and C ABI malformed-payload checks; `cargo test --workspace --offline --locked` passed with live tests ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for all three ABIs. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.RustCoreTest" --tests "com.sonora.data.account.AccountStoreTest" --tests "com.sonora.data.account.SessionPairingTest" :app:assembleDebug --console=plain` passed. Gradle packaged libsonora_core.so unstripped. No installation, data clearing or connected tests. Cargo.lock and committed DSP baseline unchanged.

## Android Subsonic session isolation, 2026-12-19
- Added process-only Subsonic session config for the Android Rust bridge. Android begins disconnected until its existing store supplies the current server. Switching servers and disconnecting use the session state; Rust SQLite's stored desktop server is not replaced. Existing Rust database copies and journals are not erased. The Android Kotlin Subsonic store still keeps token and salt in SharedPreferences and is excluded from backup; it is not encrypted by this change. The async mirror queue means end-to-end switching and races remain unverified. Rust subsonic_connect persists through its existing path, so the new isolation only applies to Android's mirror action, not every possible Rust caller.
- The new Rust session switch test failed to compile before implementation, then passed. `cargo test -p sonora-core --offline --locked` passed 18 tests including C ABI malformed-input and session checks. `cargo test --workspace --offline --locked` passed, with live tests ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for all three configured ABIs. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.RustCoreTest" --tests "com.sonora.data.subsonic.SubsonicFallbackTest" --tests "com.sonora.data.subsonic.SubsonicTest" :app:assembleDebug --console=plain` passed. Gradle packaged libsonora_core.so unstripped. No device installation, data clearing or connected tests. Cargo.lock and DSP baseline unchanged.

## Android Subsonic credential protection, 2026-12-19
- Added a keystore-backed SubsonicCredentialStore. Existing app-private plaintext server credentials are sealed and verified before removing the legacy fields. If sealing fails the legacy copy remains and is used for the current session, with migration retried next startup. A previously sealed copy is retained when opening or saving fails. A new connection is not made active if secure storage fails. Android's Rust mirror remains session-only. Backup exclusions remain in effect; this does not remove previously written Rust SQLite copies or protect the desktop store.
- Two isolated credential-store tests initially could not compile before the store existed, then passed. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.subsonic.SubsonicCredentialStoreTest" --tests "com.sonora.data.subsonic.SubsonicFallbackTest" --tests "com.sonora.data.subsonic.SubsonicTest" --tests "com.sonora.data.account.AccountStoreTest" :app:assembleDebug --console=plain` passed. FakeSealer and Robolectric do not establish actual AndroidKeyStore migration or real Subsonic server behavior. No phone installation, uninstall, data clearing or connected tests. Cargo.lock and DSP baseline unchanged.

## Android session update ordering, 2026-12-19
- Replaced asynchronous queued Android YouTube and Subsonic session mirrors with a serialized, synchronous local Rust session dispatch. A subsequent read issued after the update returns cannot overtake a still-queued session update. Follow/unfollow mirrors remain on the ordered background queue. A concurrent request already in progress can still use its earlier session, and native dispatch failures are still logged rather than propagated to AccountStore or Subsonic; do not claim complete account-switch isolation or device-verified behavior.
- New SessionMirrorTest failed to compile before implementation and passed afterward. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.SessionMirrorTest" --tests "com.sonora.core.RustCoreTest" --tests "com.sonora.data.account.AccountStoreTest" --tests "com.sonora.data.subsonic.SubsonicFallbackTest" :app:assembleDebug --console=plain` passed. No phone installation, uninstall, data clearing or connected tests. Cargo.lock and committed DSP baseline unchanged.

## Backend safety sprint, 2026-12-19
- Android SessionMirror now treats session dispatch as successful only when Rust acknowledges it. During a failed or pending update, credential-dependent YouTube and Subsonic bridge actions return no result rather than starting with a stale session. Readiness resets on shutdown. This does not cancel requests already in progress, protect direct native callers outside RustCore, solve JNI handle lifetime races, or notify the user of a failed native update. Existing fallbacks remain.
- Added backup preflight in core data/backup/BackupValidation.kt and wired Settings import to validate the Sonora marker, supported version, and all typed settings, history and library sections before applying any. This prevents malformed later sections from causing an earlier import, but does not roll back failures during application or make backup complete. Import now rejects incomplete or unsupported backup documents, which should be considered when evaluating older exports. LibraryStore.importJson still clears its in-memory credited cache before decoding when called directly outside this validated path.
- Rust RSS parsing now avoids matching enclosure or title names that merely start with the target name; two new regression cases failed before the fixes. The parser remains string based, not full XML parity, so the Kotlin fallback remains.
- `cargo test -p sonora-ytm --offline --locked podcasts::tests` passed 8 tests; `cargo test --workspace --offline --locked` passed with live tests ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed all three configured ABIs. Combined Android session, account, Subsonic, podcast and backup tests plus `:app:assembleDebug` passed. After expanding the session gate, `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.SessionMirrorTest" --tests "com.sonora.data.backup.BackupValidationTest" :app:assembleDebug --console=plain` passed. Gradle packages libsonora_core.so unstripped. No phone installation, uninstall, data clearing or connected tests. Cargo.lock and DSP baseline unchanged.
- Rust migration, old credential cleanup, real Android keystore and real Subsonic server validation, desktop parity and full backup/restore remain open. Do not claim complete backend migration or remove fallbacks without parity evidence.

## Native handle and backup recovery, 2026-12-19
- Added NativeHandleGate to protect the shared Rust handle with a read/write lock: multiple native calls can run concurrently, while shutdown waits for in-flight calls before freeing the handle. Session readiness is reset around shutdown. Isolated concurrency tests cover parallel use and waiting for a call to finish; Android JNI lifecycle and device behavior still need validation. Shutdown can wait for a long-running native request.
- Backup restore now validates first, snapshots settings/history/library, and attempts reverse-order rollback of all three if an import throws. It reports explicitly if rollback also throws. This is best-effort in-memory recovery, not an atomic disk transaction; concurrent writes, asynchronous persistence and side effects can still prevent exact recovery. Existing export coverage limitations remain.
- The new isolated regression tests failed to compile before implementation and passed afterward. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.NativeHandleGateTest" --tests "com.sonora.core.SessionMirrorTest" --tests "com.sonora.core.RustCoreTest" --tests "com.sonora.data.backup.BackupRestoreTest" --tests "com.sonora.data.backup.BackupValidationTest" --tests "com.sonora.data.account.AccountStoreTest" --tests "com.sonora.data.subsonic.SubsonicCredentialStoreTest" --tests "com.sonora.data.subsonic.SubsonicFallbackTest" :app:testDebugUnitTest --tests "com.sonora.ui.settings.BackupWriteTest" :app:assembleDebug --console=plain` passed. No phone installation, uninstall, data clearing or connected tests. Cargo.lock and DSP baseline unchanged. Full Rust backend parity and fallback removal remain open.

## Shared backend sprint and sync requirement, 2026-12-19
- User clarified that Android behavior is the quality benchmark and Android and desktop user data should synchronize, not merely share a Rust codebase. Existing phone pairing transfers account session and optional integration credentials, not continuous Sonora data sync. See SYNC_HANDOFF.md for current evidence, data categories, conflict and safety requirements. Transport choice (cloud, local network, or both) was asked and remains pending. Do not claim synchronization is implemented or select a cloud provider before the answer.
- Added one-time transactional Android followed-artist migration into Rust SQLite through a new C ABI action and ordered Android mirror queue. It runs only when the legacy file parses; it keeps the file, preserves Rust metadata for an existing artist, merges seen release IDs, preserves new artist follow timestamps, rolls back on SQL failure, and records a migration marker in the same transaction to avoid resurrecting an unfollowed artist. Existing Rust and Android stores are still independent. A successful Android release check mirrors seen IDs via a non-inserting Rust action; Android follow, unfollow and completed-check queueing share a lock and follow timestamps are advanced to distinguish refollows. Kotlin remains authoritative and asynchronous mirror failures and real cross-device behavior remain unverified. Existing Rust-only seen IDs can later be replaced by Android's subsequent authoritative 300-entry update, so this is not bidirectional sync.
- Rust comment fallback parsing now keeps source mutation order and deduplicates IDs with the same first-position/latest-value behavior as Kotlin instead of relying on HashMap iteration order. Tests cover the actual fallback and Android fixture cases. Real service changes and mutation actions are not fully migrated.
- Android JSON backup now includes audiobook progress. Import validates that optional section before any changes, includes it in best-effort rollback, and older backups without the section preserve existing audiobook progress. Tests cover round trip, restart, malformed input and old-backup compatibility. Downloads, accounts and Rust-only data are still excluded; backup remains non-transactional at the disk and cross-store level.
- Verification: `cargo test -p sonora-db --offline --locked legacy_follow_migration_is_atomic_idempotent_and_preserves_existing_rows` passed after reproducing failures for missing implementation and lost seen-release merging. C ABI migration/update test passed. `cargo test -p sonora-ytm --offline --locked comments::tests` passed 4 tests after reproducing randomized ordering. Final `cargo test --workspace --offline --locked` passed with live tests ignored. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed all three configured ABIs. `npm.cmd --prefix launcher run build` initially hit an esbuild sandbox access error; host-tooling retry passed exit 0, with a Vite chunk-size warning. Combined Android bridge, artist, audiobook, backup, comments, account, Subsonic and speaker baseline tests plus :app:assembleDebug passed; final :app:assembleDebug after correcting backup text passed. Gradle packaged libsonora_core.so unstripped. Cargo.lock and DSP commit 495f6391 unchanged. No phone installation, data clearing, uninstall or connected tests. JNI session switching, Android keystore, real servers, true device sync and desktop UI parity remain unverified.

## Google Drive sync groundwork, 2026-12-19
- User prefers two-way Google Drive sync using their own account and no hosted database. Google Drive appDataFolder and drive.appdata are candidates, not yet validated across Android and desktop OAuth clients. Quotas, account switching, consent, recovery, and removal of app data need handling. Do not use wall-clock timestamps as the sole conflict ordering mechanism. See SYNC_HANDOFF.md for references, data boundaries and remaining design questions.
- Added experimental transport-independent Rust sync document merging in crates/sonora-core/src/sync.rs and exposed it through lib.rs. Version vectors retain concurrent edits, causal deletions are tombstones, and reused clocks with conflicting content are rejected. Resource limits reject excessive records, conflict versions, clock actors and identifier lengths. Limits do not bound serialized input or individual JSON values, and conflict retention still needs application-level resolution.
- The prototype is not integrated with real stores, credentials, Drive, device identity, persistent counters, scheduling or UI. It cannot synchronize data yet. Immutable per-device batches are a candidate transport design, not a validated implementation. Android remains the behavior benchmark and Kotlin fallbacks remain.
- Verification: `cargo test -p sonora-core --offline --locked sync::tests` passed 10 tests before an additional combined-limit test; final workspace test result is recorded below. No phone operations, data upload, DSP changes or Cargo.lock changes.
- Final `cargo test --workspace --offline --locked` passed with 11 sync tests and two live tests ignored; `git diff --check -- crates/sonora-core/src/lib.rs` passed. No Android build or connected-device test was run for this isolated, unused prototype.

## Connect and history clarification, 2026-12-19
- User clarified the existing Your devices feature should inform cross-device plans, and requested consistent YouTube Music history. Android Connect already uses public relays for controls and has optional play-history sharing; desktop QR account transfer is separate and desktop Connect protocol support was not found. Account-based history import and reports exist with important reliability limitations. Corrects the prior assertion that no history sync paths exist; see SYNC_HANDOFF.md for specifics. No functional changes or tests in this investigation. JioSaavn source is unofficial; see handoff for limitations.

## Your devices direction and desktop history, 2026-12-19
- User chose existing Your devices relay infrastructure as the sync foundation, with Android-scanned desktop QR and no Drive, Firebase or new cloud database. Earlier Google Drive preference is superseded. Android and web contain Connect and play-sharing implementations, while Tauri desktop integration and real multi-device verification remain outstanding. See SYNC_HANDOFF.md for retention limits, settings, history and JioSaavn parity gaps.
- Desktop YouTube report threshold now follows actual accumulated listening time, 30 seconds or half a short track, instead of playback position. Repeat-one resets the marker so the next play can be reported. Reporting still lacks verified delivery and exact-once guarantees; no live YouTube history or physical device test was done.
- `node --test launcher/tests/historyThreshold.test.mjs` passed 3 tests. `npm.cmd --prefix launcher run build` passed with host tooling following a sandbox esbuild access failure; Vite warned about a large chunk. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests 'com.sonora.data.history.YouTubeHistorySessionTest' --tests 'com.sonora.data.connect.PlayMailTest' --console=plain` passed. No Cargo.lock or DSP changes, no device operations. Full requested sync and source parity remain open.
- Android account-history merge now calculates additions inside the atomic state update, preventing concurrent imports or a simultaneous relay merge from using a stale snapshot to add duplicate records. `AccountHistoryMergeTest` includes eight simultaneous imports. This does not solve coarse account-history timestamps, relay deletion propagation, exact-once delivery, or all duplicate cases. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests 'com.sonora.data.history.AccountHistoryMergeTest' --tests 'com.sonora.data.history.YouTubeHistorySessionTest' --tests 'com.sonora.data.connect.PlayMailTest' :app:assembleDebug --console=plain` passed. No connected-device test or installation.

## Connect reliability and QR sign-in continuation, 2026-12-19
- Android History.mergeShared and web SharedPlays.merge now retain a longer listening duration for a previously imported play from the same device, without adding another play or letting stale replay shorten the record. Existing song/time identity remains, so this is not a complete distributed event identity solution.
- Android and web upload bookkeeping is scoped to the PlayMail group author, so a new group is not incorrectly considered already synchronized. Existing bookkeeping is left in place and the first run republishes current records to the selected group. Both implementations check pending boxes every five minutes while connected in addition to reconnect and activity triggers. Android RelayPool.publish now requires at least one WebSocket send to accept the frame locally; this is not a relay acknowledgement or durable delivery guarantee.
- Android AccountHistory checks active account, cookie and import preference again after fetching remote history. A request in flight can still race a change immediately after the check. Desktop YouTube Music sign-in UI now offers only the existing phone QR in onboarding, settings and account popover. The old native sign-in command remains registered; existing QR pairing still transfers account credentials, not Connect membership.
- Files: core/src/main/java/com/sonora/data/connect/{Connect,PlaysSync}.kt, core/src/main/java/com/sonora/data/history/{History,AccountHistory}.kt, core/src/main/java/com/sonora/data/together/Nostr.kt, core/src/test/java/com/sonora/data/connect/PlayMailTest.kt, web/app/src/connect/{playsSync.ts,playMail.test.ts}, launcher/src/{App.tsx,components/OnboardingView.tsx,components/SettingsView.tsx}.
- Verification: `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:testDebugUnitTest --tests 'com.sonora.data.connect.PlayMailTest' --tests 'com.sonora.data.history.AccountHistoryMergeTest' --tests 'com.sonora.data.history.YouTubeHistorySessionTest' :app:assembleDebug --console=plain` passed, 14 tests and debug APK. `npm.cmd --prefix launcher run build` passed with host tooling, Vite large chunk warning. `git diff --check` passed for edited files. Web tests not run because pnpm and dependencies are missing; `$env:COREPACK_ENABLE_NETWORK = '0'; corepack.cmd pnpm --version` failed with network disabled. No phone operations, Cargo.lock or DSP changes.
- Existing web/desktop Electron wraps web/app and has documented phone QR pairing; the Tauri launcher is separate. Continue actual Tauri Connect transport and secure group enrollment, durable relay acknowledgement, account-scoped data, playlist/settings merge, full Rust parity, and source verification. No end-to-end Android/desktop sync was verified.

## Shared play persistence and Android history migration, 2026-12-19
- Shared Rust database record_play now merges an exact song/timestamp identity transactionally, retains the greatest heard duration on replay, and preserves an existing duration if a delayed start record has no duration. Both Android and Tauri pass the original play timestamp into record_listen_outcome; older callers still use the latest-row compatibility path. Taste-model side effects are not deduplicated by this database operation. Desktop recents now associate the latest play's duration with its actual timestamp, and repeat-one creates a separate local play.
- Added Android's one-time history migration through RustCore, JSON ABI, SonoraCore and a transactional database marker. Existing JSON is kept. Exact matches retain greater durations, entries are validated before the transaction, and migration retries are idempotent. Existing Kotlin history still owns the Android UI; later Kotlin imports, clear, and relay updates are not comprehensively mirrored. This is not device synchronization.
- Desktop account-history sync checks that the stored session cookie still matches before applying the result. Desktop reporting now awaits the Rust service, returns HTTP failures and missing tracking responses, restricts initial authenticated tracking URLs to HTTPS YouTube hosts, and sends the heard duration without a fabricated 12-second floor. No verified exactly-once network delivery or retry queue; external history service behavior remains unverified.
- User approved limited Cargo.lock changes for Connect dependencies. Existing Rust cache has tungstenite and tokio-tungstenite but no k256 or secp256k1 packages. The explicit offline-only Cargo rule remains pending a separate one-time download exception. No dependency/lockfile changes made yet. Do not implement custom Schnorr cryptography to avoid dependency setup.
- Verification: `cargo test --workspace --offline --locked` passed after history migration, with live tests ignored. `npm.cmd --prefix launcher run build` passed after desktop timestamp changes, with chunk-size warning. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for arm64, armv7 and x86_64 after migration. `cargo clippy -p sonora-db -p sonora-core -p sonora-ytm --all-targets --offline --locked -- -D warnings` failed on widespread existing lint errors including sonora-dsp, sonora-mix and sonora-ytm. Do not alter the locked DSP tuning to fix unrelated lint issues. Final ABI and Gradle verification recorded separately.
- Final migration verification: `cargo test -p sonora-core --offline --locked ffi::tests::c_abi_roundtrips_snapshot_play_shuffle_and_handles_nulls` passed including duplicate migration replay. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:compileDebugKotlin :core:testDebugUnitTest --tests 'com.sonora.core.RustCoreTest' --tests 'com.sonora.data.history.AccountHistoryMergeTest' --tests 'com.sonora.data.connect.PlayMailTest' :app:assembleDebug --console=plain` passed after native rebuild. No phone installation or connected tests. Full parity, Connect integration, and JioSaavn source parity remain outstanding.

## Shared Connect play history integration, 2026-12-19
- User explicitly authorized a narrow Cargo.lock update and one-time online dependency download. `cargo fetch` passed and added 30 packages for k256 Schnorr and tokio-tungstenite transport. No pre-existing package versions were upgraded in the lock diff. A subsequent `cargo test -p sonora-core -p sonora-db -p sonora-launcher --offline` resolved the direct time dependency and passed. All subsequent Cargo commands used --offline; workspace checks use --locked.
- Rust `crates/sonora-core/src/connect.rs` implements existing Nostr PlayMail wire format using established k256 and ring primitives, validates signatures/event IDs, bounds messages, uses authenticated AES-GCM, exchanges over existing public relay URLs, and recognizes explicit matching relay OK acknowledgements. Android PlayMail uses Rust author/seal/open via JSON ABI when native core is available; existing Kotlin remains as unavailable-native compatibility path. Android RelayPool awaits acceptance for durable play history and preserves partial full-refresh progress, while existing playback control continues through its existing protocol.
- Desktop QR offer requests optional Connect group material through existing encrypted extras. Android displays an explicit optional history-sharing checkbox and creates/uses its group when selected. Windows protects the enrollment with DPAPI, preserves device identity on re-pair with the same group, polls serially after link and every five minutes, and cancels pending exchange on local unlink/sign-out/channel switch. Rust exchanges PlayMail with three existing relays, persists per-relay acknowledged fingerprints, applies imported device records to the shared Rust SQLite history, and avoids re-publishing imported records. Existing desktop plays before enrollment are intentionally not uploaded because local legacy history is not account-scoped. Imported history remains local after unlink. Desktop Settings shows link status, last relay contact and unlink. Public relays are still best-effort, not a durable cloud backup. Prior sent messages cannot be revoked by local unlink.
- No actual Android/desktop pairing, live relay delivery, playback handoff, or user history upload was performed. Offline tests cover the existing Android/web fixture, raw signing/verification, a simulated relay rejecting a write, duplicate replay, origin-separated database records and Windows DPAPI round-trip. Complete library/settings sync, device presence/playback control, stable account-wide history identity and account-import echo reconciliation, full Rust migration and exact-once provider reporting remain outstanding. Existing YouTube cookies in desktop SQLite are not migrated by DPAPI group enrollment.
- Tightened existing Rust JioSaavn fallback verification to require catalog quality flag, check known duration tolerance, HTTPS CDN host, partial response with complete content size and MP4 header, estimate bitrate within Android's 256-380 kbps bounds, and stop claiming a fixed sample rate. No new source endpoint or bypass mechanism added. This does not establish identical recording/master or media codec; actual provider behavior and lawful availability remain unverified. Android still has its own source selection logic.
- Verification: `cargo fetch` passed (one approved online exception); `cargo test -p sonora-core --offline --locked connect::tests` passed initially; `cargo test --workspace --offline --locked` passed after final Rust AAC and Connect changes, two live tests ignored. `npm.cmd --prefix launcher run build` passed with existing Vite large-chunk warning. Earlier Android pairing and PlayMail isolated tests passed; final Android ABI/package results recorded below. DSP baseline unchanged. No device installation or data clearing. Files include crates/sonora-core/src/{connect.rs,lib.rs,ffi.rs,runtime.rs}, crates/sonora-db/src/lib.rs, crates/sonora-ytm/src/stream.rs, Android PlayMail/PlaysSync/Nostr/RoomSession/PairingExtras/PairingDialogs and tests, desktop device_connect/phone_pairing/state/integrations/lib and frontend account status, Cargo.toml and Cargo.lock.
- Final checks: `cargo test -p sonora-core --offline --locked connect::tests` passed 3 tests including successful acknowledgement suppressing redundant writes. `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for all three Rust ABIs after final AAC checks. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:compileDebugKotlin :core:testDebugUnitTest --tests 'com.sonora.data.account.PairingExtrasTest' --tests 'com.sonora.data.account.SessionPairingTest' --tests 'com.sonora.data.connect.PlayMailTest' --tests 'com.sonora.core.RustCoreTest' --tests 'com.sonora.data.history.YouTubeHistorySessionTest' --tests 'com.sonora.data.lossless.CatalogSourceTest' :app:assembleDebug --console=plain` passed, including the new Android queued-but-unconfirmed history regression. APK packaged libsonora_core.so unstripped. No installation, phone data changes, or real relay/account test. `git diff --check` passed with line-ending notices only.

## Shared library, account history and control crypto migration, 2026-12-19
- Added an Android-owned library projection in shared SQLite for local-only playlists and likes, including order, rename, membership and deletion. The transaction preserves unrelated native playlists/likes, rolls back on playlist identity collision, and accepts bounded validated data. Android sends only complete successfully loaded/saved snapshots over a conflated channel with bounded retry. A failed library read pauses projections until explicit restore, preventing an empty recovery document from deleting the previously projected rows. The JSON document and remote playlist sync metadata remain Android-authoritative. Spotify/YouTube-linked playlists and other library metadata are not projected yet; this is local parity groundwork, not cross-device library sync.
- Rust now plans duplicate-free playlist append indices, called by Android with compatibility fallback only when the native request is unavailable. Desktop playlist insertion checks existence and skips an already-present track. Desktop likes and playlist commands route through SonoraCore; local playlist IDs use OS randomness, empty creation names become New playlist, blank renames preserve the name. Existing Kotlin playlist edit/undo/account sync still owns its local UI state.
- Shared `account_history.rs` plans Today/Yesterday/This week imported plays using Android's original conservative song and day deduplication, with client-supplied local midnight. Android uses the planner over JSON ABI when available, retaining its original parser and store. Desktop reads grouped browse data and commits the plan under the session-cookie check. Estimated timestamps are not precise and this intentionally suppresses some repeat listens; unknown or unsupported date groups are skipped. Desktop account imports keep unknown actual heard time and still have no proven live service parity.
- Hardened Android SavedFile: sync temporary bytes, atomically replace the target, propagate replacement failure and keep dirty state. If unreadable file cannot be safely moved aside, attempt to preserve it before writing. Regression test verifies failed replacement preserves existing data. No actual user files cleared or modified during tests.
- Shared Rust Connect GroupCipher matches the Android/web control encryption fixture, shares AES-GCM envelope with PlayMail, and exposes signing and signature verification for control events. Android ConnectGroup and ConnectSession now use these Rust actions when available, with compatibility path for unavailable native builds. Failed outbound encryption/signing does not kill the send loop. This does not implement desktop device presence or command execution, nor migrate Android control sequencing/state machine.
- Changed files: crates/sonora-core/src/{account_history.rs,connect.rs,lib.rs,ffi.rs,runtime.rs}, crates/sonora-db/src/lib.rs, core/src/main/java/com/sonora/core/RustCore.kt, core/src/main/java/com/sonora/data/{SavedFile.kt,library/LibraryStore.kt,history/History.kt,connect/ConnectGroup.kt,connect/ConnectSession.kt}, core/src/test/java/com/sonora/data/SavedFileTest.kt, launcher/src-tauri/src/{lib.rs,integrations.rs}, launcher/src/api.ts. No dependency changes this continuation. Cargo.lock remains the previously approved Connect dependency diff. DSP baseline unchanged.
- Verification before final group cipher changes: `cargo test --workspace --offline --locked` passed, including library transaction rollback, shared append and account history planner; `npm.cmd --prefix launcher run build` passed, Vite large-chunk warning; `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1` passed for three ABIs; isolated Android SavedFile, library snapshot, liked merge, playlist sync, account history and RustCore tests plus :app:assembleDebug passed. Final group cipher verification recorded below. No connected-device test or installation.
- Remaining: secure durable cross-device playlist/settings synchronization and conflict handling, desktop playback control and handoff state machine, Android source-of-truth conversion (account-linked playlists, shared history changes, provider settings and other library metadata), repository search/browse and stream selection parity, credential cleanup and real two-device tests. Do not claim pure Rust parity or remove working Kotlin fallbacks without end-to-end evidence.

## GitHub checkpoint and exact continuation point, 2026-12-20

The user interrupted the backend migration to request a GitHub checkpoint before the agent limit. Resume backend work at the control-session integration described below, before starting the UI redesign.

- Backend checkpoint commit: 66e7bcfa (Checkpoint shared Rust backend and Connect migration), 108 files. The upstream README-only change 161853d4 was merged without conflicts. GitHub main was successfully pushed to c5116b32a6328325808607f0f27bfddf199df817. Local HEAD and origin/main match. The local kuberbassi/ handoffs and unrelated untracked .vscode/ were excluded.
- At the interruption, the last implemented work was shared Rust Connect GroupCipher and Schnorr control-event signing/verification, including Android JNI callers and the existing Android/web fixture. Android ConnectSession still owns control sequencing, presence, commands and playback handoff. Desktop enrollment and PlayMail history transport already exist, but there is no complete desktop control state machine. The Android library projection is transactional, but its legacy JSON is still authoritative. It does not synchronize playlists between devices.
- Final verification: cargo test --workspace --offline --locked passed, including 35 core tests, with two live tests ignored. cargo test -p sonora-core --offline --locked ffi::tests::c_abi_roundtrips_snapshot_play_shuffle_and_handles_nulls passed (1 test, including shared projection, history and control crypto). powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1 passed for arm64-v8a, armeabi-v7a and x86_64. npm.cmd --prefix launcher run build passed (existing Vite chunk-size warning). git diff --check and git diff --cached --check passed.
- Final Android command: `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:compileDebugKotlin :core:testDebugUnitTest --tests 'com.sonora.data.SavedFileTest' --tests 'com.sonora.data.library.LibrarySnapshotTest' --tests 'com.sonora.data.library.LikedMergeTest' --tests 'com.sonora.data.library.PlaylistSyncTest' --tests 'com.sonora.data.history.AccountHistoryMergeTest' --tests 'com.sonora.data.connect.ConnectGroupTest' --tests 'com.sonora.data.connect.ConnectMessagesTest' --tests 'com.sonora.data.connect.ConnectSessionTest' --tests 'com.sonora.data.connect.PlayMailTest' --tests 'com.sonora.core.RustCoreTest' :app:assembleDebug --console=plain`. Compile output was observed and all ten final XML test reports show 92 tests, zero failures and zero errors. APK exists with a timestamp of 2026-12-19 20:51:50 local time, after the test run. The final Gradle process exit status was lost when the conversation was interrupted, so the complete command exit status is unverified. Earlier build and focused test command passed. No device installation, connected tests, uninstall, data clearing, actual relay pairing or history upload.
- Git commands: git add -- Cargo.lock build.gradle.kts app core crates launcher web; git commit -m "Checkpoint shared Rust backend and Connect migration"; git merge --no-edit origin/main; git push origin main. All exited 0. No new Cargo dependency changes in the last continuation. The previously authorized Connect dependency changes are included; the one-time online cargo fetch exception was already consumed. Keep subsequent Cargo commands offline and locked. Preserve the approved DSP baseline at 495f6391.

### Ordered continuation

1. Complete the shared Connect control session and desktop adapter first. Study Android ConnectSession.kt, ConnectMessages.kt, web session.ts and the existing Tauri device_connect implementation. Reuse GroupCipher and NostrEvent, QR group enrollment and existing relays. Share protocol validation, presence/state, replay and sequencing guards, queue transfer and clock handling. Acknowledge commands only when actually accepted by playback. Handle disconnect, reconnect, cancellation and account/group switches. Preserve current Android behavior while moving reusable control logic to Rust.
2. Complete durable account-scoped library and settings synchronization on the existing encrypted Your devices relay protocol. Use the shared sync.rs version-vector conflict machinery with persisted device identity, monotonic counters, encrypted bounded batches, tombstones and replay protection. Preserve concurrent edits and offline changes across reconnects. First enrollment must merge safely with existing stores, never blindly replace them. Android needs explicit application of incoming changes and mapping of local and provider-linked IDs. Keep credentials, private device state and device-specific audio output options out of shared settings. No new cloud database or Google Drive.
3. Finish Android source-of-truth migration for library and history, including provider-linked playlists, likes, followed artists, saved settings, queue, other metadata and provider account synchronization. Inventory each Kotlin caller and the desktop equivalent before removing compatibility paths. Preserve existing data, behavior and account isolation.
4. Finish MusicRepository search, browse, home, pagination, stream selection and queue parity, including remaining Innertube and platform-specific provider calls. Bring desktop up to Android's feature benchmark using the shared backend. Confirm JioSaavn AAC metadata, duration and source identity handling across both clients. Keep platform playback/output adapters where required.
5. Finish credential protection and complete backup/recovery coverage. Verify account switches, local data migration, key storage, offline writes and failure recovery. Do not clear app data. Finish stable provider-history identity and reporting, including retries and duplicates. The current account-group planner estimates timestamps and conservatively deduplicates repeated listens, so it does not establish exact-once reporting.
6. Run offline Rust tests, desktop build and runtime integration checks, Android unit tests and ABI builds. Safely update the signed phone APK only with a verified compatible package when requested. Verify actual QR enrollment, two-device relay delivery, offline edits and reconciliation, playback control and history on both clients. Preserve the locked DSP and quality baseline, and verify real playback. Record exact failures and unverified areas. Full backend parity is still incomplete; proceed with UI redesign after this backend work is completed.

## Small maintenance checkpoint, 2026-12-20

- User requested low-budget maintenance before resuming backend work. Commit 39aa2474 (Refine launcher icon spacing and make development CI on demand) was pushed successfully to origin/main. The preceding backend continuation point in this handoff still applies.
- Reduced all regular adaptive launcher foreground variants to 80% around the original center. Added a 10% inset wrapper for the themed monochrome layer, preserving the shared original monochrome vector used in the radio screen. All nine adaptive icon XMLs use the padded themed layer. No phone install or launcher visual verification.
- CI and Web preview now run on manual dispatch. Test APK was already manual. Release runs only on an intentional version tag or explicit dispatch; normal main pushes no longer publish APKs. Website push trigger removed; release and manual publishing retained. Desktop release and reusable TDLib workflow preserved. Existing tag-to-desktop chaining still needs validation before production. No release pipeline invoked for testing.
- Removed two tracked scripts/i18n/__pycache__ .pyc files and the empty cache folder, added Python cache exclusions and removed a duplicate target ignore entry. Updated README architecture, build instructions and automation policy. No broad source-folder moves or generated build-cache deletion.
- Verification: `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:processDebugResources --offline --console=plain` exited 0. `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:assembleDebug --offline --console=plain` exited 0. git diff --check and git diff --cached --check passed. Workflow diffs inspected; local YAML lint unavailable. No Cargo or DSP changes, no data clearing or connected tests. kuberbassi/ and .vscode/ excluded from the commit.
## Android responsiveness pass, 2026-12-20

- User wants the current UI responsive for daily use while the backend migration proceeds, preserving the approved DSP and existing visual design. Consulted local Compose performance, Compose state/effects, Jetpack Compose performance and ANR skills. Local Android profiler, benchmark comparison, frontend UI engineering and accessibility skills are available for the measured follow-up and future redesign.
- Moved saved Home file read/JSON deserialization away from the Application main thread. Shared MusicRepository restore publishes the captured locale and timestamp, and Home network callers (including Android Auto) await completion. Home loader now consumes a fresh restored cache without an unnecessary network reload; an explicit reload cancels the initial hydration job. Other-locale extra shelves are not published. Recognition widget refresh also runs off the startup thread.
- Cached the loading-placeholder gradient in drawWithCache and moved its coordinate transform to draw time, preserving the existing shimmer. Avoided the local mini-player position polling loop when there is no local song or a remote device is controlling playback; retained a stable position provider. Library artwork hash naming uses Kotlin hex encoding instead of 32 per-byte format calls, and cache pruning sorts only when over the existing byte limit. No change to audio DSP, animation timing targets, or Cargo.lock.
- Verification: `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :core:compileDebugKotlin :core:testDebugUnitTest --tests 'com.sonora.data.HomeLocaleTest' :app:testDebugUnitTest --tests 'com.sonora.ui.LoaderViewModelTest' --tests 'com.sonora.ui.home.HomeCacheKeyTest' :app:assembleDebug --offline --console=plain` exited 0. Final targeted `.\gradlew.bat :core:testDebugUnitTest --tests 'com.sonora.data.HomeLocaleTest' --offline --console=plain` exited 0 after adding async restore regression. Across final reports 11 tests passed, zero failures and errors. git diff --check passed. Current changes are local and uncommitted.
- Physical-device verification remains pending until ADB sees the phone. User said it is connected, but host adb devices -l returned no devices and Windows PnP detected only Bluetooth devices for the Nord 5. No install, uninstall, data clear, or connected Gradle test. Actual cold/warm startup, scrolling, player morph and 120 Hz frame pacing are not established. Continue with data-preserving signed APK update, measured pre/post frame timing and Perfetto diagnosis of Core.init main-thread file/keystore work, glass rendering and large-library scrolling. Compare the actual same device/build type and retained visuals. Keep backend continuation and DSP baseline intact.
## Connected-device responsiveness, loading and heat investigation, 2026-12-20

- Device OnePlus CPH2707 (ADB serial <DEVICE_SERIAL>). Installed APK and candidate certificate SHA-256 matched 8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db. Two adb install -r updates succeeded and firstInstallTime remained 2026-12-18 22:19:25. No uninstall, app-data clear or connected Gradle tests.
- Installed pre-sprint version: three am start -S -W cold starts 3524, 3019, 3252 ms. Initial optimization APK: 3778, 3267, 3232 ms. Same Home swipe workload (three pairs of swipes between x=630 y=2020 and y=870, 450 ms each, 650 ms between): old 426 frames/179 janky (42.02%, p50 28 ms, p95 44 ms); candidate 361/134 janky (37.12%, p50 25 ms, p95 53 ms). Different cached shelves and old vs new backend changes confound comparison. Final animation candidate cold launches 3604, 3488, 3201 ms, so first-draw startup remains poor. The rendered opening animation itself is shorter.
- Perfetto local traces under kuberbassi/shots: sonora-scroll.perfetto-trace (15 seconds, no lost events or LMK, 61 App Deadline Missed slices including combined label); main-thread getAllUncoveredSemanticsNodesToIntObjectMap 395 slices over 1 ms, 1127 ms aggregate, max 12.14 ms; AndroidOwner:measureAndLayout 664.8 ms aggregate, max 35.63 ms, Record View#draw() 730.6 ms, postAndWait 334.1 ms. These are overlapping slice totals, not additive. Device has an accessibility service enabled; do not disable accessibility to improve measurements. Glass Lite is manually selected. Active display reported 120 Hz. Cold trace sonora-cold-start.perfetto-trace (no loss/LMK) showed bindApplication 1198.8 ms, first Choreographer#doFrame 1960.04 ms, measure 1339.1 ms, total 3449 ms. Actual 120 Hz smoothness not established. Screenshots and traces remain local and may contain personal information.
- Package-specific cmd package compile -m speed -f com.sonora returned Success but Android reported compiler status verify (not speed), after-run launch times 3612, 2805, 2852 ms and six-swipe 110 frames/62 janky. No proven AOT speedup; debug builds remain a major confound.
- Idle Home 12 seconds: 0 rendered frames. Paused restored-song full player before fix: 1420 frames and 50 janky over 12 seconds, with indefinite lyrics badge and unknown-duration seek shimmer. Root cause: lyrics intentionally waited for actual stream duration but UI represented that as active indefinite loading; seek sweep also animated with zero duration while paused. Added WaitingForDuration lyrics state, static explanatory lyrics page, and only active-playing seek shimmer. Mesh no longer moves while paused. Slow ambient mesh, cover drift and Echo glow are paced at approximately 30 Hz instead of monitor rate (Lite mesh remains 80 ms pacing). Gesture and navigation transitions retain the original refresh policy. After update, same 12-second paused player test rendered 0 frames and the spinner was absent in screenshot. Actual ten-minute playing thermal measurements remain pending.
- Corrected opening mark geometry to match the 80% launcher foreground scale, only draw the rim as the cutout develops, use elapsed-time phase progress, 300 ms settle + 40 ms hold + 600 ms dive, cap first-frame wait at 150 ms, and allocate offscreen compositing only for the cutout. Opening screenshot tests passed, inspected the 300 ms frame showing one S. MainActivity now removes Android's system splash at the custom reveal handoff when opening is enabled. Physical startup video verification pending.
- Focused `:app:testDebugUnitTest --tests 'com.sonora.ui.components.OpeningRevealScreenshotTest' --tests 'com.sonora.ui.player.EchoMotionTest' --tests 'com.sonora.ui.player.SeekBarTouchTest' --tests 'com.sonora.ui.LoaderViewModelTest' :app:assembleDebug --offline --console=plain` exited 0 (11 tests). Final seek-bar disabled track follow-up `:app:testDebugUnitTest --tests 'com.sonora.ui.player.SeekBarTouchTest' :app:assembleDebug --offline --console=plain` exited 0. No DSP or Cargo.lock change. Added localPerformance Android build type using existing release R8 rules and development signing certificate; strict TDLib packaging gate remains on official release and CI. Local variant is not a production release and may omit Telegram just as local debug does. Build/testing result follows below.
### Optimized local build and final validation

- `.\gradlew.bat :app:assembleLocalPerformance --offline --console=plain` exited 0 in 5m 41s. Existing R8/Kotlin metadata compatibility warnings appeared repeatedly; no build failure. APK app-localPerformance.apk 64,750,786 bytes vs debug 111,801,169 bytes. Package com.sonora, version 0.0.1 (code 1), certificate matched existing debug install. adb install -r succeeded, firstInstallTime remained 2026-12-18 22:19:25. The phone now runs the non-debuggable localPerformance APK; run-as will not be available until a compatible debug build is installed. Production release and CI TDLib gates remain in place.
- After the package-specific command `adb -s <DEVICE_SERIAL> shell cmd package compile -m speed -f com.sonora`, Android confirmed arm64 status=speed (unlike the prior debuggable APK's status=verify). One cold start reported 674 ms TotalTime, 684 ms WaitTime. Final six-swipe Home workload: 600 rendered frames, 40 janky (6.67%), p50 15 ms, p95 25 ms. This is a single optimized-build measurement, not a controlled attribution to source edits alone. Prior debug medians were around 3.25-3.49 seconds.
- Playback smoke test on both updated debug and optimized APKs succeeded (media session PLAYING and then PAUSED). Optimized player screenshot showed a real duration, lyric line and quality metadata after playing. Test playback may appear in recent history. No listening-quality comparison performed.
- Restored-track indefinite-loading fix was demonstrated on updated debug with zero frames for 12 seconds, versus 1420 before. On optimized build, a first intended idle sample had 1214 frames/40 janky but playback/screen state was not confirmed at its beginning and the song changed; do not treat it as a comparable paused test. A separate confirmed paused player with already-loaded lyrics after playback still rendered 724 frames/170 janky in 12 seconds. This remaining loaded-player rendering cost needs a distinct focused trace. Do not claim complete idle or thermal resolution. User asked to minimize rebuilds, tool calls and repeated phone tests to preserve agent limit; group source fixes and perform one or two consolidated validations in the next sprint. Leave optimized APK installed, preserve data and accessibility, and investigate the loaded-player clock/lyrics/artwork layer, background artwork prefetch scheduling, and Compose semantics/layout costs together before another build. No ten-minute thermal benchmark and no physical opening video recorded. Opening screenshot showed one S; system splash handoff was compiled in optimized APK.
- All optimization source changes remain local and uncommitted. DSP baseline and Cargo.lock untouched. The local handoff and profiles are excluded from Git.
## Page responsiveness, sorting and mini-player controls, 2026-12-20

- User asked for the remaining initial page loading lag, reversing the mini-player glass capsule horizontal song controls, quicker lyrics lookup, and ascending/descending playlist orders by tapping the same selected sort option again. Continue grouping changes into one build and one or two device validation passes to conserve the agent limit.
- Changed mini-player capsule horizontal swipe so right goes to next and left goes to previous. Full-player cover gestures and song-row swipe-to-queue behavior remain separate. Updated the tip and both swipe-direction tests.
- Added reversible ListOrder choices across remote/local playlists, downloaded lists, liked songs and device songs. Re-select the active criterion to switch direction; ascending/descending alphabetical choices share one row, and the active row shows the direction. Reverse grouping preserves missing names/years at the end and ties retain original order. Recent sorting respects Spotify added timestamps, local list order, and device timestamps. Display sorting does not rewrite stored playlist membership/order. Playlist collection and smart-playlist menus now also toggle direction through their active criterion; pinned rows remain first.
- Loading placeholders share one lifecycle-aware shimmer clock while placeholders exist, instead of a separate animation per skeleton; the earlier cached brush rendering remains. Home history derivation waits a frame before working and limits simultaneous background calculations to two. Lyrics sponsor-gap grace reduced from 3000 to 900 ms, with the existing late-gap correction preserved; lookup and timeline processing moved to the background dispatcher. Paused lyric preview uses static SungLine rather than continuing the tracking driver. These are targeted optimizations, not proof every page loads instantly.
- Command in progress: `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:testDebugUnitTest --tests 'com.sonora.ui.browse.ListOrderGroupedTest' --tests 'com.sonora.ui.player.MiniPlayerTapTest' --tests 'com.sonora.ui.LoaderViewModelTest' :app:assembleLocalPerformance --offline --console=plain`. Both Kotlin compile variants passed and R8 is processing at the time of this note. Check final result before calling the build done. No second repeated benchmark run requested. The prior installed optimized APK remains in use until this candidate is verified and safely updated. No DSP or Cargo.lock changes.

## Product requirements for the next shared backend sprint

- User wants Sonora to fully support original soundtrack (OST) albums for anime, films, games and other officially released soundtracks, directly from the YouTube Music music catalogue where available, with proper album identities, ordered tracklists and official cover/credits. Use the existing YTM album search/browse endpoints, not a new Spotify API or a fabricated playlist of loosely matched videos. Availability of any particular album depends on the provider catalogue, account and region.
- The functional benchmark for library organization, playlist creation/management and navigation is Spotify. The music library/catalogue source is YouTube Music; the visual quality goals (glass, artwork, subtle animated glow) and already approved audio DSP are Apple Music-inspired and reserved for the UI phase after backend parity. Do not reproduce a proprietary interface exactly. Build one shared Rust implementation for Android and desktop.
- Initial source audit: Android already has the ALBUMS SearchFilter and MusicRepository.collection(browseId) via Innertube; Rust YtmClient.search_all already requests an album shelf and browse handles album IDs. ContentFilter does not blacklist OST album browse results. However Android parseSearchPage walks musicResponsiveListItemRenderer and musicCardShelfRenderer and may miss album cards served as musicTwoRowItemRenderer or newer lockup renderers. Verify against real regional/account response fixtures before changing parser rules. Trace an actual OST query from Search filtered Albums and All through the browse ID (MPRE/OLAK), album header, ordered tracks, multi-disc/continuation pages, artist release sections, saved library, queue and desktop results. Ensure soundtrack, composer and multi-artist credits, album artwork and canonical IDs survive local storage, sync and navigation. Do not confuse album playlist IDs with editable personal playlists.
- Android LibraryStore already exposes create/rename/add/remove/delete and local playlist reorder/sync metadata. Rust DB/core exposes basic playlist CRUD and track membership; desktop has commands for these, but full organization and source-of-truth parity are incomplete. Audit per-platform support for playlist metadata, custom cover, reorder and multi-select/bulk changes, favorites/pinning, folders and grouping, downloads and offline reconciliation, search/filter/sorting, account-linked playlists and shared device sync. Reuse existing entries and preserve existing playlist identity/ordering; move missing capabilities to SonoraCore with one data model, transactions, offline mutation handling and Android/desktop adapters. Do not claim existing UI-only actions work on both platforms without actual integration tests.
- Continue outstanding Connect control/session and encrypted two-device library/settings sync plan in preceding handoff sections. Preserve user data, verified DSP, existing provider integration and local-only kuberbassi/ handoff. User specifically reminded to update this handoff as work proceeds because the agent limit is low.
- Final grouped Android command above exited 0 (4m 6s). ListOrderGroupedTest 8, MiniPlayerTapTest 7, LoaderViewModelTest 4: 19 tests passed, zero failures/errors. The optimized APK was verified against the existing certificate and package com.sonora, installed with adb install -r, and ART speed compilation succeeded. Original firstInstallTime 2026-12-18 22:19:25 was retained; lastUpdateTime 2026-12-20 02:32:07. Single am start -W launch reported Status ok, LaunchState COLD, TotalTime 809 ms, WaitTime 827 ms (also reported existing task brought forward, so treat as a single smoke measurement). No additional repeated device benchmark, playlist edits or playback. The sort and swipe focused unit tests passed; physical gesture, sort UX, lyrics latency and all-page performance still need user/device verification. All current source changes remain uncommitted; local handoff updated; DSP and Cargo.lock untouched.
- GitHub checkpoint, 2026-12-20: committed all 27 verified Android optimization, localPerformance build, loading, lyrics, mini-player gesture and playlist ordering files as 52b0fc423fce058eb12f0852f4c926abaaef32f0 (Optimize Android startup and rendering and refine playlist controls). git diff --cached --check, git commit and git push origin main exited 0; local HEAD and origin/main match. The prior local-only notes now refer to this pushed checkpoint. kuberbassi/, .vscode/, Cargo.lock and the locked DSP sources were excluded. Continue the earlier backend parity and soundtrack/library organization requirements from here; final device verification limitations remain recorded above.


## Phase A shared Connect control session, 2026-12-20

- Added shared `crates/sonora-core/src/connect_session.rs` implementing exact Android `ConnectMsg` wire compatibility (`type` discriminator, `canSmart`, `KIND = 21421`), `fit_sealed` queue trimming, bounded O(1) `ConnectReplayGuard` (preserving the `to != my_id` rule so commands for other devices do not advance local `last_control`), clock offset estimation, `select_active_device`, `ConnectSessionCore` state machine, and multi-relay `run_control_relay_loop`.
- Reused `CONNECT_RELAYS` and `MAX_EVENT_BYTES` from `crates/sonora-core/src/connect.rs`. Added `connect_guard` on `SonoraCore` and FFI actions `connect_guard_reset`, `connect_guard_accept`, `connect_active_device`, and `connect_fit_msg` in `crates/sonora-core/src/ffi.rs`.
- Wired desktop `launcher/src-tauri/src/device_connect.rs` (`ConnectControlHandle`, `TauriControlSink` emitting `sonora://connect-view`, `sonora://connect-command`, `sonora://connect-transfer`, `sonora://connect-yield`) and Tauri commands `connect_get_view`, `connect_report_local_state`, `connect_ack_command`, `connect_send_command`, `connect_transfer_to`, with TS bindings in `launcher/src/api.ts` and `launcher/src/types.ts`. Unauthenticated peer `leave.next` does not overwrite DPAPI enrollment.
- Routed Android `ConnectSession.kt` and `ConnectMessages.kt` (`connectGuardReset`, `connectGuardAccept`, `connectFitMsg`) through `RustCore.kt` when native core is available, keeping Kotlin fallbacks intact for JVM tests.
- Increased `MARK_RIGHT` from `85f` to `86f` in `app/src/main/java/com/sonora/ui/components/MarkRefresh.kt` to clear the `Q85.01,30.70` right-edge control point.
- Verification: zero em dashes across Phase A files; `cargo test --workspace --offline --locked` passed (132 passed, 0 failed, 2 ignored live tests); `npm.cmd --prefix launcher run build` passed; `scripts\build-android-core.ps1` built all 3 ABIs (`arm64-v8a`, `armeabi-v7a`, `x86_64`); Gradle `:core:testDebugUnitTest` passed (`RustCoreTest` 2, `ConnectGroupTest` 4, `ConnectMessagesTest` 4, `ConnectSessionTest` 39, `PlayMailTest` 9; 58/58, 0 failures/skipped); `:app:assembleLocalPerformance` succeeded; `adb install -r` updated `<DEVICE_SERIAL>` in place (`firstInstallTime=2026-12-18 22:19:25` preserved, `lastUpdateTime=2026-12-20 14:55:58`), cold launched (`1147 ms`), `pidof com.sonora` = `10912`.
- Next: Phase B (wire `crates/sonora-core/src/sync.rs` for account-scoped library/settings sync over existing Nostr relays and move desktop cookies/Subsonic creds onto Windows DPAPI), then Phase C (OST album parsing & library org parity), Phase D (desktop UI screens calling `connect_*` & Phase 4 APIs + paused-player render trace + remote-config 404).
- Still unverified on live hardware: two-device relay command/transfer roundtrip and desktop UI playback-handler binding for `sonora://connect-command` / `sonora://connect-transfer`.


## Phase B encrypted library/settings sync and desktop DPAPI, 2026-12-20

- Turned `crates/sonora-core/src/sync.rs` into a live encrypted NIP-78 sync transport (`SyncMail` with domain-separated HKDF labels `sonora/sync/{sign,key,d,tag}`, `SYNC_MAX_CHUNK_BYTES = 32_768`, `SYNC_SETTINGS_ALLOWLIST` excluding credentials and device-specific audio output, `record_local_change`, `chunk_document`, `resolve_winning_value`, and `exchange_sync_chunks` over `CONNECT_RELAYS` with matching relay `OK` ACK tracking). Reused `connect.rs` crypto helpers as `pub(crate)`.
- Added `sync_state` persistence table (`SyncStateRow`, `load_sync_state`, `save_sync_state`, `clear_sync_state`) in `crates/sonora-db/src/lib.rs`, plus `SonoraCore::{get_sync_status, sync_library_and_settings}` and process-only `session_spotify` override (`set_spotify_session_cookie`) in `crates/sonora-core/src/runtime.rs`.
- Exposed FFI actions `sync_status`, `sync_seal_chunk`, `sync_open_chunk`, and `sync_merge_documents` in `crates/sonora-core/src/ffi.rs` and added Kotlin wrappers in `core/src/main/java/com/sonora/core/RustCore.kt`.
- Added `launcher/src-tauri/src/secrets.rs` (shared Windows DPAPI `protect_bytes`, `dpapi:` prefix sealing with round-trip verification before overwrite, startup plaintext migration for `ytm_cookie`, `spotify_sp_dc`, `lastfm_session`, `lastfm_key`, `lastfm_secret`, `listenbrainz_token`, `discord_token`, and Subsonic `token`/`salt`). Updated `device_connect.rs` (reusing `secrets::protect_bytes` and running `sync_library_and_settings` in the 5-min loop plus `get_sync_status` / `trigger_device_sync` commands), `state.rs`, `phone_pairing.rs`, `integrations.rs`, `lib.rs`, `launcher/src/api.ts`, and `launcher/src/types.ts`.
- Verification: zero em dashes across all Phase B files; `cargo test --workspace --offline --locked` passed (138 passed, 0 failed, 2 ignored live tests, including new `sync` and DPAPI tests); `npm.cmd --prefix launcher run build` passed; `scripts\build-android-core.ps1` built all 3 ABIs (`arm64-v8a`, `armeabi-v7a`, `x86_64`); Gradle `:core:testDebugUnitTest` passed (`RustCoreTest` 2, `AccountStoreTest` 8, `BackupRestoreTest` 2, `BackupValidationTest` 3, `LibrarySnapshotTest` 1, `SubsonicCredentialStoreTest` 2; 18/18, 0 failures/skipped); `:app:assembleLocalPerformance` succeeded. Device install result recorded next.
- Next: Phase C (OST album search/browse parsing with real regional YTM fixtures and shared playlist organization parity), Phase D (desktop UI screens calling `connect_*`, `sync_*`, and Phase 4 APIs + paused-player 724-frame trace + remote-config 404).
- Still unverified live: two-device relay sync exchange across Android and desktop, DPAPI migration on a pre-existing user database with legacy plaintext logins, and Android incoming sync apply loop.

## Phase C OST album parsing and Spotify-style playlist organization, 2026-12-20

- Updated `crates/sonora-ytm/src/lib.rs` with `is_editable_playlist_id`, `canonical_collection_browse_id`, `first_browse_id_in`, `first_lockup_thumbnail`, and `parse_lockup_view_model`, wired into `parse_browse_page` (grid and carousel) and `parse_search_shelf_items` (also supporting `musicTwoRowItemRenderer` inside `musicShelfRenderer`). Added tests `lockup_view_model_parses_ost_album_and_playlist_cards` and `editable_playlist_guard_rejects_olak_mpre_rd_lm_se`.
- Updated `crates/sonora-db/src/lib.rs` with `PlaylistFolder`, extended `PlaylistSummary` (`description`, `folder_id`, `pinned`, `pin_position`, `updated_at_ms`, `is_editable`, all `#[serde(default)]`), `is_editable_playlist_id`, `playlist_folders` table and `ensure_columns` migration on `playlists`, pinned-first `list_playlists` sort (`pinned DESC, pin_position ASC, position ASC`), and 13 CRUD methods (`create_playlist_folder`, `rename_playlist_folder`, `delete_playlist_folder` promoting children without deleting playlists, `list_playlist_folders`, `reorder_playlist_folders`, `move_playlist_to_folder`, `set_playlist_pinned`, `reorder_playlists`, `update_playlist_details`, `reorder_playlist_tracks`, `add_tracks_to_playlist`, `remove_tracks_from_playlist`, `duplicate_playlist`). Fixed test helper calls in `spotify_playlist_folders_pins_reorder_and_metadata_roundtrip` to use `sample_track`.
- Wired matching methods on `SonoraCore` in `crates/sonora-core/src/runtime.rs`, exposed all 13 FFI actions in `crates/sonora-core/src/ffi.rs` with roundtrip assertions inside the FFI test, registered all 13 Tauri commands in `launcher/src-tauri/src/lib.rs`, and added TS types/wrappers in `launcher/src/types.ts` and `launcher/src/api.ts`.
- Verification: zero em dashes across all Phase C files; `cargo test --workspace --offline --locked` passed (`141 passed, 0 failed, 2 ignored live tests`); `npm.cmd --prefix launcher run build` exited 0; `scripts\build-android-core.ps1` built all 3 ABIs (`arm64-v8a` 14,678,808 B, `armeabi-v7a` 10,837,608 B, `x86_64` 14,544,920 B); Gradle `:core:testDebugUnitTest` passed (`RustCoreTest` 2, `LibrarySnapshotTest` 1, `PlaylistSyncTest` 21; 24/24, 0 failures/errors/skipped); `:app:assembleLocalPerformance` succeeded (`BUILD SUCCESSFUL in 1m 34s`); `adb -s <DEVICE_SERIAL> install -r` succeeded with `firstInstallTime=2026-12-18 22:19:25` preserved, `lastUpdateTime=2026-12-20 15:24:31`, cold launch `TotalTime: 1033 ms`, `WaitTime: 1068 ms`, `pidof com.sonora` = `22195`.
- Note for follow-up: `sync_library_and_settings` in `crates/sonora-core/src/runtime.rs` still exports `id`, `name`, `position`, and `tracks` only; extend it to also sync `playlist_folders` and playlist metadata (`description`, `cover_url`, `folder_id`, `pinned`, `pin_position`).
- Next: Phase D (Desktop React UI wiring for Spotify-style playlist folders/pins/reorder/edit, `sonora://connect-*` & `sonora://sync-updated` listeners, `get_sync_status` / `trigger_device_sync`, Podcasts/Comments/Followed Artists/Subsonic/Audiobooks UI, plus Android loaded-paused-player jank trace and `RemoteConfig` HTTP 404 fix).

## Phase D Desktop UI wiring and Android idle/404 fixes, 2026-12-20

- Added modular Desktop React UI components (zero em dashes):
  - `launcher/src/components/PlaylistFoldersPanel.tsx`: Spotify-style nested playlist folders (create/rename/delete promoting children without losing playlists, expand/collapse), pinned-first grouping, unfiled/all filters, and Organize mode with pin/unpin, reorder up/down, folder assignment selector, duplicate, delete, and `is_editable === false` read-only lock badge.
  - `launcher/src/components/ConnectDevicesCard.tsx`: Your devices list with online status, active device badge, remote previous/play/pause/next commands, playback transfer, and encrypted sync status with manual `Sync now` button (`trigger_device_sync`). Wired into `launcher/src/components/SettingsView.tsx`.
  - `launcher/src/components/CommentsTab.tsx`: YouTube Music song comments viewer with pagination, creator badges, like/reply counts. Added as `"comments"` (`Chat`) tab inside `launcher/src/components/InspectorPane.tsx`.
  - `launcher/src/components/PhaseDViews.tsx`: `PodcastsView` (RSS search + show browse + episode streaming), `ReleasesView` (followed artists + release check + unfollow), `AudiobooksView` (LibriVox search + chapters streaming), `SubsonicView` (connect/disconnect/status + search/albums/playlists/random songs).
- Updated `launcher/src/App.tsx`: added sidebar tabs (`podcasts`, `audiobooks`, `releases`, `subsonic`), loaded `playlistFolders`, `connectView`, and `syncStatus` during bootstrap, wired `sonora://connect-view`, `sonora://connect-command` (with `connectAckCommand`), `sonora://connect-transfer`, `sonora://connect-yield`, and `sonora://sync-updated` listeners plus debounced `connectReportLocalState` updates, replaced `tab === "library"` grid with `PlaylistFoldersPanel`, and upgraded `tab === "playlist"` with pin/unpin, duplicate, edit details (name, description, cover URL, folder assignment), multi-select remove, and `is_editable` guards.
- Fixed Android startup HTTP 404 in `core/src/main/java/com/sonora/data/config/RemoteConfig.kt` by guarding live fetches with `LIVE_ENDPOINT_ENABLED = false` while `sonora.kuberbassi.com` serves static GitHub Pages without `/v1/app-config` (verification logic and tests remain intact).
- Fixed the continuous paused-player full-screen blur loop in `app/src/main/java/com/sonora/ui/player/AmbientLights.kt` by pacing drift to `32 ms` (matching `MeshBackdrop`/`CoverBlur`) and exiting the `withFrameNanos` loop once brightness eases down to `0.6f` while paused, instead of redrawing a 40 dp full-screen blur every frame forever.
- Verification: zero em dashes across all Phase D files; `npm.cmd --prefix launcher run build` exited 0 (`tsc --noEmit && vite build`, 5.82s); Gradle `:core:compileDebugKotlin :core:testDebugUnitTest --tests '*RemoteConfig*' :app:assembleLocalPerformance --offline --console=plain` succeeded (`BUILD SUCCESSFUL in 4m 44s`; `RemoteConfigKeysTest` 4/4, `RemoteConfigTest` 4/4, 0 failures/errors/skipped); `adb -s <DEVICE_SERIAL> install -r` succeeded on `<DEVICE_SERIAL>` with `firstInstallTime=2026-12-18 22:19:25` preserved, `lastUpdateTime=2026-12-20 15:34:47`, cold launch `TotalTime: 1180 ms`, `WaitTime: 1200 ms`, `pidof com.sonora` = `27917`.
- Still unverified live (Phase E): two-device QR pairing + PlayMail history + Connect remote control/handoff + offline sync merge, real Subsonic server check, JioSaavn AAC check, paused-player `gfxinfo` re-measurement on the phone after the `AmbientLights.kt` fix, extending `sync_library_and_settings` to also sync `playlist_folders` and playlist metadata (`description`, `cover_url`, `folder_id`, `pinned`, `pin_position`), and remaining `SETTINGS_AUDIO_AUDIT.md` product decisions.
- Note: Desktop Rust + Tauri code (`crates/` and `launcher/src-tauri/`) was untouched in Phase D; Phase C `cargo test --workspace --offline --locked` already passed `141 passed, 0 failed, 2 ignored`.

## Phase D follow-up: glass intensity, high-contrast artwork ink, and wavy seek bar, 2026-12-20

- Added `glass_intensity: f32` (default `0.65`, clamped `0.0..=1.0` on load) in `crates/sonora-config/src/lib.rs`, `launcher/src/types.ts`, and `launcher/src/components/SettingsView.tsx` (using `ElasticSlider`, disabled cleanly in Solid mode), synced dynamically to CSS `--glass-intensity` / `--glass-blur` in `launcher/src/App.tsx`.
- Added `launcher/src/utils/contrastInk.ts` deriving a readable high-contrast `--artwork-ink` (lifted on dark themes to perceptual luminance >= 0.48, deepened on light themes to <= 0.14) and subtle deep `--artwork-wash` from the song's extracted `ambientHex`. Applied to the floating `.player-dock` surface, crisp `.dock-title`, `.dock-artist .artist-link`, `.fs-artist .artist-link`, `.scrub-time`, and `.scrub-times`.
- Added `wavy` and `playing` props to `launcher/src/components/ElasticSlider.tsx` with a GPU-composited SVG mask wave drift animation (`@keyframes sonora-wave-drift` in `launcher/src/styles.css`, active only while playing and respecting `reduce_motion`). Enabled on both the desktop floating player dock and all three `FullscreenPlayer.tsx` seek bars.
- Verification: zero em dashes across all touched files; `cargo test -p sonora-config --offline --locked` passed (`2 passed, 0 failed`); `cargo check -p sonora-launcher --offline --locked` passed (`Finished dev profile`); `npm.cmd --prefix launcher run build` exited 0 (`tsc --noEmit && vite build`, 4.92s).
- Remaining scope note on full UI rewrite / Path B authority: `launcher/src` + `crates/` are Sonora-native TypeScript/Rust; Android `app/` remains a large Jetpack Compose derivative that should be refactored screen-by-screen with screenshot checks rather than blind bulk-rewritten. Android `localPerformance` APK was not rebuilt for this desktop-only styling pass.

## Desktop installer launch, Settings parity, and full roadmap gap audit, 2026-12-20

- Built and launched Windows NSIS installer: `target/release/bundle/nsis/Sonora_0.0.1_x64-setup.exe` (`7.07 MiB`, `npx tauri build --bundles nsis -- --offline --locked`, `2m 21s`, exit 0, launched via `Start-Process`). Note: `SettingsParitySections.tsx` was added right after this installer build, so rebuild once ready to ship the newly exposed settings toggles inside the installer binary.
- Added `launcher/src/components/SettingsParitySections.tsx` mounted in `launcher/src/components/SettingsView.tsx` exposing existing `AppConfig` and `ServiceEndpoints` fields for Android parity: `yt_history_two_way_sync`, `spotify_auto_sync`, `color_from_artwork`, `lyrics_blur_lines`, `visualizer_enabled`, `normalize_volume`, `normalization_level`, `dac_passthrough`, `auto_device_eq`, `playback_speed`, `crossfade_ms`, `spatial_mode` (`Off`, `Crossfeed`, `Wide`, `BinauralStage`, `DolbyStage`), `bass_boost_db`, `stereo_width`, `reverb_level`, all 8 lyrics/metadata provider toggles (`lrclib_enabled`, `simpmusic_enabled`, `better_lyrics_enabled`, `lyrics_plus_enabled`, `paxsenix_enabled`, `jiosaavn_direct_enabled`, `apple_art_enabled`, `musicbrainz_enabled`), self-hosted `lossless_addon_url` / `artist_signature_api` inputs, and keyboard shortcuts card.
- Current codebase size audit:
  - `crates/`: **56 `.rs` files / 33,851 lines across 10 crates** (up from 33 files / 17,534 lines / 8 crates; added `sonora-core`, `sonora-mix`, podcasts, comments, subsonic, releases, audiobooks, connect, sync, playlist folders).
  - `core/src/main`: **310 `.kt` files / 59,763 lines** (plus `shared/`).
  - `app/src/main`: **230 `.kt` files / 76,193 lines**.
- Exact remaining gaps from the original clean-room roadmap (not yet in shared Rust `crates/`):
  1. Embedded JS challenge solver (`rquickjs`/`boa_engine`) inside `sonora-ytm::stream` (Desktop still uses WebView2 `yt_worker.js`, Android uses `NewPipeExtractor`).
  2. Full `data/addons` + `data/lossless` hardware/token attestation and mid-track lossless handoff in Rust.
  3. `data/together` live Nostr/Schnorr listening rooms + voice frames (only Connect control & sync exist in `sonora-core`).
  4. `data/telegram` shared `crates/sonora-telegram` (`tdjson` wrapper).
  5. `data/recognize` audio fingerprinting / song recognition.
  6. Unified Rust `sponsorblock`, Spotify Canvas video loops, animated Apple motion covers, and artist handwritten signatures.
  7. Cross-platform Rust `backup`, `links`, and `metadata` helpers.
  8. `crates/sonora-android-audio` (AAudio exclusive + USB-Direct UAC driver, replacing `core/src/main/cpp`).
  9. Optional UniFFI migration (currently using working JSON C ABI in `crates/sonora-core/src/ffi.rs` + `RustCore.kt`).
  10. Screen-by-screen clean-room Android Compose UI rewrite (`app/`) and final retirement of `core/` and `shared/`.

## Desktop parity installer, Spotify pagination fix, WASAPI buffer, and sidebar redesign, 2026-12-20

- Fixed Spotify 90-99 song playlist truncation in `crates/sonora-ytm/src/social.rs`:
  - `fetch_spotify_web_api_playlist`: added 4-attempt retry loop honoring `Retry-After` on HTTP 429 and backing off on 5xx/timeouts, plus explicit `offset += raw_len` fallback when `next` is null while `offset < total`.
  - `fetch_spotify_pathfinder_playlist` & `fetch_spotify_liked_tracks`: added 3-attempt retry with backoff and replaced the brittle `offset == 100` check with `!tried_web_api && expected_total > 100` (so 99 valid items on page 0 still triggers unlimited Web API pagination); keeps whichever list has more tracks.
- Doubled `crates/sonora-wasapi/src/engine.rs` lock-free SPSC ring buffer from 2s to 4s (minimum 65,536 samples) on both primary and shared-fallback paths to absorb HTTP stream burstiness and reduce opening stutters.
- Reorganized the Desktop sidebar in `launcher/src/App.tsx` and `launcher/src/styles.css` into a compact hierarchy: Primary (`Home`, `Explore`, `Live radio`), Library (`Playlists`, `Liked songs`, `Offline & local`, `History`), collapsible `More` (`Podcasts`, `Audiobooks`, `Releases`, `Subsonic`, `Wrapped`, `Spotify sync`, auto-expanded when active), scrollable `Playlists` with much more vertical room, and pinned `Settings` footer.
- Documented DSP baseline answer truthfully: Desktop runs `sonora-dsp::DspChain` (EQ, bass boost, dynamics, loudness, stereo, reverb) via `sonora-wasapi`; the locked Android phone-speaker curve `495f6391` (`150 Hz +1.8 dB Q 1.0`, `2 dB` headroom, limiter in `AudioDsp.kt`) is phone-speaker-only and NOT applied to desktop laptop speakers/headphones/DACs.
- Verification: zero em dashes across all edited files; `cargo test -p sonora-ytm -p sonora-wasapi --offline --locked` passed (`sonora-wasapi` 5/5, `sonora-ytm` 47/47, 1 ignored live test); `npx tauri build --bundles nsis -- --offline --locked` built `target/release/bundle/nsis/Sonora_0.0.1_x64-setup.exe` (`7.08 MiB`, including `SettingsParitySections.tsx`, sidebar redesign, Spotify pagination fix, and 4s WASAPI ring buffer) and launched it via `Start-Process`.
- Note: Full 800-song live Spotify sync verification still needs testing with the user's real authenticated `sp_dc` session inside the newly installed app; also note if Spotify's Web API returns 403/401 on an expired `sp_dc`, re-connecting Spotify or re-pairing via phone QR refreshes it.

## Windows SMTC, Connect remote volume, and Desktop playlist Asc/Desc sorting, 2026-12-20

- Added native Windows 11 SMTC (`SystemMediaTransportControls`) in `launcher/src-tauri/src/smtc.rs` via `windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop` (zero new crates; added WinRT features to `windows = "0.58"` in `launcher/src-tauri/Cargo.toml`). Hooks `ButtonPressed` -> `sonora://media-action` (`toggle`, `next`, `previous`), updates `PlaybackStatus`, `Title`, `Artist`, and cover `Thumbnail` via `update_playback_metadata` (`artwork_url` added in `lib.rs`, `api.ts`, and `App.tsx`). Installed in Tauri `.setup()`.
- Fixed real bidirectional Connect remote volume control: `launcher/src/App.tsx` `sonora://connect-command` `"volume"` handler now calls `applyVolume01(pct / 100)` immediately (was only updating React state). Android `ConnectSession.kt:764` already forwards `"volume"` to `player.setVolume(c.value)`.
- Upgraded `launcher/src/components/ConnectDevicesCard.tsx` with live remote track title/artist display and debounced `ElasticSlider` remote volume control per device.
- Added reversible Asc/Desc sorting (matching Android `ListOrder`, display-only without modifying stored order) to both `launcher/src/components/PlaylistFoldersPanel.tsx` (`Order`, `Name`, `Songs`, `Updated`) and `launcher/src/App.tsx` `tab === "playlist"` (`Order`, `Title`, `Artist`, `Album`, `Time`; re-click active pill flips direction).
- Verification: zero em dashes across all edited files; `cargo check -p sonora-launcher --offline --locked` passed (`Finished dev profile in 14.08s`); `npm.cmd --prefix launcher run build` exited 0 (`tsc --noEmit && vite build`, `9.51s`).
- Not yet rebuilt into `Sonora_0.0.1_x64-setup.exe`; rebuild NSIS installer when ready to test SMTC live in Windows 11 Quick Settings.

## Repeat-one loop fix, WASAPI lyrics clock fix, tuned DSP baseline on Desktop, and NSIS installer, 2026-12-20

- Fixed repeat-one stopping/getting stuck at EOF in `launcher/src/App.tsx`: `st.ended` no longer clears `nativeAudioActiveRef.current = false` before invoking `stepQueueRef.current(1, true)`, and `stepQueue` now resets `currentSec = 0`, bumps `seekEpoch`, clears native state, and cleanly restarts playback via `playFromList(queue, queueIndex, { preserveAutoplayIds: true, preserveShuffleOrder: true })` (which bumps `playSeq`).
- Fixed frozen/stuck lyrics during native WASAPI playback in `launcher/src/components/BeautifulLyrics.tsx` (wired through `InspectorPane.tsx`, `FullscreenPlayer.tsx`, and `App.tsx` via `nativeAudioActive`): previously `requestAnimationFrame` called `engine.getPreciseTimeMs()` on the idle WebAudio element (`0 ms`) every frame. Now it smoothly interpolates forward from the latest WASAPI `fallbackMs` using `performance.now()` while playing, snapping cleanly on poll updates, seeks, and repeat-one loops.
- Applied the tuned Sonora speaker DSP curve from Android `AudioDsp.kt` (`495f6391`) to Desktop `launcher/src-tauri/src/native_audio.rs` when `!reference && !cfg.dac_passthrough`: `150 Hz +1.8 dB (Q 1.0)`, `3.2 kHz -1.2 dB (Q 0.9)`, `5 kHz -1.2 dB` high shelf, and `-2.0 dB` preamp headroom (locked Android file untouched; bypassed bit-perfectly in DAC passthrough / reference mode).
- Verified Android vs Rust Spotify Pathfinder hashes (`libraryV3`, `fetchPlaylist`, `fetchLibraryTracks`) already match identically between `SpotifyWebPlayer.kt` and `crates/sonora-ytm/src/social.rs`; full 800-song live pagination now relies on the retry/`Retry-After`/unlimited Web API paging fixes from earlier today (and a valid authenticated `sp_dc` session).
- Verification: zero em dashes across all edited files; `cargo test -p sonora-dsp --offline --locked` passed (`5 passed, 0 failed`); `npx tauri build --bundles nsis -- --offline --locked` exited 0 (`target/release/bundle/nsis/Sonora_0.0.1_x64-setup.exe`, `7.08 MiB`, `4m 29s`, launched via `Start-Process`).
- Still pending live verification (Phase E): test SMTC card in Windows 11 Quick Settings, repeat-one loop end-to-end, live WASAPI lyrics sync, tuned DSP listening check on laptop speakers/headphones, 800-song Spotify sync with fresh `sp_dc`, and two-device Connect volume/handoff.

## Artist play counts, full playlist folder sync, and cross-platform Rust backup module, 2026-12-20

- Added explicit song play-count extraction via `BrowsePage.track_play_counts: HashMap<String, String>` (`#[serde(default)]`) in `crates/sonora-ytm/src/lib.rs` (`extract_row_play_count` + `collect_play_counts`), avoiding churn across 48 `Track {` literals, SQLite, or Kotlin bridges. Updated test initializer in `crates/sonora-ytm/src/releases.rs` and added `extracts_artist_song_play_counts_from_flex_columns`. Wired `track_play_counts` through `launcher/src/types.ts`, `launcher/src/components/TrackRow.tsx` (`playCount` tabular muted badge), and `launcher/src/App.tsx` artist Top songs rows.
- Closed the playlist sync metadata gap in `crates/sonora-core/src/runtime.rs`: `sync_library_and_settings` now exports and imports `playlist_folders` (first pass before playlists) and full playlist metadata (`description`, `cover_url`, `folder_id`, `pinned`, `pin_position`).
- Added Phase 1C common-core module `crates/sonora-core/src/backup.rs` (`BackupDocument`, `BackupPlaylist`, `BackupValidationSummary`, `sanitize_backup_settings`, `serialize_backup`, `parse_and_validate_backup`, `validate_backup_document`) enforcing format marker, schema version, size/item caps, and credential/device-setting exclusion via `sync::is_syncable_setting`, plus FFI action `backup_validate` in `crates/sonora-core/src/ffi.rs` and 2 unit tests (`backup_roundtrips_and_strips_credentials`, `backup_rejects_bad_marker_future_version_and_secrets`). Confirmed SponsorBlock parsing already lives in `crates/sonora-ytm/src/lyrics.rs`.
- Verification: zero em dashes across all edited and created files; `cargo test --workspace --offline --locked` passed (`144 passed, 0 failed, 2 ignored live tests`); `npm.cmd --prefix launcher run build` exited 0 (`tsc --noEmit && vite build`, `15.14s`).
- Next in plan order:
  1. **Phase E live verification**: verify installed desktop app (Windows 11 Quick Settings SMTC card, repeat-one loop, WASAPI lyrics clock, tuned DSP listening check, 800-song Spotify sync, artist play counts on next installer rebuild), real two-device QR pairing + PlayMail + Connect volume/handoff + offline folder/metadata sync merge, real Subsonic server check, JioSaavn AAC check, and Android `gfxinfo` re-measurement after the `AmbientLights.kt` fix.
  2. **Next Phase 1 common-core items**: `crates/sonora-core` embedded JS challenge evaluation or `crates/sonora-telegram` (`tdjson`), `data/together` listening rooms, and `data/recognize` fingerprinting before beginning the screen-by-screen clean-room Android Compose UI rewrite.

## Phase 1 common-core sprint (together, addons, telegram, recognize, links), 2026-12-20

- Added 5 portable pure-Rust modules with zero new crates and zero `Cargo.lock` edits (no rebuilds requested):
  - `crates/sonora-core/src/together.rs`: `RoomTrack`, `RoomMember`, `RoomMsg` (`type` discriminator matching Android `Messages.kt`), `is_valid_room_code`, `estimate_clock_offset_ms`, and `RoomSessionState` (`apply_msg`, replay/host checks, `prune_stale_members`, `projected_pos_ms`).
  - `crates/sonora-core/src/addons.rs`: `AddonManifest`, `AddonTrack`, `FlacStreamInfo`, `validate_addon_url` (HTTPS always, plain HTTP loopback-only via `reqwest::Url`), `redirect_allowed` SSRF guard, `normalize_addon_base`, `parse_manifest`, and real 42-byte native FLAC `STREAMINFO` header parser (`parse_flac_streaminfo`).
  - `crates/sonora-core/src/telegram.rs`: `TelegramAuthState`, `TelegramAudioEntry`, `valid_telegram_api_id`, `valid_telegram_api_hash`, `tg:` track ID roundtrip helpers, and traversal-safe SHA-256 cache filenames using `ring::digest::SHA256`.
  - `crates/sonora-core/src/recognize.rs`: `compute_rms`, `AcousticLandmark`, `AudioFingerprint`, and `extract_fingerprint` (rejects silence and clips < 1s at 16 kHz mono).
  - `crates/sonora-ytm/src/links.rs`: `ParsedMusicLink`, `external_link_in_text`, `parse_music_link` (YouTube, Spotify, Deezer, Apple Music/external allowlist), `parse_unitune_found`, and `parse_unitune_platforms` (HTTPS and no-credentials guard).
- Exported from `crates/sonora-core/src/lib.rs` and `crates/sonora-ytm/src/lib.rs`; exposed FFI actions `parse_music_link`, `addon_validate_manifest`, `tg_parse_id`, and `together_valid_code` in `crates/sonora-core/src/ffi.rs` with roundtrip assertions.
- Verification: zero em dashes across all created and edited files; `cargo test --workspace --offline --locked` passed (`152 passed, 0 failed, 2 ignored live tests`). No desktop or Android binary rebuilds were run per user instruction.
- Remaining before retiring Kotlin `core/` and `shared/`: live relay transport for `together` (plus voice AAC transport), native `tdjson` binary bindings for `telegram`, embedded Rust JS challenge evaluator (`rquickjs`/`boa_engine`) inside `sonora-ytm::stream`, `crates/sonora-android-audio` (AAudio exclusive + USB-Direct UAC), Phase E live two-device verification, and screen-by-screen clean-room Android Compose UI rewrite.

## Native/runtime Rust contracts sprint and Matte Metallic Editorial UI plan, 2026-12-20

- Completed portable native/runtime logic in Rust (zero new crates, zero `Cargo.lock` edits, zero em dashes, no rebuilds requested):
  - `crates/sonora-core/src/together.rs`: added exact `VoiceFrames.kt`-compatible `pack_voice_frames` / `unpack_voice_frames` (2-byte BE length prefixes), `TOGETHER_EVENT_KIND = 21422`, `RoomRelayKey` (domain-separated HKDF `sonora/together/{sign,key,tag}`, `aead::LessSafeKey`, `NostrEvent::sign` / `verify`), and async WebSocket `exchange_room_messages` over Nostr relays.
  - `crates/sonora-core/src/telegram.rs`: added platform-agnostic `TdJsonClient` trait and exact TDLib JSON request builders (`td_set_parameters`, `td_set_phone`, `td_check_code`, `td_check_password`, `td_get_chat_history`, `td_download_file`). Actual `tdjson.dll` / `libtdjson.so` dynamic binary linkage remains external to Cargo offline builds.
  - `crates/sonora-core/src/android_audio.rs`: added `AndroidOutputMode` (`AAudioShared`, `AAudioExclusive`, `UsbDirectUac`), `AndroidAudioCaps`, `AndroidOutputPlan`, `negotiate_android_output`, and FFI action `android_negotiate_output`. Actual Android NDK `libaaudio` / USB UAC hardware linkage stays scheduled with physical DAC testing.
  - `crates/sonora-ytm/src/cipher.rs`: added pure-Rust zero-JS YouTube signature cipher executor (`CipherOp::{Reverse, Slice, Swap}`, `apply_cipher_ops`, `decipher_stream_url`) ready for player-JS op extraction and caching.
- Verification: zero em dashes across all edited/created files; `cargo test -p sonora-core -p sonora-ytm --offline --locked` passed (`sonora-core` 58/58, `sonora-ytm` 52/52, 1 ignored live test).
- New design direction approved by user (**Matte Metallic Editorial**, replacing generic rainbow glass/Apple Music clones while keeping the best Apple Music spacing/ergonomics):
  - **Surfaces**: matte brushed aluminum, stone-grey (`#8a8d94` / `#2c2e33` dark counterpart), chalk-white (`#f2f2f0`), and graphite (`#151619`). Subtle thin specular refraction arcs in backgrounds instead of loud blurred purple blobs.
  - **Typography**: oversized grotesk editorial display headings (inspired by poster hierarchy), crisp high-contrast chalk-on-graphite and graphite-on-chalk buttons, staggered genre/metadata callouts on artist/album heroes, tabular numerals for durations and play counts.
  - **Signature moment**: one restrained thin iridescent prism progress hairline sitting inside a matte frosted-aluminum player card with bold monochrome transport icons.
  - **UI evolution strategy (honest note)**: user prefers iteratively evolving and restyling the existing Android/Desktop UI screens rather than a blind line-by-line rewrite; this achieves unmistakable original Sonora visual identity quickly. Note for compliance: tweaking existing GPLv3-derived Android Compose files keeps those files under GPLv3 attribution until individually replaced from scratch.
- Remaining live/hardware milestones (Phase E+): link `tdjson` native binaries when distributing Telegram support, build NDK `aaudio` / USB-Direct backend for Android, wire player-JS cipher op extractor into `sonora-ytm::cipher`, apply the Matte Metallic Editorial tokens/theme option to Desktop & Android iteratively, and execute Phase E live two-device verification (Windows 11 SMTC, repeat-one loop, WASAPI lyrics clock, tuned DSP listening check, 800-song Spotify sync, Connect remote volume/handoff, offline folder sync, Android `gfxinfo` re-check).


## Player-JS cipher op extractor and Desktop Matte Metallic Editorial theme, 2026-12-20

- `crates/sonora-ytm/src/cipher.rs`: added pure-Rust `extract_cipher_ops(player_js: &str) -> Option<Vec<CipherOp>>`, `first_helper_object_name`, `CipherOpsCache`, and unit test `extracts_and_caches_ops_from_minified_player_js` to parse and cache YouTube signature cipher operations without embedding a JS engine.
- Added `GlassStyle::Matte` across the stack: `crates/sonora-config/src/lib.rs`, `launcher/src-tauri/src/lib.rs` (`GlassStyle::Solid | GlassStyle::Matte => None`), `launcher/src/types.ts`, `launcher/src/components/SettingsView.tsx` (`Matte` pill + disables Glass intensity slider in `Matte` mode), `launcher/src/App.tsx` (disables blur and hides `Aurora` in `Matte` mode), and `launcher/src/styles.css` (`:root[data-glass="matte"]` brushed graphite/stone-grey metallic surfaces, chalk-white `#f4f4f1` / graphite `#141518` contrast, oversized `.hero-title`, thin specular circular arc `.desktop-shell::before`, matte frosted-aluminum `.player-dock`, bold monochrome `.play-btn-md`, and one restrained iridescent prism progress hairline).
- Verification: zero em dashes across all edited files; `npm.cmd --prefix launcher run build` exited 0 (`tsc --noEmit && vite build`, `10.15s`); `cargo test -p sonora-ytm -p sonora-config --offline --locked` passed (`sonora-config` 2/2, `sonora-ytm` 53/53, 1 ignored live test); `cargo check -p sonora-launcher --offline --locked` finished cleanly (`42.97s`).
- Honest copyright note: copying a file's content into a new file and deleting the old one does not transfer or create independent copyright. Retain GPLv3 attribution on any derivative Android Compose files until genuinely rewritten from scratch.
- Next steps:
  1. Wire `CipherOpsCache` / `extract_cipher_ops` into live `YtmClient` player-JS fetch path in `crates/sonora-ytm/src/stream.rs`.
  2. Apply Matte Metallic Editorial tokens iteratively to Android Compose (`app/src/main/java/com/sonora/ui/theme/Theme.kt`) and additional Desktop screens (artist editorial hero with staggered genre callouts, chalk/graphite pills).
  3. Rebuild Windows NSIS installer when ready to test `Matte` mode + `track_play_counts` live.
  4. Execute Phase E live two-device verification and external native binary integration (`tdjson`, NDK `libaaudio`/USB-Direct UAC) before retiring Kotlin `core/` and `shared/`.

## Live cipher ops wiring, Matte artist hero + Android theme, and NSIS rebuild, 2026-12-20

- Wired `CipherOpsCache` and `extract_cipher_ops` into `YtmClient`:
  - `crates/sonora-ytm/src/cipher.rs`: added `CipherOpsCache::get(&self, player_key: &str)`.
  - `crates/sonora-ytm/src/lib.rs`: added `cipher_player_key` and `cipher_cache` fields to `YtmClient`.
  - `crates/sonora-ytm/src/stream.rs`: added `PLAYER_JS_TTL` (6h), `extract_player_js_url`, `fetch_player_js_url` (`iframe_api` then `music.youtube.com/`), `get_or_fetch_cipher_ops`, `streaming_data_has_cipher`, `resolve_format_url`, `pick_audio_candidates_with_cipher`, `pick_mux_fallback_with_cipher`, and `pick_video_candidates_with_cipher`. Device clients only fetch player JS when direct URLs are empty and `signatureCipher`/`cipher` fields are present. Added test `extracts_player_js_url_and_deciphers_audio_candidates`.
- Extended Matte Metallic Editorial styling across Desktop artist hero and Android Compose:
  - `launcher/src/App.tsx`: added staggered `.artist-editorial-callouts` inside `.artist-mobile-hero` when `config?.glass_style === "Matte"` using real artist subscriber count, top track count, and section titles.
  - `launcher/src/styles.css`: added `:root[data-glass="matte"]` artist hero layout (left-aligned oversized grotesk `.artist-center-name` with subtle `*` punctuation, monochrome right-edge banner wash, thin circular specular arc `::before`, staggered chalk metadata callouts, matte monochrome bubbles and `.latest-release-card`).
  - `core/src/main/java/com/sonora/data/settings/AppSettings.kt`: added `GlassStyle.MATTE` (`Matte Metallic`).
  - `app/src/main/java/com/sonora/ui/theme/Theme.kt`: added `matteMetallicLook()`, `MattePrismColors`, and `matteMetallicScheme(base, dark, pureBlack)` applied in `SonoraTheme` and `PlayerTheme`; disabled `schemeFades()` in `MATTE` mode.
  - `app/src/main/java/com/sonora/ui/components/Glass.kt` & `app/src/main/java/com/sonora/ui/BottomChrome.kt`: rendered crisp zero-blur brushed metallic surface and high-contrast monochrome `DockInk` when `GlassStyle.MATTE` is selected.
- Verification:
  - Zero em dashes added across all edited files (`git diff` checked).
  - `cargo test -p sonora-ytm --offline --locked`: exit 0 (`54 passed, 0 failed, 1 ignored`).
  - `npm.cmd --prefix launcher run build`: exit 0 (`tsc --noEmit && vite build`, `14.83s`).
  - `:core:compileDebugKotlin :app:compileDebugKotlin --offline --console=plain`: `BUILD SUCCESSFUL in 4m 30s`.
  - `Set-Location launcher; npx.cmd tauri build --bundles nsis -- --offline --locked`: exit 0 (`target/release/bundle/nsis/Sonora_0.0.1_x64-setup.exe`, `7.09 MiB`, `7m 03s`).
- Next: User tests the rebuilt Windows installer (`Matte` mode, artist editorial hero, artist play counts, cipher fallback), finalizes design direction before deciding on any full UI rewrite, and schedules Android `localPerformance` install / Phase E live checks when ready.

## Final portable backend wrap-up -> ready for Desktop UI/UX sprint, 2026-12-20

- Closed the last portable Rust backend gaps (zero new crates, zero `Cargo.lock` edits, zero added em dashes):
  - `crates/sonora-core/src/runtime.rs`: added `SyncValue::Deleted` tombstones on export (guarded by `!was_empty`) and delete handling on import for `playlist_folders`, `playlists`, and `followed` in `sync_library_and_settings` (matching `likes`, keeping conservative `Present`-wins resolution on concurrent edit/delete).
  - `crates/sonora-ytm/src/cipher.rs`: added `find_helper_object_start` to support `var`, `let`, `const`, `;OBJ={`, and `,OBJ={` helper object declarations in minified YouTube `base.js`, with unit test coverage for `const`.
  - `crates/sonora-core/src/ffi.rs`: exposed `tg_cache_filename`, `together_pack_voice`, `together_unpack_voice`, `addon_parse_flac_info`, and `recognize_fingerprint`, with roundtrip assertions in `c_abi_roundtrips_snapshot_play_shuffle_and_handles_nulls`.
- Verification: `cargo test --workspace --offline --locked` exited 0 (**160 passed, 0 failed, 2 ignored** live tests).
- Portable backend status: wrapped up. Ready to focus on **Desktop UI/UX**.
- External-only / hardware items deferred until after UI/UX (or when native SDKs/accounts are ready): linking `tdjson.dll` / `libtdjson.so`, Android NDK `libaaudio` / USB-Direct UAC driver, Kotlin -> Rust `SonoraCore` source-of-truth switchover on Android, and Phase E live two-device / Spotify `sp_dc` / Subsonic / SMTC verification.

## Sonora: Matt Brushed Metal Desktop Redesign (unslop), 2026-12-20

- Finalized the single **Matt Brushed Metal** desktop visual identity, removing all glass/light/dark/AMOLED switchers and rainbow/Aurora AI-slop layers:
  - Core palette in `launcher/src/styles.css`: Graphite `#17191B`, Gunmetal `#292C2F`, Brushed steel `#777B7E`, Muted titanium `#A5A8A8`, Silver `#C4C6C6`, Soft aluminium `#E5E5E2`, Off-white `#F4F4F1`.
  - Three material treatments: **Matte** (canvas, `240px` sidebar rail `#1A1C1F`, quiet cards), **Brushed** (signature playback dock, active `34px` nav rows, active controls), **Satin** (`1px` edges, subtle monochrome circular arcs `.metal-shell-arcs`, `.artist-mobile-hero::before`, `.metal-stage-arc`).
  - One signature moment: brushed-metal `.player-dock` carrying one restrained iridescent prism progress hairline (`#e79bc9 -> #9b9ef4 -> #7edbf0 -> #f4f4f1`) and bold monochrome off-white/graphite transport controls. True-color album artwork preserved everywhere except subtle grayscale fade on artist hero banners.
  - `launcher/src-tauri/src/lib.rs`: `apply_window_material` always clears OS Acrylic/Mica backdrop (`win.set_effects(None)`), removed unused `GlassStyle`/`ThemeMode`/window-effect imports.
  - `launcher/src/App.tsx`: locked shell to `data-theme="matt-brushed-metal"` / `data-glass="matte"`, removed `Aurora`, `ambient-wash`, and per-song canvas accent extraction (`extractArtworkAccent` / `extractArtworkPalette`), replaced greeting fluff with clean editorial `Home` heading + subtle profile name subline, kept staggered editorial callouts always active on artist hero.
  - `launcher/src/components/SettingsView.tsx` & `SettingsParitySections.tsx`: removed `Theme`, `AMOLED Black`, `Ambient artwork tint`, `Surface material`, `Glass intensity`, and `Dynamic color from artwork`; added read-only `Matt Brushed Metal` 7-swatch hardware palette strip; cleaned unused imports (`ElasticSlider`, `GlassStyle`, `ThemeMode`).
  - `launcher/src/components/FullscreenPlayer.tsx`: replaced `Aurora` + multi-orb rainbow backdrop with a quiet desaturated art wash (`opacity: 0.16`) under deep graphite scrim and monochrome concentric satin arcs (`.metal-stage-arc`).
  - `launcher/src/styles.css`: removed earlier duplicate `.artist-mobile-hero` block so Matt Brushed Metal editorial artist hero wins the cascade cleanly; tightened `.sidebar-rail` (`240px`) and `.nav-row` (`34px`).
- Verification:
  - Zero em dashes added across edited files (`git diff` checked).
  - `npm.cmd --prefix launcher run build`: exit 0 (`3.58s`, CSS `96.58 -> 88.71 kB`, JS `717.25 -> 697.30 kB`).
  - `Set-Location launcher; npx.cmd tauri build --bundles nsis -- --offline --locked`: exit 0 (`target/release/bundle/nsis/Sonora_0.0.1_x64-setup.exe`, `7.10 MiB`, `2m 04s`).
- Next: User installs/launches `Sonora_0.0.1_x64-setup.exe` and shares screenshots/feedback for the next Desktop UI/UX polish pass (cards, search, library, queue/lyrics panels, and any spacing/contrast tweaks), then Android Matt Brushed Metal parity once Desktop is locked.

## Greyish Matt Brushed Metal shell, sidebar regrouping, and direct exe launch, 2026-12-20

- Removed the dummy `Matt Brushed Metal` palette swatch strip from `launcher/src/components/SettingsView.tsx` and moved `Subsonic / Navidrome server` into Settings (`onOpenSubsonic` row) instead of the sidebar.
- Regrouped sidebar navigation in `launcher/src/App.tsx` (eliminated `> More` dropdown completely):
  - `Home`
  - `Explore` (with `Discover | Releases` segmented switcher inside `Explore` and `Releases`)
  - `Radio` (with `Live radio | Podcasts | Audiobooks` segmented switcher inside `Radio`, `Podcasts`, and `Audiobooks`)
  - `Library`: `Playlists` (with `Library | Spotify sync` segmented switcher inside `Playlists` and `Spotify sync`), `Liked songs`, `Downloads`, `History` (with `Recent | Wrapped` segmented switcher inside `History` and `Wrapped`).
- Transformed the Desktop interface to match the in-between greyish Matt Brushed Metal layout & material contrast (`launcher/src/styles.css` + `launcher/src/App.tsx`):
  - Cool brushed slate/gunmetal canvas (`#4b505a -> #2f333b -> #1e2026`) with layered monochrome circular silver arcs on the right (`.metal-shell-arcs`), never flat black.
  - Floating rounded brushed-steel sidebar island (`border-radius: 20px`, inset margins) with bright soft-aluminium active pills (`#f5f6f8 -> #dce0e6`, dark graphite `#17191b` ink).
  - Transparent top header with brushed-silver capsule search bar (dark `#17191b` input text & `Ctrl K` pill) and clean unboxed `Sonora` mark.
  - Home editorial hero (`Good morning/afternoon/evening` eyebrow, oversized bold display title, brushed soft-aluminium `Continue listening` pill CTA + circular `Shuffle` button), extending satin section rules, and 3-column brushed-steel `Continue listening` horizontal cards row.
  - Bright machined brushed-silver/aluminium playback dock (`.player-dock`) with dark graphite `#17191b` titles/timestamps/icons, raised white circular play button, brushed `WASAPI` pill, and straight machined iridescent prism progress slider.
- Verification:
  - Zero em dashes added across edited files.
  - `npm.cmd --prefix launcher run build` (`4.48s`) + `cargo build --release -p sonora-launcher --offline --locked` (`1m 39s`, exit 0, direct binary without NSIS installer).
  - Launched `target\release\sonora-launcher.exe` directly.

## Geist Sans typography, icon contrast fix, instant WASAPI seek, large tiles/lightbox, and Connect dock handoff, 2026-12-20

- **Geist Sans unified font stack**:
  - Bundled `launcher/public/fonts/Geist-Variable.woff2` (`56,800 B`) and declared `@font-face` `"Geist Sans"` across `:root` and all form/button elements in `launcher/src/styles.css` (zero mixed font families).
  - Applied weight hierarchy: `500` large headings (restrained `-0.026em` to `-0.032em` letter spacing), `400` secondary text & metadata, `500` navigation & controls, `600` selected states & important labels.
- **White-on-white icon contrast fix**:
  - Removed the trailing stale `.nav-row.active .nav-icon-box { color: var(--text); }` rule in `launcher/src/styles.css` that turned active sidebar icons white on white pills, removed inline `color="var(--text-muted)"` from `<Search>` in `launcher/src/App.tsx`, and enforced `#17191b` dark graphite ink on both text and SVGs across `.nav-row.active`, `.pill-btn.primary`, `.chip.active`, `.rubber-segment__item` active states, `.metal-cta-pill`, `.hero-bubble.primary`, `.continue-metal-play`, and `.shelf-card-play`.
- **Instant zero-stutter progress scrubbing & WASAPI forward-seek fix**:
  - `crates/sonora-wasapi/src/engine.rs`: fixed two real seek bugs: (1) added lock-free `flush_ring: AtomicBool` + `cons.clear()` in the RT render loop so seeking flushes the 4s ring buffer immediately instead of playing up to 4 seconds of old buffered audio; (2) fixed unsigned `rt_now.saturating_sub(target_frames)` clamping to `0` on forward seeks by resetting `track_base_frame = 0` and setting `position_frames = target_frames` directly, plus coalescing queued `WorkerCommand::Seek` messages and reporting `seeking_ms` while the new page loads.
  - `launcher/src/components/ElasticSlider.tsx`, `FullscreenPlayer.tsx`, `App.tsx`: added `commitOnRelease` + 120fps local `onPreviewChange` + `isScrubbingRef` / `seekLockUntilRef` (`450ms`) so dragging previews smoothly with 0ms UI lag and never rubber-bands or spams HTTP byte-range seeks.
- **Large clean tiles & clickable full-resolution artwork lightbox**:
  - Upgraded `.shelf-carousel` columns from `172px` to `224px` (`18px` gap) and `.shelf-grid` to `minmax(216px, 1fr)` (`18px` gap), and enlarged `.detail-cover` to `236px` in `launcher/src/styles.css`.
  - Wrapped album/single (`browse`) and `playlist` hero covers in clickable `.detail-cover-btn` opening a full-resolution `1200px` `.artwork-lightbox-*` modal (closes on backdrop click, `X` button, or `Escape`).
- **Seamless Phone <-> Desktop Connect switching, live position projection, & Dock Popover**:
  - Added `pendingTransferRef` in `launcher/src/App.tsx` applied inside `useEffect([activeVideoKey])` immediately after `audioStartTrack` / `loadAndPlay` opens, preserving exact `seekSec` and play/pause state on `sonora://connect-transfer` instead of resetting to `0:00`.
  - Added `pullPlaybackFromDevice` projecting live elapsed playback position (`pos + (playing ? Date.now() - dev.received_at : 0)`), pausing the remote phone, and starting Desktop at the exact progressing second, plus `handleTransferredAway` pausing Desktop cleanly when pushing to Phone.
  - Added a `Devices & handoff` (`Smartphone`) button with live green online dot directly on `.player-dock` opening `.connect-dock-popover` (`ConnectDevicesCard compactPopover` with `Play here`, `To Phone`, transport controls, and remote volume slider), and lowered `connectReportLocalState` debounce to `140ms` (`3s` bucket + `seekEpoch`).
- Verification:
  - Zero em dashes added across edited files (`git diff` checked).
  - `cargo test -p sonora-wasapi --offline --locked`: exit 0 (`5 passed, 0 failed`).
  - `npm.cmd --prefix launcher run build`: exit 0 (`4.29s`).
  - `cargo build --release -p sonora-launcher --offline --locked`: exit 0 (`1m 05s`), launched `target\release\sonora-launcher.exe` directly.
- Added standard 3-second `|<` Previous button restart behavior in `launcher/src/App.tsx` (`currentSecRef.current > 3.0` restarts current track via `seekSecSynced(0)` matching `sonora-core::queue::RESTART_PREVIOUS_THRESHOLD_MS`; clicking again within 3s steps to previous track; fixed index-0 restart on WASAPI too). Rebuilt direct `target\release\sonora-launcher.exe` (`58.75s`, exit 0) and launched.
- Switched `.shelf-card` and `.detail-banner` in `launcher/src/styles.css` to pure borderless full-bleed large artwork (`236px` carousels, `minmax(224px, 1fr)` grids, `248px` open album/playlist covers, clean title + artist directly underneath, centered `top: 102px` scroll arrows, zero boxed card wrapper/border), and unified 4px-grid spacing across Settings (`.settings-page` `960px` max-width, uniform `32px / 12px` section headings, `16px x 20px` rows with `overflow: visible` in `SettingsView.tsx` + `SettingsParitySections.tsx`) and all page gutters (`20px / 36px`). Rebuilt direct `target\release\sonora-launcher.exe` (`56.35s`, exit 0) and launched.

## Enlarged interactive TrackRow, Home Speed Dial + Listening Streak, and polished Connect devices menu, 2026-12-20

- **Enlarged interactive `TrackRow` (`68px` height, `52px` cover art)** (`launcher/src/components/TrackRow.tsx`, `PulseHeart.tsx`, `styles.css`):
  - Added external selection & live playback mirrors (`useSyncExternalStore` + `setTrackRowPlaybackMirror`) so single-clicking any song row across any page shows a crisp `.track-row.selected` highlight, active playing rows show `.track-row.playing` (`Playing` / `Paused` pill + left satin edge + animated 3-bar audio equalizer), and clicking the cover button smoothly toggles Play/Pause with animated icon crossfade.
  - Removed duplicate native `title=` fallback from `PulseHeart.tsx` and `overflow: hidden` from `.quick-grid > .track-row` so `WarmTooltip` never clips or collides with a native Windows `[Like]` box.
- **Home `Speed dial` visual dashboard & daily `Listening Streak`** (`launcher/src/App.tsx`, `styles.css`):
  - Added real consecutive-day `listeningStreak` calculation from SQLite `recent` history, rendered as a brushed-metal `Flame` streak pill in the Home hero (clicking opens `Wrapped` stats).
  - Replaced the top Home `Quick picks` list with a mobile-inspired 5x2 visual square **Speed dial** dashboard grid (paginated up to 3 pages with dot indicators, circular portrait tiles for subscribed artists, full-bleed square tiles for recent/taste songs, live equalizer badge, single-click selection, and animated hover Play/Pause toggle).
- **Perfected Connect / Mobile Devices Popover** (`launcher/src/components/ConnectDevicesCard.tsx`, `styles.css`):
  - Redesigned `.connect-dock-popover` with a clean `Connected devices` header, live green relay pill (`3 relays`), compact circular refresh button, local `This computer` active card, remote phone card with `46px` song cover thumbnail, structured transport cluster (`|<`, raised white `Play/Pause`, `>|`), side-by-side `Play here` + `To phone` handoff pills, full-width volume slider, and fixed `.dock-connect-dot` corner alignment.
- Verification: zero added em dashes; `npm.cmd --prefix launcher run build` (`3.82s`) + `cargo build --release -p sonora-launcher --offline --locked` (`1m 13s`, exit 0); launched `target\release\sonora-launcher.exe` directly.


## Unified Spotify-style Connect target, Hardware Transport & 5-Bar Waveform, Active Source Tracking, Search Discover, Editorial Artist Profiles & Settings Rail, 2026-12-21

- **Hardware Transport Glyphs, Translucent Frosted-Satin White Surfaces & 5-Bar Centered Waveform** (`launcher/src/components/TransportGlyphs.tsx`, `FullscreenPlayer.tsx`, `App.tsx`, `styles.css`):
  - Replaced stroke skip/play icons across `.player-dock`, `FullscreenPlayer`, `TrackRow`, `ShelfCard`, and `SubViews` with rounded double-triangle `<<` / `>>` and twin-capsule `||` / rounded play hardware glyphs, plus a 5-bar symmetric center-aligned animated waveform (`WaveformBars`).
  - Added frosted-satin translucency (`backdrop-filter: blur(18-26px) saturate(130%)` + translucent silver/off-white gradients) across `.player-dock`, `.top-search-form`, `.track-row.playing`, `.nav-row.active`, `.pill-btn.primary`, `.chip.active`, and `.hero-play-orb` so white surfaces never look flat.
- **Balanced Player Dock & Compact Apple-Music-Style Lossless Tag**:
  - Replaced the oversized `WASAPI · FLAC` pill on the right with a compact inline `Lossless` (with wave mark) / `Hi-Res` / `Offline` / device tag right next to the song title in `.dock-title-row` and `FullscreenPlayer` (`clicking` opens the restyled Matt Brushed Metal `SignalPathModal.tsx`).
  - Removed the duplicate `Up next` button from `.dock-right` (already in the top header) and grouped `[Lyrics | Sound & EQ | Sleep Timer | Connect]` cleanly beside Volume + Fullscreen.
  - Blocked Edge WebView2's native browser context menu globally (`window.addEventListener("contextmenu", ...)`) and wired Sonora's custom brushed-metal `ContextMenu.tsx` onto `.player-dock`.
- **Unified Spotify-Style Connect Main-Player Control** (`launcher/src/components/ConnectDevicesCard.tsx`, `App.tsx`):
  - Removed all technical `3 relays` jargon and duplicate transport/volume controls inside the Connect popover.
  - Clicking a paired phone (`Kuber's Nord 5`) or `This computer` selects the active target; while a paired device is targeted (or playing remotely while desktop is idle), the main desktop `.player-dock` and `FullscreenPlayer` progress slider, Play/Pause, Previous/Next, Shuffle, Repeat, and Volume slider drive that device directly (matching Android's `PlayerViewModel` + `Connect.controlling` behavior when desktop plays).
- **Zero Duplicate Playing Badges/Visualizers, Fixed Random Selected Glitch & Active Source System** (`TrackRow.tsx`, `ShelfCard.tsx`, `App.tsx`):
  - Active playing rows now sit on a translucent satin-white base with dark graphite ink and show a single 5-bar waveform in the `#` column (when numbered) or cover art (when unnumbered), removing the duplicate `Playing` pill and double equalizer glitch.
  - Added `clearGlobalTrackSelection()` on navigation and gated playlist multi-select behind explicit `Select multiple tracks` in the `...` menu so single-clicking rows never leaves random stuck multi-select borders.
  - Added `PlaybackContextRef` source tracking so Home `Recent & active` displays the active/recent Playlist, Live Radio, Album, Artist, or Mix alongside recent tracks, and playlist/mix/artist cards + sidebar rows stay lit with a live waveform while the playing track belongs to that source.
- **Cinematic Playlist/Collection Headers, `Order ↑/↓` Sorting, Search & Discover Stage, Editorial Artist Profiles & Settings Rail**:
  - Upgraded `.detail-banner` to full-bleed atmospheric backdrop + sculptural `.hero-play-orb` / `.hero-action-orb` + `...` options menu, and enabled ascending/descending `↑ / ↓` toggle on `#` (`custom` order) as well as `Title / Artist / Album / Time` in both `App.tsx` and `PlaylistFoldersPanel.tsx`.
  - Clicking/focusing the top search bar navigates straight to the upgraded `Search & Discover` stage (`SubViews.tsx`) with recent search chips, `Jump right in`, `Browse moods & genres`, trending carousels, and a spotlight `Top result` card.
  - Redesigned Artist profiles (`App.tsx`, `styles.css`) into an artistic editorial layout (`124px` clickable portrait lockup, removed raw `*` suffix, sculptural orbs, and 2-column `Popular` + `Latest release` spotlight).
  - Reorganized `SettingsView.tsx` into 7 clean numbered sections (`01 Accounts`, `02 Playback & Audio`, `03 Sound & EQ`, `04 Library & Sync`, `05 Lyrics & Metadata`, `06 Interface`, `07 About`) with a sticky right-hand `On this page` section jump rail.
- **Verification**:
  - Zero em dashes across edited files.
  - `npm.cmd --prefix launcher run build` (`4.92s`, exit 0) + `cargo build --release -p sonora-launcher --offline --locked` (`1m 20s`, exit 0); launched `target\release\sonora-launcher.exe` directly.


## Antigravity -> Codex Handoff Checkpoint, 2026-12-21

User requested stopping right here to preserve Antigravity quota and handing off the exact remaining implementation, verification, Android Matt Brushed Metal pass, direct desktop `.exe` launch, and GitHub push to Codex.

### 1. Strict Guardrails (MUST FOLLOW)

- **Windows PowerShell 5.1**: never chain commands with `&&` or `||` in shell scripts; use `;` and inspect `$LASTEXITCODE`.
- **Cargo Offline & Locked**: ALWAYS pass `--offline --locked` to every `cargo` command (`cargo test --workspace --offline --locked`, `cargo build --release -p sonora-launcher --offline --locked`). Do NOT modify `Cargo.lock` or add crates.
- **Fast Direct Desktop Binary**: do NOT build slow NSIS installers unless explicitly asked. Build `cargo build --release -p sonora-launcher --offline --locked` and launch `target\release\sonora-launcher.exe` directly (stop any running `sonora-launcher` process first so Windows does not lock the `.exe`).
- **Protected DSP File**: NEVER modify `core/src/main/java/com/sonora/playback/dsp/AudioDsp.kt` (`git diff core/src/main/java/com/sonora/playback/dsp/AudioDsp.kt` must remain empty).
- **Connected Phone Safety (`adb -s <DEVICE_SERIAL>`, OnePlus Nord 5)**: NEVER uninstall `com.sonora`, NEVER clear app data, and NEVER run `:app:connectedDebugAndroidTest` or `connectedCheck`. Only update in-place via `adb -s <DEVICE_SERIAL> install -r app\build\outputs\apk\debug\app-debug.apk` (expected debug signer SHA-256 `8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db`).
- **Typography & Copy Rules**: use `Geist Sans` exclusively across Desktop (`500` headings with restrained `-0.026em` to `-0.032em` tracking, `400` secondary/metadata, `500` nav/controls, `600` selected states & key labels). **Zero em dashes** (`\u2014`) anywhere in code, UI strings, comments, commit messages, or responses.
- **Git Hygiene**: NEVER stage, commit, or push `kuberbassi/` or `.vscode/`.

---

### 2. What Was Already Completed & Partially Wired in the Working Tree (Do Not Redo, Verify & Keep)

#### A. Rust Core (`crates/` & `launcher/src-tauri/`)
1. **Strict Anti-Remix / Anti-Slowed Audio Source Matching** (`crates/sonora-ytm/src/stream.rs`):
   - `resolve_stream_with_quality` resolves expected track duration before consulting external lossless/JioSaavn mirrors.
   - `strict_track_match_with_album` inspects candidate title, album, and artist credits for unrequested remix/bootleg/VIP/club/dub/cover/live/slowed/reverb/sped/nightcore/lofi/DJ markers and enforces `<= 4s` duration tolerance in both `try_lossless_addon` and `try_jiosaavn`.
2. **Spotify Fetcher > 100 Songs Pagination + High-Recall Matcher** (`crates/sonora-ytm/src/social.rs`, `crates/sonora-ytm/src/spotify_matcher.rs`, `launcher/src-tauri/src/integrations.rs`):
   - Fixed `fetch_spotify_pathfinder_playlist` pagination (`offset += raw_len`) through 100-item pages up to `100,000` tracks.
   - Added `fetch_spotify_anonymous_playlist` WebPlayer TOTP Pathfinder fallback when `sp_dc` is absent so public Spotify URLs also fetch 600-800+ songs instead of `/embed/`'s 100-song cap.
   - Removed duplicate ID dropping inside `match_spotify_tracks_concurrent` and bumped sync revision prefix from `v2:` to `v3:` in `launcher/src-tauri/src/integrations.rs` so previously 98-song truncated playlists automatically re-sync full tracklists.
3. **Full Artist Discography Expansion (Albums + Singles & EPs)** (`crates/sonora-ytm/src/ytm_api.rs`):
   - `expand_artist_discography_sections` automatically expands `Albums` and `Singles & EPs` `more_browse_id` (`MPAD...`) + continuations when opening an artist (`UC...`).
4. **Studio-Grade Perceptual Volume Curve & De-Zippered WASAPI Slew** (`crates/sonora-wasapi/src/engine.rs`):
   - Added `perceptual_volume_gain` (`-44 dB .. 0 dB` curve with smooth `< 4%` linear floor knee) and allocation-free `pack_pcm_samples_slewed` (~12ms per-frame one-pole gain ramp).
   - `cargo test -p sonora-ytm -p sonora-wasapi --offline --locked` passed (`59 passed, 0 failed`).
5. **Chronological Newest-First Liked Songs & History Timestamp Fix** (`crates/sonora-db/src/lib.rs`, `crates/sonora-core/src/runtime.rs`, `crates/sonora-core/src/account_history.rs`, `launcher/src-tauri/src/lib.rs`):
   - Fixed root cause of random/alphabetical Liked Songs ordering: `SonoraCore::sync_library_and_settings` previously iterated a `BTreeMap` sorted alphabetically by `(collection, track.id)` and called `db.set_liked(&track, true, now_ms())`, overwriting every liked song's `liked.at` timestamp in alphabetical YouTube video-ID order! It now exports `liked_at_ms` and calls `db.ensure_liked` (`ON CONFLICT(id) DO NOTHING`).
   - Updated `merge_remote_likes` to repair flattened timestamps so `Sync YT Music likes` (and startup sync) restores newest-liked-first order, added `rowid DESC` tie-breakers to `list_liked`, `list_recent`, and `list_play_history`, and broadened `plan_account_listens` date bucket matching.

#### B. Desktop Frontend (`launcher/src/`)
1. **Already Updated Components**:
   - `launcher/src/audio/AudioEngine.ts`: matching `-44 dB` perceptual volume curve + `setTargetAtTime` smooth ramp.
   - `launcher/src/components/ElasticSlider.tsx`: added `wheelControl` (mouse-wheel/trackpad scroll `+-2%`, `Shift` for `+-0.5%`) and `formatValueBubble` live readout pill above thumb.
   - `launcher/src/components/InspectorPane.tsx`: replaced `About` tab with `History` ordered **`Queue | History | Lyrics | Chat`** (`Queue` splits `Now playing` and `Next up`; wired into `App.tsx`).
   - `launcher/src/components/EqualizerPanel.tsx`: rewritten into clean Matt Brushed Metal `Sound & Equalizer` panel with custom `VerticalBandFader` 10-band sliders and zero `<details>` disclosure arrows (**NOTE: matching `.metal-sound-*` and `.metal-eq-*` CSS rules still need to be added to `launcher/src/styles.css`, see Section 3 below!**).
   - `launcher/src/components/ContextMenu.tsx`: auto-closes menu immediately when clicking a playlist in `Add to playlist` submenu (`onQuickAddPlaylist(p.id, track); onClose();`), and exports `CollectionContextMenu` + `CollectionContextState` for right-clicking album/playlist/artist cards.
   - `launcher/src/components/ShelfCard.tsx`, `PlaylistFoldersPanel.tsx`, `SubViews.tsx`, `FullscreenPlayer.tsx`, `SettingsView.tsx`: added `onContextMenu` prop plumbing, `0.5%` wheel-enabled volume slider on `FullscreenPlayer`, and official `GitHubMarkSvg` + `DiscordMarkSvg` in `SettingsView.tsx`.
   - `launcher/src/App.tsx` & `launcher/src/styles.css`:
     - Wired dynamic auto-consuming queue (`queue[0]` is always Now Playing; advancing forward pops finished tracks onto `sessionBackStackRef` so `Next up` moves upward automatically; `|<` Previous within `<= 3s` pops `sessionBackStackRef`; toggling Shuffle physically shuffles `queue.slice(1)` and toggling Shuffle off restores `unshuffledUpcomingRef`).
     - Added `coveredCollectionLookup` so `Recent & active` and `Speed dial` exclude individual tracks already covered by a shown active/recent playlist or album (eliminating redundancy).
     - Fixed `.track-num` duplicate waveform + pause `||` collision on `:focus-within` (`styles.css`), removed link underlines (`a, a.pill-btn { text-decoration: none !important; }`), upgraded `.metal-shell-arcs` with 3D machined bevel highlights/shadows, and added `.detail-banner-backdrop` CSS rule.

---

### 3. Exact Remaining Work for Codex (Execute in This Exact Order)

#### Task 1: Finish Remaining Desktop UI & CSS Items (`launcher/src/App.tsx` + `launcher/src/styles.css`)

1. **Add Missing CSS in `launcher/src/styles.css` for New Components**:
   - **`.elastic-slider-value-bubble`**: floating pill above the slider thumb (`position: absolute; bottom: calc(100% + 8px); transform: translateX(-50%); padding: 2px 7px; border-radius: 6px; font-size: 11px; font-weight: 600; font-variant-numeric: tabular-nums; background: #17191b; color: #f4f4f1; border: 1px solid rgba(244,244,241,0.22); pointer-events: none; white-space: nowrap; z-index: 30;`). Inside `.player-dock`, make sure contrast is crisp (`background: #17191b; color: #f4f4f1`).
   - **`.metal-sound-panel` & `.metal-eq-*` (`EqualizerPanel.tsx`)**:
     - `.eq-popover { width: min(520px, calc(100vw - 36px)); bottom: 96px; right: 56px; padding: 18px; border-radius: 20px; }`
     - Style `.metal-sound-panel`, `.metal-sound-top`, `.metal-sound-heading` (`15px`, weight `600`), `.metal-sound-sub` (`12px`, `var(--silver)`), `.metal-sound-top-actions`, `.metal-sound-ActionBtn` (compact satin pill button), `.metal-eq-presets-row` (flex wrap/scroll row of `.metal-eq-preset-pill` with `.is-active` frosted-satin white pill `#17191b` ink), `.metal-eq-faders-grid` (`display: grid; grid-template-columns: repeat(10, minmax(0, 1fr)); gap: 6px; padding: 14px 10px; border-radius: 14px; background: rgba(23,25,27,0.36); border: 1px solid var(--hairline);`), `.metal-eq-band` (flex column centered, `.is-disabled { opacity: 0.38; }`), `.metal-eq-db` & `.metal-eq-hz` (`10.5px` tabular-nums), `.metal-eq-fader-slot` (`height: 112px; width: 100%; display: flex; justify-content: center; cursor: ns-resize; touch-action: none;`), `.metal-eq-rail` (`position: relative; width: 5px; height: 100%; border-radius: 999px; background: rgba(244,244,241,0.14);`), `.metal-eq-zero-tick` (`position: absolute; left: -4px; right: -4px; bottom: 50%; height: 1px; background: rgba(244,244,241,0.28);`), `.metal-eq-fill` (`position: absolute; left: 0; right: 0; border-radius: 999px; background: linear-gradient(180deg, #f4f4f1 0%, #aeb3bc 100%);`), `.metal-eq-knob` (`position: absolute; left: 50%; width: 13px; height: 13px; transform: translate(-50%, 50%); border-radius: 999px; background: #f4f4f1; border: 1px solid rgba(23,25,27,0.35); box-shadow: 0 2px 6px rgba(0,0,0,0.4);`), `.metal-sound-controls-card` (rounded gunmetal group), `.metal-sound-row` (flex space-between rows with `1px` hairline dividers), `.metal-sound-row-copy`, `.metal-sound-label` (`13px`, weight `500`), `.metal-sound-hint` (`11.5px`, `var(--silver)`), and `.metal-sound-dual-sliders` (`width: 196px; display: flex; flex-direction: column; gap: 4px;`).
   - **`.inspector-section-kicker` & `.inspector-queue-empty-note` (`InspectorPane.tsx`)**:
     - `.inspector-section-kicker`: `font-size: 10.5px; font-weight: 600; letter-spacing: 0.1em; text-transform: uppercase; color: var(--silver); padding: 4px 8px 6px;`
     - `.inspector-queue-empty-note`: `padding: 18px 10px; font-size: 12.5px; color: var(--silver); text-align: center;`
   - **Remove stale `.detail-banner` override around line 3375 of `launcher/src/styles.css`**:
     - Check lines ~3370-3395 of `styles.css` for an old `.detail-banner { ... } .detail-banner-blur, .detail-banner-scrim { display: none; }` block and ensure the later refinement `.detail-banner` + `.detail-banner-backdrop` rules cleanly own `.detail-banner` without clipping `.playlist-more-menu`.

2. **Clean Up Home Category Filter Strip (`App.tsx` + `styles.css`)**:
   - In `App.tsx` Home `chip-row` (~line 3785): filter out non-music `"Podcasts"` (and `"Commute"` if desired, specifically `.filter((c) => !/^(podcasts?|episodes?)$/i.test(c.label.trim()))`) from `homePage?.chips`, and style the row as a clean single-line horizontal scrollable pill bar (`.home-filter-strip { display: flex; align-items: center; gap: 8px; overflow-x: auto; scrollbar-width: none; margin-bottom: 24px; padding-bottom: 2px; }`) with matching `34px` pill radius/height so `For you | Quick picks | Playlists | Liked songs` and mood chips align seamlessly without awkward box clutter.

3. **Speed Dial Horizontal Sliding Gesture (`App.tsx` + `styles.css`)**:
   - Render all Speed Dial pages (`Array.from({ length: pageCount })`, 10 items per page in a 5x2 `.speed-dial-grid`) side-by-side inside a horizontal scroll-snap track (`.speed-dial-pager { display: flex; overflow-x: auto; scroll-snap-type: x mandatory; scrollbar-width: none; gap: 20px; }` where each `.speed-dial-page { flex: 0 0 100%; scroll-snap-align: start; }`).
   - Support two-finger trackpad horizontal swipe natively, `onScroll` updating `speedDialPage`, `onWheel` forwarding `Shift + wheel` or horizontal `deltaX` smoothly, pointer drag-to-slide, and clicking `.speed-dial-dot` calling `pagerEl.scrollTo({ left: pi * pagerEl.clientWidth, behavior: "smooth" })`.
   - Also make sure playing from `browseDetail` (`tab === "browse"` TrackRow `onPlay`) passes `context: brCtx` to `playFromList` so playing a song inside an album records that album in `recentContexts` and deduplicates its individual tracks from `Recent & active` and `Speed dial`!

4. **Simple Playlist Edit Modal (Image Upload + Link Support) & Unclipped `...` Menu (`App.tsx` + `styles.css`)**:
   - In `tab === "playlist"` and `tab === "browse"`, wrap `<img className="detail-banner-blur" ... />` and `<div className="detail-banner-scrim" />` inside `<div className="detail-banner-backdrop">...</div>` so `.detail-banner` has `overflow: visible` and `.playlist-more-menu` never clips at the bottom of the banner (`media_1797796152591_37c875df.jpg`).
   - Replace the inline `playlistEditOpen` inputs inside the playlist header with a clean centered Matt Brushed Metal modal (`playlist-edit-modal`):
     - Clickable `148x148` square cover preview + **"Upload image"** button (`<input type="file" accept="image/*">` resized on an offscreen `<canvas>` to max `640x640` JPEG data URL so local image uploads work instantly offline without needing a URL) + **"Clear cover"** / optional **"Or paste image URL"** field.
     - **Name** input, **Description** `<textarea>` (clean multi-line), and Folder `<GlideSelect>` (replacing native `<select>`).

5. **Liked Songs & History Chronological Ordering + Sort Headers (`App.tsx`)**:
   - In `tab === "liked"` (and `homeChip === "liked"`): ensure `likedTracks` defaults to **Latest liked on top** (index `0` = most recently liked, as returned by `api.listLiked()` / `api.syncYtmLiked()`), and add a sortable `.track-table-head.is-sortable` (`# ↑/↓ | Title / Artist | Album | Time`) so users can verify and toggle Latest/Oldest or sort by Title/Artist/Album/Time.
   - In `tab === "history"`: add a `Latest ↓ / Oldest ↑` sort toggle button (defaulting strictly to **Latest played on top**) and `.track-table-head` (`# | Title | Album | Time`) so History is cleanly ordered and never ambiguous.

6. **Player Dock Precision Volume + Slightly Larger Dock Icons & Buttons (`App.tsx` + `styles.css`)**:
   - Upgrade `.player-dock` volume `<ElasticSlider>` (`App.tsx` ~line 6815) from `step={1}` to `step={0.5}`, `wheelControl`, `formatValueBubble={(v) => `${Math.round(v)}%`}`.
   - Slightly increase `.player-dock` icon and button sizes (`App.tsx` + `styles.css`):
     - `.player-dock` height `86px`, `.dock-cover` `54px`.
     - `.player-dock .icon-btn` `36px x 36px`, dock Lucide icons (`Shuffle`, `Repeat`, `ListPlus`, `Mic2`, `SlidersHorizontal`, `Moon`, `Smartphone`, `Volume2`, `Maximize2`) from `15px` to `17px` (`PulseHeart` `18px`).
     - `.dock-transport-glyph-btn` `38px x 38px` (`TransportPrevGlyph` / `TransportNextGlyph` `size={22}`), `.dock-transport-play-btn` `44px x 44px` (`TransportPlayGlyph` / `TransportPauseGlyph` `size={26}`), `.volume-wrap` `width: 128px`.

7. **Beautiful, Simple Editorial Artist Bio (`App.tsx` + `styles.css`)**:
   - Upgrade `.artist-bio-panel` on `tab === "artist"` with clean editorial typography (`max-width: 68ch`, `font-size: 14.5px`, `line-height: 1.72`, subtle left satin accent bar + small circular artist portrait/name header, and a `Read more` / `Show less` 4-line clamp toggle when `subtitle.length > 320`, resetting expand state when switching artists).

8. **Right-Click Context Menu on Album / Playlist / Artist `ShelfCard`s (`App.tsx`)**:
   - Wire `collectionMenu` state (`CollectionContextState | null`) + `<CollectionContextMenu state={collectionMenu} onClose={() => setCollectionMenu(null)} />` in `App.tsx`.
   - Attach `onContextMenu` to `ShelfCard`s across Home carousels, Explore carousels, Artist discography/related carousels, Library (`PlaylistFoldersPanel` `onContextMenuPlaylist` + YTM playlists/albums/artists), Spotify sync grid, Browse related carousels, and `SearchView` (`onCollectionContextMenu`), providing `Open`, `Play`, `Shuffle play`, `Pin/Unpin` / `Edit details` / `Duplicate` / `Delete` (for local playlists), and `Copy link` (for YTM albums/playlists/artists).

---

#### Task 2: Apply Matt Brushed Metal UI Style to Android App (`app/` + `core/`)

Keep Android's existing screen structure and layouts intact (fast, low-risk styling pass before session end) while bringing visual consistency with Desktop's **Matt Brushed Metal** aesthetic:
1. Inspect:
   - `core/src/main/java/com/sonora/data/settings/AppSettings.kt` (`GlassStyle` default -> `MATTE` or brushed metal defaults)
   - `app/src/main/java/com/sonora/ui/theme/Theme.kt` & `app/src/main/java/com/sonora/ui/theme/Glass.kt`
   - `app/src/main/java/com/sonora/ui/player/BottomChrome.kt` & `PlayerScreen.kt`
   - `app/src/main/java/com/sonora/ui/settings/SettingsScreen.kt` (and About screen/section)
2. Apply **Matt Brushed Metal** tokens & surfaces on Android:
   - Cool greyish brushed graphite/slate background (`#22252B` / `#1E2026`), gunmetal cards (`#2B2E35`) with subtle `1dp` satin borders (`#3E424B` / `offwhite @ 18%`), off-white `#F4F4F1` primary typography and silver `#C4C6C6` secondary metadata.
   - Translucent frosted-satin soft-aluminium (`#E5E5E2` / `#F4F4F1` at ~86% alpha) active navigation pills, primary CTA pills, and mini-player / bottom chrome surface with dark graphite `#17191B` icons & text, plus the restrained prism progress accent where appropriate.
   - Verify About / Community links in Android Settings use official GitHub (`https://github.com/kuberbassi/Sonora`) and Discord (`https://discord.gg/nt9EJJUxXy`) vector icons, `Kuber Bassi` creator branding, and zero old upstream developer avatars or stale links.

---

#### Task 3: Full Build, Verification, Device Update, Direct `.exe` Launch & GitHub Push

1. **Zero Em-Dash & Protected-File Audit**:
   - Confirm zero `\u2014` characters in modified files.
   - Confirm `git diff core/src/main/java/com/sonora/playback/dsp/AudioDsp.kt` is completely empty.
2. **Rust Workspace Tests**:
   - Run `cargo test --workspace --offline --locked` -> must pass with 0 failures.
3. **Desktop Build & Direct `.exe` Launch**:
   - Run `npm.cmd --prefix launcher run build` -> must pass `tsc --noEmit` and `vite build` with 0 errors.
   - Stop old running binary: `Get-Process sonora-launcher -ErrorAction SilentlyContinue | Stop-Process -Force`.
   - Build release binary directly: `cargo build --release -p sonora-launcher --offline --locked`.
   - Launch for user testing: `Start-Process "<USER_HOME>\Documents\Dev\Programs\NepTune\target\release\sonora-launcher.exe"`.
4. **Android Native Core + Debug APK + Safe In-Place Phone Update**:
   - Rebuild Rust JNI `.so` libraries (since `sonora-ytm`, `sonora-db`, and `sonora-core` changed):
     `powershell -ExecutionPolicy Bypass -File scripts\build-android-core.ps1`
   - Build & run targeted unit tests:
     `$env:GRADLE_USER_HOME = '<USER_HOME>\.gradle'; .\gradlew.bat :app:assembleDebug --console=plain`
   - If phone `<DEVICE_SERIAL>` is connected (`adb devices`), update safely in-place WITHOUT clearing data:
     `adb -s <DEVICE_SERIAL> install -r app\build\outputs\apk\debug\app-debug.apk`
     `adb -s <DEVICE_SERIAL> shell am start -n com.sonora/.MainActivity`
5. **Update `kuberbassi/CODEX_HANDOFF.md` Locally & Push Clean Commit to GitHub**:
   - Record final verification results in `kuberbassi/CODEX_HANDOFF.md`.
   - Stage only project files (`git add app core crates launcher` etc. - verify via `git status` that `kuberbassi/`, `.vscode/`, and `AudioDsp.kt` are NOT staged).
   - Commit with a clean message (no em dashes) and push to GitHub: `git push origin main`.


## Codex completion checkpoint, 2026-12-21

- Desktop: finished Sound & Equalizer faders and controls, slider readouts, inspector section headings, Home filters, scroll-snap Speed Dial with mouse drag and native horizontal scrolling, album playback context, playlist editor with resized JPEG uploads and URL/clear options, folder picker, unclipped banner menus, Liked and History sort controls, dock sizing and precision volume, editorial artist biography, and ShelfCard collection context menus. The launcher was built and started directly for user testing.
- Android: made Matt Brushed Metal the default, migrated the former WEB default once while retaining explicit Frosted choices, applied graphite/gunmetal tokens, aluminium chrome and mini-player surfaces, restrained prism seekbar, quiet player background and satin card edges. Verified the existing official GitHub and Discord vector paths and Kuber Bassi creator branding, with the GitHub icon on the source row. No screen structure changes or DSP file edits.
- Verification:
  - `cargo test --workspace --offline --locked`: passed, zero failures (live tests ignored).
  - `npm.cmd --prefix launcher run build`: passed TypeScript, worker bundling and Vite. Needed access to esbuild's parent-directory resolution outside the sandbox; Vite reported a chunk-size warning.
  - `cargo build --release -p sonora-launcher --offline --locked`: passed in 1m 52s. Launched `target/release/sonora-launcher.exe` directly, PID 19392, responsive Sonora window.
  - `powershell -ExecutionPolicy Bypass -File scripts/build-android-core.ps1`: rebuilt arm64-v8a, armeabi-v7a and x86_64 successfully with `--offline --locked`; NDK execution needed access outside the sandbox. JNI binaries are local build products.
  - `:app:assembleDebug :core:testDebugUnitTest --tests com.sonora.data.SettingsDefaultsTest --offline --console=plain`: BUILD SUCCESSFUL in 3m 50s, 15 settings tests passed.
  - APK signer SHA-256 `8569cac77f9748c3d16c58f033a8624149f5bb742ab9297bad35b6c612f7f4db` verified. Nord 5 serial `<DEVICE_SERIAL>` connected; `adb install -r` Success, MainActivity started, app PID 29548. App data was preserved.
  - Zero em dashes in modified project text files, protected AudioDsp.kt and Cargo.lock diffs empty. No new Cargo dependencies. Desktop and phone runtime interaction and visual testing remain for user review.
- Git publication: staged project files only after final audit. See the following publication record for the commit and push outcome.

- Publication: commit `146e32eeba7dff55549de058b325b441fb235284` pushed successfully to `origin/main`. Local HEAD and origin/main match. All 75 staged paths were project files; the protected paths were excluded. The only visible untracked directory is .vscode/. The handoff remains local.


## Desktop screenshot feedback pass, 2026-12-21

- Removed the redundant Recent & active block and Home mood filters. Aligned shelf arrows in section headers, added Speed Dial arrows, reduced clipped shadows and heavy borders, and anchored slider readouts correctly. Refined playlist, artist, settings, search suggestion, sound and edit playlist surfaces.
- Track tiles and search results now open the album by default, with separate explicit play controls. Album metadata resolves lazily through exact video-ID matching, persists successful corrections, and leaves unavailable albums identified accurately. Collection navigation and same-tab opens reset the main scroll position.
- Daily mixes now ignore early skips, rank deterministically, limit overlapping co-listening selections, blend in up to six fresh seed-radio recommendations per artist mix, and use editorial multi-cover artwork. Added deterministic regression coverage.
- Artist follow now updates Sonora's followed library and additionally mirrors YouTube subscriptions when signed in. Release radar shows releases and a followed-artist library, with account subscription suggestions and chronological discography sections.
- Connect uses device names and form icons. Transfer waits for acknowledgement, preserves track/queue/playing and projected timestamps, pauses the source after successful acceptance or local load, and avoids stale remote routing on return to desktop. Full two-device handoff still requires a live interaction test.
- Streak uses all recorded play timestamps instead of the 40 unique recent tracks. Wrapped and mixes refresh when encrypted cross-device history is imported. Manual library sync wakes the existing history sync loop. Local database inspection confirmed 919 plays with 197 imported device records; successful history contact refreshed after launch (14:55:14 IST).
- `cargo test --workspace --offline --locked` passed, `npm.cmd --prefix launcher run build` passed, and `cargo build --release -p sonora-launcher --offline --locked` passed in 2m 22s. Direct Sonora window responsive, PID 3156. The computer-use JavaScript tool was unavailable for automated window capture; visual confirmation is pending user testing. Changed project files are local for this review. No Android installation or protected-file changes in this pass; no new crates, no Cargo.lock changes, zero em dashes in modified project text, and excluded paths remain unstaged.

## Desktop library, Spotify sync and listening parity pass, 2026-12-21

- Desktop library now has Library, Playlists, Artists, Smart playlists and Spotify tabs. The overview includes recent listening, playlist and Spotify shelves and subscribed/followed artist shelves. The folder toolbar is more compact, settings use available content width, track table headings align with their rows, artist cards offer explicit hover playback, and the Speed Dial records direct artist playback.
- Playlist and album surfaces use refined satin gradients, consistent controls and spacing, clearer translucent dock contrast, scroll-safe toasts and menus, and improved editor upload/link/clear behavior. Generated mixes retain the same multi-cover artwork in their detail headers and artwork previews. Search and collection navigation reset scroll position, and track-row clicks open albums with explicit playback controls retained.
- Spotify now uses raw source-row pagination, including Liked Songs and library folders, refuses incomplete downloads, invalidates legacy revision caching, distinguishes source counts from successful YouTube matches, preserves existing mirrors when a request fails, and serializes refreshes. The reconnect popup opens with a fresh session. Two read-only live attempts against the existing saved playlist were rejected by Spotify's account API as unauthorized, including after the Android-aligned user agent and token retry. A fresh Spotify sign-in or the phone QR pairing with Spotify enabled is needed before the full real playlist can be verified. No saved Spotify mirror was removed by the diagnostic.
- YouTube comments support thread pagination, replies, posting, likes, undo likes and deleting the user's own comments, using the signed-in web comment endpoints. The sidebar is scrollable and lyrics use stable, readable sizing.
- Replay uses Android-style calendar periods. The new Your listening view uses a 90-day profile from shared listening records, including first listens, repeat plays, measured finishes and skips, weekday/weekend and hourly habits, sessions and streaks. The desktop profile also reports real recommendation-model learning and discovery rates, largest weight changes and measured acoustic energy, tempo and minor-key share when enough analyzed records exist. The acoustic view explicitly indicates insufficient measured data. The read-only database check after launch found 957 total plays, 198 imported device plays and 655 timed plays.
- Listen Together uses the Android-compatible 12-character room protocol and relay transport, native Schnorr signatures and ECDH key exchange, encrypted chat and admission, host/guest playback following, membership controls, AAC voice notes and live talk. Room cryptography regression tests passed. Real two-device playback, microphone permissions and AAC WebView codec behavior still require interactive testing.
- Verification: cargo test --workspace --offline --locked passed, npm.cmd --prefix launcher run build passed (existing Vite chunk warning), cargo build --release -p sonora-launcher --offline --locked passed in 2m 36s. Started target/release/sonora-launcher.exe directly, PID 4212, with a responsive Sonora window on initial launch. No automated window capture tool was available. The process remained running after the window moved out of the foreground.
- Desktop review changes remain local, following the preceding screenshot feedback pass. No phone installation, Android DSP edit, Cargo.lock change, or dependency updates. All modified/new project text was checked for zero em dashes. No kuberbassi or .vscode files were staged.

- Final listening-profile extension: added the recommendation-engine and measured acoustic insights to shared Rust ReplayStats and the desktop Your listening view. The full workspace tests and npm build passed again. Final offline locked release build passed in 1m 55s, and the executable launched directly as PID 11804 with a responsive Sonora window.

## Spotify token repair, 2026-12-21

- User confirmed reconnecting Spotify did not resolve the authorization error. Independent public token request succeeded using the current web-player metadata. Sonora's Rust diagnostic disclosed only noncredential metadata and showed the library client was falling back to retired token secret version 12.
- Root cause: the webpage lists a web-player CSS asset using the same filename prefix before the JavaScript bundle. The old finder crossed HTML attributes to the next ".js", requested an invalid URL, and could not read the current token secret. The bundle finder now validates the hash and JavaScript extension before accepting the URL. Added a regression fixture covering a stylesheet and unrelated JavaScript preload before the actual script.
- Verified the corrected authenticated client against the existing, freshly reconnected account. Spotify returned 44 library entries. The playlist Global has 925 source rows, all 925 readable, while the saved local mirror had 99 tracks. The diagnostic was read-only and held the credential in memory through Sonora's normal protected credential reader. Removed the temporary diagnostics. The source read is verified; the subsequent YouTube Music matching and local mirror replacement are performed by the normal Sync action.

- Verification completed: cargo test --workspace --offline --locked passed including the stylesheet regression. cargo build --release -p sonora-launcher --offline --locked passed in 2m 25s. Launched the repaired target/release/sonora-launcher.exe directly as PID 24180 with a responsive Sonora window. No phone data or protected files changed. Changes remain local for review.

## Playlist playback and listening pages follow-up, 2026-12-22

- Playlist song rows select on single click and play their original queue position on double-click. The album column is a direct link. Large Home tiles retain album navigation; search results defer their album navigation to permit double-click playback. Playlist selection mode retains its editing behavior.
- Artist play controls fit inside circular shelf and Speed Dial artwork, with separate waveform placement and the correct active play/pause glyph. Replay and Your listening use horizontally scrolling artist shelves and resolve artist portraits; Replay albums also use a horizontal shelf. Replay defaults to the calendar year, with weekday and hourly listening-duration charts, biggest day, album counts and per-song play/time counts. Rust artist rankings use the primary credit as Android does.
- Wrapped is a separate listening view with yearly, last-30-day and lifetime ranges, timed story pages, playback controls, listening calendar, top artist/song/album rankings, poster download, play/shuffle mix and restart. Replay also retains its own story entry point. Genre enrichment and the Android story soundtrack are still outstanding.
- Checked Global in the existing local database read-only: 920 tracks, compared with 99 before the Spotify token and pagination repair. The earlier verified source contained 925 rows. The remaining difference requires source-to-catalogue match reconciliation. Standardized the manual URL sync button to icon and Sync text.
- Workspace Rust tests passed after updating the Replay aggregation regression assertions. The final TypeScript and Vite build passed with the existing bundle-size warning. Protected AudioDsp.kt and Cargo.lock diffs are empty, local handoff remains excluded, and no phone data changes were made.
- Final `cargo build --release -p sonora-launcher --offline --locked` succeeded in 1m 01s. Confirmed that the executable embeds the final Vite JavaScript and stylesheet, then launched the release binary directly. Sonora window was responsive, PID 11616. Desktop interaction testing and live two-device parity still require user-side verification. Changes remain local for this review.

## Full desktop feedback audit and remaining parity implementation, 2026-12-22

- Audited the earlier requirements: Home spacing and filters, Explore and library headers, artist cards and play overlays, dynamic settings width, toast positioning, aluminium dock contrast and 0.5% volume wheel, playlist/album headers and mix artwork, playlist details upload/link and artwork affordance, song-table alignment, newest-first history/likes, scrollable lyrics and comments, artist playback Speed Dial context, and Sync icon/text labels are in the previous desktop passes. Library overview uses Recently played, Playlists, Spotify playlists and Artists, with separate Playlists, Artists, Smart playlists and Spotify tabs.
- Fixed a genuine missing feature: Smart playlists used to show generated mixes instead of Android's saved rule-based playlists. Added a SQLite-persisted rule editor, six Android presets, all/any conditions, source filters, plays/date/artist/liked/download/lossless rules, sorting, limits, live preview, edit/delete, read-only generated details, and playback/Speed Dial reopening. The desktop and Android save their rule definitions locally; cross-device rule definition sync has not been implemented.
- Wrapped now enriches its genre story through the same Apple artist search and exact normalized artist-name matching as Android. Successful genres are cached for 120 days, confirmed misses for 14 days; errors remain retryable. Requests are paced. Added an offline Web Audio version of the Android ambient chord progression, bell melody and fade behavior, mute and playback preference, and a stable story snapshot during listening-history refresh. The previous Wrapped/Replay periods, story pages, charts, poster, shuffle and carousel layout are retained. Story music is silenced during regular playback or a hidden window. The all-time daily calendar centers on the biggest day when it is older than the current twelve-month window.
- Your listening now includes Android-style strongest-first traits and descriptions (including wide listening, skips, finishes, energy and minor keys), the 24-hour chart, new and known artists from listening history, and average songs per session. Engine information is derived from the actual available Rust model and timings. Android-only model smoothness and per-session engine diagnostics still differ.
- Spotify source pagination was previously verified at 925 rows, with the local Global mirror reaching 920 tracks. The remaining rows require catalogue matching. The sync link now records the actual source count and names of unmatched source rows, displays the count and expandable details on the playlist, and retains its existing retry behavior. No guessed matches or nonplayable placeholders are inserted. The new diagnostic fields populate at the next sync (older links remain readable). The match worker returns exact unmatched row positions, including failed workers.
- Playlist selection now uses explicit checked/unchecked row controls including the currently playing song, offers Select all/Clear selection, and serializes track removal so concurrent clicks cannot delete shifted positions. Normal single-click selection/double-click playback and separate album links remain available. Comments reset loading/posting state safely when the song changes and allow new reply threads to expand/collapse with bounded reply input.
- Listen Together now includes the post-creation admission switch, the guest play-now/queue preference, copyable Android-compatible invite link and offline private QR, chat follow-scroll, and microphone state reset when changing sessions. The QR uses a local fixed-version byte encoder and was decoded successfully with the Android dependency ZXing 3.5.4 against a public example invite. Existing signed relay, admission, chat, playback, and voice tests remain applicable. Actual phone/desktop session, microphone, and visual interaction validation still require connected-device testing.
- Ran `cargo test --workspace --offline --locked` successfully, including exact artist genre matching and existing history/playlist and room protocol tests. TypeScript and Vite passed the consolidated frontend build, with the pre-existing Vite chunk warning. Final release build and direct launch recorded below. No new Cargo dependencies; previous user safety and local-review requirements apply.
- The actual TypeScript smart playlist evaluator passed a local fixture for repeated plays within a date window, forgotten favourites (including never-played liked songs), all/any matching, accent-insensitive artist matching, lossless downloads, daily shuffle stability and limits. The Android SDK's `adb devices` returned no connected phones, so no live room or mobile installation was attempted.
- Final release verification: `npm.cmd --prefix launcher run build` passed, `cargo build --release -p sonora-launcher --offline --locked` passed in 1m 31s, and the binary contains the final Vite JavaScript and CSS. Started `target/release/sonora-launcher.exe` directly as PID 12884, with a responsive Sonora window. The running app migrated the Spotify diagnostic columns successfully; a read-only query found Global still has 920 stored tracks, an incomplete revision and no source count recorded yet, which will populate on its next Sync. The full source count was previously verified as 925. Protected DSP and Cargo.lock diffs are empty, modified/new project text has zero em dashes, excluded paths are unstaged, and changes remain local for desktop review.

## Final desktop UI and listening consistency pass, 2026-12-22

- Added shared page headers and purposeful empty states. Library, Spotify, history, Replay, Wrapped, Your listening, radio, podcasts, audiobooks, Offline & Local and Explore/Release Radar now share stable heading, action and section-tab placement. One listening navigation contains Recent, Replay, Wrapped and Your listening. Media pages no longer repeat their title or move the navigation between pages. Podcasts have actual discovery searches; episode and audiobook rows no longer show nonfunctional music-only likes or artist links. Radio icons fall back to a centered themed symbol when unavailable or broken.
- Replay follows the Android section order, with a calendar period, measured minutes headline, plays/songs/artists/albums, a Replay playback/story card, ranked top songs with show-more, horizontal artists/albums, hour and weekday charts, biggest day and days listening, followed by the annual Wrapped banner. Wrapped has its own cover-wall story introduction and immersive in-page story, including story music/periods/genre/rankings/poster. It no longer repeats Replay's statistics dashboard. Your listening uses a responsive four-column figures grid that reduces to two in narrow layouts. All listening pages expose actual linked-history status and last successful contact.
- Refined brushed-metal collection headers with smaller responsive artwork, visible artwork-tinted graphite background, quieter borders and compact aligned actions. Standardized metal surface/hover/focus contrast, refined display type, responsive card spacing, keyboard-only focus outlines, and reduced-motion-aware navigation and panel transitions. Main content cannot spill horizontally when the sidebar or right panel changes size. Account popover has animated opening/closing and consistently aligned service actions.
- Added the Listen Together button directly before the queue control in the desktop title bar. Both open the same responsive, animated right-side panel. The room UI uses a Host/Join segment, compact name/code fields, app-theme switches, room management, QR and chat/voice controls. Existing room sessions remain owned by the App; closing the pane does not leave a room. Queue/History/Lyrics/Chat retain their own tabs, with matching empty states and a fade when panel content changes.
- Spotify Created & Liked now excludes generated Blend and Mix folders and named personalized Spotify mixes; the existing database had 31 root playlists, 7 BLENDS and 7 MIX, so the filter no longer includes all 45. Corrected literal question-mark separators in release and listening metadata.
- The desktop history DB already contains synced phone listening. A read-only check found 1,003 plays, of which 198 are linked-device plays totaling 22,385,228 ms of listening. Combined measured time was 88,770,443 ms. Replay now sums measured durations, matching Android History.replay, and Wrapped uses the stored duration or three-minute fallback for untimed plays, matching Android Wrapped. Account-history approximations are tagged going forward, and linked actual plays replace those duplicate approximations without re-exporting imported device history. Existing untagged legacy rows remain intact. The encrypted history sync and streak calculation continue to use merged history, and the existing Android pairing is needed for current bidirectional totals. A regression verifies measured and estimated totals plus linked/account echo replacement.
- `cargo test --workspace --offline --locked` passed, including the new history regressions. First frontend build passed; final build/direct launcher verification will be recorded below. No new dependencies or changes to the protected AudioDsp.kt were needed. Desktop work remains local for review.
- Final `npm.cmd --prefix launcher run build` and `cargo build --release -p sonora-launcher --offline --locked` passed (release 1m 39s). Verified the embedded final JavaScript and CSS and launched the executable directly, PID 24664, responsive Sonora window. Verified the new `from_account` column migrated in the live library without clearing existing data. After launch there were 1,004 plays and 198 linked-device plays. Local measured time totaled 88,869,086 ms, including 22,385,228 ms from linked devices. `adb devices` returned no phone, so a fresh bidirectional device comparison remains unverified. The environment did not expose automated UI capture; visual and interaction review remains pending. Modified project files contain zero em dashes; DSP and Cargo.lock diffs are empty and excluded paths remain unstaged.

## Prism Silver finishing pass, 2026-12-22

- Applied the five supplied Prism Silver gradient stops to the desktop brand, graphite logo tile, website/favicon, web app SVG and Windows icon assets. Saved the transparent source as `sonora-prism-silver.svg`. The default Android adaptive icon uses the same stops and graphite background. Explicit gold, neon, pearl and system monochrome variants retain their selected appearance and contrast.
- The desktop Home greeting is smaller and more compact. Speed Dial stays in place; circular artwork uses centered cropping and restrained hover expansion. Playlist cards use tighter spacing and single-line titles with full hover labels. The background arcs are quieter, inactive navigation is lighter, and selected surfaces, search, controls and playback dock share a translucent Prism Silver gradient.
- Library and Home playlist shelves now render signed-in YouTube Music playlists along with local contents. The Spotify overview and Created & Liked tab share the same regular-playlist filter, excluding generated Blend/Mix folders and named personalized mixes. Empty shared shelves hide their headings and actions; the empty library and Home playlist pages show the shared empty state instead. Shelf scroll bounds update when the content width changes.
- Lyrics use provider word timestamps where available and line-level highlighting when they are not, with no invented word-level times. Improved clock interpolation for playback speed, exact line-start selection, gap handling, seek offset, container-local follow scrolling, depth, controlled blur and glow. The offset controls stay visible outside the scrolling lyrics. Fullscreen playback has a graphite and artwork-lit stage, updated cover and transport layout, responsive lyric/queue panel and cinema/video surfaces while preserving playback and media controls.
- `cargo test --workspace --offline --locked` passed. Final `npm.cmd --prefix launcher run build` passed, with the existing Vite chunk-size warning. `:app:assembleDebug --offline` passed, including the updated vector resources. Validated the playlist filter fixtures, empty shelf handling, all SVG gradient stops, and the regenerated ICO dimensions. Web app dependency installation is absent in this checkout, so its component build was not run. The release build and direct launch will be recorded below. No phone installation in this branding pass, no protected DSP or Cargo.lock changes. All work remains local for review.
- Final `cargo build --release -p sonora-launcher --offline --locked` passed in 1m 09s. Verified the release binary embeds the exact final Vite JS and CSS by decompressing Tauri's generated Brotli assets and comparing their bytes. Opened `target/release/sonora-launcher.exe` directly, PID 10368, with a responsive Sonora playback window. `adb devices` reported no connected phone. Live visual review of the desktop fullscreen and signed-in library remains pending because no automated GUI capture/control tool was available.

## Spotify matcher precision audit, 2026-12-22

- Inspected the saved unmatched diagnostics and read the live Spotify source rows through the normal protected account session, after the user explicitly approved sending missing title, artist and album metadata to YouTube Music search. Source/mirror counts were FNF 45/40, Game 401/399, Global 925/920, Hindi 216/215, Hindi Lite 3/0 (the sync link refers to a missing local playlist), Spotify Liked Songs 5/5, ANI 169/164, Mood 244/236, OST 183/163 and Songs 59/58. The audit did not change playlists. Source and candidate metadata are saved locally in `kuberbassi/spotify-match-source-audit.json` and `kuberbassi/spotify-match-candidate-audit.json`.
- The live song search audit found verified candidate metadata for the three Hindi Lite tracks. It also exposed a false same-title/duration match for Kanaria's Rendezvous by another performer, a 62-second edition of the 90-second Anthem of a Quirky Hipster and a 321-second edition of the 249-second Stereo Love. All are rejected by the stronger evidence checks. Other missing tracks require video or exact release lookup; the user explicitly authorized this, but the automatic approval service hit its usage limit, so the second live audit could not run. Temporary diagnostics were removed from project code.
- Improved the shared matcher with version-aware track/album precedence, annotation and acronym normalization, soundtrack part safeguards, stricter artist and ambiguity checks, Japanese credit separators, and search fallbacks using alternate titles, exact album name, artist and original video. Odesli candidates no longer receive fabricated source-side ISRC, album or duration evidence. Added eight regressions informed by real misses; the first focused test run passed. Final workspace test verification is pending. The current playlist mirrors remain intact for the next Sync.
- Final matcher workspace test passed and the user-requested checkpoint was committed and pushed to `origin/main` as `4b5d4927`. Local audit and handoff files, `.vscode`, Cargo.lock and AudioDsp.kt were excluded.

## Mobile-inspired desktop playback refinement, 2026-12-22

- Began after the requested checkpoint push. Desktop now uses Android's exact Outfit variable font. Shared control sizes, input focus, card shapes, restrained frosted panels and hidden scrollbars were refined. Queue and history rows select on single click and play on double-click or Enter, including the fullscreen queue. The close-to-tray setting explicitly describes background playback, and disabling it exits Sonora on window close.
- Rebuilt fullscreen into a split Now Playing layout, an artwork-and-title TV layout when lyrics are off, a centered cinematic lyric view and video playback, all above the same Prism Silver transport capsule. The stage uses its available height and the dock reserves space so controls remain visible. Added reduced-motion-aware entry/exit animation and consistent volume wheel/keyboard stepping and decimal readouts.
- Restored smooth letter-level lyric sweeps: exact provider syllable timing and spacing when available, a timed visual sweep over each line's published span otherwise. Removed manual timing offset controls. Active lyrics glow, distance-based blur uses the mobile depth behavior, manual scrolling temporarily removes blur and Follow lyrics restores tracking. Memoized line rendering and limited clock updates to visible playback.
- Artwork choice now uses a shared recording-level cache independent of requested resolution. Verified covers resolve before appearing, requests coalesce and use a four-request concurrency cap, lazy intersection loading and bounded caches. Collection details retain the opening card's artwork; generated mix branding stays at upper left. Existing playlists remain unchanged.
- The second, user-authorized video and album audit succeeded after the approval service recovered. Across 49 distinct missing recordings from the named and additional playlists, the matcher accepted 11 candidates, including On The Knife, all three Hindi Lite songs, two Mood entries, four OST tracks and Astronomia. The FNF catalogue also exposed close-duration soundtrack uploads for Hazy River (Title Music) and Headache (Anniversary Mix), so the subsequent matcher rule requires specific album cues, exact track/version words and duration within two seconds, and rejects gameplay/teasers. Added a focused regression for this pattern. Remaining uncertain recordings are deliberately unmatched. Live audit JSON stays local only; no diagnostic code or credentials are included in project code. No playlist content was replaced during the audit.
- Final frontend build passed; the full Rust test and release build are being verified. This follow-up is local for review after the earlier push.
- Final workspace Rust test passed, including all nine matcher precision regressions. Final frontend build passed after the queue hover alignment and lyric render optimization. Local checks verified exact provider syllable spacing/timing, line-only sweep bounds, 15 repeated artwork requests coalescing to one, and maximum four concurrent artwork lookups. The desktop bundled Outfit font bytes match Android exactly. Final offline locked release build passed, and the new Vite JS/CSS were confirmed byte-for-byte in the executable by decompressing the generated Tauri assets. Launched the release directly as PID 9600 with responsive Sonora window. Android JNI rebuilding is in progress. No GUI control/capture capability was available for interactive screenshot verification; the desktop remains open for review.
- The last corroborated soundtrack rule was committed separately and pushed to `origin/main` as `6ec0f1b1`, keeping the desktop interface follow-up local for review. Rebuilt Android `libsonora_core.so` for arm64-v8a, armeabi-v7a and x86_64 using offline locked Cargo. Android APK packaging is running. The phone was disconnected on the last ADB check.
- `:app:assembleDebug --offline --console=plain` passed in 32 seconds. Verified byte-identical JNI libraries for all three rebuilt ABIs inside `app/build/outputs/apk/debug/app-debug.apk`. ADB listed no devices at completion, so no install was attempted. The latest desktop executable remains running and responsive. Verified zero em dashes in changed project text and empty protected DSP, Cargo.lock and staged diffs. Matcher checkpoint and follow-up are pushed; the new UI pass remains local for the user to review.

## Monolith Decomposition Batch 3 & ConnectSessionTest Flake Fix, 2026-12-27 23:01 +0530

- Split 3 remaining Rust monoliths so every `.rs` file across all 10 crates is now under ~`1,550` lines:
  - `crates/sonora-ytm/src/social.rs` (`2,100` -> `1,075` lines) + `crates/sonora-ytm/src/social/extras.rs` (`1,030` lines).
  - `crates/sonora-core/src/ffi.rs` (`1,984` -> `1,441` lines) + `crates/sonora-core/src/ffi/args.rs` (`322` lines) + `crates/sonora-core/src/ffi/exports.rs` (`227` lines).
  - `crates/sonora-core/src/runtime.rs` (`1,905` -> `1,158` lines) + `crates/sonora-core/src/runtime/media.rs` (`751` lines).
- Extracted 6 more desktop view modules under `launcher/src/components/views/`, dropping `launcher/src/App.tsx` from `8,724` (originally) -> `6,407` total lines (`6,205` non-blank) and removing 14 unused imports plus the duplicate local `DialItem` type:
  - `library.tsx` (`444`), `browse.tsx` (`351`), `artist.tsx` (`420`), `spotify.tsx` (`378`), `playlist.tsx` (`816`), `home.tsx` (`1,086`).
- Fixed the `ConnectSessionTest > aPausedDeviceStartingConnectAgainDoesntTakeTheMusicBack` timing flake in `core/src/test/java/com/sonora/data/connect/ConnectSessionTest.kt` by replacing `Thread.sleep(50)` with `eventually("a sees b paused") { ... }`.
- Updated `docs/quality.md` with the completed splits and the remaining non-Rust monolith inventory (`App.tsx`, `PlaybackService.kt`, `PlayerScreen.kt`, `StreamResolver.kt`, `SettingsScreen.kt`, `InnertubeParser.kt`, `Innertube.kt`, `RustCore.kt`).
- Verification:
  - `cargo test -p sonora-ytm -p sonora-core --offline`: `69/69` (`1` ignored) and `73/73` passed, `0` warnings.
  - `cargo build -p sonora-core --offline`: succeeded (`dev` host `sonora_core.dll` rebuilt in `1.82s`).
  - `.\gradlew.bat :core:testDebugUnitTest --tests com.sonora.data.connect.ConnectSessionTest --offline --no-daemon --console=plain`: `39/39` passed (`0` failed, `0` skipped, `11.013s`).
  - `npm --prefix launcher run build`: passed (`tsc --noEmit` `0` errors, `vite build` `0` chunk warnings, `index-Cqc3tIAY.js` `425.81 kB` / `123.95 kB` gzip).
  - `npm --prefix launcher test`: `15/15` contract tests passed.
- Protected paths (`AudioDsp.kt`, `Cargo.lock`) clean. Zero em dashes and zero trailing EOF blank lines in new/modified files. Pushing to `origin/main` only (`origin/release` remains at `9a183e06` to avoid triggering a release build).

## Monolith Decomposition Batch 4 & Web Security Patches, 2026-12-27 23:45 +0530

- Desktop `launcher/src/App.tsx` reduced from `6,407` -> `5,032` lines (`8,724` originally, `-3,692` lines total):
  - Extracted shell/dock/overlays: `components/TopBar.tsx` (`239`), `components/Sidebar.tsx` (`135`), `components/PlayerDock.tsx` (`441`), `components/AppOverlays.tsx` (`839`).
  - Extracted domain hooks: `hooks/useAppEvents.ts` (`207`), `hooks/useShortcuts.ts` (`452`), `hooks/useConnectSync.ts` (`321`).
  - Added `updateCfgRef` inside `App.tsx` so `useShortcuts` avoids TDZ references while staying mounted once without per-tick listener churn.
  - Updated `launcher/src/contract.test.mjs` to assert moved safeguards inside `TopBar.tsx` and `useShortcuts.ts` alongside `App.tsx` (zero weakened assertions).
- Android monolith splits:
  - `app/src/main/java/com/sonora/ui/settings/SettingsScreen.kt` (`2,415` -> `1,845` lines) -> `SettingsHelpers.kt` (`165`) + `SettingsDialogs.kt` (`525`, `SettingsDialogState` holder + ~35 dialogs).
  - `app/src/main/java/com/sonora/ui/player/PlayerScreen.kt` (`2,677` -> `2,557` lines) -> `PlayerState.kt` (`123`).
  - `core/src/main/java/com/sonora/playback/PlaybackService.kt` (`3,920` -> `3,871` lines) -> `PlaybackDiscord.kt` (`50`).
- `web/` Dependabot security updates (non-breaking minor/patch updates via `pnpm@12.11.2 --lockfile-only --ignore-scripts`; supply-chain policies passed on 537 entries):
  - `web/app/package.json`: `vite` `^8.3.4` -> `^8.3.7` (`8.4.6` locked), `happy-dom` `^21.0.1` -> `^21.0.4` (`21.0.4` locked), `react-router` `^8.4.0` -> `^8.5.1` (`8.5.5` locked).
  - `web/desktop/package.json`: `vite` `^8.3.4` -> `^8.3.7`.
  - `web/pnpm-workspace.yaml` scoped overrides: `css-what@^8.0.0` (`8.1.0` locked), `domutils@^4.0.0` (`4.1.2` locked), `semver@^7.0.0` (`7.8.6` locked), `ws@^8.0.0` (`8.23.4` locked).
  - Note: `web/` `node_modules` are not installed locally, so `web/` builds/tests remain unverified. Major-version transitive alerts (`tar@7.5.24`, `minimatch@9.0.9`/`10.2.6` under `electron-builder`/`@electron/universal`/`node-gyp`, and `domutils@3.2.2` under `htmlparser2@10.1.0`) were intentionally left un-forced to avoid blind breaking changes.
- Wave 7 check: `adb devices` returned no connected Android device, so `StreamResolver.kt`, `InnertubeParser.kt`, and `Innertube.kt` remain active until live on-device PoToken verification can run.
- Verification:
  - `npm --prefix launcher run build`: passed (`tsc --noEmit` `0` errors, `vite build` `0` chunk warnings, `index-Df6LH3ej.js` `434.08 kB` / `127.74 kB` gzip).
  - `npm --prefix launcher test`: `15/15` passed.
  - `.\gradlew.bat :app:compileDebugKotlin --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 22s` (`0` errors; `0` warnings in modified/added files except 2 pre-existing warnings in `PlayerScreen.kt:213`).
  - `npx --yes pnpm@12.11.2 --dir web install --lockfile-only --ignore-scripts`: passed in `5s` (`537` lockfile entries verified).
- Protected paths (`AudioDsp.kt`, `Cargo.lock`) untouched. Zero em dashes added. Pushing to `origin/main` only (`origin/release` remains untouched).

## Batch 5: App.tsx Hooks, SettingsAppearance Split, Dependabot Rescan & Physical Phone Check, 2026-12-28 00:11 +0530

- Desktop `launcher/src/App.tsx` reduced from `5,032` -> `4,431` lines (`-4,293` from original `8,724`):
  - Extracted `launcher/src/hooks/useAudioBridge.ts` (WebAudio engine init + config sync) and `launcher/src/hooks/useLibraryActions.ts` (artist/mix/playlist/Spotify/browse/search/download actions).
  - Kept shared `lastHeardPosition`, `lastSkipCheckRef`, and hoisted `liveReconnectTimerRef` in `App.tsx`.
- Android `app/src/main/java/com/sonora/ui/settings/SettingsScreen.kt` reduced from `1,845` -> `1,362` lines (now under `1,500`; `-1,053` from original `2,415`) by extracting `SettingsAppearance.kt` (`557` lines).
- **Physical Android device check (read-only `adb`, no installs/data changes/test runners):**
  - Device: `CPH2707` (`OP6131L1`, Android `17`, `arm64-v8a`, `3C15B4007BH00000`).
  - Installed package: `com.sonora` `versionName=0.5.1`, `versionCode=5001` (`minSdk=26`, `targetSdk=36`), installed `2026-12-27 02:08:49`.
  - Signing certificate pin **verified on device**: `5F8470FA7EE60FAE0728C610DAEC0527B9EAF5F3EF4C87B51D14329387E41A29` (`SHA384withRSA`, short `26630a25`) matches `SONORA_KEYSTORE_SHA256` exactly.
  - Launched `com.sonora` (`PID 26102`): `libquickjs.so` loaded cleanly from `base.apk!/lib/arm64-v8a/`, Connect relay `Ping`/`Pong` active, zero `ERROR`/`FATAL`/`Exception` entries.
  - `PoTokenWebView` verified live on Android 17: `supported=true, badImpl=false`, BotGuard challenge completed in ~`0.88s`, integrity token expires in `43200s`, streaming PoToken (`529B`) and player PoToken (`87B`) generated cleanly (warning logged that sizes fall outside expected `110-128` range). Raw BotGuard response was NOT persisted to docs.
  - Wave 7 assessment: do not retire `StreamResolver.kt`/`Innertube.kt`/`InnertubeParser.kt` yet; next step is bridging Android `PoTokenWebView` token minting into `sonora-ytm::stream` (shadow mode first) and verifying live PoToken-gated playback through RustCore.
- **Dependabot rescan after `33e564a9`:** open alerts dropped `39` -> `30` (**0 critical**; `vite`, `happy-dom`, `react-router`, `css-what`, `semver`, `ws` cleared). Remaining: `domutils` (`6`: `2` high, `4` medium), `minimatch` (`2` medium), `tar` (`22`: `21` high, `1` medium) under `web/pnpm-lock.yaml`.
- Verification:
  - `npm --prefix launcher run build`: passed (`tsc --noEmit` `0` errors, `vite build` `0` chunk warnings, `index-DAtvKvs3.js` `437.11 kB` / `129.51 kB` gzip).
  - `npm --prefix launcher test`: `15/15` passed.
  - `.\gradlew.bat :app:compileDebugKotlin --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 40s` (`0` errors, `0` warnings).
- Protected paths (`AudioDsp.kt`, `Cargo.lock`) untouched. Zero em dashes added. Pushing to `origin/main` only.

## Batch 6: Wave 7 Opt-In Android PoToken Bridge & App.tsx Under 4k Lines, 2026-12-28 00:19 +0530

- **Wave 7 opt-in PoToken bridge (default `StreamResolver.kt` path untouched):**
  - `crates/sonora-ytm/src/stream.rs`: added `PoTokenBundle`, `apply_potoken_to_payload`, `attach_stream_po_token`, and `resolve_stream_with_potoken` (existing `resolve_stream_with_quality` delegates with `None`, preserving desktop behavior); re-exported from `crates/sonora-ytm/src/lib.rs`.
  - Added 2 unit tests in `crates/sonora-ytm/src/stream/tests.rs` (`apply_potoken_to_payload_sets_non_empty_token_only`, `attach_stream_po_token_appends_without_duplicating`).
  - `crates/sonora-core/src/runtime.rs`, `ffi/args.rs`, `ffi.rs`: added `resolve_stream_with_potoken` and `"resolve_stream_potoken"` FFI action (`StreamPoTokenArg`).
  - `core/src/main/java/com/sonora/core/RustCore.kt`: added `resolveStreamWithPoToken(...)` wired to `"resolve_stream_potoken"`.
- **Desktop `App.tsx` reduced `4,431` -> `3,977` lines (`-4,747` from original `8,724`, `-54.4%`):**
  - Extracted `launcher/src/hooks/useTrackLoader.ts` (`441` lines) and `launcher/src/hooks/useNativeAudioPoll.ts` (`433` lines).
  - Hoisted `reportCompletedListenRef` and removed 5 unused imports in `App.tsx`.
- Fixed the `useAudioBridge.ts` / `useLibraryActions.ts` line-count typo in `docs/quality.md` (`437`/`405` -> `552`/`502`).
- Verification:
  - `cargo test -p sonora-ytm -p sonora-core --offline`: `71/71` (`1` ignored) and `73/73` passed, `0` warnings; `Cargo.lock` restored clean.
  - `.\gradlew.bat :core:compileDebugKotlin --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 40s` (`0` errors; 1 pre-existing warning at `RustCore.kt:1355`).
  - `npm --prefix launcher run build`: passed (`tsc --noEmit` `0` errors, `vite build` `0` chunk warnings, `index-Bymzpb8B.js` `440.52 kB` / `130.28 kB` gzip).
  - `npm --prefix launcher test`: `15/15` passed.
- Protected paths (`AudioDsp.kt`, `Cargo.lock`) clean. Zero em dashes added. Pushing to `origin/main` only.

## Batch 7: Side-by-Side `com.sonora.debug` Install & Live `Wave7PoTokenShadow` Verification, 2026-12-28 00:30 +0530

- **Side-by-side debug app isolation:**
  - `app/build.gradle.kts`: added `debug { applicationIdSuffix = ".debug" }` so debug APKs install as `com.sonora.debug` without touching or replacing production `com.sonora` (both `ArtworkProvider` and `FileProvider` already use `${applicationId}` / `${context.packageName}`).
  - `app/src/debug/res/values/strings.xml`: labeled debug installs `"Sonora Debug"`.
- **Debug-only Wave 7 PoToken shadow probe:**
  - `core/src/main/java/com/sonora/data/innertube/InnerTubeXResolver.kt`: added `shadowResolveViaRustCore(...)` guarded by `BuildConfig.DEBUG` and deduplicated per `lastShadowVideoId`. Dispatches asynchronously on `Dispatchers.IO` after `PoTokenGenerator.getWebClientPoToken(...)` returns tokens; logs metadata only (no raw tokens or URLs) and never alters playback.
- **Physical-device build & verification (`CPH2707`, Android 17, `arm64-v8a`):**
  - Rebuilt `arm64-v8a` `libsonora_core.so` (`15,891,544` B) offline with NDK `27.2.12479018` (`-Wl,-z,max-page-size=16384`; `56.69s`; `Cargo.lock` restored clean).
  - Built `app/build/outputs/apk/debug/app-debug.apk` (`:app:assembleDebug --offline`: `BUILD SUCCESSFUL in 2m 24s`). Verified via `aapt2 dump badging`: `package='com.sonora.debug'`, `application-label:'Sonora Debug'`, embedded `lib/arm64-v8a/libsonora_core.so` matches `15,891,544` B byte-size exactly.
  - Installed side-by-side (`adb install -r`): `pm list packages com.sonora` shows both `com.sonora.debug` and `com.sonora`. Confirmed production `com.sonora` remains untouched (`versionName=0.5.1`, `lastUpdateTime=2026-12-27 02:08:49`, `Fingerprint:5F8470FA7EE60FAE0728C610DAEC0527B9EAF5F3EF4C87B51D14329387E41A29`).
  - Launched `com.sonora.debug` (`PID 2456`):
    - `Wave7PoTokenShadow: OK id=dQw4w9WgXcQ ms=1188 source=AAC · 130 kbps kbps=130 mime=audio/mp4 hasPot=true`
    - Comparison: `InnerTubeX` took `8,467ms` to prewarm (`9,108ms` total) and logged `EjsChallengeSolver: EJS request kind=sig failed`.
    - Zero crashes, zero `FATAL`/`AndroidRuntime` errors. Raw BotGuard response was NOT saved to any file.
- Next for Wave 7: test sustained playback (normal tracks, live HLS, skips, backgrounding) inside `Sonora Debug` before flipping an opt-in playback switch or retiring `StreamResolver.kt`/`Innertube.kt`/`InnertubeParser.kt`.
- Protected paths (`AudioDsp.kt`, `Cargo.lock`, `core/src/main/jniLibs/`) clean/unstaged. Zero em dashes added. Pushing to `origin/main` only.

## Batch 8: Live `CPH2707` Playback Log Check & Queue/Room Hook Extraction, 2026-12-28 00:43 +0530

- **Live dual-app playback check on `CPH2707` (read-only `adb`):**
  - `com.sonora.debug` (`PID 2456`): `PLAYING(3)`, `Boom Shaka` by `KR$NA & Dhanda Nyoliwala` (`position=23874`, `buffered=48621`, `error=null`).
  - `com.sonora` (`PID 26102`): untouched and running side-by-side, showing live Connect playback from `ZENBOOK-KUBERB` (`Sitting in a Café`, `PLAYING(3)`, `position=90364`).
  - **Wave 7 PoToken shadow vs `InnerTubeX` on live track `cL0KKSPjZf8`:**
    - `Wave7PoTokenShadow: OK id=cL0KKSPjZf8 ms=490 source=AAC · 130 kbps kbps=130 mime=audio/mp4 hasPot=true`
    - `InnerTubeX`: tried `VISIONOS` -> `WEB_REMIX` (SABR skipped) -> `WEB_EMBEDDED_PLAYER` (unavailable) -> `TVHTML5_SIMPLY` (PoToken `101ms`) -> `EjsChallengeSolver` failed (`kind=sig failed`, `kind=n failed`, `solved=0`, `9,780ms`), then fell back to `StreamResolver.kt` (`ANDROID_VR`).
    - Earlier track `EhPSaaMx-3s` was served by `InnerTubeX` via `VISIONOS` at `148 kbps` (`306ms`). Zero crashes/`FATAL`/`AndroidRuntime` errors. (Note: `MusicBrainz answered 503` appeared once for `AlbumCovers`.)
- **Desktop `App.tsx` reduced `3,977` -> `3,538` lines (`-5,186` / `-59.4%` from original `8,724`):**
  - Extracted `launcher/src/hooks/useQueueActions.ts` (`709` lines) and `launcher/src/hooks/useTogetherRoom.ts` (`224` lines); removed unused imports (`RoomCode`, `roomIdentity`, `RoomSession` value, `connectTrack`, `fromRoomTrack`, `toRoomTrack`).
- Verification:
  - `npm --prefix launcher run build`: passed (`tsc --noEmit` `0` errors, `vite build` `0` chunk warnings, `index-CwLp5ygE.js` `443.48 kB` / `131.06 kB` gzip).
  - `npm --prefix launcher test`: `15/15` passed.
- Protected paths (`AudioDsp.kt`, `Cargo.lock`) clean. Zero em dashes added. Pushing to `origin/main` only.

## Batch 9: Debug-Only `RustCore`-First Playback Path Verified on `CPH2707`, 2026-12-28 01:11 +0530

- **Debug-only `RustCore`-first stream resolution (production `release` APKs unchanged):**
  - `core/src/main/java/com/sonora/data/innertube/InnerTubeXResolver.kt`: added `internal suspend fun mintPoTokenForRust(videoId)` (2.5s timeout against existing warmed `PoTokenGenerator`).
  - `core/src/main/java/com/sonora/data/innertube/StreamResolver.kt`: added bounded LRU `rustHeaders` (`max 48`), checked `rustHeaders[url]` in `mediaHeadersFor(url)`, and added `rustCoreStream(videoId)` gated on `BuildConfig.DEBUG`. Caches `loudnessDb`, records `sourceEngines[videoId] = "RustCore ($source)"`, logs metadata only (`Wave7RustPlay`), and falls straight back to `InnerTubeX` / `own` / `NewPipe` on any error.
- **Physical-device build & verification (`CPH2707`, Android 17, `arm64-v8a`):**
  - `.\gradlew.bat :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 2m 24s` (`0` errors; 3 pre-existing warnings in `StreamResolver.kt`).
  - Verified `package='com.sonora.debug'` via `aapt2 dump badging` before `adb install -r` (**Success**).
  - Confirmed production `com.sonora` remains untouched (`versionName=0.5.1`, `lastUpdateTime=2026-12-27 02:08:49`, `Fingerprint:5F8470FA7EE60FAE0728C610DAEC0527B9EAF5F3EF4C87B51D14329387E41A29`).
  - Launched `com.sonora.debug` (`PID 372`):
    - `Wave7RustPlay: SERVED id=-IrHSWo-MIY ms=3019 source=OPUS · 160 kbps kbps=160 mime=audio/webm hasPot=true isLive=false` (cold BotGuard WebView spin-up accounted for ~`2s` inside that first resolve).
    - `Wave7PoTokenShadow: OK id=dQw4w9WgXcQ ms=984 source=AAC · 130 kbps kbps=130 mime=audio/mp4 hasPot=true`.
    - Zero crashes, zero `FATAL`/`AndroidRuntime` errors.
- Next for Wave 7: play/seek/skip multiple tracks and live HLS inside **Sonora Debug** to verify audible stability, seeking, backgrounding, and warm latency before considering a release opt-in or retiring `StreamResolver.kt`/`Innertube.kt`/`InnertubeParser.kt`.
- Protected paths (`AudioDsp.kt`, `Cargo.lock`, `core/src/main/jniLibs/`) clean/unstaged. Zero em dashes added. Pushing to `origin/main` only.

## Batch 10: Live HLS Station Fix, Android `probe` + `RustCore` Stand-Down, and PoToken Scoping Verified on `CPH2707`, 2026-12-28 02:13 +0530

- **Root causes caught live on `com.sonora.debug` (`PID 372`) before this fix:**
  - `The Romantic Station by Bruno Mars` (`4J41KdZ3JR8`): `Wave7RustPlay` returned `AAC · 144 kbps` (`isLive=false`) because `request_player_client` never checked `videoDetails.isLive` / `streamingData.hlsManifestUrl`; Android had `allowHls = false` and only wired `MimeTypes.APPLICATION_M3U8` for `Radio.isRadio(...)`, so ExoPlayer hit `ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED` and stayed stuck at `BUFFERING(6)`.
  - `NYykWiNgKlk`, `OEo9mz8pljQ`, `mXpvbLDEVgQ`, and `-IrHSWo-MIY`: `rustCoreStream` skipped Android `OkHttp` `probe(url)` and `onPlaybackRefused` never stood down `RustCore` URLs, causing instant `403` retry loops (`ANDROID_VR refused a URL it had already served; standing it down` plus repeated `PoTokenWebView` 87-byte warnings and `NativeAlloc` GC churn).
- **Changes implemented:**
  - `crates/sonora-ytm/src/stream/select.rs`: added `is_live_player_response` and `pick_live_hls_stream` (handles `isLive: true` and `isLiveContent: true` with `lengthSeconds == 0`; excludes archived VODs and non-HTTPS URLs).
  - `crates/sonora-ytm/src/stream.rs`: wired `is_live_player_response` / `pick_live_hls_stream` into `request_player_client`, added `verify_hls_manifest_playable` (`#EXTM3U` GET without `Range` header), and stopped forwarding `WEB_BOTGUARD` `poToken` onto non-web device clients (`STREAM_CLIENTS`).
  - `crates/sonora-ytm/src/stream/tests.rs`: added `pick_live_hls_stream_detects_live_and_ignores_vod_archives`.
  - `core/src/main/java/com/sonora/data/innertube/StreamResolver.kt`: replaced `rustHeaders` with `rustMinted` (`RustMinted(videoId, headers, isLive)`), added `rustStandDownUntil`, `liveStreams`, `hlsHeaders`, `isLiveStream`, `hlsHeadersFor`, `probeHls`, and `onPlaybackRefused` stand-down for `RustCore` URLs; `rustCoreStream` now passes `visitorData` without Web PoToken and probes on Android `OkHttp` before returning; `innerTubeXStream` uses `probeHls` for HLS streams.
  - `core/src/main/java/com/sonora/data/innertube/InnerTubeXResolver.kt`: set `allowHls = true` for audio `extract()` and removed now-unused `mintPoTokenForRust`.
  - `core/src/main/java/com/sonora/playback/SongSources.kt`: added `liveHlsFor(videoId)` bypassing `CacheDataSource`, `ChunkedDataSource`, and add-on wrappers while carrying HLS client headers onto child playlist/segment requests.
  - `core/src/main/java/com/sonora/playback/PlaybackService.kt`: routed `MimeTypes.APPLICATION_M3U8` and `StreamResolver.isLiveStream(id)` directly to `HlsMediaSource.Factory(songSources.liveHlsFor(id))` (bypassing `StartupSelection`), and switched cold `ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED` live items to `APPLICATION_M3U8` after clearing any stale cache entry.
- **Verification (local + physical `CPH2707`, Android 17, `arm64-v8a`):**
  - `cargo test -p sonora-ytm --offline`: `72 passed; 0 failed; 1 ignored` (`Cargo.lock` restored).
  - NDK `27.2.12479018` offline `arm64-v8a` build (`-Wl,-z,max-page-size=16384`): `15,892,488` B (`Cargo.lock` restored).
  - `.\gradlew.bat :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 2m 46s` (`119,913,185` B APK; verified `package='com.sonora.debug'` and matching `lib/arm64-v8a/libsonora_core.so` size `15,892,488` B).
  - Installed `app-debug.apk` via `adb install -r` (**Success**); production `com.sonora` verified untouched (`lastUpdateTime=2026-12-27 02:08:49`), `com.sonora.debug` updated to `2026-12-28 02:11:50`.
  - Live `CPH2707` run (`PID 25325`):
    - `Wave7RustPlay: SERVED id=4J41KdZ3JR8 ms=998 source=LIVE · HLS kbps=128 mime=application/vnd.apple.mpegurl hasPot=false isLive=true`.
    - `InnerTubeX` also selected HLS (`VISIONOS_0_1__nopo`, `InnerTubeX served 4J41KdZ3JR8 via VISIONOS at 0 kbps (HLS)`).
    - `media_session`: `The Romantic Station by Bruno Mars` reached **`state=PLAYING(3), error=null`**, `AudioTrack start(4094)` active, zero `ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED` / `403` retry loops / crashes.
    - Confirmed `probe(url)` caught Rust `STREAM_CLIENTS` rejections cleanly in `255-834ms` (`ufCaQrNCUC4`, `64eIRd5SgZg`, `RmHf-AD1_1k`, `VIHFZEYGA3g`, `kPa7bsKwL-c` -> `reason=probe_REFUSED`), handing straight off to `InnerTubeX` (`VISIONOS`).
- **Next follow-ups:**
  - Add `VISIONOS` (`0.1`, no PoToken) to Rust `STREAM_CLIENTS` and compare Rust's `256 KB` probe vs Android's `2 MB` OkHttp probe so `RustCore` serves non-live tracks without falling back to `InnerTubeX`.
  - Skip `findUpgrade` / `StartupSelection` external lookups for `StreamResolver.isLiveStream(videoId)` so live HLS streams never trigger an extra `innerTubeXStream` lookup on play.
  - Not committed or pushed yet (local working tree only). Protected paths (`AudioDsp.kt`, `Cargo.lock`) untouched. Zero em dashes added.

## Batch 11: `VISIONOS 0.1` Added to Rust `STREAM_CLIENTS`, `2 MB` Head Probe, and Live HLS Segment Refusal/Upgrade Fixes, 2026-12-28 02:21 +0530

- **Root causes proven against live YouTube endpoints and `CPH2707` logs (`PID 25325`):**
  - `31crA53Dgu0` (`ANDROID_VR`): returned `HTTP 206` for `bytes=0-262143` (256 KB) but `HTTP 403` for `bytes=0-2097151` (2 MB) and `bytes=1048576-1052671` (past 1 MB). `VISIONOS 0.1` (`osName: VISION_OS`, `osVersion: 1.3`, `deviceModel: RealityDevice14,1`, `clientId: 101`) returned `HTTP 206` across `0-262143`, `0-2097151`, `1048576-1052671`, and `2097152-3631483`.
  - `4J41KdZ3JR8` (live HLS): `ANDROID_VR` returned muxed video variants only (no `#EXT-X-MEDIA` audio-only groups), whereas `VISIONOS 0.1` returned audio-only `#EXT-X-MEDIA` `GROUP=233` & `234` with `HTTP 200` on `seg0` and `seglast`. On `PID 25325`, `HlsMediaChunk.prepareExtraction` hit `HTTP 403` at `02:13:18` and `02:14:19` because `findUpgrade` re-ran `innerTubeXStream` and overwrote `hlsHeaders["4J41KdZ3JR8"]`, while `recent["4J41KdZ3JR8"]` kept the stale manifest URL across retries (`Preload: address ready`) and `onPlaybackRefused` only checked the manifest URL instead of the failing child segment's `videoId`.
- **Changes implemented:**
  - `crates/sonora-ytm/src/stream.rs`: prepended `VISIONOS` (`0.1`, `101`, `VISION_OS` `1.3`, `RealityDevice14,1`, Safari 17.5 UA, no PoToken) as `STREAM_CLIENTS[0]` and widened `verify_stream_url_playable` head probe range from `0-262143` to `0-2097151` (still reads only the first chunk).
  - `core/src/main/java/com/sonora/data/innertube/StreamResolver.kt`: added `LIVE_URL_TTL_MS = 30s` for live HLS `recent` entries, returned `false` early from `findUpgrade` for `isLiveStream(videoId)`, and added `hintVideoId: String? = null` to `onPlaybackRefused` to clear `recent[hintVideoId]`, `rustMinted`, and `hlsHeaders` when an HLS child segment returns `403`.
  - `core/src/main/java/com/sonora/playback/SongSources.kt`: added `hintVideoId` to `RefusalReportingDataSource` and wired `hintVideoId = videoId` into `liveHlsFor(videoId)`.
  - `core/src/main/java/com/sonora/playback/PlaybackService.kt`: guarded `scheduleUpgrade`, `scheduleRevert`, and video-healing path against `isLiveStream(id)` / `APPLICATION_M3U8`.
- **Verification (local + physical `CPH2707`, Android 17, `arm64-v8a`):**
  - `cargo test -p sonora-ytm --offline`: `72 passed; 0 failed; 1 ignored`.
  - NDK `27.2.12479018` offline `arm64-v8a` build: `15,902,184` B (`Cargo.lock` restored).
  - `.\gradlew.bat :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 52s` (`119,922,881` B APK; verified `package='com.sonora.debug'` and embedded `lib/arm64-v8a/libsonora_core.so` size `15,902,184` B).
  - Installed side-by-side (`adb install -r` **Success**); production `com.sonora` untouched (`lastUpdateTime=2026-12-27 02:08:49`), `com.sonora.debug` updated to `2026-12-28 02:20:53`.
  - Startup `CPH2707` logs (`PID 32582`): **4/4 served directly by `RustCore` (`VISIONOS 0.1`), 0 fallbacks, 0 `probe_REFUSED`:**
    - `yPGGuca9dyc` `OPUS · 137 kbps` (`458ms`, `hasPot=false`)
    - `ZI3R0Gn5sa8` `OPUS · 143 kbps` (`558ms`, `hasPot=false`)
    - `vs8ATCTe-74` `OPUS · 150 kbps` (`380ms`, `hasPot=false`)
    - `dQw4w9WgXcQ` shadow `OPUS · 136 kbps` (`156ms`, `hasPot=false`)
- **Live follow-up caught at `02:27:45` on `PID 32582` and fixed (`2026-12-28 02:30 +0530`):**
  - `4J41KdZ3JR8` live HLS audio started in `602ms` (`02:27:25.565`, `0` `403`, `0` `HLS REFUSED`, `Wave7PoTokenShadow` `231ms` `LIVE · HLS`).
  - However, `videoAvailable` / `resolveVideo` still ran on the live station, toggling video mode and building `videoOnlyUri` without clearing `mimeType`, so `HlsPlaylistParser` threw `ERROR_CODE_PARSING_MANIFEST_MALFORMED` (`Input does not start with the #EXTM3U header`) before falling back to live audio (`Music video for 4J41KdZ3JR8 failed; back to the song`).
  - Fixed in `core/src/main/java/com/sonora/data/innertube/StreamResolver.kt` (`if (isLiveStream(videoId)) return` in `resolveVideo`, `hasVideo`, and `videoAvailable`) and `core/src/main/java/com/sonora/playback/PlaybackService.kt` (`.setMimeType(null)` on `picture = mediaItem.buildUpon().setUri(videoOnlyUri(...))`).
  - Rebuilt `:app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 53s`, `package='com.sonora.debug'`, `adb install -r` **Success** (`2026-12-28 02:30:21`), production `com.sonora` untouched (`2026-12-27 02:08:49`), launched `PID 12517` with zero crashes.
- **Next:** user retests sustained live HLS (`4J41KdZ3JR8` past 60s), skip, and seek on `PID 12517`; check `logcat` afterward, then commit/push to `origin/main` when confirmed.
- Not committed or pushed yet. Protected paths (`AudioDsp.kt`, `Cargo.lock`) clean. Zero em dashes added.

## Batch 12: Locked Live Station Seek Bar (`● LIVE` / `Station`), Video-Off, and Lyrics Skip on Android, 2026-12-28 02:39 +0530

- **Live `CPH2707` log check (`PID 14516`) before this edit:**
  - `The Romantic Station by Bruno Mars` (`4J41KdZ3JR8`) stayed in `state=PLAYING(3), error=null` with zero `403`, `ERROR_CODE_PARSING`, `HLS REFUSED`, or crash lines.
  - Because YouTube live HLS playlists expose a sliding ~24-30s DVR window, `player.duration` stayed positive and caused `SeekBar` to progress and reposition repeatedly like a short song.
- **Changes implemented:**
  - `core/src/main/java/com/sonora/playback/PlayerConnection.kt`: added `isLiveStation` (`!Radio.isRadio(id) && (player.isCurrentMediaItemLive || StreamResolver.isLiveStream(id))`), forced `durationMs = 0L`, disabled `videoAvailable` / background video check, and made `seekTo` a no-op while `isLiveStation` is true (regular internet radio untouched).
  - `app/src/main/java/com/sonora/ui/PlayerViewModel.kt`: exposed `isLiveStation` (local only) and skipped lyrics lookup when `StreamResolver.isLiveStream(song.videoId)`.
  - `app/src/main/java/com/sonora/ui/theme/Colors.kt`: added `SonoraColors.StatusBroadcast = Color(0xFFFF453A)` matching `UpdateAlertRed`.
  - `app/src/main/java/com/sonora/ui/player/PlayerState.kt` & `PlayerScreen.kt`: wired `isLiveStation` into `PlayerUiState`, `SeekBar(liveLocked = true)` (disabling wavy/visualizer/marks/lyric scrub), and pinned progress rings at `1f`.
  - `app/src/main/java/com/sonora/ui/player/PlayerParts.kt` & `LandscapePlayer.kt`: added `liveLocked: Boolean = false` pinning bar at `100%`, hiding thumb/shimmer, blocking tap/drag/key/accessibility seek, and rendering `● LIVE` (with `SonoraColors.StatusBroadcast`) on the left and `Station` on the right.
- **Verification:**
  - `.\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.player.SeekBarTouchTest" :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 2m 35s`; `SeekBarTouchTest`: `2` passed, `0` failed, `0` skipped (`13.049s`).
  - Verified `package='com.sonora.debug'`; `adb install -r` **Success** (`com.sonora.debug` updated to `2026-12-28 02:39:24`, production `com.sonora` untouched at `2026-12-27 02:08:49`).
  - Launched `com.sonora.debug` (`PID 19672`): zero `FATAL`/`AndroidRuntime`.
  - `git diff --check`: exit `0`; `EM_DASH_HITS=0`.
- **Next:** visually confirm the locked `● LIVE` / `Station` seek bar on `PID 19672`, then commit and push Batches 10-12 to `origin/main` (leaving `origin/release` untouched).
- Not committed or pushed yet. Protected paths (`AudioDsp.kt`, `Cargo.lock`) clean. Zero em dashes added.

## Batch 13: Standardized Truthful Audio Quality Badges & Desktop-Aligned Pipeline View, 2026-12-28 02:43 +0530

- **Misinformation & inconsistency found across both platforms:**
  - Desktop (`PlayerDock.tsx`, `FullscreenPlayer.tsx`) labeled every non-lossless, non-offline, non-live stream `"Hi-Res"` (including 130-160 kbps YouTube Opus/AAC).
  - Android (`SourceQualityBadge.kt`) used a verbose plain-text button (`"Good Quality · 153 kbps"`) instead of desktop's compact bordered uppercase pill.
  - Android `SignalPath.kt` / `FormatDetails.kt` had a dummy `"Cutoff"` dash row, showed `"AudioFlinger mixer"` and `"TPDF, noise shaped"` even when `BitPerfectUsb` or hardware offload was active, presented configured `floatOutput` as a measured output format, and lacked desktop's live verdict banner and 4 numbered stages (`01 · Source`, `02 · Decoder`, `03 · Processing`, `04 · Output`).
- **Changes implemented:**
  - `launcher/src/audio/qualityTier.ts` (new): shared `formatAudioTierLabel(stream)` returning `Hi-Res Lossless`, `Lossless`, `Offline`, `Live`, `HQ` (`>= 256 kbps`), or `Standard` (`< 256 kbps`).
  - `launcher/src/components/PlayerDock.tsx` & `FullscreenPlayer.tsx`: switched both badges to `formatAudioTierLabel`.
  - `app/src/main/java/com/sonora/ui/player/SourceQualityBadge.kt`: restyled `QualityBadge` as desktop-aligned `6.dp` bordered uppercase capsule (`10.sp` bold, `0.65.sp` tracking, `40.dp` touch target), live red dot (`SonoraColors.StatusBroadcast`) on `LIVE`, lossless shimmer sweep preserved; updated `qualityStatusLabel(..., isLive)` to canonical tiers (`Hi-Res Lossless`, `Lossless`, `Live`, `HQ`, `Standard`, Dolby names, `Upgrading`, `Audio`).
  - `app/src/test/java/com/sonora/ui/player/SourceQualityBadgeTest.kt`: updated tier assertions to match canonical desktop-aligned labels.
  - `app/src/main/java/com/sonora/ui/player/SignalPath.kt`: added desktop-style live verdict banner (`StatusConnected` when bit-exact), consolidated into 4 numbered stages (`01 · Source`, `02 · Decoder`, `03 · Processing`, `04 · Output`), removed dummy `"Cutoff"` dash row, recognized `BitPerfectUsb.Status.Active`, `pipe.offload`, and `isLive`, and distinguished `(configured)` from measured output.
  - `app/src/main/java/com/sonora/ui/player/FormatDetails.kt`: aligned tier header (`LIVE`, `HI-RES LOSSLESS`, `LOSSLESS`, `HQ`, `STANDARD`), handled `pipe.offload` in `Signal Path`, and stopped presenting configured `floatOutput` as measured output.
- **Verification:**
  - `npm --prefix launcher run build`: passed (`tsc --noEmit` `0` errors, `vite build` `0` chunk warnings, `index-Voq6empm.js` `443.59 kB` / `131.11 kB` gzip).
  - `npm --prefix launcher test`: `15/15` passed.
  - `.\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.player.SourceQualityBadgeTest" --tests "com.sonora.playback.SignalQualityTest" :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 59s`; `SourceQualityBadgeTest`: `6/6` passed; `SignalQualityTest`: `2/2` passed.
  - Verified `package='com.sonora.debug'`; `adb install -r` **Success** (`com.sonora.debug` updated to `2026-12-28 02:43:06`, production `com.sonora` untouched at `2026-12-27 02:08:49`).
  - Launched `com.sonora.debug` (`PID 24540`): zero `FATAL`/`AndroidRuntime`.
  - `git diff --check`: exit `0`; `EM_DASH_HITS=0`.
- **Next:** visually confirm the new badge pill, locked `● LIVE` / `Station` seek bar, and 4-stage Signal Path view on `PID 24540`, then commit/push Batches 10-13 to `origin/main` (leaving `origin/release` untouched).
- Not committed or pushed yet. Protected paths (`AudioDsp.kt`, `Cargo.lock`) clean. Zero em dashes added.

## Batch 14: Live Station Transport Lock (Prev, Pause/Resume Live Edge), Cold-Start Persistence & HLS Buffering, 2026-12-28 02:47 +0530

- **Bugs reported on `com.sonora.debug` (`4J41KdZ3JR8`):**
  - Previous button audibly rewound live station inside its sliding HLS window (`controller.seekToPrevious()`).
  - Pause + resume continued from the stale paused timestamp instead of jumping back to the live edge.
  - Cold start restored `4J41KdZ3JR8` with `saved.positionMs` (`9126ms`) and `liveStreams` empty in memory, causing `ProgressiveMediaSource` / `StartupSelection` / `AudioCache` failure and startup stutter/skip.
- **Changes implemented:**
  - `core/src/main/java/com/sonora/data/innertube/StreamResolver.kt` & `core/src/main/java/com/sonora/data/Core.kt`: added `StreamResolver.init(app)` persisting up to 64 known live YouTube IDs in `SharedPreferences("sonora_live_streams")`; kept live flags across `onSessionChanged()`.
  - `core/src/main/java/com/sonora/playback/PlayerConnection.kt`: blocked `seekToPrevious()` rewind on `isLiveStation` (jumps to previous queue item or stays at live edge); snapped `togglePlayPause()` and `play()` back to `seekToDefaultPosition()` when resuming a live station.
  - `core/src/main/java/com/sonora/playback/PlaybackService.kt`:
    - Configured `HlsMediaSource.Factory(...).setAllowChunklessPreparation(true)` with `MediaItem.LiveConfiguration` (`8s` target / `4s` min / `18s` max) for smoother startup.
    - Passed `C.TIME_UNSET` in `restoreQueue` when restoring a known live station.
    - Guarded `onPlayerCommandRequest` (`COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM`, `COMMAND_SEEK_BACK`, `COMMAND_SEEK_FORWARD`, `COMMAND_SEEK_TO_PREVIOUS`) and `onPlayWhenReadyChanged` resume for notification/lockscreen/Bluetooth controls.
    - Added `ERROR_CODE_BEHIND_LIVE_WINDOW` recovery (`seekToDefaultPosition(); prepare()`), and reset `retriedMediaId = null` + `seekToDefaultPosition(index)` + `LiveConfiguration` on cold `ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED` switch to `APPLICATION_M3U8`.
- **Verification:**
  - `.\gradlew.bat :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 33s` (`0` errors).
  - Verified `package='com.sonora.debug'`; `adb install -r` **Success** (`com.sonora.debug` updated to `2026-12-28 02:46:31`, production `com.sonora` untouched at `2026-12-27 02:08:49`).
  - Launched `com.sonora.debug` (`PID 26922`): zero `FATAL`/`AndroidRuntime`.
  - `git diff --check`: exit `0`; removed 2 quoted em dashes in `docs/tracker.md` Batch 13 so diff has `0` em dashes.
- **Next:** test cold-start live station play, Pause+Resume (live edge jump), Previous button (no rewind), badge pill, locked `● LIVE` / `Station` bar, and 4-stage Signal Path on `PID 26922`; then commit/push Batches 10-14 to `origin/main` (leaving `origin/release` untouched).

## Batch 15: Quality Pill Shows Fetched Audio Tier Only & Debug Lossless Worker Analysis, 2026-12-28 02:50 +0530

- **Request:** Remove duplicate `"LIVE"` from the centered quality pill so live stations show only the fetched audio tier (`STANDARD`, `HQ`, `LOSSLESS`, `HI-RES LOSSLESS`, Dolby, or `AUDIO`), keeping `● LIVE` + `Station` on the seek bar; explain why the lossless FLAC worker does not serve FLAC in `com.sonora.debug`.
- **Changes implemented:**
  - `launcher/src/audio/qualityTier.ts`: removed `"Live"` branch/type from `formatAudioTierLabel(stream)` (always returns `Hi-Res Lossless`, `Lossless`, `Offline`, `HQ`, or `Standard`).
  - `app/src/main/java/com/sonora/ui/player/SourceQualityBadge.kt`: removed `isLive` parameter from `qualityStatusLabel`, removed red live dot and live tint/border from `QualityBadge`, and kept `upgrading == mediaId && !isLive` so live stations never flash `UPGRADING`.
  - `app/src/test/java/com/sonora/ui/player/SourceQualityBadgeTest.kt`: removed the `"Live"` assertion and kept canonical desktop-aligned tier checks (`HQ`, `Standard`, `Lossless`, `Hi-Res Lossless`, Dolby, `Upgrading`, `Audio`).
- **Debug lossless worker root causes (no code bypasses made):**
  - `core/src/main/java/com/sonora/data/lossless/ExternalStreams.kt:156-164`: `allowed()` requires `AudioQuality.MAX` or `losslessStreaming` (plus `!(playing && speakerHold())` disables lossless on the phone speaker when `losslessOffSpeaker` is set), and `com.sonora.debug` starts with separate default preferences.
  - `core/src/main/java/com/sonora/data/addons/FirstPartyAddonAuth.kt:42-128`: `/auth/enroll` sends the Android Keystore hardware attestation certificate chain, binding the APK package name (`com.sonora.debug`) and debug signing cert instead of official `com.sonora` + release cert `5F8470FA...`. Server-side release verification rejects debug builds by design; verify first-party lossless streams on official signed `com.sonora` or desktop.
- **Verification:**
  - `npm --prefix launcher run build`: passed (`tsc --noEmit` `0` errors, `vite build` `5.07s`, `index-CUHAwd3C.js` `443.50 kB` / `131.08 kB` gzip).
  - `npm --prefix launcher test`: `15/15` passed (`0` failed, `0` skipped, `196.83 ms`).
  - `.\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.player.SourceQualityBadgeTest" :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 58s`; `SourceQualityBadgeTest` XML: `tests="6" skipped="0" failures="0" errors="0"`.
  - `aapt2 dump badging`: `package: name='com.sonora.debug' versionCode='5001' versionName='0.5.1'`; `adb install -r` **Success** (`INSTALL_EC=0`, `com.sonora.debug` updated to `2026-12-28 02:48:52`, production `com.sonora` untouched at `2026-12-27 02:08:49`).
  - Launched `com.sonora.debug` (`PID 28872`): zero `FATAL`/`AndroidRuntime`; `Wave7RustPlay` logged `xoWjZvAkD1M` (`OPUS · 150 kbps`, `407ms`, `isLive=false`) and `4J41KdZ3JR8` (`LIVE · HLS`, `128 kbps`, `1219ms`, `isLive=true`, direct `rustCoreStream` with no `StartupSelection` delay).
  - `git diff --check`: exit `0`; `EM_DASH_HITS=0`.
- **Next:** visually confirm the tier-only quality pill on live station `4J41KdZ3JR8`, Pause+Resume live-edge snap, Previous non-rewind, cold-start reopen, and 4-stage Signal Path on `PID 28872`; approve committing/pushing Batches 10-15 to `origin/main` (`origin/release` remains untouched at `9a183e06`).
- **Live log verification and finalization (`2026-12-28 02:52 +0530`):**
  - Inspected `PID 28872` logs after user playback/pause/resume/swipe checks:
    - `02:51:29.656`: `kPa7bsKwL-c` played (`sound in 572 ms`, `lyrics shown in 8 ms`).
    - `02:51:31.625`: `4J41KdZ3JR8` resolved directly via `RustCore` (`LIVE · HLS`, `128 kbps`, `840ms`, `hasPot=false`, `isLive=true`), `sound in 576 ms` (`02:51:32.870`).
    - `02:51:34.364` pause -> `02:51:35.641` flush/stop -> `02:51:35.723` fresh `AudioTrack(4221)` live-edge restart; `02:51:47.824` pause.
    - Zero `FATAL`, `AndroidRuntime`, `403`, `REFUSED`, `ERROR_CODE`, or `BEHIND_LIVE` events for `com.sonora.debug` (crash buffer only contained older `toybox` `12-23` and `com.semester.app` `12-26` entries).
  - Non-blocking follow-up observed in logs: `PlaybackService.kt` does not disable `C.TRACK_TYPE_VIDEO` via a `TrackSelector`, so live HLS (`4J41KdZ3JR8`) spins up `c2.qti.avc.decoder [1920*1088]` decoding `30 fps` into a `34 MB` buffer pool while discarding all frames (`renderFps=0, discardFps=30`). Left untouched for this commit to keep the verified build stable.
  - User confirmed the build and asked to check logs and finalize on `origin/main` (`origin/release` stays untouched at `9a183e06`).

## Batch 16: Mini-Player Live Ring & Disable Live HLS Video Decode, 2026-12-28 02:58 +0530

- **Changes implemented (above `e518f6cf`, uncommitted locally):**
  - `app/src/main/java/com/sonora/ui/player/PlayerChrome.kt` & `PlayerWidgets.kt`:
    - Collected `vm.isLiveStation` in `MiniPlayerBar` and passed `isLive = isLiveStation` + `progress = { if (isLiveStation) 1f else ... }` to `MiniPlayer` (keeping `isLive: Boolean = false` default so `WelcomeScreen.kt` stays unchanged).
    - Filled live station rings at `100%` with slightly thicker strokes (`3.5.dp` vs `2.5.dp` in `MiniRow`, `4.dp` vs `3.dp` in `inline` folded circle), smoothly animating (`220ms`) between canonical `SonoraColors.StatusBroadcast` (`#FF453A`) while playing/loading (`isPlaying`, which includes `playWhenReady && STATE_BUFFERING` per `PlayerConnection.kt:371`) and dull gray while paused (`SonoraColors.InkMuted` at `45%` on matte metallic, `onSurfaceVariant` at `55%` on dark/expressive). Contrasting `SonoraColors.AluminumLight.copy(alpha = 0.75f)` buffering spinner arc shown while buffering.
  - `core/src/main/java/com/sonora/playback/PlaybackService.kt`:
    - Added `syncVideoTrackDisabled(player, item)` toggling `setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, disableVideo)` for non-radio live HLS stations (`APPLICATION_M3U8` or `StreamResolver.isLiveStream`), re-enabling video automatically for normal songs/music videos.
    - Called from `restoreQueue`, `onMediaItemTransition`, `onTracksChanged`, and cold `ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED` HLS switch (redundant `as? ExoPlayer` cast removed); guarded `switchVideo(id, on)` against live stations.
    - Verified `AppSettings.kt:465` keeps `videoModeEnabled = true` default for non-live tracks.
- **Verification:**
  - `.\gradlew.bat :app:assembleDebug --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 24s` (zero new warnings).
  - `aapt2 dump badging`: `package: name='com.sonora.debug' versionCode='5001' versionName='0.5.1'`.
  - `adb install -r`: `Success` (`INSTALL_EC=0`, `com.sonora.debug` updated to `2026-12-28 02:58:34`, production `com.sonora` untouched at `2026-12-27 02:08:49`).
  - Launched `com.sonora.debug` (`PID 6370`): clean startup, zero `FATAL`/`AndroidRuntime`. Live HLS playback of `4J41KdZ3JR8` on `PID 6370` not yet triggered during capture.
  - `git diff --check`: exit `0`; `EM_DASH_HITS=0`.
- **Next:** User plays & pauses `4J41KdZ3JR8` on `PID 6370` to confirm red (playing) vs dull-gray (paused) collapsed ring + zero `c2.qti.avc.decoder` activity in logs; commit/push Batch 16 to `origin/main` when ready.

## Batch 17: Desktop Ed25519 Update Signing Key Rotation, 2026-12-28 15:20 +0530

- **Reason:** User confirmed the previous Ed25519 private key was not backed up locally and explicitly requested rotating to a fresh Ed25519 key pair, updating GitHub Actions secret `DESKTOP_UPDATE_SIGNING_KEY`, and saving both keys in Bitwarden.
- **Changes implemented (uncommitted locally above `e518f6cf`):**
  - Generated a fresh Ed25519 PKCS#8 private key (`119` B) strictly outside the repo at `%USERPROFILE%\.sonora-keys\desktop-update-ed25519-private.pem` with NTFS ACL restricted to `ZENBOOK-KUBERB\me:(F)` (plus public backup `%USERPROFILE%\.sonora-keys\desktop-update-ed25519-public.pem`, `113` B LF). Never printed into chat, logs, or Git.
  - Updated `keys/desktop-update-ed25519.pem` (`113` B LF, SPKI SHA-256 `3c:50:22:7a:e8:83:3b:f4:0b:1e:11:66:5e:5b:a5:0b:16:94:1d:db:97:42:84:b5:61:c9:06:d3:1b:f9:ea:32`, raw 32-byte key `33:2a:be:b1:32:0f:b8:7b:34:48:9c:67:86:d5:0e:8a:7b:81:99:96:cf:d9:77:8d:e7:07:6d:a9:e3:9c:cf:d9`).
  - Updated GitHub Actions secret `DESKTOP_UPDATE_SIGNING_KEY` on `kuberbassi/Sonora` directly from the local file via stdin (`gh secret list` confirms updated `2026-12-28T09:47:58Z`).
  - Updated pinned embedded-key test assertion in `launcher/src-tauri/src/updater.rs:908-916` to match the rotated public key.
  - Confirmed no other source, script, or workflow file hardcodes the previous public key (`af:a3:5d:47:...`).
- **Verification:**
  - `scripts/release/sign-update-sums.sh` on temp manifest: `Signature Verified Successfully` (`SIGN_SCRIPT_EC=0`).
  - Negative checks: `TAMPER_REJECTED=True`, `OLD_KEY_REJECTED=True`, `MISMATCH_OLD_REPO_REJECTED=True`.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --lib updater --offline`: `4 passed; 0 failed; 0 ignored` (`16` filtered out, `CARGO_LIB_TEST_EC=0`). Restored `Cargo.lock` afterward.
  - Confirmed only `keys/desktop-update-ed25519.pem` (`113` B) exists in repo (`*.pem`/`*.key` scan).
- **Important transition impact & next step:**
  - `keys/desktop-update-ed25519.pem` and `launcher/src-tauri/src/updater.rs` **must** be committed and pushed to `main` (and `release` before running a release workflow), or CI fail-closed checks will rightly reject the mismatch against `DESKTOP_UPDATE_SIGNING_KEY`.
  - Existing desktop installs (`v0.5.0`/`v0.5.1`) embed the old public key (`af:a3:5d:47:...`), so they will reject signatures from the new key and require one manual download of the next desktop release; future updates afterward verify automatically with the new key.
  - User should copy the private key from `%USERPROFILE%\.sonora-keys\desktop-update-ed25519-private.pem` into Bitwarden using clipboard-only command (no screen echo), then delete the local private key file.

## Batch 18: Music Premium Free Alternate Upload Fallback & Clean Error Handling, 2026-12-28 16:22 +0530

- **Root cause:** YouTube Music gates certain distributor/album Art Tracks (reproduced live on `SOjNNGkiQIA`, *On The Knife* from *Follow The Trail* by *Future Joust*, `197s`) behind `UNPLAYABLE: "This video is only available to Music Premium members"` across all YouTube clients (`VISIONOS`, `ANDROID_VR`, `IOS`, `WEB_REMIX`, `TVHTML5`), even though Spotify plays them free and public non-Premium uploads of the exact same track exist on YouTube (`ktM-lBA5e98`, `XJ8Xbl_xiWs`, `XA4S6vBU8-s`). Previously `sonora-ytm` looped all clients and returned raw `invalid response payload: ANDROID_VR (This video is only available to Music Premium members)`, and `recoveryPolicy.ts` treated it as a transient error and retried 3 times.
- **Changes implemented (uncommitted locally above `e518f6cf`):**
  - `crates/sonora-ytm/src/stream/select.rs`: added `is_music_premium_reason`, `extract_player_title_artist_duration` (strips trailing `" - Topic"` even on `UNPLAYABLE` responses), and `select_free_alternate_ids` (rejects `excluded_id`, duration diff > `6s`, unwanted remix/slowed/reverb/8D/cover/live/instrumental variants, and compilations behind official/clean uploads; requires title words and primary artist words).
  - `crates/sonora-ytm/src/stream.rs`: introduced `ClientPlayerOutcome`, stopped looping remaining clients once `is_music_premium_reason` is hit (after one cookie retry if signed in), fed recovered `videoDetails` title/artist/duration to lossless/JioSaavn fallbacks, added `find_free_youtube_alternate` (searches YTM Videos then Songs, probes top 4 candidates on `[VISIONOS, ANDROID_VR, IOS]` for verified `FullRange` playback, keeps `video_id = original_id` and labels `Alt · <source>`), and returns `"This track requires YouTube Music Premium and no free alternate upload was found."` when none exists.
  - `crates/sonora-ytm/src/stream/tests.rs`: added `music_premium_detection_and_free_alternate_selection` unit test and `#[ignore]` live test `live_music_premium_track_falls_back_to_free_alternate`.
  - `launcher/src/audio/recoveryPolicy.ts`: classified `"music premium"` as `"permanent"` so unrecoverable gated tracks stop retrying immediately.
  - `launcher/src/hooks/useTrackLoader.ts`: stripped internal `invalid response payload: ` prefix from displayed playback error toasts.
- **Verification:**
  - `cargo test -p sonora-ytm --offline`: `73 passed; 0 failed; 1 ignored` (`0.04s`; `Cargo.lock` restored).
  - `cargo test -p sonora-ytm --offline live_music_premium_track_falls_back_to_free_alternate -- --ignored --nocapture`: passed (`2.23s`), resolving `SOjNNGkiQIA` to `Alt · OPUS · 145 kbps | audio/webm | HTTP 206 Partial Content (4096 bytes)`.
  - `npm --prefix launcher run build; npm --prefix launcher test`: `BUILD_EC=0 TEST_EC=0` (`tsc --noEmit` clean, `vite build` `3.21s`, `15/15` contract tests passed).
- **Note / next steps:** Installed Windows desktop `v0.5.1` executable and Android `arm64-v8a/libsonora_core.so` do not include Batch 18 until rebuilt/released. Batches 16, 17, and 18 are ready to commit and push to `origin/main` (and `release` when ready for new builds).

## Batch 19: Android Release Keystore v2 Rotation, 2026-12-28 17:30 +0530

- **Reason:** Original `sonora-release.jks` (`2026-12-24`, cert `5f8470fa...`) password was permanently lost; user explicitly requested generating a new keystore, updating GitHub Actions secrets, keeping the `.jks` in `C:\Users\me\Documents\Dev\Android Dev\keystores\`, and saving credentials to Bitwarden.
- **Changes executed (no secrets in Git or chat):**
  - Generated `C:\Users\me\Documents\Dev\Android Dev\keystores\sonora-release-v2.jks` (`4408` B, `PKCS12`, `RSA 4096`, `SHA384withRSA`, alias `sonora-release`, DN `CN=Sonora, OU=App, O=Kuber Bassi, L=IN, ST=IN, C=IN`, valid `2026-12-28` to `2054-05-15`, user-only ACL `ZENBOOK-KUBERB\me:(F)`). Old `sonora-release.jks` left untouched as archive.
  - Saved ACL-restricted Bitwarden handoff file (never printed) at `C:\Users\me\.sonora-keys\android-keystore-v2-bitwarden.txt` containing `JKS_PATH`, `SONORA_KEY_ALIAS`, `SONORA_KEYSTORE_PASSWORD`, `SONORA_KEY_PASSWORD`, `SONORA_KEYSTORE_SHA256`, `SHA256_COLON`, `DNAME`, and `SONORA_KEYSTORE_BASE64`.
  - Uploaded all 5 secrets cleanly via LF dotenv (`gh secret set -f`) to `kuberbassi/Sonora`: `SONORA_KEYSTORE_BASE64`, `SONORA_KEYSTORE_PASSWORD`, `SONORA_KEY_ALIAS`, `SONORA_KEY_PASSWORD`, `SONORA_KEYSTORE_SHA256` (`16480a00c3acd82f8950fea627ab9c268d5c40673a706f8c96b3f13201f70f85`).
  - Verified `.github/workflows/release.yml`, `.github/workflows/preview.yml`, and `app/build.gradle.kts` read `SONORA_KEYSTORE_SHA256` / keystore env dynamically with zero hardcoded old fingerprint values.
  - Left installed `com.sonora` on `CPH2707` completely untouched.
- **Verification:** `keytool -list -v` confirmed alias/DN/algorithm/validity/`SHA256`; base64 round-trip byte length matched (`ROUNDTRIP_MATCH=True`); temp `.env` deleted (`TMP_EXISTS=False`); `gh secret list` confirmed updated timestamps.
- **Next:**
  - User saves details from `android-keystore-v2-bitwarden.txt` + attaches `sonora-release-v2.jks` in Bitwarden, then deletes `android-keystore-v2-bitwarden.txt`.
  - Update any pinned Android release cert SHA-256 (`5f8470fa...` -> `16480a00...`) on `sonora-lossless-addon.kuber-bassi.workers.dev` if enforced by `FirstPartyAddonAuth`.
  - Before replacing `com.sonora` on phone: export Backup v2 from both phone and desktop, merge into one canonical Backup v2 JSON, test-restore into `com.sonora.debug` first, then uninstall old `com.sonora`, install new signed APK, and import Backup v2.

## Batch 20: Fix ConnectSession Paused-Take Drift & CI Flakes in Release Run 52292535569, 2026-12-28 18:03 +0530

- **Failure inspected:** Release run `52292535569` (`53d17bb8`): `prepare`, `windows` (`11m37s`), `tdlib`, Rust Android ABIs, host JNI library, keystore decode, and `:app:compileReleaseKotlin` all passed; `:core:testDebugUnitTest` failed `2/1579` (`ConnectSessionTest.aPausedDeviceStartingConnectAgainDoesntTakeTheMusicBack` at line 643 and `pausedMusicMovesAndStaysWhereItWasMoved` at line 164).
- **Root cause:** On a jittery 2-core CI runner with uncalibrated/reset clock offsets (`transit()` returning `0`), a redundant paused `State` report could drift `since` forward by delivery latency, and `Thread.sleep(30)` / `Thread.sleep(50)` gaps in `ConnectSessionTest` were shorter than CI scheduling pauses.
- **Changes implemented:**
  - `core/src/main/java/com/sonora/data/connect/ConnectSession.kt:668-678`: clamped `since` to `minOf(rawSince, base.since)` when a report represents the exact same paused take (`!st.meant && !prev.meant && prev.track == st.track && st.since != null && prev.since == st.since`).
  - `core/src/test/java/com/sonora/data/connect/ConnectSessionTest.kt`: replaced `Thread.sleep(50)` with `eventually("b sees a paused") { ... }` + `Thread.sleep(200)` in both paused-transfer tests and waited `eventually("b sees a")` + `Thread.sleep(250)` before `b.plays(y)` in `aPausedDeviceStartingConnectAgainDoesntTakeTheMusicBack`.
- **Verification:** `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.data.connect.ConnectSessionTest" --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 49s` (all assertions kept intact). Pushing to `origin/main` and fast-forwarding `origin/release` to re-run Release CI.

## Batch 21: Cloudflare Worker Pin Update, Web Advisories & Release/CI Hardening, 2026-12-28 18:12 +0530

- **Cloudflare Worker (`sonora-lossless-addon`):** Updated secret `APP_CERT_SHA256` directly via `wrangler secret put APP_CERT_SHA256` to `16480a00c3acd82f8950fea627ab9c268d5c40673a706f8c96b3f13201f70f85` (matching `sonora-release-v2.jks`); verified `/health` (`adapter-ready`) and `/auth/policy` (`staged`, `hardware-attestation`).
- **Web Dependabot advisories (`30` open alerts targeting `domutils`, `minimatch`, `tar`):**
  - Updated `web/pnpm-workspace.yaml` overrides (`domutils@^3.0.0 -> ^4.1.2`, `domutils@^4.0.0 -> ^4.1.2`, `minimatch@^9.0.0 -> ^11.0.8`, `minimatch@^10.0.0 -> ^11.0.8`, `tar@^7.0.0 -> ^8.0.2`).
  - Regenerated `web/pnpm-lock.yaml` via `corepack pnpm install --no-frozen-lockfile` (`PNPM_INSTALL_EC=0`; confirmed `domutils@4.1.2`, `minimatch@11.0.28`, `tar@8.2.2`, zero vulnerable versions remaining).
  - Verified `corepack pnpm -r typecheck` (`TYPECHECK_EC=0` across `shared`, `extension`, `desktop`, `app`).
  - Verified `corepack pnpm -r test`: `shared` `5/5` passed; `app` `362/365` passed (`3` pre-existing unrelated failures: `src/connect/connect.test.ts:624` paused-restart race and `src/together/together.test.ts:15,23` AerTune->Sonora room-code test fixtures).
- **Release & CI hardening (`docs/releases.md` open checklist):**
  - Created `.github/dependabot.yml` (weekly grouped npm/cargo, monthly actions) and `SECURITY.md` (`me@kuberbassi.com`).
  - Added `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`) in `Cargo.toml` (`cargo check --workspace --offline` + `cargo check --release -p sonora-core --offline` passed; `Cargo.lock` restored).
  - Added optional `-PrequireReleaseSigning=true` guard in `app/build.gradle.kts` (verified fails cleanly when `SONORA_KEYSTORE` is absent).
  - Updated `.github/workflows/ci.yml` (`build` job Rust toolchain + `swatinem/rust-cache@v2` + `scripts/build-android-core.sh` + host `sonora-core`, `actions/setup-java@v5`).
  - Updated `.github/workflows/release.yml` (`swatinem/rust-cache@v2` on `android` and `windows`, `actions/setup-java@v5`, `git pull --rebase origin release` before version-stamp push). **Not pushed to `origin/release` yet** while Release run `52295767462` is mid-flight.
- **Note:** PyYAML unavailable locally for YAML parse check; `git diff --check` + em-dash scan run before reporting.

## Batch 22: Fix Remaining 3 web/app Test Failures & Confirm 0 Dependabot Alerts, 2026-12-28 18:20 +0530

- **Dependabot rescan verified:** `gh api repos/kuberbassi/Sonora/dependabot/alerts?state=open` returned **`0`** open alerts (down from `30` after `f74d52da`).
- **Fixed all 3 remaining `web/app` failures:**
  - `web/app/src/together/crypto.ts:99`: aligned invite URL regex with `launcher/src/together/crypto.ts:99` and `crates/sonora-core/src/together.rs:112` to accept `https://sonora.kuberbassi.com/together/#code=`.
  - `web/app/src/together/together.test.ts:11,15`: updated stale AerTune reference vector (`tag` and `sealedByReference`) to match the canonical `sonora/together/tag/` and `sonora/together/key` salts (generated with Node `crypto` PBKDF2-HMAC-SHA256 40,000 rounds + AES-256-GCM).
  - `web/app/src/connect/session.ts:720`: mirrored `ConnectSession.kt:668-678` paused-take `since` clamp (`Math.min(rawSince, base.since)` when `!meant(st) && !meant(prev) && prev.track?.id === st.track?.id && typeof st.since === 'number' && prev.since === st.since`).
  - `web/app/src/connect/connect.test.ts:613-622`: replaced tight `wait(30)` / `wait(50)` with `eventually(...)` sync barriers + `wait(250)`.
- **Verification:** `corepack pnpm --filter @sonora/app typecheck` (`APP_TC=0`) and `corepack pnpm --filter @sonora/app test` (`APP_TEST=0`, `55/55` test files, `365/365` tests passed). Pushing strictly to `origin/main` (leaving `origin/release` untouched while Release run `52295767462` finishes).

## Batch 23: Fix Remaining 3 :app:testDebugUnitTest Failures in Release Run 52295767462, 2026-12-28 18:38 +0530

- **Failure inspected:** Release run `52295767462` (`57e4af2b`): `prepare` (`7s`), `tdlib / build` (`15s`), `windows` (`9m46s`), Rust ABIs, host JNI, keystore decode, and **all `1,579` `:core:testDebugUnitTest` tests passed**; `:app:testDebugUnitTest` completed `1,137` tests with `3` failures (`14` skipped).
- **Root causes & fixes:**
  - `app/src/main/java/com/sonora/ui/settings/AppIconDialog.kt:58,72` + `app/src/test/java/com/sonora/ui/settings/AppIconTest.kt:37`: `applicationIdSuffix = ".debug"` caused `${context.packageName}.icon.$name` to resolve to `com.sonora.debug.icon.*` instead of the merged manifest alias `com.sonora.icon.*` (real debug-build bug). Changed to `ComponentName(context.packageName, "com.sonora.icon.$name")`.
  - `app/src/test/java/com/sonora/ui/player/SignalPathScreenshotTest.kt:41,43`: updated stale stage labels `"Track info"` -> `"01 · Source"` and `"Decoder"` -> `"02 · Decoder"` to match Batch 13's 4-stage Signal Path.
  - `app/src/test/java/com/sonora/ui/settings/SettingsLayoutTest.kt:33-35`: scanned all `.kt` files in `com/sonora/ui/settings/` instead of only `SettingsScreen.kt` after the settings monolith split.
- **Verification:** `.\gradlew.bat :app:testDebugUnitTest --tests "com.sonora.ui.player.SignalPathScreenshotTest" --tests "com.sonora.ui.settings.AppIconTest" --tests "com.sonora.ui.settings.SettingsLayoutTest" --offline --no-daemon --console=plain`: `BUILD SUCCESSFUL in 1m 25s`. Pushing to `origin/main` and fast-forwarding `origin/release` (including Batches 21-22) to trigger a fresh Release build.
