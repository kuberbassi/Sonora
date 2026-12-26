use crate::runtime::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};

/// Canonical version of the cross-platform Sonora RustCore command/response contract.
pub const CONTRACT_VERSION: u32 = 1;

/// Canonical error codes shared by `sonora-core::ffi` (Android JNI / C ABI),
/// `launcher/src-tauri` (Windows Tauri), and platform frontends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreErrorCode {
    InvalidInput,
    NotFound,
    Unauthorized,
    Network,
    RateLimited,
    Config,
    Database,
    Provider,
    Cancelled,
    StaleEpoch,
    Unavailable,
    Internal,
}

impl CoreErrorCode {
    pub const ALL: &'static [CoreErrorCode] = &[
        CoreErrorCode::InvalidInput,
        CoreErrorCode::NotFound,
        CoreErrorCode::Unauthorized,
        CoreErrorCode::Network,
        CoreErrorCode::RateLimited,
        CoreErrorCode::Config,
        CoreErrorCode::Database,
        CoreErrorCode::Provider,
        CoreErrorCode::Cancelled,
        CoreErrorCode::StaleEpoch,
        CoreErrorCode::Unavailable,
        CoreErrorCode::Internal,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            CoreErrorCode::InvalidInput => "invalid_input",
            CoreErrorCode::NotFound => "not_found",
            CoreErrorCode::Unauthorized => "unauthorized",
            CoreErrorCode::Network => "network",
            CoreErrorCode::RateLimited => "rate_limited",
            CoreErrorCode::Config => "config",
            CoreErrorCode::Database => "database",
            CoreErrorCode::Provider => "provider",
            CoreErrorCode::Cancelled => "cancelled",
            CoreErrorCode::StaleEpoch => "stale_epoch",
            CoreErrorCode::Unavailable => "unavailable",
            CoreErrorCode::Internal => "internal",
        }
    }

    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            CoreErrorCode::Network | CoreErrorCode::RateLimited | CoreErrorCode::Unavailable
        )
    }
}

/// Structured error payload carried alongside legacy `error: Option<String>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractError {
    pub code: CoreErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl ContractError {
    pub fn new(code: CoreErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: code.is_retryable(),
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Classifies a flat error message from legacy handlers into a canonical code.
    pub fn from_message(message: impl Into<String>) -> Self {
        let msg = message.into();
        let lower = msg.to_ascii_lowercase();
        let code = if lower.contains("stale epoch") || lower.contains("superseded") {
            CoreErrorCode::StaleEpoch
        } else if lower.contains("cancel") {
            CoreErrorCode::Cancelled
        } else if lower.contains("rate limit") || lower.contains("429") || lower.contains("too many requests") {
            CoreErrorCode::RateLimited
        } else if lower.contains("unauthorized")
            || lower.contains("forbidden")
            || lower.contains("401")
            || lower.contains("403")
            || lower.contains("sign in")
            || lower.contains("not signed in")
        {
            CoreErrorCode::Unauthorized
        } else if lower.contains("unknown sonora-core action")
            || lower.contains("missing field")
            || lower.contains("invalid")
            || lower.contains("null handle")
            || lower.contains("null string")
            || lower.contains("expected ")
        {
            CoreErrorCode::InvalidInput
        } else if lower.contains("not found") || lower.contains("404") || lower.contains("missing ") {
            CoreErrorCode::NotFound
        } else if lower.contains("timeout")
            || lower.contains("timed out")
            || lower.contains("network")
            || lower.contains("connection")
            || lower.contains("dns")
            || lower.contains("offline")
        {
            CoreErrorCode::Network
        } else if lower.contains("database") || lower.contains("sqlite") || lower.contains("migration") {
            CoreErrorCode::Database
        } else if lower.contains("config") {
            CoreErrorCode::Config
        } else if lower.contains("unavailable") || lower.contains("not ready") {
            CoreErrorCode::Unavailable
        } else if lower.contains("youtube") || lower.contains("spotify") || lower.contains("subsonic") || lower.contains("lastfm") {
            CoreErrorCode::Provider
        } else {
            CoreErrorCode::Internal
        };
        Self::new(code, msg)
    }

    pub fn from_core_error(err: &CoreError) -> Self {
        match err {
            CoreError::Config(e) => Self::new(CoreErrorCode::Config, e.to_string()),
            CoreError::Db(e) => Self::new(CoreErrorCode::Database, e.to_string()),
            CoreError::Ytm(e) => {
                let classified = Self::from_message(e.to_string());
                let code = if classified.code == CoreErrorCode::Internal {
                    CoreErrorCode::Provider
                } else {
                    classified.code
                };
                Self::new(code, e.to_string())
            }
            CoreError::Connect(e) => Self::new(CoreErrorCode::Network, e.to_string()),
            CoreError::Io(e) => Self::new(CoreErrorCode::Internal, e.to_string()),
            CoreError::LockPoisoned => Self::new(CoreErrorCode::Internal, err.to_string()),
            CoreError::InvalidInput(msg) => Self::new(CoreErrorCode::InvalidInput, msg.clone()),
        }
    }
}

/// Canonical response envelope for RustCore calls.
/// Preserves legacy `ok`, `data`, and `error` fields for full backward compatibility
/// while adding `v`, structured `error_info`, and optional monotonic `epoch`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractEnvelope<T> {
    pub v: u32,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_info: Option<ContractError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub epoch: Option<u64>,
}

impl<T> ContractEnvelope<T> {
    pub fn ok(data: T, epoch: Option<u64>) -> Self {
        Self {
            v: CONTRACT_VERSION,
            ok: true,
            data: Some(data),
            error: None,
            error_info: None,
            epoch,
        }
    }
}

impl ContractEnvelope<Value> {
    pub fn err(err: ContractError, epoch: Option<u64>) -> Self {
        let message = err.message.clone();
        Self {
            v: CONTRACT_VERSION,
            ok: false,
            data: None,
            error: Some(message),
            error_info: Some(err),
            epoch,
        }
    }
}

/// Runtime descriptor returned by both FFI `contract_info` and Tauri `get_core_contract`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractDescriptor {
    pub version: u32,
    pub core_version: String,
    pub error_codes: Vec<CoreErrorCode>,
    pub supports_epoch: bool,
    pub supports_cancel: bool,
}

impl ContractDescriptor {
    pub fn current() -> Self {
        Self {
            version: CONTRACT_VERSION,
            core_version: env!("CARGO_PKG_VERSION").to_string(),
            error_codes: CoreErrorCode::ALL.to_vec(),
            supports_epoch: true,
            supports_cancel: true,
        }
    }
}

/// Extracts optional `_epoch` metadata from a JSON command payload without altering
/// command-specific deserialization (all structs ignore unknown fields by default).
pub fn extract_epoch(payload: &str) -> Option<u64> {
    let trimmed = payload.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return None;
    }
    let val: Value = serde_json::from_str(trimmed).ok()?;
    val.get("_epoch").and_then(|v| v.as_u64())
}

/// Lock-free monotonic epoch gate for rejecting superseded async operations.
#[derive(Debug, Default)]
pub struct EpochGate {
    current: AtomicU64,
}

impl EpochGate {
    pub const fn new() -> Self {
        Self {
            current: AtomicU64::new(0),
        }
    }

    pub fn next(&self) -> u64 {
        self.current.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub fn current(&self) -> u64 {
        self.current.load(Ordering::Acquire)
    }

    pub fn is_current(&self, epoch: u64) -> bool {
        epoch != 0 && self.current.load(Ordering::Acquire) == epoch
    }

    pub fn check(&self, epoch: u64) -> Result<(), ContractError> {
        if self.is_current(epoch) {
            Ok(())
        } else {
            Err(ContractError::new(
                CoreErrorCode::StaleEpoch,
                format!("stale epoch {epoch}, current is {}", self.current()),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_reports_version_and_all_error_codes() {
        let d = ContractDescriptor::current();
        assert_eq!(d.version, CONTRACT_VERSION);
        assert_eq!(d.error_codes.len(), CoreErrorCode::ALL.len());
        assert!(d.supports_epoch);
        assert!(d.supports_cancel);
        assert_eq!(d.core_version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn envelope_preserves_legacy_keys_and_adds_contract_fields() {
        let ok = serde_json::to_value(ContractEnvelope::ok(serde_json::json!({"x": 1}), Some(7))).unwrap();
        assert_eq!(ok["v"], 1);
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["data"]["x"], 1);
        assert_eq!(ok["epoch"], 7);
        assert!(ok.get("error").is_none());
        assert!(ok.get("error_info").is_none());

        let err = ContractError::from_message("rate limit exceeded (429)");
        assert_eq!(err.code, CoreErrorCode::RateLimited);
        assert!(err.retryable);
        let env = serde_json::to_value(ContractEnvelope::err(err, Some(9))).unwrap();
        assert_eq!(env["v"], 1);
        assert_eq!(env["ok"], false);
        assert_eq!(env["error"], "rate limit exceeded (429)");
        assert_eq!(env["error_info"]["code"], "rate_limited");
        assert_eq!(env["error_info"]["retryable"], true);
        assert_eq!(env["epoch"], 9);
    }

    #[test]
    fn classifies_common_errors_consistently() {
        assert_eq!(
            ContractError::from_message("unknown sonora-core action: foo").code,
            CoreErrorCode::InvalidInput
        );
        assert_eq!(
            ContractError::from_message("missing field `video_id` at line 1 column 2").code,
            CoreErrorCode::InvalidInput
        );
        assert_eq!(
            ContractError::from_message("Unauthorized: sign in first").code,
            CoreErrorCode::Unauthorized
        );
        assert_eq!(
            ContractError::from_message("request timed out").code,
            CoreErrorCode::Network
        );
        assert_eq!(
            ContractError::from_message("playlist not found").code,
            CoreErrorCode::NotFound
        );
        assert_eq!(
            ContractError::from_message("operation cancelled by caller").code,
            CoreErrorCode::Cancelled
        );
        assert_eq!(
            ContractError::from_message("stale epoch 3").code,
            CoreErrorCode::StaleEpoch
        );
        assert_eq!(
            ContractError::from_message("sqlite migration failed").code,
            CoreErrorCode::Database
        );
    }

    #[test]
    fn extract_epoch_handles_missing_and_present_metadata() {
        assert_eq!(extract_epoch(""), None);
        assert_eq!(extract_epoch("{}"), None);
        assert_eq!(extract_epoch(r#"{"query":"hi"}"#), None);
        assert_eq!(extract_epoch(r#"{"query":"hi","_epoch":42}"#), Some(42));
        assert_eq!(extract_epoch("not-json"), None);
    }

    #[test]
    fn epoch_gate_rejects_superseded_epochs() {
        let gate = EpochGate::new();
        assert!(!gate.is_current(0));
        let e1 = gate.next();
        assert!(gate.check(e1).is_ok());
        let e2 = gate.next();
        assert_eq!(e2, e1 + 1);
        let stale = gate.check(e1).unwrap_err();
        assert_eq!(stale.code, CoreErrorCode::StaleEpoch);
        assert!(!stale.retryable);
        assert!(gate.check(e2).is_ok());
    }
}
