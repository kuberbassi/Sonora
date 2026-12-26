use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

pub const APP_NAME: &str = "Sonora";
pub const REPO_SLUG: &str = "kuberbassi/Sonora";
pub const DEFAULT_UPDATE_URL: &str = "https://api.github.com/repos/kuberbassi/Sonora/releases/latest";
pub const DEFAULT_LOSSLESS_ADDON_URL: &str = "https://sonora-lossless-addon.kuber-bassi.workers.dev";
pub const BAKED_DISCORD_APP_ID: Option<&str> = option_env!("DISCORD_APP_ID");
pub const BAKED_LASTFM_API_KEY: Option<&str> = option_env!("LASTFM_API_KEY");
pub const BAKED_LASTFM_API_SECRET: Option<&str> = option_env!("LASTFM_API_SECRET");

pub fn default_discord_app_id() -> Option<String> {
    BAKED_DISCORD_APP_ID
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

pub fn baked_lastfm_credentials() -> Option<(String, String)> {
    let key = BAKED_LASTFM_API_KEY?.trim();
    let secret = BAKED_LASTFM_API_SECRET?.trim();
    if key.is_empty() || secret.is_empty() {
        None
    } else {
        Some((key.to_string(), secret.to_string()))
    }
}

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
    Matte,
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
            lossless_addon_url: Some(DEFAULT_LOSSLESS_ADDON_URL.to_string()),
            artist_signature_api: None,
            lrclib_enabled: true,
            simpmusic_enabled: true,
            paxsenix_enabled: true,
            better_lyrics_enabled: true,
            lyrics_plus_enabled: true,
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

fn default_audio_quality() -> String {
    "High".to_string()
}

fn default_norm_level() -> String {
    "Normal".to_string()
}

fn default_country_code() -> String {
    "US".to_string()
}

fn default_spatial_mode() -> String {
    "Off".to_string()
}

fn default_audio_backend() -> String {
    "Auto".to_string()
}

fn default_volume_pct() -> u8 {
    80
}

fn default_stereo_width() -> f32 {
    1.0
}

fn default_orbit_speed() -> String {
    "Off".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceEqProfile {
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_bands: [f32; 10],
    #[serde(default)]
    pub bass_boost_db: f32,
    #[serde(default = "default_stereo_width")]
    pub stereo_width: f32,
}

fn default_accent_argb() -> u32 {
    0xFFF4F4F6
}

fn default_glass_intensity() -> f32 {
    0.65
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme_mode: ThemeMode,
    pub pure_black: bool,
    #[serde(default = "default_accent_argb")]
    pub accent_argb: u32,
    pub color_from_artwork: bool,
    pub window_controls: WindowControlStyle,
    pub glass_style: GlassStyle,
    #[serde(default = "default_glass_intensity")]
    pub glass_intensity: f32,
    pub reduce_motion: bool,
    pub yt_history_two_way_sync: bool,
    pub spotify_auto_sync: bool,
    #[serde(default = "default_true")]
    pub spotify_save_likes: bool,
    #[serde(default = "default_playback_speed")]
    pub playback_speed: f32,
    #[serde(default)]
    pub crossfade_ms: u32,
    #[serde(default = "default_true")]
    pub normalize_volume: bool,
    #[serde(default = "default_norm_level")]
    pub normalization_level: String,
    #[serde(default = "default_audio_quality")]
    pub audio_quality: String,
    #[serde(default = "default_true")]
    pub eq_enabled: bool,
    #[serde(default = "default_eq_preset")]
    pub eq_preset: String,
    #[serde(default)]
    pub eq_bands: [f32; 10],
    #[serde(default)]
    pub ab_bypass_matched: bool,
    #[serde(default = "default_true")]
    pub auto_device_eq: bool,
    #[serde(default)]
    pub device_eq_profiles: std::collections::HashMap<String, DeviceEqProfile>,
    #[serde(default = "default_true")]
    pub discord_rpc_enabled: bool,
    #[serde(default)]
    pub discord_app_id: Option<String>,
    #[serde(default = "default_true")]
    pub auto_play_radio: bool,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub compact_rows: bool,
    #[serde(default = "default_true")]
    pub visualizer_enabled: bool,
    #[serde(default = "default_true")]
    pub lyrics_blur_lines: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default = "default_true")]
    pub launch_at_login: bool,
    #[serde(default)]
    pub onboarding_done: bool,
    #[serde(default = "default_country_code")]
    pub country_code: String,
    #[serde(default)]
    pub taste_genres: Vec<String>,
    #[serde(default)]
    pub taste_artists: Vec<String>,
    #[serde(default = "default_spatial_mode")]
    pub spatial_mode: String,
    #[serde(default = "default_audio_backend")]
    pub audio_backend: String,
    #[serde(default)]
    pub bass_boost_db: f32,
    #[serde(default = "default_stereo_width")]
    pub stereo_width: f32,
    #[serde(default)]
    pub reverb_level: f32,
    #[serde(default = "default_true")]
    pub pitch_linked: bool,
    #[serde(default = "default_orbit_speed")]
    pub eight_d_speed: String,
    #[serde(default = "default_orbit_speed")]
    pub space_3d_speed: String,
    #[serde(default)]
    pub output_device_id: Option<String>,
    #[serde(default)]
    pub dac_passthrough: bool,
    #[serde(default = "default_volume_pct")]
    pub volume_pct: u8,
    #[serde(default)]
    pub muted: bool,
    pub endpoints: ServiceEndpoints,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            pure_black: true,
            accent_argb: default_accent_argb(),
            color_from_artwork: true,
            window_controls: WindowControlStyle::WindowsGlass,
            glass_style: GlassStyle::Liquid,
            glass_intensity: default_glass_intensity(),
            reduce_motion: false,
            yt_history_two_way_sync: true,
            spotify_auto_sync: true,
            spotify_save_likes: true,
            playback_speed: 1.0,
            crossfade_ms: 0,
            normalize_volume: true,
            normalization_level: "Normal".to_string(),
            audio_quality: "High".to_string(),
            eq_enabled: true,
            eq_preset: "Flat".to_string(),
            eq_bands: [0.0; 10],
            ab_bypass_matched: false,
            auto_device_eq: true,
            device_eq_profiles: std::collections::HashMap::new(),
            discord_rpc_enabled: true,
            discord_app_id: default_discord_app_id(),
            auto_play_radio: true,
            sidebar_collapsed: false,
            compact_rows: false,
            visualizer_enabled: true,
            lyrics_blur_lines: true,
            close_to_tray: true,
            auto_update: true,
            launch_at_login: true,
            onboarding_done: false,
            country_code: "US".to_string(),
            taste_genres: Vec::new(),
            taste_artists: Vec::new(),
            spatial_mode: "Off".to_string(),
            audio_backend: "Auto".to_string(),
            bass_boost_db: 0.0,
            stereo_width: 1.0,
            reverb_level: 0.0,
            pitch_linked: true,
            eight_d_speed: "Off".to_string(),
            space_3d_speed: "Off".to_string(),
            output_device_id: None,
            dac_passthrough: false,
            volume_pct: default_volume_pct(),
            muted: false,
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
        let mut cfg: Self = serde_json::from_str(&raw)?;
        cfg.glass_intensity = cfg.glass_intensity.clamp(0.0, 1.0);
        if cfg
            .endpoints
            .lossless_addon_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
        {
            cfg.endpoints.lossless_addon_url = Some(DEFAULT_LOSSLESS_ADDON_URL.to_string());
        }
        if cfg
            .discord_app_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
        {
            cfg.discord_app_id = default_discord_app_id();
        }
        Ok(cfg)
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
        assert_eq!(
            cfg.endpoints.lossless_addon_url.as_deref(),
            Some(DEFAULT_LOSSLESS_ADDON_URL)
        );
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
