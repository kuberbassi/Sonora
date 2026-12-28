mod ordering;
pub use self::ordering::*;
use serde::{Deserialize, Serialize};
use sonora_mix::{roughness, SongTraits};
use sonora_model::{RepeatMode, Track};
use sonora_ytm::reco::{artist_key, ListenerTasteProfile, SessionContext};
use std::collections::{HashMap, HashSet, VecDeque};

/// Number of context songs between Smart Shuffle recommendations.
pub const SMART_SHUFFLE_EVERY: usize = 4;
pub const TRAIT_JARRING_THRESHOLD: f64 = 0.55;

const RESTART_PREVIOUS_THRESHOLD_MS: u64 = 3_000;
const FATIGUE_PUSH: f64 = 0.35;
const SKIPPED_PUSH: f64 = 0.25;
const LOVED_PULL: f64 = 0.08;
const MAX_AUTOPLAY_SEEDS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueueTier {
    Context,
    User,
    Autoplay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShuffleMode {
    Off,
    On,
    Smart,
}

impl ShuffleMode {
    pub fn next(self, smart_available: bool) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => {
                if smart_available {
                    Self::Smart
                } else {
                    Self::Off
                }
            }
            Self::Smart => Self::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedTrack {
    pub queue_item_id: u64,
    pub track: Track,
    pub tier: QueueTier,
    pub smart_shuffle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueSnapshot {
    pub items: Vec<QueuedTrack>,
    pub current_index: Option<usize>,
    pub repeat: RepeatMode,
    pub shuffle_mode: ShuffleMode,
    pub smart_available: bool,
    pub origin_playlist_id: Option<String>,
    pub kept_smart_ids: Vec<String>,
    pub epoch: u64,
    #[serde(default)]
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedQueueState {
    pub snapshot: QueueSnapshot,
    #[serde(default)]
    pub unshuffled_order: Vec<QueuedTrack>,
    #[serde(default)]
    pub play_next_ids: Vec<u64>,
    #[serde(default)]
    pub position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepPreviousOutcome {
    Empty,
    RestartCurrent(Track),
    Switched(usize, Track),
}

/// Deterministic PRNG so queue shuffling works identically across Desktop and Android without external deps.
#[derive(Debug, Clone)]
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / ((1u64 << 53) as f64);
        ((self.next_u64() >> 11) as f64) * SCALE
    }

    fn gen_range(&mut self, low: usize, high_exclusive: usize) -> usize {
        if high_exclusive <= low + 1 {
            return low;
        }
        let span = (high_exclusive - low) as u64;
        low + (self.next_u64() % span) as usize
    }

    fn shuffle_slice<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(0, i + 1);
            slice.swap(i, j);
        }
    }
}

/// Cross-platform playback queue, shuffle, smart-shuffle, repeat, and AutoPlay manager.
#[derive(Debug, Clone)]
pub struct PlaybackQueueEngine {
    items: Vec<QueuedTrack>,
    current_index: Option<usize>,
    repeat: RepeatMode,
    shuffle_mode: ShuffleMode,
    unshuffled_order: Vec<QueuedTrack>,
    smart_available: bool,
    origin_playlist_id: Option<String>,
    kept_smart_ids: HashSet<String>,
    play_next_ids: HashSet<u64>,
    next_item_id: u64,
    epoch: u64,
    revision: u64,
}

impl Default for PlaybackQueueEngine {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            repeat: RepeatMode::Off,
            shuffle_mode: ShuffleMode::Off,
            unshuffled_order: Vec::new(),
            smart_available: false,
            origin_playlist_id: None,
            kept_smart_ids: HashSet::new(),
            play_next_ids: HashSet::new(),
            next_item_id: 1,
            epoch: 0,
            revision: 0,
        }
    }
}

impl PlaybackQueueEngine {
    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn alloc_item(&mut self, track: Track, tier: QueueTier, smart_shuffle: bool) -> QueuedTrack {
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.saturating_add(1);
        QueuedTrack {
            queue_item_id: id,
            track,
            tier,
            smart_shuffle,
        }
    }

    fn track_artist_key(track: &Track) -> String {
        let key = artist_key(&track.artist);
        if key.is_empty() {
            format!("#{}", track.id)
        } else {
            key
        }
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current_index.and_then(|i| self.items.get(i)).map(|q| &q.track)
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn shuffle_mode(&self) -> ShuffleMode {
        self.shuffle_mode
    }

    pub fn items(&self) -> &[QueuedTrack] {
        &self.items
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        let mut kept: Vec<String> = self.kept_smart_ids.iter().cloned().collect();
        kept.sort();
        QueueSnapshot {
            items: self.items.clone(),
            current_index: self.current_index,
            repeat: self.repeat,
            shuffle_mode: self.shuffle_mode,
            smart_available: self.smart_available,
            origin_playlist_id: self.origin_playlist_id.clone(),
            kept_smart_ids: kept,
            epoch: self.epoch,
            revision: self.revision,
        }
    }

    pub fn export_persisted(&self, position_ms: u64) -> PersistedQueueState {
        let mut play_next_ids: Vec<u64> = self.play_next_ids.iter().copied().collect();
        play_next_ids.sort_unstable();
        PersistedQueueState {
            snapshot: self.snapshot(),
            unshuffled_order: self.unshuffled_order.clone(),
            play_next_ids,
            position_ms,
        }
    }

    pub fn restore_persisted(&mut self, state: PersistedQueueState) {
        let snap = state.snapshot;
        let max_item_id = snap
            .items
            .iter()
            .chain(state.unshuffled_order.iter())
            .map(|item| item.queue_item_id)
            .max()
            .unwrap_or(0);
        self.items = snap.items;
        self.current_index = if self.items.is_empty() {
            None
        } else {
            Some(snap.current_index.unwrap_or(0).min(self.items.len() - 1))
        };
        self.repeat = snap.repeat;
        self.smart_available = snap.smart_available && self.items.len() >= 2;
        self.shuffle_mode = if snap.shuffle_mode == ShuffleMode::Smart && !self.smart_available {
            ShuffleMode::On
        } else {
            snap.shuffle_mode
        };
        self.origin_playlist_id = snap.origin_playlist_id;
        self.kept_smart_ids = snap.kept_smart_ids.into_iter().collect();
        self.unshuffled_order = state.unshuffled_order;
        let live_ids: HashSet<u64> = self.items.iter().map(|i| i.queue_item_id).collect();
        self.play_next_ids = state
            .play_next_ids
            .into_iter()
            .filter(|id| live_ids.contains(id))
            .collect();
        self.next_item_id = max_item_id.saturating_add(1).max(1);
        self.epoch = if self.items.is_empty() {
            snap.epoch
        } else {
            snap.epoch.max(1)
        };
        self.revision = if self.items.is_empty() {
            snap.revision
        } else {
            snap.revision.max(1)
        };
    }

    /// Replaces the entire queue with a new context list and starts at `start_index`.
    pub fn replace_with_list(
        &mut self,
        tracks: Vec<Track>,
        start_index: usize,
        origin_playlist_id: Option<String>,
        smart_available: bool,
    ) -> Option<Track> {
        self.replace_with_list_options(
            tracks,
            start_index,
            origin_playlist_id,
            smart_available,
            false,
            false,
            0,
            None,
            None,
        )
    }

    /// Replaces the queue while optionally preserving active shuffle or starting shuffled
    /// without ever replacing an explicitly selected track with a random one.
    #[allow(clippy::too_many_arguments)]
    pub fn replace_with_list_options(
        &mut self,
        mut tracks: Vec<Track>,
        start_index: usize,
        origin_playlist_id: Option<String>,
        smart_available: bool,
        preserve_shuffle: bool,
        start_shuffled: bool,
        seed: u64,
        profile: Option<&ListenerTasteProfile>,
        traits_by_id: Option<&HashMap<String, SongTraits>>,
    ) -> Option<Track> {
        let prev_shuffle = self.shuffle_mode;
        let want_shuffle = if start_shuffled && !tracks.is_empty() {
            ShuffleMode::On
        } else if preserve_shuffle && prev_shuffle != ShuffleMode::Off {
            if prev_shuffle == ShuffleMode::Smart && !(smart_available && tracks.len() >= 2) {
                ShuffleMode::On
            } else {
                prev_shuffle
            }
        } else {
            ShuffleMode::Off
        };

        self.items.clear();
        self.unshuffled_order.clear();
        self.kept_smart_ids.clear();
        self.play_next_ids.clear();
        self.shuffle_mode = ShuffleMode::Off;
        self.origin_playlist_id = origin_playlist_id;
        self.smart_available = smart_available && tracks.len() >= 2;
        self.epoch = self.epoch.saturating_add(1);
        self.bump_revision();

        if tracks.is_empty() {
            self.current_index = None;
            return None;
        }

        let bounded_start = if start_shuffled {
            let mut rng = SplitMix64::new(seed);
            rng.gen_range(0, tracks.len())
        } else {
            start_index.min(tracks.len() - 1)
        };

        if want_shuffle != ShuffleMode::Off && tracks.len() >= 2 {
            // Anchor the selected (or seeded) track at index 0 and place every other track
            // behind it so shuffling covers the entire remaining context while preserving
            // the original order for unshuffle.
            let selected = tracks.remove(bounded_start);
            let mut rotated = Vec::with_capacity(tracks.len() + 1);
            rotated.push(selected);
            if start_shuffled {
                rotated.extend(tracks);
            } else {
                let tail = tracks.split_off(bounded_start.min(tracks.len()));
                rotated.extend(tail);
                rotated.extend(tracks);
            }
            for t in rotated {
                let item = self.alloc_item(t, QueueTier::Context, false);
                self.items.push(item);
            }
            self.current_index = Some(0);
            self.set_shuffle_mode_with_traits(want_shuffle, seed, profile, traits_by_id);
        } else {
            for t in tracks {
                let item = self.alloc_item(t, QueueTier::Context, false);
                self.items.push(item);
            }
            self.current_index = Some(bounded_start);
            if want_shuffle != ShuffleMode::Off {
                self.shuffle_mode = want_shuffle;
            }
        }
        self.current_track().cloned()
    }

    /// Inserts tracks immediately after the active track (`User` tier) so manual queue entries keep priority.
    pub fn enqueue_next(&mut self, tracks: Vec<Track>) -> Option<Track> {
        if tracks.is_empty() {
            return None;
        }
        if self.items.is_empty() || self.current_index.is_none() {
            return self.replace_with_list(tracks, 0, None, false);
        }
        let mut insert_at = self.current_index.map(|i| i + 1).unwrap_or(0).min(self.items.len());
        while self.items.get(insert_at).is_some_and(|item| self.play_next_ids.contains(&item.queue_item_id)) {
            insert_at += 1;
        }
        let allocated: Vec<QueuedTrack> = tracks
            .into_iter()
            .map(|t| self.alloc_item(t, QueueTier::User, false))
            .collect();
        self.play_next_ids.extend(allocated.iter().map(|item| item.queue_item_id));
        self.items.splice(insert_at..insert_at, allocated);
        self.bump_revision();
        None
    }

    /// Appends tracks at the end of the active queue (`User` tier).
    pub fn enqueue_last(&mut self, tracks: Vec<Track>) -> Option<Track> {
        if tracks.is_empty() {
            return None;
        }
        if self.items.is_empty() || self.current_index.is_none() {
            return self.replace_with_list(tracks, 0, None, false);
        }
        for t in tracks {
            let item = self.alloc_item(t, QueueTier::User, false);
            self.items.push(item);
        }
        self.bump_revision();
        None
    }

    /// Appends AutoPlay suggestions, skipping duplicates already active and mixing cleanly if shuffle is active.
    pub fn append_autoplay(&mut self, tracks: Vec<Track>, seed: u64) -> usize {
        if tracks.is_empty() {
            return 0;
        }
        let existing: HashSet<String> = self.items.iter().map(|i| i.track.id.clone()).collect();
        let fresh: Vec<QueuedTrack> = tracks
            .into_iter()
            .filter(|t| !existing.contains(&t.id))
            .map(|t| self.alloc_item(t, QueueTier::Autoplay, false))
            .collect();
        let added = fresh.len();
        if added == 0 {
            return 0;
        }

        let cur = match (self.shuffle_mode, self.current_index) {
            (ShuffleMode::Off, _) | (_, None) => {
                self.items.extend(fresh);
                self.bump_revision();
                return added;
            }
            (_, Some(cur)) => cur,
        };
        let upcoming_head = &self.items[..=cur];
        let mut upcoming_tail: Vec<QueuedTrack> = self.items[cur + 1..].to_vec();

        let has_enough_context = upcoming_tail
            .iter()
            .filter(|i| i.tier == QueueTier::Context)
            .count()
            >= 2;

        // Keep new AutoPlay entries behind manually queued items (and behind context items when only context was shuffled).
        let first_slot = {
            let last_stay_ahead = upcoming_tail.iter().rposition(|item| {
                item.tier == QueueTier::User
                    || (has_enough_context && item.tier == QueueTier::Context)
            });
            let after_stay = last_stay_ahead.map(|idx| idx + 1).unwrap_or(0);
            let min_slot = if upcoming_tail.is_empty() { 0 } else { 1 };
            after_stay.max(min_slot).min(upcoming_tail.len())
        };

        let mut mixed_fresh = fresh;
        let mut rng = SplitMix64::new(seed);
        if mixed_fresh.len() >= 2 {
            let before = mixed_fresh.clone();
            rng.shuffle_slice(&mut mixed_fresh);
            if mixed_fresh
                .iter()
                .zip(before.iter())
                .all(|(a, b)| a.track.id == b.track.id)
            {
                mixed_fresh.reverse();
            }
        }
        for item in mixed_fresh {
            let at = rng.gen_range(first_slot, upcoming_tail.len() + 1);
            upcoming_tail.insert(at, item);
        }

        let mut rebuilt = upcoming_head.to_vec();
        rebuilt.extend(upcoming_tail);
        self.items = rebuilt;
        self.bump_revision();
        added
    }

    /// Replaces upcoming items strictly after the active track (used by Listen Together sync).
    pub fn replace_upcoming(&mut self, tracks: Vec<Track>) -> usize {
        let Some(cur) = self.current_index else {
            self.items.clear();
            self.play_next_ids.clear();
            self.unshuffled_order.clear();
            for t in tracks {
                let item = self.alloc_item(t, QueueTier::Context, false);
                self.items.push(item);
            }
            self.bump_revision();
            return self.items.len();
        };
        if cur + 1 < self.items.len() {
            for item in &self.items[cur + 1..] {
                self.play_next_ids.remove(&item.queue_item_id);
            }
            self.items.truncate(cur + 1);
        }
        self.unshuffled_order.clear();
        let added = tracks.len();
        for t in tracks {
            let item = self.alloc_item(t, QueueTier::Context, false);
            self.items.push(item);
        }
        self.bump_revision();
        added
    }

    /// Patches resolved durations onto matching queue items without changing order or track epoch.
    pub fn patch_tracks(&mut self, patches: &HashMap<String, (Option<u64>, Option<String>)>) -> bool {
        if patches.is_empty() {
            return false;
        }
        let mut changed = false;
        for item in self.items.iter_mut().chain(self.unshuffled_order.iter_mut()) {
            let Some((dur_ms, dur_text)) = patches.get(&item.track.id) else {
                continue;
            };
            let missing_text = item
                .track
                .duration_text
                .as_deref()
                .is_none_or(|s| s.trim().is_empty());
            if missing_text && let Some(txt) = dur_text {
                item.track.duration_text = Some(txt.clone());
                changed = true;
            }
            if item.track.duration_ms.is_none() && let Some(ms) = dur_ms {
                item.track.duration_ms = Some(*ms);
                changed = true;
            }
        }
        if changed {
            self.bump_revision();
        }
        changed
    }

    /// Removes item at `index`, returning `Some(new_or_cleared_current)` only if active track changed.
    pub fn remove_at(&mut self, index: usize) -> Option<Option<Track>> {
        if index >= self.items.len() {
            return None;
        }
        let removed = self.items.remove(index);
        self.play_next_ids.remove(&removed.queue_item_id);
        let cur = self.current_index?;
        if self.items.is_empty() {
            self.current_index = None;
            self.epoch = self.epoch.saturating_add(1);
            self.bump_revision();
            return Some(None);
        }
        if index < cur {
            self.current_index = Some(cur - 1);
            self.bump_revision();
            return None;
        }
        if index == cur {
            let next_idx = cur.min(self.items.len() - 1);
            self.current_index = Some(next_idx);
            self.epoch = self.epoch.saturating_add(1);
            self.bump_revision();
            return Some(Some(self.items[next_idx].track.clone()));
        }
        self.bump_revision();
        None
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return false;
        }
        let moved = self.items.remove(from);
        self.items.insert(to, moved);

        if let Some(cur) = self.current_index {
            self.current_index = Some(if cur == from {
                to
            } else if from < cur && cur <= to {
                cur - 1
            } else if to <= cur && cur < from {
                cur + 1
            } else {
                cur
            });
        }
        self.bump_revision();
        true
    }

    pub fn clear_upcoming(&mut self) -> usize {
        let Some(cur) = self.current_index else {
            let removed = self.items.len();
            if removed > 0 {
                self.items.clear();
                self.play_next_ids.clear();
                self.unshuffled_order.clear();
                self.bump_revision();
            }
            return removed;
        };
        if cur + 1 >= self.items.len() {
            return 0;
        }
        let removed = self.items.len() - (cur + 1);
        for item in &self.items[cur + 1..] {
            self.play_next_ids.remove(&item.queue_item_id);
        }
        self.items.truncate(cur + 1);
        self.unshuffled_order.clear();
        self.bump_revision();
        removed
    }

    pub fn jump_to(&mut self, index: usize) -> Option<Track> {
        let track = self.items.get(index)?.track.clone();
        self.current_index = Some(index);
        self.epoch = self.epoch.saturating_add(1);
        self.bump_revision();
        Some(track)
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        if self.repeat != repeat {
            self.repeat = repeat;
            self.bump_revision();
        }
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat = match self.repeat {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        self.bump_revision();
        self.repeat
    }

    pub fn step_next(&mut self, auto_advance: bool) -> Option<Track> {
        let cur = self.current_index?;
        if self.items.is_empty() {
            self.current_index = None;
            return None;
        }
        if auto_advance && self.repeat == RepeatMode::One {
            self.epoch = self.epoch.saturating_add(1);
            self.bump_revision();
            return self.items.get(cur).map(|q| q.track.clone());
        }
        if cur + 1 < self.items.len() {
            let next_idx = cur + 1;
            self.current_index = Some(next_idx);
            self.epoch = self.epoch.saturating_add(1);
            self.bump_revision();
            return Some(self.items[next_idx].track.clone());
        }
        if self.repeat == RepeatMode::All {
            self.current_index = Some(0);
            self.epoch = self.epoch.saturating_add(1);
            self.bump_revision();
            return Some(self.items[0].track.clone());
        }
        None
    }

    pub fn step_previous(&mut self, position_ms: u64) -> StepPreviousOutcome {
        let Some(cur) = self.current_index else {
            return StepPreviousOutcome::Empty;
        };
        let Some(current) = self.items.get(cur).map(|q| q.track.clone()) else {
            return StepPreviousOutcome::Empty;
        };

        if position_ms > RESTART_PREVIOUS_THRESHOLD_MS {
            self.epoch = self.epoch.saturating_add(1);
            self.bump_revision();
            return StepPreviousOutcome::RestartCurrent(current);
        }
        if cur > 0 {
            let prev = cur - 1;
            self.current_index = Some(prev);
            self.epoch = self.epoch.saturating_add(1);
            self.bump_revision();
            return StepPreviousOutcome::Switched(prev, self.items[prev].track.clone());
        }
        self.epoch = self.epoch.saturating_add(1);
        self.bump_revision();
        StepPreviousOutcome::RestartCurrent(current)
    }

    /// Marks an added Smart Shuffle recommendation as kept so turning Smart Shuffle off preserves it.
    pub fn keep_smart_track(&mut self, track_id: &str) {
        self.kept_smart_ids.insert(track_id.to_string());
        for item in &mut self.items {
            if item.track.id == track_id {
                item.smart_shuffle = false;
                item.tier = QueueTier::Context;
            }
        }
        self.bump_revision();
    }

    /// Cycles Shuffle mode (`Off -> On -> Smart (if available) -> Off`) and updates upcoming slots.
    pub fn toggle_shuffle(
        &mut self,
        seed: u64,
        profile: Option<&ListenerTasteProfile>,
    ) -> ShuffleMode {
        self.toggle_shuffle_with_traits(seed, profile, None)
    }

    pub fn toggle_shuffle_with_traits(
        &mut self,
        seed: u64,
        profile: Option<&ListenerTasteProfile>,
        traits_by_id: Option<&HashMap<String, SongTraits>>,
    ) -> ShuffleMode {
        let next = self.shuffle_mode.next(self.smart_available);
        self.set_shuffle_mode_with_traits(next, seed, profile, traits_by_id);
        self.shuffle_mode
    }

    pub fn set_shuffle_mode(
        &mut self,
        target: ShuffleMode,
        seed: u64,
        profile: Option<&ListenerTasteProfile>,
    ) {
        self.set_shuffle_mode_with_traits(target, seed, profile, None);
    }

    pub fn set_shuffle_mode_with_traits(
        &mut self,
        target: ShuffleMode,
        seed: u64,
        profile: Option<&ListenerTasteProfile>,
        traits_by_id: Option<&HashMap<String, SongTraits>>,
    ) {
        let effective = if target == ShuffleMode::Smart && !self.smart_available {
            ShuffleMode::Off
        } else {
            target
        };
        if effective == self.shuffle_mode {
            return;
        }
        let Some(cur) = self.current_index else {
            self.shuffle_mode = effective;
            self.bump_revision();
            return;
        };

        let head = self.items[..=cur].to_vec();
        let mut tail = self.items[cur + 1..].to_vec();

        match (self.shuffle_mode, effective) {
            (ShuffleMode::Off, ShuffleMode::On) => {
                self.shuffle_upcoming(&mut tail, seed, profile, traits_by_id);
            }
            (ShuffleMode::Off, ShuffleMode::Smart) => {
                self.shuffle_upcoming(&mut tail, seed, profile, traits_by_id);
            }
            (ShuffleMode::On, ShuffleMode::Smart) => {
                // Keep current shuffled context slots ready for Smart recommendations insertion.
            }
            (ShuffleMode::On | ShuffleMode::Smart, ShuffleMode::Off) => {
                self.strip_unkept_smart_picks(&mut tail);
                self.restore_upcoming_order(&mut tail);
            }
            _ => {}
        }

        let mut rebuilt = head;
        rebuilt.extend(tail);
        self.items = rebuilt;
        self.shuffle_mode = effective;
        self.bump_revision();
    }

    fn shuffle_upcoming(
        &mut self,
        tail: &mut [QueuedTrack],
        seed: u64,
        profile: Option<&ListenerTasteProfile>,
        traits_by_id: Option<&HashMap<String, SongTraits>>,
    ) {
        let context_count = tail.iter().filter(|i| i.tier == QueueTier::Context).count();
        let move_autoplay = context_count < 2;

        let slots: Vec<usize> = tail
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.tier == QueueTier::Context || (move_autoplay && item.tier != QueueTier::User)
            })
            .map(|(i, _)| i)
            .collect();

        let original: Vec<QueuedTrack> = slots.iter().map(|&idx| tail[idx].clone()).collect();
        self.unshuffled_order = original.clone();
        if original.len() < 2 {
            return;
        }

        let mut ordered = order_items_artist_spaced(&original, seed, profile);
        if let Some(map) = traits_by_id {
            smooth_slice_by_traits(&mut ordered, None, map, |item| &item.track);
        }
        if ordered
            .iter()
            .zip(original.iter())
            .all(|(a, b)| a.queue_item_id == b.queue_item_id)
        {
            ordered.reverse();
        }
        for (&slot, item) in slots.iter().zip(ordered.into_iter()) {
            tail[slot] = item;
        }
    }

    fn strip_unkept_smart_picks(&self, tail: &mut Vec<QueuedTrack>) {
        tail.retain(|item| !item.smart_shuffle || self.kept_smart_ids.contains(&item.track.id));
    }

    fn restore_upcoming_order(&mut self, tail: &mut [QueuedTrack]) {
        if self.unshuffled_order.is_empty() {
            return;
        }
        let saved_ids: HashSet<String> = self
            .unshuffled_order
            .iter()
            .map(|i| i.track.id.clone())
            .collect();
        let slots: Vec<usize> = tail
            .iter()
            .enumerate()
            .filter(|(_, item)| saved_ids.contains(&item.track.id) && !item.smart_shuffle)
            .map(|(i, _)| i)
            .collect();
        if slots.is_empty() {
            return;
        }

        let mut positions: HashMap<String, VecDeque<usize>> = HashMap::new();
        for (idx, item) in self.unshuffled_order.iter().enumerate() {
            positions
                .entry(item.track.id.clone())
                .or_default()
                .push_back(idx);
        }

        let mut movable: Vec<(usize, QueuedTrack)> = slots
            .iter()
            .map(|&slot| {
                let item = tail[slot].clone();
                let rank = positions
                    .get_mut(&item.track.id)
                    .and_then(|q| q.pop_front())
                    .unwrap_or(usize::MAX);
                (rank, item)
            })
            .collect();
        movable.sort_by_key(|(rank, _)| *rank);

        for (&slot, (_, item)) in slots.iter().zip(movable.into_iter()) {
            tail[slot] = item;
        }
        self.unshuffled_order.clear();
    }

    /// Interleaves up to one Smart Shuffle recommendation after every `SMART_SHUFFLE_EVERY` upcoming context songs.
    pub fn apply_smart_recommendations(
        &mut self,
        recommendations: Vec<Track>,
        hidden_track_ids: &HashSet<String>,
        hidden_artists: &HashSet<String>,
    ) -> usize {
        if self.shuffle_mode != ShuffleMode::Smart {
            return 0;
        }
        let Some(cur) = self.current_index else {
            return 0;
        };

        let mut existing_ids: HashSet<String> =
            self.items.iter().map(|i| i.track.id.clone()).collect();
        let mut picks = Vec::new();
        for rec in recommendations {
            let ak = artist_key(&rec.artist);
            if hidden_track_ids.contains(&rec.id) || hidden_artists.contains(&ak) {
                continue;
            }
            if existing_ids.insert(rec.id.clone()) {
                picks.push(self.alloc_item(rec, QueueTier::Autoplay, true));
            }
        }
        if picks.is_empty() {
            return 0;
        }

        let head = self.items[..=cur].to_vec();
        let mut tail = self.items[cur + 1..].to_vec();
        // Replace previous unkept smart picks cleanly before re-interleaving.
        self.strip_unkept_smart_picks(&mut tail);

        let mut rebuilt_tail = Vec::with_capacity(tail.len() + picks.len());
        let mut pick_iter = picks.into_iter();
        let mut ctx_seen = 0usize;
        let mut inserted = 0usize;

        for item in tail {
            let is_context = item.tier == QueueTier::Context && !item.smart_shuffle;
            rebuilt_tail.push(item);
            if is_context {
                ctx_seen += 1;
                if ctx_seen % SMART_SHUFFLE_EVERY == 0 {
                    if let Some(pick) = pick_iter.next() {
                        rebuilt_tail.push(pick);
                        inserted += 1;
                    }
                }
            }
        }

        let mut rebuilt = head;
        rebuilt.extend(rebuilt_tail);
        self.items = rebuilt;
        if inserted > 0 {
            self.bump_revision();
        }
        inserted
    }

    /// Replaces non-smart AutoPlay slots strictly after `current_index + 1` in-place after skip steering.
    pub fn steer_upcoming_autoplay(&mut self, ordered: Vec<Track>) -> bool {
        let Some(cur) = self.current_index else {
            return false;
        };
        let first_steerable = cur + 2;
        if first_steerable >= self.items.len() {
            return false;
        }

        let slots: Vec<usize> = (first_steerable..self.items.len())
            .filter(|&i| {
                let item = &self.items[i];
                item.tier == QueueTier::Autoplay && !item.smart_shuffle
            })
            .collect();
        if slots.len() < 2 || ordered.len() != slots.len() {
            return false;
        }
        let unchanged = slots
            .iter()
            .zip(ordered.iter())
            .all(|(&slot, t)| self.items[slot].track.id == t.id);
        if unchanged {
            return false;
        }

        for (&slot, track) in slots.iter().zip(ordered.into_iter()) {
            let next_id = self.next_item_id;
            self.next_item_id = self.next_item_id.saturating_add(1);
            self.items[slot] = QueuedTrack {
                queue_item_id: next_id,
                track,
                tier: QueueTier::Autoplay,
                smart_shuffle: false,
            };
        }
        self.bump_revision();
        true
    }

    /// Selects up to `MAX_AUTOPLAY_SEEDS` distinct-artist tracks from the active queue + session history.
    pub fn autoplay_seeds(&self, session: &SessionContext) -> Vec<Track> {
        let mut base = Vec::new();
        let mut seen_artists = HashSet::new();
        let up_to = self
            .current_index
            .map(|i| (i + 1).min(self.items.len()))
            .unwrap_or(self.items.len());

        for item in self.items[..up_to].iter().rev() {
            let ak = Self::track_artist_key(&item.track);
            if seen_artists.insert(ak) {
                base.push(item.track.clone());
                if base.len() >= MAX_AUTOPLAY_SEEDS {
                    break;
                }
            }
        }
        if base.is_empty() {
            return base;
        }

        let anchor = base[0].clone();
        let anchor_artist = Self::track_artist_key(&anchor);
        let mut others: Vec<Track> = Vec::new();
        let mut other_artists = HashSet::from([anchor_artist.clone()]);

        for t in base
            .into_iter()
            .skip(1)
            .filter(|t| !session.skipped_ids.contains(&t.id))
            .chain(session.played_through_tracks.iter().cloned())
        {
            if t.id == anchor.id {
                continue;
            }
            let ak = Self::track_artist_key(&t);
            if other_artists.insert(ak) {
                others.push(t);
            }
        }

        if session.autoplay_skip_streak >= 2 {
            if let Some(leader) = session
                .played_through_tracks
                .iter()
                .find(|t| t.id != anchor.id)
                .cloned()
            {
                let mut out = vec![leader.clone(), anchor];
                for t in others {
                    if t.id != leader.id && out.len() < MAX_AUTOPLAY_SEEDS {
                        out.push(t);
                    }
                }
                return out;
            }
        }

        let mut out = vec![anchor];
        out.extend(others.into_iter().take(MAX_AUTOPLAY_SEEDS - 1));
        out
    }
    /// Orders `tracks` smoothly across adjacent acoustic transitions when `SongTraits` exist.
    pub fn smooth_tracks_by_traits(
        mut tracks: Vec<Track>,
        anchor: Option<&Track>,
        traits_by_id: &HashMap<String, SongTraits>,
    ) -> Vec<Track> {
        smooth_slice_by_traits(&mut tracks, anchor, traits_by_id, |t| t);
        tracks
    }
}


#[cfg(test)]
mod tests;
