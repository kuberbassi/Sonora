//! Public-domain LibriVox audiobooks client backed by the Internet Archive API.

use crate::podcasts::plain_html_text;
use crate::{YtmClient, YtmResult};
use serde_json::Value;
use sonora_model::{AudiobookChapter, AudiobookItem, AudiobookPage};
use std::time::Duration;

pub const BOOK_PREFIX: &str = "book:";
const ARCHIVE_BASE: &str = "https://archive.org";
const LIBRIVOX_COLLECTION: &str = "librivoxaudio";
const PAGE_SIZE: usize = 30;
const MP3_FORMATS: [&str; 3] = ["128Kbps MP3", "VBR MP3", "64Kbps MP3"];

pub fn is_book_chapter_id(id: &str) -> bool {
    id.starts_with(BOOK_PREFIX)
}

pub fn book_id_of_chapter(chapter_id: &str) -> &str {
    let rest = chapter_id.strip_prefix(BOOK_PREFIX).unwrap_or(chapter_id);
    rest.split('/').next().unwrap_or(rest)
}

pub fn chapter_stream_url(chapter_id: &str) -> Option<String> {
    let rest = chapter_id.strip_prefix(BOOK_PREFIX)?;
    let (item, file) = rest.split_once('/')?;
    let mut url = url::Url::parse(ARCHIVE_BASE).ok()?;
    {
        let mut segs = url.path_segments_mut().ok()?;
        segs.push("download");
        segs.push(item);
        for part in file.split('/') {
            if !part.is_empty() {
                segs.push(part);
            }
        }
    }
    Some(url.into())
}

pub fn clean_book_author(raw: &str) -> String {
    let first = raw.split(';').next().unwrap_or("").trim();
    let mut no_parens = String::with_capacity(first.len());
    let mut depth = 0usize;
    for ch in first.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => no_parens.push(ch),
            _ => {}
        }
    }
    let clean = no_parens.trim();
    let parts: Vec<&str> = clean.split(',').map(str::trim).collect();
    if parts.len() == 2 && !parts[1].contains(' ') && !parts[1].is_empty() {
        format!("{} {}", parts[1], parts[0])
    } else if clean.is_empty() {
        "LibriVox".to_string()
    } else {
        clean.to_string()
    }
}

fn clean_book_title(raw: &str) -> String {
    if let Some(idx) = raw.to_ascii_lowercase().rfind(" by ") {
        let head = raw[..idx].trim_end_matches(',').trim();
        if !head.is_empty() {
            return head.to_string();
        }
    }
    raw.trim().to_string()
}

pub fn parse_archive_length_ms(text: &str) -> u64 {
    let trimmed = text.trim();
    if let Ok(sec) = trimmed.parse::<f64>() {
        if sec.is_finite() && sec > 0.0 {
            return (sec * 1000.0) as u64;
        }
    }
    sonora_model::parse_duration_ms(trimmed).unwrap_or(0)
}

pub fn parse_archive_chapters(book_id: &str, files: &[Value]) -> Vec<AudiobookChapter> {
    let Some(format) = MP3_FORMATS
        .iter()
        .copied()
        .find(|f| files.iter().any(|item| item.get("format").and_then(Value::as_str) == Some(f)))
    else {
        return Vec::new();
    };
    let mut chapters: Vec<AudiobookChapter> = files
        .iter()
        .filter(|f| f.get("format").and_then(Value::as_str) == Some(format))
        .enumerate()
        .map(|(i, f)| {
            let track = f
                .get("track")
                .and_then(Value::as_str)
                .and_then(|s| s.split('/').next())
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or((i + 1) as u32);
            let file_name = f.get("name").and_then(Value::as_str).unwrap_or("");
            let title = f
                .get("title")
                .and_then(Value::as_str)
                .filter(|t| !t.trim().is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("Chapter {track}"));
            let dur_str = f
                .get("length")
                .and_then(|v| v.as_str().map(ToString::to_string).or_else(|| v.as_f64().map(|n| n.to_string())))
                .unwrap_or_default();
            AudiobookChapter {
                id: format!("{BOOK_PREFIX}{book_id}/{file_name}"),
                number: track,
                title,
                duration_ms: parse_archive_length_ms(&dur_str),
            }
        })
        .collect();
    chapters.sort_by(|a, b| a.number.cmp(&b.number).then_with(|| a.id.cmp(&b.id)));
    chapters
}

fn meta_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

impl YtmClient {
    pub async fn search_audiobooks(
        &self,
        query: Option<&str>,
        page: usize,
    ) -> YtmResult<Vec<AudiobookItem>> {
        let mut q = format!("collection:{LIBRIVOX_COLLECTION} AND mediatype:audio");
        if let Some(raw) = query.map(str::trim).filter(|s| !s.is_empty()) {
            let clean: String = raw
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c.is_whitespace() || c == '\'' || c == '-' {
                        c
                    } else {
                        ' '
                    }
                })
                .collect();
            let clean = clean.trim();
            if !clean.is_empty() {
                q.push_str(&format!(" AND (title:({clean}) OR creator:({clean}))"));
            }
        }
        let rows_str = PAGE_SIZE.to_string();
        let page_str = page.max(1).to_string();
        let url = url::Url::parse_with_params(
            &format!("{ARCHIVE_BASE}/advancedsearch.php"),
            &[
                ("q", q.as_str()),
                ("fl[]", "identifier"),
                ("fl[]", "title"),
                ("fl[]", "creator"),
                ("fl[]", "runtime"),
                ("sort[]", "downloads desc"),
                ("rows", &rows_str),
                ("page", &page_str),
                ("output", "json"),
            ],
        )
        .map_err(|e| crate::YtmError::Parse(e.to_string()))?;

        let resp = self
            .http
            .get(url)
            .timeout(Duration::from_secs(12))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await?
            .error_for_status()?;
        let body: Value = resp.json().await?;
        let docs = body
            .pointer("/response/docs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(docs
            .iter()
            .filter_map(|doc| {
                let id = doc.get("identifier").and_then(Value::as_str)?.trim();
                if id.is_empty() {
                    return None;
                }
                let raw_title = meta_text(doc.get("title"));
                let title = clean_book_title(&raw_title);
                if title.is_empty() {
                    return None;
                }
                let author = clean_book_author(&meta_text(doc.get("creator")));
                let runtime = {
                    let s = meta_text(doc.get("runtime"));
                    (!s.trim().is_empty()).then_some(s)
                };
                Some(AudiobookItem {
                    id: id.to_string(),
                    title,
                    author,
                    runtime,
                    cover_url: format!("{ARCHIVE_BASE}/services/img/{id}"),
                })
            })
            .collect())
    }

    pub async fn fetch_audiobook(&self, id: &str) -> YtmResult<AudiobookPage> {
        let mut meta_url = url::Url::parse(ARCHIVE_BASE)
            .map_err(|e| crate::YtmError::Parse(e.to_string()))?;
        {
            let mut segs = meta_url
                .path_segments_mut()
                .map_err(|_| crate::YtmError::Parse("invalid base URL".into()))?;
            segs.push("metadata");
            segs.push(id);
        }
        let resp = self
            .http
            .get(meta_url)
            .timeout(Duration::from_secs(12))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await?
            .error_for_status()?;
        let root: Value = resp.json().await?;
        let meta = root.get("metadata").unwrap_or(&Value::Null);
        let raw_title = meta_text(meta.get("title"));
        let title = {
            let t = clean_book_title(&raw_title);
            if t.is_empty() { id.to_string() } else { t }
        };
        let book = AudiobookItem {
            id: id.to_string(),
            title,
            author: clean_book_author(&meta_text(meta.get("creator"))),
            runtime: {
                let s = meta_text(meta.get("runtime"));
                (!s.trim().is_empty()).then_some(s)
            },
            cover_url: format!("{ARCHIVE_BASE}/services/img/{id}"),
        };
        let files = root
            .get("files")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let description = {
            let d = plain_html_text(&meta_text(meta.get("description")));
            (!d.is_empty()).then_some(d)
        };
        Ok(AudiobookPage {
            book,
            description,
            chapters: parse_archive_chapters(id, files),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cleans_librivox_authors_and_orders_mp3_chapters() {
        assert_eq!(clean_book_author("Austen, Jane (1775-1817)"), "Jane Austen");
        assert_eq!(clean_book_author(""), "LibriVox");
        assert_eq!(
            chapter_stream_url("book:pride_prejudice/chap 01.mp3").as_deref(),
            Some("https://archive.org/download/pride_prejudice/chap%2001.mp3")
        );

        let files = vec![
            json!({ "name": "b.mp3", "format": "128Kbps MP3", "track": "2/10", "title": "Ch 2", "length": "125.0" }),
            json!({ "name": "a.mp3", "format": "128Kbps MP3", "track": "1/10", "title": "Ch 1", "length": "90" }),
            json!({ "name": "a.ogg", "format": "Ogg Vorbis", "track": "1/10" }),
        ];
        let ch = parse_archive_chapters("pride", &files);
        assert_eq!(ch.len(), 2);
        assert_eq!(ch[0].number, 1);
        assert_eq!(ch[0].id, "book:pride/a.mp3");
        assert_eq!(ch[1].duration_ms, 125_000);
    }
}
