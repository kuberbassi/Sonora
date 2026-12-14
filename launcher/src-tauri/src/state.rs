use crate::audio_proxy::StreamProxyState;
use crate::discord_ipc::DiscordIpc;
use sonora_config::AppConfig;
use sonora_db::SonoraDb;
use sonora_ytm::YtmClient;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{IconMenuItem, MenuItem};
use tokio::sync::{RwLock, oneshot, watch};

pub struct TrayItems {
    pub now_playing: MenuItem<tauri::Wry>,
    pub toggle: IconMenuItem<tauri::Wry>,
    pub play_icon: Image<'static>,
    pub pause_icon: Image<'static>,
}

pub struct AppState {
    pub db: Mutex<SonoraDb>,
    pub config: RwLock<AppConfig>,
    pub config_path: PathBuf,
    pub downloads_dir: PathBuf,
    pub ytm: Arc<YtmClient>,
    pub proxy: StreamProxyState,
    pub proxy_port: u16,
    pub tray: Mutex<Option<TrayItems>>,
    pub discord: Mutex<DiscordIpc>,
    pub pairing_cancel: Mutex<Option<watch::Sender<bool>>>,
    pub ctx_track_json: Mutex<Option<String>>,
    pub worker_pending: Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>>,
    pub worker_seq: Arc<AtomicU64>,
    pub taste_session: Mutex<sonora_ytm::reco::SessionContext>,
    pub taste_state: Mutex<sonora_ytm::reco::TasteModelState>,
}

pub fn load_taste_state(db: &SonoraDb) -> sonora_ytm::reco::TasteModelState {
    db.get_setting("taste_model_v1")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_taste_state(db: &SonoraDb, model: &sonora_ytm::reco::TasteModelState) {
    if let Ok(raw) = serde_json::to_string(model) {
        let _ = db.set_setting("taste_model_v1", &raw);
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn err_str(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn sync_proxy_settings(state: &AppState) {
    if let Ok(db) = state.db.lock() {
        let cookie = db
            .get_setting("ytm_cookie")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty());
        if let Ok(mut g) = state.proxy.cookie.lock() {
            *g = cookie;
        }
    }
    if let Ok(cfg) = state.config.try_read() {
        if let Ok(mut g) = state.proxy.lossless_url.lock() {
            *g = cfg.endpoints.lossless_addon_url.clone();
        }
        let want_lossless = cfg.audio_quality.eq_ignore_ascii_case("lossless");
        if let Ok(mut g) = state.proxy.prefer_lossless.lock() {
            if *g != want_lossless {
                *g = want_lossless;
                if let Ok(mut cache) = state.proxy.cache.lock() {
                    cache.clear();
                }
            }
        }
        if let Ok(mut g) = state.proxy.jiosaavn_enabled.lock() {
            *g = cfg.endpoints.jiosaavn_direct_enabled;
        }
    }
}
