//! Podcasts support: YouTube Music (`MPSP*`), Apple directory discovery, and RSS feed parsing.

use crate::{YtmClient, YtmError, YtmResult};
use serde_json::{Value, json};
use sonora_model::{PodcastEpisode, PodcastShow, PodcastShowPage};
use std::collections::HashSet;
use std::time::Duration;

pub const SHOW_PREFIX_YTM: &str = "MPSP";
pub const SHOW_PREFIX_RSS: &str = "rss:";
pub const EPISODE_PREFIX_RSS: &str = "pod:";
const EPISODE_TYPE: &str = "MUSIC_VIDEO_TYPE_PODCAST_EPISODE";
const ITUNES_DIRECTORY: &str = "https://itunes.apple.com/search";
const MAX_FEED_EPISODES: usize = 1_000;
const MAX_DIRECTORY_BYTES: usize = 2 * 1024 * 1024;
const MAX_FEED_BYTES: usize = 20 * 1024 * 1024;

async fn bounded_text(mut response: reqwest::Response, limit: usize) -> YtmResult<String> {
    if response.content_length().is_some_and(|len| len > limit as u64) {
        return Err(YtmError::Parse("Podcast response too large".into()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if chunk.len() > limit.saturating_sub(bytes.len()) {
            return Err(YtmError::Parse("Podcast response too large".into()));
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|e| YtmError::Parse(e.to_string()))
}

pub fn is_rss_show(id: &str) -> bool {
    id.starts_with(SHOW_PREFIX_RSS)
}

pub fn is_rss_episode(id: &str) -> bool {
    id.starts_with(EPISODE_PREFIX_RSS)
}

pub fn rss_show_id(feed_url: &str) -> String {
    format!("{SHOW_PREFIX_RSS}{}", b64url_encode(feed_url.as_bytes()))
}

pub fn rss_feed_url(show_id: &str) -> Option<String> {
    let encoded = show_id.strip_prefix(SHOW_PREFIX_RSS)?;
    let bytes = b64url_decode(encoded)?;
    String::from_utf8(bytes).ok()
}

pub fn rss_episode_id(audio_url: &str) -> String {
    format!("{EPISODE_PREFIX_RSS}{}", b64url_encode(audio_url.as_bytes()))
}

pub fn rss_audio_url(episode_id: &str) -> Option<String> {
    let encoded = episode_id.strip_prefix(EPISODE_PREFIX_RSS)?;
    let bytes = b64url_decode(encoded)?;
    String::from_utf8(bytes).ok()
}

pub fn looks_like_feed_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return false;
    }
    let path = parsed.path().trim_end_matches('/').to_ascii_lowercase();
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    path.ends_with(".rss")
        || path.ends_with(".xml")
        || path.ends_with("/rss")
        || path.ends_with("/feed")
        || path.ends_with("/podcast")
        || host.starts_with("feeds.")
        || host.starts_with("rss.")
}

// ---- YouTube Music Podcast Parsing ---------------------------------------------------------

pub fn parse_ytm_show(browse_id: &str, root: &Value) -> PodcastShowPage {
    let header = find_first_obj(root, "musicResponsiveHeaderRenderer");
    let show = PodcastShow {
        browse_id: browse_id.to_string(),
        title: header
            .and_then(|h| h.get("title"))
            .map(runs_text)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Podcast".to_string()),
        author: header
            .and_then(|h| h.get("straplineTextOne"))
            .map(runs_text)
            .unwrap_or_default(),
        thumbnail_url: header
            .and_then(|h| h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"))
            .and_then(best_thumb),
        description: header
            .and_then(|h| h.pointer("/description/musicDescriptionShelfRenderer/description"))
            .map(runs_text)
            .filter(|s| !s.trim().is_empty()),
    };
    let episodes = parse_ytm_episodes_in(root, Some(&show));
    let continuation = find_continuation(root);
    PodcastShowPage {
        show,
        episodes,
        continuation,
    }
}

pub fn parse_ytm_episodes_in(root: &Value, show: Option<&PodcastShow>) -> Vec<PodcastEpisode> {
    let mut rows = Vec::new();
    collect_named(root, "musicMultiRowListItemRenderer", &mut rows);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for r in rows {
        let watch = r.pointer("/onTap/watchEndpoint").or_else(|| {
            r.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint")
        });
        let Some(video_id) = watch
            .and_then(|w| w.get("videoId"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !seen.insert(video_id.to_string()) {
            continue;
        }
        let title = r.get("title").map(runs_text).unwrap_or_default();
        if title.trim().is_empty() {
            continue;
        }
        let show_run = r.pointer("/secondTitle/runs/0");
        let show_title = show_run
            .and_then(|sr| sr.get("text"))
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .unwrap_or_else(|| show.map(|s| s.title.clone()).unwrap_or_default());
        let show_browse_id = show_run
            .and_then(|sr| sr.pointer("/navigationEndpoint/browseEndpoint/browseId"))
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .or_else(|| show.map(|s| s.browse_id.clone()));
        let progress = r.pointer("/playbackProgress/musicPlaybackProgressRenderer");
        let subtitle_parts: Vec<&str> = r
            .pointer("/subtitle/runs")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.get("text").and_then(Value::as_str))
                    .filter(|t| t.trim() != "\u{2022}")
                    .collect()
            })
            .unwrap_or_default();
        let published = subtitle_parts
            .iter()
            .rev()
            .find(|t| !t.trim_end().ends_with("views"))
            .map(|t| t.trim().to_string());
        let duration_text = progress
            .and_then(|p| p.get("durationText"))
            .map(runs_text)
            .map(|s| s.trim_start_matches("\u{2022}").trim().to_string())
            .filter(|s| !s.is_empty());
        let played_percent = progress
            .and_then(|p| p.get("playbackProgressPercentage"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(100) as u8;

        out.push(PodcastEpisode {
            video_id: video_id.to_string(),
            title,
            show_title,
            show_browse_id,
            thumbnail_url: r
                .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                .and_then(best_thumb)
                .or_else(|| show.and_then(|s| s.thumbnail_url.clone())),
            description: r
                .get("description")
                .map(runs_text)
                .filter(|s| !s.trim().is_empty()),
            published,
            duration_text,
            played_percent,
        });
    }
    out
}

pub fn parse_ytm_show_search(root: &Value) -> Vec<PodcastShow> {
    let mut rows = Vec::new();
    collect_named(root, "musicResponsiveListItemRenderer", &mut rows);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for r in rows {
        let Some(id) = r
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str)
            .filter(|id| id.starts_with(SHOW_PREFIX_YTM))
        else {
            continue;
        };
        if !seen.insert(id.to_string()) {
            continue;
        }
        let cols: Vec<String> = r
            .get("flexColumns")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|c| {
                        c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")
                            .map(runs_text)
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        let Some(title) = cols.first().filter(|t| !t.trim().is_empty()) else {
            continue;
        };
        out.push(PodcastShow {
            browse_id: id.to_string(),
            title: title.clone(),
            author: cols.get(1).cloned().unwrap_or_default(),
            thumbnail_url: r
                .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                .and_then(best_thumb),
            description: None,
        });
    }
    out
}

pub fn parse_ytm_episode_search(root: &Value) -> Vec<PodcastEpisode> {
    let mut rows = Vec::new();
    collect_named(root, "musicResponsiveListItemRenderer", &mut rows);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for r in rows {
        let watch = r.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint");
        if watch
            .and_then(|w| w.pointer("/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
            .and_then(Value::as_str)
            != Some(EPISODE_TYPE)
        {
            continue;
        }
        let Some(video_id) = watch.and_then(|w| w.get("videoId")).and_then(Value::as_str) else {
            continue;
        };
        if !seen.insert(video_id.to_string()) {
            continue;
        }
        let cols = r.get("flexColumns").and_then(Value::as_array);
        let title = cols
            .and_then(|c| c.first())
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
            .map(runs_text)
            .unwrap_or_default();
        if title.trim().is_empty() {
            continue;
        }
        let second_runs = cols
            .and_then(|c| c.get(1))
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
            .and_then(Value::as_array);
        let show_run = second_runs.and_then(|arr| {
            arr.iter().find(|run| {
                run.pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    .is_some_and(|id| id.starts_with(SHOW_PREFIX_YTM))
            })
        });
        let show_title = show_run
            .and_then(|sr| sr.get("text"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let show_browse_id = show_run
            .and_then(|sr| sr.pointer("/navigationEndpoint/browseEndpoint/browseId"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let first_text = second_runs
            .and_then(|arr| arr.first())
            .and_then(|x| x.get("text"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let published = first_text.filter(|t| t != &show_title);

        out.push(PodcastEpisode {
            video_id: video_id.to_string(),
            title,
            show_title,
            show_browse_id,
            thumbnail_url: r
                .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                .and_then(best_thumb),
            description: None,
            published,
            duration_text: None,
            played_percent: 0,
        });
    }
    out
}

pub fn parse_itunes_podcast_directory(body: &str) -> Vec<PodcastShow> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(results) = val.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for r in results {
        let Some(feed) = r
            .get("feedUrl")
            .and_then(Value::as_str)
            .filter(|u| u.starts_with("http"))
        else {
            continue;
        };
        let Some(title) = r
            .get("collectionName")
            .and_then(Value::as_str)
            .filter(|t| !t.trim().is_empty())
        else {
            continue;
        };
        let id = rss_show_id(feed);
        if !seen.insert(id.clone()) {
            continue;
        }
        let thumb = r
            .get("artworkUrl600")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| r.get("artworkUrl100").and_then(Value::as_str).filter(|s| !s.is_empty()))
            .map(ToString::to_string);
        out.push(PodcastShow {
            browse_id: id,
            title: title.to_string(),
            author: r
                .get("artistName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            thumbnail_url: thumb,
            description: None,
        });
    }
    out
}

// ---- RSS Feed Parser (Zero External XML Crate) --------------------------------------------

#[derive(Default)]
struct RssItemDraft {
    title: Option<String>,
    audio: Option<String>,
    mime_type: String,
    image: Option<String>,
    published: Option<String>,
    duration: Option<String>,
    description: Option<String>,
}

pub fn parse_rss_feed_xml(xml: &str, feed_url: &str) -> Option<PodcastShowPage> {
    let lower = xml.to_ascii_lowercase();
    if !lower.contains("<rss") || !lower.contains("<channel") {
        return None;
    }

    let channel_block = extract_between(xml, "<channel", "</channel>").unwrap_or(xml);
    let first_item_pos = find_ascii_ci(channel_block, "<item");
    let header_xml = match first_item_pos {
        Some(idx) => &channel_block[..idx],
        None => channel_block,
    };

    let show_title = extract_tag_text(header_xml, "title").unwrap_or_default();
    if show_title.trim().is_empty() {
        return None;
    }
    let author = extract_tag_text(header_xml, "itunes:author").unwrap_or_default();
    let show_image = extract_itunes_image_href(header_xml).or_else(|| {
        extract_between(header_xml, "<image", "</image>")
            .and_then(|img| extract_tag_text(img, "url"))
            .filter(|u| u.starts_with("http"))
    });
    let show_desc = extract_tag_text(header_xml, "description")
        .or_else(|| extract_tag_text(header_xml, "itunes:summary"))
        .map(|s| plain_html_text(&s))
        .filter(|s| !s.is_empty());

    let mut drafts = Vec::new();
    let mut cursor = first_item_pos.unwrap_or(channel_block.len());
    while cursor < channel_block.len() {
        let rest = &channel_block[cursor..];
        let Some(open_rel) = find_ascii_ci(rest, "<item") else {
            break;
        };
        let item_start = cursor + open_rel;
        let after_start = &channel_block[item_start..];
        let Some(close_rel) = find_ascii_ci(after_start, "</item>") else {
            break;
        };
        let item_xml = &after_start[..close_rel + 7];
        cursor = item_start + close_rel + 7;

        let enclosure_tag = extract_start_tag(item_xml, "enclosure");
        let audio = enclosure_tag.and_then(|tag| extract_attr(tag, "url"));
        let mime = enclosure_tag
            .and_then(|tag| extract_attr(tag, "type"))
            .unwrap_or_default();
        if let Some(ref url) = audio {
            if url.starts_with("http") && !mime.starts_with("image/") {
                drafts.push(RssItemDraft {
                    title: extract_tag_text(item_xml, "title"),
                    audio,
                    mime_type: mime,
                    image: extract_itunes_image_href(item_xml),
                    published: extract_tag_text(item_xml, "pubDate"),
                    duration: extract_tag_text(item_xml, "itunes:duration"),
                    description: extract_tag_text(item_xml, "description")
                        .or_else(|| extract_tag_text(item_xml, "itunes:summary"))
                        .or_else(|| extract_tag_text(item_xml, "content:encoded")),
                });
            }
        }
    }

    let show_id = rss_show_id(feed_url);
    let show = PodcastShow {
        browse_id: show_id.clone(),
        title: show_title.trim().to_string(),
        author: author.trim().to_string(),
        thumbnail_url: show_image.clone(),
        description: show_desc,
    };

    let mut seen_ep = HashSet::new();
    let episodes: Vec<PodcastEpisode> = drafts
        .into_iter()
        .filter_map(|d| {
            let audio_url = d.audio?;
            let _ = &d.mime_type;
            let ep_id = rss_episode_id(&audio_url);
            if !seen_ep.insert(ep_id.clone()) {
                return None;
            }
            Some(PodcastEpisode {
                video_id: ep_id,
                title: d
                    .title
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| show.title.clone()),
                show_title: show.title.clone(),
                show_browse_id: Some(show_id.clone()),
                thumbnail_url: d.image.or_else(|| show_image.clone()),
                description: d
                    .description
                    .map(|s| plain_html_text(&s))
                    .filter(|s| !s.is_empty()),
                published: d.published.map(|s| s.trim().to_string()),
                duration_text: d.duration.and_then(|s| normalize_itunes_duration(&s)),
                played_percent: 0,
            })
        })
        .take(MAX_FEED_EPISODES)
        .collect();

    Some(PodcastShowPage {
        show,
        episodes,
        continuation: None,
    })
}

fn normalize_itunes_duration(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(secs) = trimmed.parse::<u32>() {
        return (secs > 0).then(|| sonora_model::format_duration_sec(secs));
    }
    sonora_model::parse_duration_ms(trimmed)
        .map(|ms| sonora_model::format_duration_sec((ms / 1000) as u32))
        .or_else(|| Some(trimmed.to_string()))
}

pub fn plain_html_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len().min(1200));
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for ch in html.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let low = tag_buf.trim().to_ascii_lowercase();
                if low.starts_with("br") || low == "/p" {
                    out.push('\n');
                }
                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
        } else {
            out.push(ch);
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    let lines: Vec<&str> = decoded
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines.join("\n").chars().take(1200).collect()
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || n.len() > h.len() {
        return None;
    }
    (0..=h.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

fn extract_between<'a>(src: &'a str, open_prefix: &str, close_tag: &str) -> Option<&'a str> {
    let start = find_ascii_ci(src, open_prefix)?;
    let end = find_ascii_ci(&src[start..], close_tag)?;
    Some(&src[start..start + end + close_tag.len()])
}

fn find_start_tag(src: &str, tag_name: &str) -> Option<usize> {
    let needle = format!("<{tag_name}");
    let mut offset = 0;
    loop {
        let candidate = offset + find_ascii_ci(&src[offset..], &needle)?;
        let after = candidate + needle.len();
        if src.as_bytes().get(after).is_some_and(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/')) {
            return Some(candidate);
        }
        offset = after;
    }
}

fn extract_start_tag<'a>(src: &'a str, tag_name: &str) -> Option<&'a str> {
    let start = find_start_tag(src, tag_name)?;
    let mut quote = None;
    for (offset, byte) in src[start..].bytes().enumerate() {
        match (quote, byte) {
            (Some(active), b) if active == b => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return Some(&src[start..start + offset + 1]),
            _ => {}
        }
    }
    None
}

fn extract_attr(tag: &str, attr_name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut pos = 1;
    while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'>' && bytes[pos] != b'/' {
        pos += 1;
    }
    loop {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() { pos += 1; }
        if pos >= bytes.len() || matches!(bytes[pos], b'>' | b'/') { return None; }
        let start = pos;
        while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && !matches!(bytes[pos], b'=' | b'>' | b'/') { pos += 1; }
        if pos == start { return None; }
        let name = &tag[start..pos];
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() { pos += 1; }
        if bytes.get(pos) != Some(&b'=') { return None; }
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() { pos += 1; }
        let quote = *bytes.get(pos)?;
        if quote != b'"' && quote != b'\'' { return None; }
        pos += 1;
        let value_start = pos;
        while pos < bytes.len() && bytes[pos] != quote { pos += 1; }
        if pos == bytes.len() { return None; }
        if name.eq_ignore_ascii_case(attr_name) {
            return Some(decode_xml_attribute(tag[value_start..pos].trim()));
        }
        pos += 1;
    }
}

fn decode_xml_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        rest = &rest[index..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'),
            "quot" => Some('"'), "apos" => Some('\''),
            _ => entity.strip_prefix("#x").and_then(|s| u32::from_str_radix(s, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|s| s.parse().ok()))
                .and_then(char::from_u32),
        };
        if let Some(ch) = decoded { out.push(ch); } else { out.push_str(&rest[..=end]); }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn extract_itunes_image_href(xml: &str) -> Option<String> {
    extract_start_tag(xml, "itunes:image")
        .and_then(|t| extract_attr(t, "href"))
        .filter(|u| u.starts_with("http"))
}

fn extract_tag_text(xml: &str, tag_name: &str) -> Option<String> {
    let start = find_start_tag(xml, tag_name)?;
    let body_start = start + extract_start_tag(&xml[start..], tag_name)?.len();
    let close = format!("</{tag_name}>");
    let body_end_rel = find_ascii_ci(&xml[body_start..], &close)?;
    let raw = xml[body_start..body_start + body_end_rel].trim();
    if let Some(cdata) = raw.strip_prefix("<![CDATA[").and_then(|s| s.strip_suffix("]]>")) {
        return Some(cdata.trim().to_string());
    }
    Some(decode_xml_attribute(raw))
}

impl YtmClient {
    pub async fn browse_podcast_show(
        &self,
        show_id: &str,
        cookie: Option<&str>,
    ) -> YtmResult<PodcastShowPage> {
        if is_rss_show(show_id) {
            return self.load_rss_podcast_feed(show_id).await;
        }
        let payload = json!({
            "context": self.scoped_context_opt(cookie).await,
            "browseId": show_id,
        });
        let root = self
            .post_ytm(crate::YTM_BROWSE_URL, payload, cookie)
            .await?;
        Ok(parse_ytm_show(show_id, &root))
    }

    pub async fn search_rss_podcasts(&self, query: &str) -> YtmResult<Vec<PodcastShow>> {
        self.search_rss_podcasts_for_country(query, None).await
    }

    pub async fn search_rss_podcasts_for_country(&self, query: &str, country: Option<&str>) -> YtmResult<Vec<PodcastShow>> {
        let gl = country.map(str::to_owned).unwrap_or_else(|| self.get_country_code()).to_ascii_lowercase();
        let url = url::Url::parse_with_params(
            ITUNES_DIRECTORY,
            &[
                ("media", "podcast"),
                ("entity", "podcast"),
                ("limit", "30"),
                ("term", query),
                ("country", gl.as_str()),
            ],
        )
        .map_err(|e| YtmError::Parse(e.to_string()))?;
        let resp = self
            .http
            .get(url)
            .timeout(Duration::from_secs(10))
            .send()
            .await?
            .error_for_status()?;
        let body = bounded_text(resp, MAX_DIRECTORY_BYTES).await?;
        Ok(parse_itunes_podcast_directory(&body))
    }

    pub async fn load_rss_podcast_feed(&self, show_id: &str) -> YtmResult<PodcastShowPage> {
        let feed_url = rss_feed_url(show_id)
            .ok_or_else(|| YtmError::Parse("Invalid RSS show id".to_string()))?;
        let resp = self
            .http
            .get(&feed_url)
            .timeout(Duration::from_secs(12))
            .header("User-Agent", crate::USER_AGENT)
            .send()
            .await?
            .error_for_status()?;
        let xml = bounded_text(resp, MAX_FEED_BYTES).await?;
        parse_rss_feed_xml(&xml, &feed_url)
            .ok_or_else(|| YtmError::Parse("Not a valid RSS podcast feed".to_string()))
    }
}

fn find_first_obj<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    let mut out = Vec::new();
    collect_named(node, name, &mut out);
    out.into_iter().next()
}

fn collect_named<'a>(node: &'a Value, name: &str, out: &mut Vec<&'a Value>) {
    match node {
        Value::Object(map) => {
            if let Some(found) = map.get(name).filter(|v| v.is_object()) {
                out.push(found);
            }
            for v in map.values() {
                collect_named(v, name, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_named(v, name, out);
            }
        }
        _ => {}
    }
}

fn runs_text(val: &Value) -> String {
    val.get("runs")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("text").and_then(Value::as_str))
                .collect::<String>()
        })
        .or_else(|| val.get("simpleText").and_then(Value::as_str).map(ToString::to_string))
        .unwrap_or_default()
}

fn best_thumb(arr: &Value) -> Option<String> {
    arr.as_array()?
        .last()?
        .get("url")
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn find_continuation(root: &Value) -> Option<String> {
    let mut next_data = Vec::new();
    collect_named(root, "nextContinuationData", &mut next_data);
    if let Some(tok) = next_data
        .first()
        .and_then(|o| o.get("continuation"))
        .and_then(Value::as_str)
    {
        return Some(tok.to_string());
    }
    let mut cont_items = Vec::new();
    collect_named(root, "continuationItemRenderer", &mut cont_items);
    cont_items
        .first()
        .and_then(|o| o.pointer("/continuationEndpoint/continuationCommand/token"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

const B64_URL_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4 + 2) / 3);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_URL_TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_URL_TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_URL_TABLE[((triple >> 6) & 0x3F) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64_URL_TABLE[(triple & 0x3F) as usize] as char);
        }
    }
    out
}

fn b64url_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.trim_end_matches('=').as_bytes();
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'-' | b'+' => Some(62),
            b'_' | b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    for chunk in bytes.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let v0 = val(chunk[0])?;
        let v1 = val(chunk[1])?;
        let v2 = match chunk.get(2) {
            Some(&b) => Some(val(b)?),
            None => None,
        };
        let v3 = match chunk.get(3) {
            Some(&b) => Some(val(b)?),
            None => None,
        };
        let n = (v0 << 18) | (v1 << 12) | (v2.unwrap_or(0) << 6) | v3.unwrap_or(0);
        out.push(((n >> 16) & 0xFF) as u8);
        if v2.is_some() {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if v3.is_some() {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rss_titles_decode_xml_entities_once_and_preserve_cdata() {
        let xml = r#"<rss><channel><title>Caf&#233; &amp;lt; Mix</title><item><title><![CDATA[Rock &amp; Roll]]></title><enclosure url="https://audio.example/track.mp3"/></item></channel></rss>"#;
        let page = parse_rss_feed_xml(xml, "https://example.test/feed").unwrap();
        assert_eq!(page.show.title, "Caf\u{e9} &lt; Mix");
        assert_eq!(page.episodes[0].title, "Rock &amp; Roll");
    }

    #[test]
    fn rss_enclosures_match_whole_attribute_names_and_allow_whitespace() {
        let xml = r#"<rss><channel><title>Show</title><item><title>Track</title><enclosure data-url="https://wrong.example/wrong.mp3" url = "https://audio.example/track.mp3?x=1&amp;y=2" type = 'audio/mpeg'/></item></channel></rss>"#;
        let page = parse_rss_feed_xml(xml, "https://example.test/feed").unwrap();
        assert_eq!(page.episodes.len(), 1);
        assert_eq!(rss_audio_url(&page.episodes[0].video_id).as_deref(), Some("https://audio.example/track.mp3?x=1&y=2"));
    }

    #[test]
    fn rss_enclosure_allows_greater_than_inside_quoted_attribute() {
        let xml = r#"<rss><channel><title>Show</title><item><title>Track</title><enclosure note="1 > 0" url="https://audio.example/track.mp3"/></item></channel></rss>"#;
        let page = parse_rss_feed_xml(xml, "https://example.test/feed").unwrap();
        assert_eq!(page.episodes.len(), 1);
        assert_eq!(rss_audio_url(&page.episodes[0].video_id).as_deref(), Some("https://audio.example/track.mp3"));
    }

    #[test]
    fn rss_ignores_tags_with_enclosure_prefix() {
        let xml = r#"<rss><channel><title>Show</title><item><title>Track</title><enclosureOther url="https://wrong.example/track.mp3"/><enclosure url="https://audio.example/track.mp3"/></item></channel></rss>"#;
        let page = parse_rss_feed_xml(xml, "https://example.test/feed").unwrap();
        assert_eq!(page.episodes.len(), 1);
        assert_eq!(rss_audio_url(&page.episodes[0].video_id).as_deref(), Some("https://audio.example/track.mp3"));
    }

    #[test]
    fn rss_ignores_similar_tag_names_before_the_actual_title() {
        let xml = r#"<rss><channel><titleExtra>Wrong</titleExtra><title>Correct</title><item><titleMeta>Wrong episode</titleMeta><title>Track</title><enclosure url="https://audio.example/track.mp3"/></item></channel></rss>"#;
        let page = parse_rss_feed_xml(xml, "https://example.test/feed").unwrap();
        assert_eq!(page.show.title, "Correct");
        assert_eq!(page.episodes[0].title, "Track");
    }

    #[test]
    fn decodes_feed_enclosure_attribute_entities() {
        let xml = r#"<rss><channel><title>Show</title><item><title>Episode</title><enclosure url="https://audio.example/a.mp3?x=1&amp;y=2&amp;id=&#x33;" type="audio/mpeg"/></item></channel></rss>"#;
        let page = parse_rss_feed_xml(xml, "https://example.test/feed").unwrap();
        assert_eq!(rss_audio_url(&page.episodes[0].video_id).as_deref(), Some("https://audio.example/a.mp3?x=1&y=2&id=3"));
    }

    #[test]
    fn duplicate_episodes_do_not_consume_feed_limit() {
        let repeated = r#"<item><title>Repeated</title><enclosure url="https://audio.example/repeated.mp3"/></item>"#;
        let xml = format!("<rss><channel><title>Show</title>{}<item><title>Unique</title><enclosure url=\"https://audio.example/unique.mp3\"/></item></channel></rss>", repeated.repeat(MAX_FEED_EPISODES));
        let page = parse_rss_feed_xml(&xml, "https://example.test/feed").unwrap();
        assert_eq!(page.episodes.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["Repeated", "Unique"]);
    }

    #[test]
    fn parses_rss_feed_and_roundtrips_base64_ids() {
        let feed = "https://feeds.example.com/tech-show.xml";
        let id = rss_show_id(feed);
        assert_eq!(rss_feed_url(&id).as_deref(), Some(feed));
        assert!(looks_like_feed_url(feed));

        let xml = r#"<?xml version="1.0"?>
        <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
          <channel>
            <title>Deep Tech Talks</title>
            <itunes:author>Kuber Studio</itunes:author>
            <itunes:image href="https://cdn.example.com/show.jpg"/>
            <description><![CDATA[<p>Hello<br/>World &amp; More</p>]]></description>
            <item>
              <title>Episode 12: Rust Core</title>
              <pubDate>Mon, 14 Dec 2026 10:00:00 +0000</pubDate>
              <itunes:duration>185</itunes:duration>
              <enclosure url="https://cdn.example.com/ep12.mp3" type="audio/mpeg"/>
            </item>
          </channel>
        </rss>"#;

        let page = parse_rss_feed_xml(xml, feed).expect("feed parsed");
        assert_eq!(page.show.title, "Deep Tech Talks");
        assert_eq!(page.show.author, "Kuber Studio");
        assert_eq!(page.show.description.as_deref(), Some("Hello\nWorld & More"));
        assert_eq!(page.episodes.len(), 1);
        assert_eq!(page.episodes[0].duration_text.as_deref(), Some("3:05"));
        assert_eq!(
            rss_audio_url(&page.episodes[0].video_id).as_deref(),
            Some("https://cdn.example.com/ep12.mp3")
        );
    }
}
