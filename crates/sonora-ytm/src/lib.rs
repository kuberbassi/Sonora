mod parse;
pub use self::parse::*;
#[cfg(test)]
use self::parse::{looks_like_duration, parse_lockup_view_model, parse_responsive_track};
pub mod audiobooks;
pub mod cipher;
pub mod comments;
pub mod covers;
pub mod crypto;
pub mod discovery_filter;
pub mod links;
pub mod lyrics;
pub mod podcasts;
pub mod reco;
pub mod releases;
pub mod social;
pub mod spotify_matcher;
pub mod stream;
pub use stream::{PoTokenBundle, apply_potoken_to_payload, attach_stream_po_token};
pub mod subsonic;
pub mod ytm_api;

use crypto::sapisid_hash_header;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sonora_model::{
    AccountProfile, BrowseChip, MoodGenreItem, SearchBundle, ShelfItem, Track, parse_duration_ms,
};
use std::collections::HashMap;
use std::sync::{Mutex as StdMutex, RwLock as StdRwLock};
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::{Mutex as AsyncMutex, RwLock};

pub(crate) const YTM_BROWSE_URL: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
const YTM_SEARCH_URL: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
pub(crate) const YTM_NEXT_URL: &str = "https://music.youtube.com/youtubei/v1/next?prettyPrint=false";
const YTM_ACCOUNT_MENU_URL: &str =
    "https://music.youtube.com/youtubei/v1/account/account_menu?prettyPrint=false";
pub(crate) const DEFAULT_WEB_REMIX_VERSION: &str = "1.20260401.01.00";
pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36";

#[derive(Debug, Error)]
pub enum YtmError {
    #[error("network request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("secure random source failed: {0}")]
    Random(#[source] std::io::Error),
    #[error("invalid response payload: {0}")]
    Parse(String),
    #[error("invalid spotify playlist reference: {0}")]
    InvalidSpotifyUrl(String),
}

pub type YtmResult<T> = Result<T, YtmError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfSection {
    pub title: String,
    pub items: Vec<ShelfItem>,
    #[serde(default)]
    pub more_browse_id: Option<String>,
    #[serde(default)]
    pub more_params: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowsePage {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub playlist_id: Option<String>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub subscriber_count: Option<String>,
    #[serde(default)]
    pub is_saved: bool,
    #[serde(default)]
    pub is_subscribed: bool,
    #[serde(default)]
    pub chips: Vec<BrowseChip>,
    #[serde(default)]
    pub moods: Vec<MoodGenreItem>,
    #[serde(default)]
    pub continuation: Option<String>,
    #[serde(default)]
    pub track_play_counts: std::collections::HashMap<String, String>,
    pub sections: Vec<ShelfSection>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotifyTrackItem {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub isrc: Option<String>,
    pub duration_ms: u64,
    pub uri: String,
    pub is_explicit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotifyPlaylist {
    pub id: String,
    pub title: String,
    pub cover_url: Option<String>,
    pub tracks: Vec<SpotifyTrackItem>,
    #[serde(default)]
    pub source_count: Option<usize>,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub folder_name: Option<String>,
    #[serde(default)]
    pub revision_id: Option<String>,
    #[serde(default)]
    pub is_owned: bool,
}

/// Upgrades low-resolution Google / YouTube thumbnail URLs (`w60-h60`, `s120`, `hqdefault`) to
/// sharp high-resolution cover URLs suitable for desktop retina and vibrant backdrop extraction.
pub fn upgrade_artwork_url(raw: &str, target_px: u32) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let px = target_px.clamp(180, 1200);

    if trimmed.contains("googleusercontent.com") || trimmed.contains("yt3.ggpht.com") {
        if let Some(eq_idx) = trimmed.rfind('=') {
            let suffix = &trimmed[eq_idx + 1..];
            if suffix.contains("-c-k-") || suffix.contains("-no-rj-mo") {
                if let Some(rest_idx) = suffix.find('-') {
                    let prefix = &trimmed[..eq_idx];
                    let tail = &suffix[rest_idx..];
                    return format!("{prefix}=s{px}{tail}");
                }
            } else if suffix.starts_with('w') || suffix.starts_with('s') {
                let prefix = &trimmed[..eq_idx];
                return if suffix.contains("-p-") {
                    format!("{prefix}=w{px}-h{px}-p-l90-rj")
                } else {
                    format!("{prefix}=w{px}-h{px}-l90-rj")
                };
            }
        }
        return trimmed.to_string();
    }

    if trimmed.contains("i.ytimg.com/vi/") {
        let base = trimmed.split('?').next().unwrap_or(trimmed);
        for low in ["/hqdefault.jpg", "/mqdefault.jpg", "/default.jpg"] {
            if base.ends_with(low) {
                return format!("{}/sddefault.jpg", &base[..base.len() - low.len()]);
            }
        }
        return base.to_string();
    }

    trimmed.to_string()
}

pub fn extract_spotify_playlist_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if let Some(rest) = trimmed.strip_prefix("spotify:playlist:") {
        let id = rest.split(':').next()?.trim();
        return (!id.is_empty()).then(|| id.to_string());
    }
    if let Ok(parsed) = url::Url::parse(trimmed) {
        let segments: Vec<&str> = parsed.path_segments()?.collect();
        if let Some(idx) = segments.iter().position(|&s| s == "playlist") {
            if let Some(id) = segments.get(idx + 1).filter(|s| !s.is_empty()) {
                return Some((*id).to_string());
            }
        }
    }
    if trimmed.len() >= 16 && trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(trimmed.to_string());
    }
    None
}

/// Parses Spotify's public embed HTML (`__NEXT_DATA__`) into playlist metadata and track list
/// without requiring paid Spotify Developer OAuth secrets or backend relay servers.
pub fn parse_spotify_embed_html(html: &str) -> YtmResult<SpotifyPlaylist> {
    let marker = "id=\"__NEXT_DATA__\"";
    let start_tag = html
        .find(marker)
        .ok_or_else(|| YtmError::Parse("missing __NEXT_DATA__ script tag".into()))?;
    let json_start = html[start_tag..]
        .find('>')
        .map(|off| start_tag + off + 1)
        .ok_or_else(|| YtmError::Parse("malformed __NEXT_DATA__ script tag".into()))?;
    let json_end = html[json_start..]
        .find("</script>")
        .map(|off| json_start + off)
        .ok_or_else(|| YtmError::Parse("unterminated __NEXT_DATA__ script tag".into()))?;

    let root: Value =
        serde_json::from_str(&html[json_start..json_end]).map_err(|e| YtmError::Parse(e.to_string()))?;
    let entity = root
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| YtmError::Parse("missing entity payload in Spotify embed".into()))?;

    let id = entity
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let title = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Spotify Playlist")
        .to_string();

    let cover_url = entity
        .pointer("/coverArt/sources/0/url")
        .and_then(Value::as_str)
        .or_else(|| {
            entity
                .pointer("/visualIdentity/image")
                .and_then(Value::as_array)
                .and_then(|arr| arr.last())
                .and_then(|v| v.get("url"))
                .and_then(Value::as_str)
        })
        .map(ToString::to_string);

    let tracks = entity
        .get("trackList")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    let t = item.get("title")?.as_str()?.trim().to_string();
                    let raw_artist = item.get("subtitle").and_then(Value::as_str).unwrap_or("");
                    let artist = raw_artist.replace('\u{00a0}', " ").trim().to_string();
                    let duration_ms = item.get("duration").and_then(Value::as_u64).unwrap_or(0);
                    let uri = item
                        .get("uri")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let is_explicit = item
                        .get("isExplicit")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    Some(SpotifyTrackItem {
                        title: t,
                        artist,
                        album: None,
                        isrc: None,
                        duration_ms,
                        uri,
                        is_explicit,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(SpotifyPlaylist {
        id,
        title,
        cover_url,
        tracks,
        source_count: None,
        owner_name: None,
        folder_name: None,
        revision_id: None,
        is_owned: false,
    })
}

pub struct YtmClient {
    http: Client,
    client_version: String,
    country_code: StdRwLock<String>,
    visitor_cache: RwLock<Option<(Instant, String)>>,
    pub(crate) session_cache: AsyncMutex<Option<ytm_api::CachedSessionScope>>,
    pub(crate) channel_override: StdRwLock<Option<ytm_api::ChannelSelection>>,
    pub(crate) sig_ts_cache: AsyncMutex<Option<(Instant, u32)>>,
    pub(crate) duration_cache: StdMutex<HashMap<String, u32>>,
    pub(crate) artist_hero_cache: StdMutex<HashMap<String, Option<covers::AppleArtistHero>>>,
    pub(crate) track_cover_cache: StdMutex<HashMap<String, Option<String>>>,
    pub(crate) last_working_client: StdMutex<Option<&'static str>>,
    pub(crate) cipher_player_key: StdMutex<Option<(Instant, String)>>,
    pub(crate) cipher_cache: StdMutex<cipher::CipherOpsCache>,
    pub(crate) js_prep: StdMutex<Option<stream::YtPrepFn>>,
    pub(crate) js_decipher: StdMutex<Option<stream::YtDecipherFn>>,
    pub(crate) spotify_bundle_cache: AsyncMutex<Option<social::CachedWebBundle>>,
    pub(crate) spotify_token_cache: AsyncMutex<Option<social::CachedSpotifyTokens>>,
    pub(crate) spotify_radio_cache: StdMutex<HashMap<String, (Instant, Vec<SpotifyTrackItem>)>>,
}

impl YtmClient {
    pub fn new(client_version: Option<String>) -> YtmResult<Self> {
        // Connect timeout only: global request timeout would abort long audio streams and lossless downloads.
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .pool_idle_timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self {
            http,
            client_version: client_version.unwrap_or_else(|| DEFAULT_WEB_REMIX_VERSION.to_string()),
            country_code: StdRwLock::new("US".to_string()),
            visitor_cache: RwLock::new(None),
            session_cache: AsyncMutex::new(None),
            channel_override: StdRwLock::new(None),
            sig_ts_cache: AsyncMutex::new(None),
            duration_cache: StdMutex::new(HashMap::new()),
            artist_hero_cache: StdMutex::new(HashMap::new()),
            track_cover_cache: StdMutex::new(HashMap::new()),
            last_working_client: StdMutex::new(None),
            cipher_player_key: StdMutex::new(None),
            cipher_cache: StdMutex::new(cipher::CipherOpsCache::default()),
            js_prep: StdMutex::new(None),
            js_decipher: StdMutex::new(None),
            spotify_bundle_cache: AsyncMutex::new(None),
            spotify_token_cache: AsyncMutex::new(None),
            spotify_radio_cache: StdMutex::new(HashMap::new()),
        })
    }

    pub fn set_js_bridge(&self, prep: stream::YtPrepFn, decipher: stream::YtDecipherFn) {
        if let Ok(mut g) = self.js_prep.lock() {
            *g = Some(prep);
        }
        if let Ok(mut g) = self.js_decipher.lock() {
            *g = Some(decipher);
        }
    }

    pub fn has_js_bridge(&self) -> bool {
        self.js_prep.lock().map(|g| g.is_some()).unwrap_or(false)
            && self.js_decipher.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn set_country_code(&self, gl: &str) {
        let clean = gl.trim().to_uppercase();
        if clean.len() == 2 && clean.chars().all(|c| c.is_ascii_alphabetic()) {
            if let Ok(mut g) = self.country_code.write() {
                *g = clean;
            }
        }
    }

    pub fn get_country_code(&self) -> String {
        self.country_code
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "US".to_string())
    }

    fn base_context(&self) -> Value {
        json!({
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": self.client_version,
                "hl": "en",
                "gl": self.get_country_code()
            }
        })
    }

    pub async fn warm_up(&self) {
        let _ = self.get_or_fetch_visitor_data().await;
    }

    pub(crate) async fn post_ytm(
        &self,
        url: &str,
        body: Value,
        cookie: Option<&str>,
    ) -> YtmResult<Value> {
        let scope = self.ensure_session_scope(cookie).await;
        let cver = if scope.client_version.is_empty() {
            &self.client_version
        } else {
            &scope.client_version
        };
        let mut req = self
            .http
            .post(url)
            .timeout(Duration::from_secs(12))
            .header("X-Origin", "https://music.youtube.com")
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", cver)
            .header("Content-Type", "application/json")
            .json(&body);
        if let Some(ref vd) = scope.visitor_data {
            req = req.header("X-Goog-Visitor-Id", vd);
        }
        if let Some(c) = cookie.filter(|s| !s.trim().is_empty()) {
            req = req
                .header("Cookie", c)
                .header("X-Goog-AuthUser", &scope.auth_user);
            if let Some(ref pid) = scope.page_id {
                req = req.header("X-Goog-PageId", pid);
            }
            if let Some(auth) = sapisid_hash_header(c, "https://music.youtube.com") {
                req = req.header("Authorization", auth);
            }
        }
        let resp = req.send().await?.error_for_status()?;
        Ok(resp.json::<Value>().await?)
    }

    pub async fn browse(&self, browse_id: &str, cookie: Option<&str>) -> YtmResult<BrowsePage> {
        self.browse_with_params(browse_id, None, cookie).await
    }

    pub async fn fetch_history(&self, cookie: &str) -> YtmResult<Vec<Track>> {
        let page = self.browse("FEmusic_history", Some(cookie)).await?;
        Ok(page.tracks)
    }

    pub async fn fetch_account_profile(&self, cookie: &str) -> YtmResult<Option<AccountProfile>> {
        if cookie.trim().is_empty() {
            return Ok(None);
        }
        let payload = json!({
            "context": self.scoped_context(cookie).await,
            "deviceTheme": "DEVICE_THEME_SUPPORTED",
            "userInterfaceTheme": "USER_INTERFACE_THEME_DARK"
        });
        let raw = self.post_ytm(YTM_ACCOUNT_MENU_URL, payload, Some(cookie)).await?;
        Ok(parse_account_profile(&raw))
    }

    pub async fn search_songs(&self, query: &str, cookie: Option<&str>) -> YtmResult<Vec<Track>> {
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "query": query,
            "params": "EgWKAQIIAWoMEAMQBBAJEAoQBRAV"
        });
        let raw = self.post_ytm(YTM_SEARCH_URL, payload, cookie).await?;
        let mut tracks = parse_search_tracks(&raw, 544);
        let q_low = query.to_lowercase();
        let noise_tags = ["slowed", "reverb", "8d audio", "nightcore", "sped up", "reaction", "ringtone", "teaser"];
        tracks.sort_by_key(|t| {
            let tl = t.title.to_lowercase();
            let has_noise = noise_tags.iter().any(|k| tl.contains(k) && !q_low.contains(k));
            let has_album = t.album_id.is_some();
            if has_noise { 2u8 } else if !has_album { 1u8 } else { 0u8 }
        });
        Ok(tracks)
    }

    /// Searches across All (Top Result), Songs, Videos, Albums, Artists, and Playlists in parallel.
    pub async fn search_all(&self, query: &str, cookie: Option<&str>) -> YtmResult<SearchBundle> {
        let top_fut = self.search_top_card(query, cookie);
        let songs_fut = self.search_songs(query, cookie);
        let videos_fut = self.search_tracks_with_params(query, "EgWKAQIQAWoMEAMQBBAJEAoQBRAV", cookie);
        let albums_fut = self.search_shelf(query, "EgWKAQIYAWoMEAMQBBAJEAoQBRAV", cookie);
        let artists_fut = self.search_shelf(query, "EgWKAQIgAWoMEAMQBBAJEAoQBRAV", cookie);
        let playlists_fut = self.search_shelf(query, "EgWKAQIoAWoMEAMQBBAJEAoQBRAV", cookie);
        let (top_res, songs, videos, albums, artists, playlists) = tokio::join!(
            top_fut,
            songs_fut,
            videos_fut,
            albums_fut,
            artists_fut,
            playlists_fut
        );
        let (top_track, top_item) = top_res.unwrap_or((None, None));
        let top_track = top_track.filter(|t| !discovery_filter::hide(&t.title, &t.artist, t.is_video));
        let top_item = top_item.filter(|item| item.video_id.is_none() || !discovery_filter::hide(&item.title, &item.subtitle, item.is_video));
        let mut videos_list = videos.unwrap_or_default();
        for v in &mut videos_list {
            v.is_video = true;
            if v.queue_source.is_none() {
                v.queue_source = Some("video".to_string());
            }
        }
        videos_list.retain(|v| !discovery_filter::hide(&v.title, &v.artist, true));
        Ok(SearchBundle {
            songs: songs.unwrap_or_default().into_iter().filter(|t| !discovery_filter::hide(&t.title, &t.artist, t.is_video)).collect(),
            videos: videos_list,
            albums: albums.unwrap_or_default(),
            artists: artists.unwrap_or_default(),
            playlists: playlists.unwrap_or_default(),
            top_track,
            top_item,
        })
    }

    async fn search_top_card(
        &self,
        query: &str,
        cookie: Option<&str>,
    ) -> YtmResult<(Option<Track>, Option<ShelfItem>)> {
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "query": query,
        });
        let raw = self.post_ytm(YTM_SEARCH_URL, payload, cookie).await?;
        Ok(parse_top_card_shelf(&raw, 544))
    }

    pub(crate) async fn search_tracks_with_params(
        &self,
        query: &str,
        params: &str,
        cookie: Option<&str>,
    ) -> YtmResult<Vec<Track>> {
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "query": query,
            "params": params
        });
        let raw = self.post_ytm(YTM_SEARCH_URL, payload, cookie).await?;
        Ok(parse_search_tracks(&raw, 544))
    }

    async fn search_shelf(
        &self,
        query: &str,
        params: &str,
        cookie: Option<&str>,
    ) -> YtmResult<Vec<ShelfItem>> {
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "query": query,
            "params": params
        });
        let raw = self.post_ytm(YTM_SEARCH_URL, payload, cookie).await?;
        Ok(parse_search_shelf_items(&raw, 544))
    }

    /// Resolves an exact or closest matching YouTube Music artist card (`UC...`) by name
    /// so clicking a secondary or featured artist in multi-artist lines never picks a random uploader.
    pub async fn resolve_artist_by_name(
        &self,
        artist_name: &str,
        cookie: Option<&str>,
    ) -> YtmResult<Option<ShelfItem>> {
        let clean = artist_name.trim();
        if clean.is_empty() {
            return Ok(None);
        }
        let (artists_res, top_res) = tokio::join!(
            self.search_shelf(clean, "EgWKAQIgAWoMEAMQBBAJEAoQBRAV", cookie),
            self.search_top_card(clean, cookie)
        );
        let mut candidates = artists_res.unwrap_or_default();
        if let Ok((_, Some(top_item))) = top_res {
            if top_item.browse_id.as_deref().is_some_and(|b| b.starts_with("UC")) {
                candidates.insert(0, top_item);
            }
        }
        Ok(pick_best_artist_match(clean, candidates))
    }

    pub fn http_client(&self) -> &Client {
        &self.http
    }

    pub async fn next_up(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
        cookie: Option<&str>,
    ) -> YtmResult<Vec<Track>> {
        let mut payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "videoId": video_id,
            "isAudioOnly": true,
        });
        if let Some(pid) = playlist_id.filter(|s| !s.trim().is_empty()) {
            payload["playlistId"] = Value::String(pid.to_string());
        } else {
            payload["playlistId"] = Value::String(format!("RDAMVM{video_id}"));
        }
        let raw = self.post_ytm(YTM_NEXT_URL, payload, cookie).await?;
        Ok(parse_next_tracks(&raw, 544))
    }

    pub async fn fetch_spotify_playlist(&self, url_or_id: &str) -> YtmResult<SpotifyPlaylist> {
        self.fetch_spotify_playlist_smart(url_or_id, None).await
    }
}

pub(crate) fn filter_discovery(page: &mut BrowsePage) {
    for sec in &mut page.sections {
        sec.items.retain(|i| i.video_id.is_none() || !discovery_filter::hide(&i.title, &i.subtitle, i.is_video));
    }
    page.sections.retain(|s| !s.items.is_empty() || s.more_browse_id.is_some());
}

#[cfg(test)]
mod tests;
