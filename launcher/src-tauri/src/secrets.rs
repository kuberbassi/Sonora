//! Windows DPAPI credential protection for desktop SQLite storage.
//! Values are stored with a `dpapi:` prefix so legacy plaintext rows migrate
//! atomically on startup without losing existing logins.

use base64::{Engine, engine::general_purpose::STANDARD};
use sonora_core::SonoraCore;
use sonora_db::SonoraDb;
use sonora_model::SubsonicServerConfig;

const DPAPI_PREFIX: &str = "dpapi:";
const SECRET_SETTING_KEYS: &[&str] = &[
    "ytm_cookie",
    "spotify_sp_dc",
    "lastfm_session",
    "lastfm_key",
    "lastfm_secret",
    "listenbrainz_token",
    "discord_token",
];

#[cfg(windows)]
pub fn protect_bytes(bytes: &[u8], decrypt: bool) -> Result<Vec<u8>, String> {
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
        cbData: u32::try_from(input.len()).map_err(|e| e.to_string())?,
        pbData: input.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates successful output with LocalAlloc. Copy and zero before freeing.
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
pub fn protect_bytes(_: &[u8], _: bool) -> Result<Vec<u8>, String> {
    Err("Secure Windows credential storage is unavailable on this platform".into())
}

pub fn seal_secret(plain: &str) -> Result<String, String> {
    let trimmed = plain.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let encrypted = protect_bytes(trimmed.as_bytes(), false)?;
    Ok(format!("{DPAPI_PREFIX}{}", STANDARD.encode(encrypted)))
}

pub fn open_secret(stored: &str) -> Result<String, String> {
    if stored.is_empty() {
        return Ok(String::new());
    }
    let Some(b64) = stored.strip_prefix(DPAPI_PREFIX) else {
        // Legacy plaintext row not yet migrated.
        return Ok(stored.to_string());
    };
    let encrypted = STANDARD
        .decode(b64)
        .map_err(|_| "Invalid protected credential".to_string())?;
    let mut plain = protect_bytes(&encrypted, true)?;
    let text = String::from_utf8(plain.clone())
        .map_err(|_| "Invalid protected credential encoding".to_string());
    plain.fill(0);
    text
}

pub fn is_sealed(stored: &str) -> bool {
    stored.is_empty() || stored.starts_with(DPAPI_PREFIX)
}

pub fn get_secret(db: &SonoraDb, key: &str) -> Option<String> {
    let raw = db.get_setting(key).ok().flatten()?;
    if raw.is_empty() {
        return None;
    }
    let opened = open_secret(&raw).ok()?;
    (!opened.trim().is_empty()).then_some(opened)
}

pub fn set_secret(db: &SonoraDb, key: &str, plain: &str) -> Result<(), String> {
    let trimmed = plain.trim();
    if trimmed.is_empty() {
        return db.set_setting(key, "").map_err(|e| e.to_string());
    }
    let sealed = seal_secret(trimmed)?;
    // Verify decrypt round-trip before overwriting any existing value.
    if open_secret(&sealed)? != trimmed {
        return Err("Protected credential verification failed".into());
    }
    db.set_setting(key, &sealed).map_err(|e| e.to_string())
}

pub fn seal_subsonic_config(cfg: &SubsonicServerConfig) -> Result<SubsonicServerConfig, String> {
    Ok(SubsonicServerConfig {
        url: cfg.url.clone(),
        user: cfg.user.clone(),
        token: if cfg.token.starts_with(DPAPI_PREFIX) {
            cfg.token.clone()
        } else {
            seal_secret(&cfg.token)?
        },
        salt: if cfg.salt.starts_with(DPAPI_PREFIX) {
            cfg.salt.clone()
        } else {
            seal_secret(&cfg.salt)?
        },
        server_type: cfg.server_type.clone(),
    })
}

pub fn open_subsonic_config(cfg: &SubsonicServerConfig) -> Result<SubsonicServerConfig, String> {
    Ok(SubsonicServerConfig {
        url: cfg.url.clone(),
        user: cfg.user.clone(),
        token: open_secret(&cfg.token)?,
        salt: open_secret(&cfg.salt)?,
        server_type: cfg.server_type.clone(),
    })
}

pub fn get_subsonic_server(db: &SonoraDb) -> Option<SubsonicServerConfig> {
    let raw = db.get_subsonic_server().ok().flatten()?;
    open_subsonic_config(&raw).ok()
}

pub fn save_subsonic_server(db: &SonoraDb, cfg: &SubsonicServerConfig) -> Result<(), String> {
    let sealed = seal_subsonic_config(cfg)?;
    // Verify round-trip before persisting.
    let reopened = open_subsonic_config(&sealed)?;
    if reopened.token != open_secret(&cfg.token)? || reopened.salt != open_secret(&cfg.salt)? {
        return Err("Protected Subsonic credential verification failed".into());
    }
    db.save_subsonic_server(&sealed).map_err(|e| e.to_string())
}

/// Migrates any plaintext credential settings and Subsonic token/salt to DPAPI
/// on startup. Failed decrypts are never wiped.
pub fn migrate_plaintext_credentials(core: &SonoraCore) {
    let Ok(db) = core.db.lock() else {
        return;
    };
    for key in SECRET_SETTING_KEYS {
        if let Ok(Some(val)) = db.get_setting(key) {
            if !val.is_empty() && !is_sealed(&val) {
                let _ = set_secret(&db, key, &val);
            }
        }
    }
    if let Ok(Some(cfg)) = db.get_subsonic_server() {
        if !is_sealed(&cfg.token) || !is_sealed(&cfg.salt) {
            let _ = save_subsonic_server(&db, &cfg);
        }
    }
}

/// Loads decrypted desktop credentials into `SonoraCore`'s process-only session
/// overrides so core HTTP calls never send a `dpapi:` ciphertext blob.
pub fn load_session_credentials_into_core(core: &SonoraCore) {
    let (cookie, sp_dc, sub) = {
        let Ok(db) = core.db.lock() else {
            return;
        };
        (
            get_secret(&db, "ytm_cookie"),
            get_secret(&db, "spotify_sp_dc"),
            get_subsonic_server(&db),
        )
    };
    let _ = core.set_ytm_session_cookie(cookie.as_deref());
    let _ = core.set_spotify_session_cookie(sp_dc.as_deref());
    let _ = core.sync_subsonic_session_config(sub.as_ref());
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_secret_roundtrips_and_never_stores_plaintext() {
        let raw = "SAPISID=secret-cookie-value";
        let sealed = seal_secret(raw).unwrap();
        assert!(sealed.starts_with(DPAPI_PREFIX));
        assert!(!sealed.contains("secret-cookie-value"));
        assert_eq!(open_secret(&sealed).unwrap(), raw);
        // Legacy plaintext rows remain readable before migration.
        assert_eq!(open_secret("legacy-plain").unwrap(), "legacy-plain");
    }

    #[test]
    fn dpapi_subsonic_config_seals_token_and_salt() {
        let cfg = SubsonicServerConfig {
            url: "https://music.example".into(),
            user: "kuber".into(),
            token: "md5-token".into(),
            salt: "random-salt".into(),
            server_type: Some("navidrome".into()),
        };
        let sealed = seal_subsonic_config(&cfg).unwrap();
        assert!(sealed.token.starts_with(DPAPI_PREFIX));
        assert!(sealed.salt.starts_with(DPAPI_PREFIX));
        assert_eq!(open_subsonic_config(&sealed).unwrap(), cfg);
    }
}
