#[cfg(windows)]
mod win32_taskbar;

use serde::{Deserialize, Serialize};
use sonora_config::AppConfig;
use sonora_db::{PlayEntry, PlaylistSummary, SonoraDb, SpotifySyncLink};
use sonora_model::Track;
use sonora_ytm::{BrowsePage, YtmClient};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::RwLock;

struct TrayItems {
    now_playing: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
}

struct AppState {
    db: Mutex<SonoraDb>,
    config: RwLock<AppConfig>,
    config_path: PathBuf,
    ytm: YtmClient,
    tray: Mutex<Option<TrayItems>>,
}

#[derive(Debug, Serialize)]
struct BootstrapPayload {
    config: AppConfig,
    playlists: Vec<PlaylistSummary>,
    liked_ids: Vec<String>,
    recent: Vec<PlayEntry>,
    spotify_syncs: Vec<SpotifySyncLink>,
    ytm_signed_in: bool,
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

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn err_str(e: impl std::fmt::Display) -> String {
    e.to_string()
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
    })
}

#[tauri::command]
async fn save_config(state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, String> {
    config.save(&state.config_path).map_err(err_str)?;
    *state.config.write().await = config.clone();
    Ok(config)
}

#[tauri::command]
async fn set_ytm_cookie(state: State<'_, AppState>, cookie: String) -> Result<bool, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    db.set_setting("ytm_cookie", cookie.trim()).map_err(err_str)?;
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
        return Err("Sign in or paste your YouTube Music cookie in Account Settings to sync history.".into());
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

    // Match top batch of tracks cleanly against YouTube Music without stalling UI.
    let mut matched = Vec::new();
    let mut unmatched_count = 0usize;
    let mut seen = HashSet::new();
    for item in sp.tracks.iter().take(35) {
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
        db.create_playlist(&local_playlist_id, &sp.title)
            .map_err(err_str)?;
        db.rename_playlist(&local_playlist_id, &sp.title)
            .map_err(err_str)?;
        db.replace_playlist_tracks(&local_playlist_id, &matched)
            .map_err(err_str)?;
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
    let config = AppConfig::load_or_default(&config_path).unwrap_or_default();
    let db = SonoraDb::open(&dir.join("library.db")).expect("failed to open sonora library.db");
    let ytm = YtmClient::new(None).expect("failed to initialize sonora-ytm HTTP client");

    tauri::Builder::default()
        .manage(AppState {
            db: Mutex::new(db),
            config: RwLock::new(config),
            config_path,
            ytm,
            tray: Mutex::new(None),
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sonora");
}
