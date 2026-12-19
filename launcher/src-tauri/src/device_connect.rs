//! Windows credential storage and lifecycle for the shared Rust Connect backend.

use crate::state::{AppState, err_str, now_ms};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

pub const ENROLLMENT_KEY: &str = "connect_enrollment";

#[derive(Serialize, Deserialize)]
struct Enrollment {
    secret: String,
    device: String,
    since_ms: i64,
}

#[cfg(windows)]
fn protect(bytes: &[u8], decrypt: bool) -> Result<Vec<u8>, String> {
    use windows::{
        Win32::{
            Foundation::{HLOCAL, LocalFree},
            Security::Cryptography::{
                CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
            },
        },
        core::PCWSTR,
    };
    let mut input = bytes.to_vec();
    let source = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(input.len()).map_err(err_str)?,
        pbData: input.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates the successful output with LocalAlloc. Copy it before freeing.
    unsafe {
        if decrypt {
            CryptUnprotectData(
                &source,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptProtectData(
                &source,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
        .map_err(|_| "Windows credential protection failed".to_string())?;
        let value = if output.pbData.is_null() {
            Vec::new()
        } else {
            let value = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            if decrypt {
                std::ptr::write_bytes(output.pbData, 0, output.cbData as usize);
            }
            let _ = LocalFree(HLOCAL(output.pbData.cast()));
            value
        };
        input.fill(0);
        Ok(value)
    }
}

#[cfg(not(windows))]
fn protect(_: &[u8], _: bool) -> Result<Vec<u8>, String> {
    Err("Secure Connect storage is unavailable on this platform".into())
}

fn open(value: &str) -> Result<Enrollment, String> {
    let encrypted = STANDARD
        .decode(value)
        .map_err(|_| "Invalid Connect enrollment".to_string())?;
    let mut bytes = protect(&encrypted, true)?;
    let decoded =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid Connect enrollment".to_string());
    bytes.fill(0);
    decoded
}

pub fn seal_enrollment(secret: &str, previous: Option<&str>) -> Result<String, String> {
    sonora_core::connect::PlayMail::from_encoded_secret(secret).map_err(err_str)?;
    let enrollment = if let Some(old) = previous
        .and_then(|s| open(s).ok())
        .filter(|e| e.secret == secret)
    {
        old
    } else {
        let mut bytes = [0u8; 12];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| "Connect random source unavailable".to_string())?;
        let device = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        Enrollment {
            secret: secret.to_owned(),
            device,
            since_ms: now_ms(),
        }
    };
    let mut bytes = serde_json::to_vec(&enrollment).map_err(err_str)?;
    let encrypted = protect(&bytes, false);
    bytes.fill(0);
    Ok(STANDARD.encode(encrypted?))
}

/// One serial background loop. A linked desktop only publishes listens created
/// after the user authorizes history sharing in the phone pairing dialog.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let state = app.state::<AppState>();
            let sealed = state
                .db
                .lock()
                .ok()
                .and_then(|db| db.get_setting(ENROLLMENT_KEY).ok().flatten());
            let mut interval = 20;
            if let Some(sealed) = sealed.filter(|s| !s.is_empty()) {
                interval = 300;
                if let Ok(enrollment) = open(&sealed) {
                    let result = tokio::select! {
                        biased;
                        _ = state.connect_changed.notified() => continue,
                        result = state.core.sync_connect_history(
                            &enrollment.secret,
                            &enrollment.device,
                            enrollment.since_ms,
                            &sealed,
                        ) => result,
                    };
                    if result.is_ok() {
                        if let Some(recent) = state.db.lock().ok().and_then(|db| {
                            if db.get_setting(ENROLLMENT_KEY).ok().flatten().as_deref()
                                != Some(sealed.as_str())
                            {
                                return None;
                            }
                            let _ = db
                                .set_setting("connect_history_last_contact", &now_ms().to_string());
                            db.list_recent(40).ok()
                        }) {
                            let _ = app.emit("sonora://connect-history-updated", recent);
                        }
                    }
                }
            }
            tokio::select! {
                _ = state.connect_changed.notified() => {},
                _ = tokio::time::sleep(std::time::Duration::from_secs(interval)) => {},
            }
        }
    });
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn enrollment_is_protected_and_repair_retains_device_identity() {
        let secret = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE";
        let sealed = seal_enrollment(secret, None).unwrap();
        assert!(!sealed.contains(secret));
        let first = open(&sealed).unwrap();
        let second = open(&seal_enrollment(secret, Some(&sealed)).unwrap()).unwrap();
        assert_eq!(first.secret, secret);
        assert_eq!(first.device, second.device);
        assert_eq!(first.since_ms, second.since_ms);
        assert!(open("bad").is_err());
    }
}
