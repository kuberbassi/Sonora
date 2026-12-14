//! OpenSubsonic / Navidrome / Gonic personal music server client (`format=raw` lossless stream URLs).

use crate::crypto::md5_hex;
use crate::{YtmClient, YtmError, YtmResult};
use serde_json::Value;
use sonora_model::{
    format_duration_sec, SubsonicAlbum, SubsonicArtist, SubsonicPlaylist, SubsonicSearchResults,
    SubsonicServerConfig, Track,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SUBSONIC_PREFIX: &str = "subsonic:";
pub const SUBSONIC_COVER_PREFIX: &str = "subsonic://cover/";
const API_VERSION: &str = "1.16.1";
const CLIENT_NAME: &str = "Sonora";

pub fn is_subsonic_track_id(id: &str) -> bool {
    id.starts_with(SUBSONIC_PREFIX)
}

pub fn cover_ref(cover_id: Option<&str>) -> Option<String> {
    cover_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("{SUBSONIC_COVER_PREFIX}{s}"))
}

pub fn candidate_base_urls(address: &str) -> Vec<String> {
    let trimmed = address.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Vec::new();
    }
    let candidates = if trimmed.contains("://") {
        vec![trimmed.to_string()]
    } else {
        vec![format!("https://{trimmed}"), format!("http://{trimmed}")]
    };
    candidates
        .into_iter()
        .filter_map(|u| {
            let parsed = url::Url::parse(&u).ok()?;
            matches!(parsed.scheme(), "http" | "https")
                .then(|| parsed.as_str().trim_end_matches('/').to_string())
        })
        .collect()
}

pub fn auth_token_and_salt(password: &str, salt: &str) -> (String, String) {
    let token = md5_hex(format!("{password}{salt}").as_bytes());
    (token, salt.to_string())
}

pub fn generate_salt() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:016x}", nanos ^ 0x9E37_79B9_7F4A_7C15u128)
}

pub fn build_rest_url(
    cfg: &SubsonicServerConfig,
    method: &str,
    extra_params: &[(&str, &str)],
) -> YtmResult<String> {
    let base = cfg.url.trim_end_matches('/');
    let mut parsed =
        url::Url::parse(&format!("{base}/rest/{method}")).map_err(|e| YtmError::Parse(e.to_string()))?;
    {
        let mut q = parsed.query_pairs_mut();
        q.append_pair("u", &cfg.user)
            .append_pair("t", &cfg.token)
            .append_pair("s", &cfg.salt)
            .append_pair("v", API_VERSION)
            .append_pair("c", CLIENT_NAME)
            .append_pair("f", "json");
        for (k, v) in extra_params {
            q.append_pair(k, v);
        }
    }
    Ok(parsed.into())
}

pub fn stream_url(cfg: &SubsonicServerConfig, song_id: &str) -> YtmResult<String> {
    let raw_id = song_id.strip_prefix(SUBSONIC_PREFIX).unwrap_or(song_id);
    build_rest_url(cfg, "stream", &[("id", raw_id), ("format", "raw")])
}

pub fn resolve_cover_url(cfg: &SubsonicServerConfig, url: &str, size: u32) -> YtmResult<String> {
    let Some(cover_id) = url.strip_prefix(SUBSONIC_COVER_PREFIX) else {
        return Ok(url.to_string());
    };
    let size_str = size.to_string();
    build_rest_url(cfg, "getCoverArt", &[("id", cover_id), ("size", &size_str)])
}

pub fn parse_subsonic_response(body_text: &str) -> YtmResult<Value> {
    let root: Value = serde_json::from_str(body_text)
        .map_err(|_| YtmError::Parse("Not a valid Subsonic response".to_string()))?;
    let body = root
        .get("subsonic-response")
        .filter(|v| v.is_object())
        .ok_or_else(|| YtmError::Parse("Missing subsonic-response envelope".to_string()))?;
    let status = body.get("status").and_then(Value::as_str).unwrap_or("");
    if status != "ok" {
        let code = body.pointer("/error/code").and_then(Value::as_i64).unwrap_or(0);
        let msg = body
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("Subsonic request failed");
        if code == 40 {
            return Err(YtmError::Parse("Wrong username or password".to_string()));
        }
        return Err(YtmError::Parse(msg.to_string()));
    }
    Ok(body.clone())
}

/// Normalizes Subsonic XML-to-JSON arrays where a single child comes back as an object.
fn obj_or_array(val: Option<&Value>) -> Vec<&Value> {
    match val {
        Some(Value::Array(arr)) => arr.iter().collect(),
        Some(v @ Value::Object(_)) => vec![v],
        _ => Vec::new(),
    }
}

fn map_song(v: &Value) -> Track {
    let id = v.get("id").and_then(Value::as_str).unwrap_or("");
    let sec = v.get("duration").and_then(Value::as_u64).map(|s| s as u32);
    Track {
        id: format!("{SUBSONIC_PREFIX}{id}"),
        title: v
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        artist: v
            .get("artist")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        artist_id: v
            .get("artistId")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        album_name: v.get("album").and_then(Value::as_str).map(ToString::to_string),
        album_id: v
            .get("albumId")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        duration_ms: sec.map(|s| (s as u64) * 1000),
        duration_text: sec.map(format_duration_sec),
        thumbnail_url: cover_ref(v.get("coverArt").and_then(Value::as_str)),
        is_explicit: false,
        queue_source: Some("Subsonic".to_string()),
        is_video: false,
    }
}

fn map_album(v: &Value) -> SubsonicAlbum {
    SubsonicAlbum {
        id: v.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
        name: v
            .get("name")
            .or_else(|| v.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        artist: v
            .get("artist")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        artist_id: v
            .get("artistId")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        cover: cover_ref(v.get("coverArt").and_then(Value::as_str)),
        song_count: v.get("songCount").and_then(Value::as_u64).unwrap_or(0) as u32,
        year: v.get("year").and_then(Value::as_i64).map(|y| y as i32),
    }
}

fn map_artist(v: &Value) -> SubsonicArtist {
    SubsonicArtist {
        id: v.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
        name: v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        cover: cover_ref(v.get("coverArt").and_then(Value::as_str)),
        album_count: v.get("albumCount").and_then(Value::as_u64).unwrap_or(0) as u32,
    }
}

fn map_playlist(v: &Value) -> SubsonicPlaylist {
    SubsonicPlaylist {
        id: v.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
        name: v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        song_count: v.get("songCount").and_then(Value::as_u64).unwrap_or(0) as u32,
        cover: cover_ref(v.get("coverArt").and_then(Value::as_str)),
    }
}

impl YtmClient {
    async fn subsonic_call(
        &self,
        cfg: &SubsonicServerConfig,
        method: &str,
        params: &[(&str, &str)],
    ) -> YtmResult<Value> {
        let url = build_rest_url(cfg, method, params)?;
        let resp = self
            .http
            .get(&url)
            .timeout(Duration::from_secs(10))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await?
            .error_for_status()?;
        let text = resp.text().await?;
        parse_subsonic_response(&text)
    }

    pub async fn subsonic_connect(
        &self,
        address: &str,
        user: &str,
        password: &str,
    ) -> YtmResult<SubsonicServerConfig> {
        let bases = candidate_base_urls(address);
        if bases.is_empty() {
            return Err(YtmError::Parse("Invalid server address".to_string()));
        }
        let salt = generate_salt();
        let (token, salt) = auth_token_and_salt(password, &salt);
        let mut last_err = YtmError::Parse("Couldn't reach the Subsonic server".to_string());
        for url in bases {
            let trial = SubsonicServerConfig {
                url,
                user: user.trim().to_string(),
                token: token.clone(),
                salt: salt.clone(),
                server_type: None,
            };
            match self.subsonic_call(&trial, "ping", &[]).await {
                Ok(body) => {
                    return Ok(SubsonicServerConfig {
                        server_type: body
                            .get("type")
                            .and_then(Value::as_str)
                            .map(ToString::to_string),
                        ..trial
                    });
                }
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    pub async fn subsonic_search(
        &self,
        cfg: &SubsonicServerConfig,
        query: &str,
    ) -> YtmResult<SubsonicSearchResults> {
        let body = self
            .subsonic_call(
                cfg,
                "search3",
                &[
                    ("query", query),
                    ("artistCount", "10"),
                    ("albumCount", "20"),
                    ("songCount", "50"),
                ],
            )
            .await?;
        let sr = body.get("searchResult3");
        Ok(SubsonicSearchResults {
            artists: obj_or_array(sr.and_then(|s| s.get("artist")))
                .into_iter()
                .map(map_artist)
                .collect(),
            albums: obj_or_array(sr.and_then(|s| s.get("album")))
                .into_iter()
                .map(map_album)
                .collect(),
            songs: obj_or_array(sr.and_then(|s| s.get("song")))
                .into_iter()
                .map(map_song)
                .collect(),
        })
    }

    pub async fn subsonic_albums(
        &self,
        cfg: &SubsonicServerConfig,
        list_type: &str,
        size: usize,
    ) -> YtmResult<Vec<SubsonicAlbum>> {
        let sz = size.to_string();
        let body = self
            .subsonic_call(cfg, "getAlbumList2", &[("type", list_type), ("size", &sz)])
            .await?;
        Ok(obj_or_array(body.pointer("/albumList2/album"))
            .into_iter()
            .map(map_album)
            .collect())
    }

    pub async fn subsonic_album(
        &self,
        cfg: &SubsonicServerConfig,
        album_id: &str,
    ) -> YtmResult<(SubsonicAlbum, Vec<Track>)> {
        let body = self
            .subsonic_call(cfg, "getAlbum", &[("id", album_id)])
            .await?;
        let a = body
            .get("album")
            .ok_or_else(|| YtmError::Parse("Album not found".to_string()))?;
        let songs = obj_or_array(a.get("song"))
            .into_iter()
            .map(map_song)
            .collect();
        Ok((map_album(a), songs))
    }

    pub async fn subsonic_artists(
        &self,
        cfg: &SubsonicServerConfig,
    ) -> YtmResult<Vec<SubsonicArtist>> {
        let body = self.subsonic_call(cfg, "getArtists", &[]).await?;
        let mut out = Vec::new();
        for idx in obj_or_array(body.pointer("/artists/index")) {
            for a in obj_or_array(idx.get("artist")) {
                out.push(map_artist(a));
            }
        }
        Ok(out)
    }

    pub async fn subsonic_playlists(
        &self,
        cfg: &SubsonicServerConfig,
    ) -> YtmResult<Vec<SubsonicPlaylist>> {
        let body = self.subsonic_call(cfg, "getPlaylists", &[]).await?;
        Ok(obj_or_array(body.pointer("/playlists/playlist"))
            .into_iter()
            .map(map_playlist)
            .collect())
    }

    pub async fn subsonic_scrobble(
        &self,
        cfg: &SubsonicServerConfig,
        song_id: &str,
        time_ms: i64,
        submission: bool,
    ) -> YtmResult<()> {
        let raw_id = song_id.strip_prefix(SUBSONIC_PREFIX).unwrap_or(song_id);
        let t_str = time_ms.to_string();
        let sub_str = if submission { "true" } else { "false" };
        let _ = self
            .subsonic_call(
                cfg,
                "scrobble",
                &[("id", raw_id), ("time", &t_str), ("submission", sub_str)],
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_token_and_handles_single_object_vs_array_responses() {
        let (tok, salt) = auth_token_and_salt("sesame", "c19b2d");
        assert_eq!(salt, "c19b2d");
        assert_eq!(tok, md5_hex(b"sesamec19b2d"));

        let cfg = SubsonicServerConfig {
            url: "https://music.example.com".into(),
            user: "kuber".into(),
            token: tok,
            salt,
            server_type: Some("navidrome".into()),
        };
        let u = stream_url(&cfg, "subsonic:tr_42").unwrap();
        assert!(u.contains("/rest/stream?"));
        assert!(u.contains("id=tr_42"));
        assert!(u.contains("format=raw"));

        let payload = r#"{"subsonic-response":{"status":"ok","searchResult3":{"song":{"id":"1","title":"Solo","artist":"Artist","duration":195,"coverArt":"al_9"}}}}"#;
        let parsed = parse_subsonic_response(payload).unwrap();
        let songs = obj_or_array(parsed.pointer("/searchResult3/song"))
            .into_iter()
            .map(map_song)
            .collect::<Vec<_>>();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].id, "subsonic:1");
        assert_eq!(songs[0].duration_text.as_deref(), Some("3:15"));
        assert_eq!(songs[0].thumbnail_url.as_deref(), Some("subsonic://cover/al_9"));
    }
}
