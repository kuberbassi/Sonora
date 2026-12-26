# NepTune / Sonora - Workspace & Release Integration Guide

> **Purpose:** Blueprint to bring `NepTune` (GitHub: `kuberbassi/Sonora`) up to the exact final workspace, CI/CD, caching, updater, hygiene, and credits standard used across `ControlON`, `FeatherRPC`, `Mimora`, `PhaseMiX`, `savewave`, `semester`, and `trackmark`.
>
> **Workspace reference:** `../RELEASE_STANDARD.md`
>
> *Note: This repo already has local uncommitted edits in 6 files (including `.github/workflows/release.yml`). No existing files were modified when generating this guide.*

---

## 1. Current State Snapshot (Inspected 2026-12-26)

**Already in place (keep):**
- **Versioning scripts:** `scripts/release/next-version.mjs` and `scripts/release/set-version.mjs` (strict 3-part SemVer, monotonic Android `versionCode = X*1_000_000 + Y*1_000 + Z`).
- **Unified release pipeline:** `.github/workflows/release.yml` (`prepare → tdlib + android + windows → release` with `checksums-sha256.txt`, optional `DESKTOP_UPDATE_SIGNING_KEY` signature, `softprops/action-gh-release@v2`, `chore(release): vX.Y.Z [skip ci]`).
- **Desktop architecture:** `launcher/src-tauri/src/updater.rs`, `webview_opt.rs`, `autostart.rs`, `tray.rs`, and `installMode: "currentUser"` in `launcher/src-tauri/tauri.conf.json`. *(Sonora is a music player/tray utility, so keeping optional autostart + tray matches the workspace policy.)*
- **Android updater & R8:** `core/src/main/java/com/sonora/data/Updater.kt`, `UpdateCheck.kt`, `UpdateLock.kt`, and `app/proguard-rules.pro` (already has `-dontobfuscate`, `-keepattributes`, explicit JNI keeps for `RustCore`, `NativeAudio`, and `org.drinkless.tdlib.**`, plus serialization and stream-resolution keeps).
- **Dynamic landing page hooks:** `site/index.html` already uses `data-latest-apk` and `data-desktop-*` links targeting `releases/latest`.

**Gaps & upgrades remaining:**
1. **Missing `.github/dependabot.yml`** (no automated dependency updates yet).
2. **Missing `SECURITY.md`** and **`docs/RELEASING.md`**.
3. **Missing `swatinem/rust-cache@v2`** in both `android` and `windows` jobs of `.github/workflows/release.yml` (huge build-time win for an 11-crate Rust workspace + 3-ABI Android build).
4. **Missing `timeout-minutes`** on `prepare` and `release` jobs in `.github/workflows/release.yml` (and audit `ci.yml`, `desktop-release.yml`, `pages.yml`).
5. **Missing `[profile.release]`** in root `Cargo.toml` (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`).
6. **Stale `scripts/release/set-version.mjs` coverage:** does not stamp `launcher/package-lock.json` (root `version` + `packages[""].version`) or `Cargo.lock` workspace package entries.
7. **Redundant Windows installer outputs:** `launcher/src-tauri/tauri.conf.json` builds `["nsis", "msi"]` and `release.yml` stages `setup.exe`, `.msi`, and `portable.exe`. Optional cleanup: drop `.msi` (as in `Mimora`) if you don't actively distribute MSI installs.
8. **Fallback release-signing risk in `app/build.gradle.kts`:** line 62 falls back to `signingConfigs.getByName("debug")` when `SONORA_KEYSTORE` is unset. `release.yml` already fails loudly on missing secrets, which is good, but adding a `-PrequireReleaseSigning=true` Gradle guard protects local release builds too.
9. **CDN redirect allowlist verification (avoid the `ControlON v2.0.5` bug):**
   - Both `core/src/main/java/com/sonora/data/Updater.kt` and `launcher/src-tauri/src/updater.rs` currently only allowlist `github.com/kuberbassi/Sonora/releases/download/` in `isTrustedDownloadUrl` / `is_trusted_download_url`.
   - That is safe **only** for checking the initial `browser_download_url` before redirects. **If** either updater ever validates the post-redirect final URL, it **must** also allowlist:
     - `https://objects.githubusercontent.com/`
     - `https://release-assets.githubusercontent.com/` *(GitHub actively 302-redirects release downloads here)*
10. **Manual fallback workflow cleanup:** `.github/workflows/desktop-release.yml` still exists alongside unified `release.yml`. Keep only if you genuinely want a manual per-tag rebuild tool; otherwise remove to keep CI minimal.
11. ~~**Outdated local `RELEASE_STANDARD.md`:**~~ *(Updated 2026-12-26 to match `../RELEASE_STANDARD.md`.)*

---

## 2. Repository Hygiene (`.github/dependabot.yml`, `SECURITY.md`, `docs/RELEASING.md`)

### Add `.github/dependabot.yml`
```yaml
version: 2
updates:
  - package-ecosystem: npm
    directory: /launcher
    schedule:
      interval: weekly
      day: monday
      time: "09:00"
      timezone: Asia/Kolkata
    open-pull-requests-limit: 3
    groups:
      npm-compatible:
        update-types: [minor, patch]

  - package-ecosystem: cargo
    directory: /
    schedule:
      interval: weekly
      day: monday
      time: "09:00"
      timezone: Asia/Kolkata
    open-pull-requests-limit: 3
    groups:
      cargo-compatible:
        update-types: [minor, patch]

  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: monthly
      day: monday
      time: "09:30"
      timezone: Asia/Kolkata
    open-pull-requests-limit: 3
    groups:
      github-actions:
        patterns: ["*"]
```
*(If `web/` or `services/` has its own `package-lock.json`, add matching weekly grouped `npm` entries only for actively maintained sub-apps.)*

### Add `SECURITY.md`
Document supported versions (latest GitHub release) and private vulnerability reporting via `me@kuberbassi.com` / `https://kuberbassi.com` (never public issues).

### Add `docs/RELEASING.md`
Short reference covering:
- Automatic patch release flow on push to `main` (and `[skip ci]` / `chore(release)` skips)
- Manual `workflow_dispatch` `bump` (`patch` | `minor` | `major`)
- Required secrets (`SONORA_KEYSTORE_*` or `ANDROID_KEYSTORE_*`, `LASTFM_API_KEY`, `LASTFM_API_SECRET`, `DISCORD_APP_ID`, optional `WINDOWS_CERT_PFX_BASE64`/`WINDOWS_CERT_PASSWORD`, optional `DESKTOP_UPDATE_SIGNING_KEY`, optional `SONORA_KEYSTORE_SHA256`)
- Artifact names and rollback steps

---

## 3. CI/CD Build Speed & Hardening (`.github/workflows/release.yml`)

Apply these targeted upgrades once your local edits in `.github/workflows/release.yml` are settled:

1. **Add `swatinem/rust-cache@v2`** to:
   - `android` job (right after `dtolnay/rust-toolchain@stable`) so `sonora-core` + Android targets + host JNI don't recompile from scratch every run.
   - `windows` job (right after `dtolnay/rust-toolchain@stable`) with `workspaces: ". -> target"` (covers the entire 11-crate workspace + `launcher/src-tauri`).
2. **Add `timeout-minutes` to every job:**
   - `prepare`: `timeout-minutes: 5`
   - `release`: `timeout-minutes: 5`
   - Keep `android` and `windows` capped reasonably (`45`–`60` given TDLib/11-crate builds).
   - Check `ci.yml`, `desktop-release.yml`, and `pages.yml` so every job has `timeout-minutes`.
3. **Least-privilege permissions:**
   - Keep `permissions: contents: read` on `prepare`, `android`, and `windows` jobs; keep `contents: write` only on `release` (needed to create the tag, GitHub Release, and version-stamp commit).
4. **Update `scripts/release/set-version.mjs`:**
   - Also stamp `launcher/package-lock.json` (`lock.version` and `lock.packages[""].version`).
   - Optionally sync `Cargo.lock` entries for workspace crates so `cargo` doesn't dirty the lockfile on CI.
5. **Rebase before push in `release` job:**
   - Add `git pull --rebase origin main` right before `git push origin HEAD:main` in case a concurrent commit landed during the build.
6. **Optional Windows size/time win:**
   - Consider changing `launcher/src-tauri/tauri.conf.json` `bundle.targets` to `["nsis"]` (dropping `.msi`) and keeping only `Sonora-{version}-windows-x64-setup.exe` (+ `portable.exe` if you want it).
7. **Workflow safety rule:** never push edits to `.github/workflows/release.yml` while another release run is mid-flight on `main`, or GitHub will reject the earlier run's tag/version push with `403` / `workflows`.

---

## 4. Build Size, Runtime Performance & Cargo Profile

Add `[profile.release]` to the root `Cargo.toml` (workspace-level, since Cargo ignores member `[profile.release]` sections):
```toml
[profile.release]
lto = "thin"
codegen-units = 1
strip = true
panic = "abort"
```
- `lto = "thin"` balances binary size and CI compile time far better than full `lto = true` across 11 crates.
- `strip = true` removes debug symbols from `sonora-launcher.exe` and `libsonora_core.so`.
- Test both desktop audio/WASAPI playback and Android JNI loading after enabling `panic = "abort"` and `strip = true`.
- **Android APK size check:** `app/build.gradle.kts` currently ships a universal APK (`splits.abi.isEnable = false`) and bundles TDLib for `arm64-v8a`, `armeabi-v7a`, and `x86_64`. If you only ship to modern 64-bit phones (like `savewave` and `semester`), restricting release builds to `arm64-v8a` will cut the APK size substantially; keep universal only if you intentionally support 32-bit/emulator installs via the same APK.
- **Desktop idle RAM:** verify `launcher/src-tauri/src/webview_opt.rs` uses `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW` + process-tree `SetProcessWorkingSetSize` trimming on startup settle and unfocused/minimized idle, and verify frontend animations/polling pause when `document.hidden` is true.

---

## 5. Auto-Updater, Redirects, Spam Protection & Landing Page

1. **Redirect allowlist hardening:**
   - In `core/src/main/java/com/sonora/data/Updater.kt` and `launcher/src-tauri/src/updater.rs`, keep strict pre-redirect validation on `https://github.com/kuberbassi/Sonora/releases/download/`.
   - If you inspect the final URL after redirects in either client, allow **both** `https://objects.githubusercontent.com/` **and** `https://release-assets.githubusercontent.com/`.
2. **Android unattended installs:**
   - `Updater.kt`'s header comment notes Android's installer shows its own confirmation. If you want Mimora-style unattended installs on Android 12+, set `SessionParams.setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED)` (guarded by `Build.VERSION.SDK_INT >= Build.VERSION_CODES.S`; older Android versions automatically fall back to the prompt).
   - Keep `REQUEST_INSTALL_PACKAGES` and strict SHA-256 verification before committing the `PackageInstaller` session.
3. **Button-spam / duplicate-dialog protection:**
   - Ensure the manual "Check for updates" button on both desktop (`SettingsView.tsx`) and Android (`UpdateDialog.kt` / Settings) has:
     - Synchronous in-flight lock (`useRef` / `AtomicBool` / `UpdateLock`)
     - 2.5s cooldown
     - Disabled button state while checking/downloading/installing
     - Single-dialog guard
4. **Landing page (`site/index.html`):**
   - Ensure Windows buttons (`data-desktop-*`) resolve the direct `browser_download_url` for `Sonora-*-windows-x64-setup.exe`.
   - Ensure **Android buttons (`data-latest-apk`) open the latest GitHub Release page (`html_url`)** rather than direct-linking the `.apk`, to avoid mobile browser downloads stalling at 100% on GitHub's CDN redirect.

---

## 6. Developer Credits Standard

Verify both desktop (`launcher/src/components/SettingsView.tsx`) and Android Settings/About display the same clean credits bar as the other apps:
- `© Kuber Bassi` linking to `https://kuberbassi.com`
- Rounded **Phosphor** icon buttons (or matching VectorDrawables on Android):
  - **GitHub** (`aria-label="Sonora GitHub repository"`) → `https://github.com/kuberbassi/Sonora`
  - **Mail** (`aria-label="Email Kuber Bassi"`) → `mailto:me@kuberbassi.com`
- Confirm the desktop external-link handler safely allows `https://` and `mailto:` schemes.

---

## 7. Integration Checklist (Run When Finishing Sonora)

- [ ] Finish/commit your 6 current local edits cleanly first (don't edit `release.yml` while a run is mid-flight).
- [ ] Add `.github/dependabot.yml`, `SECURITY.md`, and `docs/RELEASING.md`.
- [ ] Add `swatinem/rust-cache@v2` and `timeout-minutes` to `.github/workflows/release.yml` (and check other workflows), plus `git pull --rebase origin main` before the bot push.
- [ ] Add `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`) to root `Cargo.toml`.
- [ ] Update `scripts/release/set-version.mjs` to also stamp `launcher/package-lock.json` (and optionally `Cargo.lock`).
- [ ] Add `-PrequireReleaseSigning=true` guard in `app/build.gradle.kts` (fail loudly if release signing creds are missing).
- [ ] Decide whether to drop redundant `.msi` / keep `desktop-release.yml` / restrict Android ABI to `arm64-v8a`.
- [ ] Verify `Updater.kt` + `updater.rs` redirect behavior with `release-assets.githubusercontent.com` (and optionally enable `USER_ACTION_NOT_REQUIRED` on Android 12+).
- [ ] Verify button-spam/2.5s cooldown + single-dialog guards on desktop & Android update buttons.
- [ ] Verify `site/index.html` Android buttons point to `html_url` (release page) and Windows buttons point to the latest `.exe`.
- [ ] Verify `© Kuber Bassi` + Phosphor GitHub/Mail credits bar in both desktop & Android Settings.
- [x] Synced `NepTune/RELEASE_STANDARD.md` with the updated workspace root `../RELEASE_STANDARD.md` (including the `semester v3.2.5` R8/JNA lesson).
- [ ] Validate end-to-end: check CI release run, clean Windows NSIS install + silent update, real-device Android cold launch (with TDLib + Rust core + stream resolution + R8), and in-app update redirect check.
