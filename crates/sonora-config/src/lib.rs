use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

pub const APP_NAME: &str = "Sonora";
pub const REPO_SLUG: &str = "kuberbassi/Sonora";
pub const DEFAULT_UPDATE_URL: &str = "https://api.github.com/repos/kuberbassi/Sonora/releases/latest";

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read settings: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse or serialize settings: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowControlStyle {
    WindowsGlass,
    MacOsTrafficLights,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlassStyle {
    Liquid,
    Frosted,
    Solid,
}

/// All external network services are explicit user-controlled endpoints here.
/// Upstream telemetry, remote config polling, and third-party maintainer workers are disabled by default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceEndpoints {
    /// Disabled by default: removes all external analytics/telemetry reporting.
    pub telemetry_enabled: bool,
    /// Disabled by default: removes maintainer-signed remote banner/config polling.
    pub remote_config_url: Option<String>,
    /// Update check endpoint pointing to your own GitHub repository releases.
    pub update_check_url: Option<String>,
    /// Optional self-hosted lossless/add-on bridge (e.g., user's own Cloudflare Worker or Subsonic).
    pub lossless_addon_url: Option<String>,
    /// Optional self-hosted artist signature endpoint (disabled -> uses Wikimedia Commons / text).
    pub artist_signature_api: Option<String>,
    /// Direct open lyrics APIs vs opt-in community mirrors.
    pub lrclib_enabled: bool,
    pub simpmusic_enabled: bool,
    pub paxsenix_enabled: bool,
    pub better_lyrics_enabled: bool,
    pub lyrics_plus_enabled: bool,
    pub jiosaavn_direct_enabled: bool,
    pub apple_art_enabled: bool,
    pub musicbrainz_enabled: bool,
    pub sponsorblock_enabled: bool,
    /// Optional relays for multi-device playback Connect/Together (empty = local/LAN or user-configured).
    pub nostr_relays: Vec<String>,
}

impl Default for ServiceEndpoints {
    fn default() -> Self {
        Self {
            telemetry_enabled: false,
            remote_config_url: None,
            update_check_url: Some(DEFAULT_UPDATE_URL.to_string()),
            lossless_addon_url: None,
            artist_signature_api: None,
            lrclib_enabled: true,
            simpmusic_enabled: false,
            paxsenix_enabled: false,
            better_lyrics_enabled: false,
            lyrics_plus_enabled: false,
            jiosaavn_direct_enabled: true,
            apple_art_enabled: true,
            musicbrainz_enabled: true,
            sponsorblock_enabled: true,
            nostr_relays: Vec::new(),
        }
    }
}

fn default_playback_speed() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

fn default_eq_preset() -> String {
    "Flat".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme_mode: ThemeMode,
    pub pure_black: bool,
    pub accent_argb: u32,
    pub color_from_artwork: bool,
    pub window_controls: WindowControlStyle,
    pub glass_style: GlassStyle,
    pub reduce_motion: bool,
    pub yt_history_two_way_sync: bool,
    pub spotify_auto_sync: bool,
    #[serde(default = "default_playback_speed")]
    pub playback_speed: f32,
    #[serde(default)]
    pub crossfade_ms: u32,
    #[serde(default = "default_true")]
    pub normalize_volume: bool,
    #[serde(default = "default_eq_preset")]
    pub eq_preset: String,
    #[serde(default)]
    pub eq_bands: [f32; 10],
    #[serde(default = "default_true")]
    pub discord_rpc_enabled: bool,
    #[serde(default)]
    pub discord_app_id: Option<String>,
    #[serde(default = "default_true")]
    pub auto_play_radio: bool,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    pub endpoints: ServiceEndpoints,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            pure_black: true,
            accent_argb: 0xFFE53935,
            color_from_artwork: true,
            window_controls: WindowControlStyle::WindowsGlass,
            glass_style: GlassStyle::Liquid,
            reduce_motion: false,
            yt_history_two_way_sync: true,
            spotify_auto_sync: false,
            playback_speed: 1.0,
            crossfade_ms: 0,
            normalize_volume: true,
            eq_preset: "Flat".to_string(),
            eq_bands: [0.0; 10],
            discord_rpc_enabled: true,
            discord_app_id: None,
            auto_play_radio: true,
            sidebar_collapsed: false,
            endpoints: ServiceEndpoints::default(),
        }
    }
}

impl AppConfig {
    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)?;
        std::fs::write(path, body)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_disable_third_party_control_and_point_updates_to_sonora_repo() {
        let cfg = AppConfig::default();
        assert!(!cfg.endpoints.telemetry_enabled);
        assert_eq!(cfg.endpoints.remote_config_url, None);
        assert_eq!(
            cfg.endpoints.update_check_url.as_deref(),
            Some(DEFAULT_UPDATE_URL)
        );
        assert_eq!(cfg.endpoints.lossless_addon_url, None);
        assert_eq!(cfg.endpoints.artist_signature_api, None);
        assert!(cfg.endpoints.nostr_relays.is_empty());
        assert!(cfg.endpoints.lrclib_enabled);
    }

    #[test]
    fn round_trips_config_json() {
        let temp = std::env::temp_dir().join("sonora_config_roundtrip.json");
        let _ = std::fs::remove_file(&temp);

        let mut cfg = AppConfig::default();
        cfg.window_controls = WindowControlStyle::MacOsTrafficLights;
        cfg.spotify_auto_sync = true;
        cfg.endpoints.lossless_addon_url = Some("https://my-worker.example.workers.dev".into());
        cfg.save(&temp).unwrap();

        let loaded = AppConfig::load_or_default(&temp).unwrap();
        assert_eq!(loaded, cfg);

        let _ = std::fs::remove_file(&temp);
    }
}
