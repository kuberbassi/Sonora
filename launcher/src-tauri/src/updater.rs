//! Background silent auto-updater for Windows Desktop (NSIS per-user installs).
//!
//! Design (docs/releases.md):
//! - Checks ~10s after startup and every 6h while running.
//! - Uses strict 3-part semver comparison against `CARGO_PKG_VERSION`.
//! - Restricts downloads to `https://github.com/kuberbassi/Sonora/releases/download/...`.
//! - Requires detached Ed25519 signature verification over `checksums-sha256.txt`
//!   using `keys/desktop-update-ed25519.pem` embedded at build time, plus SHA-256
//!   verification (cross-checked against GitHub asset `digest` when present).
//!   Builds without an embedded public key refuse unattended silent install and
//!   direct the user to the official release page.
//! - Downloads to `.part` with timeout, retry, cancellation, and atomic rename.
//! - Launches NSIS installer with `/S /UPDATE /R` and exits cleanly so user data is preserved.
//! - Deletes stale downloaded installers on startup.

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use ring::digest::{Context as DigestContext, SHA256};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

pub const DEFAULT_RELEASE_API: &str = "https://api.github.com/repos/kuberbassi/Sonora/releases/latest";
const TRUSTED_DOWNLOAD_PREFIX: &str = "/kuberbassi/Sonora/releases/download/";
const TRUSTED_TAG_PREFIX: &str = "/kuberbassi/Sonora/releases/tag/";
const STARTUP_DELAY: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const MAX_DOWNLOAD_RETRIES: u32 = 3;
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;
/// Standard ASN.1 DER SubjectPublicKeyInfo prefix for a 32-byte Ed25519 public key.
const ED25519_SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];
/// PEM-encoded Ed25519 public key embedded from `keys/desktop-update-ed25519.pem` at build time.
/// Empty when the key has not been committed yet (unattended installs are refused in that case).
pub const UPDATE_PUBLIC_KEY_PEM: &str = include_str!(concat!(env!("OUT_DIR"), "/update_pubkey.pem"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedAsset {
    pub name: String,
    pub url: String,
    pub size_bytes: u64,
    pub digest_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub notes: String,
    pub installer: Option<SelectedAsset>,
    pub checksums: Option<SelectedAsset>,
    pub checksums_sig: Option<SelectedAsset>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdaterSnapshot {
    pub status: String, // idle | checking | up_to_date | available | downloading | verifying | installing | error | cancelled
    pub current_version: String,
    pub latest_version: Option<String>,
    pub release_url: Option<String>,
    pub notes: Option<String>,
    pub progress: f32,
    pub error: Option<String>,
    pub signature_key_present: bool,
    pub signature_verified: bool,
}

impl Default for UpdaterSnapshot {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            latest_version: None,
            release_url: None,
            notes: None,
            progress: 0.0,
            error: None,
            signature_key_present: !UPDATE_PUBLIC_KEY_PEM.trim().is_empty(),
            signature_verified: false,
        }
    }
}

struct UpdaterController {
    snapshot: Mutex<UpdaterSnapshot>,
    cancel_flag: AtomicBool,
    busy: AtomicBool,
    cache_dir: PathBuf,
}

static CONTROLLER: OnceLock<Arc<UpdaterController>> = OnceLock::new();

fn controller(cache_dir: Option<PathBuf>) -> Arc<UpdaterController> {
    CONTROLLER
        .get_or_init(|| {
            Arc::new(UpdaterController {
                snapshot: Mutex::new(UpdaterSnapshot::default()),
                cancel_flag: AtomicBool::new(false),
                busy: AtomicBool::new(false),
                cache_dir: cache_dir.unwrap_or_else(|| std::env::temp_dir().join("sonora-updates")),
            })
        })
        .clone()
}

pub fn current_snapshot() -> UpdaterSnapshot {
    CONTROLLER
        .get()
        .and_then(|c| c.snapshot.lock().ok().map(|g| g.clone()))
        .unwrap_or_default()
}

pub fn cancel_download() {
    if let Some(c) = CONTROLLER.get() {
        c.cancel_flag.store(true, Ordering::SeqCst);
    }
}

fn set_status(app: &AppHandle, c: &UpdaterController, mutate: impl FnOnce(&mut UpdaterSnapshot)) {
    let snap = {
        let Ok(mut g) = c.snapshot.lock() else { return };
        mutate(&mut g);
        g.clone()
    };
    let _ = app.emit("sonora://update-status", snap);
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    let core = cleaned.split('-').next()?.trim();
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u64>().ok()?;
    let min = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let pat = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((maj, min, pat))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_semver(candidate), parse_semver(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}

pub fn is_trusted_release_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    if !host.eq_ignore_ascii_case("github.com") {
        return false;
    }
    let path = parsed.path();
    path.starts_with(TRUSTED_DOWNLOAD_PREFIX) || path.starts_with(TRUSTED_TAG_PREFIX)
}

pub fn is_trusted_download_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("github.com"))
        && parsed.path().starts_with(TRUSTED_DOWNLOAD_PREFIX)
}

fn parse_digest_sha256(val: Option<&str>) -> Option<String> {
    let s = val?.trim();
    let hex = s
        .strip_prefix("sha256:")
        .or_else(|| s.strip_prefix("SHA256:"))
        .unwrap_or(s);
    if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn parse_ed25519_public_key_pem(pem: &str) -> Result<[u8; 32], String> {
    let trimmed = pem.trim();
    if trimmed.is_empty() {
        return Err("No embedded Ed25519 update public key".into());
    }
    let body = trimmed
        .strip_prefix("-----BEGIN PUBLIC KEY-----")
        .and_then(|rest| rest.strip_suffix("-----END PUBLIC KEY-----"))
        .ok_or_else(|| "Update public key is not a valid PEM SubjectPublicKeyInfo block".to_string())?;
    let compact: String = body.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let der = BASE64_STANDARD
        .decode(compact.as_bytes())
        .map_err(|_| "Update public key PEM contains invalid base64".to_string())?;
    if der.len() != ED25519_SPKI_PREFIX.len() + 32
        || der[..ED25519_SPKI_PREFIX.len()] != ED25519_SPKI_PREFIX
    {
        return Err("Update public key is not a valid Ed25519 SPKI key".into());
    }
    let mut raw = [0u8; 32];
    raw.copy_from_slice(&der[ED25519_SPKI_PREFIX.len()..]);
    Ok(raw)
}

pub fn verify_checksum_signature(
    sums_bytes: &[u8],
    sig_text: &str,
    public_key_pem: &str,
) -> Result<(), String> {
    let raw_key = parse_ed25519_public_key_pem(public_key_pem)?;
    let sig_compact = sig_text.trim();
    if sig_compact.is_empty() {
        return Err("Detached update signature is empty".into());
    }
    let sig_bytes = BASE64_STANDARD
        .decode(sig_compact.as_bytes())
        .map_err(|_| "Detached update signature is not valid base64".to_string())?;
    if sig_bytes.len() != 64 {
        return Err("Detached update signature has invalid length".into());
    }
    UnparsedPublicKey::new(&ED25519, &raw_key)
        .verify(sums_bytes, &sig_bytes)
        .map_err(|_| "Detached Ed25519 signature verification failed".to_string())
}

pub fn parse_expected_sha256_strict(sums_text: &str, filename: &str) -> Result<String, String> {
    let mut found: Option<String> = None;
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut iter = trimmed.split_whitespace();
        let Some(hash) = iter.next() else { continue };
        let Some(name_raw) = iter.next() else { continue };
        let name = name_raw.trim_start_matches('*');
        if !name.eq_ignore_ascii_case(filename) {
            continue;
        }
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("Invalid SHA-256 entry for {filename}"));
        }
        let normalized = hash.to_ascii_lowercase();
        if let Some(ref prev) = found {
            if prev != &normalized {
                return Err(format!("Conflicting SHA-256 entries for {filename}"));
            }
        } else {
            found = Some(normalized);
        }
    }
    found.ok_or_else(|| format!("No SHA-256 entry found for {filename}"))
}

#[cfg(test)]
pub fn parse_expected_sha256(sums_text: &str, filename: &str) -> Option<String> {
    parse_expected_sha256_strict(sums_text, filename).ok()
}

pub fn resolve_verified_manifest_sha256(
    sums_bytes: &[u8],
    sig_text: &str,
    public_key_pem: &str,
    filename: &str,
    github_digest_sha256: Option<&str>,
) -> Result<String, String> {
    verify_checksum_signature(sums_bytes, sig_text, public_key_pem)?;
    let sums_text = std::str::from_utf8(sums_bytes)
        .map_err(|_| "Signed checksum manifest is not valid UTF-8".to_string())?;
    let manifest_sha = parse_expected_sha256_strict(sums_text, filename)?;
    if let Some(gh_sha) = github_digest_sha256 {
        if !manifest_sha.eq_ignore_ascii_case(gh_sha) {
            return Err("GitHub asset digest disagrees with signed checksum manifest".into());
        }
    }
    Ok(manifest_sha)
}

pub fn parse_github_release(body: &Value) -> Option<ReleaseInfo> {
    if body.get("draft").and_then(Value::as_bool) == Some(true)
        || body.get("prerelease").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let tag_name = body.get("tag_name").and_then(Value::as_str)?.trim().to_string();
    let version = tag_name.strip_prefix('v').unwrap_or(&tag_name).to_string();
    parse_semver(&version)?;
    let html_url = body
        .get("html_url")
        .and_then(Value::as_str)
        .filter(|u| is_trusted_release_url(u))
        .unwrap_or("https://github.com/kuberbassi/Sonora/releases")
        .to_string();
    let notes = body
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let assets = body
        .get("assets")
        .and_then(Value::as_array)
        .map(|arr| arr.as_slice())
        .unwrap_or(&[]);

    let mut installer: Option<SelectedAsset> = None;
    let mut checksums: Option<SelectedAsset> = None;
    let mut checksums_sig: Option<SelectedAsset> = None;
    for a in assets {
        let Some(name) = a.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = a.get("browser_download_url").and_then(Value::as_str) else {
            continue;
        };
        if !is_trusted_download_url(url) {
            continue;
        }
        let size_bytes = a.get("size").and_then(Value::as_u64).unwrap_or(0);
        let digest_sha256 = parse_digest_sha256(a.get("digest").and_then(Value::as_str));

        if installer.is_none() && name.ends_with("-windows-x64-setup.exe") {
            installer = Some(SelectedAsset {
                name: name.to_string(),
                url: url.to_string(),
                size_bytes,
                digest_sha256,
            });
        } else if checksums.is_none()
            && (name.eq_ignore_ascii_case("checksums-sha256.txt")
                || name.ends_with("-desktop-SHA256SUMS.txt")
                || name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        {
            checksums = Some(SelectedAsset {
                name: name.to_string(),
                url: url.to_string(),
                size_bytes,
                digest_sha256: None,
            });
        } else if checksums_sig.is_none()
            && (name.eq_ignore_ascii_case("checksums-sha256.txt.sig")
                || name.ends_with("-desktop-SHA256SUMS.txt.sig")
                || name.eq_ignore_ascii_case("SHA256SUMS.txt.sig"))
        {
            checksums_sig = Some(SelectedAsset {
                name: name.to_string(),
                url: url.to_string(),
                size_bytes,
                digest_sha256: None,
            });
        }
    }

    if let (Some(sums), Some(sig)) = (&checksums, &checksums_sig) {
        if !sig.name.eq_ignore_ascii_case(&format!("{}.sig", sums.name)) {
            checksums_sig = None;
        }
    }

    Some(ReleaseInfo {
        version,
        tag_name,
        html_url,
        notes,
        installer,
        checksums,
        checksums_sig,
    })
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| format!("Could not open file: {e}"))?;
    let mut ctx = DigestContext::new(&SHA256);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    Ok(hex_lower(ctx.finish().as_ref()))
}

pub fn cleanup_old_installers(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name.ends_with(".exe") || name.ends_with(".part") {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn verify_downloaded_installer(
    path: &Path,
    expected_size: u64,
    expected_sha256: &str,
) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Missing downloaded installer: {e}"))?;
    if expected_size > 0 && meta.len() != expected_size {
        let _ = std::fs::remove_file(path);
        return Err(format!(
            "Downloaded size mismatch (expected {expected_size} bytes, got {})",
            meta.len()
        ));
    }
    if expected_sha256.len() != 64 || !expected_sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        let _ = std::fs::remove_file(path);
        return Err("Missing or invalid SHA-256 checksum; refusing to install".into());
    }
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        let _ = std::fs::remove_file(path);
        return Err("Checksum mismatch; downloaded installer removed".into());
    }
    Ok(())
}

pub async fn fetch_latest_release(client: &reqwest::Client, endpoint: &str) -> Result<Option<ReleaseInfo>, String> {
    let resp = client
        .get(endpoint)
        .timeout(Duration::from_secs(15))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", format!("Sonora-Desktop/{}", env!("CARGO_PKG_VERSION")))
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(format!("GitHub answered HTTP {}", resp.status().as_u16()));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid release JSON: {e}"))?;
    Ok(parse_github_release(&body))
}

async fn fetch_small_bytes(
    client: &reqwest::Client,
    url: &str,
    label: &str,
) -> Result<Vec<u8>, String> {
    if !is_trusted_download_url(url) {
        return Err(format!("Untrusted {label} URL"));
    }
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(15))
        .header("User-Agent", format!("Sonora-Desktop/{}", env!("CARGO_PKG_VERSION")))
        .send()
        .await
        .map_err(|e| format!("Could not fetch {label}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{label} download returned HTTP {}", resp.status().as_u16()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Could not read {label}: {e}"))?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(format!("{label} exceeded maximum allowed size"));
    }
    Ok(bytes.to_vec())
}

async fn resolve_expected_sha256(
    client: &reqwest::Client,
    release: &ReleaseInfo,
    installer: &SelectedAsset,
    public_key_pem: &str,
) -> Result<String, String> {
    if public_key_pem.trim().is_empty() {
        return Err(
            "This build has no embedded Ed25519 update public key; refusing unattended install. Download from the release page."
                .into(),
        );
    }
    let sums = release
        .checksums
        .as_ref()
        .ok_or_else(|| "Release has no checksums-sha256.txt manifest; refusing unverified install".to_string())?;
    let sig = release
        .checksums_sig
        .as_ref()
        .ok_or_else(|| "Release has no detached Ed25519 signature; refusing unverified install".to_string())?;
    if !sig.name.eq_ignore_ascii_case(&format!("{}.sig", sums.name)) {
        return Err("Signature asset name does not match checksum manifest".into());
    }
    let sums_bytes = fetch_small_bytes(client, &sums.url, "checksums").await?;
    let sig_bytes = fetch_small_bytes(client, &sig.url, "checksum signature").await?;
    let sig_text = std::str::from_utf8(&sig_bytes)
        .map_err(|_| "Detached update signature is not valid UTF-8".to_string())?;
    resolve_verified_manifest_sha256(
        &sums_bytes,
        sig_text,
        public_key_pem,
        &installer.name,
        installer.digest_sha256.as_deref(),
    )
}

async fn download_and_verify(
    app: &AppHandle,
    c: &UpdaterController,
    client: &reqwest::Client,
    release: &ReleaseInfo,
) -> Result<PathBuf, String> {
    let installer = release
        .installer
        .as_ref()
        .ok_or_else(|| "Release has no Windows x64 NSIS setup installer".to_string())?;
    if !is_trusted_download_url(&installer.url) {
        return Err("Refusing to download installer from untrusted URL".into());
    }
    std::fs::create_dir_all(&c.cache_dir)
        .map_err(|e| format!("Could not create update cache folder: {e}"))?;
    cleanup_old_installers(&c.cache_dir);

    let expected_sha = resolve_expected_sha256(client, release, installer, UPDATE_PUBLIC_KEY_PEM).await?;
    set_status(app, c, |s| s.signature_verified = true);
    let part_path = c.cache_dir.join(format!("{}.part", installer.name));
    let final_path = c.cache_dir.join(&installer.name);

    let mut last_err = String::from("Download failed");
    for attempt in 1..=MAX_DOWNLOAD_RETRIES {
        if c.cancel_flag.load(Ordering::SeqCst) {
            let _ = std::fs::remove_file(&part_path);
            return Err("cancelled".into());
        }
        set_status(app, c, |s| {
            s.status = "downloading".to_string();
            s.latest_version = Some(release.version.clone());
            s.release_url = Some(release.html_url.clone());
            s.progress = 0.0;
            s.error = None;
        });

        let mut resp = match client
            .get(&installer.url)
            .timeout(Duration::from_secs(180))
            .header("User-Agent", format!("Sonora-Desktop/{}", env!("CARGO_PKG_VERSION")))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                last_err = format!("HTTP {}", r.status().as_u16());
                tokio::time::sleep(Duration::from_secs(u64::from(attempt) * 2)).await;
                continue;
            }
            Err(e) => {
                last_err = e.to_string();
                tokio::time::sleep(Duration::from_secs(u64::from(attempt) * 2)).await;
                continue;
            }
        };

        let total = resp.content_length().unwrap_or(installer.size_bytes);
        let mut out = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("Could not create temp installer file: {e}"))?;
        let mut done: u64 = 0;
        let mut failed = false;
        while let Some(chunk_res) = resp.chunk().await.transpose() {
            if c.cancel_flag.load(Ordering::SeqCst) {
                drop(out);
                let _ = std::fs::remove_file(&part_path);
                return Err("cancelled".into());
            }
            match chunk_res {
                Ok(chunk) => {
                    if let Err(e) = out.write_all(&chunk).await {
                        last_err = format!("Disk write error: {e}");
                        failed = true;
                        break;
                    }
                    done = done.saturating_add(chunk.len() as u64);
                    if total > 0 {
                        let p = (done as f32 / total as f32).clamp(0.0, 1.0);
                        set_status(app, c, |s| s.progress = p);
                    }
                }
                Err(e) => {
                    last_err = format!("Interrupted download: {e}");
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            drop(out);
            let _ = std::fs::remove_file(&part_path);
            tokio::time::sleep(Duration::from_secs(u64::from(attempt) * 2)).await;
            continue;
        }
        out.flush()
            .await
            .map_err(|e| format!("Could not flush installer file: {e}"))?;
        drop(out);

        set_status(app, c, |s| {
            s.status = "verifying".to_string();
            s.progress = 1.0;
        });
        let expected_len = if installer.size_bytes > 0 {
            installer.size_bytes
        } else {
            total
        };
        verify_downloaded_installer(&part_path, expected_len, &expected_sha)?;
        std::fs::rename(&part_path, &final_path)
            .map_err(|e| format!("Could not finalize installer file: {e}"))?;
        return Ok(final_path);
    }

    let _ = std::fs::remove_file(&part_path);
    Err(last_err)
}

#[cfg(windows)]
fn launch_silent_nsis_installer(installer_path: &Path) -> Result<(), String> {
    std::process::Command::new(installer_path)
        .args(["/S", "/UPDATE", "/R"])
        .spawn()
        .map_err(|e| format!("Could not start installer: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn launch_silent_nsis_installer(_installer_path: &Path) -> Result<(), String> {
    Err("Silent NSIS updates are only supported on Windows".into())
}

pub async fn check_and_maybe_install(
    app: &AppHandle,
    client: &reqwest::Client,
    endpoint: &str,
    install_if_available: bool,
) -> Result<Option<ReleaseInfo>, String> {
    let cache_dir = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("sonora-updates"))
        .join("updates");
    let c = controller(Some(cache_dir));
    if c.busy.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    c.cancel_flag.store(false, Ordering::SeqCst);

    let res: Result<Option<ReleaseInfo>, String> = async {
        set_status(app, &c, |s| {
            s.status = "checking".to_string();
            s.error = None;
        });
        let Some(release) = fetch_latest_release(client, endpoint).await? else {
            set_status(app, &c, |s| s.status = "up_to_date".to_string());
            return Ok(None);
        };
        if !is_newer(&release.version, env!("CARGO_PKG_VERSION")) {
            set_status(app, &c, |s| {
                s.status = "up_to_date".to_string();
                s.latest_version = Some(release.version.clone());
            });
            return Ok(None);
        }
        set_status(app, &c, |s| {
            s.status = "available".to_string();
            s.latest_version = Some(release.version.clone());
            s.release_url = Some(release.html_url.clone());
            s.notes = Some(release.notes.clone());
            s.signature_key_present = !UPDATE_PUBLIC_KEY_PEM.trim().is_empty();
            s.signature_verified = false;
        });
        if install_if_available && cfg!(windows) {
            let path = download_and_verify(app, &c, client, &release).await?;
            set_status(app, &c, |s| s.status = "installing".to_string());
            launch_silent_nsis_installer(&path)?;
            app.exit(0);
        }
        Ok(Some(release))
    }
    .await;

    if let Err(ref e) = res {
        set_status(app, &c, |s| {
            s.status = if e == "cancelled" {
                "cancelled".to_string()
            } else {
                "error".to_string()
            };
            s.error = if e == "cancelled" {
                None
            } else {
                Some(e.clone())
            };
        });
    }
    c.busy.store(false, Ordering::SeqCst);
    res
}

pub fn start_background_updater(app: AppHandle) {
    let cache_dir = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("sonora-updates"))
        .join("updates");
    let _ = controller(Some(cache_dir.clone()));
    cleanup_old_installers(&cache_dir);

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            let (endpoint_opt, auto_update, client) = {
                let st = app.state::<crate::state::AppState>();
                let cfg = st.config.read().await.clone();
                (
                    cfg.endpoints.update_check_url,
                    cfg.auto_update,
                    st.ytm.http_client().clone(),
                )
            };
            if let Some(ep) = endpoint_opt.filter(|u| u.starts_with("https://")) {
                let _ = check_and_maybe_install(&app, &client, &ep, auto_update).await;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compares_semver_tuples_properly() {
        assert!(is_newer("0.5.1", "0.5.0"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.9.99"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
        assert!(!is_newer("invalid", "0.5.0"));
    }

    #[test]
    fn selects_windows_nsis_asset_and_rejects_untrusted_urls() {
        let valid_sha = "a".repeat(64);
        let payload = json!({
            "tag_name": "v0.5.1",
            "html_url": "https://github.com/kuberbassi/Sonora/releases/tag/v0.5.1",
            "body": "Notes",
            "assets": [
                {
                    "name": "Sonora-0.5.1-windows-x64.msi",
                    "browser_download_url": "https://github.com/kuberbassi/Sonora/releases/download/v0.5.1/Sonora-0.5.1-windows-x64.msi",
                    "size": 100
                },
                {
                    "name": "Sonora-0.5.1-windows-x64-setup.exe",
                    "browser_download_url": "https://evil.example/Sonora-0.5.1-windows-x64-setup.exe",
                    "size": 200
                },
                {
                    "name": "Sonora-0.5.1-windows-x64-setup.exe",
                    "browser_download_url": "https://github.com/kuberbassi/Sonora/releases/download/v0.5.1/Sonora-0.5.1-windows-x64-setup.exe",
                    "size": 250,
                    "digest": format!("sha256:{valid_sha}")
                },
                {
                    "name": "checksums-sha256.txt",
                    "browser_download_url": "https://github.com/kuberbassi/Sonora/releases/download/v0.5.1/checksums-sha256.txt",
                    "size": 90
                },
                {
                    "name": "checksums-sha256.txt.sig",
                    "browser_download_url": "https://github.com/kuberbassi/Sonora/releases/download/v0.5.1/checksums-sha256.txt.sig",
                    "size": 88
                }
            ]
        });
        let rel = parse_github_release(&payload).unwrap();
        assert_eq!(rel.version, "0.5.1");
        let inst = rel.installer.unwrap();
        assert!(inst.url.starts_with("https://github.com/kuberbassi/Sonora/releases/download/"));
        assert_eq!(inst.digest_sha256.as_deref(), Some(valid_sha.as_str()));
        assert_eq!(rel.checksums.unwrap().name, "checksums-sha256.txt");
        assert_eq!(rel.checksums_sig.unwrap().name, "checksums-sha256.txt.sig");
        assert!(!is_trusted_download_url("https://user:pass@github.com/kuberbassi/Sonora/releases/download/v0.5.1/x.exe"));
        assert!(!is_trusted_download_url("http://github.com/kuberbassi/Sonora/releases/download/v0.5.1/x.exe"));

        let mut draft = payload.clone();
        draft["draft"] = json!(true);
        assert!(parse_github_release(&draft).is_none());
        let mut prerelease = payload;
        prerelease["prerelease"] = json!(true);
        assert!(parse_github_release(&prerelease).is_none());
    }

    #[test]
    fn verifies_ed25519_signatures_and_rejects_tampered_manifests_or_keys() {
        use ring::rand::SystemRandom;
        use ring::signature::{Ed25519KeyPair, KeyPair};

        fn to_spki_pem(raw_pub: &[u8]) -> String {
            let mut der = Vec::with_capacity(ED25519_SPKI_PREFIX.len() + raw_pub.len());
            der.extend_from_slice(&ED25519_SPKI_PREFIX);
            der.extend_from_slice(raw_pub);
            let b64 = BASE64_STANDARD.encode(&der);
            format!("-----BEGIN PUBLIC KEY-----\n{b64}\n-----END PUBLIC KEY-----\n")
        }

        let rng = SystemRandom::new();
        let kp = Ed25519KeyPair::from_pkcs8(
            Ed25519KeyPair::generate_pkcs8(&rng).unwrap().as_ref(),
        )
        .unwrap();
        let other = Ed25519KeyPair::from_pkcs8(
            Ed25519KeyPair::generate_pkcs8(&rng).unwrap().as_ref(),
        )
        .unwrap();
        let pub_pem = to_spki_pem(kp.public_key().as_ref());
        let other_pem = to_spki_pem(other.public_key().as_ref());

        let hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let other_hash = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
        let file = "Sonora-0.5.1-windows-x64-setup.exe";
        let manifest = format!("{hash}  {file}\n");
        let sig_b64 = BASE64_STANDARD.encode(kp.sign(manifest.as_bytes()).as_ref());

        // Valid signed manifest + matching GitHub digest passes.
        assert_eq!(
            resolve_verified_manifest_sha256(
                manifest.as_bytes(),
                &sig_b64,
                &pub_pem,
                file,
                Some(hash),
            )
            .unwrap(),
            hash
        );
        // Tampered manifest bytes rejected.
        let tampered_manifest = format!("{other_hash}  {file}\n");
        assert!(resolve_verified_manifest_sha256(
            tampered_manifest.as_bytes(),
            &sig_b64,
            &pub_pem,
            file,
            None,
        )
        .is_err());
        // Tampered signature rejected.
        let mut sig_bytes = BASE64_STANDARD.decode(&sig_b64).unwrap();
        sig_bytes[0] ^= 0xff;
        let bad_sig = BASE64_STANDARD.encode(&sig_bytes);
        assert!(verify_checksum_signature(manifest.as_bytes(), &bad_sig, &pub_pem).is_err());
        // Wrong key rejected.
        assert!(verify_checksum_signature(manifest.as_bytes(), &sig_b64, &other_pem).is_err());
        // Missing/empty/malformed public key or signature rejected.
        assert!(verify_checksum_signature(manifest.as_bytes(), &sig_b64, "").is_err());
        assert!(verify_checksum_signature(manifest.as_bytes(), "", &pub_pem).is_err());
        assert!(verify_checksum_signature(manifest.as_bytes(), "not-base64!!!", &pub_pem).is_err());
        assert!(verify_checksum_signature(manifest.as_bytes(), &BASE64_STANDARD.encode([0u8; 32]), &pub_pem).is_err());
        assert!(parse_ed25519_public_key_pem("-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----").is_err());
        // Malformed SHA-256 value inside validly signed manifest rejected.
        let bad_hash_manifest = format!("not-a-sha256  {file}\n");
        let bad_hash_sig = BASE64_STANDARD.encode(kp.sign(bad_hash_manifest.as_bytes()).as_ref());
        assert!(resolve_verified_manifest_sha256(
            bad_hash_manifest.as_bytes(),
            &bad_hash_sig,
            &pub_pem,
            file,
            None,
        )
        .is_err());
        // Embedded production public key from keys/desktop-update-ed25519.pem (rotated 2026-12-28).
        let embedded_raw = parse_ed25519_public_key_pem(UPDATE_PUBLIC_KEY_PEM).unwrap();
        let expected_raw: [u8; 32] = [
            0x33, 0x2a, 0xbe, 0xb1, 0x32, 0x0f, 0xb8, 0x7b,
            0x34, 0x48, 0x9c, 0x67, 0x86, 0xd5, 0x0e, 0x8a,
            0x7b, 0x81, 0x99, 0x96, 0xcf, 0xd9, 0x77, 0x8d,
            0xe7, 0x07, 0x6d, 0xa9, 0xe3, 0x9c, 0xcf, 0xd9,
        ];
        assert_eq!(embedded_raw, expected_raw);
        // GitHub digest disagreeing with signed manifest rejected.
        assert!(resolve_verified_manifest_sha256(
            manifest.as_bytes(),
            &sig_b64,
            &pub_pem,
            file,
            Some(other_hash),
        )
        .is_err());
        // Conflicting duplicate manifest entries rejected even if validly signed.
        let dup_manifest = format!("{hash}  {file}\n{other_hash}  {file}\n");
        let dup_sig = BASE64_STANDARD.encode(kp.sign(dup_manifest.as_bytes()).as_ref());
        assert!(resolve_verified_manifest_sha256(
            dup_manifest.as_bytes(),
            &dup_sig,
            &pub_pem,
            file,
            None,
        )
        .is_err());
    }

    #[test]
    fn parses_checksums_and_deletes_corrupt_or_partial_files() {
        let hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let text = format!("{hash}  Sonora-0.5.1-windows-x64-setup.exe\n");
        assert_eq!(
            parse_expected_sha256(&text, "Sonora-0.5.1-windows-x64-setup.exe").as_deref(),
            Some(hash)
        );
        assert!(parse_expected_sha256(&text, "other.exe").is_none());

        let dir = std::env::temp_dir().join("sonora-updater-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("setup.exe.part");
        std::fs::write(&f, b"partial-bytes").unwrap();
        assert!(verify_downloaded_installer(&f, 100, hash).is_err());
        assert!(!f.exists());

        let f2 = dir.join("setup.exe");
        std::fs::write(&f2, b"hello").unwrap();
        let actual = sha256_file(&f2).unwrap();
        assert!(verify_downloaded_installer(&f2, 5, &actual).is_ok());
        cleanup_old_installers(&dir);
        assert!(!f2.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
