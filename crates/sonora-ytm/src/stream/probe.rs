use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ProbeReachability {
    Unreachable,
    ShortRangeOnly,
    FullRange,
}

impl YtmClient {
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

    /// Verifies a live HLS manifest returns HTTP 2xx and starts with `#EXTM3U` without sending a Range header.
    pub(super) async fn verify_hls_manifest_playable(&self, media_url: &str, ua: &str, origin: Option<&str>) -> bool {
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
    pub(super) async fn probe_stream_reachability(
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
    pub(super) async fn verify_stream_url_playable(&self, media_url: &str, ua: &str, origin: Option<&str>) -> bool {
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
}
