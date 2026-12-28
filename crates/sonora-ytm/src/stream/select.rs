use super::*;

pub(super) fn verified_aac_bitrate(prefix: &[u8], total: Option<u64>, duration: u32) -> Option<u32> {
    if prefix.len() < 12 || &prefix[4..8] != b"ftyp" || duration == 0 { return None; }
    let kbps = total?.checked_mul(8)? / (u64::from(duration) * 1000);
    (256..=380).contains(&kbps).then_some(kbps as u32)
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

pub fn is_live_player_response(root: &Value) -> bool {
    let is_live = root
        .pointer("/videoDetails/isLive")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if is_live {
        return true;
    }
    let is_live_content = root
        .pointer("/videoDetails/isLiveContent")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let length_seconds = root
        .pointer("/videoDetails/lengthSeconds")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| v.as_u64())
        })
        .unwrap_or(0);
    is_live_content && length_seconds == 0
}

pub fn pick_live_hls_stream(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
) -> Option<ResolvedStream> {
    if !is_live_player_response(root) {
        return None;
    }
    let hls_url = root
        .pointer("/streamingData/hlsManifestUrl")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| u.starts_with("https://"))?;
    let global_loudness = root
        .pointer("/playerConfig/audioConfig/loudnessDb")
        .and_then(Value::as_f64);
    Some(ResolvedStream {
        video_id: video_id.to_string(),
        url: hls_url.to_string(),
        mime_type: "application/vnd.apple.mpegurl".to_string(),
        bitrate_kbps: 128,
        user_agent: user_agent.to_string(),
        source_label: "LIVE · HLS".to_string(),
        lossless: false,
        loudness_db: global_loudness,
        duration_sec: None,
        sample_rate_hz: Some(48_000),
        origin: origin.map(ToString::to_string),
    })
}

pub fn pick_best_audio_format(
    video_id: &str,
    root: &Value,
    user_agent: &str,
) -> Option<ResolvedStream> {
    pick_audio_candidates(video_id, root, user_agent, None).into_iter().next()
}

/// Extracts YouTube player version key and full `base.js` URL from `iframe_api` or HTML.
pub fn extract_player_js_url(source: &str) -> Option<(String, String)> {
    let normalized = source.replace("\\/", "/");
    let marker = "/s/player/";
    let mut from = 0usize;
    while let Some(rel) = normalized[from..].find(marker) {
        let start = from + rel;
        let after_marker = start + marker.len();
        let tail = &normalized[after_marker..];
        let Some(hash_end) = tail.find('/') else {
            break;
        };
        let hash = &tail[..hash_end];
        if hash.is_empty() || !hash.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            from = after_marker;
            continue;
        }
        let end = tail
            .find(|c: char| matches!(c, '"' | '\'' | '\\' | ')' | ' ' | '\n' | '\r' | '<' | '>'))
            .unwrap_or(tail.len());
        let rel_path = &normalized[start..after_marker + end];
        if rel_path.ends_with(".js") {
            return Some((hash.to_string(), format!("https://www.youtube.com{rel_path}")));
        }
        from = after_marker + end;
    }
    None
}

pub(super) fn streaming_data_has_cipher(root: &Value) -> bool {
    for ptr in ["/streamingData/adaptiveFormats", "/streamingData/formats"] {
        if let Some(arr) = root.pointer(ptr).and_then(Value::as_array) {
            if arr.iter().any(|fmt| {
                fmt.get("signatureCipher")
                    .or_else(|| fmt.get("cipher"))
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
            }) {
                return true;
            }
        }
    }
    false
}

fn resolve_format_url(fmt: &Value, cipher_ops: Option<&[CipherOp]>) -> Option<String> {
    if let Some(url) = fmt.get("url").and_then(Value::as_str) {
        if !url.is_empty() {
            return Some(url.to_string());
        }
    }
    let ops = cipher_ops?;
    let cipher = fmt
        .get("signatureCipher")
        .or_else(|| fmt.get("cipher"))
        .and_then(Value::as_str)?;
    decipher_stream_url(cipher, ops)
}

pub fn pick_audio_candidates(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
) -> Vec<ResolvedStream> {
    pick_audio_candidates_with_cipher(video_id, root, user_agent, origin, None)
}

pub fn pick_audio_candidates_with_cipher(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
    cipher_ops: Option<&[CipherOp]>,
) -> Vec<ResolvedStream> {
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

    let mut ranked: Vec<(u8, u32, ResolvedStream)> = Vec::new();
    for list in [adaptive, progressive].into_iter().flatten() {
        for fmt in list {
            let Some(url) = resolve_format_url(fmt, cipher_ops) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            if !mime.starts_with("audio/") {
                continue;
            }
            let mime_low = mime.to_lowercase();
            // Skip surround/exotic codecs unsupported by desktop HTML5 WebView2 audio
            if mime_low.contains("ec-3") || mime_low.contains("ac-3") || mime_low.contains("dtse") {
                continue;
            }
            let bitrate = fmt
                .get("bitrate")
                .or_else(|| fmt.get("averageBitrate"))
                .and_then(Value::as_u64)
                .unwrap_or(128_000) as u32;
            let clean_mime = mime.split(';').next().unwrap_or("audio/webm").trim().to_string();
            let codec_rank = if clean_mime.contains("webm") && mime_low.contains("opus") {
                2u8
            } else if clean_mime.contains("mp4") {
                1u8
            } else {
                0u8
            };
            let fmt_loudness = fmt.get("loudnessDb").and_then(Value::as_f64).or(global_loudness);
            let sample_rate = fmt
                .get("audioSampleRate")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u32>().ok())
                        .or_else(|| v.as_u64().map(|n| n as u32))
                });
            let kbps = (bitrate / 1000).max(64);
            let codec_tag = if clean_mime.contains("webm") { "OPUS" } else { "AAC" };
            ranked.push((
                codec_rank,
                bitrate,
                ResolvedStream {
                    video_id: video_id.to_string(),
                    url,
                    mime_type: clean_mime,
                    bitrate_kbps: kbps,
                    user_agent: user_agent.to_string(),
                    source_label: format!("{codec_tag} · {kbps} kbps"),
                    lossless: false,
                    loudness_db: fmt_loudness,
                    duration_sec,
                    sample_rate_hz: sample_rate,
                    origin: origin.map(ToString::to_string),
                },
            ));
        }
    }

    ranked.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    ranked.into_iter().map(|(_, _, s)| s).collect()
}

pub fn pick_mux_fallback(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
) -> Option<ResolvedStream> {
    pick_mux_fallback_with_cipher(video_id, root, user_agent, origin, None)
}

pub fn pick_mux_fallback_with_cipher(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
    cipher_ops: Option<&[CipherOp]>,
) -> Option<ResolvedStream> {
    let progressive = root.pointer("/streamingData/formats").and_then(Value::as_array)?;
    let duration_sec = extract_player_duration_sec(root);
    progressive.iter().find_map(|fmt| {
        let itag = fmt.get("itag").and_then(Value::as_u64).unwrap_or(0);
        let url = resolve_format_url(fmt, cipher_ops)?;
        let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
        if itag != 18 && !mime.to_lowercase().starts_with("video/mp4") {
            return None;
        }
        let clean_mime = mime.split(';').next().unwrap_or("video/mp4").trim().to_string();
        let bitrate = fmt
            .get("bitrate")
            .or_else(|| fmt.get("averageBitrate"))
            .and_then(Value::as_u64)
            .unwrap_or(128_000) as u32;
        let kbps = (bitrate / 1000).max(64);
        Some(ResolvedStream {
            video_id: video_id.to_string(),
            url,
            mime_type: clean_mime,
            bitrate_kbps: kbps,
            user_agent: user_agent.to_string(),
            source_label: format!("MP4 · {kbps} kbps"),
            lossless: false,
            loudness_db: None,
            duration_sec,
            sample_rate_hz: Some(44100),
            origin: origin.map(ToString::to_string),
        })
    })
}

pub fn pick_video_candidates(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
) -> Vec<ResolvedStream> {
    pick_video_candidates_with_cipher(video_id, root, user_agent, origin, None)
}

pub fn pick_video_candidates_with_cipher(
    video_id: &str,
    root: &Value,
    user_agent: &str,
    origin: Option<&str>,
    cipher_ops: Option<&[CipherOp]>,
) -> Vec<ResolvedStream> {
    let adaptive = root
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array);
    let progressive = root
        .pointer("/streamingData/formats")
        .and_then(Value::as_array);
    let duration_sec = extract_player_duration_sec(root);

    let mut ranked: Vec<(u8, u32, ResolvedStream)> = Vec::new();
    for (is_prog, list) in [(false, adaptive), (true, progressive)] {
        let Some(arr) = list else { continue };
        for fmt in arr {
            let Some(url) = resolve_format_url(fmt, cipher_ops) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            let mime_low = mime.to_lowercase();
            if !mime_low.starts_with("video/") {
                continue;
            }
            let height = fmt.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
            if height == 0 || height > 1080 {
                continue;
            }
            let codec_rank = if mime_low.contains("avc1") && !is_prog {
                3u8
            } else if mime_low.contains("avc1") {
                2u8
            } else if mime_low.contains("vp9") {
                1u8
            } else {
                0u8
            };
            let clean_mime = mime.split(';').next().unwrap_or("video/mp4").trim().to_string();
            let bitrate = fmt.get("bitrate").and_then(Value::as_u64).unwrap_or(800_000) as u32;
            ranked.push((
                codec_rank,
                height,
                ResolvedStream {
                    video_id: video_id.to_string(),
                    url,
                    mime_type: clean_mime,
                    bitrate_kbps: bitrate / 1000,
                    user_agent: user_agent.to_string(),
                    source_label: format!("{height}p Video"),
                    lossless: false,
                    loudness_db: None,
                    duration_sec,
                    sample_rate_hz: None,
                    origin: origin.map(ToString::to_string),
                },
            ));
        }
    }
    ranked.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    ranked.into_iter().map(|(_, _, s)| s).collect()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TrackPlayerMeta {
    pub duration_sec: Option<u32>,
    pub is_live: bool,
}

fn title_variant_tags(s: &str) -> std::collections::BTreeSet<&'static str> {
    let low = s.to_lowercase();
    let padded = format!(
        " {} ",
        low.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
            .collect::<String>()
    );
    let mut tags = std::collections::BTreeSet::new();
    for tag in [
        "super",
        "slowed",
        "sped",
        "speed",
        "reverb",
        "nightcore",
        "instrumental",
        "karaoke",
        "acoustic",
        "live",
        "remix",
        "remixed",
        "mix",
        "vip",
        "bootleg",
        "flip",
        "rework",
        "redux",
        "refix",
        "remake",
        "remode",
        "revamp",
        "revisit",
        "revisited",
        "resung",
        "rerecorded",
        "rerecord",
        "club",
        "dub",
        "edit",
        "radio",
        "version",
        "single",
        "session",
        "sessions",
        "demo",
        "anniversary",
        "lofi",
        "8d",
        "mash",
        "mashup",
        "cover",
        "tribute",
        "unplugged",
        "extended",
        "acapella",
        "stripped",
        "dj",
        "majestic",
        "tiktok",
        "boosted",
        "bass",
        "phonk",
        "drill",
        "house",
        "techno",
        "hardstyle",
        "synthwave",
        "orchestral",
        "piano",
        "guitar",
        "choir",
        "violin",
        "cello",
        "part",
        "pt",
        "intro",
        "outro",
        "interlude",
        "skit",
        "reinterpretation",
        "alt",
        "alternate",
    ] {
        let needle = format!(" {tag} ");
        if padded.contains(&needle) {
            tags.insert(tag);
        }
    }
    if padded.contains(" lo fi ") {
        tags.insert("lofi");
    }
    tags
}

fn is_harmless_parenthetical(inner: &str) -> bool {
    let trimmed = inner
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() {
        return true;
    }
    if matches!(words[0], "feat" | "ft" | "featuring" | "with") {
        return title_variant_tags(inner).is_empty();
    }
    // Strip pure remaster notices such as "(Remastered)" or "(2007 Remaster)".
    words.iter().all(|w| {
        matches!(*w, "remaster" | "remastered" | "digital" | "audio" | "hd")
            || (w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()))
    })
}

fn normalize_artist_token(s: &str) -> String {
    s.to_lowercase()
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string()
}

fn core_track_title(s: &str) -> String {
    let mut cleaned = s.to_lowercase();
    for open_c in ['(', '['] {
        let close_c = if open_c == '(' { ')' } else { ']' };
        let mut cursor = 0;
        while let Some(rel_a) = cleaned[cursor..].find(open_c) {
            let a = cursor + rel_a;
            if let Some(rel_b) = cleaned[a..].find(close_c) {
                let inner = &cleaned[a + 1..a + rel_b];
                if is_harmless_parenthetical(inner) {
                    cleaned.replace_range(a..=a + rel_b, " ");
                    continue;
                }
                cursor = a + rel_b + 1;
            } else {
                break;
            }
        }
    }
    cleaned
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ensures external lossless/Hi-Fi sources NEVER substitute a slowed/sped-up/remix/live
/// variant when matching a track, and rejects mismatched artists or remix albums/artists.
pub fn strict_track_match(
    expected_title: &str,
    expected_artist: &str,
    cand_title: &str,
    cand_artist: &str,
) -> bool {
    strict_track_match_with_album(expected_title, expected_artist, cand_title, cand_artist, None)
}

pub fn strict_track_match_with_album(
    expected_title: &str,
    expected_artist: &str,
    cand_title: &str,
    cand_artist: &str,
    cand_album: Option<&str>,
) -> bool {
    let exp_tags = title_variant_tags(expected_title);
    let cand_tags = title_variant_tags(cand_title);
    if exp_tags != cand_tags {
        return false;
    }
    // Reject external candidates whose album or artist credit sneaks in remix/cover/live/slowed/DJ tags
    // when the requested track didn't ask for them (e.g. title "Softly" on album "Softly (DJ Shadow Remix)").
    let mut extra_tags = title_variant_tags(cand_artist);
    if let Some(alb) = cand_album {
        extra_tags.extend(title_variant_tags(alb));
    }
    let exp_artist_tags = title_variant_tags(expected_artist);
    for forbidden in [
        "remix",
        "remixed",
        "mix",
        "bootleg",
        "mashup",
        "cover",
        "tribute",
        "karaoke",
        "instrumental",
        "slowed",
        "reverb",
        "sped",
        "nightcore",
        "lofi",
        "live",
        "unplugged",
        "8d",
        "dj",
        "rework",
        "club",
        "edit",
        "radio",
        "remake",
        "refix",
        "majestic",
        "version",
        "flip",
    ] {
        if extra_tags.contains(forbidden)
            && !exp_tags.contains(forbidden)
            && !exp_artist_tags.contains(forbidden)
        {
            return false;
        }
    }

    let a = core_track_title(expected_title);
    let b = core_track_title(cand_title);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    // Exact core title match (after stripping non-variant feat/remaster parens),
    // preventing "Lose Control" from matching "Lose Control - Part 2" or "Lose Control (Outro)".
    let title_ok = a == b
        || (a.len() >= 6
            && (b.starts_with(&format!("{a} remaster")) || a.starts_with(&format!("{b} remaster"))));
    if !title_ok {
        return false;
    }
    let exp_artists: Vec<String> = sonora_model::split_artists(expected_artist)
        .into_iter()
        .map(|s| normalize_artist_token(&s))
        .filter(|s| !s.is_empty())
        .collect();
    if exp_artists.is_empty() {
        return true;
    }
    if cand_artist.trim().is_empty() {
        return false;
    }
    let cand_artists: Vec<String> = sonora_model::split_artists(cand_artist)
        .into_iter()
        .map(|s| normalize_artist_token(&s))
        .filter(|s| !s.is_empty())
        .collect();
    let Some(lead_cand) = cand_artists.first() else {
        return false;
    };
    let artist_matches = |ca: &str, ea: &str| ca == ea || ca.contains(ea) || ea.contains(ca);
    // Reject unexpected lead collaborator/remixer (e.g. "Majestic, Boney M." for "Boney M.").
    if !exp_artists.iter().any(|ea| artist_matches(lead_cand, ea)) {
        return false;
    }
    let primary_exp = &exp_artists[0];
    cand_artists.iter().any(|ca| artist_matches(ca, primary_exp))
}

/// True when YouTube's playability reason indicates the item is gated behind Music Premium.
pub(crate) fn is_music_premium_reason(reason: &str) -> bool {
    reason.to_lowercase().contains("music premium")
}

/// Extracts `(title, author, duration_sec)` from a `/player` response even when `playabilityStatus != OK`,
/// stripping YouTube's auto-generated `" - Topic"` suffix from channel names.
pub(crate) fn extract_player_title_artist_duration(
    root: &Value,
) -> (Option<String>, Option<String>, Option<u32>) {
    let title = root
        .pointer("/videoDetails/title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let author = root
        .pointer("/videoDetails/author")
        .and_then(Value::as_str)
        .map(str::trim)
        .map(|s| {
            s.strip_suffix(" - Topic")
                .or_else(|| s.strip_suffix(" - topic"))
                .unwrap_or(s)
                .trim()
        })
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let duration_sec = extract_player_duration_sec(root);
    (title, author, duration_sec)
}

fn normalize_words_padded(s: &str) -> String {
    let cleaned: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    format!(" {} ", cleaned.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Selects and ranks freely playable YouTube alternate upload IDs for a Music Premium-gated track,
/// rejecting mismatched durations, unwanted remix/slowed/cover variants, and unrelated videos.
pub(crate) fn select_free_alternate_ids(
    excluded_id: &str,
    expected_title: &str,
    expected_artist: &str,
    expected_duration: Option<u32>,
    candidates: &[(String, String, String, Option<u32>)],
) -> Vec<String> {
    let title_core = core_track_title(expected_title);
    let title_words: Vec<&str> = title_core.split_whitespace().collect();
    if title_words.is_empty() {
        return Vec::new();
    }

    let clean_artist = expected_artist
        .trim()
        .strip_suffix(" - Topic")
        .or_else(|| expected_artist.trim().strip_suffix(" - topic"))
        .unwrap_or(expected_artist)
        .trim();
    let exp_artists: Vec<String> = sonora_model::split_artists(clean_artist)
        .into_iter()
        .map(|s| normalize_artist_token(&s))
        .filter(|s| !s.is_empty())
        .collect();
    let primary_artist_words: Vec<String> = exp_artists
        .first()
        .map(|a| {
            a.chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
                .collect::<String>()
                .split_whitespace()
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let exp_tags = title_variant_tags(expected_title);
    let exp_artist_tags = title_variant_tags(clean_artist);
    const FORBIDDEN_VARIANT_TAGS: &[&str] = &[
        "remix",
        "remixed",
        "mix",
        "bootleg",
        "mashup",
        "cover",
        "tribute",
        "karaoke",
        "instrumental",
        "slowed",
        "reverb",
        "sped",
        "nightcore",
        "lofi",
        "live",
        "unplugged",
        "8d",
        "dj",
        "rework",
        "club",
        "edit",
        "radio",
        "remake",
        "refix",
        "majestic",
        "flip",
        "acoustic",
        "extended",
        "acapella",
        "stripped",
    ];

    let mut seen = std::collections::BTreeSet::new();
    let mut ranked: Vec<(u8, u32, usize, String)> = Vec::new();

    for (idx, (id, cand_title, cand_author, cand_dur)) in candidates.iter().enumerate() {
        let cid = id.trim();
        if cid.is_empty() || cid == excluded_id || !seen.insert(cid.to_string()) {
            continue;
        }
        if let (Some(exp), Some(cd)) = (expected_duration, *cand_dur) {
            if exp.abs_diff(cd) > 6 {
                continue;
            }
        }
        let cand_tags = title_variant_tags(cand_title);
        if FORBIDDEN_VARIANT_TAGS.iter().any(|tag| {
            cand_tags.contains(tag)
                && !exp_tags.contains(tag)
                && !exp_artist_tags.contains(tag)
        }) {
            continue;
        }
        let title_padded = normalize_words_padded(cand_title);
        if !title_words
            .iter()
            .all(|w| title_padded.contains(&format!(" {w} ")))
        {
            continue;
        }
        let author_padded = normalize_words_padded(cand_author);
        if !primary_artist_words.is_empty()
            && !primary_artist_words.iter().all(|w| {
                let needle = format!(" {w} ");
                author_padded.contains(&needle) || title_padded.contains(&needle)
            })
        {
            continue;
        }
        let tl = cand_title.to_lowercase();
        let is_compilation = tl.contains("top 25")
            || tl.contains("top 10")
            || tl.contains("compilation")
            || tl.contains("playlist");
        let quality_tier = if is_compilation {
            2u8
        } else if tl.contains("official audio") || tl.contains("official") {
            0u8
        } else {
            1u8
        };
        let dur_diff = match (expected_duration, *cand_dur) {
            (Some(exp), Some(cd)) => exp.abs_diff(cd),
            _ => 99u32,
        };
        ranked.push((quality_tier, dur_diff, idx, cid.to_string()));
    }

    ranked.sort_by_key(|(tier, diff, idx, _)| (*tier, *diff, *idx));
    ranked.into_iter().take(5).map(|(_, _, _, id)| id).collect()
}
