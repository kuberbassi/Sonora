# Release + Auto-Update Standard (all apps)

Reference implementation for the updater: Mimora (`Mimora/src-tauri/src/updater.rs`, `Mimora/src/hooks/useUpdater.ts`).

## 1. Versioning
- Strict 3-part semver, patch-incrementing: 2.0.3 -> 2.0.4 (never 0.1 style bumps unless manually dispatched with bump=minor/major).
- Next version = highest existing `v*` tag, patch + 1. Tags are `vX.Y.Z`.
- Single script `scripts/release/set-version.mjs <version>` (Node, no deps) stamps every version file of the project (package.json, Cargo.toml, tauri.conf.json, gradle versionName + versionCode = X*1000000+Y*1000+Z or similar monotonic, manifest.json...). Plus `scripts/release/next-version.mjs` that prints the next version from git tags (bump arg: patch|minor|major, default patch).

## 2. Workflow `.github/workflows/release.yml` (fully automatic)
- Triggers: push to `main` (paths-ignore: docs, *.md, site/**, .github/release-notes/**; skip when head commit message contains `[skip ci]` or `chore(release)`), plus `workflow_dispatch` with input `bump` (patch default|minor|major).
- Job `prepare`: compute next version via next-version.mjs; output `version`, `tag`. Skip everything if HEAD already is tagged / nothing changed since last tag.
- Build jobs run in parallel, ONLY for the platforms that project really has (windows / android / linux / macos / browser-extension zip). Each stamps version with set-version.mjs, builds, and renames artifacts to the standard name, uploads as workflow artifact.
- Job `release` (needs: all build jobs; runs only if all succeeded): downloads artifacts, writes `checksums-sha256.txt`, creates tag + GitHub Release (softprops/action-gh-release@v2, generate_release_notes true), then commits the stamped version files back to main with message `chore(release): vX.Y.Z [skip ci]` (use GITHUB_TOKEN, permissions contents: write). Release is created only after ALL builds are green; no half releases.
- Concurrency group `release`, cancel-in-progress false.
- Keep existing CI/quality/pages workflows; remove/merge old per-platform release workflows (android.yml/windows.yml release steps) so there is ONE release pipeline.

## 3. Standard artifact names (version in every name)
`{AppName}-{version}-{platform}-{arch}{-kind}.{ext}` with AppName as PascalCase product name, no spaces:
- Windows NSIS: `Mimora-1.0.5-windows-x64-setup.exe`
- Windows MSI (optional): `Mimora-1.0.5-windows-x64.msi`
- Android: `Mimora-1.0.5-android-universal.apk` (NOT app-release.apk / app-debug.apk). AAB if present: `...-android.aab`
- Linux / macOS if present: `-linux-x64.AppImage|.deb`, `-macos-arm64.dmg`
- Extension: `Trackmark-1.0.5-chrome-extension.zip`
- `checksums-sha256.txt`

## 4. Desktop silent one-click auto-update (Mimora model)
- On app start (after ~10s delay) and every 6h: query `https://api.github.com/repos/kuberbassi/<repo>/releases/latest`, compare semver tuples, pick asset by suffix `-windows-x64-setup.exe`, verify GitHub `digest` sha256, restrict download URL to the repo's release URLs.
- Setting `autoUpdate` default ON. When on: download in background, verify, then run installer SILENTLY: NSIS `/S /UPDATE /R` (silent, preserve data, relaunch app); installs per-user (`bundle.windows.nsis.installMode = "currentUser"`) so no UAC prompt. App exits itself right before spawning installer. No dialogs, no user action.
- Manual "Check for updates" button in settings still exists and, when autoUpdate is on, installs immediately when found.
- Delete downloaded installer after next successful start.

## 5. Startup
- Desktop apps register launch-at-login (tauri-plugin-autostart or Rust equivalent / HKCU Run key), default ON, starting minimized to tray/hidden (flag `--autostart`), with toggle in settings. The first-run enables it. Update check runs at that startup too.

## 6. Android (if the project has an Android app)
- In-app updater (Kotlin): on app start + periodic WorkManager (6h) fetch latest GitHub release, pick `*-android-universal.apk`, verify sha256, download, install through `PackageInstaller` session with `setRequireUserAction(USER_ACTION_NOT_REQUIRED)` (Android 12+ => truly unattended after first install when we are the installer of record), `REQUEST_INSTALL_PACKAGES` permission; fallback to the system install prompt on older Android. Optional run-at-boot WorkManager/BOOT_COMPLETED receiver for checks.
- APKs MUST be signed with one stable release keystore from secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` (decode in the workflow). If secrets missing, fail the build clearly (do not silently ship debug-signed).
- versionName = release version, versionCode monotonic as above.

## 7. Rules for you
- Edit files in your project only. Do NOT git commit, push, tag, or trigger any release. Do not touch other projects.
- Validate what you can locally: YAML parse, `node` scripts dry run (`next-version.mjs`, `set-version.mjs` on a temp copy/git checkout restore), `cargo check` / `tsc` / gradle only if quick. Don't leave build junk.
- Add `docs/RELEASING.md` (short): how the pipeline works, required secrets, how to force minor/major.
- Reuse the existing project conventions (e.g. app-specific secrets such as Mimora's MIMORA_KLIPY_API_KEY) when porting build steps.
- Finish with a SHORT report: files changed, what you could not verify, secrets the user must add.
