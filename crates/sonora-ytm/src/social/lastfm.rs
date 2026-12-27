use super::{LastFmSession, LastFmTokenInit, primary_artist};
use crate::crypto::md5_hex;
use crate::{YtmClient, YtmError, YtmResult};
use serde_json::Value;
use sonora_model::Track;
use std::collections::BTreeMap;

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
}
