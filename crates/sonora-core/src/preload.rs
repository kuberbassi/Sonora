//! Play-chance scoring, queue & screen preload planning, bandwidth gate & budget,
//! lossy hold-back caps, and lossless upgrade alignment handoff.

use crate::queue::{QueueTier, QueuedTrack};
use serde::{Deserialize, Serialize};
use sonora_db::PlayEntry;
use sonora_model::{parse_duration_ms, Track};
use sonora_ytm::reco::artist_key;
use std::collections::{HashMap, HashSet, VecDeque};

pub const PLAY_HISTORY_SKIP_MS: u64 = 30_000;
pub const PLAY_CHANCE_LIKELY: f64 = 0.6;
pub const PLAY_CHANCE_WORTH: f64 = 0.3;

pub const PRELOAD_HIGH_BITRATE_REACH: usize = 5;
pub const PRELOAD_WARM_REACH: usize = 3;
pub const PRELOAD_BUFFER_US: i64 = 10_000_000;
pub const PRELOAD_BUFFER_LIKELY_US: i64 = 20_000_000;
pub const OFF_QUEUE_MAX: usize = 3;
pub const OFF_QUEUE_AUDIO_MAX: usize = 3;

pub const GATE_AHEAD_MS: i64 = 15_000;
pub const GATE_AHEAD_SLOW_MS: i64 = 30_000;
pub const GATE_SLOW_KBPS: u32 = 1_500;

pub const SAVING_AHEAD_US: i64 = 120_000_000;
pub const SAVING_FLAC_AHEAD_US: i64 = 30_000_000;
pub const SAVING_PAUSED_US: i64 = 30_000_000;
pub const SAVING_FLAC_PAUSED_US: i64 = 15_000_000;
pub const SAVING_NEXT_US: i64 = PRELOAD_BUFFER_US;
pub const RESUME_GAP_US: i64 = 30_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SongHistory {
    pub plays: u32,
    pub skips: u32,
    pub liked: bool,
    pub artist_finished: Option<f64>,
}

/// Indexed listening summary used for fast `PlayChance` scoring across queue and screen updates.
#[derive(Debug, Clone, Default)]
pub struct PreloadHistory {
    plays: HashMap<String, u32>,
    skips: HashMap<String, u32>,
    artist_plays: HashMap<String, u32>,
    artist_done: HashMap<String, f64>,
    latest: HashMap<String, PlayEntry>,
    liked: HashSet<String>,
}

impl PreloadHistory {
    pub fn build(records: &[PlayEntry], liked: HashSet<String>) -> Self {
        let mut out = Self {
            liked,
            ..Default::default()
        };
        for r in records {
            *out.plays.entry(r.track.id.clone()).or_insert(0) += 1;
            let heard = r.heard_ms.unwrap_or(0).max(0) as u64;
            if heard >= 1 && heard < PLAY_HISTORY_SKIP_MS {
                *out.skips.entry(r.track.id.clone()).or_insert(0) += 1;
            }
            let artist = artist_key(&r.track.artist);
            if !artist.is_empty() {
                *out.artist_plays.entry(artist.clone()).or_insert(0) += 1;
                let length = r
                    .track
                    .duration_ms
                    .or_else(|| r.track.duration_text.as_deref().and_then(parse_duration_ms))
                    .unwrap_or(0);
                let done = if length > 0 {
                    (heard as f64 / length as f64).clamp(0.0, 1.0)
                } else {
                    0.6
                };
                *out.artist_done.entry(artist).or_insert(0.0) += done;
            }
            let replace = out
                .latest
                .get(&r.track.id)
                .is_none_or(|prev| r.played_at_ms > prev.played_at_ms);
            if replace {
                out.latest.insert(r.track.id.clone(), r.clone());
            }
        }
        out
    }

    pub fn of(&self, video_id: &str, artist: &str) -> SongHistory {
        let a = artist_key(artist);
        let n = self.artist_plays.get(&a).copied().unwrap_or(0);
        SongHistory {
            plays: self.plays.get(video_id).copied().unwrap_or(0),
            skips: self.skips.get(video_id).copied().unwrap_or(0),
            liked: self.liked.contains(video_id),
            artist_finished: (n > 0)
                .then(|| self.artist_done.get(&a).copied().unwrap_or(0.0) / n as f64),
        }
    }

    pub fn latest_record(&self, video_id: &str) -> Option<&PlayEntry> {
        self.latest.get(video_id)
    }
}

/// Estimates `0.0..=1.0` probability that an upcoming song will actually be played.
pub fn play_chance_in_queue(position: usize, tier: QueueTier, history: &SongHistory) -> f64 {
    let mut p = 0.9 * 0.8_f64.powi(position as i32);
    p *= match tier {
        QueueTier::User => 1.0,
        QueueTier::Context => 0.95,
        QueueTier::Autoplay => 0.75,
    };
    (p * history_factor(history)).clamp(0.0, 1.0)
}

pub fn play_chance_on_screen(rank: usize, history: &SongHistory) -> f64 {
    let mut p = 0.5 * 0.8_f64.powi(rank as i32);
    if history.plays >= 3 && history.skips * 2 < history.plays {
        p *= 1.3;
    }
    (p * skip_factor(history)).clamp(0.0, 1.0)
}

fn history_factor(h: &SongHistory) -> f64 {
    let mut f = skip_factor(h);
    if h.liked {
        f *= 1.1;
    }
    if h.artist_finished.unwrap_or(0.0) > 0.7 {
        f *= 1.05;
    }
    f
}

fn skip_factor(h: &SongHistory) -> f64 {
    if h.skips > 0 && h.skips >= h.plays {
        0.5
    } else {
        1.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct QueuePreloadPlan {
    pub high_bitrate_indices: Vec<usize>,
    pub lossless_indices: Vec<usize>,
    pub warm_indices: Vec<usize>,
    pub lyrics_indices: Vec<usize>,
    pub next_buffer_us: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OffQueueWant {
    pub track: Track,
    pub chance: f64,
    pub audio: bool,
}

/// Plans which upcoming queue tracks get source resolution, lossless lookup, warm-up, lyrics, and buffer size.
pub fn plan_for_queue(chances: &[f64], unmetered: bool, boost: bool) -> QueuePreloadPlan {
    if chances.is_empty() {
        return QueuePreloadPlan {
            next_buffer_us: PRELOAD_BUFFER_US,
            ..Default::default()
        };
    }
    let mut high = Vec::new();
    let mut lossless = Vec::new();
    let mut warm = Vec::new();
    let mut lyrics = Vec::new();
    for (idx, &chance) in chances.iter().enumerate() {
        if idx == 0 || (idx < PRELOAD_HIGH_BITRATE_REACH && chance >= PLAY_CHANCE_WORTH) {
            high.push(idx);
        }
        if idx == 0 || (idx == 1 && chance >= PLAY_CHANCE_LIKELY) {
            lossless.push(idx);
            lyrics.push(idx);
        }
        if idx == 0 || (idx < PRELOAD_WARM_REACH && chance >= PLAY_CHANCE_WORTH) {
            warm.push(idx);
        }
    }
    let longer = unmetered && (boost || chances[0] >= PLAY_CHANCE_LIKELY);
    QueuePreloadPlan {
        high_bitrate_indices: high,
        lossless_indices: lossless,
        warm_indices: warm,
        lyrics_indices: lyrics,
        next_buffer_us: if longer {
            PRELOAD_BUFFER_LIKELY_US
        } else {
            PRELOAD_BUFFER_US
        },
    }
}

/// Computes `QueuePreloadPlan` directly for upcoming queue slices after `current_index`.
pub fn plan_for_queue_tracks(
    upcoming: &[&QueuedTrack],
    history: &PreloadHistory,
    unmetered: bool,
    boost: bool,
) -> QueuePreloadPlan {
    let chances: Vec<f64> = upcoming
        .iter()
        .enumerate()
        .map(|(pos, item)| {
            let hist = history.of(&item.track.id, &item.track.artist);
            play_chance_in_queue(pos, item.tier, &hist)
        })
        .collect();
    plan_for_queue(&chances, unmetered, boost)
}

/// Ranks visible off-queue candidate tracks so only the top likely ones pre-warm or pull head chunks.
pub fn plan_off_queue(candidates: &[(Track, f64)], unmetered: bool) -> Vec<OffQueueWant> {
    let mut seen = HashSet::new();
    let mut filtered: Vec<(Track, f64)> = candidates
        .iter()
        .filter(|(t, c)| !t.id.is_empty() && seen.insert(t.id.clone()) && *c >= PLAY_CHANCE_WORTH)
        .cloned()
        .collect();
    filtered.sort_by(|a, b| b.1.total_cmp(&a.1));
    filtered
        .into_iter()
        .take(OFF_QUEUE_MAX)
        .enumerate()
        .map(|(i, (track, chance))| OffQueueWant {
            track,
            chance,
            audio: unmetered && i < OFF_QUEUE_AUDIO_MAX,
        })
        .collect()
}

/// Returns true when background preloading must yield bandwidth to the active stream.
pub fn preload_gate_holds(
    choosing: bool,
    buffering: bool,
    playing: bool,
    ahead_ms: i64,
    remaining_ms: i64,
    slow: bool,
) -> bool {
    if choosing || buffering {
        return true;
    }
    if !playing {
        return false;
    }
    let cap = if slow {
        GATE_AHEAD_SLOW_MS
    } else {
        GATE_AHEAD_MS
    };
    let need = cap.min(remaining_ms.max(0));
    ahead_ms < need
}

/// Sliding-window byte cap protecting user bandwidth during background preloading.
#[derive(Debug, Clone)]
pub struct AudioBudget {
    limit_bytes: i64,
    window_ms: i64,
    spent: VecDeque<(i64, i64)>,
}

impl Default for AudioBudget {
    fn default() -> Self {
        Self::new(20 * 1024 * 1024, 60 * 60_000)
    }
}

impl AudioBudget {
    pub fn new(limit_bytes: i64, window_ms: i64) -> Self {
        Self {
            limit_bytes: limit_bytes.max(0),
            window_ms: window_ms.max(1),
            spent: VecDeque::new(),
        }
    }

    fn prune(&mut self, now_ms: i64) {
        while let Some(&(at, _)) = self.spent.front() {
            if now_ms.saturating_sub(at) >= self.window_ms {
                self.spent.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn left(&mut self, now_ms: i64) -> i64 {
        self.prune(now_ms);
        let used: i64 = self.spent.iter().map(|(_, b)| *b).sum();
        self.limit_bytes - used
    }

    pub fn spend(&mut self, bytes: i64, now_ms: i64) {
        if bytes > 0 {
            self.spent.push_back((now_ms, bytes));
        }
        self.prune(now_ms);
    }
}

/// Prevents thrashing retries on recently preloaded or failed track IDs.
#[derive(Debug, Clone)]
pub struct ReadiedSongs {
    done_ms: i64,
    failed_ms: i64,
    done: HashMap<String, i64>,
    failed: HashMap<String, i64>,
}

impl Default for ReadiedSongs {
    fn default() -> Self {
        Self::new(15 * 60_000, 5 * 60_000)
    }
}

impl ReadiedSongs {
    pub fn new(done_ms: i64, failed_ms: i64) -> Self {
        Self {
            done_ms: done_ms.max(1),
            failed_ms: failed_ms.max(1),
            done: HashMap::new(),
            failed: HashMap::new(),
        }
    }

    pub fn due(&self, id: &str, now_ms: i64) -> bool {
        if let Some(&at) = self.done.get(id) {
            if now_ms.saturating_sub(at) < self.done_ms {
                return false;
            }
        }
        if let Some(&at) = self.failed.get(id) {
            if now_ms.saturating_sub(at) < self.failed_ms {
                return false;
            }
        }
        true
    }

    pub fn mark_readied(&mut self, id: &str, now_ms: i64) {
        self.done.insert(id.to_string(), now_ms);
        self.failed.remove(id);
        self.trim(now_ms);
    }

    pub fn mark_failed(&mut self, id: &str, now_ms: i64) {
        self.failed.insert(id.to_string(), now_ms);
        self.trim(now_ms);
    }

    fn trim(&mut self, now_ms: i64) {
        if self.done.len() + self.failed.len() < 256 {
            return;
        }
        let done_ms = self.done_ms;
        let failed_ms = self.failed_ms;
        self.done.retain(|_, &mut at| now_ms.saturating_sub(at) < done_ms);
        self.failed
            .retain(|_, &mut at| now_ms.saturating_sub(at) < failed_ms);
    }
}

/// Tracks click-through rate per screen origin (`search`, `collection`, `speed-dial`) to weight preload.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OriginStats {
    shown: HashMap<String, u32>,
    started: HashMap<String, u32>,
}

impl OriginStats {
    pub const WEIGHT: f64 = 5.0;
    pub const MIN_FACTOR: f64 = 0.6;
    pub const MAX_FACTOR: f64 = 1.6;
    pub const FADE_AT: u32 = 200;

    pub fn origin(key: &str) -> &str {
        key.split(':').next().unwrap_or(key)
    }

    pub fn record_shown(&mut self, origin: &str) {
        let entry = self.shown.entry(origin.to_string()).or_insert(0);
        *entry = entry.saturating_add(1);
        if *entry > Self::FADE_AT {
            *entry /= 2;
            if let Some(st) = self.started.get_mut(origin) {
                *st /= 2;
            }
        }
    }

    pub fn record_started(&mut self, origin: &str) {
        let entry = self.started.entry(origin.to_string()).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    pub fn factor(&self, origin: &str) -> f64 {
        let all_shown: u32 = self.shown.values().sum();
        let all_started: u32 = self.started.values().sum::<u32>().min(all_shown);
        let average = (all_started as f64 + 1.0) / (all_shown as f64 + 3.0);
        let s = self.shown.get(origin).copied().unwrap_or(0);
        let st = self.started.get(origin).copied().unwrap_or(0).min(s);
        let rate = (st as f64 + Self::WEIGHT * average) / (s as f64 + Self::WEIGHT);
        (rate / average).clamp(Self::MIN_FACTOR, Self::MAX_FACTOR)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LossyHoldBackParams {
    pub ahead_us: i64,
    pub flac_ahead_us: i64,
    pub flac_start_us: i64,
    pub hold_while_upgrading: bool,
    pub buffer_whole_flac: bool,
    pub saving_data: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LossyHoldBackState {
    resting_item_id: Option<String>,
}

impl LossyHoldBackState {
    fn over(buffered: i64, cap: i64, rest: bool) -> bool {
        let eff_cap = if rest {
            cap.saturating_sub(RESUME_GAP_US.min(cap / 2))
        } else {
            cap
        };
        buffered >= eff_cap
    }

    pub fn should_continue_loading(
        &mut self,
        item_id: &str,
        later_in_queue: bool,
        streamed_over_network: bool,
        is_flac: bool,
        play_when_ready: bool,
        playback_pos_us: i64,
        buffered_duration_us: i64,
        params: &LossyHoldBackParams,
    ) -> bool {
        let rest = self.resting_item_id.as_deref() == Some(item_id);
        let own = if playback_pos_us < 0 {
            (buffered_duration_us + playback_pos_us).max(0)
        } else {
            buffered_duration_us
        };

        let hold_upgrade = params.hold_while_upgrading
            && Self::over(buffered_duration_us, params.ahead_us, rest);
        let hold_flac = is_flac
            && !params.buffer_whole_flac
            && if later_in_queue {
                Self::over(own, params.flac_start_us, rest)
            } else {
                Self::over(buffered_duration_us, params.flac_ahead_us, rest)
            };
        let hold_saving = streamed_over_network
            && params.saving_data
            && if !play_when_ready {
                let cap = if is_flac {
                    SAVING_FLAC_PAUSED_US
                } else {
                    SAVING_PAUSED_US
                };
                Self::over(buffered_duration_us, cap, rest)
            } else if later_in_queue {
                !(is_flac && params.buffer_whole_flac) && Self::over(own, SAVING_NEXT_US, rest)
            } else {
                let cap = if is_flac {
                    SAVING_FLAC_AHEAD_US
                } else {
                    SAVING_AHEAD_US
                };
                Self::over(buffered_duration_us, cap, rest)
            };

        if hold_upgrade || hold_flac || hold_saving {
            self.resting_item_id = Some(item_id.to_string());
            false
        } else {
            self.resting_item_id = None;
            true
        }
    }

    pub fn should_continue_preloading(
        is_flac: bool,
        streamed_over_network: bool,
        buffered_duration_us: i64,
        params: &LossyHoldBackParams,
    ) -> bool {
        let cap_hit = is_flac && !params.buffer_whole_flac && buffered_duration_us >= params.flac_start_us;
        let saving_hit = streamed_over_network
            && !(is_flac && params.buffer_whole_flac)
            && params.saving_data
            && buffered_duration_us >= SAVING_NEXT_US;
        !(cap_hit || saving_hit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpgradeBridgeResult {
    Completed,
    ReadyForReplacement,
    Unavailable,
    Aborted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpgradeAlignment {
    Blend,
    ShortFade,
    Seek,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpgradeBufferResult {
    Ready,
    Superseded,
    Failed,
}

/// Only crossfades seamlessly when stream positions align within 20 ms.
pub fn upgrade_alignment(drift_ms: i64) -> UpgradeAlignment {
    if (-20..=20).contains(&drift_ms) {
        UpgradeAlignment::Blend
    } else if (-250..=250).contains(&drift_ms) {
        UpgradeAlignment::ShortFade
    } else {
        UpgradeAlignment::Seek
    }
}

/// Verifies that the decoded format matches requested lossless status rather than trusting catalog metadata.
pub fn upgrade_format_ready(lossless: bool, codec: Option<&str>) -> bool {
    let Some(c) = codec else {
        return false;
    };
    !lossless || matches!(c, "audio/flac" | "audio/alac" | "audio/raw")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_track(id: &str) -> Track {
        Track {
            id: id.to_string(),
            title: id.to_string(),
            artist: "Artist".to_string(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(180_000),
            duration_text: Some("3:00".to_string()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[test]
    fn play_chance_and_queue_preload_thresholds() {
        let liked = SongHistory {
            plays: 4,
            skips: 0,
            liked: true,
            artist_finished: Some(0.9),
        };
        let skipped = SongHistory {
            plays: 2,
            skips: 2,
            liked: false,
            artist_finished: None,
        };
        assert!(
            play_chance_in_queue(0, QueueTier::User, &liked)
                > play_chance_in_queue(0, QueueTier::Autoplay, &skipped)
        );
        assert!(play_chance_on_screen(0, &liked) > PLAY_CHANCE_LIKELY);

        let plan = plan_for_queue(&[0.8, 0.7, 0.4, 0.2], true, false);
        assert_eq!(plan.high_bitrate_indices, vec![0, 1, 2]);
        assert_eq!(plan.lossless_indices, vec![0, 1]);
        assert_eq!(plan.next_buffer_us, PRELOAD_BUFFER_LIKELY_US);
    }

    #[test]
    fn upgrade_alignment_and_lossy_hold_back_caps() {
        assert_eq!(upgrade_alignment(0), UpgradeAlignment::Blend);
        assert_eq!(upgrade_alignment(-20), UpgradeAlignment::Blend);
        assert_eq!(upgrade_alignment(120), UpgradeAlignment::ShortFade);
        assert_eq!(upgrade_alignment(-251), UpgradeAlignment::Seek);

        assert!(upgrade_format_ready(true, Some("audio/flac")));
        assert!(!upgrade_format_ready(true, Some("audio/mp4")));

        let mut hold = LossyHoldBackState::default();
        let params = LossyHoldBackParams {
            ahead_us: 20_000_000,
            flac_ahead_us: 30_000_000,
            flac_start_us: 10_000_000,
            hold_while_upgrading: true,
            buffer_whole_flac: false,
            saving_data: true,
        };
        assert!(hold.should_continue_loading("a", false, true, false, true, 0, 15_000_000, &params));
        assert!(!hold.should_continue_loading("a", false, true, false, true, 0, 22_000_000, &params));
        // Still resting until it drains past RESUME_GAP_US (capped at ahead/2 = 10M -> 10M)
        assert!(!hold.should_continue_loading("a", false, true, false, true, 0, 18_000_000, &params));
        assert!(hold.should_continue_loading("a", false, true, false, true, 0, 9_000_000, &params));
    }

    #[test]
    fn gate_and_budget_and_origin_stats_behave_deterministically() {
        assert!(preload_gate_holds(true, false, true, 50_000, 100_000, false));
        assert!(!preload_gate_holds(false, false, true, 5_000, 3_000, false));
        assert!(preload_gate_holds(false, false, true, 20_000, 90_000, true));

        let mut budget = AudioBudget::new(1000, 60_000);
        budget.spend(400, 10_000);
        assert_eq!(budget.left(20_000), 600);
        assert_eq!(budget.left(70_001), 1000);

        let off = plan_off_queue(&[(mk_track("x"), 0.5), (mk_track("x"), 0.9), (mk_track("y"), 0.2)], true);
        assert_eq!(off.len(), 1);
        assert!(off[0].audio);
    }
}
