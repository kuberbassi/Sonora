use crate::state::{AppState, err_str, sync_proxy_settings};
use sonora_core::{SubsonicAlbumPage, SubsonicArtistPage, SubsonicPlaylistPage, SubsonicStatus};
use sonora_model::{
    ArtistReleaseAlert, AudiobookItem, AudiobookPage, CommentPage, CommentThread, FollowedArtist,
    PodcastShow, PodcastShowPage, SubsonicAlbum, SubsonicArtist, SubsonicPlaylist,
    SubsonicSearchResults, Track,
};
use tauri::State;

#[tauri::command]
pub async fn browse_podcast_show(
    state: State<'_, AppState>,
    show_id: String,
) -> Result<PodcastShowPage, String> {
    state.core.browse_podcast_show(&show_id).await.map_err(err_str)
}

#[tauri::command]
pub async fn search_rss_podcasts(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<PodcastShow>, String> {
    state.core.search_rss_podcasts(&query).await.map_err(err_str)
}

#[tauri::command]
pub async fn open_comment_thread(
    state: State<'_, AppState>,
    video_id: String,
) -> Result<CommentThread, String> {
    state.core.open_comment_thread(&video_id).await.map_err(err_str)
}

#[tauri::command]
pub async fn fetch_comment_page(
    state: State<'_, AppState>,
    continuation_token: String,
) -> Result<CommentPage, String> {
    state
        .core
        .fetch_comment_page(&continuation_token)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn mutate_comment(
    state: State<'_, AppState>,
    kind: String,
    params: String,
    text: Option<String>,
) -> Result<CommentPage, String> {
    state
        .core
        .mutate_comment(&kind, &params, text.as_deref())
        .await
        .map_err(err_str)
}

#[tauri::command]
pub fn follow_artist(
    state: State<'_, AppState>,
    browse_id: String,
    name: String,
    thumbnail_url: Option<String>,
    known_release_ids: Option<Vec<String>>,
) -> Result<Vec<FollowedArtist>, String> {
    state
        .core
        .follow_artist(
            &browse_id,
            &name,
            thumbnail_url,
            known_release_ids.unwrap_or_default(),
        )
        .map_err(err_str)
}

#[tauri::command]
pub fn unfollow_artist(
    state: State<'_, AppState>,
    browse_id: String,
) -> Result<Vec<FollowedArtist>, String> {
    state.core.unfollow_artist(&browse_id).map_err(err_str)
}

#[tauri::command]
pub fn list_followed_artists(state: State<'_, AppState>) -> Result<Vec<FollowedArtist>, String> {
    state.core.list_followed_artists().map_err(err_str)
}

#[tauri::command]
pub async fn check_followed_releases(
    state: State<'_, AppState>,
) -> Result<Vec<ArtistReleaseAlert>, String> {
    state.core.check_followed_releases().await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_connect(
    state: State<'_, AppState>,
    address: String,
    user: String,
    password: String,
) -> Result<SubsonicStatus, String> {
    let cfg = state
        .ytm
        .subsonic_connect(&address, &user, &password)
        .await
        .map_err(err_str)?;
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        crate::secrets::save_subsonic_server(&db, &cfg)?;
    }
    let status = state
        .core
        .sync_subsonic_session_config(Some(&cfg))
        .map_err(err_str)?;
    sync_proxy_settings(&state);
    Ok(status)
}

#[tauri::command]
pub fn subsonic_disconnect(state: State<'_, AppState>) -> Result<SubsonicStatus, String> {
    {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.clear_subsonic_server().map_err(err_str)?;
    }
    let status = state
        .core
        .sync_subsonic_session_config(None)
        .map_err(err_str)?;
    sync_proxy_settings(&state);
    Ok(status)
}

#[tauri::command]
pub fn subsonic_status(state: State<'_, AppState>) -> Result<SubsonicStatus, String> {
    state.core.subsonic_status().map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<SubsonicSearchResults, String> {
    state.core.subsonic_search(&query).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_albums(
    state: State<'_, AppState>,
    list_type: Option<String>,
    size: Option<usize>,
) -> Result<Vec<SubsonicAlbum>, String> {
    state
        .core
        .subsonic_albums(list_type.as_deref().unwrap_or("newest"), size.unwrap_or(40))
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_album(
    state: State<'_, AppState>,
    album_id: String,
) -> Result<SubsonicAlbumPage, String> {
    state.core.subsonic_album(&album_id).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_artists(state: State<'_, AppState>) -> Result<Vec<SubsonicArtist>, String> {
    state.core.subsonic_artists().await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_artist(
    state: State<'_, AppState>,
    id: String,
) -> Result<SubsonicArtistPage, String> {
    state.core.subsonic_artist(&id).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_playlist(
    state: State<'_, AppState>,
    id: String,
) -> Result<SubsonicPlaylistPage, String> {
    state.core.subsonic_playlist(&id).await.map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_random_songs(
    state: State<'_, AppState>,
    size: Option<usize>,
) -> Result<Vec<Track>, String> {
    state
        .core
        .subsonic_random_songs(size.unwrap_or(50))
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_playlists(
    state: State<'_, AppState>,
) -> Result<Vec<SubsonicPlaylist>, String> {
    state.core.subsonic_playlists().await.map_err(err_str)
}

#[tauri::command]
pub fn subsonic_stream_url(
    state: State<'_, AppState>,
    song_id: String,
) -> Result<String, String> {
    state.core.subsonic_stream_url(&song_id).map_err(err_str)
}

#[tauri::command]
pub fn subsonic_resolve_cover_url(
    state: State<'_, AppState>,
    cover_ref: String,
    size: Option<u32>,
) -> Result<String, String> {
    state
        .core
        .subsonic_resolve_cover_url(&cover_ref, size.unwrap_or(600))
        .map_err(err_str)
}

#[tauri::command]
pub async fn subsonic_scrobble(
    state: State<'_, AppState>,
    song_id: String,
    time_ms: i64,
    submission: bool,
) -> Result<(), String> {
    state
        .core
        .subsonic_scrobble(&song_id, time_ms, submission)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn search_audiobooks(
    state: State<'_, AppState>,
    query: Option<String>,
    page: Option<usize>,
) -> Result<Vec<AudiobookItem>, String> {
    state
        .core
        .search_audiobooks(query.as_deref(), page.unwrap_or(1))
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn fetch_audiobook(
    state: State<'_, AppState>,
    id: String,
) -> Result<AudiobookPage, String> {
    state.core.fetch_audiobook(&id).await.map_err(err_str)
}

#[tauri::command]
pub fn audiobook_chapter_url(state: State<'_, AppState>, chapter_id: String) -> Option<String> {
    state.core.audiobook_chapter_url(&chapter_id)
}

#[tauri::command]
pub fn room_sign(
    private_key: Vec<u8>,
    tags: Vec<Vec<String>>,
    content: String,
    created_at: u64,
) -> Result<sonora_core::connect::NostrEvent, String> {
    sonora_core::together::sign_room_event(&private_key, tags, content, created_at)
}

#[tauri::command]
pub fn room_shared_secret(private_key: Vec<u8>, public_key: Vec<u8>) -> Result<Vec<u8>, String> {
    sonora_core::together::room_shared_secret(&private_key, &public_key)
}

#[tauri::command]
pub fn room_verify(event: sonora_core::connect::NostrEvent) -> bool {
    event.kind == 21420 && event.verify().is_ok()
}
