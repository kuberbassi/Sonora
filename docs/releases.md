# Releases, Signing & Updater Standard

Single release reference for Sonora, combining the pipeline/signing runbook, cross-app release standard, and remaining CI integration checklist (replacing the former `docs/RELEASING.md`, `RELEASE_STANDARD.md`, and `RELEASE_INTEGRATION_GUIDE.md`).

---

## 1. Unified Pipeline (`.github/workflows/release.yml`)

- **Triggers:** push to `release` (ignoring `docs/**`, `*.md`, `site/**`, `.github/release-notes/**`, and commits with `[skip ci]`, `[skip deploy]`, or `chore(release)`) plus manual **Actions -> Release -> Run workflow** (`bump`: `patch` default | `minor` | `major`). Normal development pushes to `main` do not trigger release builds; push/fast-forward `release` alongside `main` when ready to deploy.
- **Concurrency:** `group: release`, `cancel-in-progress: false`. Never push workflow edits to `release` while another release run is mid-flight, or GitHub rejects the earlier run's tag/version push with `403`.
- **`prepare` job:** runs `node scripts/release/next-version.mjs <bump>`, anchored on the current version line (`0.5.x`) in `app/build.gradle.kts` / `launcher/package.json` / `Cargo.toml`. Skips if `HEAD` is already tagged.
- **`android` + `windows` jobs (parallel):**
  - Stamp strict 3-part SemVer (`X.Y.Z`) via `node scripts/release/set-version.mjs <version>` (monotonic Android `versionCode = X*1000000 + Y*1000 + Z`).
  - Android builds Rust JNI libraries (`scripts/build-android-core.sh`), builds host `sonora-core` for JVM unit tests, signs with the release keystore, enforces `SONORA_KEYSTORE_SHA256`, rejects `CN=Android Debug`, and stages `Sonora-{version}-android-universal.apk`.
  - Windows builds Tauri v2 NSIS (`installMode = "currentUser"`), MSI, and portable executables (Authenticode-signed when `WINDOWS_CERT_PFX_BASE64` is configured).
- **`release` job (atomic):** runs only after both platform builds succeed; writes `checksums-sha256.txt` + detached Ed25519 signature `checksums-sha256.txt.sig`; creates tag `vX.Y.Z` and GitHub Release via `softprops/action-gh-release@v2`; commits stamped versions back with `chore(release): vX.Y.Z [skip ci]`.
- **Manual fallback:** [.github/workflows/desktop-release.yml](../.github/workflows/desktop-release.yml) rebuilds Windows artifacts for an existing tag (`workflow_dispatch`).

### Standard Artifact Names
- `Sonora-{version}-android-universal.apk`
- `Sonora-{version}-windows-x64-setup.exe`
- `Sonora-{version}-windows-x64.msi`
- `Sonora-{version}-windows-x64-portable.exe`
- `checksums-sha256.txt`
- `checksums-sha256.txt.sig`

### Local Release Scripts
- Preview next version: `node scripts/release/next-version.mjs patch --json`
- Dry-run version stamp: `node scripts/release/set-version.mjs 0.5.2 --dry-run`

---

## 2. Secrets

| Secret | Used by | Requirement / Notes |
|---|---|---|
| `SONORA_KEYSTORE_BASE64` (or `ANDROID_KEYSTORE_BASE64`) | Android | Required; base64 release `.jks`/`.keystore` |
| `SONORA_KEYSTORE_PASSWORD` (or `ANDROID_KEYSTORE_PASSWORD`) | Android | Required |
| `SONORA_KEY_ALIAS` (or `ANDROID_KEY_ALIAS`) | Android | Required |
| `SONORA_KEY_PASSWORD` (or `ANDROID_KEY_PASSWORD`) | Android | Required |
| `SONORA_KEYSTORE_SHA256` | Android | Required; 64-hex Signer #1 SHA-256 pin; rejects debug cert |
| `DESKTOP_UPDATE_SIGNING_KEY` | Release checksums | Required (fail-closed); PKCS#8 Ed25519 private key matching `keys/desktop-update-ed25519.pem` |
| `LASTFM_API_KEY`, `LASTFM_API_SECRET` | Android + Windows | Optional; Last.fm auth (free-tier 4-endpoint flow) |
| `DISCORD_APP_ID` (var or secret) | Android + Windows | Optional; Discord Rich Presence |
| `WINDOWS_CERT_PFX_BASE64`, `WINDOWS_CERT_PASSWORD` | Windows | Optional; Authenticode code signing |

---

## 3. Update Verification & Signing

- **Public key:** [../keys/desktop-update-ed25519.pem](../keys/desktop-update-ed25519.pem) (committed in Git, embedded into Windows release builds by `launcher/src-tauri/build.rs`).
- **Windows updater (`launcher/src-tauri/src/updater.rs`):** checks ~10s after start and every 6h; requires `checksums-sha256.txt` + `checksums-sha256.txt.sig` verified via `ring::signature::ED25519`; rejects duplicate conflicting entries; cross-checks GitHub `digest`; checks SHA-256 and size; launches NSIS `/S /UPDATE /R`; removes stale installers on next start. Debug/local builds without an embedded key disable silent auto-install.
- **Android updater (`core/src/main/java/com/sonora/data/Updater.kt`):** restricts downloads to `https://github.com/kuberbassi/Sonora/releases/download/...`, validates strict 64-hex SHA-256 manifest entries, cross-checks GitHub `digest`, and uses `PackageInstaller` (`USER_ACTION_NOT_REQUIRED` on Android 12+ with prompt fallback).
- **Post-redirect CDN allowlist rule:** if either updater ever inspects post-redirect final URLs, allow both `https://objects.githubusercontent.com/` and `https://release-assets.githubusercontent.com/`.
- **Landing page rule (`site/index.html`):** Windows links resolve the direct latest `.exe`; Android links open the latest GitHub Release page (avoids mobile browser stalls at 100%).
- **UI spam guard:** keep synchronous in-flight lock (`useRef` / `AtomicBool` / `UpdateLock`), 2.5s cooldown, disabled state while active, and single-dialog guard.

### Key Rotation
- **Ed25519 desktop update key:** run `bash scripts/release/new-desktop-update-key.sh` locally, commit only the new `keys/desktop-update-ed25519.pem`, update GitHub secret `DESKTOP_UPDATE_SIGNING_KEY`, and cut a release (`scripts/release/sign-update-sums.sh` verifies key match before publishing). Older installs lacking the new public key must download the transition release manually.
- **Android release keystore:** keep the original keystore backed up offline; changing Signer #1 blocks in-place upgrades. If unavoidable, update all 4 keystore secrets + `SONORA_KEYSTORE_SHA256` and instruct users to export Backup v2 first.

### Local Verification Commands
```bash
# Android APK signature and package identity
"$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --print-certs Sonora-0.5.1-android-universal.apk
"$ANDROID_HOME/build-tools/36.0.0/aapt" dump badging Sonora-0.5.1-android-universal.apk | head -n 1

# Release artifact checksums
sha256sum -c checksums-sha256.txt

# Detached Ed25519 signature verification
base64 -d checksums-sha256.txt.sig > /tmp/sums.sig
openssl pkeyutl -verify -pubin -inkey keys/desktop-update-ed25519.pem -rawin -in checksums-sha256.txt -sigfile /tmp/sums.sig
rm -f /tmp/sums.sig
```

---

## 4. Release Standard & Open Integration Items

Standards applied across Kuber Bassi apps:
- **R8 / JNA / UniFFI rule:** preserve `-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod,Exceptions` and subclass keeps (`extends com.sun.jna.Structure`, `PointerType`, `Union`, `Callback`, `getFieldOrder()`, `uniffi.**`).
- **Tauri idle/release baseline:** `webview_opt.rs` working-set trim on idle, paused animations/polling when hidden, optional tray/autostart (enabled for Sonora as a music player), and workspace `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`).
- **Credits bar:** `© Kuber Bassi` (`kuberbassi.com`) + GitHub and Mail icon actions.

**Remaining Sonora integration checklist:**
- [x] Added `.github/dependabot.yml` (weekly grouped npm/cargo, monthly actions) and `SECURITY.md` (private reporting via `me@kuberbassi.com`).
- [x] Added `swatinem/rust-cache@v2` to `release.yml` (`android` and `windows`) and `git pull --rebase origin release` before the bot version-stamp push (note: `release.yml` stamps back to `release`).
- [x] Added `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`) to root `Cargo.toml` (verified via `cargo check --release -p sonora-core --offline`; Windows WASAPI + Android JNI release runtime verification pending next release run).
- [x] Added optional `-PrequireReleaseSigning=true` guard in `app/build.gradle.kts` (preserves debug fallback when unset locally).
- [x] Updated `ci.yml` `build` job with Rust toolchain, `swatinem/rust-cache@v2`, `scripts/build-android-core.sh`, and host `sonora-core` build steps.
- [ ] Decide whether to keep `.msi`, `desktop-release.yml`, and universal Android ABIs vs `arm64-v8a`.
- [ ] Verify post-redirect CDN allowlisting, button-spam cooldowns, and `site/index.html` Android/Windows links.
- [ ] Keep `fastlane/metadata/android/en-US/changelogs/<versionCode>.txt` updated per release.
