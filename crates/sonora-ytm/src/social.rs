use crate::crypto::{md5_hex, spotify_totp};
use crate::{SpotifyPlaylist, SpotifyTrackItem, YtmClient, YtmError, YtmResult};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sonora_model::{RadioStation, SpotifyMix, Track};
use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

const SPOTIFY_WEB: &str = "https://open.spotify.com";
const SPOTIFY_PATHFINDER: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const SPOTIFY_CLIENT_TOKEN: &str = "https://clienttoken.spotify.com/v1/clienttoken";
const LIKED_COVER: &str = "https://misc.scdn.co/liked-songs/liked-songs-640.png";

const KNOWN_TOTP_VERSION: i32 = 61;
const KNOWN_TOTP_CODES: &[i32] = &[
    44, 55, 47, 42, 70, 40, 34, 114, 76, 74, 50, 111, 120, 97, 75, 76, 94, 102, 43, 69, 49, 120, 118, 80, 64, 78,
];

fn known_hashes() -> HashMap<&'static str, &'static str> {
    HashMap::from([
        ("libraryV3", "83c39c86ce0bd2f045ba068154ef1bf7a75483951fa1c7f1bf28a77b9540f38c"),
        ("fetchPlaylist", "9d10e82a075b6d371a5a8161fc8b1b802ca55971d52bb79d127a0251a432c57e"),
        ("fetchLibraryTracks", "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240"),
        ("home", "b15801631eddd11480e2ffff75f2e7e68678c3f2fa4e9893829ee6b7dff1ff0b"),
    ])
}

struct SpotifyWebSession {
    access_token: String,
    client_token: Option<String>,
    hashes: HashMap<String, String>,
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

impl YtmClient {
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

    // ---- Spotify WebPlayer TOTP + Pathfinder GraphQL (Exact Mobile Port) ----

    async fn open_spotify_session(&self, sp_dc: &str) -> YtmResult<SpotifyWebSession> {
        let html = self
            .http
            .get(format!("{SPOTIFY_WEB}/"))
            .timeout(std::time::Duration::from_secs(8))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await
            .ok()
            .and_then(|r| if r.status().is_success() { Some(r) } else { None });
        let html_text = match html {
            Some(r) => r.text().await.unwrap_or_default(),
            None => String::new(),
        };

        let (client_version, html_server_time_s) = extract_app_server_config(&html_text);
        let client_version = client_version.unwrap_or_else(|| "1.3.15.719.g439b41489abc".to_string());
        let mut hashes: HashMap<String, String> = known_hashes()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let mut secret_ver = KNOWN_TOTP_VERSION;
        let mut secret_codes: Vec<i32> = KNOWN_TOTP_CODES.to_vec();

        if let Some(bundle_url) = find_web_player_bundle_url(&html_text) {
            if let Ok(resp) = self
                .http
                .get(&bundle_url)
                .timeout(std::time::Duration::from_secs(10))
                .header("User-Agent", crate::USER_AGENT)
                .send()
                .await
            {
                if let Ok(bundle) = resp.text().await {
                    if let Some((ver, codes)) = extract_newest_totp_secret(&bundle) {
                        secret_ver = ver;
                        secret_codes = codes;
                    }
                    for op in ["libraryV3", "fetchPlaylist", "fetchLibraryTracks", "home"] {
                        if let Some(h) = extract_persisted_hash(&bundle, op) {
                            hashes.insert(op.to_string(), h);
                        }
                    }
                }
            }
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let server_ms = html_server_time_s
            .map(|s| s.saturating_mul(1000))
            .unwrap_or(now_ms);
        let code_client = spotify_totp(&secret_codes, now_ms);
        let code_server = spotify_totp(&secret_codes, server_ms);

        let token_url = url::Url::parse_with_params(
            &format!("{SPOTIFY_WEB}/api/token"),
            &[
                ("reason", "init"),
                ("productType", "web-player"),
                ("totp", code_client.as_str()),
                ("totpServer", code_server.as_str()),
                ("totpVer", &secret_ver.to_string()),
            ],
        )
        .map_err(|e| YtmError::Parse(e.to_string()))?;

        let token_resp = self
            .http
            .get(token_url)
            .timeout(std::time::Duration::from_secs(8))
            .header("Cookie", format!("sp_dc={}", sp_dc.trim()))
            .header("User-Agent", crate::USER_AGENT)
            .header("Accept", "application/json")
            .header("Referer", format!("{SPOTIFY_WEB}/"))
            .send()
            .await?;

        let status = token_resp.status();
        if status.as_u16() == 401 {
            return Err(YtmError::Parse("Your Spotify sign-in has expired. Reconnect Spotify.".into()));
        }
        let body: Value = token_resp.json().await.map_err(|_| {
            YtmError::Parse(format!("Spotify rejected the web token request (HTTP {status})"))
        })?;
        if body.get("isAnonymous").and_then(Value::as_bool) == Some(true) {
            return Err(YtmError::Parse("Spotify session is not signed in. Reconnect Spotify.".into()));
        }
        if let Some(err_msg) = body.pointer("/error/message").and_then(Value::as_str) {
            return Err(YtmError::Parse(format!("Spotify account API unavailable ({err_msg})")));
        }
        let access_token = body
            .get("accessToken")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                YtmError::Parse(format!(
                    "Spotify web player session unavailable (HTTP {status})"
                ))
            })?
            .to_string();
        let client_id = body.get("clientId").and_then(Value::as_str);

        let client_token = if let Some(cid) = client_id {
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
            self.http
                .post(SPOTIFY_CLIENT_TOKEN)
                .header("Accept", "application/json")
                .header("Content-Type", "application/json")
                .header("User-Agent", crate::USER_AGENT)
                .body(ct_payload.to_string())
                .send()
                .await
                .ok()
                .and_then(|r| if r.status().is_success() { Some(r) } else { None })
                .and_then(|r| futures_or_none(r))
                .flatten()
        } else {
            None
        };

        // Note: fetch client_token async cleanly below if None above
        let ct_final = if client_token.is_none() {
            if let Some(cid) = client_id {
                self.fetch_spotify_client_token(&client_version, cid).await
            } else {
                None
            }
        } else {
            client_token
        };

        Ok(SpotifyWebSession {
            access_token,
            client_token: ct_final,
            hashes,
        })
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
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .header("User-Agent", crate::USER_AGENT)
            .body(ct_payload.to_string())
            .send()
            .await
            .ok()?;
        let root: Value = resp.json().await.ok()?;
        if root.get("response_type").and_then(Value::as_str) != Some("RESPONSE_GRANTED_TOKEN_RESPONSE") {
            return None;
        }
        root.pointer("/granted_token/token")
            .and_then(Value::as_str)
            .map(ToString::to_string)
    }

    async fn spotify_pathfinder(
        &self,
        sess: &SpotifyWebSession,
        operation: &str,
        variables: Value,
    ) -> YtmResult<Value> {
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
            .header("Authorization", format!("Bearer {}", sess.access_token))
            .header("Accept", "application/json")
            .header("Content-Type", "application/json;charset=UTF-8")
            .header("App-Platform", "WebPlayer")
            .header("Origin", SPOTIFY_WEB)
            .header("Referer", format!("{SPOTIFY_WEB}/"))
            .header("User-Agent", crate::USER_AGENT)
            .body(body.to_string());
        if let Some(ref ct) = sess.client_token {
            req = req.header("Client-Token", ct);
        }
        let resp = req.send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    /// Reads the user's complete Spotify library (Liked Songs + all playlists) via Pathfinder `libraryV3`.
    pub async fn fetch_spotify_user_playlists(&self, sp_dc: &str) -> YtmResult<Vec<SpotifyPlaylist>> {
        let sess = self.open_spotify_session(sp_dc).await?;
        let mut playlists = Vec::new();

        // 1. Liked Songs
        if let Ok(liked_tracks) = self.fetch_spotify_liked_tracks(&sess).await {
            if !liked_tracks.is_empty() {
                playlists.push(SpotifyPlaylist {
                    id: "liked".to_string(),
                    title: "Spotify Liked Songs".to_string(),
                    cover_url: Some(LIKED_COVER.to_string()),
                    tracks: liked_tracks,
                });
            }
        }

        // 2. User Playlists from libraryV3
        let lib_vars = json!({
            "filters": ["Playlists"],
            "order": Value::Null,
            "textFilter": "",
            "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "EVENTS"],
            "limit": 50,
            "offset": 0,
            "flatten": true,
            "expandedFolders": [],
            "folderUri": Value::Null,
            "includeFoldersWhenFlattening": false
        });
        let lib_root = self.spotify_pathfinder(&sess, "libraryV3", lib_vars).await?;
        if let Some(items) = lib_root
            .pointer("/data/me/libraryV3/items")
            .and_then(Value::as_array)
        {
            for entry in items.iter().take(25) {
                let Some(wrapper) = entry.get("item") else { continue };
                let typename = wrapper
                    .get("__typename")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_lowercase();
                if !typename.contains("playlist") {
                    continue;
                }
                let Some(data) = wrapper.get("data") else { continue };
                if data.get("__typename").and_then(Value::as_str) != Some("Playlist") {
                    continue;
                }
                let Some(uri) = wrapper.get("_uri").and_then(Value::as_str) else { continue };
                let id = uri.rsplit(':').next().unwrap_or("").to_string();
                if id.is_empty() {
                    continue;
                }
                let title = data
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Spotify Playlist")
                    .to_string();
                let cover_url = largest_spotify_image(data.pointer("/images/items/0/sources"));

                let tracks = match self.fetch_spotify_pathfinder_tracks(&sess, &id).await {
                    Ok(t) if !t.is_empty() => t,
                    _ => self
                        .fetch_spotify_playlist(&id)
                        .await
                        .map(|p| p.tracks)
                        .unwrap_or_default(),
                };
                playlists.push(SpotifyPlaylist {
                    id,
                    title,
                    cover_url,
                    tracks,
                });
            }
        }

        Ok(playlists)
    }

    /// Fetches personal Spotify mixes ("Made For You": Daily Mixes, Discover Weekly, Release Radar, On Repeat).
    pub async fn fetch_spotify_personal_mixes(&self, sp_dc: &str) -> YtmResult<Vec<SpotifyMix>> {
        let sess = self.open_spotify_session(sp_dc).await?;
        let vars = json!({
            "homeEndUserIntegration": "INTEGRATION_WEB_PLAYER",
            "timeZone": "Asia/Kolkata",
            "sp_t": "",
            "facet": "",
            "sectionItemsLimit": 20,
            "includeHomeChapterVideoCards": false,
            "includeEpisodeContentRatingsV2": false
        });
        let root = self.spotify_pathfinder(&sess, "home", vars).await?;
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
                let Some(items) = sec.pointer("/sectionItems/items").and_then(Value::as_array) else {
                    continue;
                };
                for item in items {
                    let Some(data) = item.pointer("/content/data") else { continue };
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
                    let raw_desc = data.get("description").and_then(Value::as_str).unwrap_or("");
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

    async fn fetch_spotify_liked_tracks(
        &self,
        sess: &SpotifyWebSession,
    ) -> YtmResult<Vec<SpotifyTrackItem>> {
        let root = self
            .spotify_pathfinder(sess, "fetchLibraryTracks", json!({ "offset": 0, "limit": 60 }))
            .await?;
        let mut out = Vec::new();
        if let Some(items) = root
            .pointer("/data/me/library/tracks/items")
            .and_then(Value::as_array)
        {
            for entry in items {
                let Some(wrapper) = entry.get("track") else { continue };
                let Some(data) = wrapper.get("data") else { continue };
                if let Some(track) = parse_pathfinder_track(data, wrapper.get("_uri")) {
                    out.push(track);
                }
            }
        }
        Ok(out)
    }

    async fn fetch_spotify_pathfinder_tracks(
        &self,
        sess: &SpotifyWebSession,
        playlist_id: &str,
    ) -> YtmResult<Vec<SpotifyTrackItem>> {
        let vars = json!({
            "uri": format!("spotify:playlist:{playlist_id}"),
            "offset": 0,
            "limit": 60,
            "enableWatchFeedEntrypoint": false
        });
        let root = self.spotify_pathfinder(sess, "fetchPlaylist", vars).await?;
        let mut out = Vec::new();
        if let Some(items) = root
            .pointer("/data/playlistV2/content/items")
            .and_then(Value::as_array)
        {
            for entry in items {
                let Some(data) = entry.pointer("/itemV2/data") else { continue };
                if let Some(track) = parse_pathfinder_track(data, data.get("uri")) {
                    out.push(track);
                }
            }
        }
        Ok(out)
    }

    pub async fn fetch_radio_stations(&self, query: Option<&str>) -> YtmResult<Vec<RadioStation>> {
        let hosts = [
            "https://de1.api.radio-browser.info",
            "https://fr1.api.radio-browser.info",
            "https://at1.api.radio-browser.info",
        ];
        let mut last_err = None;
        for host in hosts {
            let url = match query.map(str::trim).filter(|s| !s.is_empty()) {
                Some(q) => url::Url::parse_with_params(
                    &format!("{host}/json/stations/search"),
                    &[
                        ("name", q),
                        ("limit", "48"),
                        ("order", "votes"),
                        ("reverse", "true"),
                        ("hidebroken", "true"),
                    ],
                )
                .map_err(|e| YtmError::Parse(e.to_string()))?,
                None => url::Url::parse_with_params(
                    &format!("{host}/json/stations/search"),
                    &[
                        ("limit", "48"),
                        ("order", "clickcount"),
                        ("reverse", "true"),
                        ("hidebroken", "true"),
                    ],
                )
                .map_err(|e| YtmError::Parse(e.to_string()))?,
            };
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
            let mut out = Vec::new();
            let mut seen_names = std::collections::HashSet::new();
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
                    let name = s.get("name").and_then(Value::as_str).unwrap_or("Radio").trim().to_string();
                    if name.is_empty() || !seen_names.insert(name.to_lowercase()) {
                        continue;
                    }
                    out.push(RadioStation {
                        id: s.get("stationuuid").and_then(Value::as_str).unwrap_or(stream_url).to_string(),
                        name,
                        country: s.get("country").and_then(Value::as_str).unwrap_or("").to_string(),
                        tags: s.get("tags").and_then(Value::as_str).unwrap_or("").to_string(),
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
        }
        Err(last_err.unwrap_or_else(|| YtmError::Parse("Radio directory unavailable".into())))
    }
}

fn futures_or_none(_r: reqwest::Response) -> Option<Option<String>> {
    None
}

fn parse_pathfinder_track(data: &Value, uri_val: Option<&Value>) -> Option<SpotifyTrackItem> {
    let uri = uri_val
        .or_else(|| data.get("uri"))
        .or_else(|| data.get("_uri"))
        .and_then(Value::as_str)?;
    if !uri.starts_with("spotify:track:") {
        return None;
    }
    let title = data.get("name")?.as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let artist = data
        .pointer("/artists/items")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.pointer("/profile/name").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let duration_ms = data
        .pointer("/trackDuration/totalMilliseconds")
        .or_else(|| data.pointer("/duration/totalMilliseconds"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Some(SpotifyTrackItem {
        title,
        artist,
        duration_ms,
        uri: uri.to_string(),
        is_explicit: false,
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
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(html[start..end].trim()) else {
        return (None, None);
    };
    let Ok(v) = serde_json::from_slice::<Value>(&decoded) else {
        return (None, None);
    };
    (
        v.get("clientVersion").and_then(Value::as_str).map(ToString::to_string),
        v.get("serverTime").and_then(Value::as_u64),
    )
}

fn find_web_player_bundle_url(html: &str) -> Option<String> {
    let prefix = "https://open.spotifycdn.com/cdn/build/web-player/web-player.";
    let idx = html.find(prefix)?;
    let rest = &html[idx..];
    let end = rest.find(".js")? + 3;
    Some(rest[..end].to_string())
}

fn extract_newest_totp_secret(script: &str) -> Option<(i32, Vec<i32>)> {
    let mut best: Option<(i32, Vec<i32>)> = None;
    let mut search_from = 0usize;
    while let Some(pos) = script[search_from..].find("{secret:") {
        let abs = search_from + pos;
        search_from = abs + 8;
        let slice = &script[abs..script.len().min(abs + 260)];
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
        let codes: Vec<i32> = unescape_js_str(raw_secret).chars().map(|c| c as i32).collect();
        if !codes.is_empty() && best.as_ref().is_none_or(|(b_ver, _)| ver > *b_ver) {
            best = Some((ver, codes));
        }
    }
    best
}

fn extract_persisted_hash(script: &str, op: &str) -> Option<String> {
    for q in ['"', '\''] {
        let needle = format!("{q}{op}{q},{q}query{q},{q}");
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
