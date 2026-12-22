use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::time::Duration;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const COVER_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_CACHE_ENTRIES: usize = 256;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleArtistHero {
    pub hero_url: String,
    pub hero_aspect: f32,
}

fn normalize_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The same artist key used by Android's ArtistGenres cache.
pub fn artist_genre_key(name: &str) -> String {
    name.nfkd().filter(|c| !is_combining_mark(*c) && c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn pick_artist_genre(response: &Value, artist: &str) -> Option<String> {
    let wanted = artist_genre_key(artist);
    response.get("results")?.as_array()?.iter().find_map(|row| {
        let name = row.get("artistName")?.as_str()?;
        if artist_genre_key(name) != wanted { return None; }
        let genre = row.get("primaryGenreName")?.as_str()?.trim();
        match genre {
            "" | "Music" => None,
            "Hip-Hop/Rap" => Some("Hip-Hop".into()),
            "R&B/Soul" => Some("R&B".into()),
            "Singer/Songwriter" => Some("Singer-songwriter".into()),
            "Devotional & Spiritual" => Some("Devotional".into()),
            "Soundtrack" => Some("Film & Soundtrack".into()),
            _ => Some(genre.into()),
        }
    })
}

fn clean_title_for_match(s: &str) -> String {
    let mut base = s.split(" - ").next().unwrap_or(s).to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(a) = base.find(open) {
            if let Some(rel_b) = base[a..].find(close) {
                base.replace_range(a..=a + rel_b, " ");
            } else {
                break;
            }
        }
    }
    normalize_key(&base)
}

pub(crate) fn extract_apple_hero_from_html(html: &str) -> Option<AppleArtistHero> {
    let marker = "id=\"serialized-server-data\"";
    let m_idx = html.find(marker)?;
    let start_gt = html[m_idx..].find('>')? + m_idx + 1;
    let end_script = html[start_gt..].find("</script>")? + start_gt;
    let raw_json = &html[start_gt..end_script];
    let parsed: Value = serde_json::from_str(raw_json).ok()?;
    let header = find_header_node(&parsed)?;
    let dict = header
        .get("artwork")
        .or_else(|| header.get("colorBackdropArtwork"))?
        .get("dictionary")?;
    let w = dict.get("width")?.as_u64()?.max(1);
    let h = dict.get("height")?.as_u64()?.max(1);
    let tpl = dict.get("url")?.as_str()?;
    if !tpl.contains("{w}") {
        return None;
    }
    let target_w = 1280u64;
    let target_h = ((target_w * h) / w).max(320);
    let hero_url = tpl
        .replace("{w}", &target_w.to_string())
        .replace("{h}", &target_h.to_string())
        .replace("{c}", "bb")
        .replace("{f}", "jpg");
    Some(AppleArtistHero {
        hero_url,
        hero_aspect: (w as f32) / (h as f32),
    })
}

fn find_header_node(v: &Value) -> Option<&Value> {
    match v {
        Value::Object(map) => {
            if map.contains_key("artistLogo") {
                return Some(v);
            }
            for child in map.values() {
                if let Some(hit) = find_header_node(child) {
                    return Some(hit);
                }
            }
            None
        }
        Value::Array(arr) => {
            for child in arr {
                if let Some(hit) = find_header_node(child) {
                    return Some(hit);
                }
            }
            None
        }
        _ => None,
    }
}

impl crate::YtmClient {
    pub async fn resolve_artist_genre(&self, artist: &str) -> crate::YtmResult<Option<String>> {
        if artist_genre_key(artist).is_empty() { return Ok(None); }
        let response = self.http.get("https://itunes.apple.com/search")
            .query(&[("term", artist), ("media", "music"), ("entity", "musicArtist"), ("limit", "10")])
            .timeout(COVER_TIMEOUT).header("User-Agent", USER_AGENT)
            .send().await?.error_for_status()?.json::<Value>().await?;
        if !response.get("results").is_some_and(Value::is_array) {
            return Err(crate::YtmError::Parse("Missing artist search results".into()));
        }
        Ok(pick_artist_genre(&response, artist))
    }

    /// Port of mobile `AppleArtistArtRepository`: verifies via shared song/album title and extracts
    /// Apple Music's crisp widescreen hero portrait for the artist page.
    pub async fn fetch_apple_artist_hero(
        &self,
        artist_name: &str,
        browse_id: &str,
        titles: &[String],
    ) -> Option<AppleArtistHero> {
        let norm_artist = normalize_key(artist_name);
        if norm_artist.is_empty() {
            return None;
        }
        let cache_key = format!("{norm_artist}|{browse_id}");
        if let Ok(guard) = self.artist_hero_cache.lock() {
            if let Some(cached) = guard.get(&cache_key) {
                return cached.clone();
            }
        }

        let wanted: HashSet<String> = titles
            .iter()
            .map(|t| clean_title_for_match(t))
            .filter(|t| t.len() >= 2)
            .collect();

        let search_url = url::Url::parse_with_params(
            "https://itunes.apple.com/search",
            &[
                ("term", artist_name),
                ("entity", "musicArtist"),
                ("limit", "8"),
            ],
        )
        .ok()?;
        let resp = self
            .http
            .get(search_url)
            .timeout(COVER_TIMEOUT)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: Value = resp.json().await.ok()?;
        let results = body.get("results")?.as_array()?;

        let mut resolved: Option<AppleArtistHero> = None;
        for cand in results {
            let Some(name) = cand.get("artistName").and_then(Value::as_str) else {
                continue;
            };
            if normalize_key(name) != norm_artist {
                continue;
            }
            let Some(artist_id) = cand.get("artistId").and_then(Value::as_u64) else {
                continue;
            };

            if !wanted.is_empty() && !self.apple_artist_shares_title(artist_id, &wanted).await {
                continue;
            }

            let page_url = cand
                .get("artistLinkUrl")
                .and_then(Value::as_str)
                .map(|s| s.split('?').next().unwrap_or(s).to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("https://music.apple.com/us/artist/{artist_id}"));

            if let Ok(html_resp) = self
                .http
                .get(&page_url)
                .timeout(COVER_TIMEOUT)
                .header("User-Agent", USER_AGENT)
                .send()
                .await
            {
                if html_resp.status().is_success() {
                    if let Ok(html) = html_resp.text().await {
                        resolved = extract_apple_hero_from_html(&html);
                        break;
                    }
                }
            }
        }

        if let Ok(mut guard) = self.artist_hero_cache.lock() {
            if guard.len() >= MAX_CACHE_ENTRIES {
                guard.clear();
            }
            guard.insert(cache_key, resolved.clone());
        }
        resolved
    }

    async fn apple_artist_shares_title(&self, artist_id: u64, wanted: &HashSet<String>) -> bool {
        for entity in ["song", "album"] {
            let url = format!(
                "https://itunes.apple.com/lookup?id={artist_id}&entity={entity}&limit=60"
            );
            let Ok(resp) = self
                .http
                .get(&url)
                .timeout(COVER_TIMEOUT)
                .header("User-Agent", USER_AGENT)
                .send()
                .await
            else {
                continue;
            };
            let Ok(json) = resp.json::<Value>().await else {
                continue;
            };
            let Some(arr) = json.get("results").and_then(Value::as_array) else {
                continue;
            };
            for item in arr {
                for key in ["trackName", "collectionName"] {
                    if let Some(s) = item.get(key).and_then(Value::as_str) {
                        let k = clean_title_for_match(s);
                        if !k.is_empty() && wanted.contains(&k) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// Official 600x600 iTunes square artwork fallback for tracks/albums whose YTM cover is missing or failed.
    /// Strict verification: never falls back to an unverified first search hit and refuses to guess without artist.
    pub async fn resolve_itunes_cover(&self, title: &str, artist: &str) -> Option<String> {
        let artists = sonora_model::split_artists(artist);
        let primary_artist = artists
            .first()
            .copied()
            .unwrap_or(artist)
            .trim()
            .to_string();
        let wanted_artists: Vec<String> = artists
            .iter()
            .map(|a| normalize_key(a))
            .filter(|a| a.len() >= 2)
            .collect();
        let norm_t = clean_title_for_match(title);
        if norm_t.is_empty() || wanted_artists.is_empty() {
            return None;
        }
        let cache_key = format!("v2|{}|{}", norm_t, normalize_key(&primary_artist));
        if let Ok(guard) = self.track_cover_cache.lock() {
            if let Some(cached) = guard.get(&cache_key) {
                return cached.clone();
            }
        }

        let term = format!("{} {}", title.trim(), primary_artist);
        let search_url = url::Url::parse_with_params(
            "https://itunes.apple.com/search",
            &[("term", term.as_str()), ("entity", "song"), ("limit", "15")],
        )
        .ok()?;
        let resp = self
            .http
            .get(search_url)
            .timeout(COVER_TIMEOUT)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .ok()?;
        let mut best: Option<String> = None;
        if resp.status().is_success() {
            if let Ok(body) = resp.json::<Value>().await {
                best = select_verified_itunes_artwork(&body, &norm_t, &wanted_artists);
            }
        }

        if let Ok(mut guard) = self.track_cover_cache.lock() {
            if guard.len() >= MAX_CACHE_ENTRIES {
                guard.clear();
            }
            guard.insert(cache_key, best.clone());
        }
        best
    }
}

pub(crate) fn select_verified_itunes_artwork(
    body: &Value,
    norm_title: &str,
    wanted_artists: &[String],
) -> Option<String> {
    if norm_title.is_empty() || wanted_artists.is_empty() {
        return None;
    }
    let arr = body.get("results").and_then(Value::as_array)?;
    for item in arr {
        let tn = item.get("trackName").and_then(Value::as_str).unwrap_or("");
        let cn = item.get("collectionName").and_then(Value::as_str).unwrap_or("");
        let an = item.get("artistName").and_then(Value::as_str).unwrap_or("");
        let match_title = clean_title_for_match(tn);
        let match_collection = clean_title_for_match(cn);
        let title_ok = match_title == norm_title || match_collection == norm_title;
        if !title_ok {
            continue;
        }
        let cand_artist = normalize_key(an);
        if cand_artist.is_empty() {
            continue;
        }
        let artist_ok = wanted_artists
            .iter()
            .any(|w| cand_artist == *w || cand_artist.contains(w) || w.contains(&cand_artist));
        if !artist_ok {
            continue;
        }
        if let Some(raw) = item.get("artworkUrl100").and_then(Value::as_str) {
            return Some(
                raw.replace("100x100bb", "600x600bb")
                    .replace("100x100", "600x600"),
            );
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artist_genre_requires_an_exact_normalized_name() {
        let response = serde_json::json!({"results": [
            {"artistName":"Beyonce Cover Band", "primaryGenreName":"Rock"},
            {"artistName":"Beyoncé", "primaryGenreName":"R&B/Soul"}
        ]});
        assert_eq!(pick_artist_genre(&response, "Beyonce").as_deref(), Some("R&B"));
        assert_eq!(pick_artist_genre(&response, "Bey"), None);
    }

    #[test]
    fn extracts_apple_artist_hero_from_server_data() {
        let html = r#"<html><script id="serialized-server-data" type="application/json">[{"data":{"sections":[{"header":{"artistLogo":"X","artwork":{"dictionary":{"width":2400,"height":1000,"url":"https://is1-ssl.mzstatic.com/image/thumb/{w}x{h}{c}.{f}"}}}}]}}]</script></html>"#;
        let hero = extract_apple_hero_from_html(html).expect("parsed hero");
        assert_eq!(
            hero.hero_url,
            "https://is1-ssl.mzstatic.com/image/thumb/1280x533bb.jpg"
        );
        assert!((hero.hero_aspect - 2.4).abs() < 0.01);
    }

    #[test]
    fn rejects_mismatched_artist_cover_results() {
        let body = serde_json::json!({
            "results": [
                {
                    "trackName": "Making Memories of Us",
                    "collectionName": "Be Here",
                    "artistName": "Keith Urban",
                    "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/keith/100x100bb.jpg"
                },
                {
                    "trackName": "Softly",
                    "collectionName": "Making Memories",
                    "artistName": "Karan Aujla & Ikky",
                    "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/aujla/100x100bb.jpg"
                }
            ]
        });
        let wrong = select_verified_itunes_artwork(&body, "makingmemories", &["karanaujla".to_string()]);
        assert_eq!(
            wrong.as_deref(),
            Some("https://is1-ssl.mzstatic.com/image/thumb/aujla/600x600bb.jpg")
        );
        let keith_rejected = select_verified_itunes_artwork(
            &serde_json::json!({
                "results": [{
                    "trackName": "Making Memories",
                    "collectionName": "Be Here",
                    "artistName": "Keith Urban",
                    "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/keith/100x100bb.jpg"
                }]
            }),
            "makingmemories",
            &["karanaujla".to_string()],
        );
        assert!(keith_rejected.is_none());
    }
}
