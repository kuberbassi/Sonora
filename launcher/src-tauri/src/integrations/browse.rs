use crate::state::{AppState, err_str};
use sonora_model::Track;
use sonora_ytm::BrowsePage;
use tauri::State;

#[tauri::command]
pub async fn get_artist_hero_art(
    state: State<'_, AppState>,
    artist_name: String,
    browse_id: String,
    titles: Vec<String>,
) -> Result<Option<sonora_ytm::covers::AppleArtistHero>, String> {
    Ok(state
        .ytm
        .fetch_apple_artist_hero(&artist_name, &browse_id, &titles)
        .await)
}

#[tauri::command]
pub async fn resolve_fallback_cover(
    state: State<'_, AppState>,
    title: String,
    artist: String,
) -> Result<Option<String>, String> {
    Ok(state.ytm.resolve_itunes_cover(&title, &artist).await)
}

pub(super) fn read_ytm_cookie(state: &AppState) -> Option<String> {
    state
        .db
        .lock()
        .ok()
        .and_then(|db| crate::secrets::get_secret(&db, "ytm_cookie"))
}

/// Fills missing track durations from SQLite cache first, then fast bounded parallel `/player` lookups.
pub async fn fill_missing_track_durations(state: &AppState, tracks: &mut [Track]) {
    state.core.fill_missing_track_durations(tracks).await;
}

#[tauri::command]
pub async fn browse_ytm_params(
    state: State<'_, AppState>,
    browse_id: String,
    params: Option<String>,
) -> Result<BrowsePage, String> {
    let cookie = read_ytm_cookie(&state);
    let mut page = state
        .ytm
        .browse_with_params(&browse_id, params.as_deref(), cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut page.tracks).await;
    Ok(page)
}

#[tauri::command]
pub async fn browse_ytm_continuation(
    state: State<'_, AppState>,
    token: String,
) -> Result<BrowsePage, String> {
    let cookie = read_ytm_cookie(&state);
    let mut page = state
        .ytm
        .browse_continuation(&token, cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut page.tracks).await;
    Ok(page)
}

#[tauri::command]
pub async fn fetch_ytm_charts(
    state: State<'_, AppState>,
    country: Option<String>,
) -> Result<BrowsePage, String> {
    let cookie = read_ytm_cookie(&state);
    let mut page = state
        .ytm
        .charts(country.as_deref(), cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut page.tracks).await;
    Ok(page)
}

#[tauri::command]
pub async fn fetch_mix_queue(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    let cookie = read_ytm_cookie(&state);
    let mut tracks = state
        .ytm
        .mix_queue(&playlist_id, cookie.as_deref())
        .await
        .map_err(err_str)?;
    fill_missing_track_durations(&state, &mut tracks).await;
    Ok(tracks)
}

#[tauri::command]
pub async fn search_suggestions(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<String>, String> {
    state.ytm.search_suggestions(&query).await.map_err(err_str)
}
