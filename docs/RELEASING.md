# Releasing Sonora

Sonora uses a single unified GitHub Actions release pipeline ([release.yml](../.github/workflows/release.yml)) aligned with [RELEASE_STANDARD.md](../RELEASE_STANDARD.md).

## How the pipeline works

1. **Triggers:**
   - Automatic on push to `main` (ignoring `docs/**`, `*.md`, `site/**`, `.github/release-notes/**`; skipped if the commit message contains `[skip ci]`, `[skip deploy]`, or `chore(release)`).
   - Manual via **Actions -> Release -> Run workflow** with input `bump` (`patch` default, `minor`, or `major`).
2. **`prepare` job:**
   - Runs `node scripts/release/next-version.mjs <bump>`.
   - Anchors on the current version line (`0.5.x`) declared in `app/build.gradle.kts` / `launcher/package.json` / `Cargo.toml` so legacy upstream `v1.0.1..v1.2.0` tags never cause an unintended jump.
   - Outputs `version` (`X.Y.Z`) and `tag` (`vX.Y.Z`). Skips automatically if `HEAD` is already tagged or the release already exists.
3. **`android` and `windows` build jobs (parallel):**
   - Each job stamps `X.Y.Z` across every version file using `node scripts/release/set-version.mjs <version>` (including monotonic Android `versionCode = X*1000000 + Y*1000 + Z`).
   - Android builds Rust JNI libraries (`build-android-core.sh`), signs with the official release keystore (fails clearly if missing), runs `testDebugUnitTest assembleRelease`, verifies signer SHA-256 and `versionName`, and stages `Sonora-{version}-android-universal.apk`.
   - Windows builds Tauri v2 NSIS (`currentUser` per-user install), MSI, and portable executables, signs when `WINDOWS_CERT_PFX_BASE64` is configured, and stages standardized artifacts.
4. **`release` job (atomic):**
   - Runs only after BOTH `android` and `windows` succeed (no half releases).
   - Writes `checksums-sha256.txt` (plus detached signature when `DESKTOP_UPDATE_SIGNING_KEY` is configured).
   - Creates tag `vX.Y.Z` and publishes the GitHub Release via `softprops/action-gh-release@v2` with generated notes.
   - Commits the stamped version files back to `main` with `chore(release): vX.Y.Z [skip ci]`.

## Standard artifact names

- `Sonora-{version}-android-universal.apk`
- `Sonora-{version}-windows-x64-setup.exe`
- `Sonora-{version}-windows-x64.msi`
- `Sonora-{version}-windows-x64-portable.exe`
- `checksums-sha256.txt`

## Local scripts

- Preview next version: `node scripts/release/next-version.mjs patch --json`
- Dry-run version stamp: `node scripts/release/set-version.mjs 0.5.1 --dry-run`
- Force `minor` or `major`: run the **Release** workflow manually from GitHub Actions and choose `minor` or `major` for `bump`.

## Manual Windows fallback

[.github/workflows/desktop-release.yml](../.github/workflows/desktop-release.yml) is retained as a `workflow_dispatch`-only manual fallback for rebuilding Windows artifacts for an existing tag.

## Required secrets

| Secret | Used by | Notes |
|---|---|---|
| `SONORA_KEYSTORE_BASE64` (or `ANDROID_KEYSTORE_BASE64`) | Android | Required; base64-encoded release `.jks`/`.keystore`. Build fails if missing. |
| `SONORA_KEYSTORE_PASSWORD` (or `ANDROID_KEYSTORE_PASSWORD`) | Android | Required |
| `SONORA_KEY_ALIAS` (or `ANDROID_KEY_ALIAS`) | Android | Required |
| `SONORA_KEY_PASSWORD` (or `ANDROID_KEY_PASSWORD`) | Android | Required |
| `SONORA_KEYSTORE_SHA256` | Android | Optional; verifies exact signer fingerprint |
| `LASTFM_API_KEY`, `LASTFM_API_SECRET` | Android + Windows | Optional; Last.fm auth integration |
| `DISCORD_APP_ID` (var or secret) | Android + Windows | Optional; Discord Rich Presence |
| `WINDOWS_CERT_PFX_BASE64`, `WINDOWS_CERT_PASSWORD` | Windows | Optional; Authenticode signing |
| `DESKTOP_UPDATE_SIGNING_KEY` | Release checksums | Optional; signs `checksums-sha256.txt` |

## Current updater/autostart status

- **Desktop:** Manual **Check updates** button exists (`check_app_update` in `launcher/src-tauri/src/integrations.rs`), and `bundle.windows.nsis.installMode` is now `"currentUser"`. Silent background download + SHA-256 verify + NSIS `/S /UPDATE /R` relaunch and HKCU launch-at-login (`--autostart`) are not yet implemented.
- **Android:** `UpdateCheck.kt` checks `releases/latest` on app start and periodically. Unattended `PackageInstaller` (`USER_ACTION_NOT_REQUIRED`) installation is not yet wired.
