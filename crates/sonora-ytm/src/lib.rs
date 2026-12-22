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

pub fn parse_account_profile(root: &Value) -> Option<AccountProfile> {
    fn find_header(node: &Value) -> Option<&Value> {
        match node {
            Value::Object(map) => {
                if let Some(hdr) = map.get("activeAccountHeaderRenderer") {
                    return Some(hdr);
                }
                map.values().find_map(find_header)
            }
            Value::Array(arr) => arr.iter().find_map(find_header),
            _ => None,
        }
    }

    let hdr = find_header(root)?;
    let name = hdr
        .get("accountName")
        .and_then(runs_text)
        .filter(|s| !s.trim().is_empty())?;
    let handle = hdr
        .get("channelHandle")
        .and_then(runs_text)
        .or_else(|| hdr.get("email").and_then(runs_text))
        .unwrap_or_default();
    let avatar_url = extract_best_thumbnail(hdr.pointer("/accountPhoto/thumbnails"), 256);
    Some(AccountProfile {
        name,
        handle,
        avatar_url,
    })
}

#[derive(Debug, Clone, Default)]
struct PageCredit {
    artist_name: Option<String>,
    artist_id: Option<String>,
    album_name: Option<String>,
    album_id: Option<String>,
    cover_url: Option<String>,
}

fn extract_row_playlist_id(row: &Value) -> Option<String> {
    let direct = row
        .pointer("/navigationEndpoint/watchEndpoint/playlistId")
        .or_else(|| row.pointer("/navigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/playlistId"))
        .or_else(|| row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/playlistId"))
        .or_else(|| row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(pid) = direct {
        return Some(pid.to_string());
    }
    if let Some(items) = row.pointer("/menu/menuRenderer/items").and_then(Value::as_array) {
        for item in items {
            let nav = item
                .pointer("/menuNavigationItemRenderer/navigationEndpoint")
                .or_else(|| item.pointer("/menuServiceItemRenderer/serviceEndpoint"));
            if let Some(pid) = nav
                .and_then(|n| {
                    n.pointer("/watchEndpoint/playlistId")
                        .or_else(|| n.pointer("/watchPlaylistEndpoint/playlistId"))
                })
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(pid.to_string());
            }
        }
    }
    None
}

pub fn parse_browse_page(root: &Value, cover_px: u32) -> BrowsePage {
    let responsive_hdr = root.pointer(
        "/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer",
    );
    let immersive_hdr = root.pointer("/header/musicImmersiveHeaderRenderer");
    let detail_hdr = root.pointer("/header/musicDetailHeaderRenderer");
    let visual_hdr = root.pointer("/header/musicVisualHeaderRenderer");

    let title = detail_hdr
        .and_then(|h| h.get("title"))
        .or_else(|| immersive_hdr.and_then(|h| h.get("title")))
        .or_else(|| visual_hdr.and_then(|h| h.get("title")))
        .or_else(|| responsive_hdr.and_then(|h| h.get("title")))
        .and_then(runs_text);

    let subtitle = detail_hdr
        .and_then(|h| h.get("subtitle"))
        .or_else(|| detail_hdr.and_then(|h| h.get("description")))
        .or_else(|| immersive_hdr.and_then(|h| h.get("description")))
        .or_else(|| responsive_hdr.and_then(|h| h.get("subtitle")))
        .or_else(|| responsive_hdr.and_then(|h| h.get("straplineTextOne")))
        .and_then(runs_text);

    let header_thumb = extract_best_thumbnail(
        detail_hdr.and_then(|h| h.pointer("/thumbnail/croppedSquareThumbnailRenderer/thumbnail/thumbnails")),
        cover_px.max(720),
    )
    .or_else(|| {
        extract_best_thumbnail(
            immersive_hdr.and_then(|h| h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        extract_best_thumbnail(
            visual_hdr.and_then(|h| h.pointer("/foregroundThumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        extract_best_thumbnail(
            visual_hdr.and_then(|h| h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        responsive_hdr.and_then(|h| {
            extract_best_thumbnail(
                h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
                cover_px.max(720),
            )
            .or_else(|| {
                extract_best_thumbnail(
                    h.pointer("/thumbnail/croppedSquareThumbnailRenderer/thumbnail/thumbnails"),
                    cover_px.max(720),
                )
            })
        })
    });

    // Extract album/artist header fallback credit so album tracks share the official square album cover
    // instead of video frame thumbnails and never miss artist/album links
    let mut fallback = PageCredit::default();
    let hdr_browse_id = root
        .pointer("/responseContext/serviceTrackingParams/0/params")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .find(|p| p.get("key").and_then(Value::as_str) == Some("browse_id"))
                .and_then(|p| p.get("value"))
                .and_then(Value::as_str)
        });
    let subtitle_low = subtitle.as_deref().unwrap_or("").to_lowercase();
    let looks_like_album_sub = subtitle_low.starts_with("album")
        || subtitle_low.starts_with("ep")
        || subtitle_low.starts_with("single")
        || subtitle_low.contains("• album")
        || subtitle_low.contains("• ep")
        || subtitle_low.contains("• single");
    let is_album_page = hdr_browse_id.is_some_and(|b| b.starts_with("MPREb_"))
        || (detail_hdr.is_some() && looks_like_album_sub)
        || (responsive_hdr.is_some() && looks_like_album_sub);

    if let Some(bid) = hdr_browse_id {
        if bid.starts_with("MPREb_") {
            fallback.album_id = Some(bid.to_string());
            fallback.album_name = title.clone();
        } else if bid.starts_with("UC") {
            fallback.artist_id = Some(bid.to_string());
            fallback.artist_name = title.clone();
        }
    }
    if is_album_page {
        fallback.cover_url = header_thumb.clone();
    }
    for hdr in [detail_hdr, responsive_hdr].into_iter().flatten() {
        for key in ["subtitle", "straplineTextOne", "secondSubtitle"] {
            if let Some(txt) = hdr.get(key) {
                let (a_name, a_id, _, _) = extract_credits(txt);
                if !a_name.is_empty() && fallback.artist_name.is_none() {
                    fallback.artist_name = Some(a_name);
                }
                if a_id.is_some() && fallback.artist_id.is_none() {
                    fallback.artist_id = a_id;
                }
            }
        }
    }

    let sub_btn = immersive_hdr
        .and_then(|h| h.pointer("/subscriptionButton/subscribeButtonRenderer"))
        .or_else(|| visual_hdr.and_then(|h| h.pointer("/subscriptionButton/subscribeButtonRenderer")));
    let channel_id = sub_btn
        .and_then(|b| b.get("channelId"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .or_else(|| hdr_browse_id.filter(|b| b.starts_with("UC")).map(ToString::to_string));
    let is_subscribed = sub_btn
        .and_then(|b| b.get("subscribed"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let subscriber_count = sub_btn
        .and_then(|b| {
            b.get("subscriberCountText")
                .or_else(|| b.get("longSubscriberCountText"))
                .or_else(|| b.get("shortSubscriberCountText"))
        })
        .and_then(runs_text);

    let (playlist_id, is_saved) = extract_header_playlist_state(root);

    let mut chips = Vec::new();
    let mut moods = Vec::new();
    let mut sections = Vec::new();
    let mut tracks = Vec::new();

    collect_chips(root, &mut chips);

    if let Some(tabs) = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs")
        .and_then(Value::as_array)
        .or_else(|| {
            root.pointer("/contents/twoColumnBrowseResultsRenderer/secondaryContents/sectionListRenderer/contents")
                .and_then(Value::as_array)
        })
    {
        for node in tabs {
            collect_section_nodes(node, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
        }
    }

    if let Some(primary) = root
        .pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for node in primary {
            collect_section_nodes(node, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
        }
    }

    // Also parse continuation payloads (`musicPlaylistShelfContinuation`, `sectionListContinuation`, etc.)
    if let Some(cont) = root.get("continuationContents") {
        collect_section_nodes(cont, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
        if let Some(arr) = cont
            .pointer("/musicPlaylistShelfContinuation/contents")
            .or_else(|| cont.pointer("/musicShelfContinuation/contents"))
            .and_then(Value::as_array)
        {
            for entry in arr {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(t) = parse_responsive_track(row, cover_px, Some(&fallback)) {
                        tracks.push(t);
                    }
                }
            }
        }
        if let Some(list) = cont
            .pointer("/sectionListContinuation/contents")
            .and_then(Value::as_array)
        {
            for node in list {
                collect_section_nodes(node, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
            }
        }
        if let Some(arr) = cont.pointer("/gridContinuation/items").and_then(Value::as_array) {
            let mut items = Vec::new();
            for entry in arr {
                if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(it) = parse_two_row_item(two_row, cover_px) {
                        items.push(it);
                    }
                }
            }
            if !items.is_empty() {
                sections.push(ShelfSection {
                    title: String::new(),
                    items,
                    more_browse_id: None,
                    more_params: None,
                });
            }
        }
    }

    let thumbnail_url = header_thumb.or_else(|| {
        tracks
            .iter()
            .find_map(|t| t.thumbnail_url.clone())
            .or_else(|| {
                sections
                    .iter()
                    .flat_map(|s| s.items.iter())
                    .find_map(|i| i.thumbnail_url.clone())
            })
    });

    if !tracks.is_empty() {
        sections.retain(|s| {
            let low = s.title.trim().to_lowercase();
            !(low == "top songs" || low == "songs")
        });
    }

    let continuation = find_continuation_token(root);
    let mut track_play_counts = std::collections::HashMap::new();
    collect_play_counts(root, &mut track_play_counts);

    BrowsePage {
        title,
        subtitle,
        thumbnail_url,
        playlist_id,
        channel_id,
        subscriber_count,
        is_saved,
        is_subscribed,
        chips,
        moods,
        continuation,
        track_play_counts,
        sections,
        tracks,
    }
}

fn extract_row_play_count(row: &Value) -> Option<String> {
    let cols = row.get("flexColumns").and_then(Value::as_array)?;
    for col in cols.iter().skip(1) {
        let Some(runs) = col
            .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(Value::as_array)
        else {
            continue;
        };
        for run in runs {
            let Some(txt) = run.get("text").and_then(Value::as_str) else {
                continue;
            };
            for seg in txt.split(['•', '·']) {
                let s = seg.trim();
                let low = s.to_lowercase();
                if (low.ends_with(" plays") || low.ends_with(" play") || low.ends_with(" views"))
                    && low.chars().next().is_some_and(|c| c.is_ascii_digit())
                {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

fn collect_play_counts(node: &Value, out: &mut std::collections::HashMap<String, String>) {
    match node {
        Value::Object(map) => {
            if let Some(row) = map.get("musicResponsiveListItemRenderer") {
                let vid = row
                    .pointer("/playlistItemData/videoId")
                    .and_then(Value::as_str)
                    .or_else(|| {
                        row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                            .and_then(Value::as_str)
                    })
                    .or_else(|| {
                        row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
                            .and_then(Value::as_str)
                    });
                if let (Some(id), Some(count)) = (vid, extract_row_play_count(row)) {
                    out.entry(id.to_string()).or_insert(count);
                }
            }
            for v in map.values() {
                collect_play_counts(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_play_counts(v, out);
            }
        }
        _ => {}
    }
}

fn extract_header_playlist_state(node: &Value) -> (Option<String>, bool) {
    fn walk(v: &Value) -> Option<(Option<String>, bool)> {
        match v {
            Value::Object(map) => {
                if let Some(like_btn) = map.get("likeButtonRenderer") {
                    let pid = like_btn
                        .pointer("/target/playlistId")
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                    let saved = like_btn
                        .get("likeStatus")
                        .and_then(Value::as_str)
                        == Some("LIKE");
                    if pid.is_some() {
                        return Some((pid, saved));
                    }
                }
                if let Some(toggle) = map.get("toggleButtonRenderer") {
                    let toggled = toggle.get("isToggled").and_then(Value::as_bool).unwrap_or(false);
                    let pid = toggle
                        .pointer("/defaultServiceEndpoint/likeEndpoint/target/playlistId")
                        .or_else(|| toggle.pointer("/toggledServiceEndpoint/likeEndpoint/target/playlistId"))
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                    if pid.is_some() {
                        return Some((pid, toggled));
                    }
                }
                for child in map.values() {
                    if let Some(found) = walk(child) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk),
            _ => None,
        }
    }
    walk(node).unwrap_or((None, false))
}

fn collect_chips(node: &Value, out: &mut Vec<BrowseChip>) {
    match node {
        Value::Object(map) => {
            if let Some(chip) = map.get("chipCloudChipRenderer") {
                if let Some(label) = chip.get("text").and_then(runs_text) {
                    if let Some(ep) = chip.pointer("/navigationEndpoint/browseEndpoint") {
                        if let Some(browse_id) = ep.get("browseId").and_then(Value::as_str) {
                            let params = ep.get("params").and_then(Value::as_str).map(ToString::to_string);
                            let selected = chip.get("isSelected").and_then(Value::as_bool).unwrap_or(false);
                            if !out.iter().any(|c| c.label == label) {
                                out.push(BrowseChip {
                                    label,
                                    browse_id: browse_id.to_string(),
                                    params,
                                    selected,
                                });
                            }
                        }
                    }
                }
            }
            for child in map.values() {
                collect_chips(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_chips(child, out);
            }
        }
        _ => {}
    }
}

fn find_continuation_token(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(tok) = node
                .pointer("/continuationItemRenderer/continuationEndpoint/continuationCommand/token")
                .or_else(|| node.pointer("/nextContinuationData/continuation"))
                .and_then(Value::as_str)
            {
                return Some(tok.to_string());
            }
            for child in map.values() {
                if let Some(found) = find_continuation_token(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_continuation_token),
        _ => None,
    }
}

fn collect_section_nodes(
    node: &Value,
    cover_px: u32,
    fallback: &PageCredit,
    sections: &mut Vec<ShelfSection>,
    tracks: &mut Vec<Track>,
    moods: &mut Vec<MoodGenreItem>,
) {
    if let Some(section_contents) = node
        .pointer("/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for child in section_contents {
            collect_section_nodes(child, cover_px, fallback, sections, tracks, moods);
        }
        return;
    }

    if let Some(grid) = node.get("gridRenderer") {
        let heading = grid
            .pointer("/header/gridHeaderRenderer/title")
            .and_then(runs_text)
            .unwrap_or_default();
        let mut items = Vec::new();
        if let Some(arr) = grid.get("items").and_then(Value::as_array) {
            for entry in arr {
                if let Some(nav) = entry.get("musicNavigationButtonRenderer") {
                    let label = nav.get("buttonText").and_then(runs_text).unwrap_or_default();
                    let ep = nav
                        .pointer("/clickCommand/browseEndpoint")
                        .or_else(|| nav.pointer("/navigationEndpoint/browseEndpoint"));
                    if let Some(bid) = ep.and_then(|e| e.get("browseId")).and_then(Value::as_str) {
                        let params = ep.and_then(|e| e.get("params")).and_then(Value::as_str).map(ToString::to_string);
                        let stripe = nav
                            .pointer("/solid/leftStripeColor")
                            .and_then(Value::as_u64)
                            .map(|c| c as u32);
                        if !label.is_empty() {
                            moods.push(MoodGenreItem {
                                label,
                                browse_id: bid.to_string(),
                                params,
                                color_stripe: stripe,
                            });
                        }
                    }
                } else if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two_row, cover_px) {
                        items.push(item);
                    }
                } else if let Some(lockup) = entry.get("lockupViewModel") {
                    if let Some(item) = parse_lockup_view_model(lockup, cover_px) {
                        items.push(item);
                    }
                }
            }
        }
        if !items.is_empty() {
            sections.push(ShelfSection {
                title: heading,
                items,
                more_browse_id: None,
                more_params: None,
            });
        }
    }

    if let Some(carousel) = node.get("musicCarouselShelfRenderer") {
        let hdr = carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer");
        let heading = hdr.and_then(|h| h.get("title")).and_then(runs_text).unwrap_or_default();
        let more_ep = hdr.and_then(|h| {
            h.pointer("/moreContentButton/buttonRenderer/navigationEndpoint/browseEndpoint")
                .or_else(|| h.pointer("/title/runs/0/navigationEndpoint/browseEndpoint"))
        });
        let more_browse_id = more_ep
            .and_then(|e| e.get("browseId"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let more_params = more_ep
            .and_then(|e| e.get("params"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let mut items = Vec::new();
        if let Some(contents) = carousel.get("contents").and_then(Value::as_array) {
            for entry in contents {
                    if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two_row, cover_px) {
                        items.push(item);
                    }
                } else if let Some(lockup) = entry.get("lockupViewModel") {
                    if let Some(item) = parse_lockup_view_model(lockup, cover_px) {
                        items.push(item);
                    }
                } else if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(mut t) = parse_responsive_track(row, cover_px, Some(fallback)) {
                        if heading.to_lowercase().contains("video") && t.album_id.is_none() {
                            t.is_video = true;
                            if t.queue_source.is_none() {
                                t.queue_source = Some("video".to_string());
                            }
                        }
                        let is_vid = t.is_video;
                        let mut row_playlist_id = extract_row_playlist_id(row);
                        if row_playlist_id.is_none() && heading.to_lowercase().contains("mix") {
                            row_playlist_id = Some(format!("RDAMVM{}", t.id));
                        }
                        tracks.push(t.clone());
                        items.push(ShelfItem {
                            title: t.title,
                            subtitle: t.artist,
                            thumbnail_url: t.thumbnail_url,
                            video_id: Some(t.id),
                            browse_id: t.artist_id,
                            is_explicit: t.is_explicit,
                            params: None,
                            playlist_id: row_playlist_id,
                            is_artist: false,
                            is_video: is_vid,
                        });
                    } else if let Some(item) = parse_responsive_browse_item(row, cover_px) {
                        items.push(item);
                    }
                }
            }
        }
        if !items.is_empty() {
            sections.push(ShelfSection {
                title: heading,
                items,
                more_browse_id,
                more_params,
            });
        }
    }

    if let Some(shelf) = node.get("musicShelfRenderer") {
        let heading = shelf.get("title").and_then(runs_text).unwrap_or_default();
        let more_ep = shelf.pointer("/bottomEndpoint/browseEndpoint");
        let more_browse_id = more_ep
            .and_then(|e| e.get("browseId"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let more_params = more_ep
            .and_then(|e| e.get("params"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let mut items = Vec::new();
        if let Some(contents) = shelf.get("contents").and_then(Value::as_array) {
            for entry in contents {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(mut t) = parse_responsive_track(row, cover_px, Some(fallback)) {
                        if heading.to_lowercase().contains("video") && t.album_id.is_none() {
                            t.is_video = true;
                            if t.queue_source.is_none() {
                                t.queue_source = Some("video".to_string());
                            }
                        }
                        let is_vid = t.is_video;
                        let mut row_playlist_id = extract_row_playlist_id(row);
                        if row_playlist_id.is_none() && heading.to_lowercase().contains("mix") {
                            row_playlist_id = Some(format!("RDAMVM{}", t.id));
                        }
                        tracks.push(t.clone());
                        items.push(ShelfItem {
                            title: t.title,
                            subtitle: t.artist,
                            thumbnail_url: t.thumbnail_url,
                            video_id: Some(t.id),
                            browse_id: t.artist_id,
                            is_explicit: t.is_explicit,
                            params: None,
                            playlist_id: row_playlist_id,
                            is_artist: false,
                            is_video: is_vid,
                        });
                    } else if let Some(item) = parse_responsive_browse_item(row, cover_px) {
                        items.push(item);
                    }
                }
            }
        }
        if !items.is_empty() {
            sections.push(ShelfSection {
                title: heading,
                items,
                more_browse_id,
                more_params,
            });
        }
    }

    if let Some(ps) = node.get("musicPlaylistShelfRenderer") {
        if let Some(contents) = ps.get("contents").and_then(Value::as_array) {
            for entry in contents {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(t) = parse_responsive_track(row, cover_px, Some(fallback)) {
                        tracks.push(t);
                    }
                }
            }
        }
    }
}

pub fn parse_top_card_shelf(root: &Value, cover_px: u32) -> (Option<Track>, Option<ShelfItem>) {
    fn find_card(node: &Value) -> Option<&Value> {
        match node {
            Value::Object(map) => {
                if let Some(c) = map.get("musicCardShelfRenderer") {
                    return Some(c);
                }
                map.values().find_map(find_card)
            }
            Value::Array(arr) => arr.iter().find_map(find_card),
            _ => None,
        }
    }
    let Some(card) = find_card(root) else {
        return (None, None);
    };
    let title = match card.get("title").and_then(runs_text) {
        Some(t) => t,
        None => return (None, None),
    };
    let subtitle_val = card.get("subtitle");
    let subtitle = subtitle_val.and_then(runs_text).unwrap_or_default();
    let thumb = extract_best_thumbnail(
        card.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    );

    if let Some(vid) = card.pointer("/onTap/watchEndpoint/videoId").and_then(Value::as_str) {
        let (artist, artist_id, album_name, album_id) =
            subtitle_val.map(extract_credits).unwrap_or_default();
        let duration_text = subtitle_val.and_then(|s| extract_duration_from_runs(s.get("runs")));
        let duration_ms = duration_text.as_deref().and_then(parse_duration_ms);
        let mvt = extract_music_video_type(card);
        let is_video = music_video_type_is_video(mvt, album_id.as_deref());
        let track = Track {
            id: vid.to_string(),
            title,
            artist,
            artist_id,
            album_name,
            album_id,
            duration_ms,
            duration_text,
            thumbnail_url: thumb,
            is_explicit: has_explicit_badge(card.get("subtitleBadges")),
            queue_source: is_video.then(|| "video".to_string()),
            is_video,
        };
        return (Some(track), None);
    }

    if let Some(ep) = card.pointer("/onTap/browseEndpoint") {
        if let Some(browse_id) = ep.get("browseId").and_then(Value::as_str) {
            let params = ep.get("params").and_then(Value::as_str).map(ToString::to_string);
            let item = ShelfItem {
                title,
                subtitle,
                thumbnail_url: thumb,
                video_id: None,
                browse_id: Some(browse_id.to_string()),
                is_explicit: has_explicit_badge(card.get("subtitleBadges")),
                params,
                playlist_id: None,
                is_artist: ep
                    .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
                    .and_then(Value::as_str)
                    == Some("MUSIC_PAGE_TYPE_ARTIST")
                    || browse_id.starts_with("UC"),
                is_video: false,
            };
            return (None, Some(item));
        }
    }

    (None, None)
}

pub fn parse_search_tracks(root: &Value, cover_px: u32) -> Vec<Track> {
    let mut tracks = Vec::new();
    let Some(tabs) = root
        .pointer("/contents/tabbedSearchResultsRenderer/tabs")
        .and_then(Value::as_array)
    else {
        return tracks;
    };
    for tab in tabs {
        if let Some(contents) = tab
            .pointer("/tabRenderer/content/sectionListRenderer/contents")
            .and_then(Value::as_array)
        {
            for sec in contents {
                if let Some(rows) = sec.pointer("/musicShelfRenderer/contents").and_then(Value::as_array) {
                    for entry in rows {
                        if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                            if let Some(t) = parse_responsive_track(row, cover_px, None) {
                                tracks.push(t);
                            }
                        }
                    }
                }
            }
        }
    }
    tracks
}

pub fn parse_search_shelf_items(root: &Value, cover_px: u32) -> Vec<ShelfItem> {
    let mut items = Vec::new();
    let Some(tabs) = root
        .pointer("/contents/tabbedSearchResultsRenderer/tabs")
        .and_then(Value::as_array)
    else {
        return items;
    };
    for tab in tabs {
        if let Some(contents) = tab
            .pointer("/tabRenderer/content/sectionListRenderer/contents")
            .and_then(Value::as_array)
        {
            for sec in contents {
                if let Some(rows) = sec.pointer("/musicShelfRenderer/contents").and_then(Value::as_array) {
                    for entry in rows {
                        if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                            if let Some(item) = parse_responsive_browse_item(row, cover_px) {
                                items.push(item);
                            }
                        } else if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                            if let Some(item) = parse_two_row_item(two_row, cover_px) {
                                items.push(item);
                            }
                        } else if let Some(lockup) = entry.get("lockupViewModel") {
                            if let Some(item) = parse_lockup_view_model(lockup, cover_px) {
                                items.push(item);
                            }
                        }
                    }
                }
            }
        }
    }
    items
}

pub fn parse_next_tracks(root: &Value, cover_px: u32) -> Vec<Track> {
    let mut tracks = Vec::new();
    let Some(contents) = root
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/contents")
        .and_then(Value::as_array)
    else {
        return tracks;
    };
    for entry in contents {
        let item = if let Some(direct) = entry.get("playlistPanelVideoRenderer") {
            direct
        } else if let Some(wrapper) = entry.get("playlistPanelVideoWrapperRenderer") {
            let primary = wrapper.pointer("/primaryRenderer/playlistPanelVideoRenderer");
            let alt = wrapper.pointer("/counterpart/0/counterpartRenderer/playlistPanelVideoRenderer");
            let pick_alt = primary.is_some_and(panel_item_looks_like_video)
                && alt.is_some_and(|a| !panel_item_looks_like_video(a));
            match if pick_alt { alt } else { primary.or(alt) } {
                Some(chosen) => chosen,
                None => continue,
            }
        } else {
            continue;
        };

        let Some(video_id) = item.get("videoId").and_then(Value::as_str) else {
            continue;
        };
        let title = item.get("title").and_then(runs_text).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let (artist, artist_id, album_name, album_id) = item
            .get("longBylineText")
            .or_else(|| item.get("shortBylineText"))
            .map(extract_credits)
            .unwrap_or_default();
        let duration_text = item
            .get("lengthText")
            .and_then(runs_text)
            .filter(|s| looks_like_duration(s.trim()))
            .map(|s| s.trim().to_string())
            .or_else(|| {
                item.pointer("/lengthText/accessibility/accessibilityData/label")
                    .and_then(Value::as_str)
                    .and_then(parse_accessibility_duration)
            })
            .or_else(|| {
                item.pointer("/navigationEndpoint/watchEndpoint/accessibility/accessibilityData/label")
                    .and_then(Value::as_str)
                    .and_then(parse_accessibility_duration)
            });
        let duration_ms = duration_text.as_deref().and_then(parse_duration_ms);
        let thumbnail_url = extract_best_thumbnail(item.pointer("/thumbnail/thumbnails"), cover_px)
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
        let is_explicit = has_explicit_badge(item.get("badges"));
        let is_video = music_video_type_is_video(extract_music_video_type(item), album_id.as_deref());
        tracks.push(Track {
            id: video_id.to_string(),
            title,
            artist,
            artist_id,
            album_name,
            album_id,
            duration_ms,
            duration_text,
            thumbnail_url,
            is_explicit,
            queue_source: is_video.then(|| "video".to_string()),
            is_video,
        });
    }
    tracks
}

fn panel_item_looks_like_video(item: &Value) -> bool {
    let mvt = item
        .pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .and_then(Value::as_str)
        .unwrap_or("");
    if mvt == "MUSIC_VIDEO_TYPE_OMV" {
        return true;
    }
    if mvt == "MUSIC_VIDEO_TYPE_ATV" {
        return false;
    }
    item.get("longBylineText")
        .and_then(runs_text)
        .is_some_and(|s| s.to_lowercase().contains("views"))
}

/// Extracts an Official Music Video (`MUSIC_VIDEO_TYPE_OMV`) counterpart ID for `video_id`
/// from a `/youtubei/v1/next` response when an audio art track (`ATV`) links to one.
pub fn parse_music_video_counterpart(root: &Value, video_id: &str) -> Option<String> {
    let contents = root
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/contents")
        .and_then(Value::as_array)?;
    for entry in contents {
        let Some(wrapper) = entry.get("playlistPanelVideoWrapperRenderer") else {
            continue;
        };
        let primary = wrapper.pointer("/primaryRenderer/playlistPanelVideoRenderer");
        let alt = wrapper.pointer("/counterpart/0/counterpartRenderer/playlistPanelVideoRenderer");
        let p_id = primary.and_then(|v| v.get("videoId")).and_then(Value::as_str);
        let a_id = alt.and_then(|v| v.get("videoId")).and_then(Value::as_str);
        if p_id == Some(video_id) {
            if let (Some(a), Some(aid)) = (alt, a_id) {
                if panel_item_looks_like_video(a) {
                    return Some(aid.to_string());
                }
            }
        } else if a_id == Some(video_id) {
            if let (Some(p), Some(pid)) = (primary, p_id) {
                if panel_item_looks_like_video(p) {
                    return Some(pid.to_string());
                }
            }
        }
    }
    None
}

/// Matches Android `InnertubeParser.isEditablePlaylist`: excludes Liked Music,
/// Episodes for Later, generated radio mixes (`RD*`), and albums (`OLAK*`/`MPRE*`).
pub fn is_editable_playlist_id(browse_id: &str) -> bool {
    let id = browse_id.trim().strip_prefix("VL").unwrap_or(browse_id.trim());
    !id.is_empty()
        && id != "LM"
        && id != "SE"
        && !id.starts_with("RD")
        && !id.starts_with("OLAK")
        && !id.starts_with("MPRE")
}

/// Normalizes a raw collection ID (`PL*`, `RD*`, `OLAK*`) into its `VL*` browse ID.
pub fn canonical_collection_browse_id(raw_id: &str) -> Option<String> {
    let id = raw_id.trim();
    if id.is_empty() {
        return None;
    }
    if id.starts_with("VL") || id.starts_with("MPRE") || id.starts_with("UC") {
        return Some(id.to_string());
    }
    if id.starts_with("PL") || id.starts_with("RD") || id.starts_with("OLAK") {
        return Some(format!("VL{id}"));
    }
    Some(id.to_string())
}

fn first_browse_id_in(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(id) = map
                .get("browseEndpoint")
                .and_then(|ep| ep.get("browseId"))
                .and_then(Value::as_str)
            {
                return canonical_collection_browse_id(id);
            }
            for v in map.values() {
                if let Some(found) = first_browse_id_in(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(first_browse_id_in),
        _ => None,
    }
}

fn first_lockup_thumbnail(node: &Value, cover_px: u32) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(thumbs) = map.get("thumbnails") {
                if let Some(url) = extract_best_thumbnail(Some(thumbs), cover_px) {
                    return Some(url);
                }
            }
            if let Some(sources) = map.get("sources") {
                if let Some(url) = extract_best_thumbnail(Some(sources), cover_px) {
                    return Some(url);
                }
            }
            for v in map.values() {
                if let Some(url) = first_lockup_thumbnail(v, cover_px) {
                    return Some(url);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|v| first_lockup_thumbnail(v, cover_px)),
        _ => None,
    }
}

/// Parses newer YouTube Music `lockupViewModel` cards (used for OST albums & playlists).
fn parse_lockup_view_model(lockup: &Value, cover_px: u32) -> Option<ShelfItem> {
    let raw_id = lockup
        .get("contentId")
        .and_then(Value::as_str)
        .and_then(canonical_collection_browse_id)
        .or_else(|| first_browse_id_in(lockup))?;
    let meta = lockup.pointer("/metadata/lockupMetadataViewModel");
    let title = meta
        .and_then(|m| m.pointer("/title/content"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| meta.and_then(|m| m.get("title")).and_then(runs_text))?;
    let subtitle = meta
        .and_then(|m| m.pointer("/metadata/contentMetadataViewModel/metadataRows"))
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|r| r.get("metadataParts").and_then(Value::as_array))
                .flatten()
                .filter_map(|p| p.pointer("/text/content").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != title)
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default();
    let thumbnail_url = first_lockup_thumbnail(lockup.get("contentImage").unwrap_or(lockup), cover_px);
    let playlist_id = raw_id
        .strip_prefix("VL")
        .filter(|id| id.starts_with("PL") || id.starts_with("OLAK") || id.starts_with("RD"))
        .map(ToString::to_string);
    let is_artist = raw_id.starts_with("UC");
    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id: None,
        browse_id: Some(raw_id),
        is_explicit: false,
        params: None,
        playlist_id,
        is_artist,
        is_video: false,
    })
}

fn parse_two_row_item(item: &Value, cover_px: u32) -> Option<ShelfItem> {
    let title = item.get("title").and_then(runs_text)?;
    let subtitle = item.get("subtitle").and_then(runs_text).unwrap_or_default();
    let thumbnail_url = extract_best_thumbnail(
        item.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    );
    let ep_browse = item.pointer("/navigationEndpoint/browseEndpoint");
    let browse_id = ep_browse
        .and_then(|e| e.get("browseId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let page_type = ep_browse
        .and_then(|e| e.pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType"))
        .and_then(Value::as_str);
    let params = ep_browse
        .and_then(|e| e.get("params"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let watch_ep = item.pointer("/navigationEndpoint/watchEndpoint");
    let video_id = watch_ep
        .and_then(|e| e.get("videoId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let playlist_id = watch_ep
        .and_then(|e| e.get("playlistId"))
        .or_else(|| item.pointer("/navigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| item.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| item.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/playlistId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let is_artist = page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
        || (video_id.is_none()
            && playlist_id.is_none()
            && browse_id.as_deref().is_some_and(|b| b.starts_with("UC")));
    let is_video = video_id.is_some()
        && music_video_type_is_video(extract_music_video_type(item), None);

    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id,
        browse_id,
        is_explicit: has_explicit_badge(item.get("subtitleBadges")),
        params,
        playlist_id,
        is_artist,
        is_video,
    })
}

fn parse_responsive_browse_item(row: &Value, cover_px: u32) -> Option<ShelfItem> {
    let cols = row.get("flexColumns").and_then(Value::as_array)?;
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .and_then(runs_text)?;
    let subtitle = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .and_then(runs_text)
        .unwrap_or_default();
    let thumbnail_url = extract_best_thumbnail(
        row.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    );
    let ep_browse = row.pointer("/navigationEndpoint/browseEndpoint");
    let browse_id = ep_browse
        .and_then(|e| e.get("browseId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let page_type = ep_browse
        .and_then(|e| e.pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType"))
        .and_then(Value::as_str);
    let params = ep_browse
        .and_then(|e| e.get("params"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let is_artist = page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
        || browse_id.as_deref().is_some_and(|b| b.starts_with("UC"));

    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id: None,
        browse_id,
        is_explicit: has_explicit_badge(row.get("badges")),
        params,
        playlist_id: None,
        is_artist,
        is_video: false,
    })
}

fn extract_music_video_type(node: &Value) -> Option<&str> {
    node.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .or_else(|| node.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/onTap/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .and_then(Value::as_str)
}

fn music_video_type_is_video(mvt: Option<&str>, album_id: Option<&str>) -> bool {
    if album_id.is_some() {
        return false;
    }
    matches!(
        mvt,
        Some("MUSIC_VIDEO_TYPE_OMV" | "MUSIC_VIDEO_TYPE_UGC" | "MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_FOR_MUSIC")
    )
}

fn dedup_trailing_parens(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    loop {
        if let Some(last_open) = s.rfind('(') {
            if s.ends_with(')') {
                let tail = &s[last_open..];
                let before = s[..last_open].trim_end();
                if tail.len() >= 4 && before.to_lowercase().ends_with(&tail.to_lowercase()) {
                    s = before.to_string();
                    continue;
                }
            }
        }
        break;
    }
    s
}

fn parse_responsive_track(
    row: &Value,
    cover_px: u32,
    fallback: Option<&PageCredit>,
) -> Option<Track> {
    let video_id = row
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })
        .or_else(|| {
            row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })?
        .to_string();

    let cols = row.get("flexColumns").and_then(Value::as_array)?;
    let title = dedup_trailing_parens(
        &cols
            .first()
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
            .and_then(runs_text)?,
    );

    let second_text = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"));
    let (mut artist, mut artist_id, mut album_name, mut album_id) =
        second_text.map(extract_credits).unwrap_or_default();
    // Some search/playlist layouts spread album link into flexColumns[2]
    if album_id.is_none() {
        for col in cols.iter().skip(2) {
            if let Some(txt) = col.pointer("/musicResponsiveListItemFlexColumnRenderer/text") {
                let (ca, cid, calb, calb_id) = extract_credits(txt);
                if artist.is_empty() && !ca.is_empty() {
                    artist = ca;
                }
                if artist_id.is_none() {
                    artist_id = cid;
                }
                if calb.is_some() {
                    album_name = calb;
                    album_id = calb_id;
                    break;
                }
            }
        }
    }
    if let Some(fb) = fallback {
        if artist.is_empty() {
            if let Some(ref a) = fb.artist_name {
                artist = a.clone();
            }
        }
        if artist_id.is_none() {
            artist_id = fb.artist_id.clone();
        }
        if album_name.is_none() {
            album_name = fb.album_name.clone();
        }
        if album_id.is_none() {
            album_id = fb.album_id.clone();
        }
    }

    let duration_text = extract_duration_from_row(row, cols);
    let duration_ms = duration_text.as_deref().and_then(parse_duration_ms);

    let thumbnail_url = extract_best_thumbnail(
        row.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    )
    .or_else(|| fallback.and_then(|fb| fb.cover_url.clone()))
    .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
    let is_explicit = has_explicit_badge(row.get("badges"));
    let is_video = music_video_type_is_video(extract_music_video_type(row), album_id.as_deref());

    Some(Track {
        id: video_id,
        title,
        artist,
        artist_id,
        album_name,
        album_id,
        duration_ms,
        duration_text,
        thumbnail_url,
        is_explicit,
        queue_source: is_video.then(|| "video".to_string()),
        is_video,
    })
}

fn has_explicit_badge(badges: Option<&Value>) -> bool {
    badges
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|b| {
                b.pointer("/musicInlineBadgeRenderer/icon/iconType")
                    .and_then(Value::as_str)
                    == Some("MUSIC_EXPLICIT_BADGE")
            })
        })
}

fn extract_duration_from_row(row: &Value, cols: &[Value]) -> Option<String> {
    if let Some(fixed) = row.get("fixedColumns").and_then(Value::as_array) {
        for col in fixed {
            if let Some(t) = col
                .pointer("/musicResponsiveListItemFixedColumnRenderer/text")
                .and_then(runs_text)
            {
                let trimmed = t.trim();
                if looks_like_duration(trimmed) {
                    return Some(trimmed.to_string());
                }
            }
            if let Some(label) = col
                .pointer("/musicResponsiveListItemFixedColumnRenderer/text/accessibility/accessibilityData/label")
                .and_then(Value::as_str)
                .and_then(parse_accessibility_duration)
            {
                return Some(label);
            }
        }
    }

    for col in cols.iter().skip(1) {
        if let Some(text_obj) = col.pointer("/musicResponsiveListItemFlexColumnRenderer/text") {
            if let Some(dur) = extract_duration_from_runs(text_obj.get("runs")) {
                return Some(dur);
            }
            if let Some(full) = runs_text(text_obj) {
                for seg in full.split("•") {
                    let s = seg.trim();
                    if looks_like_duration(s) {
                        return Some(s.to_string());
                    }
                }
            }
        }
    }

    row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/accessibilityPlayData/accessibilityData/label")
        .or_else(|| row.pointer("/accessibility/accessibilityData/label"))
        .and_then(Value::as_str)
        .and_then(parse_accessibility_duration)
}

fn extract_duration_from_runs(runs: Option<&Value>) -> Option<String> {
    let arr = runs?.as_array()?;
    for r in arr.iter().rev() {
        if let Some(t) = r.get("text").and_then(Value::as_str) {
            let trimmed = t.trim();
            if looks_like_duration(trimmed) {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Extracts `"M:SS"` or `"H:MM:SS"` from YouTube accessibility descriptions like
/// `"Play Why Do I? - Unknown Brain - 3 minutes, 43 seconds"`.
pub fn parse_accessibility_duration(label: &str) -> Option<String> {
    let lower = label.to_lowercase();
    let mut hours: u32 = 0;
    let mut mins: u32 = 0;
    let mut secs: u32 = 0;
    let mut found = false;
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    for pair in tokens.windows(2) {
        let Ok(num) = pair[0].parse::<u32>() else {
            continue;
        };
        let unit = pair[1];
        if unit == "hour" || unit == "hours" || unit == "hr" || unit == "hrs" {
            hours = num;
            found = true;
        } else if unit == "minute" || unit == "minutes" || unit == "min" || unit == "mins" {
            mins = num;
            found = true;
        } else if unit == "second" || unit == "seconds" || unit == "sec" || unit == "secs" {
            secs = num;
            found = true;
        }
    }
    if !found {
        return None;
    }
    let total = hours * 3600 + mins * 60 + secs;
    (total > 0).then(|| sonora_model::format_duration_sec(total))
}

fn is_metadata_noise_segment(s: &str) -> bool {
    let low = s.trim().to_lowercase();
    if low.is_empty()
        || matches!(
            low.as_str(),
            "song" | "video" | "single" | "ep" | "album" | "podcast" | "episode"
        )
    {
        return true;
    }
    if (low.len() == 4 && low.chars().all(|c| c.is_ascii_digit())) || looks_like_duration(&low) {
        return true;
    }
    low.ends_with(" views")
        || low.ends_with(" plays")
        || low.ends_with(" likes")
        || low.ends_with(" listeners")
        || low.ends_with(" subscribers")
}

fn extract_credits(text_obj: &Value) -> (String, Option<String>, Option<String>, Option<String>) {
    let Some(runs) = text_obj.get("runs").and_then(Value::as_array) else {
        return (String::new(), None, None, None);
    };
    let mut artists = Vec::new();
    let mut primary_artist_id = None;
    let mut album_name = None;
    let mut album_id = None;

    for run in runs {
        let Some(txt) = run.get("text").and_then(Value::as_str) else {
            continue;
        };
        let browse_id = run
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str);
        let page_type = run
            .pointer("/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
            .and_then(Value::as_str);

        if page_type == Some("MUSIC_PAGE_TYPE_ALBUM")
            || browse_id.is_some_and(|b| b.starts_with("MPREb_"))
        {
            let t = txt.trim();
            if !t.is_empty() && album_name.is_none() {
                album_name = Some(t.to_string());
                album_id = browse_id.map(ToString::to_string);
            }
            continue;
        }
        if page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
            || browse_id.is_some_and(|b| b.starts_with("UC"))
        {
            let t = txt.trim();
            if !t.is_empty() && !is_metadata_noise_segment(t) {
                if !artists.iter().any(|a: &String| a.eq_ignore_ascii_case(t)) {
                    artists.push(t.to_string());
                }
                if primary_artist_id.is_none() {
                    primary_artist_id = browse_id.map(ToString::to_string);
                }
            }
            continue;
        }

        // Unlinked text run may carry `"TheFatRat & Anjulie • 62M views"` or `"Song • icxn"`
        for seg in txt.split(['•', '·']) {
            let clean = seg.trim().trim_matches(|c| c == ',' || c == '&').trim();
            if clean.is_empty() || is_metadata_noise_segment(clean) {
                continue;
            }
            if artists.is_empty() {
                artists.push(clean.to_string());
            }
        }
    }

    (artists.join(", "), primary_artist_id, album_name, album_id)
}

fn extract_best_thumbnail(arr: Option<&Value>, cover_px: u32) -> Option<String> {
    let list = arr.and_then(Value::as_array)?;
    let raw = list
        .iter()
        .max_by_key(|item| item.get("width").and_then(Value::as_u64).unwrap_or(0))
        .and_then(|item| item.get("url"))
        .and_then(Value::as_str)?;
    Some(upgrade_artwork_url(raw, cover_px))
}

pub(crate) fn runs_text(v: &Value) -> Option<String> {
    if let Some(runs) = v.get("runs").and_then(Value::as_array) {
        let mut out = String::new();
        for r in runs {
            if let Some(t) = r.get("text").and_then(Value::as_str) {
                out.push_str(t);
            }
        }
        if !out.is_empty() {
            return Some(out);
        }
    }
    v.get("simpleText")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn looks_like_duration(s: &str) -> bool {
    parse_duration_ms(s).is_some()
}

pub(crate) fn pick_best_artist_match(target: &str, candidates: Vec<ShelfItem>) -> Option<ShelfItem> {
    let norm = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let want = norm(target);
    let mut uc_items: Vec<ShelfItem> = candidates
        .into_iter()
        .filter(|i| i.browse_id.as_deref().is_some_and(|b| b.starts_with("UC")))
        .collect();
    if uc_items.is_empty() {
        return None;
    }
    if !want.is_empty() {
        if let Some(pos) = uc_items.iter().position(|i| norm(&i.title) == want) {
            return Some(uc_items.remove(pos));
        }
        if let Some(pos) = uc_items
            .iter()
            .position(|i| norm(&i.title).starts_with(&want) || want.starts_with(&norm(&i.title)))
        {
            return Some(uc_items.remove(pos));
        }
    }
    uc_items.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_blurry_thumbnails_to_high_resolution() {
        assert_eq!(
            upgrade_artwork_url(
                "https://lh3.googleusercontent.com/abc=w60-h60-l90-rj",
                544
            ),
            "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"
        );
        assert_eq!(
            upgrade_artwork_url(
                "https://lh3.googleusercontent.com/def=w120-h120-p-l90-rj",
                544
            ),
            "https://lh3.googleusercontent.com/def=w544-h544-p-l90-rj"
        );
        assert_eq!(
            upgrade_artwork_url("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg", 544),
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg"
        );
    }

    #[test]
    fn parses_real_spotify_embed_fixture_without_oauth() {
        let html = include_str!("../../../core/src/test/resources/spotify-embed-playlist.html");
        let parsed = parse_spotify_embed_html(html).unwrap();
        assert_eq!(parsed.id, "37i9dQZF1DXcBWIGoYBM5M");
        assert!(parsed.title.contains("Top Hits"));
        assert!(!parsed.tracks.is_empty());
        assert_eq!(parsed.tracks[0].title, "Patient Zero");
        assert_eq!(parsed.tracks[0].artist, "Taylor Swift");
        assert_eq!(
            extract_spotify_playlist_id("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=123")
                .as_deref(),
            Some("37i9dQZF1DXcBWIGoYBM5M")
        );
    }

    #[test]
    fn parses_charts_and_playlist_innertube_fixtures() {
        let charts: Value =
            serde_json::from_str(include_str!("../../../core/src/test/resources/ytm-charts-in.json"))
                .unwrap();
        let browse = parse_browse_page(&charts, 544);
        assert!(!browse.sections.is_empty());
        assert_eq!(browse.sections[0].items[0].title, "Trending 20 India");
        let artist_thumb = browse.sections[1].items[0]
            .thumbnail_url
            .as_deref()
            .unwrap();
        assert!(artist_thumb.contains("w544-h544"), "got {artist_thumb}");

        let pl: Value =
            serde_json::from_str(include_str!("../../../core/src/test/resources/ytm-playlist-page1.json"))
                .unwrap();
        let pl_browse = parse_browse_page(&pl, 544);
        assert!(!pl_browse.tracks.is_empty());
        let first_thumb = pl_browse.tracks[0].thumbnail_url.as_deref().unwrap();
        assert!(
            first_thumb.contains("w544-h544") || first_thumb.ends_with("/sddefault.jpg"),
            "unexpected thumb: {first_thumb}"
        );
    }

    #[test]
    fn extracts_simple_text_wrapper_queue_and_accessibility_durations() {
        assert_eq!(parse_accessibility_duration("Play Why Do I? - Unknown Brain - 3 minutes, 43 seconds").as_deref(), Some("3:43"));
        assert_eq!(parse_accessibility_duration("Long Set - 1 hour, 2 minutes, 5 seconds").as_deref(), Some("1:02:05"));
        assert!(looks_like_duration("1:02:05"));

        let next_mock = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [{
                                "tabRenderer": {
                                    "content": {
                                        "musicQueueRenderer": {
                                            "content": {
                                                "playlistPanelRenderer": {
                                                    "contents": [{
                                                        "playlistPanelVideoWrapperRenderer": {
                                                            "primaryRenderer": {
                                                                "playlistPanelVideoRenderer": {
                                                                    "videoId": "vidOMV00001",
                                                                    "title": { "simpleText": "Song Title" },
                                                                    "longBylineText": { "runs": [{ "text": "Artist" }, { "text": " • " }, { "text": "10M views" }] },
                                                                    "lengthText": { "simpleText": "3:45" },
                                                                    "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_OMV" } } } }
                                                                }
                                                            },
                                                            "counterpart": [{
                                                                "counterpartRenderer": {
                                                                    "playlistPanelVideoRenderer": {
                                                                        "videoId": "vidATV00001",
                                                                        "title": { "simpleText": "Song Title" },
                                                                        "longBylineText": { "runs": [{ "text": "Artist", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC123" } } }] },
                                                                        "lengthText": { "simpleText": "3:32" },
                                                                        "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_ATV" } } } }
                                                                    }
                                                                }
                                                            }]
                                                        }
                                                    }]
                                                }
                                            }
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        });
        let tracks = parse_next_tracks(&next_mock, 544);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "vidATV00001");
        assert_eq!(tracks[0].duration_text.as_deref(), Some("3:32"));
        assert_eq!(tracks[0].duration_ms, Some(212_000));
    }

    #[test]
    fn resolves_exact_artist_match_over_partial_hits() {
        let candidates = vec![
            ShelfItem {
                title: "Anjulie Remix".into(),
                subtitle: "Artist".into(),
                thumbnail_url: None,
                video_id: None,
                browse_id: Some("UCwrong999".into()),
                is_explicit: false,
                params: None,
                playlist_id: None,
                is_artist: true,
                is_video: false,
            },
            ShelfItem {
                title: "Anjulie".into(),
                subtitle: "Artist".into(),
                thumbnail_url: None,
                video_id: None,
                browse_id: Some("UCexact123".into()),
                is_explicit: false,
                params: None,
                playlist_id: None,
                is_artist: true,
                is_video: false,
            },
        ];
        let picked = pick_best_artist_match("Anjulie", candidates).unwrap();
        assert_eq!(picked.browse_id.as_deref(), Some("UCexact123"));
    }

    #[test]
    fn extracts_official_music_video_counterpart_from_wrapper() {
        let next_mock = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [{
                                "tabRenderer": {
                                    "content": {
                                        "musicQueueRenderer": {
                                            "content": {
                                                "playlistPanelRenderer": {
                                                    "contents": [{
                                                        "playlistPanelVideoWrapperRenderer": {
                                                            "primaryRenderer": {
                                                                "playlistPanelVideoRenderer": {
                                                                    "videoId": "atvSong1",
                                                                    "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_ATV" } } } }
                                                                }
                                                            },
                                                            "counterpart": [{
                                                                "counterpartRenderer": {
                                                                    "playlistPanelVideoRenderer": {
                                                                        "videoId": "omvVid1",
                                                                        "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_OMV" } } } }
                                                                    }
                                                                }
                                                            }]
                                                        }
                                                    }]
                                                }
                                            }
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        });
        assert_eq!(
            parse_music_video_counterpart(&next_mock, "atvSong1").as_deref(),
            Some("omvVid1")
        );
    }

    #[test]
    fn album_tracks_inherit_album_cover_and_song_mix_cards_are_not_artists() {
        let album_mock = json!({
            "responseContext": {
                "serviceTrackingParams": [{
                    "params": [{"key": "browse_id", "value": "MPREb_u6urJltihzT"}]
                }]
            },
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicResponsiveHeaderRenderer": {
                                            "title": {"runs": [{"text": "Making Memories"}]},
                                            "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, {"text": "2023"}]},
                                            "straplineTextOne": {"runs": [{"text": "Karan Aujla", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCaujla"}}}]},
                                            "thumbnail": {
                                                "musicThumbnailRenderer": {
                                                    "thumbnail": {
                                                        "thumbnails": [{"url": "https://yt3.googleusercontent.com/album=w544-h544-l90-rj", "width": 544}]
                                                    }
                                                }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    }],
                    "secondaryContents": {
                        "sectionListRenderer": {
                            "contents": [{
                                "musicShelfRenderer": {
                                    "contents": [{
                                        "musicResponsiveListItemRenderer": {
                                            "playlistItemData": {"videoId": "k85UB5b6pJU"},
                                            "flexColumns": [{
                                                "musicResponsiveListItemFlexColumnRenderer": {
                                                    "text": {"runs": [{"text": "Admirin' You (feat. Preston Pablo) (feat. Preston Pablo)"}]}
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }]
                        }
                    }
                }
            }
        });
        let page = parse_browse_page(&album_mock, 720);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(
            page.tracks[0].title,
            "Admirin' You (feat. Preston Pablo)"
        );
        assert_eq!(
            page.tracks[0].thumbnail_url.as_deref(),
            Some("https://yt3.googleusercontent.com/album=w720-h720-l90-rj")
        );

        let song_mix_mock = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicCarouselShelfRenderer": {
                                            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Song mixes"}]}}},
                                            "contents": [{
                                                "musicResponsiveListItemRenderer": {
                                                    "playlistItemData": {"videoId": "songMixVid1"},
                                                    "flexColumns": [
                                                        {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Ashke"}]}}},
                                                        {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Karan Aujla", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCaujla"}}}]}}}
                                                    ]
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let mix_page = parse_browse_page(&song_mix_mock, 544);
        assert_eq!(mix_page.sections[0].items.len(), 1);
        assert!(!mix_page.sections[0].items[0].is_artist);
        assert!(!page.tracks[0].is_video);
    }

    #[test]
    fn marks_only_youtube_videos_not_catalogue_songs() {
        let row_atv = json!({
            "playlistItemData": {"videoId": "atvId11"},
            "overlay": {
                "musicItemThumbnailOverlayRenderer": {
                    "content": {
                        "musicPlayButtonRenderer": {
                            "playNavigationEndpoint": {
                                "watchEndpoint": {
                                    "watchEndpointMusicSupportedConfigs": {
                                        "watchEndpointMusicConfig": {
                                            "musicVideoType": "MUSIC_VIDEO_TYPE_ATV"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Catalogue Track"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist One"}]}}}
            ]
        });
        let t_atv = parse_responsive_track(&row_atv, 544, None).unwrap();
        assert!(!t_atv.is_video);

        let row_omv_valid = json!({
            "playlistItemData": {"videoId": "omvId22"},
            "overlay": {
                "musicItemThumbnailOverlayRenderer": {
                    "content": {
                        "musicPlayButtonRenderer": {
                            "playNavigationEndpoint": {
                                "watchEndpoint": {
                                    "watchEndpointMusicSupportedConfigs": {
                                        "watchEndpointMusicConfig": {
                                            "musicVideoType": "MUSIC_VIDEO_TYPE_OMV"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Music Video Track"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist One"}]}}}
            ]
        });
        let t_omv = parse_responsive_track(&row_omv_valid, 544, None).unwrap();
        assert!(t_omv.is_video);
    }

    #[test]
    fn extracts_artist_song_play_counts_from_flex_columns() {
        let page_json = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicShelfRenderer": {
                                            "title": { "runs": [{ "text": "Top songs" }] },
                                            "contents": [
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "playlistItemData": { "videoId": "vid_plays" },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Track One" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist" }, { "text": " • " }, { "text": "12M plays" }] } } }
                                                        ]
                                                    }
                                                },
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "playlistItemData": { "videoId": "vid_views" },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Track Two" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist • 62M views" }] } } }
                                                        ]
                                                    }
                                                }
                                            ]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let parsed = parse_browse_page(&page_json, 544);
        assert_eq!(parsed.track_play_counts.get("vid_plays").map(String::as_str), Some("12M plays"));
        assert_eq!(parsed.track_play_counts.get("vid_views").map(String::as_str), Some("62M views"));
    }

    #[test]
    fn lockup_view_model_parses_ost_album_and_playlist_cards() {
        let lockup = json!({
            "contentId": "MPREb_ost123",
            "contentImage": {
                "collectionThumbnailViewModel": {
                    "primaryThumbnail": {
                        "thumbnailViewModel": {
                            "image": {
                                "sources": [{"url": "https://lh3.googleusercontent.com/abc=w120-h120"}]
                            }
                        }
                    }
                }
            },
            "metadata": {
                "lockupMetadataViewModel": {
                    "title": {"content": "Original Soundtrack (OST)"},
                    "metadata": {
                        "contentMetadataViewModel": {
                            "metadataRows": [
                                {"metadataParts": [{"text": {"content": "Album"}}, {"text": {"content": "Composer Name"}}]}
                            ]
                        }
                    }
                }
            }
        });
        let item = parse_lockup_view_model(&lockup, 544).expect("lockup parsed");
        assert_eq!(item.title, "Original Soundtrack (OST)");
        assert_eq!(item.browse_id.as_deref(), Some("MPREb_ost123"));
        assert_eq!(item.subtitle, "Album · Composer Name");
        assert!(item.thumbnail_url.as_deref().unwrap_or("").contains("w544-h544"));
        assert!(!item.is_artist);

        let search_json = json!({
            "contents": {
                "tabbedSearchResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicShelfRenderer": {
                                            "contents": [{ "lockupViewModel": lockup }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let items = parse_search_shelf_items(&search_json, 544);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].browse_id.as_deref(), Some("MPREb_ost123"));
    }

    #[test]
    fn editable_playlist_guard_rejects_olak_mpre_rd_lm_se() {
        assert!(is_editable_playlist_id("PL123456"));
        assert!(is_editable_playlist_id("VLPL123456"));
        assert!(!is_editable_playlist_id("LM"));
        assert!(!is_editable_playlist_id("VLLM"));
        assert!(!is_editable_playlist_id("SE"));
        assert!(!is_editable_playlist_id("RDAMVMabc"));
        assert!(!is_editable_playlist_id("OLAK5uy_ost123"));
        assert!(!is_editable_playlist_id("VLOLAK5uy_ost123"));
        assert!(!is_editable_playlist_id("MPREb_album1"));
        assert_eq!(
            canonical_collection_browse_id("OLAK5uy_ost123").as_deref(),
            Some("VLOLAK5uy_ost123")
        );
    }
}
