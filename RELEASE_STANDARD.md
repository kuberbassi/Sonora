# Release + Auto-Update Standard (All Apps)

Updated from real CI runs and production audit findings across all 21 workspace projects.

## 1. Versioning
- Strict 3-part SemVer (`vX.Y.Z`), patch-incrementing (`2.0.3` -> `2.0.4`).
- `scripts/release/next-version.mjs` prints the next version from the highest existing `v*` tag (`patch` default, or `minor`/`major` via manual `workflow_dispatch`).
- `scripts/release/set-version.mjs <X.Y.Z>` stamps every version file atomically (`package.json`, `Cargo.toml`, `tauri.conf.json`, Gradle `versionName` + monotonic `versionCode = X*1000000 + Y*1000 + Z`, extension `manifest.json`).

## 2. Automated Release Pipeline (`.github/workflows/release.yml`)
- Triggers: push to `main` (ignoring `docs/**`, `**/*.md`, `site/**`, `.github/release-notes/**`, and commits containing `[skip ci]` or `chore(release)`) plus `workflow_dispatch` with `bump` input.
- Concurrency: `group: release`, `cancel-in-progress: false`.
- **Single pipeline per repo:** keep PR checks on `pull_request` / `workflow_dispatch` only so `push: [main]` does not double-build (as fixed in `ControlON`).
- **Always configure:**
  - `permissions: contents: write` on the `release` job (and `contents: read` on build jobs).
  - `timeout-minutes` on every job (`5` for `prepare`/`release`, `15` for web/extension, `30` for Windows/Android builds).
  - Caching: `swatinem/rust-cache@v2` (or `cache: true` on `setup-rust-toolchain`), `cache: npm`, and `gradle/actions/setup-gradle@v4` on Android builds.
  - Prefer prebuilt binaries (`taiki-e/install-action@v2` for `cargo-ndk`, `wasm-pack`) over `cargo install`.
- **All-or-nothing releases:** `release` runs only after every platform build job succeeds, writes `checksums-sha256.txt`, creates the tag + GitHub Release (`softprops/action-gh-release@v2`), and commits stamped versions back with `chore(release): vX.Y.Z [skip ci]`.
- **Warning:** do not push workflow edits to `main` while another release run is mid-flight, or GitHub's `GITHUB_TOKEN` will reject the earlier run's tag push with `workflows` / `403`.

## 3. Standard Artifact Names
`{AppName}-{version}-{platform}-{arch}{-kind}.{ext}`:
- Windows NSIS: `Mimora-1.0.9-windows-x64-setup.exe` (skip redundant `.msi` unless required)
- Android: `Savewave-2.0.10-android-universal.apk` (release builds target `arm64-v8a` with R8 `minifyEnabled` + `shrinkResources` enabled only after real-device smoke testing; filename kept standardized for updater compatibility)
  - **UniFFI / JNA R8 rule:** always keep subclasses with `-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod,Exceptions`, `-keep class * extends com.sun.jna.Structure { *; }` (plus `PointerType`, `Union`, `Callback`), `public java.util.List getFieldOrder();`, and `-keep class uniffi.** { *; }`. Keeping only `implements com.sun.jna.**` crashes on launch (hit in `semester v3.2.5`).
- Browser extension: `Trackmark-1.0.4-chrome-extension.zip`, `Trackmark-1.0.4-edge-extension.zip`
- `checksums-sha256.txt`

## 4. Silent Auto-Update & Download Allowlists
- Query `https://api.github.com/repos/kuberbassi/<repo>/releases/latest` 10s after launch and every 6h.
- **Allow BOTH GitHub release CDN hosts:**
  - `https://github.com/kuberbassi/<repo>/releases/download/`
  - `https://objects.githubusercontent.com/`
  - `https://release-assets.githubusercontent.com/` *(GitHub actively redirects release downloads here)*
- Verify `SHA-256` against GitHub's `digest` (or `checksums-sha256.txt`).
- **Desktop (NSIS):** `bundle.windows.nsis.installMode = "currentUser"` (no UAC), silent args `/S /UPDATE /R`, delete downloaded installer on next start.
- **Android (`PackageInstaller`):** `USER_ACTION_NOT_REQUIRED` on Android 12+ (falls back to system prompt on older Android), signed with the single stable release keystore from secrets (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`). Fail loudly if missing.
- **Button spam protection:** synchronous in-flight lock (`useRef` / `AtomicBool` / `@Volatile`), 2.5s cooldown, disabled button state while checking/installing, and single-dialog guard.
- **Landing pages:** Windows/extension buttons resolve direct latest installer URL via GitHub Releases API; **Android buttons open the latest GitHub Release page** (avoids mobile browser stalls at 100% on CDN redirect).

## 5. Startup, Tray & Idle Resource Policy
- **Background/tray utilities** (`ControlON`, `FeatherRPC`, `Mimora`, `PhaseMiX`): optional launch-at-login (`--autostart`, minimized to tray) with toggle in Settings, default ON where appropriate.
- **On-demand apps** (`Savewave`, `Semester`): **NO autostart and NO taskbar tray icon**; closing the window exits cleanly, and a one-shot startup cleanup removes any stale `HKCU\...\Run\<App>` entry left by older builds.
- **All Tauri desktop apps:** use `webview_opt.rs` (`COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW` + process-tree `SetProcessWorkingSetSize` trimming on startup settle and unfocused/minimized idle), pause polling/`requestAnimationFrame` when `document.hidden`, and set `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

## 6. Repository Baseline Hygiene
- Every active repo has: `.github/dependabot.yml` (weekly grouped minor/patch, `open-pull-requests-limit: 3`), `LICENSE`, `.gitignore`, `README.md`.
- Every public binary-distributing repo has: `SECURITY.md` (private reporting via `me@kuberbassi.com` / `kuberbassi.com`) and `docs/RELEASING.md`.
- Every active web app has a minimal `.github/workflows/ci.yml` (`lint` / `test` / `build`, `timeout-minutes: 10`, `permissions: contents: read`).
- Developer credits bar in every GUI app: `© Kuber Bassi` (`kuberbassi.com`) + Phosphor **GitHub** and **Mail** icon buttons.
