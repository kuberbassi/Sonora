//! OpenSubsonic / Navidrome / Gonic personal music server client (`format=raw` lossless stream URLs).

use crate::crypto::md5_hex;
use crate::{YtmClient, YtmError, YtmResult};
use serde_json::Value;
use sonora_model::{
    format_duration_sec, SubsonicAlbum, SubsonicArtist, SubsonicPlaylist, SubsonicSearchResults,
    SubsonicServerConfig, Track,
};
use std::time::Duration;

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

/// Generate a 12-byte authentication salt using the operating system's random source.
///
/// # Errors
/// Returns an error if the system random source is unavailable.
pub fn generate_salt() -> std::io::Result<String> {
    salt_from(fill_random)
}

fn salt_from(fill: impl FnOnce(&mut [u8; 12]) -> std::io::Result<()>) -> std::io::Result<String> {
    use std::fmt::Write;
    let mut bytes = [0u8; 12];
    fill(&mut bytes)?;
    let mut salt = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut salt, "{byte:02x}").expect("writing to a String cannot fail");
    }
    Ok(salt)
}

#[cfg(unix)]
fn fill_random(bytes: &mut [u8; 12]) -> std::io::Result<()> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")?.read_exact(bytes)
}

#[cfg(windows)]
fn fill_random(bytes: &mut [u8; 12]) -> std::io::Result<()> {
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(algorithm: *mut std::ffi::c_void, buffer: *mut u8, size: u32, flags: u32) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
    // SAFETY: The system provider accepts a null handle, and the buffer is valid for all 12 bytes.
    let status = unsafe {
        BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), 12, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
    };
    if status < 0 {
        return Err(std::io::Error::other(format!("BCryptGenRandom failed with status {status:#x}")));
    }
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn fill_random(_bytes: &mut [u8; 12]) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "secure random source unavailable"))
}

pub fn build_rest_url(
    cfg: &SubsonicServerConfig,
    method: &str,
    extra_params: &[(&str, &str)],
) -> YtmResult<String> {
    let mut parsed = url::Url::parse(&cfg.url).map_err(|e| YtmError::Parse(e.to_string()))?;
    parsed
        .path_segments_mut()
        .map_err(|_| YtmError::Parse("Invalid Subsonic server address".to_string()))?
        .pop_if_empty()
        .push("rest")
        .push(method);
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
        let code = body.pointer("/error/code").and_then(integer_i64).unwrap_or(0);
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

fn integer_i64(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

fn integer_u32(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|n| u32::try_from(n).ok())
        .or_else(|| value.as_str()?.parse().ok())
}

fn map_song(v: &Value) -> Track {
    let id = v.get("id").and_then(Value::as_str).unwrap_or("");
    let sec = v.get("duration").and_then(integer_u32);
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
            .and_then(Value::as_str)
            .or_else(|| v.get("title").and_then(Value::as_str))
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
        song_count: v.get("songCount").and_then(integer_u32).unwrap_or(0),
        year: v.get("year").and_then(integer_i64).and_then(|y| i32::try_from(y).ok()),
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
        album_count: v.get("albumCount").and_then(integer_u32).unwrap_or(0),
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
        song_count: v.get("songCount").and_then(integer_u32).unwrap_or(0),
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
        let salt = generate_salt().map_err(YtmError::Random)?;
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

    pub async fn subsonic_artist(&self, cfg: &SubsonicServerConfig, id: &str) -> YtmResult<(SubsonicArtist, Vec<SubsonicAlbum>)> {
        let body = self.subsonic_call(cfg, "getArtist", &[("id", id)]).await?;
        let artist = body.get("artist").filter(|v| v.is_object())
            .ok_or_else(|| YtmError::Parse("Artist not found".to_string()))?;
        Ok((map_artist(artist), obj_or_array(artist.get("album")).into_iter().map(map_album).collect()))
    }

    pub async fn subsonic_playlist(&self, cfg: &SubsonicServerConfig, id: &str) -> YtmResult<(SubsonicPlaylist, Vec<Track>)> {
        let body = self.subsonic_call(cfg, "getPlaylist", &[("id", id)]).await?;
        let playlist = body.get("playlist").filter(|v| v.is_object())
            .ok_or_else(|| YtmError::Parse("Playlist not found".to_string()))?;
        Ok((map_playlist(playlist), obj_or_array(playlist.get("entry")).into_iter().map(map_song).collect()))
    }

    pub async fn subsonic_random_songs(&self, cfg: &SubsonicServerConfig, size: usize) -> YtmResult<Vec<Track>> {
        let size = size.to_string();
        let body = self.subsonic_call(cfg, "getRandomSongs", &[("size", &size)]).await?;
        Ok(obj_or_array(body.pointer("/randomSongs/song")).into_iter().map(map_song).collect())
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
    fn request_url_preserves_base_query_and_fragment() {
        let cfg = SubsonicServerConfig {
            url: "https://music.example.com/navidrome/?tenant=one#section".into(),
            user: "alice".into(), token: "tok".into(), salt: "salt".into(), server_type: None,
        };
        let url = url::Url::parse(&build_rest_url(&cfg, "stream", &[("id", "track with spaces")]).unwrap()).unwrap();
        assert_eq!(url.path(), "/navidrome/rest/stream");
        let params: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(params.get("tenant").map(String::as_str), Some("one"));
        assert_eq!(params.get("id").map(String::as_str), Some("track with spaces"));
        assert_eq!(url.fragment(), Some("section"));
    }

    #[tokio::test]
    async fn fetches_artist_playlist_and_random_songs() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for (endpoint, payload) in [
                ("getArtist", r#"{"artist":{"id":"ar","name":"Artist","album":{"id":"al","name":"Album"}}}"#),
                ("getPlaylist", r#"{"playlist":{"id":"pl","name":"List","entry":[{"id":"one","title":"One"},{"id":"two","title":"Two"}]}}"#),
                ("getRandomSongs", r#"{"randomSongs":{"song":{"id":"random","title":"Random"}}}"#),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut buf = [0; 8192];
                let n = stream.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..n]);
                assert!(request.starts_with(&format!("GET /rest/{endpoint}?")));
                let expected = match endpoint { "getArtist" => "id=ar", "getPlaylist" => "id=pl", _ => "size=5" };
                assert!(request.lines().next().unwrap().contains(expected));
                let body = format!(r#"{{"subsonic-response":{{"status":"ok",{}}}}}"#, &payload[1..payload.len()-1]);
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            }
        });
        let cfg = SubsonicServerConfig { url: format!("http://{address}"), user: "u".into(), token: "t".into(), salt: "s".into(), server_type: None };
        let client = YtmClient::new(None).unwrap();
        let (artist, albums) = client.subsonic_artist(&cfg, "ar").await.unwrap();
        assert_eq!(artist.id, "ar");
        assert_eq!(albums[0].id, "al");
        let (playlist, songs) = client.subsonic_playlist(&cfg, "pl").await.unwrap();
        assert_eq!(playlist.id, "pl");
        assert_eq!(songs.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["subsonic:one", "subsonic:two"]);
        assert_eq!(client.subsonic_random_songs(&cfg, 5).await.unwrap()[0].id, "subsonic:random");
        server.join().unwrap();
    }

    #[test]
    fn parses_numeric_strings_in_server_responses() {
        let album = map_album(&serde_json::json!({"id":"a", "name":"Album", "songCount":"12", "year":"2024"}));
        assert_eq!(album.song_count, 12);
        assert_eq!(album.year, Some(2024));
        let artist = map_artist(&serde_json::json!({"id":"b", "name":"Artist", "albumCount":"3"}));
        assert_eq!(artist.album_count, 3);
        let playlist = map_playlist(&serde_json::json!({"id":"c", "name":"List", "songCount":"7"}));
        assert_eq!(playlist.song_count, 7);
        let song = map_song(&serde_json::json!({"id":"d", "title":"Song", "duration":"245"}));
        assert_eq!(song.duration_ms, Some(245_000));
        assert_eq!(song.duration_text.as_deref(), Some("4:05"));
        let error = parse_subsonic_response(r#"{"subsonic-response":{"status":"failed","error":{"code":"40"}}}"#).unwrap_err();
        assert!(error.to_string().contains("Wrong username or password"));
        let invalid = map_album(&serde_json::json!({"songCount":"-1", "year":"9999999999999"}));
        assert_eq!(invalid.song_count, 0);
        assert_eq!(invalid.year, None);
    }

    #[test]
    fn album_title_falls_back_when_name_is_null() {
        let album = map_album(&serde_json::json!({"id": "a", "name": null, "title": "Album title"}));
        assert_eq!(album.name, "Album title");
        let empty = map_album(&serde_json::json!({"name": "", "title": "Album title"}));
        assert_eq!(empty.name, "");
    }

    #[test]
    fn salt_encodes_random_bytes_and_propagates_rng_failure() {
        let salt = salt_from(|buffer| {
            buffer.copy_from_slice(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 255]);
            Ok(())
        }).unwrap();
        assert_eq!(salt, "000102030405060708090aff");
        assert!(salt_from(|_| Err(std::io::Error::other("rng unavailable"))).is_err());
    }

    #[test]
    fn operating_system_salts_are_hex_and_differ() {
        let first = generate_salt().unwrap();
        let second = generate_salt().unwrap();
        assert_eq!(first.len(), 24);
        assert!(first.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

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
