use crate::crypto::sapisid_hash_header;
use crate::{YtmClient, YtmError, YtmResult};
use serde_json::{Value, json};
use sonora_model::ResolvedStream;
use std::time::{Duration, Instant};

/// Device clients MUST hit `www.youtube.com/youtubei/v1/player` (not `music.youtube.com`),
/// matching `Innertube.kt`'s `PlayerClient.apiBase()`.
const YT_PLAYER_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const VISITOR_TTL: Duration = Duration::from_secs(60 * 60);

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
        if prefer_lossless {
            if let (Some(base), Some((title, artist))) = (
                lossless_addon_url.map(str::trim).filter(|u| u.starts_with("https://")),
                track_hint,
            ) {
                if let Ok(Some(stream)) = self.try_lossless_addon(base, video_id, title, artist).await {
                    return Ok(stream);
                }
            }
        }

        let visitor = self.get_or_fetch_visitor_data().await;
        let mut last_err = String::from("No playable stream found");

        for profile in STREAM_CLIENTS {
            // Verify actual audio bytes are retrievable before accepting YouTube client URL
            match self
                .request_player_client(video_id, profile, visitor.as_deref(), None)
                .await
            {
                Ok((Some(stream), _)) => {
                    if self.verify_stream_url_playable(&stream.url, &stream.user_agent).await {
                        return Ok(stream);
                    }
                    last_err = format!("{} (stream 403/empty)", profile.name);
                }
                Ok((None, reason)) => {
                    let age_gated = reason.to_lowercase().contains("age")
                        || reason.to_lowercase().contains("inappropriate");
                    if age_gated && cookie.is_some() {
                        if let Ok((Some(authed), _)) = self
                            .request_player_client(video_id, profile, visitor.as_deref(), cookie)
                            .await
                        {
                            if self.verify_stream_url_playable(&authed.url, &authed.user_agent).await {
                                return Ok(authed);
                            }
                        }
                    }
                    last_err = format!("{} ({})", profile.name, reason);
                }
                Err(e) => last_err = format!("{}: {e}", profile.name),
            }
        }

        // Try lossless add-on as fallback if YouTube streams were unavailable
        if !prefer_lossless {
            if let (Some(base), Some((title, artist))) = (
                lossless_addon_url.map(str::trim).filter(|u| u.starts_with("https://")),
                track_hint,
            ) {
                if let Ok(Some(stream)) = self.try_lossless_addon(base, video_id, title, artist).await {
                    return Ok(stream);
                }
            }
        }

        if jiosaavn_enabled {
            if let Some((title, artist)) = track_hint {
                if let Ok(Some(stream)) = self.try_jiosaavn(video_id, title, artist).await {
                    return Ok(stream);
                }
            }
        }

        Err(YtmError::Parse(last_err))
    }

    /// Lightweight metadata-only duration lookup via YouTube's device `/player` endpoint,
    /// backed by an in-memory cache to avoid redundant network hits.
    pub async fn fetch_track_duration_sec(&self, video_id: &str) -> Option<u32> {
        let vid = video_id.trim();
        if vid.is_empty() {
            return None;
        }
        if let Ok(g) = self.duration_cache.lock() {
            if let Some(&sec) = g.get(vid) {
                return (sec > 0).then_some(sec);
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
            if let Some(sec) = extract_player_duration_sec(&root) {
                if let Ok(mut g) = self.duration_cache.lock() {
                    if g.len() > 2000 {
                        g.clear();
                    }
                    g.insert(vid.to_string(), sec);
                }
                return Some(sec);
            }
        }
        None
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
    ) -> YtmResult<(Option<ResolvedStream>, String)> {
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
            return Ok((None, reason));
        }

            let picked = pick_best_audio_format(
            video_id,
            &root,
            profile.user_agent,
        );
        let msg = if picked.is_some() {
            "OK".to_string()
        } else {
            "ciphered or missing progressive URL".to_string()
        };
        Ok((picked, msg))
    }

    async fn verify_stream_url_playable(&self, media_url: &str, ua: &str) -> bool {
        let Ok(resp) = self
            .http
            .get(media_url)
            .timeout(Duration::from_millis(2400))
            .header("User-Agent", ua)
            .header("Range", "bytes=0-4095")
            .send()
            .await
        else {
            return false;
        };
        if !resp.status().is_success() && resp.status().as_u16() != 206 {
            return false;
        }
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        if ct.starts_with("text/") || ct.contains("json") || ct.contains("xml") {
            return false;
        }
        resp.bytes().await.is_ok_and(|b| !b.is_empty())
    }

    async fn try_lossless_addon(
        &self,
        base: &str,
        video_id: &str,
        title: &str,
        artist: &str,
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
            let Some(track_id) = json_val.pointer("/tracks/0/id").and_then(Value::as_str) else {
                continue;
            };
            let matched_title = json_val
                .pointer("/tracks/0/title")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !loose_match(title, matched_title) {
                continue;
            }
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
                if !self.verify_stream_url_playable(media_url, crate::USER_AGENT).await {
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
        let resp = self.http.get(url).send().await?.error_for_status()?;
        let body: Value = resp.json().await?;
        let Some(first) = body.pointer("/results/0") else {
            return Ok(None);
        };
        let song_title = first.get("song").and_then(Value::as_str).unwrap_or("");
        if !loose_match(title, song_title) {
            return Ok(None);
        }
        if let Some(media_url) = first
            .get("media_preview_url")
            .and_then(Value::as_str)
            .map(|u| {
                u.replace("preview.saavncdn.com", "aac.saavncdn.com")
                    .replace("_96_p.mp4", "_320.mp4")
            })
        {
            if !self.verify_stream_url_playable(&media_url, crate::USER_AGENT).await {
                return Ok(None);
            }
            return Ok(Some(ResolvedStream {
                video_id: video_id.to_string(),
                url: media_url,
                mime_type: "audio/mp4".to_string(),
                bitrate_kbps: 320,
                user_agent: crate::USER_AGENT.to_string(),
                source_label: "Hi-Fi · AAC 320 kbps".to_string(),
                lossless: false,
                loudness_db: None,
                duration_sec: None,
                sample_rate_hz: Some(44100),
            }));
        }
        Ok(None)
    }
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

    let mut best: Option<(u8, u32, String, String, Option<f64>, Option<u32>)> = None;
    for list in [adaptive, progressive].into_iter().flatten() {
        for fmt in list {
            let Some(url) = fmt.get("url").and_then(Value::as_str) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            if !mime.starts_with("audio/") {
                continue;
            }
            let bitrate = fmt
                .get("bitrate")
                .or_else(|| fmt.get("averageBitrate"))
                .and_then(Value::as_u64)
                .unwrap_or(128_000) as u32;
            let clean_mime = mime.split(';').next().unwrap_or("audio/webm").trim().to_string();
            let codec_rank = if clean_mime.contains("webm") || mime.contains("opus") {
                2u8
            } else {
                1u8
            };
            let fmt_loudness = fmt.get("loudnessDb").and_then(Value::as_f64).or(global_loudness);
            let sample_rate = fmt
                .get("audioSampleRate")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<u32>().ok()).or_else(|| v.as_u64().map(|n| n as u32)));
            let replace = match &best {
                None => true,
                Some((r, br, _, _, _, _)) => (codec_rank, bitrate) > (*r, *br),
            };
            if replace {
                best = Some((codec_rank, bitrate, url.to_string(), clean_mime, fmt_loudness, sample_rate));
            }
        }
    }

    best.map(|(_, bps, url, mime_type, loudness_db, sample_rate_hz)| {
        let kbps = (bps / 1000).max(64);
        let codec_tag = if mime_type.contains("webm") { "OPUS" } else { "AAC" };
        ResolvedStream {
            video_id: video_id.to_string(),
            url,
            mime_type,
            bitrate_kbps: kbps,
            user_agent: user_agent.to_string(),
            source_label: format!("{codec_tag} · {kbps} kbps"),
            lossless: false,
            loudness_db,
            duration_sec,
            sample_rate_hz,
        }
    })
}

fn loose_match(expected: &str, candidate: &str) -> bool {
    let norm = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let a = norm(expected);
    let b = norm(candidate);
    !a.is_empty() && (a == b || b.contains(&a) || a.contains(&b))
}

#[cfg(test)]
mod tests {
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
