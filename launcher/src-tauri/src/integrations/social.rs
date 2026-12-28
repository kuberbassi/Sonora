use crate::state::{AppState, err_str, now_ms};
use serde::Deserialize;
use sonora_model::Track;
use sonora_ytm::social::LastFmTokenInit;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct DiscordPresenceArgs {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub artwork_url: Option<String>,
    pub playing: bool,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
    pub video_id: Option<String>,
}

fn bundled_lastfm_keys() -> Option<(String, String)> {
    let k = option_env!("LASTFM_API_KEY")
        .map(str::to_string)
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("LASTFM_API_KEY").ok())
        .unwrap_or_default();
    let s = option_env!("LASTFM_API_SECRET")
        .map(str::to_string)
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("LASTFM_API_SECRET").ok())
        .unwrap_or_default();
    let k = k.trim();
    let s = s.trim();
    (!k.is_empty() && !s.is_empty()).then(|| (k.to_string(), s.to_string()))
}

pub(super) fn bundled_discord_app_id() -> Option<String> {
    let compiled = option_env!("DISCORD_APP_ID").unwrap_or("").trim();
    if !compiled.is_empty() {
        return Some(compiled.to_string());
    }
    std::env::var("DISCORD_APP_ID")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

pub(super) fn effective_lastfm_keys(state: &AppState) -> Option<(String, String)> {
    if let Ok(db) = state.db.lock() {
        let k = crate::secrets::get_secret(&db, "lastfm_key").unwrap_or_default();
        let s = crate::secrets::get_secret(&db, "lastfm_secret").unwrap_or_default();
        if !k.trim().is_empty() && !s.trim().is_empty() {
            return Some((k.trim().to_string(), s.trim().to_string()));
        }
    }
    bundled_lastfm_keys()
}

#[tauri::command]
pub async fn set_listenbrainz_token(
    state: State<'_, AppState>,
    token: String,
) -> Result<Option<String>, String> {
    let clean = token.trim();
    if clean.is_empty() {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        crate::secrets::set_secret(&db, "listenbrainz_token", "")?;
        db.set_setting("listenbrainz_user", "").map_err(err_str)?;
        return Ok(None);
    }
    let user = state.ytm.listenbrainz_validate(clean).await.map_err(err_str)?;
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "listenbrainz_token", clean)?;
    db.set_setting("listenbrainz_user", &user).map_err(err_str)?;
    Ok(Some(user))
}

#[tauri::command]
pub async fn set_lastfm_keys(
    state: State<'_, AppState>,
    api_key: String,
    secret: String,
) -> Result<bool, String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "lastfm_key", api_key.trim())?;
    crate::secrets::set_secret(&db, "lastfm_secret", secret.trim())?;
    Ok(!api_key.trim().is_empty() && !secret.trim().is_empty())
}

#[tauri::command]
pub async fn start_lastfm_auth(state: State<'_, AppState>) -> Result<LastFmTokenInit, String> {
    let (key, secret) = effective_lastfm_keys(&state)
        .ok_or_else(|| "Enter your Last.fm API key and secret first.".to_string())?;
    state
        .ytm
        .lastfm_start_auth(&key, &secret)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn finish_lastfm_auth(
    state: State<'_, AppState>,
    token: String,
) -> Result<String, String> {
    let (key, secret) = effective_lastfm_keys(&state)
        .ok_or_else(|| "Missing Last.fm API key/secret.".to_string())?;
    let sess = state
        .ytm
        .lastfm_finish_auth(&key, &secret, &token)
        .await
        .map_err(err_str)?;
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "lastfm_session", &sess.session_key)?;
    db.set_setting("lastfm_user", &sess.username).map_err(err_str)?;
    Ok(sess.username)
}

#[tauri::command]
pub async fn sign_out_lastfm(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
    crate::secrets::set_secret(&db, "lastfm_session", "")?;
    db.set_setting("lastfm_user", "").map_err(err_str)?;
    Ok(())
}

#[tauri::command]
pub async fn scrobble_event(
    state: State<'_, AppState>,
    track: Track,
    scrobble: bool,
    started_at_ms: Option<i64>,
    duration_ms: Option<u64>,
) -> Result<(), String> {
    let (lb_token, lfm_sess) = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let lb = crate::secrets::get_secret(&db, "listenbrainz_token");
        let lfm = crate::secrets::get_secret(&db, "lastfm_session");
        (lb, lfm)
    };

    if let Some(tok) = lb_token {
        let ts = scrobble.then(|| (started_at_ms.unwrap_or_else(now_ms) / 1000).max(0) as u64);
        let _ = state
            .ytm
            .listenbrainz_submit(&tok, &track, ts, duration_ms)
            .await;
    }

    if let (Some(sk), Some((key, secret))) = (lfm_sess, effective_lastfm_keys(&state)) {
        let dur_s = duration_ms.map(|d| d / 1000);
        if scrobble {
            let ts = (started_at_ms.unwrap_or_else(now_ms) / 1000).max(0) as u64;
            let _ = state
                .ytm
                .lastfm_scrobble(&key, &secret, &sk, &track, ts, dur_s)
                .await;
        } else {
            let _ = state
                .ytm
                .lastfm_now_playing(&key, &secret, &sk, &track, dur_s)
                .await;
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn update_discord_presence(
    state: State<'_, AppState>,
    args: DiscordPresenceArgs,
) -> Result<(), String> {
    let cfg = state.config.read().await;
    if !cfg.discord_rpc_enabled {
        if let Ok(mut ipc) = state.discord.lock() {
            ipc.disconnect();
        }
        return Ok(());
    }
    let app_id = cfg
        .discord_app_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(bundled_discord_app_id);
    drop(cfg);

    let Some(id) = app_id else {
        return Ok(());
    };
    if let Ok(mut ipc) = state.discord.lock() {
        ipc.update_presence(
            &id,
            args.title.as_deref(),
            args.artist.as_deref(),
            args.artwork_url.as_deref(),
            args.playing,
            args.elapsed_ms,
            args.duration_ms,
            args.video_id.as_deref(),
        );
    }
    Ok(())
}
