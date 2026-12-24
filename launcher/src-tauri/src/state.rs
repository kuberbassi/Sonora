use crate::audio_proxy::StreamProxyState;
use crate::discord_ipc::DiscordIpc;
use sonora_core::SonoraCore;
use sonora_wasapi::WasapiEngine;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{IconMenuItem, MenuItem};
use tokio::sync::{oneshot, watch};

pub struct TrayItems {
    pub now_playing: MenuItem<tauri::Wry>,
    pub toggle: IconMenuItem<tauri::Wry>,
    pub play_icon: Image<'static>,
    pub pause_icon: Image<'static>,
}

pub struct AppState {
    pub core: Arc<SonoraCore>,
    pub downloads_dir: PathBuf,
    pub proxy: StreamProxyState,
    pub proxy_port: u16,
    pub tray: Mutex<Option<TrayItems>>,
    pub discord: Mutex<DiscordIpc>,
    pub pairing_cancel: Mutex<Option<watch::Sender<bool>>>,
    pub connect_changed: tokio::sync::Notify,
    pub connect_control: Mutex<Option<crate::device_connect::ConnectControlHandle>>,
    pub ctx_track_json: Mutex<Option<String>>,
    pub worker_pending: Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>>,
    pub worker_seq: Arc<AtomicU64>,
    pub audio_engine: Mutex<WasapiEngine>,
    pub audio_epoch: AtomicU64,
    pub audio_queue_epoch: AtomicU64,
    pub spotify_sync_lock: tokio::sync::Mutex<()>,
}

impl Deref for AppState {
    type Target = SonoraCore;

    fn deref(&self) -> &Self::Target {
        &self.core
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
        let cookie = crate::secrets::get_secret(&db, "ytm_cookie");
        if let Ok(mut g) = state.proxy.cookie.lock() {
            *g = cookie;
        }
        let subsonic_cfg = crate::secrets::get_subsonic_server(&db);
        if let Ok(mut g) = state.proxy.subsonic_cfg.lock() {
            *g = subsonic_cfg;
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
