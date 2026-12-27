use super::primary_artist;
use crate::{YtmClient, YtmError, YtmResult};
use serde_json::{Value, json};
use sonora_model::Track;

impl YtmClient {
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

}
