use crate::{YtmClient, YtmError, YtmResult};
use serde_json::Value;
use sonora_model::{LyricLine, LyricsBundle, SkipSegment, SongBio};

impl YtmClient {
    /// Fetches synced LRC or plain lyrics from LrcLib (exact match first, fuzzy search fallback).
    pub async fn fetch_lyrics(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_s: Option<u64>,
    ) -> YtmResult<Option<LyricsBundle>> {
        let mut params = vec![("track_name", title.to_string()), ("artist_name", artist.to_string())];
        if let Some(al) = album.filter(|s| !s.trim().is_empty()) {
            params.push(("album_name", al.to_string()));
        }
        if let Some(d) = duration_s.filter(|&d| d > 0) {
            params.push(("duration", d.to_string()));
        }

        if let Ok(url) = url::Url::parse_with_params("https://lrclib.net/api/get", &params) {
            if let Ok(resp) = self.http.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(v) = resp.json::<Value>().await {
                        if let Some(bundle) = parse_lrclib_entry(&v) {
                            return Ok(Some(bundle));
                        }
                    }
                }
            }
        }

        let q = format!("{title} {artist}");
        let search_url = url::Url::parse_with_params("https://lrclib.net/api/search", &[("q", q)])
            .map_err(|e| YtmError::Parse(e.to_string()))?;
        let resp = self.http.get(search_url).send().await?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let arr: Value = resp.json().await?;
        if let Some(first) = arr.as_array().and_then(|a| a.iter().find_map(parse_lrclib_entry)) {
            return Ok(Some(first));
        }
        Ok(None)
    }

    /// Fetches SponsorBlock skip segments (`music_offtopic`, `intro`, `outro`) for music playback.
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
                            out.push(SkipSegment { start_ms, end_ms, category });
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// Fetches a song or artist summary from Wikipedia REST API (key-free).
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

fn parse_lrclib_entry(v: &Value) -> Option<LyricsBundle> {
    let instrumental = v.get("instrumental").and_then(Value::as_bool).unwrap_or(false);
    let synced_raw = v.get("syncedLyrics").and_then(Value::as_str).unwrap_or("");
    let plain_raw = v
        .get("plainLyrics")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let synced_lines = parse_lrc(synced_raw);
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

/// Parses standard `[mm:ss.xx]` or `[mm:ss.xxx]` synced LRC lines into sorted `LyricLine` entries.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut rows: Vec<(u64, String)> = Vec::new();
    for raw_line in lrc.lines() {
        let line = raw_line.trim();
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
    rows.sort_by_key(|(ms, _)| *ms);

    let mut out = Vec::with_capacity(rows.len());
    for i in 0..rows.len() {
        let (start_ms, text) = &rows[i];
        let end_ms = rows.get(i + 1).map(|(next, _)| *next).unwrap_or(start_ms + 5000);
        out.push(LyricLine {
            start_ms: *start_ms,
            end_ms: end_ms.max(*start_ms),
            text: text.clone(),
            words: Vec::new(),
            word_synced: false,
        });
    }
    out
}

fn parse_lrc_timestamp(s: &str) -> Option<u64> {
    let (min_s, sec_part) = s.split_once(':')?;
    let mins: u64 = min_s.trim().parse().ok()?;
    let (sec_s, frac_s) = match sec_part.split_once('.').or_else(|| sec_part.split_once(':')) {
        Some((a, b)) => (a, b),
        None => (sec_part, "0"),
    };
    let secs: u64 = sec_s.trim().parse().ok()?;
    let frac_trim = frac_s.trim();
    let ms = match frac_trim.len() {
        0 => 0,
        1 => frac_trim.parse::<u64>().ok()? * 100,
        2 => frac_trim.parse::<u64>().ok()? * 10,
        _ => frac_trim[..3].parse::<u64>().ok()?,
    };
    Some(mins * 60_000 + secs * 1_000 + ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_timestamps_and_durations() {
        let sample = "[00:12.34] First line\n[00:15.500] Second line\n[01:02.0] Third";
        let lines = parse_lrc(sample);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].start_ms, 12_340);
        assert_eq!(lines[0].end_ms, 15_500);
        assert_eq!(lines[0].text, "First line");
        assert_eq!(lines[2].start_ms, 62_000);
    }
}
