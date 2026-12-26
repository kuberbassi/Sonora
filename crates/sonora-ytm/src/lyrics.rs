use crate::{YtmClient, YtmError, YtmResult};
use serde_json::Value;
use sonora_model::{LyricLine, LyricWord, LyricsBundle, SkipSegment, SongBio};
use std::time::Duration;

const LYRICS_TIMEOUT: Duration = Duration::from_secs(7);

impl YtmClient {
    pub async fn translate_lyric_lines(&self, lines: &[String], target: &str) -> YtmResult<Vec<Option<String>>> {
        const TARGETS: &str = "romanize,ar,en,fr,es,de,it,pt,ru,tr,fa,ur,hi,bn,pa,ta,te,ml,kn,mr,gu,ne,si,my,km,lo,th,vi,id,ms,tl,zh-CN,zh-TW,ja,ko,nl,sv,no,da,fi,pl,cs,sk,hu,ro,bg,hr,sr,sl,uk,be,el,he,am,sw,ha,yo,ig,so,af,ca,eu,gl,is,ga,lt,lv,et,mk,sq,az,ka,hy,kk,uz,mn,yi,la,eo";
        if !TARGETS.split(',').any(|code| code == target) || lines.len() > 500
            || lines.iter().map(|line| line.len()).sum::<usize>() > 60_000
        {
            return Err(YtmError::Parse("Invalid lyric translation request".into()));
        }
        let mut result = vec![None; lines.len()];
        let work = lines.iter().enumerate().filter(|(_, line)| !line.trim().is_empty()).collect::<Vec<_>>();
        let deadline = std::time::Instant::now() + Duration::from_secs(35);
        let mut fallback_cache = std::collections::HashMap::<String, Option<String>>::new();
        let mut offset = 0;
        while offset < work.len() {
            let mut end = offset;
            let mut length = 0;
            while end < work.len() && (end == offset || length + work[end].1.chars().count() + 1 <= 900) {
                length += work[end].1.chars().count() + 1;
                end += 1;
            }
            let chunk = &work[offset..end];
            let joined = chunk.iter().map(|(_, line)| line.as_str()).collect::<Vec<_>>().join("\n");
            let Some(translated) = self.translate_lyric_text(&joined, target).await else {
                return Err(YtmError::Parse("Lyrics translation is unavailable".into()));
            };
            let parts = translated.split('\n').collect::<Vec<_>>();
            if parts.len() == chunk.len() {
                for ((index, _), text) in chunk.iter().zip(parts) {
                    result[*index] = (!text.trim().is_empty()).then(|| text.trim().to_owned());
                }
                offset = end;
                continue;
            }
            // A provider may collapse newlines. Translate individual lines only in that case,
            // so a response can never be attached to the wrong timestamp.
            for (index, line) in chunk {
                if std::time::Instant::now() >= deadline { return Ok(result); }
                if let Some(cached) = fallback_cache.get(line.as_str()) {
                    result[*index] = cached.clone();
                } else {
                    let translated = self.translate_lyric_text(line, target).await
                        .filter(|text| !text.trim().is_empty());
                    fallback_cache.insert((*line).clone(), translated.clone());
                    result[*index] = translated;
                }
            }
            offset = end;
        }
        if !work.is_empty() && result.iter().all(Option::is_none) {
            return Err(YtmError::Parse("Lyrics translation is unavailable".into()));
        }
        Ok(result)
    }

    async fn translate_lyric_text(&self, text: &str, target: &str) -> Option<String> {
        if target == "romanize" {
            let response = self.http.get("https://clients5.google.com/translate_a/single")
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
                .header("Accept", "application/json,text/plain,*/*")
                .query(&[("client", "dict-chrome-ex"), ("sl", "auto"), ("tl", "en"), ("dt", "rm"), ("q", text)])
                .timeout(Duration::from_secs(10))
                .send()
                .await.ok()?.error_for_status().ok()?;
            let json = response.json::<Value>().await.ok()?;
            return parse_google_romanize_json(&json);
        }

        let spaced = !matches!(target.split('-').next(), Some("zh" | "ja" | "th" | "lo" | "km" | "my" | "bo"));

        // Primary: Chrome extension translate endpoint (far less rate-limited than /translate_a/single).
        if let Ok(response) = self.http.get("https://clients5.google.com/translate_a/t")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .header("Accept", "application/json,text/plain,*/*")
            .query(&[("client", "dict-chrome-ex"), ("sl", "auto"), ("tl", target), ("q", text)])
            .timeout(Duration::from_secs(10))
            .send()
            .await
        {
            if let Ok(ok_resp) = response.error_for_status() {
                if let Ok(json) = ok_resp.json::<Value>().await {
                    if let Some(parsed) = parse_google_translate_json(&json, spaced) {
                        return Some(parsed);
                    }
                }
            }
        }

        // Fallback: classic /translate_a/single endpoint.
        let response = self.http.get("https://translate.googleapis.com/translate_a/single")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .header("Accept", "application/json,text/plain,*/*")
            .query(&[("client","gtx"), ("sl","auto"), ("tl",target), ("dt","t"), ("dj","1"), ("q",text)])
            .timeout(Duration::from_secs(10)).send().await.ok()?.error_for_status().ok()?;
        let json = response.json::<Value>().await.ok()?;
        parse_google_translate_json(&json, spaced)
    }

    /// Races word-synced karaoke providers (BetterLyrics TTML, LyricsPlus, Portato QRC, SimpMusic RichSync)
    /// and line-synced fallback (LRCLIB) in parallel, returning the highest-fidelity timed result.
    pub async fn fetch_lyrics(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_s: Option<u64>,
    ) -> YtmResult<Option<LyricsBundle>> {
        self.fetch_lyrics_with_id(None, title, artist, album, duration_s)
            .await
    }

    pub async fn fetch_lyrics_with_id(
        &self,
        video_id: Option<&str>,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_s: Option<u64>,
    ) -> YtmResult<Option<LyricsBundle>> {
        let clean_title = clean_track_title(title);
        let primary_artist = sonora_model::split_artists(artist)
            .into_iter()
            .next()
            .unwrap_or(artist)
            .trim()
            .to_string();

        let effective_duration = match (duration_s.filter(|&d| d > 0), video_id) {
            (Some(d), _) => Some(d),
            (None, Some(vid)) if vid.trim().len() == 11 => self
                .fetch_track_duration_sec(vid)
                .await
                .map(|s| s as u64),
            _ => None,
        };

        let (bl, lp, sm, lrc) = tokio::join!(
            self.try_better_lyrics(&clean_title, &primary_artist, effective_duration),
            self.try_lyrics_plus(&clean_title, &primary_artist, album, effective_duration),
            self.try_simpmusic(&clean_title, &primary_artist, video_id, effective_duration),
            self.try_lrclib(&clean_title, &primary_artist, album, effective_duration),
        );

        let refs: Vec<LyricsBundle> = [sm, lrc]
            .into_iter()
            .flatten()
            .filter_map(|b| clean_bundle(b, effective_duration))
            .collect();
        let all: Vec<LyricsBundle> = [bl, lp]
            .into_iter()
            .flatten()
            .filter_map(|b| clean_bundle(b, effective_duration))
            .chain(refs.clone())
            .collect();

        if let Some(mut best) = all.into_iter().max_by_key(bundle_sort_key) {
            // Align constant intro/cut offset against exact videoId/LRCLIB references (e.g. MV vs audio cut)
            for reference in &refs {
                if reference.source != best.source && align_constant_shift(&mut best, reference) {
                    break;
                }
            }
            return Ok(Some(best));
        }

        // Last resort: YouTube Music's own native Lyrics sheet or YouTube timed transcript
        if let Some(vid) = video_id.map(str::trim).filter(|s| s.len() == 11) {
            if let Some((lrc_opt, plain)) = self.fetch_ytm_native_lyrics(vid).await {
                if let Some(lrc_raw) = lrc_opt {
                    let lines = parse_lrc_with_duration(&lrc_raw, effective_duration.map(|s| s * 1000));
                    if !lines.is_empty() {
                        return Ok(clean_bundle(
                            LyricsBundle {
                                synced_lines: lines,
                                plain_lyrics: None,
                                source: "YouTube Captions".to_string(),
                                instrumental: false,
                            },
                            effective_duration,
                        ));
                    }
                }
                if !plain.trim().is_empty() {
                    return Ok(clean_bundle(
                        LyricsBundle {
                            synced_lines: Vec::new(),
                            plain_lyrics: Some(plain),
                            source: "YouTube Music".to_string(),
                            instrumental: false,
                        },
                        effective_duration,
                    ));
                }
            }
        }

        Ok(None)
    }

    async fn try_better_lyrics(
        &self,
        title: &str,
        artist: &str,
        duration_s: Option<u64>,
    ) -> Option<LyricsBundle> {
        let mut best: Option<LyricsBundle> = None;
        for (endpoint, source_name) in [
            ("https://lyrics-api.boidu.dev/getLyrics", "Better Lyrics"),
            ("https://lyrics-api.boidu.dev/qq/getLyrics", "Better Lyrics"),
        ] {
            let mut params = vec![("s", title.to_string()), ("a", artist.to_string())];
            if let Some(d) = duration_s.filter(|&d| d > 0) {
                params.push(("d", d.to_string()));
            }
            let Ok(url) = url::Url::parse_with_params(endpoint, &params) else {
                continue;
            };
            let Ok(resp) = self
                .http
                .get(url)
                .timeout(LYRICS_TIMEOUT)
                .header("User-Agent", "Sonora (+https://github.com/kuberbassi/Sonora)")
                .send()
                .await
            else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(v) = resp.json::<Value>().await else {
                continue;
            };
            let meta_title = v
                .pointer("/metadata/title")
                .or_else(|| v.get("title"))
                .or_else(|| v.get("track"))
                .or_else(|| v.get("song"))
                .and_then(Value::as_str);
            let meta_artist = v
                .pointer("/metadata/artist")
                .or_else(|| v.get("artist"))
                .and_then(Value::as_str);
            if !metadata_acceptable(title, artist, meta_title, meta_artist) {
                continue;
            }
            if let Some(ttml) = v.get("ttml").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                if ttml_duration_matches(ttml, duration_s) {
                    let lines = parse_ttml_lyrics(ttml);
                    if !lines.is_empty() {
                        let cand = LyricsBundle {
                            synced_lines: lines,
                            plain_lyrics: None,
                            source: source_name.to_string(),
                            instrumental: false,
                        };
                        if let Some(cleaned) = clean_bundle(cand, duration_s) {
                            if best.as_ref().is_none_or(|b| bundle_rank(&cleaned) > bundle_rank(b)) {
                                best = Some(cleaned);
                            }
                        }
                        if best.as_ref().is_some_and(|b| bundle_rank(b) >= 3) {
                            return best;
                        }
                    }
                }
            }
            if let Some(qrc) = v.get("lyrics").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                let lines = parse_qrc_lyrics(qrc);
                if !lines.is_empty() {
                    let cand = LyricsBundle {
                        synced_lines: lines,
                        plain_lyrics: None,
                        source: source_name.to_string(),
                        instrumental: false,
                    };
                    if let Some(cleaned) = clean_bundle(cand, duration_s) {
                        if best.as_ref().is_none_or(|b| bundle_sort_key(&cleaned) > bundle_sort_key(b)) {
                            best = Some(cleaned);
                        }
                    }
                }
            }
        }
        best
    }

    async fn try_lyrics_plus(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_s: Option<u64>,
    ) -> Option<LyricsBundle> {
        for server in [
            "https://lyricsplus.binimum.org",
            "https://lyricsplus.prjktla.my.id",
        ] {
            let mut params = vec![
                ("title", title.to_string()),
                ("artist", artist.to_string()),
            ];
            if let Some(d) = duration_s.filter(|&d| d > 0) {
                params.push(("duration", d.to_string()));
            }
            if let Some(al) = album.filter(|s| !s.trim().is_empty()) {
                params.push(("album", al.to_string()));
            }
            let Ok(url) = url::Url::parse_with_params(&format!("{server}/v2/lyrics/get"), &params)
            else {
                continue;
            };
            let Ok(resp) = self
                .http
                .get(url)
                .timeout(LYRICS_TIMEOUT)
                .header("User-Agent", "Sonora (+https://github.com/kuberbassi/Sonora)")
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
            let meta_title = root
                .pointer("/metadata/title")
                .or_else(|| root.get("title"))
                .and_then(Value::as_str);
            let meta_artist = root
                .pointer("/metadata/artist")
                .or_else(|| root.get("artist"))
                .and_then(Value::as_str);
            if !metadata_acceptable(title, artist, meta_title, meta_artist) {
                continue;
            }
            if let Some(parsed) = parse_lyrics_plus(&root, duration_s) {
                return Some(parsed);
            }
        }
        None
    }

    async fn try_simpmusic(
        &self,
        title: &str,
        artist: &str,
        video_id: Option<&str>,
        duration_s: Option<u64>,
    ) -> Option<LyricsBundle> {
        let vid = video_id.map(str::trim).filter(|s| s.len() == 11)?;
        let url = format!("https://api-lyrics.simpmusic.org/v1/{vid}");
        let resp = self
            .http
            .get(&url)
            .timeout(LYRICS_TIMEOUT)
            .header("User-Agent", "SimpMusicLyrics/1.0")
            .header("Accept", "application/json")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let root: Value = resp.json().await.ok()?;
        parse_simpmusic(&root, title, artist, vid, duration_s)
    }

    async fn try_lrclib(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_s: Option<u64>,
    ) -> Option<LyricsBundle> {
        let mut params = vec![
            ("track_name", title.to_string()),
            ("artist_name", artist.to_string()),
        ];
        if let Some(al) = album.filter(|s| !s.trim().is_empty()) {
            params.push(("album_name", al.to_string()));
        }
        if let Some(d) = duration_s.filter(|&d| d > 0) {
            params.push(("duration", d.to_string()));
        }

        if let Ok(url) = url::Url::parse_with_params("https://lrclib.net/api/get", &params) {
            if let Ok(resp) = self.http.get(url).timeout(LYRICS_TIMEOUT).send().await {
                if resp.status().is_success() {
                    if let Ok(v) = resp.json::<Value>().await {
                        let cand_t = v.get("trackName").and_then(Value::as_str);
                        let cand_a = v.get("artistName").and_then(Value::as_str);
                        if metadata_acceptable(title, artist, cand_t, cand_a) {
                            if let Some(bundle) = parse_lrclib_entry(&v, duration_s) {
                                return Some(bundle);
                            }
                        }
                    }
                }
            }
        }

        let q = format!("{title} {artist}");
        let search_url =
            url::Url::parse_with_params("https://lrclib.net/api/search", &[("q", q)]).ok()?;
        let resp = self
            .http
            .get(search_url)
            .timeout(LYRICS_TIMEOUT)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let arr: Value = resp.json().await.ok()?;
        arr.as_array()?
            .iter()
            .filter_map(|v| {
                let tn = v.get("trackName").and_then(Value::as_str);
                let an = v.get("artistName").and_then(Value::as_str);
                if !strict_lrclib_match(title, artist, tn, an) {
                    return None;
                }
                parse_lrclib_entry(v, duration_s)
            })
            .max_by_key(bundle_rank)
    }
}

/// Parses a SponsorBlock hash-prefix response, selecting only `skip` segments for `video_id`.
/// Mirrors Android `SponsorBlock.parse`.
pub fn parse_sponsorblock_prefix_response(body: &str, video_id: &str) -> Vec<SkipSegment> {
    let Ok(Value::Array(videos)) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(video) = videos
        .iter()
        .find(|v| v.get("videoID").and_then(Value::as_str) == Some(video_id))
    else {
        return Vec::new();
    };
    let Some(Value::Array(segments)) = video.get("segments") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in segments {
        let action_type = item.get("actionType").and_then(Value::as_str).unwrap_or("skip");
        if action_type != "skip" {
            continue;
        }
        let Some(Value::Array(span)) = item.get("segment") else {
            continue;
        };
        if span.len() < 2 {
            continue;
        }
        let Some(start) = span[0].as_f64() else {
            continue;
        };
        let Some(end) = span[1].as_f64() else {
            continue;
        };
        if end <= start {
            continue;
        }
        let start_ms = (start * 1000.0).round() as u64;
        let end_ms = (end * 1000.0).round() as u64;
        if end_ms > start_ms {
            let uuid = item
                .get("UUID")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("{start}-{end}"));
            let video_duration_ms = item
                .get("videoDuration")
                .and_then(Value::as_f64)
                .filter(|d| d.is_finite() && *d > 0.0)
                .map(|d| (d * 1000.0).round() as u64);
            out.push(SkipSegment {
                start_ms,
                end_ms,
                category: item.get("category").and_then(Value::as_str).unwrap_or("skip").to_string(),
                uuid: Some(uuid),
                video_duration_ms,
            });
        }
    }
    out.sort_by_key(|s| s.start_ms);
    out
}

impl YtmClient {
    /// Privacy-preserving SponsorBlock lookup using the first 4 hex digits of SHA-256(video_id).
    pub async fn fetch_sponsorblock_by_prefix(
        &self,
        hash_prefix: &str,
        video_id: &str,
        categories: &[String],
    ) -> YtmResult<Vec<SkipSegment>> {
        if categories.is_empty() || hash_prefix.len() < 4 {
            return Ok(Vec::new());
        }
        let cats_json = serde_json::to_string(categories).map_err(|e| YtmError::Parse(e.to_string()))?;
        let endpoint = format!("https://sponsor.ajay.app/api/skipSegments/{}", &hash_prefix[..4]);
        let url = url::Url::parse_with_params(
            &endpoint,
            &[("categories", cats_json.as_str()), ("actionTypes", "[\"skip\"]")],
        )
        .map_err(|e| YtmError::Parse(e.to_string()))?;
        let resp = self.http.get(url).send().await?;
        if resp.status().as_u16() == 404 || !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let body = resp.text().await?;
        Ok(parse_sponsorblock_prefix_response(&body, video_id))
    }

    pub async fn fetch_sponsorblock(&self, video_id: &str) -> YtmResult<Vec<SkipSegment>> {
        let url = url::Url::parse_with_params(
            "https://sponsor.ajay.app/api/skipSegments",
            &[
                ("videoID", video_id),
                ("categories", "[\"music_offtopic\",\"intro\",\"outro\"]"),
            ],
        )
        .map_err(|e| YtmError::Parse(e.to_string()))?;
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let items: Value = resp.json().await?;
        let mut out = Vec::new();
        if let Some(arr) = items.as_array() {
            for item in arr {
                let category = item.get("category").and_then(Value::as_str).unwrap_or("skip").to_string();
                if let Some(seg) = item.get("segment").and_then(Value::as_array) {
                    if seg.len() == 2 {
                        let start_ms = (seg[0].as_f64().unwrap_or(0.0) * 1000.0).round() as u64;
                        let end_ms = (seg[1].as_f64().unwrap_or(0.0) * 1000.0).round() as u64;
                        if end_ms > start_ms {
                            out.push(SkipSegment {
                                start_ms,
                                end_ms,
                                category,
                                uuid: item.get("UUID").and_then(Value::as_str).map(str::to_string),
                                video_duration_ms: item
                                    .get("videoDuration")
                                    .and_then(Value::as_f64)
                                    .filter(|d| d.is_finite() && *d > 0.0)
                                    .map(|d| (d * 1000.0).round() as u64),
                            });
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    pub async fn fetch_wikipedia_bio(&self, query: &str) -> YtmResult<Option<SongBio>> {
        let slug = query.trim().replace(' ', "_");
        let url = format!(
            "https://en.wikipedia.org/api/rest_v1/page/summary/{}",
            url::form_urlencoded::byte_serialize(slug.as_bytes()).collect::<String>()
        );
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let body: Value = resp.json().await?;
        if body.get("type").and_then(Value::as_str) == Some("disambiguation") {
            return Ok(None);
        }
        let Some(extract) = body.get("extract").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
            return Ok(None);
        };
        let page_url = body
            .pointer("/content_urls/desktop/page")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        Ok(Some(SongBio {
            source: "Wikipedia".to_string(),
            summary: extract.to_string(),
            url: page_url,
        }))
    }
}

fn clean_track_title(raw: &str) -> String {
    let mut base = raw.trim().to_string();
    for marker in [
        " (Official",
        " [Official",
        " (Lyric",
        " [Lyric",
        " (Audio",
        " (Video",
        " (Music Video",
        " (Visualizer",
        " [Visualizer",
        " (Slowed",
        " (Super Slowed",
        " [Slowed",
        " - Slowed",
        " - Super Slowed",
        " (with ",
        " (feat.",
        " (ft.",
        " [feat.",
        " [From ",
        " (From ",
        " [Explicit",
        " (Explicit",
    ] {
        let lower = base.to_lowercase();
        let needle = marker.to_lowercase();
        if let Some(idx) = lower.find(&needle) {
            base.truncate(idx);
        }
    }
    base.trim().to_string()
}

fn bundle_rank(b: &LyricsBundle) -> u8 {
    if b.synced_lines.iter().any(|l| l.word_synced && l.words.len() >= 2) {
        3
    } else if !b.synced_lines.is_empty() {
        2
    } else if b.instrumental || b.plain_lyrics.is_some() {
        1
    } else {
        0
    }
}

/// Deterministic tie-breaker matching the canonical source priority order across platforms.
fn canonical_source_priority(source: &str) -> u8 {
    match source {
        "Better Lyrics" => 6,
        "LyricsPlus" => 5,
        "SimpMusic" => 4,
        "LRCLIB" => 3,
        "YouTube Captions" => 2,
        "YouTube Music" => 1,
        _ => 0,
    }
}

fn bundle_sort_key(b: &LyricsBundle) -> (u8, u8) {
    (bundle_rank(b), canonical_source_priority(&b.source))
}

/// Identifies the dominant writing script so Hindi (Devanagari), Hinglish (Latin),
/// and other variants remain distinguishable instead of being silently conflated.
pub fn detect_lyrics_script(text: &str) -> &'static str {
    let mut latin = 0usize;
    let mut devanagari = 0usize;
    let mut cjk = 0usize;
    let mut hangul = 0usize;
    let mut arabic = 0usize;
    let mut cyrillic = 0usize;
    let mut other = 0usize;
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        match c as u32 {
            0x0041..=0x024F => latin += 1,
            0x0900..=0x097F => devanagari += 1,
            0x3040..=0x30FF | 0x4E00..=0x9FFF => cjk += 1,
            0xAC00..=0xD7AF | 0x1100..=0x11FF => hangul += 1,
            0x0600..=0x06FF => arabic += 1,
            0x0400..=0x04FF => cyrillic += 1,
            _ => other += 1,
        }
    }
    let total = latin + devanagari + cjk + hangul + arabic + cyrillic + other;
    if total == 0 {
        return "none";
    }
    let buckets = [
        ("latin", latin),
        ("devanagari", devanagari),
        ("cjk", cjk),
        ("hangul", hangul),
        ("arabic", arabic),
        ("cyrillic", cyrillic),
    ];
    let (dom_name, dom_count) = buckets.into_iter().max_by_key(|(_, n)| *n).unwrap_or(("other", 0));
    if dom_count * 10 >= total * 7 {
        dom_name
    } else {
        "mixed"
    }
}

/// Canonical active-line lookup matching playback clock and clearing highlight past final line / EOF.
pub fn active_lyric_index(
    lines: &[LyricLine],
    position_ms: u64,
    offset_ms: i64,
    duration_ms: Option<u64>,
) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let effective = if offset_ms >= 0 {
        position_ms.saturating_add(offset_ms as u64)
    } else {
        position_ms.saturating_sub(offset_ms.unsigned_abs())
    };
    if let Some(dur) = duration_ms.filter(|&d| d > 0) {
        if position_ms >= dur {
            return None;
        }
    }
    let last = lines.last()?;
    let last_end = last.end_ms.max(last.start_ms + 80);
    if effective > last_end.saturating_add(2_000) {
        return None;
    }
    let mut lo = 0usize;
    let mut hi = lines.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if lines[mid].start_ms <= effective {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo.checked_sub(1)
}

fn strip_plain_time_tags(text: &str) -> String {
    let mut out_lines = Vec::new();
    let mut prev_blank = false;
    for raw in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let mut s = raw;
        let mut cleaned = String::with_capacity(s.len());
        while let Some(open) = s.find('[') {
            cleaned.push_str(&s[..open]);
            let after = &s[open + 1..];
            if let Some(close) = after.find(']') {
                let inside = &after[..close];
                if parse_lrc_timestamp(inside).is_some() {
                    s = &after[close + 1..];
                    continue;
                }
            }
            cleaned.push('[');
            s = after;
        }
        cleaned.push_str(s);
        let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            if !prev_blank && !out_lines.is_empty() {
                out_lines.push(String::new());
            }
            prev_blank = true;
        } else {
            out_lines.push(collapsed);
            prev_blank = false;
        }
    }
    while out_lines.last().is_some_and(String::is_empty) {
        out_lines.pop();
    }
    out_lines.join("\n")
}

fn parse_lyrics_plus(root: &Value, duration_s: Option<u64>) -> Option<LyricsBundle> {
    let items = root.get("lyrics").and_then(Value::as_array)?;
    if items.is_empty() {
        return None;
    }
    if let (Some(expected_s), Some(total_ms)) = (
        duration_s.filter(|&d| d > 0),
        root.pointer("/metadata/totalDuration")
            .and_then(Value::as_str)
            .and_then(parse_flex_time),
    ) {
        if total_ms > 0 && (total_ms as i64 - (expected_s as i64) * 1000).abs() > 8000 {
            return None;
        }
    }
    let is_line_only = root
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(|t| t.eq_ignore_ascii_case("Line"));

    let mut lines = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let Some(start) = item.get("time").and_then(Value::as_u64) else {
            continue;
        };
        let next_start = items.get(i + 1).and_then(|n| n.get("time")).and_then(Value::as_u64);
        let dur = item.get("duration").and_then(Value::as_u64);
        let end = dur
            .map(|d| start + d)
            .or(next_start)
            .unwrap_or(start + 4000)
            .max(start + 80);

        let mut words = Vec::new();
        if !is_line_only {
            if let Some(syls) = item.get("syllabus").and_then(Value::as_array) {
                for s in syls {
                    if s.get("isBackground").and_then(Value::as_bool) == Some(true) {
                        continue;
                    }
                    let Some(txt) = s.get("text").and_then(Value::as_str) else {
                        continue;
                    };
                    let ws = s.get("time").and_then(Value::as_u64).unwrap_or(start);
                    let wd = s.get("duration").and_then(Value::as_u64).unwrap_or(160);
                    if !txt.is_empty() {
                        words.push(LyricWord {
                            text: txt.to_string(),
                            start_ms: ws,
                            end_ms: ws + wd.max(40),
                        });
                    }
                }
            }
        }

        let text = if !words.is_empty() {
            words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string()
        } else {
            item.get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        if !text.is_empty() {
            let word_synced = words.len() >= 2;
            lines.push(LyricLine {
                start_ms: start,
                end_ms: end,
                text,
                words,
                word_synced,
            });
        }
    }
    (!lines.is_empty()).then_some(LyricsBundle {
        synced_lines: lines,
        plain_lyrics: None,
        source: "LyricsPlus".to_string(),
        instrumental: false,
    })
}

fn parse_simpmusic(
    root: &Value,
    want_title: &str,
    want_artist: &str,
    video_id: &str,
    duration_s: Option<u64>,
) -> Option<LyricsBundle> {
    let items = root.get("data").and_then(Value::as_array)?;
    let mut best: Option<LyricsBundle> = None;
    for entry in items {
        if entry
            .get("videoId")
            .and_then(Value::as_str)
            .is_some_and(|id| id != video_id)
        {
            continue;
        }
        let cand_title = entry.get("songTitle").and_then(Value::as_str);
        let cand_artist = entry.get("artistName").and_then(Value::as_str);
        if !metadata_acceptable(want_title, want_artist, cand_title, cand_artist) {
            continue;
        }
        if let (Some(expected_s), Some(secs)) = (
            duration_s.filter(|&d| d > 0),
            entry
                .get("durationSeconds")
                .or_else(|| entry.get("duration"))
                .and_then(Value::as_f64)
                .filter(|&s| s > 0.0),
        ) {
            if ((secs - expected_s as f64).abs()) > 8.0 {
                continue;
            }
        }
        if let Some(rich) = entry.get("richSyncLyrics").and_then(Value::as_str) {
            if let Ok(arr) = serde_json::from_str::<Vec<Value>>(rich) {
                let mut lines = Vec::new();
                for item in arr {
                    let Some(ts) = item.get("ts").and_then(Value::as_f64) else {
                        continue;
                    };
                    let start_ms = (ts * 1000.0).round() as u64;
                    let end_ms = item
                        .get("te")
                        .and_then(Value::as_f64)
                        .map(|te| (te * 1000.0).round() as u64)
                        .unwrap_or(start_ms + 3500);
                    let mut words = Vec::new();
                    if let Some(l) = item.get("l").and_then(Value::as_array) {
                        for w in l {
                            let wt = w.get("c").and_then(Value::as_str).unwrap_or("");
                            let off = w.get("o").and_then(Value::as_f64).unwrap_or(0.0);
                            if !wt.is_empty() {
                                words.push(LyricWord {
                                    text: wt.to_string(),
                                    start_ms: start_ms + (off * 1000.0).round() as u64,
                                    end_ms: end_ms,
                                });
                            }
                        }
                        for wi in 0..words.len() {
                            if wi + 1 < words.len() {
                                let nxt = words[wi + 1].start_ms;
                                words[wi].end_ms = nxt.max(words[wi].start_ms + 40);
                            }
                        }
                    }
                    let txt = item
                        .get("x")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string();
                    if !txt.is_empty() {
                        lines.push(LyricLine {
                            start_ms,
                            end_ms,
                            text: txt,
                            word_synced: words.len() >= 2,
                            words,
                        });
                    }
                }
                if !lines.is_empty() {
                    let b = LyricsBundle {
                        synced_lines: lines,
                        plain_lyrics: None,
                        source: "SimpMusic".to_string(),
                        instrumental: false,
                    };
                    if best.as_ref().is_none_or(|cur| bundle_rank(&b) > bundle_rank(cur)) {
                        best = Some(b);
                    }
                }
            } else {
                let lines = parse_lrc(rich);
                if !lines.is_empty() {
                    let b = LyricsBundle {
                        synced_lines: lines,
                        plain_lyrics: None,
                        source: "SimpMusic".to_string(),
                        instrumental: false,
                    };
                    if best.as_ref().is_none_or(|cur| bundle_rank(&b) > bundle_rank(cur)) {
                        best = Some(b);
                    }
                }
            }
        }
        if let Some(synced) = entry.get("syncedLyrics").and_then(Value::as_str) {
            let lines = parse_lrc(synced);
            if !lines.is_empty() {
                let b = LyricsBundle {
                    synced_lines: lines,
                    plain_lyrics: None,
                    source: "SimpMusic".to_string(),
                    instrumental: false,
                };
                if best.as_ref().is_none_or(|cur| bundle_rank(&b) > bundle_rank(cur)) {
                    best = Some(b);
                }
            }
        }
    }
    best
}

/// Parses TTML `<p begin="..." end="..."><span begin="..." end="...">word</span></p>` into word-synced lines.
pub fn parse_ttml_lyrics(ttml: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    let mut pos = 0usize;
    while let Some(p_open) = ttml[pos..].find("<p ") {
        let start_tag = pos + p_open;
        let Some(tag_end_rel) = ttml[start_tag..].find('>') else { break };
        let tag_end = start_tag + tag_end_rel;
        let p_attrs = &ttml[start_tag..tag_end];
        let Some(p_close_rel) = ttml[tag_end + 1..].find("</p>") else { break };
        let p_close = tag_end + 1 + p_close_rel;
        let inner = &ttml[tag_end + 1..p_close];
        pos = p_close + 4;

        let line_start = extract_xml_attr(p_attrs, "begin").and_then(parse_flex_time).unwrap_or(0);
        let line_end = extract_xml_attr(p_attrs, "end").and_then(parse_flex_time).unwrap_or(line_start + 3500);

        let mut words = Vec::new();
        let mut s_pos = 0usize;
        while let Some(sp_rel) = inner[s_pos..].find("<span") {
            let sp_open = s_pos + sp_rel;
            let Some(sp_gt_rel) = inner[sp_open..].find('>') else { break };
            let sp_gt = sp_open + sp_gt_rel;
            let sp_attrs = &inner[sp_open..sp_gt];
            let Some(sp_close_rel) = inner[sp_gt + 1..].find("</span>") else { break };
            let sp_close = sp_gt + 1 + sp_close_rel;
            let word_raw = decode_xml_entities(&inner[sp_gt + 1..sp_close]);
            s_pos = sp_close + 7;

            if let (Some(wb), Some(we)) = (
                extract_xml_attr(sp_attrs, "begin").and_then(parse_flex_time),
                extract_xml_attr(sp_attrs, "end").and_then(parse_flex_time),
            ) {
                let trailing_space = inner[s_pos..].starts_with(' ');
                let text = if trailing_space && !word_raw.ends_with(' ') {
                    format!("{word_raw} ")
                } else {
                    word_raw
                };
                if !text.is_empty() {
                    words.push(LyricWord {
                        text,
                        start_ms: wb,
                        end_ms: we.max(wb + 40),
                    });
                }
            }
        }

        let plain = if !words.is_empty() {
            words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string()
        } else {
            decode_xml_entities(&strip_xml(inner)).trim().to_string()
        };

        if !plain.is_empty() {
            let word_synced = !words.is_empty();
            lines.push(LyricLine {
                start_ms: line_start,
                end_ms: line_end.max(line_start + 100),
                text: plain,
                words,
                word_synced,
            });
        }
    }
    lines
}

/// Parses QQ Music QRC `[lineStart,lineDur]word(start,dur)word(start,dur)...` into word-synced lines.
pub fn parse_qrc_lyrics(raw: &str) -> Vec<LyricLine> {
    let body = if let Some(idx) = raw.find("LyricContent=\"") {
        let rest = &raw[idx + 14..];
        let end = rest.rfind('"').unwrap_or(rest.len());
        &rest[..end]
    } else {
        raw
    };

    let mut lines = Vec::new();
    for row in body.lines() {
        let trimmed = row.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close) = trimmed.find(']') else { continue };
        let header = &trimmed[1..close];
        let Some((ls_s, ld_s)) = header.split_once(',') else { continue };
        let (Ok(line_start), Ok(line_dur)) = (ls_s.parse::<u64>(), ld_s.parse::<u64>()) else {
            continue;
        };
        let content = &trimmed[close + 1..];
        let mut words = Vec::new();
        let mut cur = content;
        while let Some(open_p) = cur.find('(') {
            let word_txt = &cur[..open_p];
            let after_open = &cur[open_p + 1..];
            let Some(close_p) = after_open.find(')') else { break };
            let nums = &after_open[..close_p];
            let mut parts = nums.split(',');
            if let (Some(ws), Some(wd)) = (
                parts.next().and_then(|x| x.parse::<u64>().ok()),
                parts.next().and_then(|x| x.parse::<u64>().ok()),
            ) {
                if !word_txt.is_empty() {
                    words.push(LyricWord {
                        text: word_txt.to_string(),
                        start_ms: ws,
                        end_ms: ws + wd.max(30),
                    });
                }
            }
            cur = &after_open[close_p + 1..];
        }
        let text = words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string();
        if !text.is_empty() {
            lines.push(LyricLine {
                start_ms: line_start,
                end_ms: line_start + line_dur.max(200),
                text,
                word_synced: !words.is_empty(),
                words,
            });
        }
    }
    lines
}

fn extract_xml_attr<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
    let needle = format!("{attr}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn strip_xml(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out
}

fn decode_xml_entities(s: &str) -> String {
    let basic = s
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&#X27;", "'")
        .replace("&rsquo;", "'")
        .replace("&lsquo;", "'")
        .replace("&quot;", "\"")
        .replace("&ldquo;", "\"")
        .replace("&rdquo;", "\"")
        .replace("&nbsp;", " ")
        .replace("&ndash;", "-")
        .replace("&mdash;", "\u{2014}")
        .replace("&hellip;", "...")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    if !basic.contains("&#") {
        return basic;
    }
    let mut out = String::with_capacity(basic.len());
    let mut rest = basic.as_str();
    while let Some(idx) = rest.find("&#") {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 2..];
        if let Some(semi) = after.find(';').filter(|&p| p > 0 && p <= 8) {
            let code = &after[..semi];
            let parsed = if let Some(hex) = code.strip_prefix('x').or_else(|| code.strip_prefix('X')) {
                u32::from_str_radix(hex, 16).ok()
            } else {
                code.parse::<u32>().ok()
            };
            if let Some(ch) = parsed.and_then(char::from_u32) {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push_str("&#");
        rest = after;
    }
    out.push_str(rest);
    out
}

fn ttml_duration_matches(ttml: &str, expected_s: Option<u64>) -> bool {
    let Some(exp_s) = expected_s.filter(|&d| d > 0) else {
        return true;
    };
    let Some(body_pos) = ttml.find("<body") else {
        return true;
    };
    let tail = &ttml[body_pos..];
    let Some(tag_end) = tail.find('>') else {
        return true;
    };
    let tag = &tail[..tag_end];
    let Some(dur_ms) = extract_xml_attr(tag, "dur").and_then(parse_flex_time) else {
        return true;
    };
    if dur_ms == 0 {
        return true;
    }
    (dur_ms as i64 - (exp_s as i64) * 1000).abs() <= 8000
}

fn is_cue_or_placeholder(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_lowercase();
    if matches!(
        lower.as_str(),
        "♪" | "♫" | "..." | "instrumental" | "(instrumental)" | "[instrumental]" | "music" | "end"
    ) {
        return true;
    }
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .or_else(|| trimmed.strip_prefix('(').and_then(|s| s.strip_suffix(')')))
        .map(str::trim);
    if let Some(tag) = inner {
        if tag.split_whitespace().count() <= 4 {
            let tag_l = tag.to_lowercase();
            for kw in [
                "verse",
                "chorus",
                "pre-chorus",
                "post-chorus",
                "bridge",
                "intro",
                "outro",
                "hook",
                "refrain",
                "interlude",
                "instrumental",
                "guitar solo",
                "solo",
                "break",
                "spoken",
                "ad-lib",
                "adlib",
            ] {
                if tag_l == kw || tag_l.starts_with(kw) {
                    return true;
                }
            }
        }
    }
    false
}

/// Cleans HTML entities, strips cue labels/duplicates, demotes untimed all-zero synced blocks,
/// and validates synced timings against track duration.
fn clean_bundle(mut bundle: LyricsBundle, expected_s: Option<u64>) -> Option<LyricsBundle> {
    bundle.plain_lyrics = bundle
        .plain_lyrics
        .take()
        .map(|p| strip_plain_time_tags(&decode_xml_entities(p.trim())))
        .filter(|p| !p.is_empty());

    let mut cleaned_lines: Vec<LyricLine> = Vec::with_capacity(bundle.synced_lines.len());
    for mut line in bundle.synced_lines {
        line.text = decode_xml_entities(&line.text)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if is_cue_or_placeholder(&line.text) {
            continue;
        }
        for w in &mut line.words {
            w.text = decode_xml_entities(&w.text);
            w.end_ms = w.end_ms.max(w.start_ms + 40);
        }
        line.words.retain(|w| !w.text.is_empty());
        line.word_synced = line.words.len() >= 2;
        line.end_ms = line.end_ms.max(line.start_ms + 80);

        if let Some(prev) = cleaned_lines.last() {
            if line.start_ms.abs_diff(prev.start_ms) <= 30
                && line.text.eq_ignore_ascii_case(&prev.text)
            {
                continue;
            }
        }
        cleaned_lines.push(line);
    }

    // Demote fake-synced lyrics where every line carries timestamp 0 to plain lyrics.
    if cleaned_lines.len() >= 2 && cleaned_lines.iter().all(|l| l.start_ms == 0) {
        if bundle.plain_lyrics.is_none() {
            let joined = cleaned_lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            bundle.plain_lyrics = Some(joined).filter(|s| !s.is_empty());
        }
        cleaned_lines.clear();
    }

    if let Some(dur_s) = expected_s.filter(|&d| d > 20) {
        let dur_ms = dur_s * 1000;
        let last_start_too_late = cleaned_lines
            .last()
            .is_some_and(|l| l.start_ms > dur_ms.saturating_add(1_500));
        if last_start_too_late {
            cleaned_lines.clear();
        } else if cleaned_lines.len() >= 4 {
            let first_ms = cleaned_lines[0].start_ms;
            let late_count = cleaned_lines
                .iter()
                .filter(|l| l.start_ms > dur_ms + 4000)
                .count();
            // Reject clearly wrong tracks where lyrics exceed the song length or start way too late
            if late_count * 2 >= cleaned_lines.len() || first_ms > (dur_ms * 3) / 5 {
                cleaned_lines.clear();
            }
        }
    }

    bundle.synced_lines = cleaned_lines;
    if !bundle.instrumental && bundle.synced_lines.is_empty() && bundle.plain_lyrics.is_none() {
        return None;
    }
    Some(bundle)
}

fn significant_tokens(s: &str) -> Vec<String> {
    const STOP: &[&str] = &["the", "and", "feat", "ft", "with", "official", "audio", "video"];
    normalize_lyric_key(s)
        .split_whitespace()
        .filter(|w| w.len() >= 2 && !STOP.contains(w))
        .map(ToString::to_string)
        .collect()
}

fn titles_compatible(want: &str, cand: &str) -> bool {
    let wt = normalize_lyric_key(&clean_track_title(want));
    let ct = normalize_lyric_key(&clean_track_title(cand));
    if wt.is_empty() || ct.is_empty() {
        return true;
    }
    if wt == ct || ct.contains(&wt) || wt.contains(&ct) {
        return true;
    }
    let wtoks = significant_tokens(want);
    let ctoks = significant_tokens(cand);
    !wtoks.is_empty()
        && wtoks
            .iter()
            .filter(|t| ctoks.contains(t))
            .count()
            * 2
            >= wtoks.len()
}

fn artists_compatible(want: &str, cand: &str) -> bool {
    let wa = normalize_lyric_key(want);
    let ca = normalize_lyric_key(cand);
    if wa.is_empty() || ca.is_empty() {
        return true;
    }
    if wa == ca || ca.contains(&wa) || wa.contains(&ca) {
        return true;
    }
    let wtoks = significant_tokens(want);
    let ctoks = significant_tokens(cand);
    wtoks.iter().any(|t| t.len() >= 4 && ctoks.contains(t))
}

/// Validates metadata when a provider exposes song title/artist fields, rejecting clearly
/// wrong-track fuzzy matches while allowing providers that omit metadata fields.
fn metadata_acceptable(
    want_title: &str,
    want_artist: &str,
    cand_title: Option<&str>,
    cand_artist: Option<&str>,
) -> bool {
    if let Some(ct) = cand_title.filter(|s| !s.trim().is_empty()) {
        if !titles_compatible(want_title, ct) {
            return false;
        }
    }
    if let Some(ca) = cand_artist.filter(|s| !s.trim().is_empty()) {
        if !artists_compatible(want_artist, ca) {
            return false;
        }
    }
    true
}

fn strict_lrclib_match(
    want_title: &str,
    want_artist: &str,
    cand_title: Option<&str>,
    cand_artist: Option<&str>,
) -> bool {
    let Some(ct) = cand_title.filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let Some(ca) = cand_artist.filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    titles_compatible(want_title, ct) && artists_compatible(want_artist, ca)
}

fn normalize_lyric_key(s: &str) -> String {
    s.chars()
        .filter_map(|c| {
            if c.is_alphanumeric() {
                Some(c.to_ascii_lowercase())
            } else if c.is_whitespace() {
                Some(' ')
            } else {
                None
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Computes a constant offset against a same-recording reference (`delta = ref - target`) and shifts timestamps when consistent.
/// Thresholds match Android `LyricsQuality` (`MIN_SHIFT_MS=700`, `MAX_SHIFT_MS=10_000`, `MAX_SPREAD_MS=350`, `MIN_MATCHED=5`).
fn align_constant_shift(target: &mut LyricsBundle, reference: &LyricsBundle) -> bool {
    if target.synced_lines.len() < 5 || reference.synced_lines.len() < 5 {
        return false;
    }
    let mut ref_by_key = std::collections::HashMap::new();
    for line in &reference.synced_lines {
        let key = normalize_lyric_key(&line.text);
        if key.len() >= 6 {
            ref_by_key.entry(key).or_insert(line.start_ms);
        }
    }
    let mut deltas: Vec<i64> = Vec::new();
    for line in &target.synced_lines {
        let key = normalize_lyric_key(&line.text);
        if let Some(&ref_ms) = ref_by_key.get(&key) {
            deltas.push(ref_ms as i64 - line.start_ms as i64);
        }
    }
    if deltas.len() < 5 {
        return false;
    }
    deltas.sort_unstable();
    let median = deltas[deltas.len() / 2];
    if median.abs() < 700 || median.abs() > 10_000 {
        return false;
    }
    let q1 = deltas[deltas.len() / 4];
    let q3 = deltas[(deltas.len() * 3) / 4];
    if (q3 - q1) > 350 {
        return false;
    }
    let shift_ms = |ms: u64| -> u64 {
        if median >= 0 {
            ms.saturating_add(median as u64)
        } else {
            ms.saturating_sub(median.unsigned_abs())
        }
    };
    for line in &mut target.synced_lines {
        line.start_ms = shift_ms(line.start_ms);
        line.end_ms = shift_ms(line.end_ms).max(line.start_ms + 80);
        for w in &mut line.words {
            w.start_ms = shift_ms(w.start_ms);
            w.end_ms = shift_ms(w.end_ms).max(w.start_ms + 40);
        }
    }
    true
}

fn parse_flex_time(s: &str) -> Option<u64> {
    let clean = s.trim().trim_end_matches('s');
    let parts: Vec<&str> = clean.split(':').collect();
    let secs_f: f64 = match parts.as_slice() {
        [only] => only.parse::<f64>().ok()?,
        [m, sec] => m.parse::<f64>().ok()? * 60.0 + sec.parse::<f64>().ok()?,
        [h, m, sec] => {
            h.parse::<f64>().ok()? * 3600.0 + m.parse::<f64>().ok()? * 60.0 + sec.parse::<f64>().ok()?
        }
        _ => return None,
    };
    Some((secs_f * 1000.0).round() as u64)
}

fn parse_lrclib_entry(v: &Value, expected_s: Option<u64>) -> Option<LyricsBundle> {
    if let (Some(exp_s), Some(dur_f)) = (
        expected_s.filter(|&d| d > 0),
        v.get("duration").and_then(Value::as_f64),
    ) {
        if (dur_f - exp_s as f64).abs() > 8.0 {
            return None;
        }
    }
    let instrumental = v.get("instrumental").and_then(Value::as_bool).unwrap_or(false);
    let synced_raw = v.get("syncedLyrics").and_then(Value::as_str).unwrap_or("");
    let plain_raw = v
        .get("plainLyrics")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let synced_lines = parse_lrc_with_duration(synced_raw, expected_s.map(|s| s * 1000));
    if !instrumental && synced_lines.is_empty() && plain_raw.is_none() {
        return None;
    }
    Some(LyricsBundle {
        synced_lines,
        plain_lyrics: plain_raw,
        source: "LRCLIB".to_string(),
        instrumental,
    })
}

/// Parses standard `[mm:ss.xx]` LRC lines (plus `[offset:±ms]` and optional inline `<mm:ss.xx>` Enhanced LRC words).
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    parse_lrc_with_duration(lrc, None)
}

/// Parses LRC with optional track duration clamping on the final line, matching Android `LrcParser.parse`.
pub fn parse_lrc_with_duration(lrc: &str, duration_ms: Option<u64>) -> Vec<LyricLine> {
    let mut offset_ms: i64 = 0;
    let mut rows: Vec<(u64, String)> = Vec::new();
    for raw_line in lrc.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let line = raw_line.trim();
        if let Some(off) = parse_lrc_offset(line) {
            offset_ms = off;
            continue;
        }
        let mut cursor = line;
        let mut stamps = Vec::new();
        while cursor.starts_with('[') {
            if let Some(close) = cursor.find(']') {
                let inside = &cursor[1..close];
                if let Some(ms) = parse_lrc_timestamp(inside) {
                    stamps.push(ms);
                    cursor = cursor[close + 1..].trim_start();
                    continue;
                }
            }
            break;
        }
        if !stamps.is_empty() {
            let text = cursor.trim().to_string();
            for ms in stamps {
                rows.push((ms, text.clone()));
            }
        }
    }
    let apply_offset = |ms: u64| -> u64 {
        if offset_ms >= 0 {
            ms.saturating_sub(offset_ms as u64)
        } else {
            ms.saturating_add(offset_ms.unsigned_abs())
        }
    };
    let mut shifted: Vec<(u64, String)> = rows
        .into_iter()
        .map(|(ms, text)| (apply_offset(ms), text))
        .collect();
    shifted.sort_by_key(|(ms, _)| *ms);

    let mut out = Vec::with_capacity(shifted.len());
    for i in 0..shifted.len() {
        let (start_ms, raw_text) = &shifted[i];
        if raw_text.trim().is_empty() {
            continue;
        }
        let next_start = shifted.get(i + 1).map(|(next, _)| *next);
        let end_ms = match (next_start, duration_ms.filter(|&d| d > *start_ms)) {
            (Some(next), _) => next,
            (None, Some(dur)) => dur.min(start_ms.saturating_add(10_000)),
            (None, None) => start_ms.saturating_add(5_000),
        };
        let words = parse_enhanced_lrc_words(raw_text, end_ms, offset_ms);
        let clean_text = if !words.is_empty() {
            words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string()
        } else {
            raw_text.clone()
        };
        if !clean_text.is_empty() {
            out.push(LyricLine {
                start_ms: *start_ms,
                end_ms: end_ms.max(*start_ms),
                text: clean_text,
                word_synced: !words.is_empty(),
                words,
            });
        }
    }
    out
}

fn parse_lrc_offset(line: &str) -> Option<i64> {
    let trimmed = line.trim();
    let rest = trimmed
        .strip_prefix('[')?
        .strip_suffix(']')?
        .trim();
    let (key, val) = rest.split_once(':')?;
    if !key.trim().eq_ignore_ascii_case("offset") {
        return None;
    }
    val.trim().parse::<i64>().ok()
}

fn parse_enhanced_lrc_words(line: &str, line_end_ms: u64, offset_ms: i64) -> Vec<LyricWord> {
    if !line.contains('<') || !line.contains('>') {
        return Vec::new();
    }
    let apply_offset = |ms: u64| -> u64 {
        if offset_ms >= 0 {
            ms.saturating_sub(offset_ms as u64)
        } else {
            ms.saturating_add(offset_ms.unsigned_abs())
        }
    };
    let mut staged: Vec<(u64, String)> = Vec::new();
    let mut rest = line;
    while let Some(lt) = rest.find('<') {
        let after = &rest[lt + 1..];
        let Some(gt) = after.find('>') else { break };
        let stamp_str = &after[..gt];
        let tail = &after[gt + 1..];
        let next_lt = tail.find('<').unwrap_or(tail.len());
        let word = &tail[..next_lt];
        if let Some(ms) = parse_lrc_timestamp(stamp_str) {
            if !word.is_empty() {
                staged.push((apply_offset(ms), word.to_string()));
            }
        }
        rest = &tail[next_lt..];
    }
    let mut words = Vec::with_capacity(staged.len());
    for i in 0..staged.len() {
        let (ws, ref wt) = staged[i];
        let we = staged.get(i + 1).map(|(n, _)| *n).unwrap_or(line_end_ms);
        words.push(LyricWord {
            text: wt.clone(),
            start_ms: ws,
            end_ms: we.max(ws + 40),
        });
    }
    words
}

fn parse_lrc_timestamp(s: &str) -> Option<u64> {
    let (min_s, sec_part) = s.split_once(':')?;
    let min_trim = min_s.trim();
    if min_trim.is_empty() || !min_trim.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mins: u64 = min_trim.parse().ok()?;
    let (sec_s, frac_s) = match sec_part.split_once('.').or_else(|| sec_part.split_once(':')) {
        Some((a, b)) => (a, b),
        None => (sec_part, "0"),
    };
    let sec_trim = sec_s.trim();
    if sec_trim.is_empty() || !sec_trim.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let secs: u64 = sec_trim.parse().ok()?;
    if secs >= 60 {
        return None;
    }
    let frac_trim = frac_s.trim();
    if !frac_trim.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let ms = match frac_trim.len() {
        0 => 0,
        1 => frac_trim.parse::<u64>().ok()? * 100,
        2 => frac_trim.parse::<u64>().ok()? * 10,
        _ => frac_trim[..3].parse::<u64>().ok()?,
    };
    Some(mins.saturating_mul(60_000).saturating_add(secs * 1_000 + ms))
}

fn parse_google_romanize_json(json: &Value) -> Option<String> {
    let entries = json.get(0).and_then(Value::as_array)?;
    let mut out = String::new();
    for entry in entries {
        // dt=rm returns rows like [null, null, null, "Sada bapu jimidaar..."]
        let candidate = entry.get(3).and_then(Value::as_str)
            .or_else(|| entry.get(2).and_then(Value::as_str));
        if let Some(part) = candidate {
            out.push_str(part);
        }
    }
    (!out.trim().is_empty()).then_some(out)
}

fn parse_google_translate_json(json: &Value, spaced: bool) -> Option<String> {
    let append = |out: &mut String, part: &str| {
        if spaced
            && out.chars().last().is_some_and(|c| !c.is_whitespace())
            && part.chars().next().is_some_and(char::is_alphanumeric)
        {
            out.push(' ');
        }
        out.push_str(part);
    };
    let mut translated = String::new();
    if let Some(sentences) = json.get("sentences").and_then(Value::as_array) {
        for s in sentences {
            if let Some(part) = s.get("trans").and_then(Value::as_str) {
                append(&mut translated, part);
            }
        }
    } else if let Some(parts) = json.as_array() {
        // clients5 dict-chrome-ex returns [["translated", "src_lang"]] or ["translated", ...]
        if let Some(first_arr) = parts.first().and_then(Value::as_array) {
            if first_arr.first().is_some_and(Value::is_string) {
                for entry in parts {
                    if let Some(s) = entry.get(0).and_then(Value::as_str) {
                        append(&mut translated, s);
                    }
                }
            } else {
                // Classic /translate_a/single nested tuple array
                for part in first_arr.iter().filter_map(|p| p.get(0).and_then(Value::as_str)) {
                    append(&mut translated, part);
                }
            }
        } else {
            for s in parts.iter().filter_map(Value::as_str) {
                append(&mut translated, s);
            }
        }
    }
    (!translated.trim().is_empty()).then_some(translated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clients5_and_classic_google_translate_json() {
        let rm = serde_json::json!([[[null, null, null, "Sada bapu jimidaar, kithon laike deve car?"]]]);
        assert_eq!(
            parse_google_romanize_json(&rm).as_deref(),
            Some("Sada bapu jimidaar, kithon laike deve car?")
        );

        let clients5 = serde_json::json!([["hello world", "es"]]);
        assert_eq!(parse_google_translate_json(&clients5, true).as_deref(), Some("hello world"));

        let multi = serde_json::json!([["line one\n", "es"], ["line two", "es"]]);
        assert_eq!(parse_google_translate_json(&multi, true).as_deref(), Some("line one\nline two"));

        let dj = serde_json::json!({"sentences": [{"trans": "Hola "}, {"trans": "mundo"}]});
        assert_eq!(parse_google_translate_json(&dj, true).as_deref(), Some("Hola mundo"));

        let classic = serde_json::json!([[["Bonjour", "Hello", null, null, 1]]]);
        assert_eq!(parse_google_translate_json(&classic, true).as_deref(), Some("Bonjour"));
    }

    #[test]
    fn parses_lrc_ttml_and_qrc_karaoke_timings() {
        let sample = "[00:12.34] First line\n[00:15.500] Second line\n[01:02.0] Third";
        let lines = parse_lrc(sample);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].start_ms, 12_340);

        let ttml = r#"<tt><body><div><p begin="00:01.000" end="00:03.000"><span begin="00:01.000" end="00:01.800">Hello</span> <span begin="00:01.800" end="00:03.000">world</span></p></div></body></tt>"#;
        let t_lines = parse_ttml_lyrics(ttml);
        assert_eq!(t_lines.len(), 1);
        assert!(t_lines[0].word_synced);
        assert_eq!(t_lines[0].words.len(), 2);
        assert_eq!(t_lines[0].text, "Hello world");

        let qrc = "[1000,2000]Night(1000,800) sky(1800,1200)";
        let q_lines = parse_qrc_lyrics(qrc);
        assert_eq!(q_lines.len(), 1);
        assert!(q_lines[0].word_synced);
        assert_eq!(q_lines[0].words.len(), 2);
    }

    #[test]
    fn cleans_entities_cues_and_aligns_constant_offset() {
        assert_eq!(decode_xml_entities("I&#x27;m &rsquo;here&#33;"), "I'm 'here!");
        assert!(is_cue_or_placeholder("[Chorus]"));
        assert!(is_cue_or_placeholder("(Instrumental)"));
        assert!(!is_cue_or_placeholder("Take me home tonight"));

        let mut target = LyricsBundle {
            synced_lines: parse_lrc(
                "[00:10.00] First line here\n[00:14.00] Second line here\n[00:18.00] Third line here\n[00:22.00] Fourth line here\n[00:26.00] Fifth line here",
            ),
            plain_lyrics: None,
            source: "Better Lyrics".to_string(),
            instrumental: false,
        };
        let reference = LyricsBundle {
            synced_lines: parse_lrc(
                "[00:12.50] First line here\n[00:16.50] Second line here\n[00:20.50] Third line here\n[00:24.50] Fourth line here\n[00:28.50] Fifth line here",
            ),
            plain_lyrics: None,
            source: "SimpMusic".to_string(),
            instrumental: false,
        };
        assert!(align_constant_shift(&mut target, &reference));
        assert_eq!(target.synced_lines[0].start_ms, 12_500);
        assert_eq!(target.synced_lines[4].start_ms, 28_500);
    }

    #[test]
    fn canonical_lyrics_fixtures_cover_scripts_offsets_invalid_and_eof() {
        // 1-3. Hindi, Hinglish, and English script differentiation
        assert_eq!(detect_lyrics_script("आजा पिया तोहे प्यार दूँ"), "devanagari");
        assert_eq!(detect_lyrics_script("Aaja piya tohe pyaar doon"), "latin");
        assert_eq!(detect_lyrics_script("Blinding lights in the city"), "latin");
        assert_eq!(detect_lyrics_script("Hello दुनिया नमस्ते"), "mixed");

        // 4. Multi-line paragraphs / plain lyrics with stray timestamps & CRLF
        let plain = LyricsBundle {
            synced_lines: Vec::new(),
            plain_lyrics: Some("[00:10.00] Line one\r\n\r\n\r\nLine two   here\n[00:20.50]Line three".to_string()),
            source: "LRCLIB".to_string(),
            instrumental: false,
        };
        let cleaned_plain = clean_bundle(plain, Some(180)).unwrap();
        assert!(cleaned_plain.synced_lines.is_empty());
        assert_eq!(
            cleaned_plain.plain_lyrics.as_deref(),
            Some("Line one\n\nLine two here\nLine three")
        );

        // 5-6. Valid synced LRC with gap marker capping previous line; missing timestamps stay empty
        let synced = parse_lrc_with_duration("[00:05.00] First\n[00:08.00]\n[00:15.00] Last", Some(20_000));
        assert_eq!(synced.len(), 2);
        assert_eq!(synced[0].end_ms, 8_000);
        assert_eq!(synced[1].end_ms, 20_000);
        assert!(parse_lrc("Just plain words\nNo timestamps here").is_empty());

        // 7. Invalid timestamps (seconds >= 60, non-numeric, non-ASCII fraction) never panic or parse
        assert!(parse_lrc_timestamp("01:75.00").is_none());
        assert!(parse_lrc_timestamp("xx:12.00").is_none());
        assert!(parse_lrc_timestamp("00:10.२३").is_none());

        // 8. Multiple timestamps per line and duplicate collapse
        let multi = parse_lrc("[00:10.00][00:40.00] Chorus line\n[00:10.01] Chorus line");
        assert_eq!(multi.len(), 3);
        let dedup = clean_bundle(
            LyricsBundle {
                synced_lines: multi,
                plain_lyrics: None,
                source: "LRCLIB".to_string(),
                instrumental: false,
            },
            Some(90),
        )
        .unwrap();
        assert_eq!(dedup.synced_lines.len(), 2);
        assert_eq!(dedup.synced_lines[0].start_ms, 10_000);
        assert_eq!(dedup.synced_lines[1].start_ms, 40_000);

        // 9. [offset:+1500] and [offset:-1000]
        let pos_off = parse_lrc("[offset:+1500]\n[00:10.00] Later line");
        assert_eq!(pos_off[0].start_ms, 8_500);
        let neg_off = parse_lrc("[offset:-1000]\n[00:10.00] Earlier line");
        assert_eq!(neg_off[0].start_ms, 11_000);

        // 10. Empty / unavailable & fake all-zero synced demotion to plain
        assert!(clean_bundle(
            LyricsBundle {
                synced_lines: Vec::new(),
                plain_lyrics: Some("   \n  ".to_string()),
                source: "LRCLIB".to_string(),
                instrumental: false,
            },
            Some(120)
        )
        .is_none());
        let untimed = clean_bundle(
            LyricsBundle {
                synced_lines: parse_lrc("[00:00.00] Line A\n[00:00.00] Line B"),
                plain_lyrics: None,
                source: "LRCLIB".to_string(),
                instrumental: false,
            },
            Some(120),
        )
        .unwrap();
        assert!(untimed.synced_lines.is_empty());
        assert_eq!(untimed.plain_lyrics.as_deref(), Some("Line A\nLine B"));

        // Active line progression, seek, final line, and EOF clearing
        assert_eq!(active_lyric_index(&synced, 2_000, 0, Some(20_000)), None);
        assert_eq!(active_lyric_index(&synced, 5_000, 0, Some(20_000)), Some(0));
        assert_eq!(active_lyric_index(&synced, 16_000, 0, Some(20_000)), Some(1));
        assert_eq!(active_lyric_index(&synced, 20_000, 0, Some(20_000)), None);
        assert_eq!(active_lyric_index(&synced, 22_500, 0, None), None);
        // Deterministic source tie-breaking favors Better Lyrics over LyricsPlus on equal rank
        let bl = LyricsBundle {
            synced_lines: synced.clone(),
            plain_lyrics: None,
            source: "Better Lyrics".to_string(),
            instrumental: false,
        };
        let lp = LyricsBundle {
            synced_lines: synced,
            plain_lyrics: None,
            source: "LyricsPlus".to_string(),
            instrumental: false,
        };
        assert!(bundle_sort_key(&bl) > bundle_sort_key(&lp));
    }
}
