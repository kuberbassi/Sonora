use crate::crypto::md5_hex;
use crate::{SpotifyPlaylist, SpotifyTrackItem, YtmClient, YtmError, YtmResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sonora_model::{RadioStation, Track};
use std::collections::BTreeMap;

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
    /// Step 1 of Desktop Last.fm browser auth: fetches a one-use token and returns the authorize URL.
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

    /// Step 2 of Desktop Last.fm browser auth: exchanges the approved token for a persistent session key.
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

    /// Validates a free ListenBrainz user token and returns the username.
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

    /// Submits a ListenBrainz `playing_now` or `single` scrobble (completely free, zero developer key).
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

    /// Reads the authenticated user's Spotify playlists using their `sp_dc` cookie (mobile parity).
    pub async fn fetch_spotify_user_playlists(&self, sp_dc: &str) -> YtmResult<Vec<SpotifyPlaylist>> {
        let token_resp = self
            .http
            .get("https://open.spotify.com/get_access_token?reason=transport&productType=web_player")
            .header("Cookie", format!("sp_dc={}", sp_dc.trim()))
            .header("App-Platform", "WebPlayer")
            .send()
            .await?
            .error_for_status()?;
        let token_json: Value = token_resp.json().await?;
        let access_token = token_json
            .get("accessToken")
            .and_then(Value::as_str)
            .ok_or_else(|| YtmError::Parse("Spotify session expired or invalid sp_dc".into()))?;

        let list_resp = self
            .http
            .get("https://api.spotify.com/v1/me/playlists?limit=50")
            .header("Authorization", format!("Bearer {access_token}"))
            .send()
            .await?
            .error_for_status()?;
        let list_json: Value = list_resp.json().await?;
        let mut playlists = Vec::new();
        if let Some(items) = list_json.get("items").and_then(Value::as_array) {
            for item in items {
                let Some(id) = item.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let title = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Spotify Playlist")
                    .to_string();
                let cover_url = item
                    .pointer("/images/0/url")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                // Fetch top 50 tracks for each playlist using the web token.
                let tracks = self
                    .fetch_spotify_playlist_tracks_authed(id, access_token)
                    .await
                    .unwrap_or_default();
                playlists.push(SpotifyPlaylist {
                    id: id.to_string(),
                    title,
                    cover_url,
                    tracks,
                });
            }
        }
        Ok(playlists)
    }

    async fn fetch_spotify_playlist_tracks_authed(
        &self,
        playlist_id: &str,
        access_token: &str,
    ) -> YtmResult<Vec<SpotifyTrackItem>> {
        let url = format!("https://api.spotify.com/v1/playlists/{playlist_id}/tracks?limit=50");
        let resp = self
            .http
            .get(url)
            .header("Authorization", format!("Bearer {access_token}"))
            .send()
            .await?
            .error_for_status()?;
        let root: Value = resp.json().await?;
        let mut out = Vec::new();
        if let Some(items) = root.get("items").and_then(Value::as_array) {
            for entry in items {
                let Some(t) = entry.get("track").filter(|v| v.is_object()) else {
                    continue;
                };
                let Some(title) = t.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let artist = t
                    .get("artists")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|a| a.get("name").and_then(Value::as_str))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let duration_ms = t.get("duration_ms").and_then(Value::as_u64).unwrap_or(0);
                let uri = t.get("uri").and_then(Value::as_str).unwrap_or("").to_string();
                let is_explicit = t.get("explicit").and_then(Value::as_bool).unwrap_or(false);
                out.push(SpotifyTrackItem {
                    title: title.to_string(),
                    artist,
                    duration_ms,
                    uri,
                    is_explicit,
                });
            }
        }
        Ok(out)
    }

    /// Fetches free public live internet radio stations from Radio Browser API.
    pub async fn fetch_radio_stations(&self, query: Option<&str>) -> YtmResult<Vec<RadioStation>> {
        let url = match query.map(str::trim).filter(|s| !s.is_empty()) {
            Some(q) => url::Url::parse_with_params(
                "https://de1.api.radio-browser.info/json/stations/search",
                &[("name", q), ("limit", "36"), ("order", "votes"), ("reverse", "true"), ("hidebroken", "true")],
            )
            .map_err(|e| YtmError::Parse(e.to_string()))?,
            None => url::Url::parse(
                "https://de1.api.radio-browser.info/json/stations/topvote/36",
            )
            .map_err(|e| YtmError::Parse(e.to_string()))?,
        };
        let resp = self.http.get(url).send().await?.error_for_status()?;
        let items: Value = resp.json().await?;
        let mut out = Vec::new();
        if let Some(arr) = items.as_array() {
            for s in arr {
                let Some(stream_url) = s
                    .get("url_resolved")
                    .or_else(|| s.get("url"))
                    .and_then(Value::as_str)
                    .filter(|u| u.starts_with("http"))
                else {
                    continue;
                };
                out.push(RadioStation {
                    id: s.get("stationuuid").and_then(Value::as_str).unwrap_or(stream_url).to_string(),
                    name: s.get("name").and_then(Value::as_str).unwrap_or("Radio").trim().to_string(),
                    country: s.get("country").and_then(Value::as_str).unwrap_or("").to_string(),
                    tags: s.get("tags").and_then(Value::as_str).unwrap_or("").to_string(),
                    stream_url: stream_url.to_string(),
                    favicon: s.get("favicon").and_then(Value::as_str).filter(|u| u.starts_with("http")).map(ToString::to_string),
                    bitrate: s.get("bitrate").and_then(Value::as_u64).unwrap_or(128) as u32,
                });
            }
        }
        Ok(out)
    }
}

fn primary_artist(raw: &str) -> String {
    sonora_model::split_artists(raw)
        .into_iter()
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string()
}
