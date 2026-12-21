use ring::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const TELEGRAM_ID_PREFIX: &str = "tg:";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TelegramAuthState {
    Disconnected,
    WaitingForPhone,
    WaitingForCode,
    WaitingForPassword,
    Ready,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelegramAudioEntry {
    pub chat_id: i64,
    pub message_id: i64,
    pub file_unique_id: String,
    pub title: String,
    pub artist: String,
    pub duration_sec: u32,
    pub mime_type: String,
    pub size_bytes: u64,
}

pub fn valid_telegram_api_id(text: &str) -> Option<i32> {
    text.trim().parse::<i32>().ok().filter(|&v| v > 0)
}

pub fn valid_telegram_api_hash(text: &str) -> Option<String> {
    let clean = text.trim().to_ascii_lowercase();
    (clean.len() == 32 && clean.chars().all(|c| c.is_ascii_hexdigit())).then_some(clean)
}

pub fn make_telegram_track_id(chat_id: i64, message_id: i64) -> String {
    format!("{TELEGRAM_ID_PREFIX}{chat_id}:{message_id}")
}

pub fn parse_telegram_track_id(id: &str) -> Option<(i64, i64)> {
    let rest = id.strip_prefix(TELEGRAM_ID_PREFIX)?;
    let (c, m) = rest.split_once(':')?;
    Some((c.parse().ok()?, m.parse().ok()?))
}

pub fn is_telegram_track_id(id: &str) -> bool {
    parse_telegram_track_id(id).is_some()
}

/// Deterministic, traversal-safe cache filename derived strictly from the unique file id.
pub fn telegram_cache_filename(file_unique_id: &str, ext: &str) -> String {
    let sum = digest(&SHA256, file_unique_id.as_bytes());
    let hex_prefix: String = sum.as_ref().iter().take(12).map(|b| format!("{b:02x}")).collect();
    let safe_ext = match ext.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
        "flac" => "flac",
        "m4a" | "mp4" | "aac" => "m4a",
        "ogg" | "opus" => "ogg",
        "wav" => "wav",
        _ => "mp3",
    };
    format!("tg_{hex_prefix}.{safe_ext}")
}

/// Platform-agnostic TDLib JSON client interface (`td_create_client_id` / `td_send` / `td_receive`).
/// Allows Windows (`tdjson.dll`) and Android (`libtdjson.so`) bindings to share identical Rust state logic.
pub trait TdJsonClient: Send + Sync {
    fn send(&self, request_json: &str) -> Result<(), String>;
    fn receive(&self, timeout_secs: f64) -> Option<String>;
}

pub fn td_set_parameters(
    database_dir: &str,
    api_id: i32,
    api_hash: &str,
    encryption_key_b64: &str,
    device_model: &str,
) -> Value {
    json!({
        "@type": "setTdlibParameters",
        "database_directory": database_dir,
        "use_message_database": true,
        "use_secret_chats": false,
        "api_id": api_id,
        "api_hash": api_hash,
        "system_language_code": "en",
        "device_model": device_model,
        "application_version": "0.0.1",
        "database_encryption_key": encryption_key_b64,
    })
}

pub fn td_set_phone(phone: &str) -> Value {
    json!({ "@type": "setAuthenticationPhoneNumber", "phone_number": phone.trim() })
}

pub fn td_check_code(code: &str) -> Value {
    json!({ "@type": "checkAuthenticationCode", "code": code.trim() })
}

pub fn td_check_password(password: &str) -> Value {
    json!({ "@type": "checkAuthenticationPassword", "password": password })
}

pub fn td_get_chat_history(chat_id: i64, from_message_id: i64, limit: u32) -> Value {
    json!({
        "@type": "getChatHistory",
        "chat_id": chat_id,
        "from_message_id": from_message_id,
        "offset": 0,
        "limit": limit.clamp(1, 100),
        "only_local": false,
    })
}

pub fn td_download_file(file_id: i64, priority: u8) -> Value {
    json!({
        "@type": "downloadFile",
        "file_id": file_id,
        "priority": priority.clamp(1, 32),
        "offset": 0,
        "limit": 0,
        "synchronous": false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_keys_ids_and_cache_paths_validate_safely() {
        assert_eq!(valid_telegram_api_id("123456"), Some(123456));
        assert_eq!(valid_telegram_api_id("-1"), None);
        assert_eq!(valid_telegram_api_hash("0123456789abcdef0123456789ABCDEF"), Some("0123456789abcdef0123456789abcdef".into()));
        assert_eq!(valid_telegram_api_hash("short"), None);

        let tid = make_telegram_track_id(-100123456789, 42);
        assert!(is_telegram_track_id(&tid));
        assert_eq!(parse_telegram_track_id(&tid), Some((-100123456789, 42)));
        assert!(!is_telegram_track_id("dQw4w9WgXcQ"));

        let fname = telegram_cache_filename("../../etc/passwd", "FLAC");
        assert!(fname.starts_with("tg_"));
        assert!(fname.ends_with(".flac"));
        assert!(!fname.contains('/'));
        assert!(!fname.contains(".."));
    }

    #[test]
    fn builds_valid_tdjson_protocol_requests() {
        let params = td_set_parameters("db", 12345, "0123456789abcdef0123456789abcdef", "AAAA", "Desktop");
        assert_eq!(params["@type"], "setTdlibParameters");
        assert_eq!(params["api_id"], 12345);
        assert_eq!(td_get_chat_history(-100, 0, 500)["limit"], 100);
        assert_eq!(td_download_file(7, 99)["priority"], 32);
    }
}
