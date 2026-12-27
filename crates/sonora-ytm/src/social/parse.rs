use super::*;

/// Scores Spotify tracks against YouTube Music candidates using SaveWave's cross-script matcher.
pub fn pick_best_ytm_spotify_match(
    sp: &SpotifyTrackItem,
    candidates: &[Track],
    exact_length: bool,
) -> Option<Track> {
    crate::spotify_matcher::pick_best_ytm_spotify_match(sp, candidates, exact_length)
}

fn _unused_legacy_placeholder_artist(norm: &str) -> bool {
    matches!(
        norm,
        "" | "variousartists" | "va" | "unknownartist" | "unknown"
    )
}

pub(crate) fn clean_title_key(s: &str) -> String {
    let stripped = strip_all_parens(&strip_packaging_tags(s));
    let before_dash = stripped
        .split(" - ")
        .next()
        .unwrap_or(&stripped)
        .split(" | ")
        .next()
        .unwrap_or(&stripped);
    normalize_alnum(before_dash)
}

fn strip_packaging_tags(s: &str) -> String {
    let mut out = s.to_string();
    for tag in [
        "(explicit)",
        "[explicit]",
        "(clean)",
        "[clean]",
        "(edited)",
        "(album version)",
    ] {
        let lower = out.to_lowercase();
        if let Some(idx) = lower.find(tag) {
            out.replace_range(idx..idx + tag.len(), " ");
        }
    }
    out
}

pub(crate) fn strip_all_parens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth_p = 0u32;
    let mut depth_b = 0u32;
    for ch in s.chars() {
        match ch {
            '(' => depth_p += 1,
            ')' if depth_p > 0 => depth_p -= 1,
            '[' => depth_b += 1,
            ']' if depth_b > 0 => depth_b -= 1,
            c if depth_p == 0 && depth_b == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn normalize_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn parse_web_api_track(track: &Value) -> Option<SpotifyTrackItem> {
    if track.get("is_local").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let uri = track.get("uri").and_then(Value::as_str)?;
    if !uri.starts_with("spotify:track:") {
        return None;
    }
    let title = track.get("name").and_then(Value::as_str)?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let artist = track
        .get("artists")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let album = track
        .pointer("/album/name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let isrc = track
        .pointer("/external_ids/isrc")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let duration_ms = track
        .get("duration_ms")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let is_explicit = track
        .get("explicit")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Some(SpotifyTrackItem {
        title,
        artist,
        album,
        isrc,
        duration_ms,
        uri: uri.to_string(),
        is_explicit,
    })
}

pub(super) fn parse_pathfinder_track(data: &Value, uri_val: Option<&Value>) -> Option<SpotifyTrackItem> {
    let inner = if data.get("__typename").and_then(Value::as_str) == Some("Track") {
        data
    } else if let Some(d) = data.get("trackUnion").or_else(|| data.get("data")) {
        d
    } else {
        data
    };
    let uri = uri_val
        .or_else(|| inner.get("uri"))
        .or_else(|| inner.get("_uri"))
        .or_else(|| data.get("uri"))
        .or_else(|| data.get("_uri"))
        .and_then(Value::as_str)?;
    if !uri.starts_with("spotify:track:") {
        return None;
    }
    let title = inner
        .get("name")
        .or_else(|| data.get("name"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let artist = inner
        .pointer("/artists/items")
        .or_else(|| inner.pointer("/firstArtist/items"))
        .or_else(|| data.pointer("/artists/items"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    a.pointer("/profile/name")
                        .or_else(|| a.get("name"))
                        .and_then(Value::as_str)
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let album = inner
        .pointer("/albumOfTrack/name")
        .or_else(|| data.pointer("/albumOfTrack/name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let duration_ms = inner
        .pointer("/trackDuration/totalMilliseconds")
        .or_else(|| inner.pointer("/duration/totalMilliseconds"))
        .or_else(|| data.pointer("/trackDuration/totalMilliseconds"))
        .or_else(|| data.pointer("/duration/totalMilliseconds"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let is_explicit = inner
        .pointer("/contentRating/label")
        .or_else(|| data.pointer("/contentRating/label"))
        .and_then(Value::as_str)
        == Some("EXPLICIT");
    Some(SpotifyTrackItem {
        title,
        artist,
        album,
        isrc: None,
        duration_ms,
        uri: uri.to_string(),
        is_explicit,
    })
}

pub(super) fn largest_spotify_image(sources: Option<&Value>) -> Option<String> {
    sources
        .and_then(Value::as_array)?
        .iter()
        .max_by_key(|s| s.get("width").and_then(Value::as_u64).unwrap_or(0))
        .and_then(|s| s.get("url"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

pub(super) fn extract_app_server_config(html: &str) -> (Option<String>, Option<u64>) {
    let Some(idx) = html.find("id=\"appServerConfig\"") else {
        return (None, None);
    };
    let Some(start) = html[idx..].find('>').map(|o| idx + o + 1) else {
        return (None, None);
    };
    let Some(end) = html[start..].find("</script>").map(|o| start + o) else {
        return (None, None);
    };
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(html[start..end].trim())
    else {
        return (None, None);
    };
    let Ok(v) = serde_json::from_slice::<Value>(&decoded) else {
        return (None, None);
    };
    (
        v.get("clientVersion")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        v.get("serverTime").and_then(Value::as_u64),
    )
}

pub(super) fn find_web_player_bundle_url(html: &str) -> Option<String> {
    let prefix = format!("{SPOTIFY_CDN}web-player.");
    // A stylesheet with the same prefix often appears before the actual script.
    // Match the hash and extension together rather than crossing HTML attributes.
    html.match_indices(&prefix).find_map(|(start, _)| {
        let after_prefix = &html[start + prefix.len()..];
        let hash_len = after_prefix.bytes().take_while(u8::is_ascii_hexdigit).count();
        if hash_len == 0 || !after_prefix[hash_len..].starts_with(".js") {
            return None;
        }
        let end = start + prefix.len() + hash_len + 3;
        let boundary = html.as_bytes().get(end);
        if boundary.is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'"' | b'\'' | b'?' | b'>')) {
            return None;
        }
        Some(html[start..end].to_string())
    })
}

pub(super) fn find_chunk_hash(bundle: &str, chunk_name: &str) -> Option<String> {
    let pat = format!(":\"{chunk_name}\"");
    let pos = bundle.find(&pat)?;
    let prefix = &bundle.as_bytes()[pos.saturating_sub(12)..pos];
    let chunk_id: String = prefix
        .iter()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(char::from)
        .collect();
    if chunk_id.is_empty() {
        return None;
    }
    let needle = format!("{chunk_id}:\"");
    let mut from = 0;
    while let Some(rel) = bundle[from..].find(&needle) {
        let abs = from + rel + needle.len();
        from = abs;
        if abs + 8 <= bundle.len() {
            let Some(h) = bundle.get(abs..abs + 8) else { continue; };
            if h.chars().all(|c| c.is_ascii_hexdigit())
                && bundle.as_bytes().get(abs + 8) == Some(&b'"')
            {
                return Some(h.to_string());
            }
        }
    }
    None
}

pub(super) fn extract_newest_totp_secret(script: &str) -> Option<(i32, Vec<i32>)> {
    let mut best: Option<(i32, Vec<i32>)> = None;
    let mut search_from = 0usize;
    while let Some(pos) = script[search_from..].find("{secret:") {
        let abs = search_from + pos;
        search_from = abs + 8;
        let mut end = script.len().min(abs + 260);
        while !script.is_char_boundary(end) { end -= 1; }
        let slice = &script[abs..end];
        let quote = slice.as_bytes().get(8).copied()?;
        if quote != b'\'' && quote != b'"' {
            continue;
        }
        let body_start = 9;
        let mut i = body_start;
        let bytes = slice.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] == quote {
                break;
            }
            i += 1;
        }
        if i >= bytes.len() {
            continue;
        }
        let raw_secret = &slice[body_start..i];
        let after = &slice[i + 1..];
        let Some(ver_pos) = after.find(",version:") else {
            continue;
        };
        let ver_part = &after[ver_pos + 9..];
        let ver_end = ver_part.find('}').unwrap_or(0);
        let Ok(ver) = ver_part[..ver_end].trim().parse::<i32>() else {
            continue;
        };
        let codes: Vec<i32> = unescape_js_str(raw_secret)
            .chars()
            .map(|c| c as i32)
            .collect();
        if !codes.is_empty() && best.as_ref().is_none_or(|(b_ver, _)| ver > *b_ver) {
            best = Some((ver, codes));
        }
    }
    best
}

pub(super) fn extract_persisted_hash(script: &str, op: &str) -> Option<String> {
    for q in ['"', '\''] {
        for kind in ["query", "mutation"] {
            let needle = format!("{q}{op}{q},{q}{kind}{q},{q}");
            if let Some(idx) = script.find(&needle) {
                let start = idx + needle.len();
                if start + 64 <= script.len() {
                    let cand = &script[start..start + 64];
                    if cand.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Some(cand.to_string());
                    }
                }
            }
        }
    }
    None
}

fn unescape_js_str(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('x') => {
                    let h1 = chars.next().unwrap_or('0');
                    let h2 = chars.next().unwrap_or('0');
                    if let Ok(v) = u8::from_str_radix(&format!("{h1}{h2}"), 16) {
                        out.push(v as char);
                    }
                }
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub(super) fn strip_html_tags(input: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in input.chars() {
        if ch == '<' {
            inside = true;
        } else if ch == '>' {
            inside = false;
        } else if !inside {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

pub(super) fn primary_artist(raw: &str) -> String {
    sonora_model::split_artists(raw)
        .into_iter()
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string()
}
