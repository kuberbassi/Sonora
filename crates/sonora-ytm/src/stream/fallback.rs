use super::*;

impl YtmClient {
    /// Searches public YouTube Music video/song uploads for a matching non-Premium copy when
    /// YouTube gates the original album art-track behind Music Premium.
    pub(super) async fn find_free_youtube_alternate(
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

    pub(super) async fn try_lossless_addon(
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

    pub(super) async fn try_jiosaavn(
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
