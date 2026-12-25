use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album_name: Option<String>,
    pub album_id: Option<String>,
    pub duration_ms: Option<u64>,
    pub duration_text: Option<String>,
    pub thumbnail_url: Option<String>,
    pub is_explicit: bool,
    pub queue_source: Option<String>,
    #[serde(default)]
    pub is_video: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfItem {
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub video_id: Option<String>,
    pub browse_id: Option<String>,
    pub is_explicit: bool,
    #[serde(default)]
    pub params: Option<String>,
    #[serde(default)]
    pub playlist_id: Option<String>,
    #[serde(default)]
    pub is_artist: bool,
    #[serde(default)]
    pub is_video: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseChip {
    pub label: String,
    pub browse_id: String,
    #[serde(default)]
    pub params: Option<String>,
    #[serde(default)]
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodGenreItem {
    pub label: String,
    pub browse_id: String,
    #[serde(default)]
    pub params: Option<String>,
    #[serde(default)]
    pub color_stripe: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelOption {
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub page_id: Option<String>,
    pub data_sync_id: Option<String>,
    pub auth_user: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub words: Vec<LyricWord>,
    pub word_synced: bool,
}

impl LyricLine {
    pub fn display_text(&self) -> String {
        if self.words.is_empty() {
            self.text.clone()
        } else {
            self.words.iter().map(|w| w.text.as_str()).collect()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioQuality {
    pub source: String,
    pub detail: String,
    pub sample_rate_hz: u32,
    pub bit_depth: Option<u8>,
    pub lossless: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricsBundle {
    pub synced_lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
    pub source: String,
    pub instrumental: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedStream {
    pub video_id: String,
    pub url: String,
    pub mime_type: String,
    pub bitrate_kbps: u32,
    pub user_agent: String,
    pub source_label: String,
    pub lossless: bool,
    #[serde(default)]
    pub loudness_db: Option<f64>,
    #[serde(default)]
    pub duration_sec: Option<u32>,
    #[serde(default)]
    pub sample_rate_hz: Option<u32>,
    #[serde(default)]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchBundle {
    pub songs: Vec<Track>,
    #[serde(default)]
    pub videos: Vec<Track>,
    pub albums: Vec<ShelfItem>,
    pub artists: Vec<ShelfItem>,
    pub playlists: Vec<ShelfItem>,
    #[serde(default)]
    pub top_track: Option<Track>,
    #[serde(default)]
    pub top_item: Option<ShelfItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkipSegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_duration_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadedTrack {
    pub track: Track,
    pub file_path: String,
    pub size_bytes: u64,
    pub format_label: String,
    pub downloaded_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalFolderEntry {
    pub path: String,
    pub added_at_ms: i64,
    pub last_scan_ms: i64,
    pub track_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalTrackEntry {
    pub track: Track,
    pub folder_path: String,
    pub file_path: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
    pub format_label: String,
    pub mime_type: String,
    pub track_number: u32,
    pub replaygain_db: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayTrackCount {
    pub track: Track,
    pub play_count: usize,
    pub total_heard_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayArtistCount {
    pub artist: String,
    pub artist_id: Option<String>,
    pub play_count: usize,
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub total_heard_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayAlbumCount {
    pub title: String,
    pub album_id: Option<String>,
    pub artist: String,
    pub thumbnail_url: Option<String>,
    pub play_count: usize,
    #[serde(default)]
    pub total_heard_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayListeningHabits {
    pub first_listens: usize,
    pub repeat_plays: usize,
    pub timed_plays: usize,
    pub finished_plays: usize,
    pub skipped_plays: usize,
    pub weekend_plays: usize,
    pub top_artist_plays: usize,
    pub sessions: usize,
    pub measured_listening_ms: i64,
    #[serde(default)]
    pub new_artists: Option<usize>,
    #[serde(default)]
    pub known_artists: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayWeightShift {
    pub feature: String,
    pub change_percent: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayEngineInsight {
    pub learned_plays: u32,
    pub discovery_percent: u32,
    pub new_artist_completion_percent: u32,
    pub known_artist_completion_percent: u32,
    pub analyzed_songs: usize,
    pub weight_shifts: Vec<ReplayWeightShift>,
    pub sound_energy_percent: Option<u32>,
    pub sound_bpm: Option<u32>,
    pub sound_minor_percent: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayStats {
    pub total_plays: usize,
    pub unique_tracks: usize,
    pub unique_artists: usize,
    pub active_days: usize,
    pub longest_streak_days: usize,
    pub total_heard_ms: i64,
    pub hour_buckets: Vec<u32>,
    #[serde(default)]
    pub hour_heard_ms: Vec<i64>,
    #[serde(default)]
    pub weekday_heard_ms: Vec<i64>,
    #[serde(default)]
    pub daily_heard_ms: std::collections::BTreeMap<String, i64>,
    #[serde(default)]
    pub unique_albums: usize,
    pub top_tracks: Vec<ReplayTrackCount>,
    pub top_artists: Vec<ReplayArtistCount>,
    pub top_albums: Vec<ReplayAlbumCount>,
    #[serde(default)]
    pub habits: ReplayListeningHabits,
    #[serde(default)]
    pub engine: Option<ReplayEngineInsight>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioStation {
    pub id: String,
    pub name: String,
    pub country: String,
    pub tags: String,
    pub stream_url: String,
    pub favicon: Option<String>,
    pub bitrate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongBio {
    pub source: String,
    pub summary: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountProfile {
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotifyMix {
    pub id: String,
    pub title: String,
    pub description: String,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PodcastShow {
    pub browse_id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    pub thumbnail_url: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PodcastEpisode {
    pub video_id: String,
    pub title: String,
    pub show_title: String,
    pub show_browse_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub description: Option<String>,
    pub published: Option<String>,
    pub duration_text: Option<String>,
    #[serde(default)]
    pub played_percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PodcastShowPage {
    pub show: PodcastShow,
    pub episodes: Vec<PodcastEpisode>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongComment {
    pub id: String,
    pub author: String,
    pub avatar_url: Option<String>,
    pub text: String,
    pub published: Option<String>,
    pub likes: Option<String>,
    pub replies: Option<String>,
    #[serde(default)]
    pub by_creator: bool,
    #[serde(default)]
    pub mine: bool,
    pub likes_with_mine: Option<String>,
    #[serde(default)]
    pub liked: bool,
    pub like_action: Option<String>,
    pub unlike_action: Option<String>,
    pub reply_params: Option<String>,
    pub delete_action: Option<String>,
    pub replies_token: Option<String>,
    #[serde(default)]
    pub is_reply: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentPage {
    pub comments: Vec<SongComment>,
    pub next: Option<String>,
    pub create_params: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentThread {
    pub video_id: String,
    pub first_token: Option<String>,
    pub turned_off: bool,
    pub from_video: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsonicServerConfig {
    pub url: String,
    pub user: String,
    pub token: String,
    pub salt: String,
    pub server_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsonicAlbum {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub cover: Option<String>,
    pub song_count: u32,
    pub year: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsonicArtist {
    pub id: String,
    pub name: String,
    pub cover: Option<String>,
    pub album_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsonicPlaylist {
    pub id: String,
    pub name: String,
    pub song_count: u32,
    pub cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsonicSearchResults {
    pub artists: Vec<SubsonicArtist>,
    pub albums: Vec<SubsonicAlbum>,
    pub songs: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowedArtist {
    pub browse_id: String,
    pub name: String,
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub known_release_ids: Vec<String>,
    pub followed_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistReleaseAlert {
    pub artist_browse_id: String,
    pub artist_name: String,
    pub item: ShelfItem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudiobookItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub runtime: Option<String>,
    pub cover_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudiobookChapter {
    pub id: String,
    pub number: u32,
    pub title: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudiobookPage {
    pub book: AudiobookItem,
    pub description: Option<String>,
    pub chapters: Vec<AudiobookChapter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhonePairingOffer {
    pub link: String,
    pub host: String,
    pub port: u16,
    pub expires_in_sec: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistSegment<'a> {
    pub name: &'a str,
    pub separator_after: &'a str,
}

/// Splits an artist attribution string on `", "` (plus trailing spaces) and `" & "` while
/// preserving exact delimiters so the launcher UI can render inline clickable artist spans.
pub fn split_artist_segments(artist: &str) -> Vec<ArtistSegment<'_>> {
    if artist.trim().is_empty() {
        return Vec::new();
    }
    let bytes = artist.as_bytes();
    let mut result: Vec<ArtistSegment<'_>> = Vec::new();
    let mut cursor = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        let sep_len = if bytes[i] == b',' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_whitespace() {
            let mut end = i + 1;
            while end < bytes.len() && bytes[end].is_ascii_whitespace() {
                end += 1;
            }
            Some(end - i)
        } else if i + 2 < bytes.len()
            && bytes[i].is_ascii_whitespace()
            && bytes[i + 1] == b'&'
            && bytes[i + 2].is_ascii_whitespace()
        {
            let mut start = i;
            while start > cursor && bytes[start - 1].is_ascii_whitespace() {
                start -= 1;
            }
            let mut end = i + 2;
            while end < bytes.len() && bytes[end].is_ascii_whitespace() {
                end += 1;
            }
            if start < i {
                i = start;
            }
            Some(end - i)
        } else {
            None
        };

        if let Some(len) = sep_len {
            let part = artist[cursor..i].trim();
            let sep = &artist[i..i + len];
            if !part.is_empty() {
                result.push(ArtistSegment {
                    name: part,
                    separator_after: sep,
                });
            }
            cursor = i + len;
            i = cursor;
        } else {
            i += 1;
        }
    }

    let tail = artist[cursor..].trim();
    if !tail.is_empty() {
        result.push(ArtistSegment {
            name: tail,
            separator_after: "",
        });
    } else if let Some(last) = result.last_mut() {
        last.separator_after = "";
    }
    result
}

/// Parses `"M:SS"`, `"MM:SS"`, or `"H:MM:SS"` duration strings into milliseconds.
pub fn parse_duration_ms(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    if parts[1..].iter().any(|p| p.len() != 2 || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    if parts[0].is_empty() || !parts[0].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let secs: u64 = match parts.as_slice() {
        [m, s] => m.parse::<u64>().ok()? * 60 + s.parse::<u64>().ok()?,
        [h, m, s] => {
            h.parse::<u64>().ok()? * 3600 + m.parse::<u64>().ok()? * 60 + s.parse::<u64>().ok()?
        }
        _ => return None,
    };
    (secs > 0).then_some(secs * 1000)
}

/// Formats seconds into compact `"M:SS"` or `"H:MM:SS"`.
pub fn format_duration_sec(total_sec: u32) -> String {
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Returns distinct trimmed artist names in attribution order.
pub fn split_artists(artist: &str) -> Vec<&str> {
    let mut seen = HashSet::new();
    split_artist_segments(artist)
        .into_iter()
        .map(|s| s.name)
        .filter(|name| seen.insert(*name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_single_multi_and_mixed_artists() {
        assert!(split_artists("   ").is_empty());
        assert_eq!(split_artists("Pritam"), vec!["Pritam"]);
        assert_eq!(
            split_artists("Unknown Brain, Chris Linton"),
            vec!["Unknown Brain", "Chris Linton"]
        );
        assert_eq!(
            split_artists("Pritam, Arijit Singh & Nikhita Gandhi"),
            vec!["Pritam", "Arijit Singh", "Nikhita Gandhi"]
        );
        assert_eq!(
            split_artists("Arijit Singh, Arijit Singh & Shreya Ghoshal"),
            vec!["Arijit Singh", "Shreya Ghoshal"]
        );

        let segments = split_artist_segments("Unknown Brain, Chris Linton & K-391");
        assert_eq!(
            segments,
            vec![
                ArtistSegment { name: "Unknown Brain", separator_after: ", " },
                ArtistSegment { name: "Chris Linton", separator_after: " & " },
                ArtistSegment { name: "K-391", separator_after: "" },
            ]
        );
    }

    #[test]
    fn preserves_word_synced_syllables() {
        let line = LyricLine {
            start_ms: 0,
            end_ms: 3000,
            text: "Beautiful night".to_string(),
            words: vec![
                LyricWord { text: "Beau".into(), start_ms: 0, end_ms: 500 },
                LyricWord { text: "tiful ".into(), start_ms: 500, end_ms: 1500 },
                LyricWord { text: "night".into(), start_ms: 1500, end_ms: 3000 },
            ],
            word_synced: true,
        };
        assert_eq!(line.display_text(), "Beautiful night");
    }

    #[test]
    fn album_match_helpers_match_shared_contract() {
        assert!(album_same_title(
            "Roj Roj Aankhon Tale (From \"Jeeva\")",
            "Roj Roj Aankhon Tale"
        ));
        assert!(album_same_title(
            "Blinding Lights (Official Video)",
            "Blinding Lights"
        ));
        assert!(album_same_title(
            "Tum Hi Ho - Full Song | Aashiqui 2",
            "Tum Hi Ho"
        ));
        assert!(!album_same_title("Tum Hi Ho", "Tum Se Hi"));
        assert_eq!(
            album_bare_title("Roj Roj Aankhon Tale (From \"Jeeva\")"),
            "Roj Roj Aankhon Tale"
        );
        assert_eq!(album_bare_title("(Intro)"), "(Intro)");
        assert_eq!(
            album_from_title("Roj Roj Aankhon Tale (From \"Jeeva\")").as_deref(),
            Some("Jeeva")
        );
        assert_eq!(
            album_from_title("Chaiyya Chaiyya (From Dil Se)").as_deref(),
            Some("Dil Se")
        );
        assert_eq!(
            album_from_title("Song [From the film “Jeeva”]").as_deref(),
            Some("Jeeva")
        );
        assert!(album_from_title("Blinding Lights (Official Video)").is_none());
        assert!(album_shares_artist(
            "Asha Bhosle & R. D. Burman",
            "Asha Bhosle, Rahul Dev Burman"
        ));
        assert!(album_shares_artist(
            "Album • R.D. Burman • 1986",
            "Rahul Dev Burman"
        ));
        assert!(!album_shares_artist(
            "Album • Kishore Kumar • 1980",
            "Asha Bhosle, Rahul Dev Burman"
        ));
    }
}

fn album_strip_brackets(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    for ch in s.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn album_strip_dash_tail(s: &str) -> &str {
    for sep in [" - ", " \u{2013} ", " | "] {
        if let Some(pos) = s.find(sep) {
            return &s[..pos];
        }
    }
    s
}

/// Title stripped of bracketed notes and spaced dash/pipe tails for album lookup.
/// Mirrors `shared/.../AlbumMatch.kt`.
pub fn album_bare_title(title: &str) -> String {
    let stripped = album_strip_brackets(title);
    let trimmed = album_strip_dash_tail(&stripped).trim();
    if trimmed.is_empty() {
        title.trim().to_string()
    } else {
        let mut out = String::with_capacity(trimmed.len());
        let mut prev_ws = false;
        for ch in trimmed.chars() {
            if ch.is_whitespace() {
                if !prev_ws {
                    out.push(' ');
                    prev_ws = true;
                }
            } else {
                out.push(ch);
                prev_ws = false;
            }
        }
        out
    }
}

fn album_norm_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars().flat_map(|c| c.to_lowercase()) {
        if ch.is_alphanumeric() {
            out.push(ch);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

pub fn album_same_title(a: &str, b: &str) -> bool {
    let ka = album_norm_key(&album_bare_title(a));
    !ka.is_empty() && ka == album_norm_key(&album_bare_title(b))
}

/// Extracts the soundtrack/album name from patterns like `Song (From "Film")` or `[From the film 'X']`.
pub fn album_from_title(title: &str) -> Option<String> {
    let bytes = title.char_indices().collect::<Vec<_>>();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i].1;
        if ch == '(' || ch == '[' {
            let close = if ch == '(' { ')' } else { ']' };
            let start = bytes[i].0 + ch.len_utf8();
            if let Some(rel_end) = title[start..].find(close) {
                let inner = title[start..start + rel_end].trim();
                let lower = inner.to_ascii_lowercase();
                if let Some(mut rest) = lower.strip_prefix("from ").map(|_| &inner[5..]) {
                    let rl = rest.trim_start().to_ascii_lowercase();
                    rest = rest.trim_start();
                    if rl.starts_with("the ") {
                        rest = rest[4..].trim_start();
                    }
                    let rl2 = rest.to_ascii_lowercase();
                    for prefix in ["film ", "movie ", "album "] {
                        if rl2.starts_with(prefix) {
                            rest = rest[prefix.len()..].trim_start();
                            break;
                        }
                    }
                    let cleaned = rest
                        .trim_matches(|c: char| matches!(c, '"' | '\u{201c}' | '\u{201d}' | '\'' | '\u{2018}' | '\u{2019}'))
                        .trim();
                    if !cleaned.is_empty() {
                        return Some(cleaned.to_string());
                    }
                }
                i += 1;
                continue;
            }
        }
        i += 1;
    }
    None
}

/// True when two artist lines share at least one surname token (>= 3 chars) from `ours`.
pub fn album_shares_artist(theirs: &str, ours: &str) -> bool {
    let theirs_key = album_norm_key(theirs);
    let words: std::collections::HashSet<&str> = theirs_key.split(' ').filter(|w| !w.is_empty()).collect();
    let mut normalized = ours.to_string();
    for sep in [" feat. ", " ft. ", " and ", " x ", ",", "&"] {
        normalized = normalized.replace(sep, "\n");
    }
    normalized.split('\n').any(|name| {
        let key = album_norm_key(name);
        key.split(' ')
            .last()
            .filter(|w| w.chars().count() >= 3)
            .is_some_and(|surname| words.contains(surname))
    })
}
