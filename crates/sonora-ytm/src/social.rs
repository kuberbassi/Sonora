use crate::crypto::spotify_totp;
use crate::{
    SpotifyPlaylist, SpotifyTrackItem, YtmClient, YtmError, YtmResult, parse_spotify_embed_html,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sonora_model::{SpotifyMix, Track};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;

mod lastfm;
mod listenbrainz;
mod radio;
mod extras;
use self::extras::parse_library_v3_page;
mod parse;
pub use self::parse::*;
use self::parse::{normalize_alnum, parse_web_api_track, parse_pathfinder_track, largest_spotify_image, extract_app_server_config, find_web_player_bundle_url, find_chunk_hash, extract_newest_totp_secret, extract_persisted_hash, strip_html_tags};
#[cfg(test)]
mod tests;

const SPOTIFY_WEB: &str = "https://open.spotify.com";
const SPOTIFY_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
const SPOTIFY_CDN: &str = "https://open.spotifycdn.com/cdn/build/web-player/";
const SPOTIFY_PATHFINDER: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const SPOTIFY_CLIENT_TOKEN: &str = "https://clienttoken.spotify.com/v1/clienttoken";
const SPOTIFY_SPCLIENT: &str = "https://spclient.wg.spotify.com";
const LIKED_COVER: &str = "https://misc.scdn.co/liked-songs/liked-songs-640.png";
const MAX_LIBRARY_ITEMS: usize = 5_000;
const MAX_PLAYLIST_TRACKS: usize = 100_000;
const MIX_TTL_SECS: u64 = 30 * 60;

const KNOWN_TOTP_VERSION: i32 = 12;
const KNOWN_TOTP_CODES: &[i32] = &[
    107, 81, 49, 57, 67, 93, 87, 81, 69, 67, 40, 93, 48, 50, 46, 91, 94, 113, 41, 47,
];

fn known_hashes() -> HashMap<String, String> {
    HashMap::from([
        (
            "canvas".into(),
            "575138ab27cd5c1b3e54da54d0a7cc8d85485402de26340c2145f0f6bb5e7a9f".into(),
        ),
        (
            "searchTracks".into(),
            "b02683192a98dde7966b5e6655a79eeb62713eab703eda9902c932818dd52751".into(),
        ),
        (
            "libraryV3".into(),
            "390c78e5b951029bad359785e69b07b536a509c581cbcd0aded5e5067f187455".into(),
        ),
        (
            "fetchPlaylist".into(),
            "21ea11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf".into(),
        ),
        (
            "fetchLibraryTracks".into(),
            "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240".into(),
        ),
        (
            "home".into(),
            "5fb7da7a03ee2776c0670856609cb85a189a3cecc36cc160b91cde79063b9cf1".into(),
        ),
        (
            "addToLibrary".into(),
            "896ebcb47815681340860d121cb5d494e157e2a78d3950385cd54e0393c67148".into(),
        ),
        (
            "removeFromLibrary".into(),
            "896ebcb47815681340860d121cb5d494e157e2a78d3950385cd54e0393c67148".into(),
        ),
    ])
}

#[derive(Debug, Clone)]
pub(crate) struct CachedWebBundle {
    pub client_version: String,
    pub totp_ver: i32,
    pub totp_codes: Vec<i32>,
    pub hashes: HashMap<String, String>,
    pub complete: bool,
    pub fetched_at: Instant,
}

#[derive(Debug, Clone)]
pub(crate) struct CachedSpotifyTokens {
    pub sp_dc: String,
    pub access_token: String,
    pub access_expires_at: Instant,
    pub client_id: Option<String>,
    pub client_token: Option<String>,
    pub client_expires_at: Instant,
}

#[derive(Debug, Clone)]
struct SpotifyWebSession {
    access_token: String,
    client_token: Option<String>,
    hashes: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct SpotifyLibraryEntry {
    pub id: String,
    pub title: String,
    pub cover_url: Option<String>,
    pub owner_name: Option<String>,
    pub folder_name: Option<String>,
    pub is_owned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastFmTokenInit {
    pub token: String,
    pub auth_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastFmSession {
    pub session_key: String,
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpotifyLinkKind {
    Playlist,
    Album,
    Track,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpotifyLinkRef {
    pub kind: SpotifyLinkKind,
    pub id: String,
}

impl YtmClient {
    pub async fn clear_spotify_session_cache(&self) {
        {
            let mut g = self.spotify_token_cache.lock().await;
            *g = None;
        }
        {
            let mut b = self.spotify_bundle_cache.lock().await;
            *b = None;
        }
        if let Ok(mut r) = self.spotify_radio_cache.lock() {
            r.clear();
        }
    }


    async fn read_web_player_bundle(&self, force: bool) -> CachedWebBundle {
        let mut guard = self.spotify_bundle_cache.lock().await;
        if !force {
            if let Some(ref b) = *guard {
                let ttl = if b.complete {
                    Duration::from_secs(12 * 3600)
                } else {
                    Duration::from_secs(30 * 60)
                };
                if b.fetched_at.elapsed() < ttl {
                    return b.clone();
                }
            }
        }

        let html_text = match self
            .http
            .get(format!("{SPOTIFY_WEB}/"))
            .timeout(Duration::from_secs(8))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
            _ => String::new(),
        };

        let (client_version, _html_server_time_s) = extract_app_server_config(&html_text);
        let client_version =
            client_version.unwrap_or_else(|| "1.2.77.0".to_string());
        let mut hashes = known_hashes();
        let mut secret_ver = KNOWN_TOTP_VERSION;
        let mut secret_codes: Vec<i32> = KNOWN_TOTP_CODES.to_vec();
        let mut got_secret = false;

        if let Some(bundle_url) = find_web_player_bundle_url(&html_text) {
            if let Ok(resp) = self
                .http
                .get(&bundle_url)
                .timeout(Duration::from_secs(12))
                .header("User-Agent", SPOTIFY_USER_AGENT)
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
            {
                if let Ok(bundle) = resp.text().await {
                    if let Some((ver, codes)) = extract_newest_totp_secret(&bundle) {
                        secret_ver = ver;
                        secret_codes = codes;
                        got_secret = true;
                    }
                    let mut search_chunk = String::new();
                    if let Some(hash) = find_chunk_hash(&bundle, "xpui-routes-search") {
                        let url = format!("{SPOTIFY_CDN}xpui-routes-search.{hash}.js");
                        if let Ok(sr) = self
                            .http
                            .get(&url)
                            .timeout(Duration::from_secs(8))
                            .header("User-Agent", SPOTIFY_USER_AGENT)
                            .send()
                            .await
                        {
                            if sr.status().is_success() {
                                search_chunk = sr.text().await.unwrap_or_default();
                            }
                        }
                    }
                    for op in [
                        "canvas",
                        "searchTracks",
                        "libraryV3",
                        "fetchPlaylist",
                        "fetchLibraryTracks",
                        "home",
                        "addToLibrary",
                        "removeFromLibrary",
                    ] {
                        if let Some(h) = extract_persisted_hash(&bundle, op)
                            .or_else(|| extract_persisted_hash(&search_chunk, op))
                        {
                            hashes.insert(op.to_string(), h);
                        }
                    }
                }
            }
        }

        let bundle = CachedWebBundle {
            client_version,
            totp_ver: secret_ver,
            totp_codes: secret_codes,
            hashes,
            complete: got_secret,
            fetched_at: Instant::now(),
        };
        *guard = Some(bundle.clone());
        bundle
    }

    async fn open_spotify_session(&self, sp_dc: &str) -> YtmResult<SpotifyWebSession> {
        let clean_dc = sp_dc.trim();
        if clean_dc.is_empty() {
            return Err(YtmError::Parse("Connect Spotify first.".into()));
        }
        let bundle = self.read_web_player_bundle(false).await;
        let mut tok_guard = self.spotify_token_cache.lock().await;
        if let Some(ref cached) = *tok_guard {
            if cached.sp_dc == clean_dc
                && Instant::now() + Duration::from_secs(30) < cached.access_expires_at
            {
                let ct = if cached.client_token.is_some()
                    && Instant::now() + Duration::from_secs(30) < cached.client_expires_at
                {
                    cached.client_token.clone()
                } else if let Some(ref cid) = cached.client_id {
                    self.fetch_spotify_client_token(&bundle.client_version, cid).await
                } else {
                    None
                };
                return Ok(SpotifyWebSession {
                    access_token: cached.access_token.clone(),
                    client_token: ct,
                    hashes: bundle.hashes.clone(),
                });
            }
        }

        let mut active_bundle = bundle;
        for attempt in [false, true] {
            if attempt {
                active_bundle = self.read_web_player_bundle(true).await;
            }
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let code = spotify_totp(&active_bundle.totp_codes, now_ms);

            let token_url = url::Url::parse_with_params(
                &format!("{SPOTIFY_WEB}/api/token"),
                &[
                    ("reason", "init"),
                    ("productType", "web-player"),
                    ("totp", code.as_str()),
                    ("totpServer", code.as_str()),
                    ("totpVer", &active_bundle.totp_ver.to_string()),
                ],
            )
            .map_err(|e| YtmError::Parse(e.to_string()))?;

            let token_resp = self
                .http
                .get(token_url)
                .timeout(Duration::from_secs(10))
                .header("Cookie", format!("sp_dc={clean_dc}"))
                .header("User-Agent", SPOTIFY_USER_AGENT)
                .header("Accept", "application/json")
                .header("Referer", format!("{SPOTIFY_WEB}/"))
                .send()
                .await.map_err(|error| YtmError::Parse(format!("Spotify web token request failed: {}", error.without_url())))?;

            let status = token_resp.status();
            if status.as_u16() == 401 {
                return Err(YtmError::Parse(
                    "Your Spotify sign-in has expired. Reconnect Spotify.".into(),
                ));
            }
            let body: Value = token_resp.json().await.map_err(|_| {
                YtmError::Parse(format!("Spotify rejected the web token request (HTTP {status})"))
            })?;
            if body.get("totpVerExpired").is_some() && !attempt {
                continue;
            }
            if body.get("isAnonymous").and_then(Value::as_bool) == Some(true) {
                return Err(YtmError::Parse(
                    "Spotify session is not signed in. Reconnect Spotify.".into(),
                ));
            }
            if let Some(err_msg) = body.pointer("/error/message").and_then(Value::as_str) {
                if !attempt { continue; }
                if err_msg.eq_ignore_ascii_case("Unauthorized request") {
                    let message = if !active_bundle.complete {
                        "Spotify's current web-player token information could not be read. Retry Sync when the service is reachable."
                    } else {
                        "Spotify declined the authorization request. Retry Sync or reconnect if the session has expired."
                    };
                    return Err(YtmError::Parse(message.into()));
                }
                return Err(YtmError::Parse(format!(
                    "Spotify account API unavailable ({err_msg})"
                )));
            }
            let Some(access_token) = body.get("accessToken").and_then(Value::as_str) else {
                if !attempt {
                    continue;
                }
                return Err(YtmError::Parse(format!(
                    "Spotify web player session unavailable (HTTP {status})"
                )));
            };

            let exp_ms = body
                .get("accessTokenExpirationTimestampMs")
                .and_then(Value::as_u64);
            let ttl_secs = exp_ms
                .and_then(|e| e.checked_sub(now_ms))
                .map(|diff| (diff / 1000).clamp(60, 7200))
                .unwrap_or(3000);
            let client_id = body
                .get("clientId")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let client_token = match client_id.as_deref() {
                Some(cid) => {
                    self.fetch_spotify_client_token(&active_bundle.client_version, cid)
                        .await
                }
                None => None,
            };
            let tokens = CachedSpotifyTokens {
                sp_dc: clean_dc.to_string(),
                access_token: access_token.to_string(),
                access_expires_at: Instant::now() + Duration::from_secs(ttl_secs),
                client_id,
                client_token: client_token.clone(),
                client_expires_at: Instant::now() + Duration::from_secs(3300),
            };
            *tok_guard = Some(tokens.clone());
            return Ok(SpotifyWebSession {
                access_token: tokens.access_token,
                client_token,
                hashes: active_bundle.hashes.clone(),
            });
        }

        Err(YtmError::Parse(
            "Spotify did not issue a web player token. Reconnect Spotify.".into(),
        ))
    }

    async fn fetch_spotify_client_token(&self, client_version: &str, cid: &str) -> Option<String> {
        let ct_payload = json!({
            "client_data": {
                "client_version": client_version,
                "client_id": cid,
                "js_sdk_data": {
                    "device_brand": "unknown",
                    "device_model": "unknown",
                    "os": "windows",
                    "os_version": "unknown",
                    "device_id": "7b9a41e82d3f4c6e9a1b0d2c8e7f6a5b",
                    "device_type": "computer"
                }
            }
        });
        let resp = self
            .http
            .post(SPOTIFY_CLIENT_TOKEN)
            .timeout(Duration::from_secs(6))
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .body(ct_payload.to_string())
            .send()
            .await
            .ok()?;
        let root: Value = resp.json().await.ok()?;
        if root.get("response_type").and_then(Value::as_str)
            != Some("RESPONSE_GRANTED_TOKEN_RESPONSE")
        {
            return None;
        }
        root.pointer("/granted_token/token")
            .and_then(Value::as_str)
            .map(ToString::to_string)
    }

    async fn spotify_pathfinder(
        &self,
        sp_dc: &str,
        operation: &str,
        variables: Value,
    ) -> YtmResult<Value> {
        let mut sess = self.open_spotify_session(sp_dc).await?;
        let mut refreshed_hashes = false;
        let mut refreshed_token = false;

        for retry in 0..3u32 {
            let sha = sess
                .hashes
                .get(operation)
                .cloned()
                .unwrap_or_default();
            let body = json!({
                "variables": variables,
                "operationName": operation,
                "extensions": {
                    "persistedQuery": {
                        "version": 1,
                        "sha256Hash": sha
                    }
                }
            });
            let mut req = self
                .http
                .post(SPOTIFY_PATHFINDER)
                .timeout(Duration::from_secs(12))
                .header("Authorization", format!("Bearer {}", sess.access_token))
                .header("Accept", "application/json")
                .header("Content-Type", "application/json;charset=UTF-8")
                .header("App-Platform", "WebPlayer")
                .header("Origin", SPOTIFY_WEB)
                .header("Referer", format!("{SPOTIFY_WEB}/"))
                .header("User-Agent", SPOTIFY_USER_AGENT)
                .body(body.to_string());
            if let Some(ref ct) = sess.client_token {
                req = req.header("Client-Token", ct);
            }
            let resp = match req.send().await {
                Ok(r) => r,
                Err(e) if retry < 2 => {
                    tokio::time::sleep(Duration::from_millis(450 * (retry as u64 + 1))).await;
                    let _ = e;
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            let status = resp.status().as_u16();
            if status == 401 && !refreshed_token {
                refreshed_token = true;
                {
                    let mut tg = self.spotify_token_cache.lock().await;
                    *tg = None;
                }
                sess = self.open_spotify_session(sp_dc).await?;
                continue;
            }
            if (status == 429 || (500..=504).contains(&status)) && retry < 2 {
                let wait_s = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(|s| s.clamp(1, 6))
                    .unwrap_or((retry as u64 + 1) * 1);
                tokio::time::sleep(Duration::from_secs(wait_s)).await;
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(YtmError::Parse(format!(
                    "Spotify {operation} returned HTTP {status}"
                )));
            }
            let root: Value = resp.json().await?;
            let persisted_err = root
                .get("errors")
                .and_then(Value::as_array)
                .is_some_and(|errs| {
                    errs.iter().any(|e| {
                        e.get("message")
                            .and_then(Value::as_str)
                            .is_some_and(|m| m.to_lowercase().contains("persistedquery"))
                    })
                });
            if persisted_err && !refreshed_hashes {
                refreshed_hashes = true;
                let fresh_bundle = self.read_web_player_bundle(true).await;
                sess.hashes = fresh_bundle.hashes;
                continue;
            }
            return Ok(root);
        }
        Err(YtmError::Parse(format!(
            "Spotify {operation} did not succeed after retries"
        )))
    }

    async fn spotify_me_profile(&self, sp_dc: &str) -> (Option<String>, Option<String>) {
        let Ok(sess) = self.open_spotify_session(sp_dc).await else {
            return (None, None);
        };
        let Ok(resp) = self
            .http
            .get("https://api.spotify.com/v1/me")
            .timeout(Duration::from_secs(6))
            .header("Authorization", format!("Bearer {}", sess.access_token))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .send()
            .await
        else {
            return (None, None);
        };
        if !resp.status().is_success() {
            return (None, None);
        }
        let Ok(v) = resp.json::<Value>().await else {
            return (None, None);
        };
        (
            v.get("id").and_then(Value::as_str).map(ToString::to_string),
            v.get("display_name")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        )
    }

    /// Lists EVERY playlist in the signed-in Spotify library (Liked Songs, created playlists, followed playlists,
    /// and all playlists inside Spotify Folders with full pagination & folder names preserved).
    pub async fn fetch_spotify_library_index(
        &self,
        sp_dc: &str,
    ) -> YtmResult<Vec<SpotifyLibraryEntry>> {
        let (me_id, me_name) = self.spotify_me_profile(sp_dc).await;
        let mut by_id: HashMap<String, SpotifyLibraryEntry> = HashMap::new();
        let mut order: Vec<String> = Vec::new();

        // Always prepend Liked Songs
        order.push("liked".to_string());
        by_id.insert(
            "liked".to_string(),
            SpotifyLibraryEntry {
                id: "liked".to_string(),
                title: "Spotify Liked Songs".to_string(),
                cover_url: Some(LIKED_COVER.to_string()),
                owner_name: me_name.clone(),
                folder_name: None,
                is_owned: true,
            },
        );

        // Step 1: Traverse folder hierarchy (`flatten: false`) to preserve created playlists inside Spotify folders
        let mut folder_queue: VecDeque<(Option<String>, Option<String>, usize)> = VecDeque::new();
        let mut visited_folders: HashSet<String> = HashSet::new();
        folder_queue.push_back((None, None, 0));
        let mut hierarchy_complete = true;
        let mut request_error = None;

        while let Some((folder_uri, folder_label, depth)) = folder_queue.pop_front() {
            let mut offset = 0usize;
            let mut folder_complete = false;
            while offset < MAX_LIBRARY_ITEMS {
                let vars = json!({
                    "filters": ["Playlists"],
                    "order": Value::Null,
                    "textFilter": "",
                    "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "EVENTS"],
                    "limit": 50,
                    "offset": offset,
                    "flatten": false,
                    "expandedFolders": [],
                    "folderUri": folder_uri,
                    "includeFoldersWhenFlattening": true
                });
                let root = match self.spotify_pathfinder(sp_dc, "libraryV3", vars).await {
                    Ok(root) if root.pointer("/data/me/libraryV3/items").is_some_and(Value::is_array) => root,
                    Ok(_) => break,
                    Err(error) => { request_error = Some(error); break; }
                };
                let (playlists, subfolders, raw_len, total_count) =
                    parse_library_v3_page(&root, folder_label.as_deref(), me_id.as_deref(), me_name.as_deref());
                for pl in playlists {
                    if !by_id.contains_key(&pl.id) {
                        order.push(pl.id.clone());
                    }
                    by_id.insert(pl.id.clone(), pl);
                }
                if depth >= 5 && !subfolders.is_empty() { hierarchy_complete = false; }
                if depth < 5 {
                    for (sub_uri, sub_name) in subfolders {
                        if visited_folders.insert(sub_uri.clone()) {
                            let label = match &folder_label {
                                Some(parent) if !parent.is_empty() => format!("{parent} / {sub_name}"),
                                _ => sub_name,
                            };
                            folder_queue.push_back((Some(sub_uri), Some(label), depth + 1));
                        }
                    }
                }
                offset += raw_len;
                if raw_len == 0 || (total_count > 0 && offset >= total_count) {
                    folder_complete = offset >= total_count;
                    break;
                }
            }
            hierarchy_complete &= folder_complete;
        }

        // Step 2: Paginated flat query (`flatten: true`) safety net so created or nested playlists are never missed
        let mut offset = 0usize;
        let mut flat_complete = false;
        while offset < MAX_LIBRARY_ITEMS {
            let vars = json!({
                "filters": ["Playlists"],
                "order": Value::Null,
                "textFilter": "",
                "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "EVENTS"],
                "limit": 50,
                "offset": offset,
                "flatten": true,
                "expandedFolders": [],
                "folderUri": Value::Null,
                "includeFoldersWhenFlattening": false
            });
            let root = match self.spotify_pathfinder(sp_dc, "libraryV3", vars).await {
                Ok(root) if root.pointer("/data/me/libraryV3/items").is_some_and(Value::is_array) => root,
                Ok(_) => break,
                Err(error) => { request_error = Some(error); break; }
            };
            let (playlists, _, raw_len, total_count) =
                parse_library_v3_page(&root, None, me_id.as_deref(), me_name.as_deref());
            for mut pl in playlists {
                if let Some(existing) = by_id.get(&pl.id) {
                    if existing.folder_name.is_some() {
                        pl.folder_name = existing.folder_name.clone();
                    }
                } else {
                    order.push(pl.id.clone());
                }
                by_id.insert(pl.id.clone(), pl);
            }
            offset += raw_len;
            if raw_len == 0 || (total_count > 0 && offset >= total_count) {
                flat_complete = offset >= total_count;
                break;
            }
        }

        if !hierarchy_complete && !flat_complete {
            return Err(request_error.unwrap_or_else(|| YtmError::Parse("Spotify could not read the full library. Existing playlists were kept.".into())));
        }

        let mut entries: Vec<SpotifyLibraryEntry> =
            order.into_iter().filter_map(|id| by_id.remove(&id)).collect();
        // Keep Liked Songs first, then owned/created playlists, then foldered, then followed
        if entries.len() > 1 {
            let first = entries.remove(0);
            entries.sort_by(|a, b| {
                b.is_owned
                    .cmp(&a.is_owned)
                    .then_with(|| a.folder_name.is_none().cmp(&b.folder_name.is_none()))
                    .then_with(|| a.folder_name.cmp(&b.folder_name))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
            entries.insert(0, first);
        }
        Ok(entries)
    }

    /// Lightweight revision check matching `:core/SpotifyLibrary.revision` (single 1-row read).
    pub async fn fetch_spotify_revision(
        &self,
        sp_dc: &str,
        playlist_id: &str,
    ) -> YtmResult<Option<String>> {
        if playlist_id == "liked" {
            let root = self
                .spotify_pathfinder(
                    sp_dc,
                    "fetchLibraryTracks",
                    json!({ "offset": 0, "limit": 1 }),
                )
                .await?;
            let total = root
                .pointer("/data/me/library/tracks/totalCount")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let first = root
                .pointer("/data/me/library/tracks/items/0/track/_uri")
                .and_then(Value::as_str)
                .unwrap_or("");
            return Ok(Some(format!("{total}:{first}")));
        }

        let root = self
            .spotify_pathfinder(
                sp_dc,
                "fetchPlaylist",
                json!({
                    "uri": format!("spotify:playlist:{playlist_id}"),
                    "offset": 0,
                    "limit": 1,
                    "enableWatchFeedEntrypoint": false
                }),
            )
            .await?;
        let pl = root.pointer("/data/playlistV2");
        let rev = pl
            .and_then(|v| v.get("revisionId"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        if rev.is_some() {
            return Ok(rev);
        }
        let total = pl
            .and_then(|v| v.pointer("/content/totalCount"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let first = pl
            .and_then(|v| v.pointer("/content/items/0/itemV2/data/uri"))
            .and_then(Value::as_str)
            .unwrap_or("");
        Ok(Some(format!("{total}:{first}")))
    }

    /// Full paginated playlist read via authenticated Pathfinder `fetchPlaylist` or `fetchLibraryTracks`.
    async fn fetch_spotify_web_api_playlist(
        &self,
        sp_dc: &str,
        playlist_id: &str,
    ) -> Option<SpotifyPlaylist> {
        let session = self.open_spotify_session(sp_dc).await.ok()?;
        let meta_url = format!(
            "https://api.spotify.com/v1/playlists/{playlist_id}?fields=name,images,owner(display_name),snapshot_id,tracks(total)"
        );
        let meta_resp = self
            .http
            .get(&meta_url)
            .timeout(Duration::from_secs(10))
            .header("Authorization", format!("Bearer {}", session.access_token))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .send()
            .await
            .ok()?;
        if !meta_resp.status().is_success() {
            return None;
        }
        let meta: Value = meta_resp.json().await.ok()?;
        let title = meta
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Spotify Playlist")
            .to_string();
        let cover_url = meta
            .get("images")
            .and_then(Value::as_array)
            .and_then(|imgs| {
                imgs.iter()
                    .max_by_key(|img| img.get("width").and_then(Value::as_u64).unwrap_or(0))
                    .or_else(|| imgs.first())
            })
            .and_then(|img| img.get("url"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let owner_name = meta
            .pointer("/owner/display_name")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let revision_id = meta
            .get("snapshot_id")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        let mut tracks = Vec::new();
        let expected_total = meta
            .pointer("/tracks/total")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let mut offset = 0usize;
        let mut complete = false;
        let mut next_url = Some(format!(
            "https://api.spotify.com/v1/playlists/{playlist_id}/tracks?offset=0&limit=100"
        ));
        while let Some(url) = next_url.take() {
            if tracks.len() >= MAX_PLAYLIST_TRACKS || offset >= MAX_PLAYLIST_TRACKS {
                break;
            }
            let mut page_opt: Option<Value> = None;
            for attempt in 0..4u32 {
                let res = self
                    .http
                    .get(&url)
                    .timeout(Duration::from_secs(15))
                    .header("Authorization", format!("Bearer {}", session.access_token))
                    .header("User-Agent", SPOTIFY_USER_AGENT)
                    .send()
                    .await;
                match res {
                    Ok(r) if r.status().is_success() => {
                        if let Ok(v) = r.json::<Value>().await {
                            page_opt = Some(v);
                            break;
                        }
                    }
                    Ok(r) if r.status().as_u16() == 429 || r.status().is_server_error() => {
                        let wait_secs = r
                            .headers()
                            .get("retry-after")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.parse::<u64>().ok())
                            .unwrap_or(1u64 << attempt.min(3))
                            .clamp(1, 10);
                        tokio::time::sleep(Duration::from_secs(wait_secs)).await;
                        continue;
                    }
                    Ok(_) => break,
                    Err(_) if attempt < 3 => {
                        tokio::time::sleep(Duration::from_millis(400 * (attempt as u64 + 1))).await;
                        continue;
                    }
                    Err(_) => break,
                }
            }
            let Some(page) = page_opt else {
                break;
            };
            let Some(items) = page.get("items").and_then(Value::as_array) else {
                break;
            };
            let raw_len = items.len();
            if raw_len == 0 {
                complete = offset >= expected_total;
                break;
            }
            for entry in items {
                let Some(track) = entry.get("track") else {
                    continue;
                };
                if let Some(sp) = parse_web_api_track(track) {
                    tracks.push(sp);
                }
            }
            offset += raw_len;
            next_url = page
                .get("next")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| {
                    if expected_total > 0 && offset < expected_total {
                        Some(format!(
                            "https://api.spotify.com/v1/playlists/{playlist_id}/tracks?offset={offset}&limit=100"
                        ))
                    } else {
                        None
                    }
                });
            if next_url.is_none() && (expected_total == 0 || offset >= expected_total) { complete = true; }
        }

        if !complete || (expected_total > 0 && offset < expected_total) {
            return None;
        }
        Some(SpotifyPlaylist {
            id: playlist_id.to_string(),
            title,
            cover_url,
            tracks,
            source_count: Some(offset),
            owner_name,
            folder_name: None,
            revision_id,
            is_owned: false,
        })
    }

    pub async fn fetch_spotify_pathfinder_playlist(
        &self,
        sp_dc: &str,
        playlist_id: &str,
    ) -> YtmResult<SpotifyPlaylist> {
        if playlist_id == "liked" {
            let (tracks, source_count) = self.fetch_spotify_liked_tracks(sp_dc).await?;
            return Ok(SpotifyPlaylist {
                id: "liked".to_string(),
                title: "Spotify Liked Songs".to_string(),
                cover_url: Some(LIKED_COVER.to_string()),
                tracks,
                source_count: Some(source_count),
                owner_name: None,
                folder_name: None,
                revision_id: None,
                is_owned: true,
            });
        }

        let mut all_tracks = Vec::new();
        let mut offset = 0usize;
        let mut title = "Spotify Playlist".to_string();
        let mut cover_url = None;
        let mut owner_name = None;
        let mut revision_id = None;
        let mut expected_total = 0usize;
        let mut complete = false;
        let mut first_revision = None;
        let mut page_error = None;

        while offset < MAX_PLAYLIST_TRACKS {
            let vars = json!({
                "uri": format!("spotify:playlist:{playlist_id}"),
                "offset": offset,
                "limit": 100,
                "enableWatchFeedEntrypoint": false
            });
            let mut root_opt = None;
            for attempt in 0..4u32 {
                match self
                    .spotify_pathfinder(sp_dc, "fetchPlaylist", vars.clone())
                    .await
                {
                    Ok(v) if v.pointer("/data/playlistV2/content/items").is_some() => {
                        root_opt = Some(v);
                        break;
                    }
                    Ok(_) if attempt < 3 => {
                        tokio::time::sleep(Duration::from_millis(450 * (attempt as u64 + 1))).await;
                    }
                    Ok(v) => {
                        page_error = Some(YtmError::Parse(v.pointer("/errors/0/message").and_then(Value::as_str).unwrap_or("Spotify response had no playlist items").to_string()));
                        break;
                    }
                    Err(_) if attempt < 3 => {
                        tokio::time::sleep(Duration::from_millis(450 * (attempt as u64 + 1))).await;
                    }
                    Err(error) => { page_error = Some(error); break; },
                }
            }
            let Some(root) = root_opt else {
                break;
            };
            let Some(pl) = root.pointer("/data/playlistV2") else {
                break;
            };
            let page_revision = pl.get("revisionId").and_then(Value::as_str).map(ToString::to_string);
            if offset > 0 && page_revision.is_some() && first_revision.is_some() && page_revision != first_revision {
                return Err(YtmError::Parse("Spotify playlist changed while syncing. Try Sync again.".into()));
            }
            if offset == 0 {
                first_revision = page_revision;
                if let Some(n) = pl.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    title = n.to_string();
                }
                cover_url = largest_spotify_image(pl.pointer("/images/items/0/sources"));
                owner_name = pl
                    .pointer("/ownerV2/data/name")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                revision_id = pl
                    .get("revisionId")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
            }
            let content = pl.get("content");
            let total_count = content
                .and_then(|c| c.get("totalCount"))
                .or_else(|| content.and_then(|c| c.pointer("/pagingInfo/totalCount")))
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            if total_count > expected_total {
                expected_total = total_count;
            }
            let items = content
                .and_then(|c| c.get("items"))
                .and_then(Value::as_array);
            let Some(arr) = items else {
                break;
            };
            let raw_len = arr.len();
            if raw_len == 0 {
                complete = offset >= expected_total;
                break;
            }
            for entry in arr {
                let data_opt = entry
                    .pointer("/itemV2/data")
                    .or_else(|| entry.pointer("/item/data"));
                let Some(data) = data_opt else {
                    continue;
                };
                if let Some(track) = parse_pathfinder_track(data, data.get("uri").or_else(|| data.get("_uri")).or_else(|| entry.pointer("/itemV2/_uri"))) {
                    all_tracks.push(track);
                }
            }
            offset += raw_len;
            // Continue paging past 100 tracks whenever a full page was returned or offset < expected_total
            if expected_total > 0 {
                if offset == expected_total {
                    // Probe the next page when Spotify reports exactly one page or a capped count.
                    if offset < 99 || offset > 100 { complete = true; break; }
                }
            }
        }

        // A successful fetch must account for every source row, including unavailable/local items.
        // Never persist a partial page as a completed mirror or mark its revision current.
        let path_complete = complete && (expected_total == 0 || offset >= expected_total);
        if !path_complete || all_tracks.len() < expected_total || cover_url.is_none() {
            if let Some(mut web) = self.fetch_spotify_web_api_playlist(sp_dc, playlist_id).await {
                if cover_url.is_none() { cover_url = web.cover_url.take(); }
                if owner_name.is_none() { owner_name = web.owner_name.take(); }
                if !path_complete || web.tracks.len() > all_tracks.len() {
                    if web.tracks.len() >= all_tracks.len() && web.source_count.unwrap_or(0) >= offset.max(expected_total) {
                        return Ok(SpotifyPlaylist { id: playlist_id.to_string(), title: if title == "Spotify Playlist" { web.title } else { title }, cover_url, tracks: web.tracks, source_count: web.source_count, owner_name, folder_name: None, revision_id: revision_id.or(web.revision_id), is_owned: false });
                    }
                }
            }
        }
        if !path_complete {
            if offset == 0 { if let Some(error) = page_error { return Err(error); } }
            return Err(YtmError::Parse(format!("Spotify playlist download incomplete ({offset} of {} source items). Your existing playlist was kept. Sync again after reconnecting Spotify.", expected_total.max(offset + 1))));
        }

        if revision_id.is_none() {
            let first = all_tracks.first().map(|t| t.uri.as_str()).unwrap_or("");
            revision_id = Some(format!("{}:{first}", all_tracks.len()));
        }

        Ok(SpotifyPlaylist {
            id: playlist_id.to_string(),
            title,
            cover_url,
            tracks: all_tracks,
            source_count: Some(offset),
            owner_name,
            folder_name: None,
            revision_id,
            is_owned: false,
        })
    }
}
