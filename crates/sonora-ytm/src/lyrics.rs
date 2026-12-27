mod parse;
pub use self::parse::*;
use self::parse::{clean_track_title, bundle_rank, bundle_sort_key, parse_lyrics_plus, parse_simpmusic, ttml_duration_matches, clean_bundle, metadata_acceptable, strict_lrclib_match, align_constant_shift, parse_lrclib_entry, parse_google_romanize_json, parse_google_translate_json};
#[cfg(test)]
use self::parse::{decode_xml_entities, is_cue_or_placeholder, parse_lrc_timestamp};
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

#[cfg(test)]
mod tests;
