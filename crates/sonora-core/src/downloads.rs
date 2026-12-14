//! Shared download rules, Smart Downloads selection, lossless copy policy, and bounded ranged chunk planning.

use serde::{Deserialize, Serialize};
use sonora_model::{parse_duration_ms, DownloadedTrack, Track};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const SMART_MIX_SONGS_KEPT: usize = 15;
pub const SMART_RESERVE_BYTES: u64 = 512 * 1024 * 1024;
pub const SMART_MIN_LIMIT: usize = 10;
pub const SMART_MAX_LIMIT: usize = 500;

pub const LOSSY_CDN_CHUNK_BYTES: u64 = 256 * 1024;
pub const ADDON_RANGED_CHUNK_BYTES: u64 = 2 * 1024 * 1024;
pub const LOSSLESS_MISS_KEEP_MS: i64 = 7 * 24 * 60 * 60 * 1000;
pub const CD_KBPS: u32 = 1411;
pub const YOUTUBE_KBPS: u32 = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadedPlayback {
    File,
    Wifi,
    Online,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadQualityTier {
    DolbyAtmos,
    Dolby,
    HiRes,
    Lossless,
    High,
    Good,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LosslessMiss {
    pub at_ms: i64,
    pub addons_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedDownloadEntry {
    pub track: Track,
    pub state: DownloadState,
    pub smart_download: bool,
    pub bytes: u64,
    pub codec: Option<String>,
    pub bits: Option<u8>,
    pub sample_rate: Option<u32>,
    pub source: Option<String>,
    pub lossless_miss: Option<LosslessMiss>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadState {
    Queued,
    Downloading,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceDownloadRules {
    pub max_kbps: u32,
    pub network_ready: bool,
    pub keep_free_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceDownloadVerdict {
    Go,
    Wait,
    NoSpace,
}

pub fn device_download_verdict(
    rules: Option<&DeviceDownloadRules>,
    free_bytes: u64,
) -> DeviceDownloadVerdict {
    let Some(r) = rules else {
        return DeviceDownloadVerdict::Go;
    };
    if !r.network_ready {
        DeviceDownloadVerdict::Wait
    } else if free_bytes < r.keep_free_bytes {
        DeviceDownloadVerdict::NoSpace
    } else {
        DeviceDownloadVerdict::Go
    }
}

pub fn is_youtube_id(id: &str) -> bool {
    let len_ok = (10..=16).contains(&id.len());
    len_ok
        && !id.starts_with("local_")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadSelection {
    pub wanted: Vec<Track>,
    pub stored: HashSet<String>,
    pub active: HashSet<String>,
    pub complete: HashSet<String>,
}

pub fn download_selection(
    songs: &[Track],
    entries: &HashMap<String, ManagedDownloadEntry>,
) -> DownloadSelection {
    let mut seen = HashSet::new();
    let wanted: Vec<Track> = songs
        .iter()
        .filter(|t| is_youtube_id(&t.id) && seen.insert(t.id.clone()))
        .cloned()
        .collect();
    let mut stored = HashSet::new();
    let mut active = HashSet::new();
    let mut complete = HashSet::new();
    for t in &wanted {
        if let Some(entry) = entries.get(&t.id) {
            stored.insert(t.id.clone());
            match entry.state {
                DownloadState::Queued | DownloadState::Downloading => {
                    active.insert(t.id.clone());
                }
                DownloadState::Done => {
                    complete.insert(t.id.clone());
                }
                DownloadState::Failed => {}
            }
        }
    }
    DownloadSelection {
        wanted,
        stored,
        active,
        complete,
    }
}

/// Round-robin weaves up to `SMART_MIX_SONGS_KEPT` tracks per mix so every mix keeps offline coverage.
pub fn weave_mix_starts(mixes: &[Vec<Track>]) -> Vec<Track> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let capped: Vec<&[Track]> = mixes
        .iter()
        .map(|m| &m[..m.len().min(SMART_MIX_SONGS_KEPT)])
        .collect();
    let max_len = capped.iter().map(|s| s.len()).max().unwrap_or(0);
    for idx in 0..max_len {
        for mix in &capped {
            if let Some(t) = mix.get(idx) {
                if seen.insert(t.id.clone()) {
                    out.push(t.clone());
                }
            }
        }
    }
    out
}

pub fn smart_download_allowed(
    enabled: bool,
    wifi: bool,
    charging: bool,
    battery_percent: i32,
    min_battery: i32,
    free_bytes: u64,
) -> bool {
    enabled
        && wifi
        && (charging || battery_percent >= min_battery.clamp(15, 80))
        && free_bytes >= SMART_RESERVE_BYTES
}

/// Selects smart-download tracks up to clamped `[10, 500]` limit while never overriding manual downloads.
pub fn smart_download_selection(
    candidates: &[Track],
    entries: &HashMap<String, ManagedDownloadEntry>,
    limit: usize,
) -> Vec<Track> {
    let mut seen = HashSet::new();
    let cap = limit.clamp(SMART_MIN_LIMIT, SMART_MAX_LIMIT);
    candidates
        .iter()
        .filter(|t| is_youtube_id(&t.id) && seen.insert(t.id.clone()))
        .filter(|t| {
            entries
                .get(&t.id)
                .map(|e| e.smart_download)
                .unwrap_or(true)
        })
        .take(cap)
        .cloned()
        .collect()
}

pub fn should_try_lossless_download(
    max_kbps: u32,
    requested_lossless: bool,
    preferred_lossless: bool,
) -> bool {
    max_kbps == u32::MAX || requested_lossless || preferred_lossless
}

pub fn infer_codec(file_path: &str, bits: Option<u8>, explicit_codec: Option<&str>) -> Option<String> {
    if let Some(c) = explicit_codec {
        return Some(c.to_lowercase());
    }
    let ext = Path::new(file_path)
        .extension()
        .and_then(|s| s.to_str())?
        .to_lowercase();
    match ext.as_str() {
        "flac" => Some("flac".to_string()),
        "wav" => Some("wav".to_string()),
        "webm" | "opus" | "ogg" => Some("opus".to_string()),
        "mp3" => Some("mp3".to_string()),
        "m4a" | "mp4" => Some(if bits.is_some() { "alac" } else { "aac" }.to_string()),
        _ => None,
    }
}

pub fn is_lossless_codec(codec: Option<&str>) -> bool {
    matches!(
        codec.map(|c| c.to_ascii_lowercase()).as_deref(),
        Some("flac" | "alac" | "wav" | "pcm")
    )
}

pub fn lossless_kbps(bits: Option<u8>, sample_rate: Option<u32>) -> u32 {
    match (bits, sample_rate) {
        (Some(b), Some(sr)) if b > 0 && sr > 0 => ((b as u64) * (sr as u64) * 2 / 1000) as u32,
        _ => CD_KBPS,
    }
}

pub fn file_kbps(entry: &DownloadedTrack, bits: Option<u8>, sample_rate: Option<u32>) -> Option<u32> {
    let codec = infer_codec(&entry.file_path, bits, None);
    if is_lossless_codec(codec.as_deref()) {
        return Some(lossless_kbps(bits, sample_rate));
    }
    let duration_ms = entry
        .track
        .duration_ms
        .or_else(|| entry.track.duration_text.as_deref().and_then(parse_duration_ms))
        .unwrap_or(0);
    if entry.size_bytes > 0 && duration_ms > 0 {
        Some(((entry.size_bytes * 8) / duration_ms) as u32)
    } else {
        None
    }
}

pub fn stream_beats_file(file_kbps_val: Option<u32>, best_stream_kbps: u32) -> bool {
    let Some(fk) = file_kbps_val else {
        return true;
    };
    best_stream_kbps > fk.saturating_mul(13) / 10
}

pub fn plays_downloaded_file(
    choice: DownloadedPlayback,
    online: bool,
    metered: bool,
    only_if_better: bool,
    stream_better: bool,
) -> bool {
    !online
        || (only_if_better && !stream_better)
        || match choice {
            DownloadedPlayback::File => true,
            DownloadedPlayback::Wifi => metered,
            DownloadedPlayback::Online => false,
        }
}

pub fn miss_holds(miss: Option<&LosslessMiss>, now_ms: i64, addons_now: &str) -> bool {
    let Some(m) = miss else {
        return false;
    };
    m.addons_key == addons_now
        && (0..LOSSLESS_MISS_KEEP_MS).contains(&(now_ms.saturating_sub(m.at_ms)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteRange {
    pub start: u64,
    pub end_inclusive: u64,
}

impl ByteRange {
    pub fn len(&self) -> u64 {
        self.end_inclusive.saturating_sub(self.start) + 1
    }

    pub fn is_empty(&self) -> bool {
        self.end_inclusive < self.start
    }

    pub fn http_header(&self) -> String {
        format!("bytes={}-{}", self.start, self.end_inclusive)
    }

    pub fn expected_content_range(&self, total: u64) -> String {
        format!("bytes {}-{}/{}", self.start, self.end_inclusive, total)
    }
}

/// Splits a download of `total_bytes` into bounded HTTP Range slices (`<= 512 KB` for YT CDN).
pub fn build_range_plan(total_bytes: u64, max_chunk_bytes: u64) -> Vec<ByteRange> {
    if total_bytes == 0 {
        return Vec::new();
    }
    let chunk = max_chunk_bytes.max(64 * 1024);
    let mut ranges = Vec::new();
    let mut start = 0u64;
    while start < total_bytes {
        let end_inclusive = (start + chunk).min(total_bytes) - 1;
        ranges.push(ByteRange {
            start,
            end_inclusive,
        });
        start = end_inclusive + 1;
    }
    ranges
}

pub fn parse_content_range_total(header_value: &str) -> Option<u64> {
    let (_, total_str) = header_value.rsplit_once('/')?;
    total_str.trim().parse::<u64>().ok().filter(|&v| v > 0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangedDownloadReport {
    pub bytes_written: u64,
    pub total_expected: Option<u64>,
    pub used_ranged: bool,
}

/// Probes total length via a 1-byte range request and fetches the file in bounded range pieces,
/// falling back cleanly to streaming GET when a server ignores `Range`.
pub async fn download_url_ranged(
    client: &reqwest::Client,
    url: &str,
    user_agent: &str,
    origin: Option<&str>,
    dest_path: &Path,
    chunk_bytes: u64,
    cancel: Option<&AtomicBool>,
) -> Result<RangedDownloadReport, String> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err("download cancelled".to_string());
    }
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part_path = dest_path.with_extension("part");
    let _ = std::fs::remove_file(&part_path);

    let mut total_bytes: Option<u64> = None;
    let mut probe_req = client
        .get(url)
        .timeout(Duration::from_secs(15))
        .header("User-Agent", user_agent)
        .header("Range", "bytes=0-0");
    if let Some(orig) = origin {
        probe_req = probe_req
            .header("Origin", orig)
            .header("Referer", format!("{orig}/"));
    }
    if let Ok(resp) = probe_req.send().await {
        if resp.status().as_u16() == 206 {
            total_bytes = resp
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range_total);
        }
    }

    let mut file = std::fs::File::create(&part_path).map_err(|e| e.to_string())?;
    let mut written: u64 = 0;
    let mut used_ranged = false;

    if let Some(total) = total_bytes {
        let plan = build_range_plan(total, chunk_bytes);
        let mut range_failed = false;
        for piece in plan {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                drop(file);
                let _ = std::fs::remove_file(&part_path);
                return Err("download cancelled".to_string());
            }
            let mut slice_req = client
                .get(url)
                .timeout(Duration::from_secs(25))
                .header("User-Agent", user_agent)
                .header("Range", piece.http_header());
            if let Some(orig) = origin {
                slice_req = slice_req
                    .header("Origin", orig)
                    .header("Referer", format!("{orig}/"));
            }
            let mut ok_piece = false;
            for attempt in 0..2u8 {
                let Ok(resp) = slice_req.try_clone().expect("clonable GET").send().await else {
                    if attempt == 1 {
                        break;
                    }
                    continue;
                };
                if resp.status().as_u16() != 206 {
                    break;
                }
                if let Ok(bytes) = resp.bytes().await {
                    if bytes.len() as u64 == piece.len() {
                        file.write_all(&bytes).map_err(|e| e.to_string())?;
                        written += bytes.len() as u64;
                        ok_piece = true;
                        break;
                    }
                }
            }
            if !ok_piece {
                range_failed = true;
                break;
            }
        }
        if !range_failed && written == total {
            used_ranged = true;
        } else {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            file = std::fs::File::create(&part_path).map_err(|e| e.to_string())?;
            written = 0;
        }
    }

    if !used_ranged {
        let mut full_req = client
            .get(url)
            .timeout(Duration::from_secs(60))
            .header("User-Agent", user_agent);
        if let Some(orig) = origin {
            full_req = full_req
                .header("Origin", orig)
                .header("Referer", format!("{orig}/"));
        }
        let mut resp = full_req
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?;
        while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                drop(file);
                let _ = std::fs::remove_file(&part_path);
                return Err("download cancelled".to_string());
            }
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            written += chunk.len() as u64;
        }
    }

    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if written == 0 {
        let _ = std::fs::remove_file(&part_path);
        return Err("server returned empty audio payload".to_string());
    }
    if std::fs::rename(&part_path, dest_path).is_err() {
        let _ = std::fs::remove_file(dest_path);
        std::fs::rename(&part_path, dest_path).map_err(|e| e.to_string())?;
    }
    Ok(RangedDownloadReport {
        bytes_written: written,
        total_expected: total_bytes,
        used_ranged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(id: &str) -> Track {
        Track {
            id: id.to_string(),
            title: id.to_string(),
            artist: "Artist".to_string(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(200_000),
            duration_text: Some("3:20".to_string()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[test]
    fn smart_download_preserves_manual_and_checks_reserve_and_battery() {
        assert!(smart_download_allowed(true, true, false, 45, 30, SMART_RESERVE_BYTES));
        assert!(!smart_download_allowed(true, true, false, 20, 30, SMART_RESERVE_BYTES));
        assert!(smart_download_allowed(true, true, true, 10, 30, SMART_RESERVE_BYTES));
        assert!(!smart_download_allowed(true, true, true, 90, 30, SMART_RESERVE_BYTES - 1));

        let mut entries = HashMap::new();
        entries.insert(
            "yt123456789".to_string(),
            ManagedDownloadEntry {
                track: mk("yt123456789"),
                state: DownloadState::Done,
                smart_download: false,
                bytes: 4_000_000,
                codec: Some("opus".into()),
                bits: None,
                sample_rate: None,
                source: Some("YouTube".into()),
                lossless_miss: None,
            },
        );
        let picked = smart_download_selection(
            &[mk("yt123456789"), mk("ytabcdefgh1")],
            &entries,
            25,
        );
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].id, "ytabcdefgh1");
    }

    #[test]
    fn stream_vs_download_and_range_slicing() {
        assert!(stream_beats_file(Some(130), 320));
        assert!(!stream_beats_file(Some(130), 160));
        assert!(!stream_beats_file(Some(CD_KBPS), 320));

        assert!(plays_downloaded_file(DownloadedPlayback::Online, false, false, false, true));
        assert!(plays_downloaded_file(DownloadedPlayback::Online, true, false, true, false));
        assert!(!plays_downloaded_file(DownloadedPlayback::Online, true, false, true, true));

        let plan = build_range_plan(600_000, LOSSY_CDN_CHUNK_BYTES);
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[0].http_header(), "bytes=0-262143");
        assert_eq!(plan[2].expected_content_range(600_000), "bytes 524288-599999/600000");
        assert_eq!(parse_content_range_total("bytes 0-0/600000"), Some(600_000));
    }
}
