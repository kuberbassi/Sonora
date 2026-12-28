mod select;
pub use self::select::*;
use self::select::{verified_aac_bitrate, streaming_data_has_cipher};
use crate::cipher::{CipherOp, decipher_stream_url};
use crate::crypto::sapisid_hash_header;
use crate::{YTM_NEXT_URL, YtmClient, YtmError, YtmResult, parse_music_video_counterpart};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sonora_model::ResolvedStream;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PoTokenBundle {
    pub player_po_token: Option<String>,
    pub streaming_po_token: Option<String>,
    pub visitor_data: Option<String>,
}

/// Inserts `serviceIntegrityDimensions.poToken` when a non-empty player token is provided.
pub fn apply_potoken_to_payload(payload: &mut Value, player_pot: Option<&str>) {
    if let Some(tok) = player_pot.map(str::trim).filter(|s| !s.is_empty()) {
        payload["serviceIntegrityDimensions"] = json!({ "poToken": tok });
    }
}

/// Appends `pot=<token>` to a media URL when absent, preserving existing params and fragments.
pub fn attach_stream_po_token(url: &str, streaming_pot: Option<&str>) -> String {
    let Some(tok) = streaming_pot.map(str::trim).filter(|s| !s.is_empty()) else {
        return url.to_string();
    };
    let Ok(mut parsed) = url::Url::parse(url) else {
        return url.to_string();
    };
    if parsed.query_pairs().any(|(k, _)| k == "pot") {
        return url.to_string();
    }
    parsed.query_pairs_mut().append_pair("pot", tok);
    parsed.into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtPrepResult {
    pub signature_timestamp: Option<u32>,
    pub session_pot: Option<String>,
    pub stream_pot: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtCipherInput {
    pub url: Option<String>,
    pub signature_cipher: Option<String>,
}

pub type YtPrepFn = Arc<
    dyn Fn(String, Option<String>) -> Pin<Box<dyn Future<Output = Option<YtPrepResult>> + Send>>
        + Send
        + Sync,
>;
pub type YtDecipherFn = Arc<
    dyn Fn(Vec<YtCipherInput>) -> Pin<Box<dyn Future<Output = Option<Vec<String>>> + Send>>
        + Send
        + Sync,
>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProbeReachability {
    Unreachable,
    ShortRangeOnly,
    FullRange,
}

struct ClientPlayerOutcome {
    candidates: Vec<ResolvedStream>,
    reason: String,
    mux: Option<ResolvedStream>,
    title: Option<String>,
    author: Option<String>,
    duration_sec: Option<u32>,
}

fn is_live_hls_stream(stream: &ResolvedStream) -> bool {
    stream.mime_type.eq_ignore_ascii_case("application/vnd.apple.mpegurl")
        || stream.source_label.starts_with("LIVE")
}

/// Device clients MUST hit `www.youtube.com/youtubei/v1/player` (not `music.youtube.com`),
/// matching `Innertube.kt`'s `PlayerClient.apiBase()`.
const YT_PLAYER_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const VISITOR_TTL: Duration = Duration::from_secs(60 * 60);
const PLAYER_JS_TTL: Duration = Duration::from_secs(6 * 60 * 60);

struct ClientProfile {
    name: &'static str,
    version: &'static str,
    client_id: &'static str,
    user_agent: &'static str,
    os_name: Option<&'static str>,
    os_version: Option<&'static str>,
    device_make: Option<&'static str>,
    device_model: Option<&'static str>,
    android_sdk: Option<u32>,
    origin: Option<&'static str>,
}

const STREAM_CLIENTS: &[ClientProfile] = &[
    ClientProfile {
        name: "VISIONOS",
        version: "0.1",
        client_id: "101",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_6) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15",
        os_name: Some("VISION_OS"),
        os_version: Some("1.3"),
        device_make: Some("Apple"),
        device_model: Some("RealityDevice14,1"),
        android_sdk: None,
        origin: None,
    },
    ClientProfile {
        name: "ANDROID_MUSIC",
        version: "8.39.42",
        client_id: "21",
        user_agent: "com.google.android.apps.youtube.music/8.39.42 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002) gzip",
        os_name: Some("Android"),
        os_version: Some("15"),
        device_make: Some("Google"),
        device_model: Some("Pixel 9 Pro"),
        android_sdk: Some(35),
        origin: None,
    },
    ClientProfile {
        name: "TVHTML5",
        version: "7.20260707.07.00",
        client_id: "7",
        user_agent: "Mozilla/5.0(SMART-TV; Linux; Tizen 4.0.0.2) AppleWebkit/605.1.15 (KHTML, like Gecko) SamsungBrowser/9.2 TV Safari/605.1.15",
        os_name: None,
        os_version: None,
        device_make: None,
        device_model: None,
        android_sdk: None,
        origin: Some("https://www.youtube.com"),
    },
    ClientProfile {
        name: "ANDROID_VR",
        version: "1.65.10",
        client_id: "28",
        user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
        os_name: Some("Android"),
        os_version: Some("12L"),
        device_make: Some("Oculus"),
        device_model: Some("Quest 3"),
        android_sdk: Some(32),
        origin: None,
    },
    ClientProfile {
        name: "IOS",
        version: "21.26.4",
        client_id: "5",
        user_agent: "com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        os_name: Some("iPhone"),
        os_version: Some("18.3.2.22D82"),
        device_make: Some("Apple"),
        device_model: Some("iPhone16,2"),
        android_sdk: None,
        origin: None,
    },
    ClientProfile {
        name: "IOS",
        version: "21.29.1",
        client_id: "5",
        user_agent: "com.google.ios.youtube/21.29.1 (iPhone16,2; U; CPU iOS 18_5 like Mac OS X;)",
        os_name: Some("iPhone"),
        os_version: Some("18.5.22F70"),
        device_make: Some("Apple"),
        device_model: Some("iPhone16,2"),
        android_sdk: None,
        origin: None,
    },
    ClientProfile {
        name: "ANDROID_VR",
        version: "1.43.32",
        client_id: "28",
        user_agent: "com.google.android.apps.youtube.vr.oculus/1.43.32 (Linux; U; Android 12; en_US; Quest 3; Build/SQ3A.220605.009.A1; Cronet/107.0.5284.2)",
        os_name: Some("Android"),
        os_version: Some("12"),
        device_make: Some("Oculus"),
        device_model: Some("Quest 3"),
        android_sdk: Some(32),
        origin: None,
    },
];

impl YtmClient {
    pub(crate) async fn get_or_fetch_visitor_data(&self) -> Option<String> {
        {
            let guard = self.visitor_cache.read().await;
            if let Some((at, val)) = guard.as_ref() {
                if at.elapsed() < VISITOR_TTL {
                    return Some(val.clone());
                }
            }
        }
        let fetched = self.fetch_visitor_data_fresh().await?;
        let mut guard = self.visitor_cache.write().await;
        *guard = Some((Instant::now(), fetched.clone()));
        Some(fetched)
    }

    async fn fetch_visitor_data_fresh(&self) -> Option<String> {
        let resp = self
            .http
            .get("https://www.youtube.com/sw.js_data")
            .timeout(Duration::from_secs(4))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await
            .ok()?;
        let text = resp.text().await.ok()?;
        let clean = text.trim_start_matches(")]}'").trim();
        let root: Value = serde_json::from_str(clean).ok()?;
        root.pointer("/0/2/0/0/13")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    }

    pub(crate) async fn get_or_fetch_cipher_ops(&self) -> Option<Vec<CipherOp>> {
        if let Ok(key_guard) = self.cipher_player_key.lock() {
            if let Some((at, ref key)) = *key_guard {
                if at.elapsed() < PLAYER_JS_TTL {
                    if let Ok(cache) = self.cipher_cache.lock() {
                        if let Some(ops) = cache.get(key) {
                            return Some(ops.to_vec());
                        }
                    }
                }
            }
        }

        let (player_key, js_url) = self.fetch_player_js_url().await?;
        if let Ok(cache) = self.cipher_cache.lock() {
            if let Some(ops) = cache.get(&player_key) {
                if let Ok(mut key_guard) = self.cipher_player_key.lock() {
                    *key_guard = Some((Instant::now(), player_key));
                }
                return Some(ops.to_vec());
            }
        }

        let resp = self
            .http
            .get(&js_url)
            .timeout(Duration::from_secs(6))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let js_text = resp.text().await.ok()?;
        let ops = {
            let mut cache = self.cipher_cache.lock().ok()?;
            cache.get_or_extract(&player_key, &js_text)?.to_vec()
        };
        if let Ok(mut key_guard) = self.cipher_player_key.lock() {
            *key_guard = Some((Instant::now(), player_key));
        }
        Some(ops)
    }

    async fn fetch_player_js_url(&self) -> Option<(String, String)> {
        for page_url in ["https://www.youtube.com/iframe_api", "https://music.youtube.com/"] {
            let Ok(resp) = self
                .http
                .get(page_url)
                .timeout(Duration::from_secs(4))
                .header("User-Agent", crate::USER_AGENT)
                .send()
                .await
            else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(body) = resp.text().await else {
                continue;
            };
            if let Some(found) = extract_player_js_url(&body) {
                return Some(found);
            }
        }
        None
    }

    /// Resolves a progressive HTTPS audio stream across Innertube device clients (`www.youtube.com`),
    /// preferring Lossless FLAC when `prefer_lossless` is enabled, with JioSaavn fallback.
    pub async fn resolve_stream(
        &self,
        video_id: &str,
        cookie: Option<&str>,
        lossless_addon_url: Option<&str>,
        jiosaavn_enabled: bool,
        track_hint: Option<(&str, &str)>,
    ) -> YtmResult<ResolvedStream> {
        self.resolve_stream_with_quality(
            video_id,
            cookie,
            lossless_addon_url,
            false,
            jiosaavn_enabled,
            track_hint,
        )
        .await
    }

    pub async fn resolve_stream_with_quality(
        &self,
        video_id: &str,
        cookie: Option<&str>,
        lossless_addon_url: Option<&str>,
        prefer_lossless: bool,
        jiosaavn_enabled: bool,
        track_hint: Option<(&str, &str)>,
    ) -> YtmResult<ResolvedStream> {
        self.resolve_stream_with_potoken(
            video_id,
            cookie,
            lossless_addon_url,
            prefer_lossless,
            jiosaavn_enabled,
            track_hint,
            None,
        )
        .await
    }

    pub async fn resolve_stream_with_potoken(
        &self,
        video_id: &str,
        cookie: Option<&str>,
        lossless_addon_url: Option<&str>,
        prefer_lossless: bool,
        jiosaavn_enabled: bool,
        track_hint: Option<(&str, &str)>,
        po_token: Option<&PoTokenBundle>,
    ) -> YtmResult<ResolvedStream> {
        let player_meta = if track_hint.is_some()
            && (prefer_lossless || jiosaavn_enabled)
        {
            self.fetch_track_player_meta(video_id).await
        } else {
            TrackPlayerMeta::default()
        };
        let expected_duration = if player_meta.is_live {
            None
        } else {
            player_meta.duration_sec
        };

        // Never hijack live streams or YouTube-only items whose duration couldn't be verified.
        if prefer_lossless && !player_meta.is_live && expected_duration.is_some() {
            if let (Some(base), Some((title, artist))) = (
                lossless_addon_url.map(str::trim).filter(|u| u.starts_with("https://")),
                track_hint,
            ) {
                if let Ok(Some(stream)) = self
                    .try_lossless_addon(base, video_id, title, artist, expected_duration)
                    .await
                {
                    return Ok(stream);
                }
            }
        }

        let visitor_override = po_token
            .and_then(|p| p.visitor_data.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let _player_pot = po_token.and_then(|p| p.player_po_token.as_deref());
        let _streaming_pot = po_token.and_then(|p| p.streaming_po_token.as_deref());

        // Prefer caller-supplied visitorData, then session-bound visitorData, then sw.js_data anonymous ID.
        let mut visitor = if visitor_override.is_some() {
            visitor_override
        } else if cookie.is_some_and(|c| !c.trim().is_empty()) {
            let scope = self.ensure_session_scope(cookie).await;
            if scope.visitor_data.is_some() {
                scope.visitor_data
            } else {
                self.get_or_fetch_visitor_data().await
            }
        } else {
            self.get_or_fetch_visitor_data().await
        };

        let last_winner = self.last_working_client.lock().ok().and_then(|g| *g);
        let mut ordered: Vec<&ClientProfile> = Vec::with_capacity(STREAM_CLIENTS.len());
        if let Some(winner) = last_winner {
            for p in STREAM_CLIENTS {
                if p.name == winner {
                    ordered.push(p);
                }
            }
        }
        for p in STREAM_CLIENTS {
            if last_winner != Some(p.name) {
                ordered.push(p);
            }
        }

        let mut last_err = String::from("No playable stream found");
        let mut refreshed_visitor = false;
        let has_cookie = cookie.is_some_and(|s| !s.trim().is_empty());
        let mut short_fallback: Option<ResolvedStream> = None;
        let mut mux_fallback: Option<ResolvedStream> = None;
        let mut music_premium_gated = false;
        let mut gated_title: Option<String> = None;
        let mut gated_artist: Option<String> = None;
        let mut gated_duration: Option<u32> = None;

        // Try WEB_REMIX with BotGuard PoToken + JS cipher solver first when desktop bridge is active,
        // so full-track audio streams bypass the unauthenticated 1 MB byte cap.
        if self.has_js_bridge() {
            if let Ok((candidates, _)) = self
                .request_web_remix_player(video_id, visitor.as_deref(), cookie, false)
                .await
            {
                for stream in candidates {
                    if stream.mime_type.starts_with("video/") {
                        if mux_fallback.is_none() {
                            mux_fallback = Some(stream);
                        }
                        continue;
                    }
                    if is_live_hls_stream(&stream) {
                        if self
                            .verify_hls_manifest_playable(
                                &stream.url,
                                &stream.user_agent,
                                stream.origin.as_deref(),
                            )
                            .await
                        {
                            return Ok(stream);
                        }
                        continue;
                    }
                    let probe = self
                        .probe_stream_reachability(
                            &stream.url,
                            &stream.user_agent,
                            stream.origin.as_deref(),
                            stream.duration_sec,
                        )
                        .await;
                    if probe == ProbeReachability::FullRange {
                        return Ok(stream);
                    }
                    if probe == ProbeReachability::ShortRangeOnly && short_fallback.is_none() {
                        short_fallback = Some(stream);
                    }
                }
            }
        }

        for profile in ordered {
            let mut try_cookie: Option<&str> = None;
            // Native device clients do not accept WEB_BOTGUARD PoTokens; keep Web tokens scoped to request_web_remix_player.
            let mut attempt_res = self
                .request_player_client(video_id, profile, visitor.as_deref(), try_cookie)
                .await;

            // If anonymous call failed with bot/login/age gate, mint a fresh visitor ID once OR retry with session cookie.
            if let Ok(ref outcome) = attempt_res {
                if outcome.candidates.is_empty() {
                    let r_low = outcome.reason.to_lowercase();
                    let looks_auth_or_bot = r_low.contains("sign in")
                        || r_low.contains("login")
                        || r_low.contains("bot")
                        || r_low.contains("age")
                        || r_low.contains("inappropriate")
                        || r_low.contains("reloaded")
                        || is_music_premium_reason(&outcome.reason);
                    if looks_auth_or_bot && has_cookie {
                        try_cookie = cookie;
                        attempt_res = self
                            .request_player_client(video_id, profile, visitor.as_deref(), try_cookie)
                            .await;
                    }
                    if let Ok(ref o2) = attempt_res {
                        if o2.candidates.is_empty() && !refreshed_visitor && (r_low.contains("bot") || r_low.contains("reloaded")) {
                            refreshed_visitor = true;
                            if let Some(fresh) = self.fetch_visitor_data_fresh().await {
                                let mut g = self.visitor_cache.write().await;
                                *g = Some((Instant::now(), fresh.clone()));
                                visitor = Some(fresh);
                                attempt_res = self
                                    .request_player_client(video_id, profile, visitor.as_deref(), try_cookie)
                                    .await;
                            }
                        }
                    }
                }
            }

            match attempt_res {
                Ok(outcome) => {
                    let ClientPlayerOutcome {
                        candidates,
                        reason,
                        mux: client_mux,
                        title,
                        author,
                        duration_sec,
                    } = outcome;
                    if mux_fallback.is_none() {
                        mux_fallback = client_mux;
                    }
                    if !candidates.is_empty() {
                        for stream in candidates {
                            if is_live_hls_stream(&stream) {
                                if self
                                    .verify_hls_manifest_playable(
                                        &stream.url,
                                        &stream.user_agent,
                                        stream.origin.as_deref(),
                                    )
                                    .await
                                {
                                    if let Ok(mut g) = self.last_working_client.lock() {
                                        *g = Some(profile.name);
                                    }
                                    return Ok(stream);
                                }
                                continue;
                            }
                            let probe = self
                                .probe_stream_reachability(
                                    &stream.url,
                                    &stream.user_agent,
                                    stream.origin.as_deref(),
                                    stream.duration_sec,
                                )
                                .await;
                            if probe == ProbeReachability::FullRange {
                                if let Ok(mut g) = self.last_working_client.lock() {
                                    *g = Some(profile.name);
                                }
                                return Ok(stream);
                            }
                            if probe == ProbeReachability::ShortRangeOnly && short_fallback.is_none() {
                                short_fallback = Some(stream);
                            }
                        }
                        // Only prefer this client as winner right away if it gave FullRange;
                        // continue checking subsequent clients so an edge-capped POP doesn't starve
                        // a full-length stream from TVHTML5 / ANDROID_VR / IOS.
                        last_err = format!("{} (all candidate chunks rejected)", profile.name);
                        if !reason.is_empty() && reason != "OK" {
                            last_err = format!("{} ({})", profile.name, reason);
                        }
                    } else if is_music_premium_reason(&reason) {
                        music_premium_gated = true;
                        if gated_title.is_none() {
                            gated_title = title;
                        }
                        if gated_artist.is_none() {
                            gated_artist = author;
                        }
                        if gated_duration.is_none() {
                            gated_duration = duration_sec;
                        }
                        last_err = reason;
                        break;
                    } else {
                        last_err = format!("{} ({})", profile.name, reason);
                    }
                }
                Err(e) => last_err = format!("{}: {e}", profile.name),
            }
        }

        // If adaptive YouTube streams stopped past 1 MB on this CDN POP, prefer full-length
        // lossless / JioSaavn 320 kbps sources before settling for a short-range adaptive stream.
        // Never substitute external audio for live streams or items without a verified duration.
        let effective_hint: Option<(&str, &str)> = track_hint.or_else(|| {
            match (gated_title.as_deref(), gated_artist.as_deref()) {
                (Some(t), Some(a)) => Some((t, a)),
                _ => None,
            }
        });
        let fallback_duration = expected_duration
            .or(gated_duration)
            .or_else(|| short_fallback.as_ref().and_then(|s| s.duration_sec))
            .or_else(|| mux_fallback.as_ref().and_then(|s| s.duration_sec));
        let allow_external_fallback = !player_meta.is_live && fallback_duration.is_some();
        if !prefer_lossless && allow_external_fallback {
            if let (Some(base), Some((title, artist))) = (
                lossless_addon_url.map(str::trim).filter(|u| u.starts_with("https://")),
                effective_hint,
            ) {
                if let Ok(Some(stream)) = self
                    .try_lossless_addon(base, video_id, title, artist, fallback_duration)
                    .await
                {
                    return Ok(stream);
                }
            }
        }

        if jiosaavn_enabled && allow_external_fallback {
            if let Some((title, artist)) = effective_hint {
                if let Ok(Some(stream)) = self
                    .try_jiosaavn(video_id, title, artist, fallback_duration)
                    .await
                {
                    return Ok(stream);
                }
            }
        }

        if music_premium_gated && !player_meta.is_live {
            if let Some((title, artist)) = effective_hint {
                if let Some(alt_stream) = self
                    .find_free_youtube_alternate(
                        video_id,
                        title,
                        artist,
                        fallback_duration,
                        visitor.as_deref(),
                    )
                    .await
                {
                    return Ok(alt_stream);
                }
            }
            return Err(YtmError::Parse(
                "This track requires YouTube Music Premium and no free alternate upload was found."
                    .to_string(),
            ));
        }

        if let Some(mux) = mux_fallback {
            if self
                .probe_stream_reachability(
                    &mux.url,
                    &mux.user_agent,
                    mux.origin.as_deref(),
                    mux.duration_sec,
                )
                .await
                == ProbeReachability::FullRange
            {
                return Ok(mux);
            }
        }

        if let Some(short) = short_fallback {
            return Ok(short);
        }

        Err(YtmError::Parse(last_err))
    }

    /// Resolves an Official Music Video (or direct video ID) MP4/WebM video stream for fullscreen Video mode.
    pub async fn resolve_video_stream(
        &self,
        video_id: &str,
        cookie: Option<&str>,
    ) -> YtmResult<ResolvedStream> {
        let target_id = self
            .fetch_video_counterpart(video_id, cookie)
            .await
            .unwrap_or_else(|| video_id.to_string());
        let visitor = if cookie.is_some_and(|c| !c.trim().is_empty()) {
            let scope = self.ensure_session_scope(cookie).await;
            if scope.visitor_data.is_some() {
                scope.visitor_data
            } else {
                self.get_or_fetch_visitor_data().await
            }
        } else {
            self.get_or_fetch_visitor_data().await
        };

        if self.has_js_bridge() {
            if let Ok((candidates, _)) = self
                .request_web_remix_player(&target_id, visitor.as_deref(), cookie, true)
                .await
            {
                for stream in candidates {
                    if self
                        .verify_stream_url_playable(
                            &stream.url,
                            &stream.user_agent,
                            stream.origin.as_deref(),
                        )
                        .await
                    {
                        return Ok(stream);
                    }
                }
            }
        }

        let mut last_err = String::from("No playable video stream found");
        for profile in STREAM_CLIENTS {
            let mut root_opt = None;
            let gl = self.get_country_code();
            let mut client_obj = json!({
                "clientName": profile.name,
                "clientVersion": profile.version,
                "hl": "en",
                "gl": gl
            });
            if let Some(os) = profile.os_name {
                client_obj["osName"] = Value::String(os.to_string());
            }
            if let Some(ov) = profile.os_version {
                client_obj["osVersion"] = Value::String(ov.to_string());
            }
            if let Some(sdk) = profile.android_sdk {
                client_obj["androidSdkVersion"] = Value::Number(sdk.into());
            }
            if let Some(ref vd) = visitor {
                client_obj["visitorData"] = Value::String(vd.clone());
            }
            let payload = json!({
                "context": { "client": client_obj },
                "videoId": target_id,
                "contentCheckOk": true,
                "racyCheckOk": true,
            });
            let mut req = self
                .http
                .post(YT_PLAYER_URL)
                .timeout(Duration::from_secs(7))
                .header("User-Agent", profile.user_agent)
                .header("X-YouTube-Client-Name", profile.client_id)
                .header("X-YouTube-Client-Version", profile.version)
                .header("Content-Type", "application/json")
                .json(&payload);
            if let Some(ref vd) = visitor {
                req = req.header("X-Goog-Visitor-Id", vd);
            }
            if let Some(orig) = profile.origin {
                req = req.header("Origin", orig).header("Referer", format!("{orig}/"));
            }
            if let Ok(resp) = req.send().await {
                if resp.status().is_success() {
                    root_opt = resp.json::<Value>().await.ok();
                }
            }
            let Some(root) = root_opt else { continue };
            let mut candidates = pick_video_candidates(&target_id, &root, profile.user_agent, profile.origin);
            if candidates.is_empty() && streaming_data_has_cipher(&root) {
                if let Some(ops) = self.get_or_fetch_cipher_ops().await {
                    candidates = pick_video_candidates_with_cipher(
                        &target_id,
                        &root,
                        profile.user_agent,
                        profile.origin,
                        Some(&ops),
                    );
                }
            }
            if candidates.is_empty() {
                last_err = format!("{} (no direct video formats)", profile.name);
                continue;
            }
            for stream in candidates {
                if self
                    .verify_stream_url_playable(&stream.url, &stream.user_agent, stream.origin.as_deref())
                    .await
                {
                    return Ok(stream);
                }
            }
        }
        Err(YtmError::Parse(last_err))
    }

    async fn fetch_video_counterpart(&self, video_id: &str, cookie: Option<&str>) -> Option<String> {
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "videoId": video_id,
            "isAudioOnly": false,
        });
        let raw = tokio::time::timeout(
            Duration::from_secs(4),
            self.post_ytm(YTM_NEXT_URL, payload, cookie),
        )
        .await
        .ok()?
        .ok()?;
        parse_music_video_counterpart(&raw, video_id)
    }

    async fn request_web_remix_player(
        &self,
        video_id: &str,
        visitor_data: Option<&str>,
        cookie: Option<&str>,
        for_video: bool,
    ) -> YtmResult<(Vec<ResolvedStream>, String)> {
        let prep_fn = self.js_prep.lock().ok().and_then(|g| g.clone());
        let decipher_fn = self.js_decipher.lock().ok().and_then(|g| g.clone());
        let (Some(prep_fn), Some(decipher_fn)) = (prep_fn, decipher_fn) else {
            return Ok((Vec::new(), "no js bridge".to_string()));
        };

        let prep = tokio::time::timeout(
            Duration::from_millis(3200),
            prep_fn(video_id.to_string(), visitor_data.map(ToString::to_string)),
        )
        .await
        .ok()
        .flatten();
        let Some(prep) = prep else {
            return Ok((Vec::new(), "js worker prep timeout".to_string()));
        };

        let mut client_obj = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": crate::DEFAULT_WEB_REMIX_VERSION,
            "hl": "en",
            "gl": self.get_country_code(),
        });
        if let Some(vd) = visitor_data {
            client_obj["visitorData"] = Value::String(vd.to_string());
        }
        let mut payload = json!({
            "context": { "client": client_obj },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        if let Some(sts) = prep.signature_timestamp {
            payload["playbackContext"] = json!({
                "contentPlaybackContext": {
                    "html5Preference": "HTML5_PREF_WANTS",
                    "signatureTimestamp": sts,
                }
            });
        }
        if let Some(ref pot) = prep.session_pot {
            payload["serviceIntegrityDimensions"] = json!({ "poToken": pot });
        }

        let mut req = self
            .http
            .post("https://music.youtube.com/youtubei/v1/player?prettyPrint=false")
            .timeout(Duration::from_secs(7))
            .header("User-Agent", crate::USER_AGENT)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", crate::DEFAULT_WEB_REMIX_VERSION)
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("Content-Type", "application/json")
            .json(&payload);
        if let Some(vd) = visitor_data {
            req = req.header("X-Goog-Visitor-Id", vd);
        }
        if let Some(c) = cookie.filter(|s| !s.trim().is_empty()) {
            req = req.header("Cookie", c);
            if let Some(auth) = sapisid_hash_header(c, "https://music.youtube.com") {
                req = req.header("Authorization", auth).header("X-Goog-AuthUser", "0");
            }
        }
        let resp = req.send().await?.error_for_status()?;
        let root: Value = resp.json().await?;
        let status = root
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str)
            .unwrap_or("");
        let reason = root
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or(status)
            .to_string();
        if !status.is_empty() && status != "OK" {
            return Ok((Vec::new(), reason));
        }

        let adaptive = root.pointer("/streamingData/adaptiveFormats").and_then(Value::as_array);
        let progressive = root.pointer("/streamingData/formats").and_then(Value::as_array);
        let global_loudness = root
            .pointer("/playerConfig/audioConfig/loudnessDb")
            .and_then(Value::as_f64);
        let duration_sec = extract_player_duration_sec(&root);
        let is_live = root
            .pointer("/videoDetails/isLive")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || root
                .pointer("/videoDetails/isLiveContent")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && duration_sec.unwrap_or(0) == 0;
        let hls_manifest_url = root
            .pointer("/streamingData/hlsManifestUrl")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        if is_live {
            if let Some(hls_url) = hls_manifest_url {
                return Ok((
                    vec![ResolvedStream {
                        video_id: video_id.to_string(),
                        url: hls_url,
                        mime_type: "application/vnd.apple.mpegurl".to_string(),
                        bitrate_kbps: 128,
                        user_agent: crate::USER_AGENT.to_string(),
                        source_label: "LIVE · HLS".to_string(),
                        lossless: false,
                        loudness_db: global_loudness,
                        duration_sec: None,
                        sample_rate_hz: Some(48_000),
                        origin: Some("https://music.youtube.com".to_string()),
                    }],
                    String::new(),
                ));
            }
        }

        struct RawCand {
            rank: (u8, u32),
            input: YtCipherInput,
            stream: ResolvedStream,
        }
        let mut raws: Vec<RawCand> = Vec::new();
        for (is_prog, list) in [(false, adaptive), (true, progressive)] {
            let Some(arr) = list else { continue };
            for fmt in arr {
                let raw_url = fmt.get("url").and_then(Value::as_str).map(ToString::to_string);
                let cipher = fmt
                    .get("signatureCipher")
                    .or_else(|| fmt.get("cipher"))
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                if raw_url.is_none() && cipher.is_none() {
                    continue;
                }
                let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
                let mime_low = mime.to_lowercase();
                let clean_mime = mime.split(';').next().unwrap_or("audio/mp4").trim().to_string();

                if for_video {
                    if !mime_low.starts_with("video/") {
                        continue;
                    }
                    let height = fmt.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
                    if height > 1080 || height == 0 {
                        continue;
                    }
                    let codec_rank = if mime_low.contains("avc1") && !is_prog {
                        3u8
                    } else if mime_low.contains("avc1") {
                        2u8
                    } else if mime_low.contains("vp9") {
                        1u8
                    } else {
                        0u8
                    };
                    let bitrate = fmt.get("bitrate").and_then(Value::as_u64).unwrap_or(800_000) as u32;
                    raws.push(RawCand {
                        rank: (codec_rank, height),
                        input: YtCipherInput { url: raw_url, signature_cipher: cipher },
                        stream: ResolvedStream {
                            video_id: video_id.to_string(),
                            url: String::new(),
                            mime_type: clean_mime,
                            bitrate_kbps: bitrate / 1000,
                            user_agent: crate::USER_AGENT.to_string(),
                            source_label: format!("{height}p MP4"),
                            lossless: false,
                            loudness_db: None,
                            duration_sec,
                            sample_rate_hz: None,
                            origin: Some("https://music.youtube.com".to_string()),
                        },
                    });
                } else {
                    let is_audio = mime_low.starts_with("audio/");
                    let itag = fmt.get("itag").and_then(Value::as_u64).unwrap_or(0);
                    let is_fallback_mux = is_prog && itag == 18 && mime_low.starts_with("video/mp4");
                    if !is_audio && !is_fallback_mux {
                        continue;
                    }
                    if mime_low.contains("ec-3") || mime_low.contains("ac-3") || mime_low.contains("dtse") {
                        continue;
                    }
                    let bitrate = fmt
                        .get("bitrate")
                        .or_else(|| fmt.get("averageBitrate"))
                        .and_then(Value::as_u64)
                        .unwrap_or(128_000) as u32;
                    let codec_rank = if is_fallback_mux {
                        0u8
                    } else if clean_mime.contains("webm") && mime_low.contains("opus") {
                        3u8
                    } else if clean_mime.contains("mp4") {
                        2u8
                    } else {
                        1u8
                    };
                    let fmt_loudness = fmt.get("loudnessDb").and_then(Value::as_f64).or(global_loudness);
                    let sample_rate = fmt.get("audioSampleRate").and_then(|v| {
                        v.as_str()
                            .and_then(|s| s.parse::<u32>().ok())
                            .or_else(|| v.as_u64().map(|n| n as u32))
                    });
                    let kbps = (bitrate / 1000).max(64);
                    let tag = if is_fallback_mux {
                        "MP4"
                    } else if clean_mime.contains("webm") {
                        "OPUS"
                    } else {
                        "AAC"
                    };
                    raws.push(RawCand {
                        rank: (codec_rank, bitrate),
                        input: YtCipherInput { url: raw_url, signature_cipher: cipher },
                        stream: ResolvedStream {
                            video_id: video_id.to_string(),
                            url: String::new(),
                            mime_type: clean_mime,
                            bitrate_kbps: kbps,
                            user_agent: crate::USER_AGENT.to_string(),
                            source_label: format!("{tag} · {kbps} kbps"),
                            lossless: false,
                            loudness_db: fmt_loudness,
                            duration_sec,
                            sample_rate_hz: sample_rate,
                            origin: Some("https://music.youtube.com".to_string()),
                        },
                    });
                }
            }
        }

        if raws.is_empty() {
            return Ok((Vec::new(), "no web formats".to_string()));
        }
        raws.sort_by(|a, b| b.rank.cmp(&a.rank));
        let inputs: Vec<YtCipherInput> = raws.iter().map(|r| r.input.clone()).collect();
        let solved_opt = tokio::time::timeout(Duration::from_millis(3200), decipher_fn(inputs))
            .await
            .ok()
            .flatten();
        let Some(solved_urls) = solved_opt else {
            return Ok((Vec::new(), "cipher solve failed".to_string()));
        };

        let mut out = Vec::new();
        for (mut cand, mut url) in raws.into_iter().zip(solved_urls.into_iter()) {
            if url.is_empty() {
                continue;
            }
            if let Some(ref spot) = prep.stream_pot {
                if !url.contains("&pot=") && !url.contains("?pot=") {
                    if let Ok(mut parsed) = url::Url::parse(&url) {
                        parsed.query_pairs_mut().append_pair("pot", spot);
                        url = parsed.into();
                    }
                }
            }
            cand.stream.url = url;
            out.push(cand.stream);
        }
        Ok((out, "OK".to_string()))
    }

    /// Lightweight metadata-only duration & live lookup via YouTube's device `/player` endpoint,
    /// backed by an in-memory cache to avoid redundant network hits.
    pub async fn fetch_track_player_meta(&self, video_id: &str) -> TrackPlayerMeta {
        let vid = video_id.trim();
        if vid.is_empty() {
            return TrackPlayerMeta::default();
        }
        if let Ok(g) = self.duration_cache.lock() {
            if let Some(&sec) = g.get(vid) {
                return if sec == 0 {
                    TrackPlayerMeta {
                        duration_sec: None,
                        is_live: true,
                    }
                } else {
                    TrackPlayerMeta {
                        duration_sec: Some(sec),
                        is_live: false,
                    }
                };
            }
        }
        let visitor = self.get_or_fetch_visitor_data().await;
        for profile in &STREAM_CLIENTS[..2] {
            let gl = self.get_country_code();
            let mut client_obj = json!({
                "clientName": profile.name,
                "clientVersion": profile.version,
                "hl": "en",
                "gl": gl
            });
            if let Some(os) = profile.os_name {
                client_obj["osName"] = Value::String(os.to_string());
            }
            if let Some(ov) = profile.os_version {
                client_obj["osVersion"] = Value::String(ov.to_string());
            }
            if let Some(make) = profile.device_make {
                client_obj["deviceMake"] = Value::String(make.to_string());
            }
            if let Some(model) = profile.device_model {
                client_obj["deviceModel"] = Value::String(model.to_string());
            }
            if let Some(sdk) = profile.android_sdk {
                client_obj["androidSdkVersion"] = Value::Number(sdk.into());
            }
            if let Some(vd) = visitor.as_deref() {
                client_obj["visitorData"] = Value::String(vd.to_string());
            }
            let payload = json!({
                "context": { "client": client_obj },
                "videoId": vid,
                "contentCheckOk": true,
                "racyCheckOk": true,
            });
            let Ok(resp) = self
                .http
                .post(YT_PLAYER_URL)
                .timeout(Duration::from_secs(5))
                .header("User-Agent", profile.user_agent)
                .header("X-YouTube-Client-Name", profile.client_id)
                .header("X-YouTube-Client-Version", profile.version)
                .header("Content-Type", "application/json")
                .json(&payload)
                .send()
                .await
            else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(root) = resp.json::<Value>().await else {
                continue;
            };
            let sec = extract_player_duration_sec(&root);
            let is_live = root
                .pointer("/videoDetails/isLive")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || (root
                    .pointer("/videoDetails/isLiveContent")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    && sec.unwrap_or(0) == 0);
            if is_live {
                if let Ok(mut g) = self.duration_cache.lock() {
                    if g.len() > 2000 {
                        g.clear();
                    }
                    g.insert(vid.to_string(), 0);
                }
                return TrackPlayerMeta {
                    duration_sec: None,
                    is_live: true,
                };
            }
            if let Some(sec) = sec {
                if let Ok(mut g) = self.duration_cache.lock() {
                    if g.len() > 2000 {
                        g.clear();
                    }
                    g.insert(vid.to_string(), sec);
                }
                return TrackPlayerMeta {
                    duration_sec: Some(sec),
                    is_live: false,
                };
            }
        }
        TrackPlayerMeta::default()
    }

    pub async fn fetch_track_duration_sec(&self, video_id: &str) -> Option<u32> {
        self.fetch_track_player_meta(video_id).await.duration_sec
    }

    /// Resolves missing durations concurrently (bounded concurrency) for up to `max_fetch` tracks.
    pub async fn hydrate_durations_batch(
        self: &std::sync::Arc<Self>,
        ids: &[String],
        max_fetch: usize,
    ) -> std::collections::HashMap<String, u32> {
        use tokio::sync::Semaphore;
        let sem = std::sync::Arc::new(Semaphore::new(6));
        let mut out = std::collections::HashMap::new();
        let mut to_fetch = Vec::new();
        if let Ok(g) = self.duration_cache.lock() {
            for id in ids {
                if let Some(&sec) = g.get(id) {
                    if sec > 0 {
                        out.insert(id.clone(), sec);
                    }
                } else if to_fetch.len() < max_fetch && !to_fetch.contains(id) {
                    to_fetch.push(id.clone());
                }
            }
        }
        let mut handles = Vec::with_capacity(to_fetch.len());
        for id in to_fetch {
            let ytm = self.clone();
            let permit_sem = sem.clone();
            handles.push(tokio::spawn(async move {
                let _permit = permit_sem.acquire().await.ok()?;
                ytm.fetch_track_duration_sec(&id).await.map(|s| (id, s))
            }));
        }
        for h in handles {
            if let Ok(Some((id, sec))) = h.await {
                out.insert(id, sec);
            }
        }
        out
    }

    /// Searches public YouTube Music video/song uploads for a matching non-Premium copy when
    /// YouTube gates the original album art-track behind Music Premium.
    async fn find_free_youtube_alternate(
        &self,
        original_id: &str,
        title: &str,
        artist: &str,
        expected_duration: Option<u32>,
        visitor_data: Option<&str>,
    ) -> Option<ResolvedStream> {
        let clean_artist = artist
            .trim()
            .strip_suffix(" - Topic")
            .or_else(|| artist.trim().strip_suffix(" - topic"))
            .unwrap_or(artist)
            .trim();
        let query = if clean_artist.is_empty() {
            title.trim().to_string()
        } else {
            format!("{clean_artist} {}", title.trim())
        };
        let to_candidates = |tracks: Vec<sonora_model::Track>| -> Vec<(String, String, String, Option<u32>)> {
            tracks
                .into_iter()
                .map(|t| {
                    let dur = t
                        .duration_ms
                        .map(|ms| (ms / 1000) as u32)
                        .filter(|&d| d > 0)
                        .or_else(|| {
                            t.duration_text.as_deref().and_then(|s| {
                                let parts: Vec<u32> = s
                                    .split(':')
                                    .filter_map(|p| p.trim().parse::<u32>().ok())
                                    .collect();
                                match parts.as_slice() {
                                    [m, sec] => Some(m * 60 + sec),
                                    [h, m, sec] => Some(h * 3600 + m * 60 + sec),
                                    _ => None,
                                }
                            })
                        });
                    (t.id, t.title, t.artist, dur)
                })
                .collect()
        };

        let mut alt_ids = Vec::new();
        if let Ok(videos) = self
            .search_tracks_with_params(&query, "EgWKAQIQAWoMEAMQBBAJEAoQBRAV", None)
            .await
        {
            let cands = to_candidates(videos);
            alt_ids = select_free_alternate_ids(original_id, title, clean_artist, expected_duration, &cands);
        }
        if alt_ids.is_empty() {
            if let Ok(songs) = self.search_songs(&query, None).await {
                let cands = to_candidates(songs);
                alt_ids = select_free_alternate_ids(original_id, title, clean_artist, expected_duration, &cands);
            }
        }

        // Anonymous-friendly native clients only; skip TVHTML5/ANDROID_MUSIC to keep fallback fast.
        let fast_clients: [&ClientProfile; 3] =
            [&STREAM_CLIENTS[0], &STREAM_CLIENTS[3], &STREAM_CLIENTS[4]];
        for alt_id in alt_ids.into_iter().take(4) {
            for profile in fast_clients {
                let Ok(outcome) = self
                    .request_player_client(&alt_id, profile, visitor_data, None)
                    .await
                else {
                    continue;
                };
                if is_music_premium_reason(&outcome.reason) {
                    break;
                }
                if let (Some(exp), Some(cd)) = (expected_duration, outcome.duration_sec) {
                    if exp.abs_diff(cd) > 6 {
                        break;
                    }
                }
                for mut stream in outcome.candidates {
                    if is_live_hls_stream(&stream) {
                        continue;
                    }
                    if self
                        .probe_stream_reachability(
                            &stream.url,
                            &stream.user_agent,
                            stream.origin.as_deref(),
                            stream.duration_sec,
                        )
                        .await
                        == ProbeReachability::FullRange
                    {
                        stream.video_id = original_id.to_string();
                        stream.source_label = format!("Alt · {}", stream.source_label);
                        return Some(stream);
                    }
                }
            }
        }
        None
    }

    async fn request_player_client(
        &self,
        video_id: &str,
        profile: &ClientProfile,
        visitor_data: Option<&str>,
        cookie: Option<&str>,
    ) -> YtmResult<ClientPlayerOutcome> {
        let gl = self.get_country_code();
        let mut client_obj = json!({
            "clientName": profile.name,
            "clientVersion": profile.version,
            "hl": "en",
            "gl": gl
        });
        if let Some(os) = profile.os_name {
            client_obj["osName"] = Value::String(os.to_string());
        }
        if let Some(ov) = profile.os_version {
            client_obj["osVersion"] = Value::String(ov.to_string());
        }
        if let Some(make) = profile.device_make {
            client_obj["deviceMake"] = Value::String(make.to_string());
        }
        if let Some(model) = profile.device_model {
            client_obj["deviceModel"] = Value::String(model.to_string());
        }
        if let Some(sdk) = profile.android_sdk {
            client_obj["androidSdkVersion"] = Value::Number(sdk.into());
        }
        if let Some(vd) = visitor_data {
            client_obj["visitorData"] = Value::String(vd.to_string());
        }

        let payload = json!({
            "context": { "client": client_obj },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });

        let mut req = self
            .http
            .post(YT_PLAYER_URL)
            .timeout(Duration::from_secs(7))
            .header("User-Agent", profile.user_agent)
            .header("X-YouTube-Client-Name", profile.client_id)
            .header("X-YouTube-Client-Version", profile.version)
            .header("Content-Type", "application/json")
            .json(&payload);

        if let Some(vd) = visitor_data {
            req = req.header("X-Goog-Visitor-Id", vd);
        }
        if let Some(orig) = profile.origin {
            req = req.header("Origin", orig).header("Referer", format!("{orig}/"));
        }
        if let Some(c) = cookie.filter(|s| !s.trim().is_empty()) {
            let auth_origin = profile.origin.unwrap_or("https://www.youtube.com");
            req = req.header("Cookie", c);
            if let Some(auth) = sapisid_hash_header(c, auth_origin) {
                req = req.header("Authorization", auth).header("X-Goog-AuthUser", "0");
            }
        }

        let resp = req.send().await?.error_for_status()?;
        let root: Value = resp.json().await?;
        let (title, author, duration_sec) = extract_player_title_artist_duration(&root);
        let status = root
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str)
            .unwrap_or("");
        let reason = root
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or(status)
            .to_string();
        if !status.is_empty() && status != "OK" {
            return Ok(ClientPlayerOutcome {
                candidates: Vec::new(),
                reason,
                mux: None,
                title,
                author,
                duration_sec,
            });
        }
        if is_live_player_response(&root) {
            return match pick_live_hls_stream(video_id, &root, profile.user_agent, profile.origin) {
                Some(hls) => Ok(ClientPlayerOutcome {
                    candidates: vec![hls],
                    reason: "OK".to_string(),
                    mux: None,
                    title,
                    author,
                    duration_sec,
                }),
                None => Ok(ClientPlayerOutcome {
                    candidates: Vec::new(),
                    reason: "live stream missing HLS manifest".to_string(),
                    mux: None,
                    title,
                    author,
                    duration_sec,
                }),
            };
        }

        let mut picked = pick_audio_candidates(
            video_id,
            &root,
            profile.user_agent,
            profile.origin,
        );
        let mut mux = pick_mux_fallback(video_id, &root, profile.user_agent, profile.origin);
        if picked.is_empty() && streaming_data_has_cipher(&root) {
            if let Some(ops) = self.get_or_fetch_cipher_ops().await {
                picked = pick_audio_candidates_with_cipher(
                    video_id,
                    &root,
                    profile.user_agent,
                    profile.origin,
                    Some(&ops),
                );
                if mux.is_none() {
                    mux = pick_mux_fallback_with_cipher(
                        video_id,
                        &root,
                        profile.user_agent,
                        profile.origin,
                        Some(&ops),
                    );
                }
            }
        }
        let msg = if !picked.is_empty() {
            "OK".to_string()
        } else if mux.is_some() {
            "progressive mux fallback available".to_string()
        } else {
            "ciphered or missing progressive URL".to_string()
        };
        Ok(ClientPlayerOutcome {
            candidates: picked,
            reason: msg,
            mux,
            title,
            author,
            duration_sec,
        })
    }

    /// Verifies a live HLS manifest returns HTTP 2xx and starts with `#EXTM3U` without sending a Range header.
    async fn verify_hls_manifest_playable(&self, media_url: &str, ua: &str, origin: Option<&str>) -> bool {
        let mut req = self
            .http
            .get(media_url)
            .timeout(Duration::from_millis(4500))
            .header("User-Agent", ua);
        if let Some(orig) = origin {
            req = req.header("Origin", orig).header("Referer", format!("{orig}/"));
        }
        let Ok(mut resp) = req.send().await else {
            return false;
        };
        if !resp.status().is_success() {
            return false;
        }
        let Ok(Some(first_chunk)) = resp.chunk().await else {
            return false;
        };
        let text = String::from_utf8_lossy(&first_chunk[..first_chunk.len().min(64)]);
        text.trim_start_matches('\u{feff}').trim_start().starts_with("#EXTM3U")
    }

    /// Probes head (`0-2097151`) and past-1MB (`1048576-1052671` when duration > 55s) in parallel
    /// with 0ms added latency so edge-capped tracks fall back cleanly before playing.
    async fn probe_stream_reachability(
        &self,
        media_url: &str,
        ua: &str,
        origin: Option<&str>,
        duration_sec: Option<u32>,
    ) -> ProbeReachability {
        let head_fut = self.verify_stream_url_playable(media_url, ua, origin);
        if duration_sec.unwrap_or(0) <= 55 {
            return if head_fut.await {
                ProbeReachability::FullRange
            } else {
                ProbeReachability::Unreachable
            };
        }
        let mut tail_req = self
            .http
            .get(media_url)
            .timeout(Duration::from_millis(3000))
            .header("User-Agent", ua)
            .header("Range", "bytes=1048576-1052671");
        if let Some(orig) = origin {
            tail_req = tail_req.header("Origin", orig).header("Referer", format!("{orig}/"));
        }
        let (head_ok, tail_res) = tokio::join!(head_fut, tail_req.send());
        if !head_ok {
            return ProbeReachability::Unreachable;
        }
        match tail_res {
            Ok(r) if r.status().as_u16() == 200 || r.status().as_u16() == 206 => {
                ProbeReachability::FullRange
            }
            _ => ProbeReachability::ShortRangeOnly,
        }
    }

    /// Probes a 2 MB range (`0-2097151`, reading only the first chunk) so URLs that pass
    /// small probes but 403 on real player/cache ranges fail before reaching playback.
    async fn verify_stream_url_playable(&self, media_url: &str, ua: &str, origin: Option<&str>) -> bool {
        let mut req = self
            .http
            .get(media_url)
            .timeout(Duration::from_millis(4500))
            .header("User-Agent", ua)
            .header("Range", "bytes=0-2097151");
        if let Some(orig) = origin {
            req = req.header("Origin", orig).header("Referer", format!("{orig}/"));
        }
        let Ok(mut resp) = req.send().await else {
            return false;
        };
        let status = resp.status().as_u16();
        if status != 200 && status != 206 {
            return false;
        }
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        if ct.starts_with("text/") || ct.contains("json") || ct.contains("xml") || ct.contains("html") {
            return false;
        }
        let Ok(Some(first_chunk)) = resp.chunk().await else {
            return false;
        };
        !first_chunk.is_empty()
    }

    async fn try_lossless_addon(
        &self,
        base: &str,
        video_id: &str,
        title: &str,
        artist: &str,
        expected_duration: Option<u32>,
    ) -> YtmResult<Option<ResolvedStream>> {
        let base_trimmed = base.trim_end_matches('/');
        let q = format!("{title} {artist}");
        for source in ["netease", "archive"] {
            let search_url = url::Url::parse_with_params(
                &format!("{base_trimmed}/{source}/search"),
                &[("q", q.as_str()), ("quality", "best")],
            )
            .map_err(|e| YtmError::Parse(e.to_string()))?;
            let Ok(resp) = self
                .http
                .get(search_url)
                .timeout(Duration::from_millis(2500))
                .send()
                .await
            else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(json_val) = resp.json::<Value>().await else {
                continue;
            };
            let Some(tracks_arr) = json_val.get("tracks").and_then(Value::as_array) else {
                continue;
            };
            let picked = tracks_arr.iter().take(10).find(|cand| {
                let matched_title = cand.get("title").and_then(Value::as_str).unwrap_or("");
                let matched_album = cand
                    .get("album")
                    .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(Value::as_str)))
                    .unwrap_or("");
                let matched_artist = cand
                    .get("artist")
                    .or_else(|| cand.get("artists"))
                    .and_then(|v| {
                        v.as_str().map(ToString::to_string).or_else(|| {
                            v.as_array().map(|a| {
                                a.iter()
                                    .filter_map(|x| x.as_str().or_else(|| x.get("name").and_then(Value::as_str)))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            })
                        })
                    })
                    .unwrap_or_default();
                let cand_dur_sec = cand
                    .get("duration")
                    .or_else(|| cand.get("durationSec"))
                    .or_else(|| cand.get("durationMs"))
                    .and_then(|v| {
                        v.as_u64()
                            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
                    })
                    .map(|raw| if raw > 20_000 { (raw / 1000) as u32 } else { raw as u32 })
                    .filter(|&d| d > 0);
                if let Some(exp) = expected_duration {
                    match cand_dur_sec {
                        Some(cd) if exp.abs_diff(cd) <= 3 => {}
                        _ => return false,
                    }
                }
                strict_track_match_with_album(
                    title,
                    artist,
                    matched_title,
                    &matched_artist,
                    Some(matched_album),
                )
            });
            let Some(cand) = picked else {
                continue;
            };
            let Some(track_id) = cand.get("id").and_then(Value::as_str) else {
                continue;
            };
            let stream_url = format!("{base_trimmed}/{source}/stream/{track_id}?quality=best");
            let Ok(sr) = self
                .http
                .get(&stream_url)
                .timeout(Duration::from_millis(2500))
                .send()
                .await
            else {
                continue;
            };
            if !sr.status().is_success() {
                continue;
            }
            let Ok(sjson) = sr.json::<Value>().await else {
                continue;
            };
            if let Some(media_url) = sjson.get("url").and_then(Value::as_str) {
                let mime = sjson
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .unwrap_or("audio/flac")
                    .to_string();
                let bitrate = sjson
                    .get("bitrateKbps")
                    .and_then(Value::as_u64)
                    .unwrap_or(950) as u32;
                let lossless =
                    mime.contains("flac") || sjson.get("lossless").and_then(Value::as_bool) == Some(true);
                if !self.verify_stream_url_playable(media_url, crate::USER_AGENT, None).await {
                    continue;
                }
                return Ok(Some(ResolvedStream {
                    video_id: video_id.to_string(),
                    url: media_url.to_string(),
                    mime_type: mime,
                    bitrate_kbps: bitrate,
                    user_agent: crate::USER_AGENT.to_string(),
                    source_label: if lossless {
                        "Lossless · FLAC".to_string()
                    } else {
                        format!("Hi-Fi · {bitrate} kbps")
                    },
                    lossless,
                    loudness_db: None,
                    duration_sec: None,
                    sample_rate_hz: sjson
                        .get("sampleRateHz")
                        .and_then(Value::as_u64)
                        .map(|r| r as u32),
                    origin: None,
                }));
            }
        }
        Ok(None)
    }

    async fn try_jiosaavn(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        expected_duration: Option<u32>,
    ) -> YtmResult<Option<ResolvedStream>> {
        let q = format!("{title} {artist}");
        let url = url::Url::parse_with_params(
            "https://www.jiosaavn.com/api.php",
            &[
                ("__call", "search.getResults"),
                ("_format", "json"),
                ("n", "5"),
                ("q", q.as_str()),
            ],
        )
        .map_err(|e| YtmError::Parse(e.to_string()))?;
        let resp = self
            .http
            .get(url)
            .timeout(Duration::from_millis(3500))
            .send()
            .await?
            .error_for_status()?;
        let body: Value = resp.json().await?;
        let Some(results) = body.get("results").and_then(Value::as_array) else {
            return Ok(None);
        };
        let Some(first) = results.iter().take(6).find(|cand| {
            if !cand.pointer("/more_info/320kbps").is_some_and(|v| v.as_bool() == Some(true) || v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("true"))) {
                return false;
            }
            let song_title = cand.get("song").and_then(Value::as_str).unwrap_or("");
            let song_album = cand
                .pointer("/more_info/album")
                .and_then(Value::as_str)
                .unwrap_or("");
            let song_artist = cand
                .pointer("/more_info/artistMap/primary_artists")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.get("name").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .or_else(|| cand.get("subtitle").and_then(Value::as_str).map(ToString::to_string))
                .unwrap_or_default();
            strict_track_match_with_album(
                title,
                artist,
                song_title,
                &song_artist,
                Some(song_album),
            )
        }) else {
            return Ok(None);
        };
        let Some(duration) = first.pointer("/more_info/duration")
            .and_then(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()).or_else(|| v.as_str().and_then(|s| s.parse().ok())))
            .filter(|&d| d > 0) else { return Ok(None); };
        if expected_duration.is_some_and(|expected| expected.abs_diff(duration) > 3) { return Ok(None); }
        if let Some(media_url) = first
            .get("media_preview_url")
            .and_then(Value::as_str)
            .map(|u| {
                u.replace("preview.saavncdn.com", "aac.saavncdn.com")
                    .replace("_96_p.mp4", "_320.mp4")
            })
        {
            let Ok(parsed) = url::Url::parse(&media_url) else { return Ok(None); };
            if parsed.scheme() != "https" || !parsed.host_str().is_some_and(|h| h == "saavncdn.com" || h.ends_with(".saavncdn.com")) {
                return Ok(None);
            }
            let mut response = self.http.get(parsed).timeout(Duration::from_millis(4500))
                .header("User-Agent", crate::USER_AGENT).header("Range", "bytes=0-63").send().await?;
            if response.status().as_u16() != 206 { return Ok(None); }
            let total = response.headers().get("content-range").and_then(|v| v.to_str().ok())
                .filter(|s| s.starts_with("bytes 0-"))
                .and_then(|s| s.rsplit_once('/')).and_then(|(_, total)| total.parse::<u64>().ok());
            let mut prefix = Vec::new();
            while prefix.len() < 12 {
                let Some(chunk) = response.chunk().await? else { break; };
                prefix.extend_from_slice(&chunk[..chunk.len().min(64 - prefix.len())]);
            }
            let Some(bitrate) = verified_aac_bitrate(&prefix, total, duration) else { return Ok(None); };
            return Ok(Some(ResolvedStream {
                video_id: video_id.to_string(),
                url: media_url,
                mime_type: "audio/mp4".to_string(),
                bitrate_kbps: bitrate,
                user_agent: crate::USER_AGENT.to_string(),
                source_label: "JioSaavn · AAC".to_string(),
                lossless: false,
                loudness_db: None,
                duration_sec: Some(duration),
                sample_rate_hz: None,
                origin: None,
            }));
        }
        Ok(None)
    }
}

/// A bounded container/size check, matching Android's accepted bitrate range.

#[cfg(test)]
mod tests;
