pub mod covers;
pub mod crypto;
pub mod lyrics;
pub mod social;
pub mod stream;

use crypto::sapisid_hash_header;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sonora_model::{AccountProfile, SearchBundle, ShelfItem, Track};
use std::collections::HashMap;
use std::sync::{Mutex as StdMutex, RwLock as StdRwLock};
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::RwLock;

const YTM_BROWSE_URL: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
const YTM_SEARCH_URL: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
const YTM_NEXT_URL: &str = "https://music.youtube.com/youtubei/v1/next?prettyPrint=false";
const YTM_ACCOUNT_MENU_URL: &str =
    "https://music.youtube.com/youtubei/v1/account/account_menu?prettyPrint=false";
const DEFAULT_WEB_REMIX_VERSION: &str = "1.20260401.01.00";
pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36";

#[derive(Debug, Error)]
pub enum YtmError {
    #[error("network request failed: {0}")]
    Http(#[from] reqwest::Error),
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowsePage {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub sections: Vec<ShelfSection>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotifyTrackItem {
    pub title: String,
    pub artist: String,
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
    })
}

pub struct YtmClient {
    http: Client,
    client_version: String,
    country_code: StdRwLock<String>,
    visitor_cache: RwLock<Option<(Instant, String)>>,
    pub(crate) artist_hero_cache: StdMutex<HashMap<String, Option<covers::AppleArtistHero>>>,
    pub(crate) track_cover_cache: StdMutex<HashMap<String, Option<String>>>,
}

impl YtmClient {
    pub fn new(client_version: Option<String>) -> YtmResult<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self {
            http,
            client_version: client_version.unwrap_or_else(|| DEFAULT_WEB_REMIX_VERSION.to_string()),
            country_code: StdRwLock::new("US".to_string()),
            visitor_cache: RwLock::new(None),
            artist_hero_cache: StdMutex::new(HashMap::new()),
            track_cover_cache: StdMutex::new(HashMap::new()),
        })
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

    async fn post_ytm(&self, url: &str, body: Value, cookie: Option<&str>) -> YtmResult<Value> {
        let mut req = self
            .http
            .post(url)
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", &self.client_version)
            .header("Content-Type", "application/json")
            .json(&body);
        if let Some(c) = cookie.filter(|s| !s.trim().is_empty()) {
            req = req.header("Cookie", c);
            if let Some(auth) = sapisid_hash_header(c, "https://music.youtube.com") {
                req = req.header("Authorization", auth).header("X-Goog-AuthUser", "0");
            }
        }
        let resp = req.send().await?.error_for_status()?;
        Ok(resp.json::<Value>().await?)
    }

    pub async fn browse(&self, browse_id: &str, cookie: Option<&str>) -> YtmResult<BrowsePage> {
        let payload = json!({
            "context": self.base_context(),
            "browseId": browse_id,
        });
        let raw = self.post_ytm(YTM_BROWSE_URL, payload, cookie).await?;
        let mut page = parse_browse_page(&raw, 720);
        if browse_id == "FEmusic_home" {
            filter_regional_noise(&mut page);
        }
        Ok(page)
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
            "context": self.base_context(),
            "deviceTheme": "DEVICE_THEME_SUPPORTED",
            "userInterfaceTheme": "USER_INTERFACE_THEME_DARK"
        });
        let raw = self.post_ytm(YTM_ACCOUNT_MENU_URL, payload, Some(cookie)).await?;
        Ok(parse_account_profile(&raw))
    }

    pub async fn search_songs(&self, query: &str, cookie: Option<&str>) -> YtmResult<Vec<Track>> {
        let payload = json!({
            "context": self.base_context(),
            "query": query,
            "params": "EgWKAQIIAWoMEAMQBBAJEAoQBRAV"
        });
        let raw = self.post_ytm(YTM_SEARCH_URL, payload, cookie).await?;
        let mut tracks = parse_search_tracks(&raw, 544);
        let q_low = query.to_lowercase();
        // Prioritize official studio tracks over fan slowed/reverb/8d/reaction uploads unless requested
        let noise_tags = ["slowed", "reverb", "8d audio", "nightcore", "sped up", "reaction", "ringtone", "teaser"];
        tracks.sort_by_key(|t| {
            let tl = t.title.to_lowercase();
            let has_noise = noise_tags.iter().any(|k| tl.contains(k) && !q_low.contains(k));
            let has_album = t.album_id.is_some();
            if has_noise { 2u8 } else if !has_album { 1u8 } else { 0u8 }
        });
        Ok(tracks)
    }

    /// Searches across Songs, Albums, Artists, and Playlists in parallel.
    pub async fn search_all(&self, query: &str, cookie: Option<&str>) -> YtmResult<SearchBundle> {
        let songs_fut = self.search_songs(query, cookie);
        let albums_fut = self.search_shelf(query, "EgWKAQIYAWoMEAMQBBAJEAoQBRAV", cookie);
        let artists_fut = self.search_shelf(query, "EgWKAQIgAWoMEAMQBBAJEAoQBRAV", cookie);
        let playlists_fut = self.search_shelf(query, "EgWKAQIoAWoMEAMQBBAJEAoQBRAV", cookie);
        let (songs, albums, artists, playlists) =
            tokio::join!(songs_fut, albums_fut, artists_fut, playlists_fut);
        Ok(SearchBundle {
            songs: songs.unwrap_or_default(),
            albums: albums.unwrap_or_default(),
            artists: artists.unwrap_or_default(),
            playlists: playlists.unwrap_or_default(),
        })
    }

    async fn search_shelf(
        &self,
        query: &str,
        params: &str,
        cookie: Option<&str>,
    ) -> YtmResult<Vec<ShelfItem>> {
        let payload = json!({
            "context": self.base_context(),
            "query": query,
            "params": params
        });
        let raw = self.post_ytm(YTM_SEARCH_URL, payload, cookie).await?;
        Ok(parse_search_shelf_items(&raw, 544))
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
            "context": self.base_context(),
            "videoId": video_id,
            "isAudioOnly": true,
        });
        if let Some(pid) = playlist_id {
            payload["playlistId"] = Value::String(pid.to_string());
        }
        let raw = self.post_ytm(YTM_NEXT_URL, payload, cookie).await?;
        Ok(parse_next_tracks(&raw, 544))
    }

    pub async fn fetch_spotify_playlist(&self, url_or_id: &str) -> YtmResult<SpotifyPlaylist> {
        let id = extract_spotify_playlist_id(url_or_id)
            .ok_or_else(|| YtmError::InvalidSpotifyUrl(url_or_id.to_string()))?;
        let embed_url = format!("https://open.spotify.com/embed/playlist/{id}");
        let html = self
            .http
            .get(&embed_url)
            .header("Accept", "text/html,application/xhtml+xml")
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        parse_spotify_embed_html(&html)
    }
}

fn filter_regional_noise(page: &mut BrowsePage) {
    let blocked = [
        "bhojpuri", "bihari", "maithili", "magahi", "haryanvi arch", "tiktok viral",
        "dj remix", "reels trending", "status song",
    ];
    let is_noise = |text: &str| {
        let l = text.to_lowercase();
        blocked.iter().any(|b| l.contains(b))
    };
    for sec in &mut page.sections {
        if is_noise(&sec.title) {
            sec.items.clear();
        } else {
            sec.items.retain(|i| !is_noise(&i.title) && !is_noise(&i.subtitle));
        }
    }
    page.sections.retain(|s| !s.items.is_empty());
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

pub fn parse_browse_page(root: &Value, cover_px: u32) -> BrowsePage {
    let responsive_hdr = root.pointer(
        "/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer",
    );
    let title = root
        .pointer("/header/musicDetailHeaderRenderer/title")
        .or_else(|| root.pointer("/header/musicImmersiveHeaderRenderer/title"))
        .or_else(|| root.pointer("/header/musicVisualHeaderRenderer/title"))
        .or_else(|| responsive_hdr.and_then(|h| h.get("title")))
        .and_then(runs_text);

    let subtitle = root
        .pointer("/header/musicDetailHeaderRenderer/subtitle")
        .or_else(|| root.pointer("/header/musicDetailHeaderRenderer/description"))
        .or_else(|| root.pointer("/header/musicImmersiveHeaderRenderer/description"))
        .or_else(|| responsive_hdr.and_then(|h| h.get("subtitle")))
        .or_else(|| responsive_hdr.and_then(|h| h.get("straplineTextOne")))
        .and_then(runs_text);

    let header_thumb = extract_best_thumbnail(
        root.pointer("/header/musicDetailHeaderRenderer/thumbnail/croppedSquareThumbnailRenderer/thumbnail/thumbnails"),
        cover_px.max(720),
    )
    .or_else(|| {
        extract_best_thumbnail(
            root.pointer("/header/musicImmersiveHeaderRenderer/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        extract_best_thumbnail(
            root.pointer("/header/musicVisualHeaderRenderer/foregroundThumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        extract_best_thumbnail(
            root.pointer("/header/musicVisualHeaderRenderer/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        responsive_hdr.and_then(|h| {
            extract_best_thumbnail(
                h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
                cover_px.max(720),
            )
        })
    });

    let mut sections = Vec::new();
    let mut tracks = Vec::new();

    if let Some(tabs) = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs")
        .and_then(Value::as_array)
        .or_else(|| {
            root.pointer("/contents/twoColumnBrowseResultsRenderer/secondaryContents/sectionListRenderer/contents")
                .and_then(Value::as_array)
        })
    {
        for node in tabs {
            collect_section_nodes(node, cover_px, &mut sections, &mut tracks);
        }
    }

    if let Some(primary) = root
        .pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for node in primary {
            collect_section_nodes(node, cover_px, &mut sections, &mut tracks);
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

    BrowsePage {
        title,
        subtitle,
        thumbnail_url,
        sections,
        tracks,
    }
}

fn collect_section_nodes(
    node: &Value,
    cover_px: u32,
    sections: &mut Vec<ShelfSection>,
    tracks: &mut Vec<Track>,
) {
    if let Some(section_contents) = node
        .pointer("/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for child in section_contents {
            collect_section_nodes(child, cover_px, sections, tracks);
        }
        return;
    }

    if let Some(carousel) = node.get("musicCarouselShelfRenderer") {
        let heading = carousel
            .pointer("/header/musicCarouselShelfBasicHeaderRenderer/title")
            .and_then(runs_text)
            .unwrap_or_default();
        let mut items = Vec::new();
        if let Some(contents) = carousel.get("contents").and_then(Value::as_array) {
            for entry in contents {
                if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two_row, cover_px) {
                        items.push(item);
                    }
                } else if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(t) = parse_responsive_track(row, cover_px) {
                        tracks.push(t.clone());
                        items.push(ShelfItem {
                            title: t.title,
                            subtitle: t.artist,
                            thumbnail_url: t.thumbnail_url,
                            video_id: Some(t.id),
                            browse_id: t.artist_id,
                            is_explicit: t.is_explicit,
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
            });
        }
    }

    if let Some(shelf) = node.get("musicShelfRenderer") {
        let heading = shelf.get("title").and_then(runs_text).unwrap_or_default();
        let mut items = Vec::new();
        if let Some(contents) = shelf.get("contents").and_then(Value::as_array) {
            for entry in contents {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(t) = parse_responsive_track(row, cover_px) {
                        tracks.push(t.clone());
                        items.push(ShelfItem {
                            title: t.title,
                            subtitle: t.artist,
                            thumbnail_url: t.thumbnail_url,
                            video_id: Some(t.id),
                            browse_id: t.artist_id,
                            is_explicit: t.is_explicit,
                        });
                    }
                }
            }
        }
        if !items.is_empty() {
            sections.push(ShelfSection {
                title: heading,
                items,
            });
        }
    }

    if let Some(ps) = node.get("musicPlaylistShelfRenderer") {
        if let Some(contents) = ps.get("contents").and_then(Value::as_array) {
            for entry in contents {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(t) = parse_responsive_track(row, cover_px) {
                        tracks.push(t);
                    }
                }
            }
        }
    }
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
                            if let Some(t) = parse_responsive_track(row, cover_px) {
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
        let Some(item) = entry.get("playlistPanelVideoRenderer") else {
            continue;
        };
        let Some(video_id) = item.get("videoId").and_then(Value::as_str) else {
            continue;
        };
        let title = item.get("title").and_then(runs_text).unwrap_or_default();
        let (artist, artist_id, album_name, album_id) = item
            .get("longBylineText")
            .or_else(|| item.get("shortBylineText"))
            .map(extract_credits)
            .unwrap_or_default();
        let duration_text = item.get("lengthText").and_then(runs_text);
        let thumbnail_url = extract_best_thumbnail(item.pointer("/thumbnail/thumbnails"), cover_px)
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
        tracks.push(Track {
            id: video_id.to_string(),
            title,
            artist,
            artist_id,
            album_name,
            album_id,
            duration_ms: None,
            duration_text,
            thumbnail_url,
            is_explicit: false,
            queue_source: None,
        });
    }
    tracks
}

fn parse_two_row_item(item: &Value, cover_px: u32) -> Option<ShelfItem> {
    let title = item.get("title").and_then(runs_text)?;
    let subtitle = item.get("subtitle").and_then(runs_text).unwrap_or_default();
    let thumbnail_url = extract_best_thumbnail(
        item.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    );
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let video_id = item
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id,
        browse_id,
        is_explicit: false,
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
    let browse_id = row
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id: None,
        browse_id,
        is_explicit: false,
    })
}

fn parse_responsive_track(row: &Value, cover_px: u32) -> Option<Track> {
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
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .and_then(runs_text)?;

    let second_text = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"));
    let (artist, artist_id, album_name, album_id) =
        second_text.map(extract_credits).unwrap_or_default();

    let duration_text = row
        .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text")
        .and_then(runs_text)
        .or_else(|| {
            second_text
                .and_then(|t| t.get("runs"))
                .and_then(Value::as_array)
                .and_then(|runs| runs.last())
                .and_then(|r| r.get("text"))
                .and_then(Value::as_str)
                .filter(|s| looks_like_duration(s.trim()))
                .map(|s| s.trim().to_string())
        });

    let thumbnail_url = extract_best_thumbnail(
        row.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    )
    .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
    let is_explicit = row
        .pointer("/badges")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter().any(|b| {
                b.pointer("/musicInlineBadgeRenderer/icon/iconType")
                    .and_then(Value::as_str)
                    == Some("MUSIC_EXPLICIT_BADGE")
            })
        })
        .unwrap_or(false);

    Some(Track {
        id: video_id,
        title,
        artist,
        artist_id,
        album_name,
        album_id,
        duration_ms: None,
        duration_text,
        thumbnail_url,
        is_explicit,
        queue_source: None,
    })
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
        let t = txt.trim();
        if t.is_empty() || t == "•" || t == "," || t == "&" || looks_like_duration(t) {
            continue;
        }
        let browse_id = run
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str);
        let page_type = run
            .pointer("/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
            .and_then(Value::as_str);

        if page_type == Some("MUSIC_PAGE_TYPE_ALBUM")
            || browse_id.is_some_and(|b| b.starts_with("MPREb_"))
        {
            if album_name.is_none() {
                album_name = Some(t.to_string());
                album_id = browse_id.map(ToString::to_string);
            }
        } else if page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
            || browse_id.is_some_and(|b| b.starts_with("UC"))
        {
            artists.push(t.to_string());
            if primary_artist_id.is_none() {
                primary_artist_id = browse_id.map(ToString::to_string);
            }
        } else if artists.is_empty()
            && !matches!(t, "Song" | "Video" | "Single" | "EP" | "Album")
        {
            artists.push(t.to_string());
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

fn runs_text(v: &Value) -> Option<String> {
    let runs = v.get("runs")?.as_array()?;
    let mut out = String::new();
    for r in runs {
        if let Some(t) = r.get("text").and_then(Value::as_str) {
            out.push_str(t);
        }
    }
    (!out.is_empty()).then_some(out)
}

fn looks_like_duration(s: &str) -> bool {
    let mut parts = s.split(':');
    let Some(first) = parts.next() else { return false };
    let Some(second) = parts.next() else { return false };
    !first.is_empty()
        && first.chars().all(|c| c.is_ascii_digit())
        && second.len() == 2
        && second.chars().all(|c| c.is_ascii_digit())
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
}
