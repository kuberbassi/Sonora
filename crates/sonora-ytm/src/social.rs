use crate::crypto::{md5_hex, spotify_totp};
use crate::{
    SpotifyPlaylist, SpotifyTrackItem, YtmClient, YtmError, YtmResult, parse_spotify_embed_html,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sonora_model::{RadioStation, SpotifyMix, Track};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;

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

    pub async fn lastfm_start_auth(&self, api_key: &str, secret: &str) -> YtmResult<LastFmTokenInit> {
        let mut params = BTreeMap::new();
        params.insert("method", "auth.getToken".to_string());
        params.insert("api_key", api_key.trim().to_string());
        let data = self.lastfm_call(params, secret, false).await?;
        let token = data
            .get("token")
            .and_then(Value::as_str)
            .ok_or_else(|| YtmError::Parse("Last.fm did not return an auth token".into()))?
            .to_string();
        let auth_url = format!("https://www.last.fm/api/auth/?api_key={}&token={token}", api_key.trim());
        Ok(LastFmTokenInit { token, auth_url })
    }

    pub async fn lastfm_finish_auth(
        &self,
        api_key: &str,
        secret: &str,
        token: &str,
    ) -> YtmResult<LastFmSession> {
        let mut params = BTreeMap::new();
        params.insert("method", "auth.getSession".to_string());
        params.insert("api_key", api_key.trim().to_string());
        params.insert("token", token.trim().to_string());
        let data = self.lastfm_call(params, secret, false).await?;
        let key = data
            .pointer("/session/key")
            .and_then(Value::as_str)
            .ok_or_else(|| YtmError::Parse("Waiting for Last.fm authorization".into()))?
            .to_string();
        let username = data
            .pointer("/session/name")
            .and_then(Value::as_str)
            .unwrap_or("Last.fm user")
            .to_string();
        Ok(LastFmSession {
            session_key: key,
            username,
        })
    }

    pub async fn lastfm_now_playing(
        &self,
        api_key: &str,
        secret: &str,
        session_key: &str,
        track: &Track,
        duration_s: Option<u64>,
    ) -> YtmResult<()> {
        let mut params = BTreeMap::new();
        params.insert("method", "track.updateNowPlaying".to_string());
        params.insert("api_key", api_key.trim().to_string());
        params.insert("sk", session_key.to_string());
        params.insert("artist", primary_artist(&track.artist));
        params.insert("track", track.title.clone());
        if let Some(al) = track.album_name.as_deref().filter(|s| !s.is_empty()) {
            params.insert("album", al.to_string());
        }
        if let Some(d) = duration_s.filter(|&d| d > 0) {
            params.insert("duration", d.to_string());
        }
        let _ = self.lastfm_call(params, secret, true).await?;
        Ok(())
    }

    pub async fn lastfm_scrobble(
        &self,
        api_key: &str,
        secret: &str,
        session_key: &str,
        track: &Track,
        timestamp_s: u64,
        duration_s: Option<u64>,
    ) -> YtmResult<()> {
        let mut params = BTreeMap::new();
        params.insert("method", "track.scrobble".to_string());
        params.insert("api_key", api_key.trim().to_string());
        params.insert("sk", session_key.to_string());
        params.insert("artist", primary_artist(&track.artist));
        params.insert("track", track.title.clone());
        params.insert("timestamp", timestamp_s.to_string());
        if let Some(al) = track.album_name.as_deref().filter(|s| !s.is_empty()) {
            params.insert("album", al.to_string());
        }
        if let Some(d) = duration_s.filter(|&d| d > 0) {
            params.insert("duration", d.to_string());
        }
        let _ = self.lastfm_call(params, secret, true).await?;
        Ok(())
    }

    async fn lastfm_call(
        &self,
        mut params: BTreeMap<&'static str, String>,
        secret: &str,
        post: bool,
    ) -> YtmResult<Value> {
        let mut sig_base = String::new();
        for (k, v) in &params {
            sig_base.push_str(k);
            sig_base.push_str(v);
        }
        sig_base.push_str(secret.trim());
        let api_sig = md5_hex(sig_base.as_bytes());
        params.insert("api_sig", api_sig);
        params.insert("format", "json".to_string());

        let resp = if post {
            self.http
                .post("https://ws.audioscrobbler.com/2.0/")
                .form(&params)
                .send()
                .await?
        } else {
            let url = url::Url::parse_with_params("https://ws.audioscrobbler.com/2.0/", &params)
                .map_err(|e| YtmError::Parse(e.to_string()))?;
            self.http.get(url).send().await?
        };
        let v: Value = resp.json().await?;
        if let Some(msg) = v.get("message").and_then(Value::as_str) {
            if v.get("error").and_then(Value::as_i64) == Some(14)
                || msg.to_ascii_lowercase().contains("not been authorized")
            {
                return Err(YtmError::Parse(
                    "Waiting for Last.fm approval in your browser. Click Allow access on Last.fm first.".into(),
                ));
            }
            return Err(YtmError::Parse(msg.to_string()));
        }
        Ok(v)
    }

    pub async fn listenbrainz_validate(&self, token: &str) -> YtmResult<String> {
        let resp = self
            .http
            .get("https://api.listenbrainz.org/1/validate-token")
            .header("Authorization", format!("Token {}", token.trim()))
            .send()
            .await?
            .error_for_status()?;
        let body: Value = resp.json().await?;
        if body.get("valid").and_then(Value::as_bool) != Some(true) {
            return Err(YtmError::Parse("Invalid ListenBrainz token".into()));
        }
        Ok(body
            .get("user_name")
            .and_then(Value::as_str)
            .unwrap_or("ListenBrainz user")
            .to_string())
    }

    pub async fn listenbrainz_submit(
        &self,
        token: &str,
        track: &Track,
        timestamp_s: Option<u64>,
        duration_ms: Option<u64>,
    ) -> YtmResult<()> {
        let mut meta = json!({
            "artist_name": primary_artist(&track.artist),
            "track_name": track.title,
        });
        if let Some(al) = track.album_name.as_deref().filter(|s| !s.is_empty()) {
            meta["release_name"] = Value::String(al.to_string());
        }
        if let Some(ms) = duration_ms.filter(|&d| d > 0) {
            meta["additional_info"] = json!({
                "duration_ms": ms,
                "media_player": "Sonora",
                "origin_url": format!("https://music.youtube.com/watch?v={}", track.id)
            });
        }
        let body = if let Some(ts) = timestamp_s {
            json!({
                "listen_type": "single",
                "payload": [{ "listened_at": ts, "track_metadata": meta }]
            })
        } else {
            json!({
                "listen_type": "playing_now",
                "payload": [{ "track_metadata": meta }]
            })
        };
        self.http
            .post("https://api.listenbrainz.org/1/submit-listens")
            .header("Authorization", format!("Token {}", token.trim()))
            .json(&body)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    // ---- Spotify WebPlayer TOTP + Pathfinder GraphQL (Cached & Resilient Mobile Port) ----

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

    /// Smart Spotify collection reader: resolves `spotify.link` short links, handles both playlists & albums,
    /// prefers authenticated Pathfinder when `sp_dc` is connected (avoiding `/embed/` 504 on personalized mixes),
    /// and retries transient gateway timeouts cleanly on embed fallback.
    pub async fn fetch_spotify_playlist_smart(
        &self,
        url_or_id: &str,
        sp_dc: Option<&str>,
    ) -> YtmResult<SpotifyPlaylist> {
        let trimmed = url_or_id.trim();
        if trimmed.eq_ignore_ascii_case("liked") {
            let dc = sp_dc.filter(|s| !s.trim().is_empty()).ok_or_else(|| {
                YtmError::Parse("Connect your Spotify account to sync Liked Songs.".into())
            })?;
            return self.fetch_spotify_pathfinder_playlist(dc, "liked").await;
        }

        let resolved_ref = if let Some(parsed) = parse_spotify_link(trimmed) {
            parsed
        } else if trimmed.contains("spotify.link") || trimmed.contains("spotify.app.link") {
            self.resolve_spotify_short_link(trimmed)
                .await
                .ok_or_else(|| YtmError::InvalidSpotifyUrl(url_or_id.to_string()))?
        } else {
            return Err(YtmError::InvalidSpotifyUrl(url_or_id.to_string()));
        };

        if resolved_ref.kind == SpotifyLinkKind::Playlist {
            let mut signed_error = None;
            if let Some(dc) = sp_dc.filter(|s| !s.trim().is_empty()) {
                match self.fetch_spotify_pathfinder_playlist(dc, &resolved_ref.id).await {
                    Ok(playlist) => return Ok(playlist),
                    Err(error) => signed_error = Some(error),
                }
            }
            if let Some(playlist) = self.fetch_spotify_anonymous_playlist(&resolved_ref.id).await { return Ok(playlist); }
            if let Some(error) = signed_error { return Err(error); }
            return Err(YtmError::Parse("Connect Spotify to sync the complete playlist. The public preview may stop at 100 songs.".into()));
        }

        let kind_str = match resolved_ref.kind {
            SpotifyLinkKind::Playlist => "playlist",
            SpotifyLinkKind::Album => "album",
            SpotifyLinkKind::Track => "track",
        };
        let mut pl = self
            .fetch_spotify_embed_with_retry(kind_str, &resolved_ref.id)
            .await?;
        if pl.id.is_empty() {
            pl.id = resolved_ref.id;
        }
        Ok(pl)
    }

    async fn fetch_spotify_anonymous_playlist(&self, playlist_id: &str) -> Option<SpotifyPlaylist> {
        let bundle = self.read_web_player_bundle(false).await;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let code = spotify_totp(&bundle.totp_codes, now_ms);
        let token_url = url::Url::parse_with_params(
            &format!("{SPOTIFY_WEB}/api/token"),
            &[
                ("reason", "init"),
                ("productType", "web-player"),
                ("totp", code.as_str()),
                ("totpServer", code.as_str()),
                ("totpVer", &bundle.totp_ver.to_string()),
            ],
        )
        .ok()?;
        let resp = self
            .http
            .get(token_url)
            .timeout(Duration::from_secs(8))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .header("Accept", "application/json")
            .header("Referer", format!("{SPOTIFY_WEB}/"))
            .send()
            .await
            .ok()?;
        let body: Value = resp.json().await.ok()?;
        let access_token = body.get("accessToken").and_then(Value::as_str)?;
        let client_token = match body.get("clientId").and_then(Value::as_str) {
            Some(cid) => self.fetch_spotify_client_token(&bundle.client_version, cid).await,
            None => None,
        };
        let sha = bundle.hashes.get("fetchPlaylist")?.clone();

        let mut all_tracks = Vec::new();
        let mut offset = 0usize;
        let mut title = "Spotify Playlist".to_string();
        let mut cover_url = None;
        let mut owner_name = None;
        let mut revision_id = None;
        let mut expected_total = 0usize;
        let mut complete = false;

        while offset < MAX_PLAYLIST_TRACKS {
            let payload = json!({
                "variables": {
                    "uri": format!("spotify:playlist:{playlist_id}"),
                    "offset": offset,
                    "limit": 100,
                    "enableWatchFeedEntrypoint": false
                },
                "operationName": "fetchPlaylist",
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
                .header("Authorization", format!("Bearer {access_token}"))
                .header("Accept", "application/json")
                .header("Content-Type", "application/json;charset=UTF-8")
                .header("App-Platform", "WebPlayer")
                .header("Origin", SPOTIFY_WEB)
                .header("Referer", format!("{SPOTIFY_WEB}/"))
                .header("User-Agent", SPOTIFY_USER_AGENT)
                .body(payload.to_string());
            if let Some(ref ct) = client_token {
                req = req.header("Client-Token", ct);
            }
            let Ok(r) = req.send().await else { break };
            if !r.status().is_success() {
                break;
            }
            let Ok(root) = r.json::<Value>().await else { break };
            let Some(pl) = root.pointer("/data/playlistV2") else { break };
            if offset == 0 {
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
            let total = content
                .and_then(|c| c.get("totalCount"))
                .or_else(|| content.and_then(|c| c.pointer("/pagingInfo/totalCount")))
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            if total > expected_total {
                expected_total = total;
            }
            let Some(arr) = content.and_then(|c| c.get("items")).and_then(Value::as_array) else {
                break;
            };
            let raw_len = arr.len();
            if raw_len == 0 {
                complete = offset >= expected_total;
                break;
            }
            for entry in arr {
                let Some(data) = entry
                    .pointer("/itemV2/data")
                    .or_else(|| entry.pointer("/item/data"))
                else {
                    continue;
                };
                if let Some(track) = parse_pathfinder_track(data, data.get("uri")) {
                    all_tracks.push(track);
                }
            }
            offset += raw_len;
            if expected_total > 0 {
                if offset == expected_total && offset != 100 && offset != 99 {
                    complete = true;
                    break;
                }
            }
        }

        (complete && offset >= expected_total).then_some(SpotifyPlaylist {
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

    async fn resolve_spotify_short_link(&self, short_url: &str) -> Option<SpotifyLinkRef> {
        let resp = self
            .http
            .get(short_url)
            .timeout(Duration::from_secs(8))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .send()
            .await
            .ok()?;
        let final_url = resp.url().to_string();
        if let Some(parsed) = parse_spotify_link(&final_url) {
            return Some(parsed);
        }
        let body = resp.text().await.unwrap_or_default();
        parse_spotify_link(&body)
    }

    async fn fetch_spotify_embed_with_retry(
        &self,
        kind: &str,
        id: &str,
    ) -> YtmResult<SpotifyPlaylist> {
        let embed_url = format!("{SPOTIFY_WEB}/embed/{kind}/{id}");
        for attempt in 0..3u32 {
            let resp = self
                .http
                .get(&embed_url)
                .timeout(Duration::from_secs(12))
                .header("Accept", "text/html,application/xhtml+xml")
                .header("User-Agent", SPOTIFY_USER_AGENT)
                .send()
                .await;
            match resp {
                Ok(r) => {
                    let status = r.status().as_u16();
                    if status == 404 {
                        return Err(YtmError::Parse(
                            "Spotify doesn't have this playlist or it is private. Connect Spotify to sync private playlists and mixes.".into(),
                        ));
                    }
                    if (status == 429 || (500..=504).contains(&status)) && attempt < 2 {
                        tokio::time::sleep(Duration::from_millis(600 * (attempt as u64 + 1))).await;
                        continue;
                    }
                    if !(200..300).contains(&status) {
                        return Err(YtmError::Parse(format!(
                            "Spotify embed timed out or returned HTTP {status}. Connect your Spotify account to sync reliably."
                        )));
                    }
                    let html = r.text().await?;
                    return parse_spotify_embed_html(&html);
                }
                Err(_) if attempt < 2 => {
                    tokio::time::sleep(Duration::from_millis(600 * (attempt as u64 + 1))).await;
                    continue;
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(YtmError::Parse("Spotify could not be reached.".into()))
    }

    pub async fn fetch_spotify_user_playlists(&self, sp_dc: &str) -> YtmResult<Vec<SpotifyPlaylist>> {
        let index = self.fetch_spotify_library_index(sp_dc).await?;
        let mut playlists = Vec::new();
        for entry in index {
            let mut pl = match self
                .fetch_spotify_pathfinder_playlist(sp_dc, &entry.id)
                .await
            {
                Ok(p) if !p.tracks.is_empty() => p,
                _ => SpotifyPlaylist {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    cover_url: entry.cover_url.clone(),
                    tracks: Vec::new(),
                    source_count: None,
                    owner_name: entry.owner_name.clone(),
                    folder_name: entry.folder_name.clone(),
                    revision_id: None,
                    is_owned: entry.is_owned,
                },
            };
            pl.title = entry.title;
            if pl.cover_url.is_none() {
                pl.cover_url = entry.cover_url;
            }
            pl.folder_name = entry.folder_name;
            pl.owner_name = pl.owner_name.or(entry.owner_name);
            pl.is_owned = entry.is_owned;
            playlists.push(pl);
        }
        Ok(playlists)
    }

    /// Fetches personal Spotify mixes ("Made For You": Daily Mixes, Discover Weekly, Release Radar, On Repeat).
    pub async fn fetch_spotify_personal_mixes(&self, sp_dc: &str) -> YtmResult<Vec<SpotifyMix>> {
        let vars = json!({
            "homeEndUserIntegration": "INTEGRATION_WEB_PLAYER",
            "timeZone": "Asia/Kolkata",
            "sp_t": "",
            "facet": "",
            "sectionItemsLimit": 20,
            "includeHomeChapterVideoCards": false,
            "includeEpisodeContentRatingsV2": false
        });
        let root = self.spotify_pathfinder(sp_dc, "home", vars).await?;
        let mut mixes = Vec::new();
        let personal_formats = [
            "daily-mix",
            "discover-weekly",
            "release-radar",
            "on-repeat",
            "repeat-rewind",
            "daylist",
            "artist-mix-reader",
            "topic-mix",
        ];

        if let Some(sections) = root
            .pointer("/data/home/sectionContainer/sections/items")
            .and_then(Value::as_array)
        {
            for sec in sections {
                let Some(items) = sec.pointer("/sectionItems/items").and_then(Value::as_array)
                else {
                    continue;
                };
                for item in items {
                    let Some(data) = item.pointer("/content/data") else {
                        continue;
                    };
                    if data.get("__typename").and_then(Value::as_str) != Some("Playlist") {
                        continue;
                    }
                    let fmt = data.get("format").and_then(Value::as_str).unwrap_or("");
                    if !personal_formats.contains(&fmt) {
                        continue;
                    }
                    let uri = data
                        .get("uri")
                        .or_else(|| item.get("uri"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !uri.starts_with("spotify:playlist:") {
                        continue;
                    }
                    let id = uri.rsplit(':').next().unwrap_or("").to_string();
                    let title = data
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Spotify Mix")
                        .to_string();
                    let raw_desc = data
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let description = strip_html_tags(raw_desc);
                    let cover_url = largest_spotify_image(data.pointer("/images/items/0/sources"));
                    if !mixes.iter().any(|m: &SpotifyMix| m.id == id) {
                        mixes.push(SpotifyMix {
                            id,
                            title,
                            description,
                            cover_url,
                        });
                    }
                }
            }
        }
        Ok(mixes)
    }

    async fn fetch_spotify_liked_tracks(&self, sp_dc: &str) -> YtmResult<(Vec<SpotifyTrackItem>, usize)> {
        let mut out = Vec::new();
        let mut offset = 0usize;
        let mut expected_total = 0usize;
        let mut complete = false;
        let mut request_error = None;
        while offset < MAX_PLAYLIST_TRACKS {
            let mut root_opt = None;
            for attempt in 0..3u32 {
                match self
                    .spotify_pathfinder(
                        sp_dc,
                        "fetchLibraryTracks",
                        json!({ "offset": offset, "limit": 100 }),
                    )
                    .await
                {
                    Ok(v) => {
                        root_opt = Some(v);
                        break;
                    }
                    Err(_) if attempt < 2 => {
                        tokio::time::sleep(Duration::from_millis(350 * (attempt as u64 + 1))).await;
                    }
                    Err(error) => { request_error = Some(error); break; },
                }
            }
            let Some(root) = root_opt else {
                break;
            };
            let total_count = root
                .pointer("/data/me/library/tracks/totalCount")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            if total_count > expected_total {
                expected_total = total_count;
            }
            let Some(items) = root
                .pointer("/data/me/library/tracks/items")
                .and_then(Value::as_array)
            else {
                break;
            };
            let raw_len = items.len();
            for entry in items {
                let Some(wrapper) = entry.get("track") else {
                    continue;
                };
                let Some(data) = wrapper.get("data") else {
                    continue;
                };
                if let Some(track) = parse_pathfinder_track(data, wrapper.get("_uri")) {
                    out.push(track);
                }
            }
            offset += raw_len;
            if raw_len == 0 || (expected_total > 0 && offset == expected_total && offset != 99 && offset != 100) {
                complete = offset >= expected_total;
                break;
            }
        }

        if (!complete || offset > out.len()) && offset < MAX_PLAYLIST_TRACKS
        {
            if let Ok(session) = self.open_spotify_session(sp_dc).await {
                let mut web_tracks = Vec::new();
                let mut web_count = 0usize;
                let mut web_total = 0usize;
                let mut web_complete = false;
                let mut next_url =
                    Some("https://api.spotify.com/v1/me/tracks?offset=0&limit=50".to_string());
                while let Some(url) = next_url.take() {
                    if web_count >= MAX_PLAYLIST_TRACKS {
                        break;
                    }
                    let Ok(resp) = self
                        .http
                        .get(&url)
                        .timeout(Duration::from_secs(12))
                        .header("Authorization", format!("Bearer {}", session.access_token))
                        .header("User-Agent", SPOTIFY_USER_AGENT)
                        .send()
                        .await
                    else {
                        break;
                    };
                    if !resp.status().is_success() {
                        break;
                    }
                    let Ok(page) = resp.json::<Value>().await else {
                        break;
                    };
                    let Some(items) = page.get("items").and_then(Value::as_array) else {
                        break;
                    };
                    web_count += items.len();
                    web_total = web_total.max(page.get("total").and_then(Value::as_u64).unwrap_or(0) as usize);
                    for entry in items {
                        if let Some(track) = entry.get("track").and_then(parse_web_api_track) {
                            web_tracks.push(track);
                        }
                    }
                    next_url = page
                        .get("next")
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                    web_complete = next_url.is_none() && web_count >= web_total;
                }
                if web_complete && web_count >= offset.max(expected_total) && web_tracks.len() >= out.len() {
                    out = web_tracks;
                    offset = web_count;
                    complete = true;
                }
            }
        }
        if !complete {
            return Err(request_error.unwrap_or_else(|| YtmError::Parse(format!("Spotify Liked Songs read incomplete ({offset} of {} items). Existing songs were kept.", expected_total.max(offset + 1)))));
        }
        Ok((out, offset))
    }

    /// Concurrently matches Spotify tracks onto YouTube Music using SaveWave's multi-stage
    /// transliteration, token/Levenshtein scoring, Odesli verification, and video fallback.
    pub async fn match_spotify_tracks_concurrent(
        self: &Arc<Self>,
        items: &[SpotifyTrackItem],
        cached: &HashMap<String, Track>,
        exact_length: bool,
    ) -> (Vec<Track>, Vec<(String, Track)>, Vec<usize>) {
        let sem = Arc::new(Semaphore::new(6));
        let mut set = tokio::task::JoinSet::new();

        for (idx, item) in items.iter().enumerate() {
            if !item.uri.is_empty() {
                if let Some(hit) = cached.get(&item.uri) {
                    if crate::spotify_matcher::pick_best_ytm_spotify_match(
                        item,
                        std::slice::from_ref(hit),
                        exact_length,
                    )
                    .is_some()
                    {
                        let mut cloned = hit.clone();
                        if cloned.artist.is_empty() && !item.artist.is_empty() {
                            cloned.artist = item.artist.clone();
                        }
                        let uri = item.uri.clone();
                        set.spawn(async move { (idx, uri, Some(cloned), false) });
                        continue;
                    }
                }
            }
            let ytm = Arc::clone(self);
            let permit_sem = Arc::clone(&sem);
            let sp = item.clone();
            set.spawn(async move {
                let Ok(_permit) = permit_sem.acquire().await else {
                    return (idx, sp.uri, None, false);
                };
                let picked =
                    crate::spotify_matcher::resolve_spotify_track_on_ytm(&ytm, &sp, exact_length)
                        .await;
                let uri = sp.uri.clone();
                (idx, uri, picked, true)
            });
        }

        let mut ordered: Vec<(usize, String, Option<Track>, bool)> = Vec::with_capacity(items.len());
        while let Some(res) = set.join_next().await {
            if let Ok(entry) = res {
                ordered.push(entry);
            }
        }
        ordered.sort_by_key(|e| e.0);

        let mut matched = Vec::new();
        let mut newly_cached = Vec::new();
        let mut successful = HashSet::new();

        for (index, uri, maybe_track, was_fresh) in ordered {
            match maybe_track {
                Some(t) => {
                    if was_fresh && uri.starts_with("spotify:track:") {
                        newly_cached.push((uri, t.clone()));
                    }
                    matched.push(t);
                    successful.insert(index);
                }
                None => {}
            }
        }

        // A failed worker still represents an unmatched source row.
        let unmatched = (0..items.len()).filter(|index| !successful.contains(index)).collect();
        (matched, newly_cached, unmatched)
    }

    pub async fn spotify_find_track(
        &self,
        sp_dc: &str,
        title: &str,
        artist: &str,
        duration_ms: u64,
    ) -> Option<SpotifyTrackItem> {
        let primary = primary_artist(artist);
        let term = format!("{} {}", strip_all_parens(title), primary).trim().to_string();
        if term.is_empty() {
            return None;
        }
        let root = self
            .spotify_pathfinder(
                sp_dc,
                "searchTracks",
                json!({
                    "searchTerm": term,
                    "offset": 0,
                    "limit": 10,
                    "numberOfTopResults": 5,
                    "includeAudiobooks": false,
                    "includePreReleases": false,
                    "includeAuthors": false
                }),
            )
            .await
            .ok()?;
        let items = root
            .pointer("/data/searchV2/tracksV2/items")
            .and_then(Value::as_array)?;
        let want_t = clean_title_key(title);
        let want_a = normalize_alnum(&primary);
        let mut candidates = Vec::new();
        for entry in items {
            let Some(data) = entry.pointer("/item/data") else {
                continue;
            };
            let Some(hit) = parse_pathfinder_track(data, data.get("uri")) else {
                continue;
            };
            let ct = clean_title_key(&hit.title);
            let ca = normalize_alnum(&hit.artist);
            let artist_ok =
                want_a.is_empty() || ca.contains(&want_a) || want_a.contains(&ca);
            let dur_ok = duration_ms == 0
                || hit.duration_ms == 0
                || hit.duration_ms.abs_diff(duration_ms) <= 3_500;
            if ct == want_t && artist_ok && dur_ok {
                candidates.push(hit);
            }
        }
        candidates.into_iter().next()
    }

    /// Syncs a like/unlike on YouTube Music over to the user's Spotify Liked Songs (`SpotifyLikes.kt` port).
    pub async fn sync_spotify_like(
        &self,
        sp_dc: &str,
        track: &Track,
        liked: bool,
    ) -> YtmResult<()> {
        let dur_ms = track
            .duration_ms
            .or_else(|| track.duration_text.as_deref().and_then(sonora_model::parse_duration_ms))
            .unwrap_or(0);
        let Some(hit) = self
            .spotify_find_track(sp_dc, &track.title, &track.artist, dur_ms)
            .await
        else {
            return Ok(());
        };
        let op = if liked {
            "addToLibrary"
        } else {
            "removeFromLibrary"
        };
        let vars = if liked {
            json!({ "libraryItemUris": [hit.uri], "interactionId": Value::Null })
        } else {
            json!({ "libraryItemUris": [hit.uri] })
        };
        let _ = self.spotify_pathfinder(sp_dc, op, vars).await?;
        Ok(())
    }

    /// Generates Spotify song radio picks (`spclient.wg.spotify.com/inspiredby-mix/v2/seed_to_playlist/{uri}`
    /// when connected, or ListenBrainz + `open.spotify.com/track/{id}` `internalLinkRecommender` when offline/unlinked).
    pub async fn spotify_song_radio(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_ms: u64,
        sp_dc: Option<&str>,
    ) -> Vec<SpotifyTrackItem> {
        let key = format!(
            "{}|{}|{}|{}",
            clean_title_key(title),
            normalize_alnum(&primary_artist(artist)),
            album.map(normalize_alnum).unwrap_or_default(),
            duration_ms / 1000
        );
        if let Ok(guard) = self.spotify_radio_cache.lock() {
            if let Some((at, list)) = guard.get(&key) {
                if at.elapsed() < Duration::from_secs(MIX_TTL_SECS) {
                    return list.clone();
                }
            }
        }

        let mut picks: Vec<SpotifyTrackItem> = Vec::new();

        if let Some(dc) = sp_dc.filter(|s| !s.trim().is_empty()) {
            if let Some(seed) = self
                .spotify_find_track(dc, title, artist, duration_ms)
                .await
            {
                if let Ok(sess) = self.open_spotify_session(dc).await {
                    let radio_url = format!(
                        "{SPOTIFY_SPCLIENT}/inspiredby-mix/v2/seed_to_playlist/{}?response-format=json",
                        seed.uri
                    );
                    let mut req = self
                        .http
                        .get(&radio_url)
                        .timeout(Duration::from_secs(8))
                        .header("Authorization", format!("Bearer {}", sess.access_token))
                        .header("Accept", "application/json")
                        .header("App-Platform", "WebPlayer")
                        .header("Origin", SPOTIFY_WEB)
                        .header("Referer", format!("{SPOTIFY_WEB}/"))
                        .header("User-Agent", SPOTIFY_USER_AGENT);
                    if let Some(ref ct) = sess.client_token {
                        req = req.header("Client-Token", ct);
                    }
                    if let Ok(resp) = req.send().await {
                        if resp.status().is_success() {
                            if let Ok(root) = resp.json::<Value>().await {
                                if let Some(pid) = root
                                    .get("mediaItems")
                                    .and_then(Value::as_array)
                                    .and_then(|arr| {
                                        arr.iter().find_map(|i| {
                                            i.get("uri")
                                                .and_then(Value::as_str)
                                                .and_then(|u| u.strip_prefix("spotify:playlist:"))
                                        })
                                    })
                                {
                                    if let Ok(pl) =
                                        self.fetch_spotify_pathfinder_playlist(dc, pid).await
                                    {
                                        picks = pl
                                            .tracks
                                            .into_iter()
                                            .filter(|t| t.uri != seed.uri)
                                            .collect();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if picks.is_empty() {
            if let Some(sp_id) = self.lookup_listenbrainz_spotify_id(title, &primary_artist(artist), album).await {
                picks = self.fetch_spotify_public_track_recs(&sp_id).await;
            }
        }

        if !picks.is_empty() {
            if let Ok(mut guard) = self.spotify_radio_cache.lock() {
                if guard.len() >= 128 {
                    guard.clear();
                }
                guard.insert(key, (Instant::now(), picks.clone()));
            }
        }
        picks
    }

    async fn lookup_listenbrainz_spotify_id(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
    ) -> Option<String> {
        let mut queries = Vec::new();
        if let Some(al) = album.filter(|s| !s.trim().is_empty()) {
            queries.push(json!({ "artist_name": artist, "release_name": al, "track_name": title }));
        }
        queries.push(json!({ "artist_name": artist, "release_name": "", "track_name": title }));
        let bare = strip_all_parens(title);
        if !bare.is_empty() && bare != title.trim() {
            queries.push(json!({ "artist_name": artist, "release_name": "", "track_name": bare }));
        }
        let resp = self
            .http
            .post("https://labs.api.listenbrainz.org/spotify-id-from-metadata/json")
            .timeout(Duration::from_secs(6))
            .json(&queries)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let arr: Value = resp.json().await.ok()?;
        for item in arr.as_array()? {
            if let Some(ids) = item.get("spotify_track_ids").and_then(Value::as_array) {
                for id in ids {
                    if let Some(s) = id.as_str() {
                        if s.len() == 22 && s.chars().all(|c| c.is_ascii_alphanumeric()) {
                            return Some(s.to_string());
                        }
                    }
                }
            }
        }
        None
    }

    async fn fetch_spotify_public_track_recs(&self, track_id: &str) -> Vec<SpotifyTrackItem> {
        let url = format!("{SPOTIFY_WEB}/track/{track_id}");
        let Ok(resp) = self
            .http
            .get(&url)
            .timeout(Duration::from_secs(7))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .send()
            .await
        else {
            return Vec::new();
        };
        if !resp.status().is_success() {
            return Vec::new();
        }
        let Ok(html) = resp.text().await else {
            return Vec::new();
        };
        parse_public_track_initial_state(&html)
    }

    pub async fn fetch_radio_stations(&self, query: Option<&str>) -> YtmResult<Vec<RadioStation>> {
        let hosts = [
            "https://de1.api.radio-browser.info",
            "https://fr1.api.radio-browser.info",
            "https://at1.api.radio-browser.info",
        ];
        let mut last_err = None;
        let mut directory_reached = false;
        let region = self.get_country_code();
        let query = query.map(str::trim).filter(|s| !s.is_empty());
        // Search by name first, then directory state or genre if no names match.
        let mut filters: Vec<Vec<(&str, &str)>> = match query {
            Some("worldwide") => vec![vec![]],
            Some(q) if q.eq_ignore_ascii_case("Delhi") => vec![vec![("countrycode", "IN"), ("state", q)], vec![("name", q)]],
            Some(q) => vec![vec![("name", q)], vec![("state", q)], vec![("tag", q)], vec![("country", q)]],
            None if region != "ZZ" => vec![vec![("countrycode", region.as_str())], vec![]],
            None => vec![vec![]],
        };
        for filter in &mut filters {
            filter.extend([("limit", "72"), ("order", "votes"), ("reverse", "true"), ("hidebroken", "true")]);
        }
        for filter in filters {
            for host in hosts {
                let url = url::Url::parse_with_params(&format!("{host}/json/stations/search"), &filter)
                    .map_err(|e| YtmError::Parse(e.to_string()))?;
                let Ok(resp) = self.http.get(url).send().await else {
                    continue;
                };
                if !resp.status().is_success() {
                    last_err = Some(YtmError::Parse(format!("Radio API HTTP {}", resp.status())));
                    continue;
                }
                let Ok(items) = resp.json::<Value>().await else {
                    continue;
                };
                directory_reached = true;
                let mut out = Vec::new();
                let mut seen_names = HashSet::new();
                if let Some(arr) = items.as_array() {
                    for s in arr {
                        if s.get("lastcheckok").and_then(Value::as_u64) == Some(0) {
                            continue;
                        }
                        let Some(stream_url) = s
                            .get("url_resolved")
                            .or_else(|| s.get("url"))
                            .and_then(Value::as_str)
                            .filter(|u| u.starts_with("http"))
                        else {
                            continue;
                        };
                        let name = s
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Radio")
                            .trim()
                            .to_string();
                        if name.is_empty() || !seen_names.insert(name.to_lowercase()) {
                            continue;
                        }
                        out.push(RadioStation {
                            id: s
                                .get("stationuuid")
                                .and_then(Value::as_str)
                                .unwrap_or(stream_url)
                                .to_string(),
                            name,
                            country: s
                                .get("country")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            tags: s
                                .get("tags")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            stream_url: stream_url.to_string(),
                            favicon: s
                                .get("favicon")
                                .and_then(Value::as_str)
                                .filter(|u| u.starts_with("http"))
                                .map(ToString::to_string),
                            bitrate: s.get("bitrate").and_then(Value::as_u64).unwrap_or(128) as u32,
                        });
                    }
                }
                if !out.is_empty() {
                    return Ok(out);
                }
                break;
            }
        }
        if directory_reached { Ok(Vec::new()) } else {
            Err(last_err.unwrap_or_else(|| YtmError::Parse("Radio directory unavailable".into())))
        }
    }
}

pub(crate) fn parse_spotify_link(input: &str) -> Option<SpotifyLinkRef> {
    let trimmed = input.trim();
    for (prefix, kind) in [
        ("spotify:playlist:", SpotifyLinkKind::Playlist),
        ("spotify:album:", SpotifyLinkKind::Album),
        ("spotify:track:", SpotifyLinkKind::Track),
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let id = rest.split([':', '?', '#']).next()?.trim();
            if !id.is_empty() {
                return Some(SpotifyLinkRef {
                    kind,
                    id: id.to_string(),
                });
            }
        }
    }
    if let Ok(parsed) = url::Url::parse(trimmed) {
        let host = parsed.host_str().unwrap_or("").to_lowercase();
        if host == "spotify.com" || host.ends_with(".spotify.com") {
            let segs: Vec<&str> = parsed.path_segments()?.collect();
            for i in 0..segs.len().saturating_sub(1) {
                let kind = match segs[i] {
                    "playlist" => Some(SpotifyLinkKind::Playlist),
                    "album" => Some(SpotifyLinkKind::Album),
                    "track" => Some(SpotifyLinkKind::Track),
                    _ => None,
                };
                if let Some(k) = kind {
                    let id = segs[i + 1].trim();
                    if !id.is_empty() {
                        return Some(SpotifyLinkRef {
                            kind: k,
                            id: id.to_string(),
                        });
                    }
                }
            }
        }
    }
    if trimmed.len() == 22 && trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(SpotifyLinkRef {
            kind: SpotifyLinkKind::Playlist,
            id: trimmed.to_string(),
        });
    }
    None
}

pub(crate) fn parse_library_v3_page(
    root: &Value,
    folder_label: Option<&str>,
    me_id: Option<&str>,
    me_name: Option<&str>,
) -> (Vec<SpotifyLibraryEntry>, Vec<(String, String)>, usize, usize) {
    let mut playlists = Vec::new();
    let mut folders = Vec::new();
    let Some(lib) = root.pointer("/data/me/libraryV3") else {
        return (playlists, folders, 0, 0);
    };
    let total_count = lib
        .get("totalCount")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let Some(items) = lib.get("items").and_then(Value::as_array) else {
        return (playlists, folders, 0, total_count);
    };
    let raw_len = items.len();

    for entry in items {
        let Some(wrapper) = entry.get("item") else {
            continue;
        };
        let typename = wrapper
            .get("__typename")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        let uri = wrapper
            .get("_uri")
            .or_else(|| entry.get("uri"))
            .and_then(Value::as_str)
            .unwrap_or("");

        if typename.contains("folder") || uri.contains(":folder:") {
            let fname = wrapper
                .pointer("/data/name")
                .or_else(|| wrapper.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("Folder")
                .trim()
                .to_string();
            if !uri.is_empty() && !fname.is_empty() {
                folders.push((uri.to_string(), fname));
            }
            continue;
        }

        if !typename.contains("playlist") {
            continue;
        }
        let Some(data) = wrapper.get("data") else {
            continue;
        };
        if data.get("__typename").and_then(Value::as_str) != Some("Playlist") {
            continue;
        }
        let id = uri.rsplit(':').next().unwrap_or("").trim().to_string();
        if id.is_empty() {
            continue;
        }
        let title = data
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Spotify Playlist")
            .trim()
            .to_string();
        let owner_name = data
            .pointer("/ownerV2/data/name")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let owner_uri = data
            .pointer("/ownerV2/data/uri")
            .or_else(|| data.pointer("/ownerV2/data/username"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let is_owned = me_id.is_some_and(|m| !m.is_empty() && owner_uri.contains(m))
            || me_name.is_some_and(|n| {
                !n.is_empty()
                    && owner_name
                        .as_deref()
                        .is_some_and(|o| o.eq_ignore_ascii_case(n))
            });
        let cover_url = largest_spotify_image(data.pointer("/images/items/0/sources"));

        playlists.push(SpotifyLibraryEntry {
            id,
            title,
            cover_url,
            owner_name,
            folder_name: folder_label.map(ToString::to_string),
            is_owned,
        });
    }

    (playlists, folders, raw_len, total_count)
}

pub(crate) fn parse_public_track_initial_state(html: &str) -> Vec<SpotifyTrackItem> {
    let marker = "id=\"initialState\"";
    let Some(idx) = html.find(marker) else {
        return Vec::new();
    };
    let Some(start) = html[idx..].find('>').map(|o| idx + o + 1) else {
        return Vec::new();
    };
    let Some(end) = html[start..].find("</script>").map(|o| start + o) else {
        return Vec::new();
    };
    let raw = html[start..end].trim();
    let json_text = if raw.starts_with('{') {
        raw.to_string()
    } else {
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw) else {
            return Vec::new();
        };
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let Ok(state) = serde_json::from_str::<Value>(&json_text) else {
        return Vec::new();
    };
    let Some(arr) = state
        .pointer("/internalLinkRecommender/tracks/data")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in arr {
        let Some(id) = entry.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(title) = entry.get("name").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        let artist = entry
            .pointer("/artists/items")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.pointer("/profile/name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        out.push(SpotifyTrackItem {
            title: title.to_string(),
            artist,
            album: None,
            isrc: None,
            duration_ms: 0,
            uri: format!("spotify:track:{id}"),
            is_explicit: false,
        });
    }
    out
}

/// Scores Spotify tracks against YouTube Music candidates using SaveWave's cross-script matcher.
pub fn pick_best_ytm_spotify_match(
    sp: &SpotifyTrackItem,
    candidates: &[Track],
    exact_length: bool,
) -> Option<Track> {
    crate::spotify_matcher::pick_best_ytm_spotify_match(sp, candidates, exact_length)
}

fn _unused_legacy_placeholder_artist(norm: &str) -> bool {
    matches!(
        norm,
        "" | "variousartists" | "va" | "unknownartist" | "unknown"
    )
}

pub(crate) fn clean_title_key(s: &str) -> String {
    let stripped = strip_all_parens(&strip_packaging_tags(s));
    let before_dash = stripped
        .split(" - ")
        .next()
        .unwrap_or(&stripped)
        .split(" | ")
        .next()
        .unwrap_or(&stripped);
    normalize_alnum(before_dash)
}

fn strip_packaging_tags(s: &str) -> String {
    let mut out = s.to_string();
    for tag in [
        "(explicit)",
        "[explicit]",
        "(clean)",
        "[clean]",
        "(edited)",
        "(album version)",
    ] {
        let lower = out.to_lowercase();
        if let Some(idx) = lower.find(tag) {
            out.replace_range(idx..idx + tag.len(), " ");
        }
    }
    out
}

pub(crate) fn strip_all_parens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth_p = 0u32;
    let mut depth_b = 0u32;
    for ch in s.chars() {
        match ch {
            '(' => depth_p += 1,
            ')' if depth_p > 0 => depth_p -= 1,
            '[' => depth_b += 1,
            ']' if depth_b > 0 => depth_b -= 1,
            c if depth_p == 0 && depth_b == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn parse_web_api_track(track: &Value) -> Option<SpotifyTrackItem> {
    if track.get("is_local").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let uri = track.get("uri").and_then(Value::as_str)?;
    if !uri.starts_with("spotify:track:") {
        return None;
    }
    let title = track.get("name").and_then(Value::as_str)?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let artist = track
        .get("artists")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let album = track
        .pointer("/album/name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let isrc = track
        .pointer("/external_ids/isrc")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let duration_ms = track
        .get("duration_ms")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let is_explicit = track
        .get("explicit")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Some(SpotifyTrackItem {
        title,
        artist,
        album,
        isrc,
        duration_ms,
        uri: uri.to_string(),
        is_explicit,
    })
}

fn parse_pathfinder_track(data: &Value, uri_val: Option<&Value>) -> Option<SpotifyTrackItem> {
    let inner = if data.get("__typename").and_then(Value::as_str) == Some("Track") {
        data
    } else if let Some(d) = data.get("trackUnion").or_else(|| data.get("data")) {
        d
    } else {
        data
    };
    let uri = uri_val
        .or_else(|| inner.get("uri"))
        .or_else(|| inner.get("_uri"))
        .or_else(|| data.get("uri"))
        .or_else(|| data.get("_uri"))
        .and_then(Value::as_str)?;
    if !uri.starts_with("spotify:track:") {
        return None;
    }
    let title = inner
        .get("name")
        .or_else(|| data.get("name"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let artist = inner
        .pointer("/artists/items")
        .or_else(|| inner.pointer("/firstArtist/items"))
        .or_else(|| data.pointer("/artists/items"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    a.pointer("/profile/name")
                        .or_else(|| a.get("name"))
                        .and_then(Value::as_str)
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let album = inner
        .pointer("/albumOfTrack/name")
        .or_else(|| data.pointer("/albumOfTrack/name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let duration_ms = inner
        .pointer("/trackDuration/totalMilliseconds")
        .or_else(|| inner.pointer("/duration/totalMilliseconds"))
        .or_else(|| data.pointer("/trackDuration/totalMilliseconds"))
        .or_else(|| data.pointer("/duration/totalMilliseconds"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let is_explicit = inner
        .pointer("/contentRating/label")
        .or_else(|| data.pointer("/contentRating/label"))
        .and_then(Value::as_str)
        == Some("EXPLICIT");
    Some(SpotifyTrackItem {
        title,
        artist,
        album,
        isrc: None,
        duration_ms,
        uri: uri.to_string(),
        is_explicit,
    })
}

fn largest_spotify_image(sources: Option<&Value>) -> Option<String> {
    sources
        .and_then(Value::as_array)?
        .iter()
        .max_by_key(|s| s.get("width").and_then(Value::as_u64).unwrap_or(0))
        .and_then(|s| s.get("url"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn extract_app_server_config(html: &str) -> (Option<String>, Option<u64>) {
    let Some(idx) = html.find("id=\"appServerConfig\"") else {
        return (None, None);
    };
    let Some(start) = html[idx..].find('>').map(|o| idx + o + 1) else {
        return (None, None);
    };
    let Some(end) = html[start..].find("</script>").map(|o| start + o) else {
        return (None, None);
    };
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(html[start..end].trim())
    else {
        return (None, None);
    };
    let Ok(v) = serde_json::from_slice::<Value>(&decoded) else {
        return (None, None);
    };
    (
        v.get("clientVersion")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        v.get("serverTime").and_then(Value::as_u64),
    )
}

fn find_web_player_bundle_url(html: &str) -> Option<String> {
    let prefix = format!("{SPOTIFY_CDN}web-player.");
    // A stylesheet with the same prefix often appears before the actual script.
    // Match the hash and extension together rather than crossing HTML attributes.
    html.match_indices(&prefix).find_map(|(start, _)| {
        let after_prefix = &html[start + prefix.len()..];
        let hash_len = after_prefix.bytes().take_while(u8::is_ascii_hexdigit).count();
        if hash_len == 0 || !after_prefix[hash_len..].starts_with(".js") {
            return None;
        }
        let end = start + prefix.len() + hash_len + 3;
        let boundary = html.as_bytes().get(end);
        if boundary.is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'"' | b'\'' | b'?' | b'>')) {
            return None;
        }
        Some(html[start..end].to_string())
    })
}

fn find_chunk_hash(bundle: &str, chunk_name: &str) -> Option<String> {
    let pat = format!(":\"{chunk_name}\"");
    let pos = bundle.find(&pat)?;
    let prefix = &bundle.as_bytes()[pos.saturating_sub(12)..pos];
    let chunk_id: String = prefix
        .iter()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(char::from)
        .collect();
    if chunk_id.is_empty() {
        return None;
    }
    let needle = format!("{chunk_id}:\"");
    let mut from = 0;
    while let Some(rel) = bundle[from..].find(&needle) {
        let abs = from + rel + needle.len();
        from = abs;
        if abs + 8 <= bundle.len() {
            let Some(h) = bundle.get(abs..abs + 8) else { continue; };
            if h.chars().all(|c| c.is_ascii_hexdigit())
                && bundle.as_bytes().get(abs + 8) == Some(&b'"')
            {
                return Some(h.to_string());
            }
        }
    }
    None
}

fn extract_newest_totp_secret(script: &str) -> Option<(i32, Vec<i32>)> {
    let mut best: Option<(i32, Vec<i32>)> = None;
    let mut search_from = 0usize;
    while let Some(pos) = script[search_from..].find("{secret:") {
        let abs = search_from + pos;
        search_from = abs + 8;
        let mut end = script.len().min(abs + 260);
        while !script.is_char_boundary(end) { end -= 1; }
        let slice = &script[abs..end];
        let quote = slice.as_bytes().get(8).copied()?;
        if quote != b'\'' && quote != b'"' {
            continue;
        }
        let body_start = 9;
        let mut i = body_start;
        let bytes = slice.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] == quote {
                break;
            }
            i += 1;
        }
        if i >= bytes.len() {
            continue;
        }
        let raw_secret = &slice[body_start..i];
        let after = &slice[i + 1..];
        let Some(ver_pos) = after.find(",version:") else {
            continue;
        };
        let ver_part = &after[ver_pos + 9..];
        let ver_end = ver_part.find('}').unwrap_or(0);
        let Ok(ver) = ver_part[..ver_end].trim().parse::<i32>() else {
            continue;
        };
        let codes: Vec<i32> = unescape_js_str(raw_secret)
            .chars()
            .map(|c| c as i32)
            .collect();
        if !codes.is_empty() && best.as_ref().is_none_or(|(b_ver, _)| ver > *b_ver) {
            best = Some((ver, codes));
        }
    }
    best
}

fn extract_persisted_hash(script: &str, op: &str) -> Option<String> {
    for q in ['"', '\''] {
        for kind in ["query", "mutation"] {
            let needle = format!("{q}{op}{q},{q}{kind}{q},{q}");
            if let Some(idx) = script.find(&needle) {
                let start = idx + needle.len();
                if start + 64 <= script.len() {
                    let cand = &script[start..start + 64];
                    if cand.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Some(cand.to_string());
                    }
                }
            }
        }
    }
    None
}

fn unescape_js_str(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('x') => {
                    let h1 = chars.next().unwrap_or('0');
                    let h2 = chars.next().unwrap_or('0');
                    if let Ok(v) = u8::from_str_radix(&format!("{h1}{h2}"), 16) {
                        out.push(v as char);
                    }
                }
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in input.chars() {
        if ch == '<' {
            inside = true;
        } else if ch == '>' {
            inside = false;
        } else if !inside {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn primary_artist(raw: &str) -> String {
    sonora_model::split_artists(raw)
        .into_iter()
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_javascript_bundle_after_stylesheet_and_preloads() {
        let html = r#"<link rel="stylesheet" href="https://open.spotifycdn.com/cdn/build/web-player/web-player.389320c9.css"/>
            <link rel="preload" href="https://open.spotifycdn.com/cdn/generated-locales/web-player/en.a8c0e62f.js"/>
            <script src="https://open.spotifycdn.com/cdn/build/web-player/web-player.91595595.js"></script>"#;
        assert_eq!(find_web_player_bundle_url(html).as_deref(), Some("https://open.spotifycdn.com/cdn/build/web-player/web-player.91595595.js"));
        assert!(find_web_player_bundle_url(r#"<link href="https://open.spotifycdn.com/cdn/build/web-player/web-player.abc.css">"#).is_none());
    }

    #[test]
    fn parses_library_v3_folders_and_created_playlists() {
        let root = json!({
            "data": {
                "me": {
                    "libraryV3": {
                        "totalCount": 3,
                        "items": [
                            {
                                "item": {
                                    "__typename": "FolderResponseWrapper",
                                    "_uri": "spotify:user:me:folder:abc123",
                                    "data": { "name": "Gym Mixes" }
                                }
                            },
                            {
                                "item": {
                                    "__typename": "PlaylistResponseWrapper",
                                    "_uri": "spotify:playlist:myCreated123",
                                    "data": {
                                        "__typename": "Playlist",
                                        "name": "Late Night Drive",
                                        "ownerV2": { "data": { "name": "Kuber", "uri": "spotify:user:kuberbassi" } },
                                        "images": { "items": [{ "sources": [{ "url": "https://img/cover.jpg", "width": 640 }] }] }
                                    }
                                }
                            }
                        ]
                    }
                }
            }
        });
        let (pls, folders, raw, total) =
            parse_library_v3_page(&root, None, Some("kuberbassi"), Some("Kuber"));
        assert_eq!(raw, 2);
        assert_eq!(total, 3);
        assert_eq!(folders, vec![("spotify:user:me:folder:abc123".into(), "Gym Mixes".into())]);
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].id, "myCreated123");
        assert!(pls[0].is_owned);
        assert_eq!(pls[0].cover_url.as_deref(), Some("https://img/cover.jpg"));
    }

    #[test]
    fn matches_spotify_tracks_strictly_without_wrong_artist() {
        let sp = SpotifyTrackItem {
            title: "Softly (Explicit)".into(),
            artist: "Karan Aujla, Ikky".into(),
            album: Some("Making Memories".into()),
            isrc: None,
            duration_ms: 155_000,
            uri: "spotify:track:test".into(),
            is_explicit: true,
        };
        let wrong_artist = Track {
            id: "bad1".into(),
            title: "Softly".into(),
            artist: "Other Singer".into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(155_000),
            duration_text: Some("2:35".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let good = Track {
            id: "good1".into(),
            title: "Softly".into(),
            artist: "Karan Aujla".into(),
            artist_id: None,
            album_name: Some("Making Memories".into()),
            album_id: None,
            duration_ms: Some(155_000),
            duration_text: Some("2:35".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let matched = pick_best_ytm_spotify_match(&sp, &[wrong_artist, good], true).unwrap();
        assert_eq!(matched.id, "good1");
    }

    #[test]
    fn matches_cyrillic_and_rejects_slowed_variants() {
        let sp = SpotifyTrackItem {
            title: "kompa pasión".into(),
            artist: "фрози".into(),
            album: None,
            isrc: None,
            duration_ms: 148_000,
            uri: "spotify:track:1EwIdgeVfiXTIDfFHpgqfI".into(),
            is_explicit: false,
        };
        let slowed = Track {
            id: "slowed1".into(),
            title: "kompa pasión (slowed)".into(),
            artist: "Frozy".into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(174_000),
            duration_text: Some("2:54".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let clean = Track {
            id: "KM1LU0qbb9U".into(),
            title: "kompa pasión".into(),
            artist: "Frozy".into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(148_000),
            duration_text: Some("2:28".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let matched = pick_best_ytm_spotify_match(&sp, &[slowed, clean], false).unwrap();
        assert_eq!(matched.id, "KM1LU0qbb9U");
    }
}
