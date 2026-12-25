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

        // Prefer session-bound visitorData when signed in, falling back to sw.js_data anonymous ID.
        let mut visitor = if cookie.is_some_and(|c| !c.trim().is_empty()) {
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
            let mut attempt_res = self
                .request_player_client(video_id, profile, visitor.as_deref(), try_cookie)
                .await;

            // If anonymous call failed with bot/login/age gate, mint a fresh visitor ID once OR retry with session cookie.
            if let Ok((ref candidates, ref reason, _)) = attempt_res {
                if candidates.is_empty() {
                    let r_low = reason.to_lowercase();
                    let looks_auth_or_bot = r_low.contains("sign in")
                        || r_low.contains("login")
                        || r_low.contains("bot")
                        || r_low.contains("age")
                        || r_low.contains("inappropriate")
                        || r_low.contains("reloaded");
                    if looks_auth_or_bot && has_cookie {
                        try_cookie = cookie;
                        attempt_res = self
                            .request_player_client(video_id, profile, visitor.as_deref(), try_cookie)
                            .await;
                    }
                    if let Ok((ref c2, _, _)) = attempt_res {
                        if c2.is_empty() && !refreshed_visitor && (r_low.contains("bot") || r_low.contains("reloaded")) {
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
                Ok((candidates, reason, client_mux)) => {
                    if mux_fallback.is_none() {
                        mux_fallback = client_mux;
                    }
                    if !candidates.is_empty() {
                        for stream in candidates {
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
        let fallback_duration = expected_duration
            .or_else(|| short_fallback.as_ref().and_then(|s| s.duration_sec))
            .or_else(|| mux_fallback.as_ref().and_then(|s| s.duration_sec));
        let allow_external_fallback = !player_meta.is_live && fallback_duration.is_some();
        if !prefer_lossless && allow_external_fallback {
            if let (Some(base), Some((title, artist))) = (
                lossless_addon_url.map(str::trim).filter(|u| u.starts_with("https://")),
                track_hint,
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
            if let Some((title, artist)) = track_hint {
                if let Ok(Some(stream)) = self
                    .try_jiosaavn(video_id, title, artist, fallback_duration)
                    .await
                {
                    return Ok(stream);
                }
            }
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

    async fn request_player_client(
        &self,
        video_id: &str,
        profile: &ClientProfile,
        visitor_data: Option<&str>,
        cookie: Option<&str>,
    ) -> YtmResult<(Vec<ResolvedStream>, String, Option<ResolvedStream>)> {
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
            return Ok((Vec::new(), reason, None));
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
        Ok((picked, msg, mux))
    }

    /// Probes head (`0-262143`) and past-1MB (`1048576-1052671` when duration > 55s) in parallel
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

    /// Probes a 256 KB chunk (`0-262143`) reading real audio bytes so begrudged URLs that pass
    /// 4 KB probes and return 403 on real listening ranges fail immediately before reaching playback.
    async fn verify_stream_url_playable(&self, media_url: &str, ua: &str, origin: Option<&str>) -> bool {
        let mut req = self
            .http
            .get(media_url)
            .timeout(Duration::from_millis(4500))
            .header("User-Agent", ua)
            .header("Range", "bytes=0-262143");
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
fn verified_aac_bitrate(prefix: &[u8], total: Option<u64>, duration: u32) -> Option<u32> {
    if prefix.len() < 12 || &prefix[4..8] != b"ftyp" || duration == 0 { return None; }
    let kbps = total?.checked_mul(8)? / (u64::from(duration) * 1000);
    (256..=380).contains(&kbps).then_some(kbps as u32)
}

pub fn extract_player_duration_sec(root: &Value) -> Option<u32> {
    let from_details = root
        .pointer("/videoDetails/lengthSeconds")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<u32>().ok())
                .or_else(|| v.as_u64().map(|n| n as u32))
        })
        .filter(|&d| d > 0);
    if from_details.is_some() {
        return from_details;
    }
    let adaptive = root
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array);
    let progressive = root
        .pointer("/streamingData/formats")
        .and_then(Value::as_array);
    [adaptive, progressive]
        .into_iter()
        .flatten()
        .flat_map(|list| list.iter())
        .find_map(|fmt| {
            fmt.get("approxDurationMs")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .or_else(|| v.as_u64())
                })
                .filter(|&ms| ms >= 1000)
                .map(|ms| ((ms + 500) / 1000) as u32)
        })
}

pub fn pick_best_audio_format(
    video_id: &str,
    root: &Value,
    user_agent: &str,
) -> Option<ResolvedStream> {
    pick_audio_candidates(video_id, root, user_agent, None).into_iter().next()
}

/// Extracts YouTube player version key and full `base.js` URL from `iframe_api` or HTML.
pub fn extract_player_js_url(source: &str) -> Option<(String, String)> {
    let normalized = source.replace("\\/", "/");
    let marker = "/s/player/";
    let mut from = 0usize;
    while let Some(rel) = normalized[from..].find(marker) {
        let start = from + rel;
        let after_marker = start + marker.len();
        let tail = &normalized[after_marker..];
        let Some(hash_end) = tail.find('/') else {
            break;
        };
        let hash = &tail[..hash_end];
        if hash.is_empty() || !hash.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            from = after_marker;
            continue;
        }
        let end = tail
            .find(|c: char| matches!(c, '"' | '\'' | '\\' | ')' | ' ' | '\n' | '\r' | '<' | '>'))
            .unwrap_or(tail.len());
        let rel_path = &normalized[start..after_marker + end];
        if rel_path.ends_with(".js") {
            return Some((hash.to_string(), format!("https://www.youtube.com{rel_path}")));
        }
        from = after_marker + end;
    }
    None
}

fn streaming_data_has_cipher(root: &Value) -> bool {
    for ptr in ["/streamingData/adaptiveFormats", "/streamingData/formats"] {
        if let Some(arr) = root.pointer(ptr).and_then(Value::as_array) {
            if arr.iter().any(|fmt| {
                fmt.get("signatureCipher")
                    .or_else(|| fmt.get("cipher"))
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
            }) {
                return true;
            }
        }
    }
    false
}

fn resolve_format_url(fmt: &Value, cipher_ops: Option<&[CipherOp]>) -> Option<String> {
    if let Some(url) = fmt.get("url").and_then(Value::as_str) {
        if !url.is_empty() {
            return Some(url.to_string());
        }
    }
    let ops = cipher_ops?;
    let cipher = fmt
        .get("signatureCipher")
        .or_else(|| fmt.get("cipher"))
        .and_then(Value::as_str)?;
    decipher_stream_url(cipher, ops)
}

pub fn pick_audio_candidates(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
) -> Vec<ResolvedStream> {
    pick_audio_candidates_with_cipher(video_id, root, user_agent, origin, None)
}

pub fn pick_audio_candidates_with_cipher(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
    cipher_ops: Option<&[CipherOp]>,
) -> Vec<ResolvedStream> {
    let adaptive = root
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array);
    let progressive = root
        .pointer("/streamingData/formats")
        .and_then(Value::as_array);

    let global_loudness = root
        .pointer("/playerConfig/audioConfig/loudnessDb")
        .and_then(Value::as_f64);
    let duration_sec = extract_player_duration_sec(root);

    let mut ranked: Vec<(u8, u32, ResolvedStream)> = Vec::new();
    for list in [adaptive, progressive].into_iter().flatten() {
        for fmt in list {
            let Some(url) = resolve_format_url(fmt, cipher_ops) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            if !mime.starts_with("audio/") {
                continue;
            }
            let mime_low = mime.to_lowercase();
            // Skip surround/exotic codecs unsupported by desktop HTML5 WebView2 audio
            if mime_low.contains("ec-3") || mime_low.contains("ac-3") || mime_low.contains("dtse") {
                continue;
            }
            let bitrate = fmt
                .get("bitrate")
                .or_else(|| fmt.get("averageBitrate"))
                .and_then(Value::as_u64)
                .unwrap_or(128_000) as u32;
            let clean_mime = mime.split(';').next().unwrap_or("audio/webm").trim().to_string();
            let codec_rank = if clean_mime.contains("webm") && mime_low.contains("opus") {
                2u8
            } else if clean_mime.contains("mp4") {
                1u8
            } else {
                0u8
            };
            let fmt_loudness = fmt.get("loudnessDb").and_then(Value::as_f64).or(global_loudness);
            let sample_rate = fmt
                .get("audioSampleRate")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u32>().ok())
                        .or_else(|| v.as_u64().map(|n| n as u32))
                });
            let kbps = (bitrate / 1000).max(64);
            let codec_tag = if clean_mime.contains("webm") { "OPUS" } else { "AAC" };
            ranked.push((
                codec_rank,
                bitrate,
                ResolvedStream {
                    video_id: video_id.to_string(),
                    url,
                    mime_type: clean_mime,
                    bitrate_kbps: kbps,
                    user_agent: user_agent.to_string(),
                    source_label: format!("{codec_tag} · {kbps} kbps"),
                    lossless: false,
                    loudness_db: fmt_loudness,
                    duration_sec,
                    sample_rate_hz: sample_rate,
                    origin: origin.map(ToString::to_string),
                },
            ));
        }
    }

    ranked.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    ranked.into_iter().map(|(_, _, s)| s).collect()
}

pub fn pick_mux_fallback(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
) -> Option<ResolvedStream> {
    pick_mux_fallback_with_cipher(video_id, root, user_agent, origin, None)
}

pub fn pick_mux_fallback_with_cipher(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
    cipher_ops: Option<&[CipherOp]>,
) -> Option<ResolvedStream> {
    let progressive = root.pointer("/streamingData/formats").and_then(Value::as_array)?;
    let duration_sec = extract_player_duration_sec(root);
    progressive.iter().find_map(|fmt| {
        let itag = fmt.get("itag").and_then(Value::as_u64).unwrap_or(0);
        let url = resolve_format_url(fmt, cipher_ops)?;
        let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
        if itag != 18 && !mime.to_lowercase().starts_with("video/mp4") {
            return None;
        }
        let clean_mime = mime.split(';').next().unwrap_or("video/mp4").trim().to_string();
        let bitrate = fmt
            .get("bitrate")
            .or_else(|| fmt.get("averageBitrate"))
            .and_then(Value::as_u64)
            .unwrap_or(128_000) as u32;
        let kbps = (bitrate / 1000).max(64);
        Some(ResolvedStream {
            video_id: video_id.to_string(),
            url,
            mime_type: clean_mime,
            bitrate_kbps: kbps,
            user_agent: user_agent.to_string(),
            source_label: format!("MP4 · {kbps} kbps"),
            lossless: false,
            loudness_db: None,
            duration_sec,
            sample_rate_hz: Some(44100),
            origin: origin.map(ToString::to_string),
        })
    })
}

pub fn pick_video_candidates(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
) -> Vec<ResolvedStream> {
    pick_video_candidates_with_cipher(video_id, root, user_agent, origin, None)
}

pub fn pick_video_candidates_with_cipher(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
    cipher_ops: Option<&[CipherOp]>,
) -> Vec<ResolvedStream> {
    let adaptive = root
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array);
    let progressive = root
        .pointer("/streamingData/formats")
        .and_then(Value::as_array);
    let duration_sec = extract_player_duration_sec(root);

    let mut ranked: Vec<(u8, u32, ResolvedStream)> = Vec::new();
    for (is_prog, list) in [(false, adaptive), (true, progressive)] {
        let Some(arr) = list else { continue };
        for fmt in arr {
            let Some(url) = resolve_format_url(fmt, cipher_ops) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            let mime_low = mime.to_lowercase();
            if !mime_low.starts_with("video/") {
                continue;
            }
            let height = fmt.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
            if height == 0 || height > 1080 {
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
            let clean_mime = mime.split(';').next().unwrap_or("video/mp4").trim().to_string();
            let bitrate = fmt.get("bitrate").and_then(Value::as_u64).unwrap_or(800_000) as u32;
            ranked.push((
                codec_rank,
                height,
                ResolvedStream {
                    video_id: video_id.to_string(),
                    url,
                    mime_type: clean_mime,
                    bitrate_kbps: bitrate / 1000,
                    user_agent: user_agent.to_string(),
                    source_label: format!("{height}p Video"),
                    lossless: false,
                    loudness_db: None,
                    duration_sec,
                    sample_rate_hz: None,
                    origin: origin.map(ToString::to_string),
                },
            ));
        }
    }
    ranked.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    ranked.into_iter().map(|(_, _, s)| s).collect()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TrackPlayerMeta {
    pub duration_sec: Option<u32>,
    pub is_live: bool,
}

fn title_variant_tags(s: &str) -> std::collections::BTreeSet<&'static str> {
    let low = s.to_lowercase();
    let padded = format!(
        " {} ",
        low.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
            .collect::<String>()
    );
    let mut tags = std::collections::BTreeSet::new();
    for tag in [
        "super",
        "slowed",
        "sped",
        "speed",
        "reverb",
        "nightcore",
        "instrumental",
        "karaoke",
        "acoustic",
        "live",
        "remix",
        "remixed",
        "mix",
        "vip",
        "bootleg",
        "flip",
        "rework",
        "redux",
        "refix",
        "remake",
        "remode",
        "revamp",
        "revisit",
        "revisited",
        "resung",
        "rerecorded",
        "rerecord",
        "club",
        "dub",
        "edit",
        "radio",
        "version",
        "single",
        "session",
        "sessions",
        "demo",
        "anniversary",
        "lofi",
        "8d",
        "mash",
        "mashup",
        "cover",
        "tribute",
        "unplugged",
        "extended",
        "acapella",
        "stripped",
        "dj",
        "majestic",
        "tiktok",
        "boosted",
        "bass",
        "phonk",
        "drill",
        "house",
        "techno",
        "hardstyle",
        "synthwave",
        "orchestral",
        "piano",
        "guitar",
        "choir",
        "violin",
        "cello",
        "part",
        "pt",
        "intro",
        "outro",
        "interlude",
        "skit",
        "reinterpretation",
        "alt",
        "alternate",
    ] {
        let needle = format!(" {tag} ");
        if padded.contains(&needle) {
            tags.insert(tag);
        }
    }
    if padded.contains(" lo fi ") {
        tags.insert("lofi");
    }
    tags
}

fn is_harmless_parenthetical(inner: &str) -> bool {
    let trimmed = inner
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() {
        return true;
    }
    if matches!(words[0], "feat" | "ft" | "featuring" | "with") {
        return title_variant_tags(inner).is_empty();
    }
    // Strip pure remaster notices such as "(Remastered)" or "(2007 Remaster)".
    words.iter().all(|w| {
        matches!(*w, "remaster" | "remastered" | "digital" | "audio" | "hd")
            || (w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()))
    })
}

fn normalize_artist_token(s: &str) -> String {
    s.to_lowercase()
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string()
}

fn core_track_title(s: &str) -> String {
    let mut cleaned = s.to_lowercase();
    for open_c in ['(', '['] {
        let close_c = if open_c == '(' { ')' } else { ']' };
        let mut cursor = 0;
        while let Some(rel_a) = cleaned[cursor..].find(open_c) {
            let a = cursor + rel_a;
            if let Some(rel_b) = cleaned[a..].find(close_c) {
                let inner = &cleaned[a + 1..a + rel_b];
                if is_harmless_parenthetical(inner) {
                    cleaned.replace_range(a..=a + rel_b, " ");
                    continue;
                }
                cursor = a + rel_b + 1;
            } else {
                break;
            }
        }
    }
    cleaned
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ensures external lossless/Hi-Fi sources NEVER substitute a slowed/sped-up/remix/live
/// variant when matching a track, and rejects mismatched artists or remix albums/artists.
pub fn strict_track_match(
    expected_title: &str,
    expected_artist: &str,
    cand_title: &str,
    cand_artist: &str,
) -> bool {
    strict_track_match_with_album(expected_title, expected_artist, cand_title, cand_artist, None)
}

pub fn strict_track_match_with_album(
    expected_title: &str,
    expected_artist: &str,
    cand_title: &str,
    cand_artist: &str,
    cand_album: Option<&str>,
) -> bool {
    let exp_tags = title_variant_tags(expected_title);
    let cand_tags = title_variant_tags(cand_title);
    if exp_tags != cand_tags {
        return false;
    }
    // Reject external candidates whose album or artist credit sneaks in remix/cover/live/slowed/DJ tags
    // when the requested track didn't ask for them (e.g. title "Softly" on album "Softly (DJ Shadow Remix)").
    let mut extra_tags = title_variant_tags(cand_artist);
    if let Some(alb) = cand_album {
        extra_tags.extend(title_variant_tags(alb));
    }
    let exp_artist_tags = title_variant_tags(expected_artist);
    for forbidden in [
        "remix",
        "remixed",
        "mix",
        "bootleg",
        "mashup",
        "cover",
        "tribute",
        "karaoke",
        "instrumental",
        "slowed",
        "reverb",
        "sped",
        "nightcore",
        "lofi",
        "live",
        "unplugged",
        "8d",
        "dj",
        "rework",
        "club",
        "edit",
        "radio",
        "remake",
        "refix",
        "majestic",
        "version",
        "flip",
    ] {
        if extra_tags.contains(forbidden)
            && !exp_tags.contains(forbidden)
            && !exp_artist_tags.contains(forbidden)
        {
            return false;
        }
    }

    let a = core_track_title(expected_title);
    let b = core_track_title(cand_title);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    // Exact core title match (after stripping non-variant feat/remaster parens),
    // preventing "Lose Control" from matching "Lose Control - Part 2" or "Lose Control (Outro)".
    let title_ok = a == b
        || (a.len() >= 6
            && (b.starts_with(&format!("{a} remaster")) || a.starts_with(&format!("{b} remaster"))));
    if !title_ok {
        return false;
    }
    let exp_artists: Vec<String> = sonora_model::split_artists(expected_artist)
        .into_iter()
        .map(|s| normalize_artist_token(&s))
        .filter(|s| !s.is_empty())
        .collect();
    if exp_artists.is_empty() {
        return true;
    }
    if cand_artist.trim().is_empty() {
        return false;
    }
    let cand_artists: Vec<String> = sonora_model::split_artists(cand_artist)
        .into_iter()
        .map(|s| normalize_artist_token(&s))
        .filter(|s| !s.is_empty())
        .collect();
    let Some(lead_cand) = cand_artists.first() else {
        return false;
    };
    let artist_matches = |ca: &str, ea: &str| ca == ea || ca.contains(ea) || ea.contains(ca);
    // Reject unexpected lead collaborator/remixer (e.g. "Majestic, Boney M." for "Boney M.").
    if !exp_artists.iter().any(|ea| artist_matches(lead_cand, ea)) {
        return false;
    }
    let primary_exp = &exp_artists[0];
    cand_artists.iter().any(|ca| artist_matches(ca, primary_exp))
}

#[cfg(test)]
mod tests {
    #[test]
    fn aac_bitrate_requires_container_and_full_size() {
        let prefix = b"\x00\x00\x00\x18ftypM4A ";
        assert_eq!(super::verified_aac_bitrate(prefix, Some(7_200_000), 180), Some(320));
        assert_eq!(super::verified_aac_bitrate(prefix, Some(2_160_000), 180), None);
        assert_eq!(super::verified_aac_bitrate(b"<html>not audio", Some(7_200_000), 180), None);
        assert_eq!(super::verified_aac_bitrate(prefix, None, 180), None);
        assert_eq!(super::verified_aac_bitrate(prefix, Some(u64::MAX), 180), None);
    }
    use super::*;

    #[test]
    fn prefers_highest_bitrate_opus_audio() {
        let mock = json!({
            "streamingData": {
                "adaptiveFormats": [
                    { "mimeType": "video/mp4; codecs=\"avc1\"", "bitrate": 1200000, "url": "https://example.com/v" },
                    { "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130000, "url": "https://example.com/aac" },
                    { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 162000, "url": "https://example.com/opus" }
                ]
            }
        });
        let picked = pick_best_audio_format("vid1", &mock, "UA").unwrap();
        assert_eq!(picked.url, "https://example.com/opus");
        assert_eq!(picked.mime_type, "audio/webm");
        assert_eq!(picked.bitrate_kbps, 162);
    }

    #[test]
    fn rejects_slowed_and_sped_up_version_mismatches() {
        assert!(!strict_track_match(
            "Stereo Love",
            "icxn",
            "Stereo Love (Super Slowed)",
            "icxn"
        ));
        assert!(!strict_track_match(
            "Stereo Love (Slowed)",
            "icxn",
            "Stereo Love (Super Slowed)",
            "icxn"
        ));
        assert!(!strict_track_match(
            "Stereo Love (Slowed)",
            "icxn",
            "Stereo Love (Sped Up)",
            "icxn"
        ));
        assert!(!strict_track_match_with_album(
            "Softly",
            "Karan Aujla",
            "Softly",
            "Karan Aujla, DJ Shadow",
            Some("Softly (Club Remix)")
        ));
        assert!(!strict_track_match(
            "Lose Control",
            "Teddy Swims",
            "Lose Control (Live From The Village)",
            "Teddy Swims"
        ));
        assert!(strict_track_match(
            "Stereo Love (Super Slowed)",
            "icxn",
            "Stereo Love (Super Slowed)",
            "icxn"
        ));
        assert!(strict_track_match(
            "Starboy (feat. Daft Punk)",
            "The Weeknd, Daft Punk",
            "Starboy",
            "The Weeknd"
        ));
    }

    #[test]
    fn rejects_rasputin_remixes_and_unexpected_lead_artists() {
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin",
            "Majestic, Boney M."
        ));
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (Majestic)",
            "Boney M."
        ));
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (7\" Version)",
            "Boney M."
        ));
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (Radio Edit)",
            "Boney M."
        ));
        assert!(!strict_track_match_with_album(
            "Rasputin",
            "Boney M.",
            "Rasputin",
            "Boney M.",
            Some("Rasputin (Club Mix)")
        ));
        assert!(strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin",
            "Boney M"
        ));
        assert!(strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (Remastered)",
            "Boney M."
        ));
        assert!(strict_track_match(
            "Softly",
            "Karan Aujla",
            "Softly",
            "Karan Aujla, Ikky"
        ));
    }

    #[test]
    fn extracts_progressive_mux_fallback_when_adaptive_missing() {
        let mock = json!({
            "videoDetails": { "lengthSeconds": "215" },
            "streamingData": {
                "adaptiveFormats": [
                    { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 160000, "signatureCipher": "s=abc&url=https://example.com" }
                ],
                "formats": [
                    { "itag": 18, "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"", "bitrate": 500000, "url": "https://example.com/prog18.mp4" }
                ]
            }
        });
        assert!(pick_best_audio_format("vid2", &mock, "UA").is_none());
        let mux = pick_mux_fallback("vid2", &mock, "UA", Some("https://www.youtube.com")).unwrap();
        assert_eq!(mux.url, "https://example.com/prog18.mp4");
        assert_eq!(mux.mime_type, "video/mp4");
        assert_eq!(mux.duration_sec, Some(215));
    }

    #[test]
    fn extracts_player_js_url_and_deciphers_audio_candidates() {
        let iframe_js = r#"var scriptUrl='https:\/\/www.youtube.com\/s\/player\/abcd1234\/player_ias.vflset\/en_US\/base.js';"#;
        let (key, url) = extract_player_js_url(iframe_js).unwrap();
        assert_eq!(key, "abcd1234");
        assert_eq!(
            url,
            "https://www.youtube.com/s/player/abcd1234/player_ias.vflset/en_US/base.js"
        );

        let mock = json!({
            "videoDetails": { "lengthSeconds": "200" },
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "mimeType": "audio/webm; codecs=\"opus\"",
                        "bitrate": 160000,
                        "signatureCipher": "s=abcdef&sp=sig&url=https%3A%2F%2Faudio.example.com%2Fvideoplayback%3Fitag%3D251"
                    }
                ]
            }
        });
        assert!(streaming_data_has_cipher(&mock));
        assert!(pick_audio_candidates("vid3", &mock, "UA", None).is_empty());

        let ops = [
            CipherOp::Swap { index: 2 },
            CipherOp::Reverse,
            CipherOp::Slice { count: 1 },
        ];
        let decoded = pick_audio_candidates_with_cipher("vid3", &mock, "UA", None, Some(&ops));
        assert_eq!(decoded.len(), 1);
        assert!(decoded[0].url.contains("sig=edabc"));
    }

    #[tokio::test]
    #[ignore]
    async fn live_youtube_stream_resolves_and_streams_audio_bytes() {
        let ytm = YtmClient::new(None).unwrap();
        let songs = ytm.search_songs("Karan Aujla Tell Me", None).await.unwrap();
        assert!(!songs.is_empty(), "expected search results from YT Music");
        let first = &songs[0];
        println!("Testing live track: {} - {} ({})", first.title, first.artist, first.id);

        let resolved = ytm
            .resolve_stream_with_quality(
                &first.id,
                None,
                None,
                false,
                true,
                Some((&first.title, &first.artist)),
            )
            .await
            .expect("resolve_stream_with_quality failed");
        println!(
            "Resolved: {} | {} kbps | {}",
            resolved.source_label, resolved.bitrate_kbps, resolved.mime_type
        );

        let resp = ytm
            .http_client()
            .get(&resolved.url)
            .header("User-Agent", &resolved.user_agent)
            .header("Range", "bytes=0-4095")
            .send()
            .await
            .expect("audio byte range fetch failed");
        let status = resp.status();
        let bytes = resp.bytes().await.unwrap();
        println!("Audio fetch HTTP {} ({} bytes)", status, bytes.len());
        assert!(
            status.is_success() || status.as_u16() == 206,
            "expected HTTP 200/206 from media server, got {status}"
        );
        assert!(bytes.len() >= 1024, "expected real audio bytes, got {}", bytes.len());
    }
}
