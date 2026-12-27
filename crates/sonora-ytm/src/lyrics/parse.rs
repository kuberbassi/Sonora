use super::*;

pub(super) fn clean_track_title(raw: &str) -> String {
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

pub(super) fn bundle_rank(b: &LyricsBundle) -> u8 {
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

pub(super) fn bundle_sort_key(b: &LyricsBundle) -> (u8, u8) {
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

pub(super) fn parse_lyrics_plus(root: &Value, duration_s: Option<u64>) -> Option<LyricsBundle> {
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

pub(super) fn parse_simpmusic(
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

pub(super) fn decode_xml_entities(s: &str) -> String {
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

pub(super) fn ttml_duration_matches(ttml: &str, expected_s: Option<u64>) -> bool {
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

pub(super) fn is_cue_or_placeholder(text: &str) -> bool {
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
pub(super) fn clean_bundle(mut bundle: LyricsBundle, expected_s: Option<u64>) -> Option<LyricsBundle> {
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
pub(super) fn metadata_acceptable(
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

pub(super) fn strict_lrclib_match(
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
pub(super) fn align_constant_shift(target: &mut LyricsBundle, reference: &LyricsBundle) -> bool {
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

pub(super) fn parse_lrclib_entry(v: &Value, expected_s: Option<u64>) -> Option<LyricsBundle> {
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

pub(super) fn parse_lrc_timestamp(s: &str) -> Option<u64> {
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

pub(super) fn parse_google_romanize_json(json: &Value) -> Option<String> {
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

pub(super) fn parse_google_translate_json(json: &Value, spaced: bool) -> Option<String> {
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
