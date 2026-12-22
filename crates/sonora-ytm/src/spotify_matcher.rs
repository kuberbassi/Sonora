use std::collections::{HashMap, HashSet};
use std::time::Duration;

use deunicode::deunicode;
use serde_json::Value;
use sonora_model::{Track, parse_duration_ms, split_artists};
use strsim::{jaro_winkler, normalized_levenshtein};
use unicode_normalization::UnicodeNormalization;

use crate::{SpotifyTrackItem, YtmClient};

const SEARCH_PARAMS_VIDEOS: &str = "EgWKAQIQAWoMEAMQBBAJEAoQBRAV";

const GENERIC_WORDS: &[&str] = &[
    "official",
    "audio",
    "video",
    "lyrics",
    "lyric",
    "lyrical",
    "visualizer",
    "hd",
    "hq",
    "4k",
    "full",
    "song",
    "music",
    "mv",
];

const KNOWN_MUSIC_LABELS: &[&str] = &[
    "t series",
    "sony music india",
    "sony music south",
    "sony music",
    "zee music company",
    "saregama",
    "yrf",
    "tips official",
    "tips music",
    "speed records",
    "desi melodies",
    "white hill music",
    "ultra records",
    "spinnin records",
    "monstercat",
    "ncs",
    "nocopyrightsounds",
    "colors",
    "lyrical lemonade",
    "hybe labels",
    "smtown",
    "jyp entertainment",
    "yg entertainment",
    "the first take",
    "vevo",
    "rehaan records",
    "jatt life studios",
    "geet mp3",
];

const NON_SONG_MARKERS: &[&str] = &[
    "reaction",
    "tutorial",
    "interview",
    "documentary",
    "review",
    "behind the scenes",
];

#[derive(Debug, Clone)]
pub struct TrackIdentity {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub artists: Vec<String>,
    pub primary_artist: String,
    pub album: Option<String>,
    pub duration: Option<u64>,
    pub explicit: Option<bool>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MatchCandidate {
    pub video_id: String,
    pub result_type: String, // "song" | "video" | "generic-video"
    pub title: String,
    pub artists: Vec<String>,
    pub artist: Option<String>,
    pub uploader: Option<String>,
    pub album: Option<String>,
    pub duration: Option<u64>,
    pub explicit: Option<bool>,
    pub isrc: Option<String>,
    pub verified: bool,
    pub odesli_linked: bool,
}

#[derive(Debug, Clone)]
pub struct MatchEvidence {
    pub title: f64,
    pub artist: f64,
    pub duration: Option<f64>,
    pub album: Option<f64>,
    pub isrc_match: bool,
    pub odesli_linked: bool,
    pub duration_diff: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct CandidateEvaluation {
    pub candidate: MatchCandidate,
    pub score: f64,
    pub accepted: bool,
    pub rejection_reasons: Vec<String>,
    pub evidence: MatchEvidence,
}

pub fn normalize(value: &str) -> String {
    let decomposed: String = value
        .nfkd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .collect();
    let lower = decomposed.to_lowercase();
    let mut cleaned = String::with_capacity(lower.len());
    for ch in lower.chars() {
        match ch {
            '\'' | '\u{2019}' => {}
            '-' | '\u{2013}' | '\u{2014}' | '_' | '/' | '|' | '&' => cleaned.push(' '),
            c if c.is_alphanumeric() || c == ' ' => cleaned.push(c),
            _ => cleaned.push(' '),
        }
    }
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Transliterate any script (Cyrillic, CJK, Devanagari, Korean, Arabic, Greek, etc.)
/// to normalized ASCII so cross-script artist/title pairs match cleanly.
pub fn transliterate_ascii(value: &str) -> String {
    normalize(&deunicode(value))
}

fn contains_phrase(haystack_words: &[&str], phrase_words: &[&str]) -> bool {
    if phrase_words.is_empty() || haystack_words.len() < phrase_words.len() {
        return false;
    }
    haystack_words
        .windows(phrase_words.len())
        .any(|win| win == phrase_words)
}

pub fn version_markers(value: &str) -> Vec<&'static str> {
    let norm = normalize(value);
    let words: Vec<&str> = norm.split_whitespace().collect();
    let mut markers = Vec::new();
    let checks: &[(&str, &[&[&str]])] = &[
        ("remix", &[&["remix"], &["anniversary", "mix"]]),
        ("live", &[&["live"], &["concert"]]),
        ("acoustic", &[&["acoustic"]]),
        ("remaster", &[&["remaster"], &["remastered"]]),
        ("cover", &[&["cover"]]),
        ("instrumental", &[&["instrumental"]]),
        ("karaoke", &[&["karaoke"]]),
        ("slowed", &[&["slowed"], &["reverb"]]),
        ("sped-up", &[&["sped", "up"], &["speed", "up"]]),
        ("nightcore", &[&["nightcore"]]),
        ("8d", &[&["8d"]]),
        ("clean", &[&["clean"], &["clean", "version"]]),
        ("demo", &[&["demo"]]),
        ("extended", &[&["extended"]]),
        ("edit", &[&["radio", "edit"], &["edit"]]),
        ("anniversary", &[&["anniversary"]]),
        ("reprise", &[&["reprise"]]),
        (
            "festival",
            &[&["festival", "mix"], &["festival", "version"]],
        ),
        ("lofi", &[&["lofi"], &["lo", "fi"]]),
    ];
    for (name, variants) in checks {
        if variants.iter().any(|p| contains_phrase(&words, p)) {
            markers.push(*name);
        }
    }
    markers
}

fn strip_enclosed_case_insensitive(
    input: &str,
    open: char,
    close: char,
    strip_if_contains: &[&str],
) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == open {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == close) {
                let inner: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                let lower = inner.trim().to_lowercase();
                if strip_if_contains
                    .iter()
                    .any(|kw| lower.starts_with(kw) || lower == *kw)
                {
                    out.push(' ');
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_catalog_qualifier(value: &str) -> String {
    let without_pipe = value.trim().trim_matches('|').trim();
    let mut base = without_pipe.to_string();
    let lower = base.to_lowercase();
    if let Some(idx) = lower.find(" - from ") {
        base = base[..idx].trim().to_string();
    }
    base = strip_enclosed_case_insensitive(&base, '(', ')', &["from ", "from\"", "from “"]);
    base = strip_enclosed_case_insensitive(&base, '[', ']', &["from ", "from\"", "from “"]);
    base
}

fn extract_feat_segments(value: &str) -> (Vec<(String, String)>, String) {
    let mut stripped = value.to_string();
    let mut found = Vec::new();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let chars: Vec<char> = stripped.chars().collect();
        let mut rebuilt = String::with_capacity(stripped.len());
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == open {
                if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == close) {
                    let full: String = chars[i..=i + 1 + rel_end].iter().collect();
                    let inner: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                    let trim_inner = inner.trim();
                    let lower = trim_inner.to_lowercase();
                    let credit_rest = ["featuring ", "feat. ", "feat ", "ft. ", "ft ", "with "]
                        .iter()
                        .find_map(|prefix| {
                            if lower.starts_with(prefix) {
                                Some(trim_inner[prefix.len()..].trim().to_string())
                            } else {
                                None
                            }
                        });
                    if let Some(rest) = credit_rest {
                        found.push((full, rest));
                        rebuilt.push(' ');
                        i += rel_end + 2;
                        continue;
                    }
                }
            }
            rebuilt.push(chars[i]);
            i += 1;
        }
        stripped = rebuilt.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    (found, stripped)
}

pub fn clean_search_title(value: &str) -> String {
    let no_cat = strip_catalog_qualifier(value);
    let no_pkg = strip_enclosed_case_insensitive(
        &no_cat,
        '(',
        ')',
        &["explicit", "bonus track", "single version", "album version"],
    );
    strip_enclosed_case_insensitive(
        &no_pkg,
        '[',
        ']',
        &["explicit", "bonus track", "single version", "album version"],
    )
}

fn canonical_title(value: &str, credited_artists: &[String]) -> String {
    let mut title = strip_catalog_qualifier(value);
    let (feats, _) = extract_feat_segments(&title);
    for (full, credit_raw) in feats {
        let credit = normalize(&credit_raw);
        let known = credited_artists.iter().any(|a| {
            let na = normalize(a);
            !na.is_empty() && (credit.contains(&na) || na.contains(&credit))
        });
        if known {
            title = title.replace(&full, " ");
        }
    }
    strip_catalog_qualifier(&title)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn feature_agnostic_title(value: &str) -> String {
    let no_cat = strip_catalog_qualifier(value);
    let (_, without_feat) = extract_feat_segments(&no_cat);
    without_feat
}

fn tokens(value: &str) -> Vec<String> {
    let generic: HashSet<&str> = GENERIC_WORDS.iter().copied().collect();
    let mut seen = HashSet::new();
    normalize(value)
        .split_whitespace()
        .filter(|t| !t.is_empty() && !generic.contains(*t))
        .filter_map(|t| {
            let s = t.to_string();
            if seen.insert(s.clone()) {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}

fn token_similarity(first: &str, second: &str) -> f64 {
    let left = tokens(first);
    let right = tokens(second);
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let right_set: HashSet<&str> = right.iter().map(|s| s.as_str()).collect();
    let overlap = left
        .iter()
        .filter(|t| right_set.contains(t.as_str()))
        .count() as f64;
    (overlap / left.len() as f64 + overlap / right.len() as f64) / 2.0
}

fn raw_text_similarity(left: &str, right: &str) -> f64 {
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    if left == right {
        return 1.0;
    }
    // Punctuation variants such as D.K. and DK name the same title.
    let compact_left: String = left.chars().filter(|c| !c.is_whitespace()).collect();
    let compact_right: String = right.chars().filter(|c| !c.is_whitespace()).collect();
    if compact_left.chars().count() >= 4 && compact_left == compact_right {
        return 1.0;
    }
    let left_words: Vec<_> = left.split_whitespace().collect();
    let right_words: Vec<_> = right.split_whitespace().collect();
    let contained = left_words.len().min(right_words.len()) >= 2
        && (contains_phrase(&left_words, &right_words)
            || contains_phrase(&right_words, &left_words));
    let contain_score: f64 = if contained { 0.87 } else { 0.0 };
    let tok = token_similarity(left, right);
    let lev = normalized_levenshtein(left, right);
    let jw = if left.chars().count() >= 3 && right.chars().count() >= 3 {
        jaro_winkler(left, right) * 0.95
    } else {
        0.0
    };
    contain_score.max(tok).max(lev).max(jw)
}

pub fn text_similarity(first: &str, second: &str) -> f64 {
    let left = normalize(first);
    let right = normalize(second);
    let direct = raw_text_similarity(&left, &right);

    let left_ascii = transliterate_ascii(first);
    let right_ascii = transliterate_ascii(second);
    let translit = if !left_ascii.is_empty() && !right_ascii.is_empty() {
        raw_text_similarity(&left_ascii, &right_ascii) * 0.98
    } else {
        0.0
    };

    direct.max(translit)
}

fn is_placeholder_artist(norm: &str) -> bool {
    matches!(
        norm,
        "" | "various artists" | "va" | "unknown artist" | "unknown" | "spotify" | "topic"
    )
}

fn candidate_artists(candidate: &MatchCandidate) -> Vec<String> {
    let mut raw: Vec<String> = Vec::new();
    for a in &candidate.artists {
        let separated = a.replace(['\u{3001}', '\u{ff0c}'], ", ");
        for part in split_artists(&separated) {
            raw.push(part.to_string());
        }
    }
    if raw.is_empty() {
        if let Some(a) = &candidate.artist {
            for part in split_artists(a) {
                raw.push(part.to_string());
            }
        }
        if let Some(u) = &candidate.uploader {
            raw.push(u.clone());
        }
        if raw.is_empty() {
            raw.push(candidate.title.clone());
        }
    }
    let mut seen = HashSet::new();
    raw.into_iter()
        .map(|s| normalized_artist_name(&s))
        .filter(|s| !s.is_empty() && !is_placeholder_artist(s) && seen.insert(s.clone()))
        .collect()
}

fn is_known_music_label(uploader: &str) -> bool {
    let norm = normalize(uploader);
    KNOWN_MUSIC_LABELS
        .iter()
        .any(|label| norm == *label || norm.contains(label))
}

fn normalized_artist_name(value: &str) -> String {
    let normalized = normalize(value);
    for suffix in [" official channel", " official", " topic", " vevo"] {
        if let Some(name) = normalized.strip_suffix(suffix) {
            return name.to_owned();
        }
    }
    normalized
}

fn artist_similarity(track: &TrackIdentity, candidate: &MatchCandidate) -> f64 {
    let mut expected: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for a in std::iter::once(&track.primary_artist).chain(track.artists.iter()) {
        let n = normalized_artist_name(a);
        if !n.is_empty() && !is_placeholder_artist(&n) && seen.insert(n.clone()) {
            expected.push(n);
        }
    }
    let actual = candidate_artists(candidate);
    if expected.is_empty() {
        return 1.0;
    }
    if actual.is_empty() {
        return 0.0;
    }

    let title_norm = normalize(&candidate.title);
    let title_ascii = transliterate_ascii(&candidate.title);

    let best_for = |artist: &str| -> f64 {
        let artist_ascii = transliterate_ascii(artist);
        let mut best = actual
            .iter()
            .map(|val| {
                let expected_words: Vec<_> = artist.split_whitespace().collect();
                let actual_words: Vec<_> = val.split_whitespace().collect();
                if val == artist
                    || (artist.chars().count() >= 3
                        && contains_phrase(&actual_words, &expected_words))
                {
                    1.0
                } else {
                    text_similarity(artist, val)
                }
            })
            .fold(0.0_f64, f64::max);

        if best < 0.85
            && (candidate
                .uploader
                .as_deref()
                .map(is_known_music_label)
                .unwrap_or(false)
                || actual.iter().any(|a| is_known_music_label(a)))
            && (title_norm.contains(artist)
                || (!artist_ascii.is_empty()
                    && artist_ascii.len() >= 3
                    && title_ascii.contains(&artist_ascii)))
        {
            best = best.max(0.88);
        }
        best
    };

    let primary = best_for(&expected[0]);
    let credited = expected.iter().map(|a| best_for(a)).sum::<f64>() / expected.len() as f64;
    0.7 * primary + 0.3 * credited
}

pub fn duration_similarity(expected: Option<u64>, actual: Option<u64>) -> Option<f64> {
    let (e, a) = (expected?, actual?);
    if e == 0 || a == 0 {
        return None;
    }
    let diff = e.abs_diff(a) as f64;
    Some((-0.1 * diff).exp())
}

fn recording_versions(title: &str, album: Option<&str>, artist: &str) -> HashSet<&'static str> {
    let mut versions: HashSet<_> = version_markers(title).into_iter().collect();
    if versions.is_empty() {
        if let Some(album) = album {
            // A release-level edition can clarify an otherwise unqualified track title.
            // A conflicting compilation title cannot override an explicit track edition.
            versions.extend(version_markers(album));
        }
    }
    let artist_words: Vec<_> = normalize(artist)
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if artist_words.first().is_some_and(|word| word == "8d") {
        versions.insert("8d");
    }
    versions
}

fn incompatible_versions(track: &TrackIdentity, candidate: &MatchCandidate) -> Vec<&'static str> {
    let expected = recording_versions(&track.title, track.album.as_deref(), &track.artist);
    let actual = recording_versions(
        &candidate.title,
        candidate.album.as_deref(),
        candidate.artist.as_deref().unwrap_or_default(),
    );
    let mut conflicts = Vec::new();
    for marker in actual.difference(&expected) {
        if !matches!(*marker, "remaster" | "cover") {
            conflicts.push(*marker);
        }
    }
    for marker in expected.difference(&actual) {
        if *marker != "remaster" && *marker != "cover" {
            conflicts.push(*marker);
        }
    }
    // A cover marker is occasionally omitted by one catalogue. Permit this only for an
    // identified performer/version, rather than a matching title from another artist.
    if expected.contains("cover") != actual.contains("cover")
        && !(artist_similarity(track, candidate) >= 0.85
            && track
                .duration
                .zip(candidate.duration)
                .is_some_and(|(a, b)| a.abs_diff(b) <= 5))
    {
        conflicts.push("cover");
    }
    conflicts
}

fn recording_base_title(value: &str) -> String {
    let title = clean_search_title(value);
    let title = strip_enclosed_case_insensitive(
        &title,
        '(',
        ')',
        &[
            "remix",
            "acoustic",
            "anniversary",
            "slowed",
            "sped up",
            "instrumental",
            "cover",
            "remaster",
            "8d",
            "piano acoustic",
        ],
    );
    let title = strip_enclosed_case_insensitive(
        &title,
        '[',
        ']',
        &[
            "remix",
            "acoustic",
            "anniversary",
            "slowed",
            "sped up",
            "instrumental",
            "cover",
            "remaster",
            "8d",
        ],
    );
    let mut parts: Vec<_> = title.split(" - ").collect();
    while parts.len() > 1
        && parts.last().is_some_and(|suffix| {
            let normalized = normalize(suffix);
            matches!(
                normalized.as_str(),
                "remix"
                    | "anniversary mix"
                    | "anniversary remix"
                    | "acoustic"
                    | "acoustic version"
                    | "piano acoustic"
                    | "live"
                    | "slowed"
                    | "slowed reverb"
                    | "sped up"
                    | "instrumental"
                    | "instrumental version"
                    | "cover"
                    | "remastered"
                    | "remastered version"
                    | "8d audio"
                    | "8d"
            )
        })
    {
        parts.pop();
    }
    parts.join(" - ")
}

fn conflicting_title_part(left: &str, right: &str) -> bool {
    fn part(value: &str) -> (String, Option<u32>) {
        let normalized = normalize(value);
        let Some((base, suffix)) = normalized.rsplit_once(' ') else {
            return (normalized, None);
        };
        let number = suffix.parse::<u32>().ok().or(match suffix {
            "i" => Some(1),
            "ii" => Some(2),
            "iii" => Some(3),
            "iv" => Some(4),
            "v" => Some(5),
            _ => None,
        });
        if number.is_some() {
            (
                base.trim_end_matches(" part")
                    .trim_end_matches(" pt")
                    .to_owned(),
                number,
            )
        } else {
            (normalized, None)
        }
    }
    let (left_base, left_part) = part(left);
    let (right_base, right_part) = part(right);
    left_base == right_base
        && left_part != right_part
        && (left_part.is_some() || right_part.is_some())
}

fn authoritative_owner(track: &TrackIdentity, candidate: &MatchCandidate) -> bool {
    let owner = normalize(
        candidate
            .uploader
            .as_deref()
            .or(candidate.artist.as_deref())
            .unwrap_or_default(),
    );
    if owner.is_empty() {
        return false;
    }
    std::iter::once(&track.primary_artist)
        .chain(track.artists.iter())
        .any(|a| {
            let na = normalize(a);
            if na.is_empty() {
                return false;
            }
            owner == na
                || owner == format!("{na} topic")
                || owner == format!("{na} vevo")
                || owner == format!("{na} official")
                || owner == format!("{na} official channel")
        })
}

fn soundtrack_video_context(track: &TrackIdentity, candidate: &MatchCandidate) -> bool {
    if candidate.result_type == "song"
        || !track
            .duration
            .zip(candidate.duration)
            .is_some_and(|(a, b)| a.abs_diff(b) <= 2)
    {
        return false;
    }
    let Some(album) = track.album.as_deref() else {
        return false;
    };
    let normalized_album = normalize(album);
    let album_tail = album
        .rsplit_once(':')
        .map(|(_, suffix)| normalize(suffix))
        .unwrap_or_else(|| normalized_album.clone());
    let context_words: Vec<_> = album_tail.split_whitespace().collect();
    if context_words.len() < 2 || text_similarity(album, &track.title) >= 0.89 {
        return false;
    }
    let candidate_norm = normalize(&candidate.title);
    let candidate_words: Vec<_> = candidate_norm.split_whitespace().collect();
    if !contains_phrase(&candidate_words, &context_words)
        || ["gameplay", "teaser", "preview", "trailer", "reaction", "fc"]
            .iter()
            .any(|marker| candidate_words.contains(marker))
    {
        return false;
    }
    let title_tokens = tokens(&track.title);
    let album_tokens = tokens(album);
    !title_tokens.is_empty()
        && title_tokens
            .iter()
            .any(|token| token.len() >= 4 && !album_tokens.contains(token))
        && title_tokens
            .iter()
            .all(|token| candidate_words.contains(&token.as_str()))
}

pub fn evaluate_candidate(
    track: &TrackIdentity,
    candidate: &MatchCandidate,
    exact_length: bool,
) -> CandidateEvaluation {
    let mut rejection_reasons: Vec<String> = Vec::new();
    let artists = candidate_artists(candidate);
    let track_has_artists = !track.artists.is_empty()
        || (!track.primary_artist.trim().is_empty()
            && !is_placeholder_artist(&normalize(&track.primary_artist)));

    if candidate.title.trim().is_empty() || (artists.is_empty() && track_has_artists) {
        rejection_reasons.push("MISSING_IDENTITY".into());
    }
    if let (Some(ti), Some(ci)) = (&track.isrc, &candidate.isrc) {
        if !ti.eq_ignore_ascii_case(ci) {
            rejection_reasons.push("ISRC_CONFLICT".into());
        }
    }
    let versions_compatible = incompatible_versions(track, candidate).is_empty();
    if !versions_compatible {
        rejection_reasons.push("VERSION_CONFLICT".into());
    }
    if track.explicit == Some(true) && candidate.explicit == Some(false) {
        rejection_reasons.push("EXPLICIT_CONFLICT".into());
    }

    let duration_diff = match (track.duration, candidate.duration) {
        (Some(e), Some(a)) if e > 0 && a > 0 => Some(e.abs_diff(a)),
        _ => None,
    };

    let expected_title = canonical_title(&track.title, &track.artists);
    let actual_title = canonical_title(&candidate.title, &track.artists);
    if conflicting_title_part(&expected_title, &actual_title) {
        rejection_reasons.push("TITLE_PART_CONFLICT".into());
    }
    let plain_expected = feature_agnostic_title(&clean_search_title(&track.title));
    let plain_actual = feature_agnostic_title(&clean_search_title(&candidate.title));
    let mut title = text_similarity(&expected_title, &actual_title)
        .max(text_similarity(
            &feature_agnostic_title(&track.title),
            &feature_agnostic_title(&candidate.title),
        ))
        .max(text_similarity(&plain_expected, &plain_actual));

    if versions_compatible {
        title = title.max(text_similarity(
            &recording_base_title(&track.title),
            &recording_base_title(&candidate.title),
        ));
    }
    let album = match (&track.album, &candidate.album) {
        (Some(ta), Some(ca)) if !ta.is_empty() && !ca.is_empty() => Some(text_similarity(ta, ca)),
        _ => None,
    };
    let measured_artist = artist_similarity(track, candidate);
    let soundtrack_context = versions_compatible && soundtrack_video_context(track, candidate);
    if soundtrack_context {
        title = title.max(0.96);
    }
    let cross_script_title = track.title.is_ascii() != candidate.title.is_ascii();
    if candidate.odesli_linked
        && candidate.result_type == "song"
        && cross_script_title
        && measured_artist >= 0.88
    {
        title = title.max(0.90);
    }
    let localized_catalog_recovery = candidate.result_type == "song"
        && title >= 0.94
        && duration_diff.is_some_and(|d| d <= 3)
        && album.is_some_and(|similarity| similarity >= 0.94)
        && track
            .album
            .as_deref()
            .is_some_and(|album| text_similarity(album, &track.title) < 0.90)
        && measured_artist >= 0.70;

    let artist = if soundtrack_context {
        measured_artist.max(0.86)
    } else if authoritative_owner(track, candidate)
        && (measured_artist >= 0.65
            || (album.is_some_and(|a| a >= 0.94) && duration_diff.is_some_and(|d| d <= 3)))
    {
        measured_artist.max(0.92)
    } else if localized_catalog_recovery {
        measured_artist.max(0.86)
    } else {
        measured_artist
    };

    // Tiered duration limit: strict when `exact_length` is enabled, SaveWave tolerance otherwise.
    let base_duration_limit = track.duration.map(|d| {
        if exact_length {
            (d as f64 * 0.04).max(6.0) as u64
        } else {
            (d as f64 * 0.10).max(16.0) as u64
        }
    });
    let duration_limit = match base_duration_limit {
        Some(limit) if candidate.result_type != "song" && title >= 0.88 && artist >= 0.82 => {
            Some(limit.max(if exact_length { 14 } else { 35 }))
        }
        other => other,
    };
    if let (Some(diff), Some(limit)) = (duration_diff, duration_limit) {
        if diff > limit {
            rejection_reasons.push("DURATION_MISMATCH".into());
        }
    }

    if title < 0.58 {
        rejection_reasons.push("TITLE_MISMATCH".into());
    }
    if track_has_artists && artist < 0.62 {
        rejection_reasons.push("ARTIST_MISMATCH".into());
    }
    if candidate.result_type == "generic-video" {
        let title_norm = normalize(&candidate.title);
        if NON_SONG_MARKERS.iter().any(|m| title_norm.contains(m)) {
            rejection_reasons.push("NON_SONG_CONTENT".into());
        }
    }

    let measured_duration = duration_similarity(track.duration, candidate.duration);
    let duration = if candidate.result_type == "song"
        && title >= 0.92
        && artist >= 0.85
        && duration_diff
            .zip(duration_limit)
            .map(|(d, l)| d <= l)
            .unwrap_or(false)
    {
        Some(measured_duration.unwrap_or(0.0).max(0.78))
    } else {
        measured_duration
    };

    let mut weighted: Vec<(f64, f64)> = vec![(title, 0.42), (artist, 0.33)];
    if let Some(d) = duration {
        weighted.push((d, 0.20));
    }
    if let Some(a) = album {
        weighted.push((a, 0.05));
    }
    let total_w: f64 = weighted.iter().map(|(_, w)| *w).sum();
    let identity = if total_w > 0.0 {
        weighted.iter().map(|(v, w)| v * w).sum::<f64>() / total_w
    } else {
        0.0
    };

    let isrc_match = match (&track.isrc, &candidate.isrc) {
        (Some(ti), Some(ci)) => ti.eq_ignore_ascii_case(ci),
        _ => false,
    };

    let source_tie_break = if candidate.odesli_linked && candidate.result_type == "song" {
        0.015
    } else if candidate.odesli_linked {
        0.010
    } else if candidate.result_type == "song" {
        0.006
    } else if candidate.verified {
        0.003
    } else {
        0.0
    };

    let raw_score = ((identity + source_tie_break).min(1.0) * 1000.0).round() / 10.0;
    let final_score = if isrc_match && rejection_reasons.is_empty() {
        100.0
    } else {
        raw_score
    };

    CandidateEvaluation {
        candidate: candidate.clone(),
        score: final_score,
        accepted: rejection_reasons.is_empty(),
        rejection_reasons,
        evidence: MatchEvidence {
            title,
            artist,
            duration,
            album,
            isrc_match,
            odesli_linked: candidate.odesli_linked,
            duration_diff,
        },
    }
}

pub fn same_recording(
    track: &TrackIdentity,
    first: &MatchCandidate,
    second: &MatchCandidate,
    exact_length: bool,
) -> bool {
    let first_eval = evaluate_candidate(track, first, exact_length);
    let second_eval = evaluate_candidate(track, second, exact_length);
    if !first_eval.accepted || !second_eval.accepted {
        return false;
    }
    if first_eval.evidence.title < 0.82
        || second_eval.evidence.title < 0.82
        || text_similarity(
            &recording_base_title(&first.title),
            &recording_base_title(&second.title),
        ) < 0.88
    {
        return false;
    }
    if recording_versions(
        &first.title,
        first.album.as_deref(),
        first.artist.as_deref().unwrap_or_default(),
    ) != recording_versions(
        &second.title,
        second.album.as_deref(),
        second.artist.as_deref().unwrap_or_default(),
    ) {
        return false;
    }
    if first_eval.evidence.artist < 0.78 || second_eval.evidence.artist < 0.78 {
        return false;
    }
    match (first.duration, second.duration) {
        (Some(a), Some(b)) => a.abs_diff(b) <= 4,
        _ => {
            first_eval.evidence.album.is_some_and(|a| a >= 0.95)
                && second_eval.evidence.album.is_some_and(|a| a >= 0.95)
        }
    }
}

pub fn rank_candidates(
    track: &TrackIdentity,
    candidates: &[MatchCandidate],
    exact_length: bool,
) -> Vec<CandidateEvaluation> {
    let mut evaluated: Vec<(usize, CandidateEvaluation)> = candidates
        .iter()
        .enumerate()
        .map(|(i, c)| (i, evaluate_candidate(track, c, exact_length)))
        .filter(|(_, e)| e.accepted)
        .collect();
    evaluated.sort_by(|(ia, a), (ib, b)| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| ia.cmp(ib))
    });
    evaluated.into_iter().map(|(_, e)| e).collect()
}

pub fn confident_match(
    track: &TrackIdentity,
    candidates: &[MatchCandidate],
    exact_length: bool,
) -> Option<CandidateEvaluation> {
    let ranked = rank_candidates(track, candidates, exact_length);
    let best = ranked.first()?;
    let runner_up = ranked.get(1);

    let min_score = if best.candidate.odesli_linked && best.candidate.result_type == "song" {
        80.0
    } else if best.candidate.result_type == "song" {
        82.0
    } else {
        84.0
    };

    if best.score < min_score
        || (best.evidence.title < 0.82 && !best.evidence.isrc_match && !best.evidence.odesli_linked)
    {
        return None;
    }
    if best.evidence.isrc_match || best.evidence.odesli_linked {
        return Some(best.clone());
    }
    let structured_or_owned = best.candidate.result_type == "song"
        || authoritative_owner(track, &best.candidate)
        || (best.candidate.result_type == "video"
            && best
                .candidate
                .uploader
                .as_deref()
                .map(is_known_music_label)
                .unwrap_or(false)
            && best.evidence.artist >= 0.85);
    if !structured_or_owned && runner_up.is_none() {
        return None;
    }
    match runner_up {
        None => Some(best.clone()),
        Some(second) => {
            if best.score - second.score >= 2.5
                || same_recording(track, &best.candidate, &second.candidate, exact_length)
                || (best.candidate.result_type == "song" && second.candidate.result_type != "song")
            {
                Some(best.clone())
            } else {
                None
            }
        }
    }
}

fn corroborated_match(
    track: &TrackIdentity,
    candidates: &[MatchCandidate],
    exact_length: bool,
) -> Option<CandidateEvaluation> {
    let ranked = rank_candidates(track, candidates, exact_length);
    let best = ranked.first()?;
    if best.evidence.title < 0.94
        || best.evidence.artist < 0.82
        || !best.evidence.duration_diff.is_some_and(|d| d <= 5)
        || best.score < 78.0
    {
        return None;
    }
    if let Some(second) = ranked.get(1) {
        if best.score - second.score < 2.5
            && !same_recording(track, &best.candidate, &second.candidate, exact_length)
        {
            return None;
        }
    }
    Some(best.clone())
}

pub fn build_track_identity(sp: &SpotifyTrackItem) -> TrackIdentity {
    let track_id = sp.uri.rsplit(':').next().unwrap_or("").trim().to_string();
    let separated = sp.artist.replace(['\u{3001}', '\u{ff0c}'], ", ");
    let mut artists: Vec<String> = split_artists(&separated)
        .into_iter()
        .map(str::to_string)
        .collect();
    let (feats, _) = extract_feat_segments(&sp.title);
    for (_, credit) in feats {
        for part in split_artists(&credit) {
            if !artists
                .iter()
                .any(|existing| normalize(existing) == normalize(part))
            {
                artists.push(part.to_string());
            }
        }
    }
    let primary_artist = artists.first().cloned().unwrap_or_default();
    let duration = if sp.duration_ms > 0 {
        Some((sp.duration_ms + 500) / 1000)
    } else {
        None
    };
    TrackIdentity {
        track_id,
        title: sp.title.clone(),
        artist: sp.artist.clone(),
        artists,
        primary_artist,
        album: sp.album.clone(),
        duration,
        explicit: if sp.is_explicit { Some(true) } else { None },
        isrc: sp.isrc.clone(),
    }
}

fn track_to_candidate(t: &Track, odesli_linked: bool) -> MatchCandidate {
    let artists: Vec<String> = split_artists(&t.artist)
        .into_iter()
        .map(str::to_string)
        .collect();
    let dur_ms = t
        .duration_ms
        .or_else(|| t.duration_text.as_deref().and_then(parse_duration_ms));
    let duration = dur_ms.filter(|&d| d > 0).map(|d| (d + 500) / 1000);
    let result_type = if t.is_video || t.queue_source.as_deref() == Some("video") {
        if t.album_id.is_some() {
            "video"
        } else {
            "generic-video"
        }
    } else {
        "song"
    };
    MatchCandidate {
        video_id: t.id.clone(),
        result_type: result_type.to_string(),
        title: t.title.clone(),
        artists,
        artist: Some(t.artist.clone()).filter(|s| !s.trim().is_empty()),
        uploader: Some(t.artist.clone()).filter(|s| !s.trim().is_empty()),
        album: t.album_name.clone(),
        duration,
        explicit: if t.is_explicit { Some(true) } else { None },
        isrc: None,
        verified: result_type == "song",
        odesli_linked,
    }
}

fn format_mm_ss(sec: u64) -> String {
    let mins = sec / 60;
    let rem = sec % 60;
    format!("{mins}:{rem:02}")
}

fn finalized_track(
    sp: &SpotifyTrackItem,
    cand: &MatchCandidate,
    existing: Option<&Track>,
) -> Track {
    if let Some(t) = existing {
        let mut cloned = t.clone();
        if (cloned.artist.trim().is_empty() || is_placeholder_artist(&normalize(&cloned.artist)))
            && !sp.artist.trim().is_empty()
        {
            cloned.artist = sp.artist.clone();
            cloned.artist_id = None;
        }
        if cloned.duration_ms.unwrap_or(0) == 0 && sp.duration_ms > 0 {
            cloned.duration_ms = Some(sp.duration_ms);
            cloned.duration_text = Some(format_mm_ss((sp.duration_ms + 500) / 1000));
        }
        return cloned;
    }

    let dur_ms = cand.duration.map(|s| s * 1000).or(if sp.duration_ms > 0 {
        Some(sp.duration_ms)
    } else {
        None
    });
    let dur_text = dur_ms.map(|ms| format_mm_ss((ms + 500) / 1000));
    let artist = if sp.artist.trim().is_empty() {
        cand.artist.clone().unwrap_or_default()
    } else {
        sp.artist.clone()
    };
    let is_video = cand.result_type != "song";
    Track {
        id: cand.video_id.clone(),
        title: sp.title.clone(),
        artist,
        artist_id: None,
        album_name: cand.album.clone().or_else(|| sp.album.clone()),
        album_id: None,
        duration_ms: dur_ms,
        duration_text: dur_text,
        thumbnail_url: Some(format!(
            "https://i.ytimg.com/vi/{}/hqdefault.jpg",
            cand.video_id
        )),
        is_explicit: sp.is_explicit || cand.explicit == Some(true),
        queue_source: Some(if is_video { "video" } else { "song" }.to_string()),
        is_video,
    }
}

async fn lookup_odesli_candidates(
    http: &reqwest::Client,
    spotify_track_id: &str,
) -> Vec<MatchCandidate> {
    if spotify_track_id.len() < 10 {
        return Vec::new();
    }
    let sp_url = format!("https://open.spotify.com/track/{spotify_track_id}");
    let Ok(url) = reqwest::Url::parse_with_params(
        "https://api.song.link/v1-alpha.1/links",
        &[("url", sp_url.as_str())],
    ) else {
        return Vec::new();
    };
    let Ok(resp) = http
        .get(url)
        .timeout(Duration::from_secs(4))
        .header("User-Agent", crate::USER_AGENT)
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(payload) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(entities) = payload.get("entitiesByUniqueId").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (platform_key, result_type) in [("youtubeMusic", "song"), ("youtube", "video")] {
        let Some(uid) = payload
            .pointer(&format!("/linksByPlatform/{platform_key}/entityUniqueId"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let Some(entity) = entities.get(uid) else {
            continue;
        };
        let Some(video_id) = entity.get("id").and_then(Value::as_str) else {
            continue;
        };
        if video_id.len() != 11 {
            continue;
        }
        let Some(title) = entity
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
        else {
            continue;
        };
        let artist_name = entity
            .get("artistName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let artists: Vec<String> = match &artist_name {
            Some(a) => split_artists(a).into_iter().map(str::to_string).collect(),
            None => continue,
        };
        out.push(MatchCandidate {
            video_id: video_id.to_string(),
            result_type: result_type.to_string(),
            title,
            artists,
            artist: artist_name.clone(),
            uploader: artist_name,
            album: None,
            duration: None,
            explicit: None,
            isrc: None,
            verified: result_type == "song",
            odesli_linked: true,
        });
    }
    out
}

pub fn pick_best_ytm_spotify_match(
    sp: &SpotifyTrackItem,
    candidates: &[Track],
    exact_length: bool,
) -> Option<Track> {
    let identity = build_track_identity(sp);
    let cand_vec: Vec<MatchCandidate> = candidates
        .iter()
        .map(|t| track_to_candidate(t, false))
        .collect();
    if let Some(best) = confident_match(&identity, &cand_vec, exact_length) {
        let existing = candidates.iter().find(|t| t.id == best.candidate.video_id);
        return Some(finalized_track(sp, &best.candidate, existing));
    }
    let best = corroborated_match(&identity, &cand_vec, exact_length)?;
    let existing = candidates.iter().find(|t| t.id == best.candidate.video_id);
    Some(finalized_track(sp, &best.candidate, existing))
}

pub async fn resolve_spotify_track_on_ytm(
    ytm: &YtmClient,
    sp: &SpotifyTrackItem,
    exact_length: bool,
) -> Option<Track> {
    let identity = build_track_identity(sp);
    let clean_title = clean_search_title(&sp.title);
    if clean_title.trim().is_empty() {
        return None;
    }

    let q_all = if identity.artists.is_empty() {
        clean_title.clone()
    } else {
        format!("{} - {}", identity.artists.join(", "), clean_title)
    };
    let q_title_artist = if identity.primary_artist.is_empty() {
        clean_title.clone()
    } else {
        format!("{clean_title} {}", identity.primary_artist)
    };

    // Stage 1: parallel YTM Songs + Odesli cross-platform verification
    let (odesli_res, ytm_all, ytm_title_artist) = tokio::join!(
        lookup_odesli_candidates(&ytm.http, &identity.track_id),
        ytm.search_songs(&q_all, None),
        async {
            if q_title_artist.eq_ignore_ascii_case(&q_all) {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_title_artist, None).await
            }
        }
    );

    let odesli_ids: HashSet<String> = odesli_res.iter().map(|c| c.video_id.clone()).collect();
    let mut track_by_id: HashMap<String, Track> = HashMap::new();
    let mut pool: Vec<MatchCandidate> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for batch in [
        ytm_all.unwrap_or_default(),
        ytm_title_artist.unwrap_or_default(),
    ] {
        for t in batch {
            let odesli = odesli_ids.contains(&t.id);
            if seen_ids.insert(t.id.clone()) {
                pool.push(track_to_candidate(&t, odesli));
            }
            track_by_id.entry(t.id.clone()).or_insert(t);
        }
    }
    for c in odesli_res {
        if seen_ids.insert(c.video_id.clone()) {
            pool.push(c);
        }
    }

    if let Some(best) = confident_match(&identity, &pool, exact_length) {
        let existing = track_by_id.get(&best.candidate.video_id);
        return Some(finalized_track(sp, &best.candidate, existing));
    }

    // Stage 2: transliterated ASCII, primary artist only, feature-stripped, and YTM Video fallback
    let q_primary = if identity.artists.len() > 1 && !identity.primary_artist.is_empty() {
        format!("{} - {clean_title}", identity.primary_artist)
    } else {
        String::new()
    };
    let ascii_title = transliterate_ascii(&clean_title);
    let ascii_artist = transliterate_ascii(&identity.primary_artist);
    let q_ascii = format!("{ascii_title} {ascii_artist}").trim().to_string();
    let plain_title = feature_agnostic_title(&clean_title);
    let q_plain = if !plain_title.eq_ignore_ascii_case(&clean_title) && !plain_title.is_empty() {
        if identity.primary_artist.is_empty() {
            plain_title
        } else {
            format!("{plain_title} {}", identity.primary_artist)
        }
    } else {
        String::new()
    };

    let (ytm_primary, ytm_ascii, ytm_plain, ytm_videos) = tokio::join!(
        async {
            if q_primary.is_empty() {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_primary, None).await
            }
        },
        async {
            if q_ascii.is_empty() || q_ascii.eq_ignore_ascii_case(&q_title_artist) {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_ascii, None).await
            }
        },
        async {
            if q_plain.is_empty() {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_plain, None).await
            }
        },
        ytm.search_tracks_with_params(&q_all, SEARCH_PARAMS_VIDEOS, None)
    );

    for batch in [
        ytm_primary.unwrap_or_default(),
        ytm_ascii.unwrap_or_default(),
        ytm_plain.unwrap_or_default(),
        ytm_videos.unwrap_or_default(),
    ] {
        for t in batch {
            let odesli = odesli_ids.contains(&t.id);
            if seen_ids.insert(t.id.clone()) {
                pool.push(track_to_candidate(&t, odesli));
            }
            track_by_id.entry(t.id.clone()).or_insert(t);
        }
    }

    if let Some(best) = confident_match(&identity, &pool, exact_length) {
        let existing = track_by_id.get(&best.candidate.video_id);
        return Some(finalized_track(sp, &best.candidate, existing));
    }

    // Some releases are indexed only under their album, localized title, or punctuation-free credit.
    let album_query = identity
        .album
        .as_deref()
        .map(|album| format!("{clean_title} {album} {}", identity.primary_artist));
    let normalized_query = format!("{} {}", normalize(&clean_title), identity.primary_artist);
    let mut searched: HashSet<String> = [&q_all, &q_title_artist, &q_primary, &q_ascii, &q_plain]
        .into_iter()
        .filter(|query| !query.is_empty())
        .map(|query| query.to_lowercase())
        .collect();
    let extra_queries: Vec<String> = [
        album_query,
        Some(normalized_query),
        Some(clean_title.clone()),
    ]
    .into_iter()
    .flatten()
    .filter(|query| searched.insert(query.to_lowercase()))
    .collect();
    for query in extra_queries {
        if let Ok(tracks) = ytm.search_songs(&query, None).await {
            for track in tracks {
                if seen_ids.insert(track.id.clone()) {
                    pool.push(track_to_candidate(&track, odesli_ids.contains(&track.id)));
                    track_by_id.insert(track.id.clone(), track);
                }
            }
        }
        if let Some(best) = confident_match(&identity, &pool, exact_length) {
            return Some(finalized_track(
                sp,
                &best.candidate,
                track_by_id.get(&best.candidate.video_id),
            ));
        }
    }

    let base_video_query = format!(
        "{} {}",
        recording_base_title(&sp.title),
        identity.primary_artist
    );
    let album_video_query = identity
        .album
        .as_deref()
        .map(|album| format!("{} {}", album, identity.primary_artist));
    let mut video_queries = HashSet::from([q_all.to_lowercase()]);
    for query in [
        Some(format!("{clean_title} {}", identity.primary_artist)),
        Some(base_video_query),
        album_video_query,
    ]
    .into_iter()
    .flatten()
    .filter(|query| video_queries.insert(query.to_lowercase()))
    {
        if let Ok(tracks) = ytm
            .search_tracks_with_params(&query, SEARCH_PARAMS_VIDEOS, None)
            .await
        {
            for track in tracks {
                if seen_ids.insert(track.id.clone()) {
                    pool.push(track_to_candidate(&track, odesli_ids.contains(&track.id)));
                    track_by_id.insert(track.id.clone(), track);
                }
            }
        }
        if let Some(best) = confident_match(&identity, &pool, exact_length) {
            return Some(finalized_track(
                sp,
                &best.candidate,
                track_by_id.get(&best.candidate.video_id),
            ));
        }
    }

    // Search the release itself when a soundtrack or alternate edition is absent from song search.
    if let Some(album) = identity
        .album
        .as_deref()
        .filter(|album| !album.trim().is_empty())
    {
        let album_query = format!("{album} {}", identity.primary_artist);
        if let Ok(releases) = ytm
            .search_shelf(&album_query, "EgWKAQIYAWoMEAMQBBAJEAoQBRAV", None)
            .await
        {
            for release in releases
                .into_iter()
                .filter(|release| text_similarity(album, &release.title) >= 0.93)
                .take(2)
            {
                if let Some(browse_id) = release.browse_id.as_deref() {
                    if let Ok(page) = ytm
                        .browse_with_params(browse_id, release.params.as_deref(), None)
                        .await
                    {
                        for track in page.tracks {
                            if seen_ids.insert(track.id.clone()) {
                                pool.push(track_to_candidate(
                                    &track,
                                    odesli_ids.contains(&track.id),
                                ));
                                track_by_id.insert(track.id.clone(), track);
                            }
                        }
                    }
                }
            }
        }
        if let Some(best) = confident_match(&identity, &pool, exact_length) {
            return Some(finalized_track(
                sp,
                &best.candidate,
                track_by_id.get(&best.candidate.video_id),
            ));
        }
    }

    let best = corroborated_match(&identity, &pool, exact_length)?;
    let existing = track_by_id.get(&best.candidate.video_id);
    Some(finalized_track(sp, &best.candidate, existing))
}

#[cfg(test)]
mod spotify_precision_tests {
    use super::*;

    fn source(title: &str, artist: &str, album: &str, seconds: u64) -> TrackIdentity {
        build_track_identity(&SpotifyTrackItem {
            title: title.into(),
            artist: artist.into(),
            album: Some(album.into()),
            duration_ms: seconds * 1000,
            uri: "spotify:track:fixture".into(),
            isrc: None,
            is_explicit: false,
        })
    }

    fn song(title: &str, artist: &str, album: &str, seconds: u64) -> MatchCandidate {
        MatchCandidate {
            video_id: format!("fixture-{seconds}"),
            result_type: "song".into(),
            title: title.into(),
            artist: Some(artist.into()),
            artists: split_artists(artist)
                .into_iter()
                .map(str::to_owned)
                .collect(),
            uploader: Some(artist.into()),
            album: Some(album.into()),
            duration: Some(seconds),
            explicit: None,
            isrc: None,
            verified: true,
            odesli_linked: false,
        }
    }

    #[test]
    fn track_edition_overrides_conflicting_compilation_title() {
        let expected = source(
            "Astronomia - Minecraft Noteblock - Slowed + Reverb",
            "Abtmelody",
            "Astronomia - Minecraft Noteblock (Slowed + Reverb)",
            232,
        );
        let correct = song(
            "Astronomia - Minecraft Noteblock (Slowed + Reverb)",
            "Abtmelody",
            "Astronomia - Minecraft Noteblock (Sped Up)",
            232,
        );
        let wrong = song(
            "Astronomia - Minecraft Noteblock (Sped Up)",
            "Abtmelody",
            "Astronomia - Minecraft Noteblock (Slowed + Reverb)",
            232,
        );
        assert!(confident_match(&expected, &[correct], false).is_some());
        assert!(!evaluate_candidate(&expected, &wrong, false).accepted);
    }

    #[test]
    fn anniversary_mix_can_be_identified_by_release_metadata() {
        let expected = source(
            "Nerves - Anniversary Mix",
            "atsuover, Rageminer",
            "Friday Night Funkin': HAZY RIVER",
            115,
        );
        let correct = song(
            "Nerves",
            "atsuover, Rageminer",
            "HAZY RIVER (Anniversary Mix)",
            115,
        );
        let original = song("Nerves", "atsuover, Rageminer", "HAZY RIVER", 115);
        assert!(confident_match(&expected, &[correct], false).is_some());
        assert!(!evaluate_candidate(&expected, &original, false).accepted);
    }

    #[test]
    fn exact_single_title_and_duration_do_not_override_wrong_artist() {
        let expected = source("Rendezvous", "Kanaria", "Rendezvous", 132);
        let wrong = song("Rendezvous", "Shakurso", "Rendezvous", 134);
        assert!(confident_match(&expected, &[wrong.clone()], false).is_none());
        assert!(corroborated_match(&expected, &[wrong], false).is_none());
    }

    #[test]
    fn exact_title_does_not_override_incompatible_recording_length() {
        let expected = source(
            "Anthem of a Quirky Hipster",
            "Rex Banner",
            "Anthem of a Quirky Hipster",
            90,
        );
        let shorter = song(
            "Anthem of a Quirky Hipster",
            "Rex Banner",
            "Millennial Uplifting Bangers",
            62,
        );
        assert!(!evaluate_candidate(&expected, &shorter, false).accepted);
        let expected = source(
            "Stereo Love",
            "Edward Maya, Vika Jigulina",
            "Stereo Love",
            249,
        );
        let long = song(
            "Stereo Love",
            "Edward Maya, Vika Jigulina",
            "The Stereo Love Show",
            321,
        );
        assert!(!evaluate_candidate(&expected, &long, false).accepted);
    }

    #[test]
    fn shortened_soundtrack_part_is_not_substituted() {
        let expected = source(
            "The Saga of Tanya the Evil Main Theme I",
            "Composer",
            "Original Soundtrack",
            107,
        );
        let wrong = song(
            "The Saga of Tanya the Evil Main Theme",
            "Composer",
            "Original Soundtrack",
            107,
        );
        assert!(!evaluate_candidate(&expected, &wrong, false).accepted);
    }

    #[test]
    fn punctuation_and_edition_title_normalization() {
        assert_eq!(text_similarity("Bhaag D.K. Bose", "Bhaag DK Bose"), 1.0);
        assert_eq!(clean_search_title("|BONKERS|"), "BONKERS");
        let expected = source(
            "Bhaag D.K. Bose, Aandhi Aayi",
            "Ram Sampath",
            "Delhi Belly",
            241,
        );
        let correct = song(
            "Bhaag DK Bose Aandhi Aayi",
            "Ram Sampath",
            "Delhi Belly",
            241,
        );
        let wrong = song(
            "Bhaag DK Bose (Cover)",
            "Another Performer",
            "Delhi Belly",
            241,
        );
        assert!(confident_match(&expected, &[correct, wrong], false).is_some());
    }

    #[test]
    fn acoustic_credit_can_omit_cover_but_never_use_original_performer() {
        let expected = source(
            "Song (Acoustic Cover)",
            "Cover Artist",
            "Acoustic Covers",
            130,
        );
        let correct = song("Song (Acoustic)", "Cover Artist", "Acoustic Covers", 130);
        let wrong = song("Song (Acoustic)", "Original Singer", "Acoustic Covers", 130);
        assert!(confident_match(&expected, &[correct], false).is_some());
        assert!(!evaluate_candidate(&expected, &wrong, false).accepted);
    }

    #[test]
    fn exact_soundtrack_context_recovers_original_upload_but_rejects_gameplay() {
        let expected = source(
            "Headache - Anniversary Mix",
            "atsuover, Rageminer",
            "Friday Night Funkin': HAZY RIVER",
            108,
        );
        let mut upload = song(
            "Headache (New/Anniversary Mix) - Hazy River OST",
            "Yummer",
            "",
            110,
        );
        upload.result_type = "generic-video".into();
        upload.album = None;
        assert!(corroborated_match(&expected, &[upload.clone()], false).is_some());
        upload.title = "Headache (Anniversary Mix) Hazy River FC".into();
        assert!(corroborated_match(&expected, &[upload], false).is_none());
        let expected = source(
            "Hazy River (Title Music)",
            "atsuover",
            "Friday Night Funkin': HAZY RIVER",
            57,
        );
        let mut upload = song(
            "Friday night funkin hazy river OST - title music",
            "Charisma Entertainer",
            "",
            58,
        );
        upload.result_type = "generic-video".into();
        upload.album = None;
        assert!(corroborated_match(&expected, &[upload], false).is_some());
    }

    #[test]
    fn audio_effect_artist_does_not_match_standard_recording() {
        let expected = source("Stereo Love", "8D Tunes", "Stereo Love", 249);
        let standard = song(
            "Stereo Love",
            "Edward Maya, Vika Jigulina",
            "Stereo Love",
            249,
        );
        assert!(!evaluate_candidate(&expected, &standard, false).accepted);
        let tagged = song("Stereo Love (8D Audio)", "8D Tunes", "Stereo Love", 249);
        assert!(confident_match(&expected, &[tagged], false).is_some());
    }
}
