use crate::crypto::sapisid_hash_header;
use crate::{
    BrowsePage, DEFAULT_WEB_REMIX_VERSION, YTM_BROWSE_URL, YtmClient, YtmError, YtmResult,
    parse_browse_page, parse_next_tracks, runs_text, upgrade_artwork_url,
};
use serde_json::{Value, json};
use sonora_model::{ChannelOption, ShelfItem, Track};
use std::time::{Duration, Instant};

const YTM_ORIGIN: &str = "https://music.youtube.com";
const YTM_ACCOUNTS_LIST_URL: &str =
    "https://music.youtube.com/youtubei/v1/account/accounts_list?prettyPrint=false";
const YTM_SUGGESTIONS_URL: &str =
    "https://music.youtube.com/youtubei/v1/music/get_search_suggestions?prettyPrint=false";
const YTM_PLAYER_URL: &str = "https://music.youtube.com/youtubei/v1/player?prettyPrint=false";
const YTM_TRANSCRIPT_URL: &str =
    "https://music.youtube.com/youtubei/v1/get_transcript?prettyPrint=false";

#[derive(Debug, Clone, Default)]
pub struct SessionScope {
    pub data_sync_id: Option<String>,
    pub page_id: Option<String>,
    pub auth_user: String,
    pub visitor_data: Option<String>,
    pub client_version: String,
}

#[derive(Debug, Clone)]
pub struct CachedSessionScope {
    pub cookie: String,
    pub fetched_at: Instant,
    pub scope: SessionScope,
}

#[derive(Debug, Clone)]
pub struct ChannelSelection {
    pub page_id: Option<String>,
    pub data_sync_id: Option<String>,
    pub auth_user: Option<String>,
}

/// Extracts signed-in `ytcfg` identity fields from `music.youtube.com/` HTML shell.
pub fn extract_ytcfg_scope(html: &str) -> SessionScope {
    let logged_in = extract_json_bool(html, "\"LOGGED_IN\"").unwrap_or(false);
    let client_version = extract_json_str(html, "\"INNERTUBE_CLIENT_VERSION\"")
        .unwrap_or_else(|| DEFAULT_WEB_REMIX_VERSION.to_string());
    let visitor_data = extract_json_str(html, "\"VISITOR_DATA\"");
    if !logged_in {
        return SessionScope {
            data_sync_id: None,
            page_id: None,
            auth_user: "0".to_string(),
            visitor_data,
            client_version,
        };
    }
    let data_sync_id = extract_json_str(html, "\"DATASYNC_ID\"")
        .map(|s| s.split("||").next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty());
    let page_id = extract_json_str(html, "\"DELEGATED_SESSION_ID\"");
    let auth_user = extract_json_str(html, "\"SESSION_INDEX\"")
        .or_else(|| extract_json_scalar(html, "\"SESSION_INDEX\""))
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or_else(|| "0".to_string());

    SessionScope {
        data_sync_id,
        page_id,
        auth_user,
        visitor_data,
        client_version,
    }
}

fn extract_json_str(src: &str, key: &str) -> Option<String> {
    let idx = src.find(key)?;
    let rest = &src[idx + key.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let q = after.strip_prefix('"')?;
    let end = q.find('"')?;
    let val = q[..end].trim();
    (!val.is_empty()).then(|| val.to_string())
}

fn extract_json_scalar(src: &str, key: &str) -> Option<String> {
    let idx = src.find(key)?;
    let rest = &src[idx + key.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let end = after
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(after.len());
    let val = after[..end].trim();
    (!val.is_empty()).then(|| val.to_string())
}

fn extract_json_bool(src: &str, key: &str) -> Option<bool> {
    match extract_json_scalar(src, key)?.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn extract_sts_from_js(js: &str) -> Option<u32> {
    for marker in ["signatureTimestamp:", "\"signatureTimestamp\":"] {
        if let Some(idx) = js.find(marker) {
            let after = js[idx + marker.len()..].trim_start();
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = digits.parse::<u32>() {
                if v > 10_000 {
                    return Some(v);
                }
            }
        }
    }
    None
}

impl YtmClient {
    pub fn select_channel(
        &self,
        page_id: Option<String>,
        data_sync_id: Option<String>,
        auth_user: Option<String>,
    ) {
        if let Ok(mut g) = self.channel_override.write() {
            if page_id.is_none() && data_sync_id.is_none() {
                *g = None;
            } else {
                *g = Some(ChannelSelection {
                    page_id,
                    data_sync_id,
                    auth_user,
                });
            }
        }
    }

    pub async fn clear_session_cache(&self) {
        let mut g = self.session_cache.lock().await;
        *g = None;
    }

    pub(crate) async fn ensure_session_scope(&self, cookie: Option<&str>) -> SessionScope {
        let clean = cookie.map(str::trim).filter(|s| !s.is_empty());
        let mut scope = SessionScope {
            client_version: DEFAULT_WEB_REMIX_VERSION.to_string(),
            auth_user: "0".to_string(),
            ..Default::default()
        };

        if let Some(c) = clean {
            let mut cache = self.session_cache.lock().await;
            let hit = cache
                .as_ref()
                .filter(|entry| entry.cookie == c && entry.fetched_at.elapsed() < Duration::from_secs(3600))
                .map(|entry| entry.scope.clone());
            if let Some(s) = hit {
                scope = s;
            } else {
                if let Ok(resp) = self
                    .http
                    .get(format!("{YTM_ORIGIN}/"))
                    .timeout(Duration::from_secs(6))
                    .header("User-Agent", crate::USER_AGENT)
                    .header("Accept-Language", "en-US,en;q=0.9")
                    .header("Cookie", c)
                    .send()
                    .await
                {
                    if let Ok(html) = resp.text().await {
                        let parsed = extract_ytcfg_scope(&html);
                        *cache = Some(CachedSessionScope {
                            cookie: c.to_string(),
                            fetched_at: Instant::now(),
                            scope: parsed.clone(),
                        });
                        scope = parsed;
                    }
                }
            }
        }

        if let Ok(ov) = self.channel_override.read() {
            if let Some(sel) = ov.as_ref() {
                scope.page_id = sel.page_id.clone();
                scope.data_sync_id = sel.data_sync_id.clone();
                if let Some(ref au) = sel.auth_user {
                    scope.auth_user = au.clone();
                }
            }
        }
        if scope.visitor_data.is_none() {
            scope.visitor_data = self.get_or_fetch_visitor_data().await;
        }
        scope
    }

    /// Returns Google / Brand Channel accounts accessible under this YTM cookie.
    pub async fn account_channels(&self, cookie: &str) -> YtmResult<Vec<ChannelOption>> {
        if cookie.trim().is_empty() {
            return Ok(Vec::new());
        }
        let body = json!({
            "context": self.scoped_context(cookie).await,
        });
        let raw = self.post_ytm(YTM_ACCOUNTS_LIST_URL, body, Some(cookie)).await?;
        let mut out = Vec::new();
        collect_account_items(&raw, &mut out);
        Ok(out)
    }

    pub async fn browse_with_params(
        &self,
        browse_id: &str,
        params: Option<&str>,
        cookie: Option<&str>,
    ) -> YtmResult<BrowsePage> {
        // Mix / Radio collections (RD... / VLRD...) often return empty browse bodies and
        // live directly on the player `/next` queue just like mobile's `mixQueue`.
        let clean_mix = browse_id
            .trim_start_matches("VL")
            .starts_with("RD");
        let mut payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "browseId": browse_id,
        });
        if let Some(p) = params.filter(|s| !s.trim().is_empty()) {
            payload["params"] = Value::String(p.to_string());
        }
        let raw = self.post_ytm(YTM_BROWSE_URL, payload, cookie).await?;
        let mut page = parse_browse_page(&raw, 720);

        if clean_mix && page.tracks.is_empty() {
            if let Ok(mix_tracks) = self.mix_queue(browse_id.trim_start_matches("VL"), cookie).await {
                if !mix_tracks.is_empty() {
                    if page.thumbnail_url.is_none() {
                        page.thumbnail_url = mix_tracks.iter().find_map(|t| t.thumbnail_url.clone());
                    }
                    page.tracks = mix_tracks;
                    return Ok(page);
                }
            }
        }

        // Automatically page playlists / liked / history up to 2 extra pages (~300 items)
        if !page.tracks.is_empty() || browse_id == "FEmusic_liked_playlists" {
            let mut hops = 0;
            while let Some(tok) = page.continuation.clone() {
                if hops >= 2 {
                    break;
                }
                hops += 1;
                let Ok(next_page) = self.browse_continuation(&tok, cookie).await else {
                    break;
                };
                if next_page.tracks.is_empty() && next_page.sections.is_empty() {
                    page.continuation = None;
                    break;
                }
                page.tracks.extend(next_page.tracks);
                for sec in next_page.sections {
                    if !sec.items.is_empty() {
                        page.sections.push(sec);
                    }
                }
                page.continuation = next_page.continuation;
            }
        }

        if browse_id == "FEmusic_home" {
            crate::filter_discovery(&mut page);
        } else if browse_id.starts_with("UC") && params.is_none() {
            self.expand_artist_discography_sections(&mut page, cookie).await;
        }
        Ok(page)
    }

    /// Expands an artist channel's horizontal `Albums` and `Singles & EPs` preview shelves into
    /// their full discographies concurrently so zero releases, EPs, or singles are missing.
    async fn expand_artist_discography_sections(&self, page: &mut BrowsePage, cookie: Option<&str>) {
        let mut targets: Vec<(usize, String, Option<String>)> = Vec::new();
        for (idx, sec) in page.sections.iter().enumerate() {
            let low = sec.title.trim().to_lowercase();
            let is_discography = low == "albums"
                || low == "singles & eps"
                || low == "singles and eps"
                || low == "singles"
                || low == "eps";
            if is_discography {
                if let Some(ref bid) = sec.more_browse_id {
                    if !bid.is_empty() && !bid.starts_with("UC") {
                        targets.push((idx, bid.clone(), sec.more_params.clone()));
                    } else if !bid.is_empty() && sec.more_params.is_some() {
                        targets.push((idx, bid.clone(), sec.more_params.clone()));
                    }
                }
            }
        }
        if targets.is_empty() {
            return;
        }

        let fetches = targets.into_iter().map(|(idx, bid, prm)| async move {
            let mut payload = json!({
                "context": self.scoped_context_opt(cookie).await,
                "browseId": bid,
            });
            if let Some(p) = prm.as_deref().filter(|s| !s.trim().is_empty()) {
                payload["params"] = Value::String(p.to_string());
            }
            let Ok(Ok(raw)) = tokio::time::timeout(
                Duration::from_millis(4500),
                self.post_ytm(YTM_BROWSE_URL, payload, cookie),
            )
            .await
            else {
                return (idx, Vec::new());
            };
            let mut sub = parse_browse_page(&raw, 720);
            let mut items: Vec<ShelfItem> = sub
                .sections
                .into_iter()
                .flat_map(|s| s.items)
                .collect();
            let mut hops = 0usize;
            while let Some(tok) = sub.continuation.take() {
                if hops >= 3 {
                    break;
                }
                hops += 1;
                let Ok(Ok(next_sub)) = tokio::time::timeout(
                    Duration::from_millis(3000),
                    self.browse_continuation(&tok, cookie),
                )
                .await
                else {
                    break;
                };
                let added: Vec<ShelfItem> = next_sub
                    .sections
                    .into_iter()
                    .flat_map(|s| s.items)
                    .collect();
                if added.is_empty() {
                    break;
                }
                items.extend(added);
                sub.continuation = next_sub.continuation;
            }
            (idx, items)
        });

        let results = futures_join_all_bounded(fetches).await;
        for (idx, full_items) in results {
            if let Some(sec) = page.sections.get_mut(idx) {
                if full_items.len() > sec.items.len() {
                    let mut seen = std::collections::HashSet::new();
                    let mut merged = Vec::with_capacity(full_items.len());
                    for item in full_items.into_iter().chain(sec.items.drain(..)) {
                        let key = item
                            .browse_id
                            .clone()
                            .or_else(|| item.playlist_id.clone())
                            .unwrap_or_else(|| item.title.to_lowercase());
                        if seen.insert(key) {
                            merged.push(item);
                        }
                    }
                    sec.items = merged;
                    sec.more_browse_id = None;
                    sec.more_params = None;
                }
            }
        }
    }

    pub async fn browse_continuation(
        &self,
        token: &str,
        cookie: Option<&str>,
    ) -> YtmResult<BrowsePage> {
        let url = format!(
            "{YTM_BROWSE_URL}&ctoken={}&continuation={}&type=next",
            url_encode(token),
            url_encode(token)
        );
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "continuation": token,
        });
        let raw = self.post_ytm(&url, payload, cookie).await?;
        Ok(parse_browse_page(&raw, 720))
    }

    pub async fn charts(&self, country: Option<&str>, cookie: Option<&str>) -> YtmResult<BrowsePage> {
        let mut payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "browseId": "FEmusic_charts",
        });
        if let Some(c) = country.filter(|s| s.len() == 2) {
            payload["formData"] = json!({ "selectedValues": [c.to_uppercase()] });
        }
        let raw = self.post_ytm(YTM_BROWSE_URL, payload, cookie).await?;
        Ok(parse_browse_page(&raw, 720))
    }

    pub async fn mix_queue(&self, playlist_id: &str, cookie: Option<&str>) -> YtmResult<Vec<Track>> {
        let pid = playlist_id.trim_start_matches("VL");
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "playlistId": pid,
            "isAudioOnly": true,
        });
        let raw = self.post_ytm(crate::YTM_NEXT_URL, payload, cookie).await?;
        Ok(parse_next_tracks(&raw, 544))
    }

    /// Anonymous search query typeahead completions (does not pollute Google search history).
    pub async fn search_suggestions(&self, input: &str) -> YtmResult<Vec<String>> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let payload = json!({
            "context": self.base_context(),
            "input": trimmed,
        });
        let raw = self.post_ytm(YTM_SUGGESTIONS_URL, payload, None).await?;
        let mut suggestions = Vec::new();
        collect_suggestion_strings(&raw, &mut suggestions);
        Ok(suggestions)
    }

    pub async fn rate_ytm_track(&self, video_id: &str, liked: bool, cookie: &str) -> YtmResult<()> {
        if cookie.trim().is_empty() {
            return Err(YtmError::Parse("Sign in to YouTube Music to sync likes".into()));
        }
        let ep = if liked { "like/like" } else { "like/removelike" };
        let url = format!("https://music.youtube.com/youtubei/v1/{ep}?prettyPrint=false");
        let payload = json!({
            "context": self.scoped_context(cookie).await,
            "target": { "videoId": video_id },
        });
        let raw = self.post_ytm(&url, payload, Some(cookie)).await?;
        check_innertube_error(&raw)?;
        Ok(())
    }

    pub async fn rate_ytm_playlist(
        &self,
        playlist_id: &str,
        saved: bool,
        cookie: &str,
    ) -> YtmResult<()> {
        if cookie.trim().is_empty() {
            return Err(YtmError::Parse("Sign in to YouTube Music to save collections".into()));
        }
        let ep = if saved { "like/like" } else { "like/removelike" };
        let url = format!("https://music.youtube.com/youtubei/v1/{ep}?prettyPrint=false");
        let payload = json!({
            "context": self.scoped_context(cookie).await,
            "target": { "playlistId": playlist_id.trim_start_matches("VL") },
        });
        let raw = self.post_ytm(&url, payload, Some(cookie)).await?;
        check_innertube_error(&raw)?;
        Ok(())
    }

    pub async fn set_ytm_subscribed(
        &self,
        channel_id: &str,
        subscribed: bool,
        cookie: &str,
    ) -> YtmResult<()> {
        if cookie.trim().is_empty() {
            return Err(YtmError::Parse("Sign in to YouTube Music to subscribe".into()));
        }
        let ep = if subscribed {
            "subscription/subscribe"
        } else {
            "subscription/unsubscribe"
        };
        let url = format!("https://music.youtube.com/youtubei/v1/{ep}?prettyPrint=false");
        let payload = json!({
            "context": self.scoped_context(cookie).await,
            "channelIds": [channel_id],
        });
        let raw = self.post_ytm(&url, payload, Some(cookie)).await?;
        check_innertube_error(&raw)?;
        Ok(())
    }

    pub async fn fetch_ytm_liked_songs(&self, cookie: &str) -> YtmResult<Vec<Track>> {
        let page = self.browse_with_params("VLLM", None, Some(cookie)).await?;
        Ok(page.tracks)
    }

    pub async fn fetch_ytm_library_items(
        &self,
        browse_id: &str,
        cookie: &str,
    ) -> YtmResult<Vec<ShelfItem>> {
        let page = self.browse_with_params(browse_id, None, Some(cookie)).await?;
        let mut items: Vec<ShelfItem> = page
            .sections
            .into_iter()
            .flat_map(|s| s.items)
            .filter(|i| i.browse_id.is_some())
            .collect();
        if items.is_empty() && browse_id == "FEmusic_liked_playlists" {
            let landing = self
                .browse_with_params("FEmusic_library_landing", None, Some(cookie))
                .await?;
            items = landing
                .sections
                .into_iter()
                .flat_map(|s| s.items)
                .filter(|i| i.browse_id.as_deref().is_some_and(|b| b.starts_with("VL")))
                .collect();
        }
        Ok(items)
    }

    async fn get_signature_timestamp(&self) -> Option<u32> {
        {
            let guard = self.sig_ts_cache.lock().await;
            if let Some((at, sts)) = *guard {
                if at.elapsed() < Duration::from_secs(6 * 3600) {
                    return Some(sts);
                }
            }
        }
        let iframe = self
            .http
            .get("https://www.youtube.com/iframe_api")
            .timeout(Duration::from_secs(5))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await
            .ok()?
            .text()
            .await
            .ok()?;
        let base_js_url = iframe.split("src=\"").find_map(|chunk| {
            let url = chunk.split('"').next()?;
            (url.contains("player") && url.contains(".js")).then(|| {
                if url.starts_with("//") {
                    format!("https:{url}")
                } else if url.starts_with('/') {
                    format!("https://www.youtube.com{url}")
                } else {
                    url.to_string()
                }
            })
        })?;
        let js = self
            .http
            .get(base_js_url)
            .timeout(Duration::from_secs(7))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await
            .ok()?
            .text()
            .await
            .ok()?;
        let sts = extract_sts_from_js(&js)?;
        let mut guard = self.sig_ts_cache.lock().await;
        *guard = Some((Instant::now(), sts));
        Some(sts)
    }

    /// Fires YouTube Music's three playback tracking pings (`playback`, `atr`, `watchtime`) with
    /// full `SessionScope` auth so listens count in YouTube Music History and feed recommendations.
    pub async fn report_ytm_playback(
        &self,
        video_id: &str,
        cookie: &str,
        watched_sec: u32,
    ) -> YtmResult<()> {
        if cookie.trim().is_empty() {
            return Ok(());
        }
        let scope = self.ensure_session_scope(Some(cookie)).await;
        let sts = self.get_signature_timestamp().await;
        let mut cpc = json!({
            "html5Preference": "HTML5_PREF_WANTS",
            "referer": format!("{YTM_ORIGIN}/watch?v={video_id}"),
        });
        if let Some(ts) = sts {
            cpc["signatureTimestamp"] = Value::Number(ts.into());
        }
        let payload = json!({
            "context": self.build_context_for_scope(&scope),
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
            "playbackContext": { "contentPlaybackContext": cpc },
        });
        let resp = self.post_ytm(YTM_PLAYER_URL, payload, Some(cookie)).await?;
        let Some(tracking) = resp.get("playbackTracking").and_then(Value::as_object) else {
            return Err(YtmError::Parse("history tracking unavailable".into()));
        };
        let Some(playback_url) = tracking
            .get("videostatsPlaybackUrl")
            .and_then(|v| v.get("baseUrl"))
            .and_then(Value::as_str)
        else {
            return Err(YtmError::Parse("history playback URL unavailable".into()));
        };

        let cpn: String = {
            let alphabet = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(1);
            let mut x = (nanos as u64) ^ (watched_sec as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            (0..16)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    alphabet[(x as usize) % alphabet.len()] as char
                })
                .collect()
        };

        let cr = self.get_country_code();
        let send_stats = |base_url: String, extra: Vec<(&'static str, String)>| {
            let http = self.http.clone();
            let scope = scope.clone();
            let cpn = cpn.clone();
            let cr = cr.clone();
            let cookie = cookie.to_string();
            async move {
                let mut parsed = url::Url::parse(&base_url)
                    .map_err(|_| YtmError::Parse("invalid history URL".into()))?;
                if parsed.scheme() != "https" || !matches!(parsed.host_str(), Some("s.youtube.com" | "www.youtube.com" | "music.youtube.com" | "youtube.com")) {
                    return Err(YtmError::Parse("unexpected history URL origin".into()));
                }
                {
                    let mut pairs = parsed.query_pairs_mut();
                    pairs.append_pair("ver", "2");
                    pairs.append_pair("c", "WEB_REMIX");
                    pairs.append_pair("cver", &scope.client_version);
                    pairs.append_pair("cpn", &cpn);
                    pairs.append_pair("cplayer", "UNIPLAYER");
                    pairs.append_pair("cbr", "Chrome");
                    pairs.append_pair("cbrver", "135.0.0.0");
                    pairs.append_pair("cos", "Windows");
                    pairs.append_pair("cosver", "10.0");
                    pairs.append_pair("hl", "en_US");
                    pairs.append_pair("cr", &cr);
                    for (k, v) in extra {
                        pairs.append_pair(k, &v);
                    }
                }
                let mut req = http
                    .get(parsed)
                    .timeout(Duration::from_secs(6))
                    .header("Origin", YTM_ORIGIN)
                    .header("X-Origin", YTM_ORIGIN)
                    .header("Referer", format!("{YTM_ORIGIN}/"))
                    .header("User-Agent", crate::USER_AGENT)
                    .header("Cookie", &cookie)
                    .header("X-Goog-AuthUser", &scope.auth_user);
                if let Some(ref vd) = scope.visitor_data {
                    req = req.header("X-Goog-Visitor-Id", vd);
                }
                if let Some(ref pid) = scope.page_id {
                    req = req.header("X-Goog-PageId", pid);
                }
                if let Some(auth) = sapisid_hash_header(&cookie, YTM_ORIGIN) {
                    req = req.header("Authorization", auth);
                }
                req.send().await?.error_for_status()?;
                Ok::<(), YtmError>(())
            }
        };

        send_stats(playback_url.to_string(), vec![]).await?;
        if let Some(atr_url) = tracking
            .get("atrUrl")
            .and_then(|v| v.get("baseUrl"))
            .and_then(Value::as_str)
        {
            if let Ok(mut u) = url::Url::parse(atr_url) {
                if u.scheme() != "https" || !matches!(u.host_str(), Some("s.youtube.com" | "www.youtube.com" | "music.youtube.com" | "youtube.com")) {
                    return Err(YtmError::Parse("unexpected history URL origin".into()));
                }
                u.query_pairs_mut().append_pair("cpn", &cpn);
                let mut req = self
                    .http
                    .get(u)
                    .timeout(Duration::from_secs(5))
                    .header("Origin", YTM_ORIGIN)
                    .header("Referer", format!("{YTM_ORIGIN}/"))
                    .header("User-Agent", crate::USER_AGENT)
                    .header("Cookie", cookie)
                    .header("X-Goog-AuthUser", &scope.auth_user);
                if let Some(ref vd) = scope.visitor_data {
                    req = req.header("X-Goog-Visitor-Id", vd);
                }
                if let Some(ref pid) = scope.page_id {
                    req = req.header("X-Goog-PageId", pid);
                }
                if let Some(auth) = sapisid_hash_header(cookie, YTM_ORIGIN) {
                    req = req.header("Authorization", auth);
                }
                req.send().await?.error_for_status()?;
            }
        }
        if let Some(wt_url) = tracking
            .get("videostatsWatchtimeUrl")
            .and_then(|v| v.get("baseUrl"))
            .and_then(Value::as_str)
        {
            let secs = watched_sec.to_string();
            send_stats(
                wt_url.to_string(),
                vec![
                    ("st", "0".to_string()),
                    ("et", secs.clone()),
                    ("cmt", secs),
                    ("state", "playing".to_string()),
                ],
            )
            .await?;
        }
        Ok(())
    }

    /// Fetches YouTube Music native lyrics (`browse` lyrics tab or YouTube captions `get_transcript`).
    pub async fn fetch_ytm_native_lyrics(&self, video_id: &str) -> Option<(Option<String>, String)> {
        let next_payload = json!({
            "context": self.base_context(),
            "videoId": video_id,
            "isAudioOnly": true,
        });
        if let Ok(next_raw) = self.post_ytm(crate::YTM_NEXT_URL, next_payload, None).await {
            if let Some(tabs) = next_raw
                .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs")
                .and_then(Value::as_array)
            {
                for tab in tabs {
                    let browse_id = tab
                        .pointer("/tabRenderer/endpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if browse_id.starts_with("MPLYt_") {
                        let b_payload = json!({
                            "context": self.base_context(),
                            "browseId": browse_id,
                        });
                        if let Ok(b_raw) = self.post_ytm(YTM_BROWSE_URL, b_payload, None).await {
                            if let Some(text) = find_lyrics_shelf_text(&b_raw) {
                                return Some((None, text));
                            }
                        }
                    }
                }
            }
        }

        // Fallback to YouTube `get_transcript` protobuf payload: field 1 (wire 2), length, bytes
        let vb = video_id.as_bytes();
        if vb.len() == 11 {
            use base64::Engine;
            let mut raw_pb = Vec::with_capacity(13);
            raw_pb.push(10);
            raw_pb.push(vb.len() as u8);
            raw_pb.extend_from_slice(vb);
            let params = base64::engine::general_purpose::STANDARD.encode(raw_pb);
            let payload = json!({
                "context": self.base_context(),
                "params": params,
            });
            if let Ok(tr) = self.post_ytm(YTM_TRANSCRIPT_URL, payload, None).await {
                if let Some(lrc) = extract_transcript_as_lrc(&tr) {
                    return Some((Some(lrc), String::new()));
                }
            }
        }
        None
    }

    pub(crate) async fn scoped_context(&self, cookie: &str) -> Value {
        let scope = self.ensure_session_scope(Some(cookie)).await;
        self.build_context_for_scope(&scope)
    }

    pub(crate) async fn scoped_context_opt(&self, cookie: Option<&str>) -> Value {
        let scope = self.ensure_session_scope(cookie).await;
        self.build_context_for_scope(&scope)
    }

    pub(crate) fn build_context_for_scope(&self, scope: &SessionScope) -> Value {
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": scope.client_version,
            "hl": "en",
            "gl": self.get_country_code(),
        });
        if let Some(ref vd) = scope.visitor_data {
            client["visitorData"] = Value::String(vd.clone());
        }
        let mut user = json!({ "lockedSafetyMode": false });
        if let Some(ref ds) = scope.data_sync_id {
            user["onBehalfOfUser"] = Value::String(ds.clone());
        }
        json!({
            "client": client,
            "user": user,
            "request": { "useSsl": true },
        })
    }
}

async fn futures_join_all_bounded<F, T>(futs: impl IntoIterator<Item = F>) -> Vec<T>
where
    F: std::future::Future<Output = T>,
{
    let mut vec_futs: Vec<_> = futs.into_iter().map(Box::pin).collect();
    let mut out = Vec::with_capacity(vec_futs.len());
    match vec_futs.len() {
        0 => {}
        1 => {
            out.push(vec_futs.remove(0).await);
        }
        2 => {
            let b = vec_futs.remove(1);
            let a = vec_futs.remove(0);
            let (ra, rb) = tokio::join!(a, b);
            out.push(ra);
            out.push(rb);
        }
        3 => {
            let c = vec_futs.remove(2);
            let b = vec_futs.remove(1);
            let a = vec_futs.remove(0);
            let (ra, rb, rc) = tokio::join!(a, b, c);
            out.push(ra);
            out.push(rb);
            out.push(rc);
        }
        _ => {
            for f in vec_futs {
                out.push(f.await);
            }
        }
    }
    out
}

fn check_innertube_error(raw: &Value) -> YtmResult<()> {
    if let Some(err) = raw.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("YouTube Music refused the request");
        return Err(YtmError::Parse(msg.to_string()));
    }
    Ok(())
}

fn collect_account_items(node: &Value, out: &mut Vec<ChannelOption>) {
    match node {
        Value::Object(map) => {
            if let Some(item) = map.get("accountItemRenderer") {
                if let Some(name) = item.get("accountName").and_then(runs_text) {
                    let handle = item
                        .get("channelHandle")
                        .and_then(runs_text)
                        .or_else(|| item.get("accountByline").and_then(runs_text))
                        .unwrap_or_default();
                    let avatar = item
                        .pointer("/accountPhoto/thumbnails")
                        .and_then(Value::as_array)
                        .and_then(|arr| arr.last())
                        .and_then(|v| v.get("url"))
                        .and_then(Value::as_str)
                        .map(|u| upgrade_artwork_url(u, 256));
                    let tokens = item.pointer("/serviceEndpoint/selectActiveIdentityEndpoint/supportedTokens");
                    let mut page_id = None;
                    let mut data_sync_id = None;
                    let mut auth_user = None;
                    if let Some(arr) = tokens.and_then(Value::as_array) {
                        for tok in arr {
                            if let Some(p) = tok.pointer("/pageIdToken/pageId").and_then(Value::as_str) {
                                page_id = Some(p.to_string());
                            }
                            if let Some(d) = tok
                                .pointer("/datasyncIdToken/datasyncIdToken")
                                .and_then(Value::as_str)
                            {
                                data_sync_id = Some(
                                    d.split("||").next().unwrap_or(d).to_string(),
                                );
                            }
                            if let Some(idx) = tok
                                .pointer("/accountSigninStatusToken/sessionIndex")
                                .and_then(Value::as_str)
                            {
                                auth_user = Some(idx.to_string());
                            }
                        }
                    }
                    let selected = item.get("isSelected").and_then(Value::as_bool).unwrap_or(false);
                    out.push(ChannelOption {
                        name,
                        handle,
                        avatar_url: avatar,
                        page_id,
                        data_sync_id,
                        auth_user,
                        selected,
                    });
                }
            }
            for v in map.values() {
                collect_account_items(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_account_items(v, out);
            }
        }
        _ => {}
    }
}

fn collect_suggestion_strings(node: &Value, out: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            if let Some(sug) = map.get("searchSuggestionRenderer") {
                if let Some(q) = sug
                    .pointer("/navigationEndpoint/searchEndpoint/query")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .or_else(|| sug.get("suggestion").and_then(runs_text))
                {
                    if !out.contains(&q) {
                        out.push(q);
                    }
                }
            }
            for v in map.values() {
                collect_suggestion_strings(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_suggestion_strings(v, out);
            }
        }
        _ => {}
    }
}

fn find_lyrics_shelf_text(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(shelf) = map.get("musicDescriptionShelfRenderer") {
                if let Some(txt) = shelf.get("description").and_then(runs_text) {
                    if !txt.trim().is_empty() {
                        return Some(txt);
                    }
                }
            }
            for v in map.values() {
                if let Some(found) = find_lyrics_shelf_text(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_lyrics_shelf_text),
        _ => None,
    }
}

fn extract_transcript_as_lrc(root: &Value) -> Option<String> {
    let mut cands = Vec::new();
    collect_cue_renderers(root, &mut cands);
    if cands.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (start_ms, text) in cands {
        let m = start_ms / 60_000;
        let s = (start_ms % 60_000) / 1000;
        let cs = (start_ms % 1000) / 10;
        out.push_str(&format!("[{m:02}:{s:02}.{cs:02}]{text}\n"));
    }
    (!out.is_empty()).then_some(out)
}

fn collect_cue_renderers(node: &Value, out: &mut Vec<(u64, String)>) {
    match node {
        Value::Object(map) => {
            if let Some(seg) = map.get("transcriptSegmentRenderer") {
                if let Some(start_ms) = seg
                    .get("startMs")
                    .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
                {
                    if let Some(txt) = seg.get("snippet").and_then(runs_text) {
                        let clean = txt.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !clean.is_empty() {
                            out.push((start_ms, clean));
                        }
                    }
                }
            }
            for v in map.values() {
                collect_cue_renderers(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_cue_renderers(v, out);
            }
        }
        _ => {}
    }
}

fn url_encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}
