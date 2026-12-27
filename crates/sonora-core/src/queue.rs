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

/// Shared one-pass transition smoother (matching `QueueEngine.smoothed` with `JARRING = 0.55`):
/// swaps `(i, i + 1)` only when transition roughness is jarring, the swap meaningfully reduces
/// local roughness (`> 0.05`), and it introduces no adjacent same-artist repeat.
pub fn smooth_slice_by_traits<T, F>(
    items: &mut [T],
    anchor: Option<&Track>,
    traits_by_id: &HashMap<String, SongTraits>,
    track_of: F,
) where
    F: Fn(&T) -> &Track,
{
    if items.len() < 3 || traits_by_id.is_empty() {
        return;
    }
    let tr_at = |s: &[T], idx: isize| -> Option<&SongTraits> {
        if idx == -1 {
            anchor.and_then(|a| traits_by_id.get(&a.id))
        } else if idx >= 0 && (idx as usize) < s.len() {
            traits_by_id.get(&track_of(&s[idx as usize]).id)
        } else {
            None
        }
    };
    let rough_pair = |s: &[T], a: isize, b: isize| -> f64 {
        roughness(tr_at(s, a), tr_at(s, b))
    };
    let same_artist = |s: &[T], a: isize, b: isize| -> bool {
        let ta = if a == -1 {
            anchor
        } else if a >= 0 && (a as usize) < s.len() {
            Some(track_of(&s[a as usize]))
        } else {
            None
        };
        let tb = if b == -1 {
            anchor
        } else if b >= 0 && (b as usize) < s.len() {
            Some(track_of(&s[b as usize]))
        } else {
            None
        };
        matches!((ta, tb), (Some(x), Some(y)) if PlaybackQueueEngine::track_artist_key(x) == PlaybackQueueEngine::track_artist_key(y))
    };

    for i in 1..(items.len() - 1) {
        let ii = i as isize;
        if rough_pair(items, ii - 1, ii) < TRAIT_JARRING_THRESHOLD {
            continue;
        }
        let now = rough_pair(items, ii - 1, ii)
            + rough_pair(items, ii, ii + 1)
            + rough_pair(items, ii + 1, ii + 2);
        items.swap(i, i + 1);
        let swapped = rough_pair(items, ii - 1, ii)
            + rough_pair(items, ii, ii + 1)
            + rough_pair(items, ii + 1, ii + 2);
        let clash = same_artist(items, ii - 1, ii)
            || same_artist(items, ii, ii + 1)
            || same_artist(items, ii + 1, ii + 2);
        if swapped >= now - 0.05 || clash {
            items.swap(i, i + 1);
        }
    }
}

/// Orders queued items evenly by artist with fatigue/affinity weighting, then enforces adjacent spacing.
fn order_items_artist_spaced(
    items: &[QueuedTrack],
    seed: u64,
    profile: Option<&ListenerTasteProfile>,
) -> Vec<QueuedTrack> {
    if items.len() < 2 {
        return items.to_vec();
    }
    let mut rng = SplitMix64::new(seed);
    let mut by_artist: HashMap<String, Vec<QueuedTrack>> = HashMap::new();
    for item in items {
        by_artist
            .entry(PlaybackQueueEngine::track_artist_key(&item.track))
            .or_default()
            .push(item.clone());
    }

    let mut artist_keys: Vec<String> = by_artist.keys().cloned().collect();
    artist_keys.sort();

    let push_weight = |track: &Track| -> f64 {
        let Some(p) = profile else {
            return 0.0;
        };
        let aff = p.song_affinity(&track.id);
        let aff_term = if aff < 0.0 {
            -aff * SKIPPED_PUSH
        } else {
            -aff * LOVED_PULL
        };
        p.fatigue(&track.id) * FATIGUE_PUSH + aff_term - p.song_repeats(&track.id) * LOVED_PULL
    };

    let mut placed: Vec<(f64, QueuedTrack)> = Vec::with_capacity(items.len());
    for ak in artist_keys {
        let mut group = by_artist.remove(&ak).unwrap_or_default();
        let n = group.len() as f64;
        let start = rng.next_f64() / n;
        rng.shuffle_slice(&mut group);
        group.sort_by(|a, b| {
            push_weight(&a.track)
                .partial_cmp(&push_weight(&b.track))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (i, item) in group.into_iter().enumerate() {
            let jitter = (rng.next_f64() - 0.5) * 0.2 / n;
            let score = start + (i as f64) / n + jitter + push_weight(&item.track);
            placed.push((score, item));
        }
    }

    placed.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let ordered: Vec<QueuedTrack> = placed.into_iter().map(|(_, item)| item).collect();
    space_same_artist_neighbors(ordered)
}

fn space_same_artist_neighbors(ordered: Vec<QueuedTrack>) -> Vec<QueuedTrack> {
    let mut out: Vec<QueuedTrack> = Vec::with_capacity(ordered.len());
    let mut waiting: Vec<QueuedTrack> = Vec::new();

    for item in ordered {
        let k = PlaybackQueueEngine::track_artist_key(&item.track);
        let same_as_last = out
            .last()
            .is_some_and(|prev| PlaybackQueueEngine::track_artist_key(&prev.track) == k);
        if same_as_last {
            waiting.push(item);
        } else {
            out.push(item);
            if let Some(pos) = waiting
                .iter()
                .position(|w| PlaybackQueueEngine::track_artist_key(&w.track) != k)
            {
                out.push(waiting.remove(pos));
            }
        }
    }

    for item in waiting {
        let k = PlaybackQueueEngine::track_artist_key(&item.track);
        let insert_idx = (0..=out.len())
            .find(|&i| {
                let left_ok =
                    i == 0 || PlaybackQueueEngine::track_artist_key(&out[i - 1].track) != k;
                let right_ok =
                    i == out.len() || PlaybackQueueEngine::track_artist_key(&out[i].track) != k;
                left_ok && right_ok
            })
            .unwrap_or(out.len());
        out.insert(insert_idx, item);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, artist: &str) -> Track {
        Track {
            id: id.into(),
            title: format!("Title {id}"),
            artist: artist.into(),
            artist_id: None,
            album_name: Some("Album".into()),
            album_id: None,
            duration_ms: Some(180_000),
            duration_text: Some("3:00".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[test]
    fn shuffle_preserves_anchor_and_user_slots_and_restores_exact_order() {
        let mut q = PlaybackQueueEngine::default();
        let list = vec![
            track("a", "Artist A"),
            track("b", "Artist B"),
            track("a", "Artist A"), // duplicate track id handled accurately
            track("c", "Artist C"),
            track("d", "Artist D"),
        ];
        q.replace_with_list(list, 0, Some("PL1".into()), true);
        q.enqueue_next(vec![track("u1", "Manual User")]);

        assert_eq!(q.items().len(), 6);
        assert_eq!(q.items()[1].track.id, "u1");

        let mode = q.toggle_shuffle(42, None);
        assert_eq!(mode, ShuffleMode::On);
        // Active anchor & manual user item stay pinned at indices 0 and 1
        assert_eq!(q.items()[0].track.id, "a");
        assert_eq!(q.items()[1].track.id, "u1");
        assert_eq!(q.items()[1].tier, QueueTier::User);

        // Turn shuffle to Smart then Off -> restores pre-shuffle order cleanly
        assert_eq!(q.toggle_shuffle(42, None), ShuffleMode::Smart);
        assert_eq!(q.toggle_shuffle(42, None), ShuffleMode::Off);
        let ids: Vec<&str> = q.items().iter().map(|i| i.track.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "u1", "b", "a", "c", "d"]);
    }

    #[test]
    fn smart_shuffle_interleaves_every_four_and_strips_unkept_on_off() {
        let mut q = PlaybackQueueEngine::default();
        let list: Vec<Track> = (0..9).map(|i| track(&format!("c{i}"), &format!("Art{i}"))).collect();
        q.replace_with_list(list, 0, Some("PL_OWN".into()), true);
        q.set_shuffle_mode(ShuffleMode::Smart, 99, None);

        let recs = vec![
            track("c3", "Art3"), // already in queue -> skipped
            track("hidden_song", "Hidden"),
            track("s1", "Rec 1"),
            track("s2", "Rec 2"),
            track("s3", "Rec 3"),
        ];
        let hidden_ids = HashSet::from(["hidden_song".to_string()]);
        let hidden_artists = HashSet::new();
        let inserted = q.apply_smart_recommendations(recs, &hidden_ids, &hidden_artists);
        assert_eq!(inserted, 2); // 8 upcoming context songs -> positions after 4 and 8

        let smart_ids: Vec<&str> = q
            .items()
            .iter()
            .filter(|i| i.smart_shuffle)
            .map(|i| i.track.id.as_str())
            .collect();
        assert_eq!(smart_ids, vec!["s1", "s2"]);

        // Keep "s1" permanently before turning Smart Shuffle off
        q.keep_smart_track("s1");
        q.set_shuffle_mode(ShuffleMode::Off, 99, None);
        let remaining_ids: Vec<&str> = q.items().iter().map(|i| i.track.id.as_str()).collect();
        assert!(remaining_ids.contains(&"s1"));
        assert!(!remaining_ids.contains(&"s2"));
    }

    #[test]
    fn play_next_preserves_fifo_and_duplicate_occurrences() {
        let mut q = PlaybackQueueEngine::default();
        q.replace_with_list(vec![track("a", "A"), track("b", "B")], 0, None, false);
        q.enqueue_last(vec![track("z", "Z")]);
        q.enqueue_next(vec![track("x", "X")]);
        q.enqueue_next(vec![track("x", "X"), track("y", "Y")]);
        let snapshot = q.snapshot();
        assert_eq!(snapshot.items.iter().map(|item| item.track.id.as_str()).collect::<Vec<_>>(), vec!["a", "x", "x", "y", "b", "z"]);
        assert_ne!(snapshot.items[1].queue_item_id, snapshot.items[2].queue_item_id);
        q.remove_at(2);
        assert_eq!(q.snapshot().items[1].queue_item_id, snapshot.items[1].queue_item_id);
        assert_eq!(q.clear_upcoming(), 4);
        assert_eq!(q.current_track().unwrap().id, "a");
    }

    #[test]
    fn repeat_and_previous_follow_exact_boundaries() {
        let mut q = PlaybackQueueEngine::default();
        q.replace_with_list(vec![track("1", "A"), track("2", "B")], 0, None, false);

        q.set_repeat(RepeatMode::One);
        assert_eq!(q.step_next(true).unwrap().id, "1");
        assert_eq!(q.step_next(false).unwrap().id, "2");

        // > 3000ms restarts track 2
        assert_eq!(
            q.step_previous(4_500),
            StepPreviousOutcome::RestartCurrent(track("2", "B"))
        );
        // <= 3000ms switches back to index 0
        assert_eq!(
            q.step_previous(1_200),
            StepPreviousOutcome::Switched(0, track("1", "A"))
        );

        q.set_repeat(RepeatMode::All);
        assert_eq!(
            q.step_previous(0),
            StepPreviousOutcome::RestartCurrent(track("1", "A"))
        );
        assert_eq!(q.step_next(false).unwrap().id, "2");
        assert_eq!(q.step_next(false).unwrap().id, "1");
    }

    #[test]
    fn move_and_remove_keep_current_index_consistent() {
        let mut q = PlaybackQueueEngine::default();
        q.replace_with_list(
            vec![track("0", "A"), track("1", "B"), track("2", "C")],
            1,
            None,
            false,
        );
        assert!(q.move_item(0, 2));
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(q.current_track().unwrap().id, "1");

        // Removing active track transitions cleanly to the next available song
        let changed = q.remove_at(0);
        assert!(matches!(changed, Some(Some(ref t)) if t.id == "2"));
        assert_eq!(q.current_index(), Some(0));
    }

    #[test]
    fn autoplay_skip_streak_promotes_last_played_through_seed() {
        let mut q = PlaybackQueueEngine::default();
        q.replace_with_list(vec![track("cur", "Karan Aujla")], 0, None, false);
        let mut sess = SessionContext::default();
        sess.autoplay_skip_streak = 2;
        sess.played_through_tracks.push(track("good", "Diljit Dosanjh"));

        let seeds = q.autoplay_seeds(&sess);
        assert_eq!(seeds[0].id, "good");
        assert_eq!(seeds[1].id, "cur");
    }

    #[test]
    fn trait_smoother_eases_jarring_transition_without_artist_clash() {
        let mut traits = HashMap::new();
        // t0 (calm 90bpm) -> t1 (intense 175bpm) is jarring; t2 (calm 94bpm) flows after t0.
        traits.insert("t0".to_string(), SongTraits::new(Some(90.0), Some(8), Some(false), 0.25, 1));
        traits.insert("t1".to_string(), SongTraits::new(Some(175.0), Some(2), Some(true), 0.95, 1));
        traits.insert("t2".to_string(), SongTraits::new(Some(94.0), Some(9), Some(false), 0.30, 1));
        traits.insert("t3".to_string(), SongTraits::new(Some(168.0), Some(3), Some(true), 0.85, 1));

        let smoothed = PlaybackQueueEngine::smooth_tracks_by_traits(
            vec![
                track("t0", "Artist Zero"),
                track("t1", "Artist One"),
                track("t2", "Artist Two"),
                track("t3", "Artist Three"),
            ],
            None,
            &traits,
        );
        assert_eq!(smoothed[1].id, "t2");
        assert_eq!(smoothed[2].id, "t1");
    }

    #[test]
    fn preserve_shuffle_keeps_selected_track_and_shuffles_rest() {
        let mut q = PlaybackQueueEngine::default();
        let list: Vec<Track> = (0..6)
            .map(|i| track(&format!("p{i}"), &format!("Artist {i}")))
            .collect();
        q.replace_with_list(list.clone(), 0, Some("PL".into()), false);
        assert_eq!(q.toggle_shuffle(7, None), ShuffleMode::On);

        let active = q.replace_with_list_options(
            list,
            3,
            Some("PL".into()),
            false,
            true,
            false,
            99,
            None,
            None,
        );
        assert_eq!(active.unwrap().id, "p3");
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(q.shuffle_mode(), ShuffleMode::On);
        assert_eq!(q.items().len(), 6);

        // Turning shuffle off restores the remaining rotated order cleanly.
        assert_eq!(q.toggle_shuffle(99, None), ShuffleMode::Off);
        let ids: Vec<&str> = q.items().iter().map(|i| i.track.id.as_str()).collect();
        assert_eq!(ids, vec!["p3", "p4", "p5", "p0", "p1", "p2"]);
    }

    #[test]
    fn start_shuffled_revision_replace_upcoming_patch_and_persist_round_trip() {
        let mut q = PlaybackQueueEngine::default();
        let list: Vec<Track> = (0..5)
            .map(|i| track(&format!("s{i}"), &format!("Artist {i}")))
            .collect();
        let first = q.replace_with_list_options(list, 0, None, false, false, true, 42, None, None);
        assert!(first.is_some());
        assert_eq!(q.shuffle_mode(), ShuffleMode::On);
        let r_start = q.revision();
        assert!(r_start >= 1);

        q.enqueue_next(vec![track("u1", "User 1")]);
        let r_enq = q.revision();
        assert!(r_enq > r_start);

        let epoch_before_patch = q.epoch();
        let mut patches = HashMap::new();
        patches.insert("u1".to_string(), (Some(245_000), Some("4:05".to_string())));
        let mut blank = track("blank", "Blank");
        blank.duration_ms = None;
        blank.duration_text = None;
        q.enqueue_last(vec![blank]);
        patches.insert("blank".to_string(), (Some(123_000), Some("2:03".to_string())));
        assert!(q.patch_tracks(&patches));
        assert_eq!(q.epoch(), epoch_before_patch);
        assert!(q.revision() > r_enq);
        let patched = q.items().iter().find(|i| i.track.id == "blank").unwrap();
        assert_eq!(patched.track.duration_ms, Some(123_000));
        assert_eq!(patched.track.duration_text.as_deref(), Some("2:03"));

        let persisted = q.export_persisted(54_321);
        let raw = serde_json::to_string(&persisted).expect("serialize persisted queue");
        let parsed: PersistedQueueState = serde_json::from_str(&raw).expect("deserialize");
        let mut restored = PlaybackQueueEngine::default();
        restored.restore_persisted(parsed);
        assert_eq!(restored.snapshot().items, q.snapshot().items);
        assert_eq!(restored.current_index(), q.current_index());
        assert_eq!(restored.shuffle_mode(), ShuffleMode::On);
        assert_eq!(restored.revision(), q.revision());

        // Replace upcoming keeps active track & epoch unchanged while bumping revision.
        let r_before = restored.revision();
        let e_before = restored.epoch();
        assert_eq!(restored.replace_upcoming(vec![track("r1", "Room 1")]), 1);
        assert_eq!(restored.epoch(), e_before);
        assert!(restored.revision() > r_before);
        assert_eq!(restored.items().len(), 2);
        assert_eq!(restored.items()[1].track.id, "r1");
    }
}
