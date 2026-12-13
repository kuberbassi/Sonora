mod audio_proxy;
mod discord_ipc;
mod integrations;
mod phone_pairing;
mod state;
mod webview_opt;
#[cfg(windows)]
mod win32_taskbar;

use audio_proxy::{StreamProxyState, spawn_stream_proxy};
use discord_ipc::DiscordIpc;
use serde::{Deserialize, Serialize};
use sonora_config::{AppConfig, GlassStyle, ThemeMode};
use sonora_db::{PlayEntry, PlaylistSummary, SonoraDb, SpotifySyncLink};
use sonora_model::Track;
use sonora_ytm::{BrowsePage, YtmClient};
use state::{AppState, TrayItems, err_str, now_ms, sync_proxy_settings};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::{Color, Effect, EffectState, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::RwLock;

#[derive(Debug, Serialize)]
struct BootstrapPayload {
    config: AppConfig,
    playlists: Vec<PlaylistSummary>,
    liked_ids: Vec<String>,
    recent: Vec<PlayEntry>,
    spotify_syncs: Vec<SpotifySyncLink>,
    ytm_signed_in: bool,
    proxy_port: u16,
}

#[derive(Debug, Serialize)]
struct HistorySyncResult {
    added_count: usize,
    recent: Vec<PlayEntry>,
}

#[derive(Debug, Serialize)]
struct SpotifySyncResult {
    link: SpotifySyncLink,
    matched_tracks: Vec<Track>,
    unmatched_count: usize,
}

#[derive(Debug, Deserialize)]
struct UpdatePlaybackArgs {
    title: Option<String>,
    artist: Option<String>,
    playing: bool,
    liked: bool,
}

fn data_dir() -> PathBuf {
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        PathBuf::from(home).join(".sonora")
    } else {
        std::env::temp_dir().join("sonora")
    }
}

#[tauri::command]
async fn get_bootstrap(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let config = state.config.read().await.clone();
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    let playlists = db.list_playlists().map_err(err_str)?;
    let liked_ids: Vec<String> = db.liked_ids().map_err(err_str)?.into_iter().collect();
    let recent = db.list_recent(40).map_err(err_str)?;
    let spotify_syncs = db.list_spotify_syncs().map_err(err_str)?;
    let ytm_signed_in = db
        .get_setting("ytm_cookie")
        .map_err(err_str)?
        .is_some_and(|s| !s.trim().is_empty());
    Ok(BootstrapPayload {
        config,
        playlists,
        liked_ids,
        recent,
        spotify_syncs,
        ytm_signed_in,
        proxy_port: state.proxy_port,
    })
}

#[tauri::command]
async fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    config.save(&state.config_path).map_err(err_str)?;
    state.ytm.set_country_code(&config.country_code);
    *state.config.write().await = config.clone();
    sync_proxy_settings(&state);
    apply_window_material(&app, &config);
    Ok(config)
}

pub fn apply_window_material(app: &AppHandle, config: &AppConfig) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let is_light = matches!(config.theme_mode, ThemeMode::Light);
    let effects = match config.glass_style {
        GlassStyle::Solid => None,
        GlassStyle::Frosted => {
            // Native OS Acrylic frosted glass backdrop
            let tint = if is_light {
                Color(246, 246, 250, 175)
            } else if config.pure_black {
                Color(4, 4, 6, 195)
            } else {
                Color(16, 16, 22, 165)
            };
            Some(
                EffectsBuilder::new()
                    .effect(Effect::Acrylic)
                    .state(EffectState::Active)
                    .color(tint)
                    .build(),
            )
        }
        GlassStyle::Liquid => {
            // Clear high-translucency Acrylic so specular Liquid Glass rim highlights & wallpaper colors refract cleanly
            let tint = if is_light {
                Color(250, 250, 255, 78)
            } else if config.pure_black {
                Color(0, 0, 0, 145)
            } else {
                Color(12, 14, 22, 72)
            };
            Some(
                EffectsBuilder::new()
                    .effects([Effect::Acrylic, Effect::Blur])
                    .state(EffectState::Active)
                    .color(tint)
                    .build(),
            )
        }
    };
    let _ = win.set_effects(effects);
}

#[tauri::command]
async fn set_ytm_cookie(state: State<'_, AppState>, cookie: String) -> Result<bool, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.set_setting("ytm_cookie", cookie.trim()).map_err(err_str)?;
    drop(db);
    sync_proxy_settings(&state);
    Ok(!cookie.trim().is_empty())
}

#[tauri::command]
async fn browse_ytm(state: State<'_, AppState>, browse_id: String) -> Result<BrowsePage, String> {
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.get_setting("ytm_cookie").ok().flatten());
    state
        .ytm
        .browse(&browse_id, cookie.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
async fn search_songs(state: State<'_, AppState>, query: String) -> Result<Vec<Track>, String> {
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.get_setting("ytm_cookie").ok().flatten());
    state
        .ytm
        .search_songs(&query, cookie.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
async fn fetch_next_up(
    state: State<'_, AppState>,
    video_id: String,
    playlist_id: Option<String>,
) -> Result<Vec<Track>, String> {
    let cookie = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.get_setting("ytm_cookie").ok().flatten());
    state
        .ytm
        .next_up(&video_id, playlist_id.as_deref(), cookie.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
async fn toggle_like(
    state: State<'_, AppState>,
    track: Track,
    liked: bool,
) -> Result<Vec<String>, String> {
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.set_liked(&track, liked, now_ms()).map_err(err_str)?;
    Ok(db.liked_ids().map_err(err_str)?.into_iter().collect())
}

#[tauri::command]
async fn list_liked(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.list_liked().map_err(err_str)
}

#[tauri::command]
async fn record_play(
    state: State<'_, AppState>,
    track: Track,
    heard_ms: Option<i64>,
) -> Result<Vec<PlayEntry>, String> {
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.record_play(&track, now_ms(), heard_ms).map_err(err_str)?;
    db.list_recent(40).map_err(err_str)
}

#[tauri::command]
async fn get_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.list_playlist_tracks(&playlist_id).map_err(err_str)
}

#[tauri::command]
async fn create_playlist(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<PlaylistSummary>, String> {
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    let id = format!("pl-{}", now_ms());
    db.create_playlist(&id, name.trim()).map_err(err_str)?;
    db.list_playlists().map_err(err_str)
}

#[tauri::command]
async fn delete_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<PlaylistSummary>, String> {
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.delete_playlist(&playlist_id).map_err(err_str)?;
    db.list_playlists().map_err(err_str)
}

#[tauri::command]
async fn sync_ytm_history(state: State<'_, AppState>) -> Result<HistorySyncResult, String> {
    let cookie = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.get_setting("ytm_cookie")
            .map_err(err_str)?
            .unwrap_or_default()
    };
    if cookie.trim().is_empty() {
        return Err("Sign in with Google or paste your YouTube Music cookie in Account Settings to sync history.".into());
    }
    let remote = state.ytm.fetch_history(&cookie).await.map_err(err_str)?;
    let base_time = now_ms();
    let pairs: Vec<(Track, i64)> = remote
        .into_iter()
        .enumerate()
        .map(|(i, t)| (t, base_time - (i as i64) * 60_000))
        .collect();
    let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    let added_count = db.merge_remote_plays(&pairs, 300_000).map_err(err_str)?;
    let recent = db.list_recent(40).map_err(err_str)?;
    Ok(HistorySyncResult { added_count, recent })
}

#[tauri::command]
async fn sync_spotify_playlist(
    state: State<'_, AppState>,
    source_url: String,
    auto_sync: bool,
) -> Result<SpotifySyncResult, String> {
    let sp = state
        .ytm
        .fetch_spotify_playlist(&source_url)
        .await
        .map_err(err_str)?;
    let local_playlist_id = format!("sp-{}", sp.id);

    let mut matched = Vec::new();
    let mut unmatched_count = 0usize;
    let mut seen = HashSet::new();
    for item in sp.tracks.iter().take(40) {
        let q = format!("{} {}", item.title, item.artist);
        match state.ytm.search_songs(&q, None).await {
            Ok(mut hits) if !hits.is_empty() => {
                let t = hits.remove(0);
                if seen.insert(t.id.clone()) {
                    matched.push(t);
                }
            }
            _ => {
                unmatched_count += 1;
            }
        }
    }

    let link = SpotifySyncLink {
        id: format!("sync-{}", sp.id),
        source_url,
        title: sp.title.clone(),
        local_playlist_id: local_playlist_id.clone(),
        auto_sync,
        last_synced_at_ms: now_ms(),
        track_count: matched.len() as i64,
    };

    {
        let mut db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.create_playlist(&local_playlist_id, &sp.title).map_err(err_str)?;
        db.rename_playlist(&local_playlist_id, &sp.title).map_err(err_str)?;
        db.replace_playlist_tracks(&local_playlist_id, &matched).map_err(err_str)?;
        db.upsert_spotify_sync(&link).map_err(err_str)?;
    }

    Ok(SpotifySyncResult {
        link,
        matched_tracks: matched,
        unmatched_count,
    })
}

#[tauri::command]
async fn remove_spotify_sync(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<SpotifySyncLink>, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.remove_spotify_sync(&id).map_err(err_str)?;
    db.list_spotify_syncs().map_err(err_str)
}

#[tauri::command]
async fn update_playback_metadata(
    app: AppHandle,
    state: State<'_, AppState>,
    args: UpdatePlaybackArgs,
) -> Result<(), String> {
    let label = match (&args.title, &args.artist) {
        (Some(t), Some(a)) if !t.is_empty() => format!("{t} · {a}"),
        (Some(t), _) if !t.is_empty() => t.clone(),
        _ => "Nothing playing".to_string(),
    };

    if let Some(win) = app.get_webview_window("main") {
        let win_title = if label == "Nothing playing" {
            "Sonora".to_string()
        } else {
            format!("{label} — Sonora")
        };
        let _ = win.set_title(&win_title);
    }

    if let Some(tray) = app.tray_by_id("sonora-tray") {
        let _ = tray.set_tooltip(Some(format!("Sonora — {label}")));
    }
    if let Ok(guard) = state.tray.lock() {
        if let Some(items) = guard.as_ref() {
            let _ = items.now_playing.set_text(&label);
            let _ = items
                .toggle
                .set_text(if args.playing { "Pause" } else { "Play" });
        }
    }

    #[cfg(windows)]
    win32_taskbar::sync_buttons(args.playing, args.liked);

    Ok(())
}

pub fn run() {
    let dir = data_dir();
    let config_path = dir.join("config.json");
    let downloads_dir = dir.join("downloads");
    let config = AppConfig::load_or_default(&config_path).unwrap_or_default();
    let db = SonoraDb::open(&dir.join("library.db")).expect("failed to open sonora library.db");
    let ytm = Arc::new(YtmClient::new(None).expect("failed to initialize sonora-ytm HTTP client"));
    ytm.set_country_code(&config.country_code);
    let ytm_warm = ytm.clone();
    std::thread::spawn(move || {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
            rt.block_on(ytm_warm.warm_up());
        }
    });

    let mut download_map = HashMap::new();
    if let Ok(list) = db.list_downloads() {
        for item in list {
            let mime = if item.file_path.ends_with(".flac") {
                "audio/flac"
            } else if item.file_path.ends_with(".m4a") {
                "audio/mp4"
            } else {
                "audio/webm"
            };
            download_map.insert(item.track.id, (PathBuf::from(item.file_path), mime.to_string()));
        }
    }
    let cookie_init = db
        .get_setting("ytm_cookie")
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty());

    let proxy = StreamProxyState {
        ytm: ytm.clone(),
        cache: Arc::new(Mutex::new(HashMap::new())),
        downloads: Arc::new(Mutex::new(download_map)),
        cookie: Arc::new(Mutex::new(cookie_init)),
        lossless_url: Arc::new(Mutex::new(config.endpoints.lossless_addon_url.clone())),
        prefer_lossless: Arc::new(Mutex::new(
            config.audio_quality.eq_ignore_ascii_case("lossless"),
        )),
        jiosaavn_enabled: Arc::new(Mutex::new(config.endpoints.jiosaavn_direct_enabled)),
    };
    let proxy_port = spawn_stream_proxy(proxy.clone()).unwrap_or(0);

    tauri::Builder::default()
        .manage(AppState {
            db: Mutex::new(db),
            config: RwLock::new(config),
            config_path,
            downloads_dir,
            ytm,
            proxy,
            proxy_port,
            tray: Mutex::new(None),
            discord: Mutex::new(DiscordIpc::default()),
            pairing_cancel: Mutex::new(None),
            ctx_track_json: Mutex::new(None),
        })
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            if let Some(action) = id.strip_prefix("ctx:") {
                let st = app.state::<AppState>();
                let track_json = st.ctx_track_json.lock().ok().and_then(|g| g.clone());
                if let Some(tj) = track_json {
                    let _ = app.emit(
                        "sonora://ctx-action",
                        serde_json::json!({ "action": action, "track_json": tj }),
                    );
                }
            }
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        let st = window.app_handle().state::<AppState>();
                        let hide_to_tray = st.config.try_read().map(|c| c.close_to_tray).unwrap_or(true);
                        if hide_to_tray {
                            api.prevent_close();
                            let _ = window.hide();
                            std::thread::spawn(webview_opt::trim_process_tree);
                        }
                    }
                    tauri::WindowEvent::Resized(_) => {
                        if window.is_minimized().unwrap_or(false) {
                            std::thread::spawn(webview_opt::trim_process_tree);
                        }
                    }
                    _ => {}
                }
            }
        })
        .setup(|app| {
            let now_playing = MenuItem::with_id(app, "now", "Sonora — Ready", false, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", "Play / Pause", true, None::<&str>)?;
            let prev = MenuItem::with_id(app, "prev", "Previous", true, None::<&str>)?;
            let next = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
            let show = MenuItem::with_id(app, "show", "Show Sonora", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Sonora", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &now_playing,
                    &PredefinedMenuItem::separator(app)?,
                    &toggle,
                    &prev,
                    &next,
                    &PredefinedMenuItem::separator(app)?,
                    &show,
                    &quit,
                ],
            )?;

            if let Ok(mut guard) = app.state::<AppState>().tray.lock() {
                *guard = Some(TrayItems {
                    now_playing,
                    toggle,
                });
            }

            let tray_icon = app.default_window_icon().cloned();
            let mut builder = TrayIconBuilder::with_id("sonora-tray")
                .menu(&menu)
                .tooltip("Sonora")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => {
                        let _ = app.emit("sonora://media-action", "toggle");
                    }
                    "prev" => {
                        let _ = app.emit("sonora://media-action", "previous");
                    }
                    "next" => {
                        let _ = app.emit("sonora://media-action", "next");
                    }
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "quit" => {
                        #[cfg(windows)]
                        win32_taskbar::cleanup();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            if win.is_visible().unwrap_or(false) {
                                let _ = win.hide();
                            } else {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                    }
                });
            if let Some(ic) = tray_icon {
                builder = builder.icon(ic);
            }
            let _ = builder.build(app)?;

            #[cfg(windows)]
            {
                win32_taskbar::set_wry_handle(app.handle().clone());
                win32_taskbar::install(app.handle());
            }

            if let Ok(cfg) = app.state::<AppState>().config.try_read() {
                apply_window_material(app.handle(), &cfg);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            save_config,
            set_ytm_cookie,
            browse_ytm,
            search_songs,
            fetch_next_up,
            toggle_like,
            list_liked,
            record_play,
            get_playlist_tracks,
            create_playlist,
            delete_playlist,
            sync_ytm_history,
            sync_spotify_playlist,
            remove_spotify_sync,
            update_playback_metadata,
            integrations::resolve_stream_info,
            integrations::open_ytm_login,
            integrations::sign_out_ytm,
            integrations::open_spotify_login,
            integrations::sign_out_spotify,
            integrations::sync_spotify_account,
            integrations::sync_due_spotify_playlists,
            integrations::search_all,
            integrations::fetch_lyrics,
            integrations::fetch_sponsorblock,
            integrations::fetch_song_bio,
            integrations::fetch_radio_stations,
            integrations::download_track,
            integrations::list_downloads,
            integrations::remove_download,
            integrations::get_replay_stats,
            integrations::get_integrations_status,
            integrations::set_listenbrainz_token,
            integrations::set_lastfm_keys,
            integrations::start_lastfm_auth,
            integrations::finish_lastfm_auth,
            integrations::sign_out_lastfm,
            integrations::scrobble_event,
            integrations::update_discord_presence,
            integrations::add_track_to_playlist,
            integrations::remove_playlist_track,
            integrations::rename_playlist,
            integrations::check_app_update,
            integrations::get_account_profile,
            integrations::get_spotify_mixes,
            integrations::start_phone_pairing,
            integrations::cancel_phone_pairing,
            integrations::show_track_context_menu,
            integrations::prefetch_stream,
            integrations::get_artist_hero_art,
            integrations::resolve_fallback_cover,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sonora");
}
