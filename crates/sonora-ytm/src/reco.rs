use crate::social::clean_title_key;
use serde::{Deserialize, Serialize};
use sonora_model::Track;
use std::collections::{HashMap, HashSet, VecDeque};

const ARTIST_GAP: usize = 3;
const SLACK: f64 = 0.15;
const AGREE_BONUS: f64 = 0.35;
const FAMILIAR_BONUS: f64 = 0.15;
const SKIP_MS: i64 = 30_000;
const HALF_LIFE_MS: f64 = 45.0 * 24.0 * 60.0 * 60.0 * 1000.0;
const FATIGUE_MS: f64 = 8.0 * 60.0 * 60.0 * 1000.0;
const REPEAT_WITHIN_MS: i64 = 6 * 60 * 60 * 1000;
const LEARNING_RATE: f64 = 0.05;
const L2_REG: f64 = 0.001;
const HABIT_RATE: f64 = 0.02;

const START_WEIGHTS: [f64; 16] = [
    0.2,  // bias
    1.6,  // radio's own rank (1 at top)
    0.9,  // log-scaled artist play count
    1.2,  // artist completion rate (-0.5..0.5)
    -2.2, // skipped this song before
    1.0,  // liked song
    -0.5, // looks like video upload
    -0.6, // alternate version (live/slowed/cover/remix)
    0.3,  // never played novelty
    0.8,  // time-decayed artist affinity
    -1.6, // artist skipped in current session
    0.5,  // artist played through in current session
    0.4,  // time-of-day lift
    -0.8, // 8h replay fatigue
    1.2,  // song's own engagement score
    0.8,  // played again within 6h (repeat signal)
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TasteModelState {
    pub weights: Vec<f64>,
    pub learned: u32,
    pub new_artist_rate: f64,
    pub known_artist_rate: f64,
}

impl Default for TasteModelState {
    fn default() -> Self {
        Self {
            weights: START_WEIGHTS.to_vec(),
            learned: 0,
            new_artist_rate: 0.5,
            known_artist_rate: 0.7,
        }
    }
}

impl TasteModelState {
    pub fn normalized_weights(&self) -> [f64; 16] {
        let mut out = START_WEIGHTS;
        for (i, w) in self.weights.iter().take(16).enumerate() {
            if w.is_finite() {
                out[i] = *w;
            }
        }
        out
    }

    pub fn discovery_share(&self) -> f64 {
        let ratio = (self.new_artist_rate + 0.1) / (self.known_artist_rate + 0.1);
        let start = (0.5 + 0.1) / (0.7 + 0.1);
        (0.30 * ratio / start).clamp(0.10, 0.50)
    }

    pub fn observe_habit(&mut self, familiar_artist: bool, played_through: bool) {
        let x = if played_through { 1.0 } else { 0.0 };
        if familiar_artist {
            self.known_artist_rate += HABIT_RATE * (x - self.known_artist_rate);
        } else {
            self.new_artist_rate += HABIT_RATE * (x - self.new_artist_rate);
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlaySignal<'a> {
    pub track: &'a Track,
    pub played_at_ms: i64,
    pub heard_ms: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct SessionContext {
    pub skipped_artists: HashMap<String, usize>,
    pub played_through_artists: HashSet<String>,
    pub skipped_ids: HashSet<String>,
    pub played_through_tracks: Vec<Track>,
    pub autoplay_skip_streak: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedMix {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone)]
pub struct ListenerTasteProfile {
    artist_plays: HashMap<String, usize>,
    artist_finished_sum: HashMap<String, f64>,
    artist_decayed: HashMap<String, f64>,
    artist_by_part: HashMap<String, [f64; 4]>,
    part_totals: [f64; 4],
    song_plays: HashMap<String, usize>,
    song_skips: HashMap<String, usize>,
    song_decayed: HashMap<String, f64>,
    song_repeats: HashMap<String, f64>,
    last_played_ms: HashMap<String, i64>,
    liked_ids: HashSet<String>,
    liked_artists: HashMap<String, usize>,
    max_artist_plays: usize,
    max_artist_decayed: f64,
    now_ms: i64,
}

impl ListenerTasteProfile {
    pub fn build(
        plays_newest_first: &[PlaySignal<'_>],
        liked_tracks: &[Track],
        liked_ids: &HashSet<String>,
        now_ms: i64,
    ) -> Self {
        let mut artist_plays: HashMap<String, usize> = HashMap::new();
        let mut artist_finished_sum: HashMap<String, f64> = HashMap::new();
        let mut artist_decayed: HashMap<String, f64> = HashMap::new();
        let mut artist_by_part: HashMap<String, [f64; 4]> = HashMap::new();
        let mut part_totals = [0.0f64; 4];
        let mut song_plays: HashMap<String, usize> = HashMap::new();
        let mut song_skips: HashMap<String, usize> = HashMap::new();
        let mut song_decayed: HashMap<String, f64> = HashMap::new();
        let mut song_repeats: HashMap<String, f64> = HashMap::new();
        let mut last_played_ms: HashMap<String, i64> = HashMap::new();
        let mut next_play_ms: HashMap<String, i64> = HashMap::new();

        for p in plays_newest_first {
            let a = artist_key(&p.track.artist);
            let age_ms = (now_ms - p.played_at_ms).max(0) as f64;
            let decay = 0.5f64.powf(age_ms / HALF_LIFE_MS);
            let dur_ms = p
                .track
                .duration_ms
                .or_else(|| {
                    p.track
                        .duration_text
                        .as_deref()
                        .and_then(sonora_model::parse_duration_ms)
                })
                .map(|v| v as i64);

            let (done_ratio, engaged) = match p.heard_ms {
                None | Some(..=0) => (0.65, 0.60),
                Some(h) if h < SKIP_MS => (0.15, -0.55),
                Some(h) => {
                    let ratio = match dur_ms {
                        Some(d) if d > 0 => (h as f64 / d as f64).clamp(0.0, 1.0),
                        _ => 0.85,
                    };
                    (ratio, 0.25 + ratio)
                }
            };

            *song_plays.entry(p.track.id.clone()).or_insert(0) += 1;
            if let Some(h) = p.heard_ms {
                if h > 0 && h < SKIP_MS {
                    *song_skips.entry(p.track.id.clone()).or_insert(0) += 1;
                }
            }
            *song_decayed.entry(p.track.id.clone()).or_insert(0.0) += decay * engaged;

            if let Some(&later) = next_play_ms.get(&p.track.id) {
                let gap = later - p.played_at_ms;
                if engaged > 0.0 && gap > 0 && gap <= REPEAT_WITHIN_MS {
                    *song_repeats.entry(p.track.id.clone()).or_insert(0.0) += decay;
                }
            }
            next_play_ms.insert(p.track.id.clone(), p.played_at_ms);

            last_played_ms
                .entry(p.track.id.clone())
                .and_modify(|v| *v = (*v).max(p.played_at_ms))
                .or_insert(p.played_at_ms);

            if !a.is_empty() {
                *artist_plays.entry(a.clone()).or_insert(0) += 1;
                *artist_finished_sum.entry(a.clone()).or_insert(0.0) += done_ratio;
                *artist_decayed.entry(a.clone()).or_insert(0.0) += decay * engaged;
                if engaged > 0.0 {
                    let part = day_part_utc(p.played_at_ms);
                    artist_by_part.entry(a).or_insert([0.0; 4])[part] += decay;
                    part_totals[part] += decay;
                }
            }
        }

        let mut liked_artists: HashMap<String, usize> = HashMap::new();
        for t in liked_tracks {
            let a = artist_key(&t.artist);
            if !a.is_empty() {
                *liked_artists.entry(a).or_insert(0) += 1;
            }
        }

        let max_artist_plays = artist_plays.values().copied().max().unwrap_or(0);
        let max_artist_decayed = artist_decayed
            .values()
            .copied()
            .fold(0.0f64, f64::max)
            .max(0.0);

        Self {
            artist_plays,
            artist_finished_sum,
            artist_decayed,
            artist_by_part,
            part_totals,
            song_plays,
            song_skips,
            song_decayed,
            song_repeats,
            last_played_ms,
            liked_ids: liked_ids.clone(),
            liked_artists,
            max_artist_plays,
            max_artist_decayed,
            now_ms,
        }
    }

    pub fn knows_artist(&self, artist: &str) -> bool {
        let k = artist_key(artist);
        self.artist_plays.contains_key(&k) || self.liked_artists.contains_key(&k)
    }

    pub fn fatigue(&self, video_id: &str) -> f64 {
        let Some(&last) = self.last_played_ms.get(video_id) else {
            return 0.0;
        };
        let since = (self.now_ms - last).max(0) as f64;
        (-since / FATIGUE_MS).exp()
    }

    pub fn song_affinity(&self, video_id: &str) -> f64 {
        self.song_decayed
            .get(video_id)
            .map(|&v| (v / 2.5).tanh())
            .unwrap_or(0.0)
    }

    pub fn song_repeats(&self, video_id: &str) -> f64 {
        self.song_repeats
            .get(video_id)
            .map(|&v| 1.0 - (-v / 1.5).exp())
            .unwrap_or(0.0)
    }

    fn time_of_day_lift(&self, artist: &str) -> f64 {
        let k = artist_key(artist);
        let Some(parts) = self.artist_by_part.get(&k) else {
            return 0.0;
        };
        let total: f64 = parts.iter().sum();
        let all: f64 = self.part_totals.iter().sum();
        if total < 4.0 || all <= 0.0 {
            return 0.0;
        }
        let part = day_part_utc(self.now_ms);
        ((parts[part] / total - self.part_totals[part] / all) * 2.0).clamp(-1.0, 1.0)
    }

    fn features(&self, track: &Track, radio_rank: f64, session: &SessionContext) -> [f64; 16] {
        let a = artist_key(&track.artist);
        let plays = *self.artist_plays.get(&a).unwrap_or(&0);
        let finished = if plays > 0 {
            self.artist_finished_sum.get(&a).copied().unwrap_or(0.0) / plays as f64
        } else {
            0.5
        };
        let plays_norm = if self.max_artist_plays > 0 {
            (1.0 + plays as f64).ln() / (1.0 + self.max_artist_plays as f64).ln()
        } else {
            0.0
        };
        let artist_aff = if self.max_artist_decayed > 1e-12 {
            let v = self.artist_decayed.get(&a).copied().unwrap_or(0.0).max(0.0);
            (v.ln_1p() / self.max_artist_decayed.ln_1p()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let song_skips = if *self.song_skips.get(&track.id).unwrap_or(&0) > 0 {
            1.0
        } else {
            0.0
        };
        let liked = if self.liked_ids.contains(&track.id) {
            1.0
        } else {
            0.0
        };
        let looks_video = if track
            .thumbnail_url
            .as_deref()
            .is_some_and(|u| u.contains("i.ytimg.com"))
            && track.album_id.is_none()
        {
            1.0
        } else {
            0.0
        };
        let is_ver = if is_version_upload(&track.title) {
            1.0
        } else {
            0.0
        };
        let never_played = if *self.song_plays.get(&track.id).unwrap_or(&0) == 0 {
            1.0
        } else {
            0.0
        };
        let sess_skips = (*session.skipped_artists.get(&a).unwrap_or(&0)).min(2) as f64 / 2.0;
        let sess_through = if session.played_through_artists.contains(&a) {
            1.0
        } else {
            0.0
        };
        let tod_lift = self.time_of_day_lift(&track.artist);
        let fatigue = self.fatigue(&track.id);
        let song_aff = self.song_affinity(&track.id);
        let repeats = self.song_repeats(&track.id);

        [
            1.0,
            radio_rank,
            plays_norm,
            finished - 0.5,
            song_skips,
            liked,
            looks_video,
            is_ver,
            never_played,
            artist_aff,
            sess_skips,
            sess_through,
            tod_lift,
            fatigue,
            song_aff,
            repeats,
        ]
    }

    pub fn score(
        &self,
        track: &Track,
        radio_rank: f64,
        session: &SessionContext,
        state: &TasteModelState,
    ) -> f64 {
        let x = self.features(track, radio_rank, session);
        let w = state.normalized_weights();
        let mut z = 0.0;
        for i in 0..16 {
            z += w[i] * x[i];
        }
        1.0 / (1.0 + (-z).exp())
    }

    pub fn learn(
        &self,
        state: &mut TasteModelState,
        track: &Track,
        played_through: bool,
        session: &SessionContext,
        radio_rank: f64,
        step_weight: f64,
    ) {
        let mut w = state.normalized_weights();
        let x = self.features(track, radio_rank, session);
        let p = self.score(track, radio_rank, session, state);
        let err = (if played_through { 1.0 } else { 0.0 }) - p;
        for i in 0..16 {
            w[i] += LEARNING_RATE * step_weight * (err * x[i] - L2_REG * w[i]);
        }
        state.weights = w.to_vec();
        state.learned = state.learned.saturating_add(1);
    }
}

pub fn artist_key(raw: &str) -> String {
    let primary = sonora_model::split_artists(raw)
        .into_iter()
        .next()
        .unwrap_or(raw);
    primary
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn is_version_upload(title: &str) -> bool {
    let low = title.to_lowercase();
    let version_markers = [
        "(live",
        "[live",
        "- live",
        "slowed",
        "sped up",
        "speed up",
        "nightcore",
        "reverb",
        "lofi",
        "lo-fi",
        "8d audio",
        "karaoke",
        "instrumental",
        "bass boosted",
        "(remix",
        "- remix",
        "[remix",
        "(acoustic",
        "- acoustic",
        "cover)",
    ];
    version_markers.iter().any(|m| low.contains(m))
}

/// Port of `:core/SongIdentity.distinct`: removes duplicate uploads or live/slowed clones of the same song,
/// keeping official album/audio uploads ahead of video uploads or versions.
pub fn distinct_song_identities(candidates: Vec<Track>, known: &[Track]) -> Vec<Track> {
    let mut seen_ids: HashSet<String> = known.iter().map(|t| t.id.clone()).collect();
    let mut seen_keys: HashMap<String, Vec<Track>> = HashMap::new();
    for t in known {
        let k = clean_title_key(&t.title);
        if !k.is_empty() {
            seen_keys.entry(k).or_default().push(t.clone());
        }
    }

    let mut ranked_idx: Vec<(usize, &Track)> = candidates.iter().enumerate().collect();
    ranked_idx.sort_by_key(|(i, t)| {
        let is_video = t
            .thumbnail_url
            .as_deref()
            .is_some_and(|u| u.contains("i.ytimg.com"))
            && t.album_id.is_none();
        (
            clean_title_key(&t.title),
            if is_video { 1u8 } else { 0u8 },
            if is_version_upload(&t.title) { 1u8 } else { 0u8 },
            *i,
        )
    });

    let mut keep_indices = HashSet::new();
    for (idx, t) in ranked_idx {
        if !seen_ids.insert(t.id.clone()) {
            continue;
        }
        let k = clean_title_key(&t.title);
        if k.is_empty() {
            keep_indices.insert(idx);
            continue;
        }
        let existing = seen_keys.entry(k).or_default();
        let same = existing.iter().any(|prev| {
            let same_artist = artist_key(&prev.artist) == artist_key(&t.artist);
            let same_len = match (prev.duration_ms, t.duration_ms) {
                (Some(a), Some(b)) if a > 0 && b > 0 => a.abs_diff(b) <= 6_000,
                _ => false,
            };
            same_artist || is_version_upload(&prev.title) || is_version_upload(&t.title) || same_len
        });
        if same {
            continue;
        }
        existing.push((*t).clone());
        keep_indices.insert(idx);
    }

    candidates
        .into_iter()
        .enumerate()
        .filter_map(|(i, t)| keep_indices.contains(&i).then_some(t))
        .collect()
}

/// Port of `QueueEngine.blend`: combines radios from multiple seeds with position weights and agreement bonus.
pub fn blend_radios(radios: Vec<Vec<Track>>, queue_context: &[Track]) -> Vec<Track> {
    if radios.len() <= 1 {
        return radios.into_iter().next().unwrap_or_default();
    }
    let known_artists: HashSet<String> = queue_context
        .iter()
        .map(|t| artist_key(&t.artist))
        .filter(|s| !s.is_empty())
        .collect();
    let mut scores: HashMap<String, f64> = HashMap::new();
    let mut seen_count: HashMap<String, usize> = HashMap::new();
    let mut songs: HashMap<String, Track> = HashMap::new();

    for (r_idx, list) in radios.into_iter().enumerate() {
        let weight = if r_idx == 0 { 1.0 } else { 0.65 };
        let mut dedup = Vec::new();
        let mut local_seen = HashSet::new();
        for t in list {
            if local_seen.insert(t.id.clone()) {
                dedup.push(t);
            }
        }
        let n = dedup.len().max(1) as f64;
        for (pos, track) in dedup.into_iter().enumerate() {
            let count = seen_count.entry(track.id.clone()).or_insert(0);
            let agreeing = *count as f64;
            *count += 1;
            songs.entry(track.id.clone()).or_insert_with(|| track.clone());
            let rank_score = weight * (1.0 - pos as f64 / n) + agreeing * AGREE_BONUS;
            *scores.entry(track.id).or_insert(0.0) += rank_score;
        }
    }

    let mut ranked: Vec<(String, f64)> = scores.into_iter().collect();
    ranked.sort_by(|(id_a, sc_a), (id_b, sc_b)| {
        let fam_a = songs
            .get(id_a)
            .map(|s| {
                if known_artists.contains(&artist_key(&s.artist)) {
                    FAMILIAR_BONUS
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        let fam_b = songs
            .get(id_b)
            .map(|s| {
                if known_artists.contains(&artist_key(&s.artist)) {
                    FAMILIAR_BONUS
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        (sc_b + fam_b)
            .partial_cmp(&(sc_a + fam_a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    ranked
        .into_iter()
        .filter_map(|(id, _)| songs.remove(&id))
        .collect()
}

/// Port of `QueueEngine.sequence`: orders scored candidates with artist spacing (`ARTIST_GAP = 3`),
/// album variety, and controlled discovery share.
pub fn sequence_up_next(
    candidates: Vec<Track>,
    before: &[Track],
    profile: &ListenerTasteProfile,
    session: &SessionContext,
    state: &TasteModelState,
) -> Vec<Track> {
    if candidates.len() <= 1 {
        return candidates;
    }
    let clean = distinct_song_identities(candidates, before);
    if clean.len() <= 1 {
        return clean;
    }
    let n = clean.len() as f64;
    let mut pool: Vec<(Track, f64)> = clean
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            let radio_rank = 1.0 - (i as f64 / n);
            let sc = profile.score(&t, radio_rank, session, state);
            (t, sc)
        })
        .collect();
    pool.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let discovery = state.discovery_share();
    let mut out = Vec::with_capacity(pool.len());
    let mut recent_artists: VecDeque<String> = before
        .iter()
        .rev()
        .take(ARTIST_GAP - 1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|t| artist_key(&t.artist))
        .collect();
    let mut last_album = before.last().and_then(|t| t.album_id.clone());
    let mut fresh_count = 0usize;

    while !pool.is_empty() {
        let keeps = |t: &Track, gap: usize| -> bool {
            let ak = artist_key(&t.artist);
            let recent_clash = !ak.is_empty()
                && recent_artists
                    .iter()
                    .rev()
                    .take(gap)
                    .any(|prev| prev == &ak);
            let album_clash = last_album
                .as_deref()
                .is_some_and(|la| t.album_id.as_deref() == Some(la));
            !recent_clash && !album_clash
        };

        let mut eligible: Vec<usize> = pool
            .iter()
            .enumerate()
            .filter(|(_, (t, _))| keeps(t, ARTIST_GAP - 1))
            .map(|(i, _)| i)
            .collect();
        if eligible.is_empty() {
            eligible = pool
                .iter()
                .enumerate()
                .filter(|(_, (t, _))| keeps(t, 1))
                .map(|(i, _)| i)
                .collect();
        }
        if eligible.is_empty() {
            eligible = (0..pool.len()).collect();
        }

        let best_idx = eligible[0];
        let best_score = pool[best_idx].1;
        let want_new = (fresh_count as f64) < discovery * (out.len() as f64);

        let chosen_idx = eligible
            .iter()
            .copied()
            .find(|&idx| {
                let (ref t, sc) = pool[idx];
                (!profile.knows_artist(&t.artist) == want_new) && (sc >= best_score - SLACK)
            })
            .unwrap_or(best_idx);

        let (song, _) = pool.remove(chosen_idx);
        if !profile.knows_artist(&song.artist) {
            fresh_count += 1;
        }
        let ak = artist_key(&song.artist);
        if !ak.is_empty() {
            recent_artists.push_back(ak);
            while recent_artists.len() > ARTIST_GAP {
                recent_artists.pop_front();
            }
        }
        last_album = song.album_id.clone();
        out.push(song);
    }

    out
}

/// Port of `DailyMixes.build`: generates personalized local Daily Mixes from history without extra API calls.
pub fn build_daily_mixes(plays_newest_first: &[PlaySignal<'_>], now_ms: i64) -> Vec<GeneratedMix> {
    let qualified: Vec<PlaySignal<'_>> = plays_newest_first.iter().filter(|p| p.heard_ms.is_none_or(|ms| ms >= 30_000)).map(|p| PlaySignal { track: p.track, played_at_ms: p.played_at_ms, heard_ms: p.heard_ms }).collect();
    let plays_newest_first = qualified.as_slice();
    if plays_newest_first.len() < 6 {
        return Vec::new();
    }
    let mut mixes = Vec::new();
    let day = 24 * 60 * 60 * 1000i64;
    let sitting_gap = 30 * 60 * 1000i64;

    // Sort chronologically for session grouping
    let mut sorted: Vec<&PlaySignal<'_>> = plays_newest_first.iter().collect();
    sorted.sort_by_key(|p| p.played_at_ms);

    let mut sittings: Vec<Vec<&PlaySignal<'_>>> = Vec::new();
    for p in &sorted {
        if let Some(last_sit) = sittings.last_mut() {
            if let Some(prev) = last_sit.last() {
                if p.played_at_ms - prev.played_at_ms <= sitting_gap {
                    last_sit.push(*p);
                    continue;
                }
            }
        }
        sittings.push(vec![*p]);
    }

    // Group by primary artist
    let mut artist_groups: HashMap<String, (String, Vec<Track>)> = HashMap::new();
    for p in plays_newest_first {
        let disp = sonora_model::split_artists(&p.track.artist)
            .into_iter()
            .next()
            .unwrap_or(&p.track.artist)
            .trim()
            .to_string();
        if disp.is_empty() {
            continue;
        }
        let k = normalize_mix_key(&disp);
        artist_groups
            .entry(k)
            .or_insert_with(|| (disp, Vec::new()))
            .1
            .push(p.track.clone());
    }

    let mut top_artists: Vec<(String, String, Vec<Track>)> = artist_groups
        .into_iter()
        .map(|(k, (disp, ts))| (k, disp, ts))
        .collect();
    top_artists.sort_by(|a, b| b.2.len().cmp(&a.2.len()).then_with(|| a.0.cmp(&b.0)));
    let mut assigned = HashSet::new();

    for (i, (ak, artist_name, own_tracks)) in top_artists.into_iter().take(3).enumerate() {
        let mut around_tracks = Vec::new();
        for sit in &sittings {
            if sit.iter().any(|p| artist_key(&p.track.artist) == ak) {
                for p in sit {
                    if artist_key(&p.track.artist) != ak {
                        around_tracks.push(p.track.clone());
                    }
                }
            }
        }
        let own = weighted_unique_tracks(&own_tracks);
        let around: Vec<Track> = weighted_unique_tracks(&around_tracks).into_iter().filter(|t| !assigned.contains(&t.id)).collect();
        let mut combined = Vec::new();
        let mut oi = own.into_iter();
        let mut ai = around.into_iter();
        let mut co_artists = Vec::new();
        while combined.len() < 30 {
            let mut pushed = false;
            for _ in 0..2 {
                if let Some(t) = oi.next() {
                    combined.push(t);
                    pushed = true;
                }
            }
            if let Some(t) = ai.next() {
                if co_artists.len() < 2 {
                    let main_co = sonora_model::split_artists(&t.artist)
                        .into_iter()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !main_co.is_empty() && !co_artists.contains(&main_co) {
                        co_artists.push(main_co);
                    }
                }
                combined.push(t);
                pushed = true;
            }
            if !pushed {
                break;
            }
        }
        let distinct = distinct_song_identities(combined, &[]);
        if distinct.len() >= 6 {
            assigned.extend(distinct.iter().map(|t| t.id.clone()));
            let sub = if co_artists.is_empty() {
                artist_name
            } else {
                format!("{artist_name}, {}", co_artists.join(", "))
            };
            mixes.push(GeneratedMix {
                id: format!("daily-artist-{ak}"),
                title: format!("Daily Mix {}", i + 1),
                subtitle: sub,
                tracks: distinct.into_iter().take(30).collect(),
            });
        }
    }

    // Time of day mix
    let now_part = day_part_utc(now_ms);
    let part_tracks: Vec<Track> = plays_newest_first
        .iter()
        .filter(|p| day_part_utc(p.played_at_ms) == now_part)
        .map(|p| p.track.clone())
        .collect();
    let part_unique = distinct_song_identities(weighted_unique_tracks(&part_tracks), &[]);
    if part_unique.len() >= 6 {
        let (title, sub) = match now_part {
            0 => ("Night mix", "After-hours favorites"),
            1 => ("Morning mix", "What you play to start the day"),
            2 => ("Afternoon mix", "Midday rotation"),
            _ => ("Evening mix", "What you play as the day winds down"),
        };
        mixes.push(GeneratedMix {
            id: "daily-time".to_string(),
            title: title.to_string(),
            subtitle: sub.to_string(),
            tracks: part_unique.into_iter().take(30).collect(),
        });
    }

    // On repeat (30 days, played >= 2 times)
    let month_cutoff = now_ms - 30 * day;
    let recent_month: Vec<Track> = plays_newest_first
        .iter()
        .filter(|p| p.played_at_ms >= month_cutoff)
        .map(|p| p.track.clone())
        .collect();
    let repeat_tracks = repeat_sorted_tracks(&recent_month, 2);
    if repeat_tracks.len() >= 6 {
        mixes.push(GeneratedMix {
            id: "daily-repeat".to_string(),
            title: "On repeat".to_string(),
            subtitle: "Songs you keep coming back to".to_string(),
            tracks: repeat_tracks.into_iter().take(30).collect(),
        });
    }

    // Rediscover (> 45 days ago, played >= 2 times, not played in last 30 days)
    let recent_ids: HashSet<String> = recent_month.into_iter().map(|t| t.id).collect();
    let older_cutoff = now_ms - 45 * day;
    let old_tracks: Vec<Track> = plays_newest_first
        .iter()
        .filter(|p| p.played_at_ms < older_cutoff && !recent_ids.contains(&p.track.id))
        .map(|p| p.track.clone())
        .collect();
    let rediscover = repeat_sorted_tracks(&old_tracks, 2);
    if rediscover.len() >= 6 {
        mixes.push(GeneratedMix {
            id: "daily-rediscover".to_string(),
            title: "Rediscover".to_string(),
            subtitle: "Old favorites you have not played lately".to_string(),
            tracks: rediscover.into_iter().take(30).collect(),
        });
    }

    mixes
}

fn weighted_unique_tracks(tracks: &[Track]) -> Vec<Track> {
    let mut counts: HashMap<String, (usize, Track)> = HashMap::new();
    for t in tracks {
        counts
            .entry(t.id.clone())
            .and_modify(|(c, _)| *c += 1)
            .or_insert_with(|| (1, t.clone()));
    }
    let mut vec: Vec<(usize, Track)> = counts.into_values().collect();
    vec.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    vec.into_iter().map(|(_, t)| t).collect()
}

fn repeat_sorted_tracks(tracks: &[Track], min_count: usize) -> Vec<Track> {
    let mut counts: HashMap<String, (usize, Track)> = HashMap::new();
    for t in tracks {
        counts
            .entry(t.id.clone())
            .and_modify(|(c, _)| *c += 1)
            .or_insert_with(|| (1, t.clone()));
    }
    let mut vec: Vec<(usize, Track)> = counts
        .into_values()
        .filter(|(c, _)| *c >= min_count)
        .collect();
    vec.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    distinct_song_identities(vec.into_iter().map(|(_, t)| t).collect(), &[])
}

fn normalize_mix_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn day_part_utc(epoch_ms: i64) -> usize {
    let secs = epoch_ms.div_euclid(1000);
    let hour = ((secs / 3600) % 24) as usize;
    match hour {
        5..=11 => 1,
        12..=16 => 2,
        17..=21 => 3,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(id: &str, title: &str, artist: &str, dur_ms: u64, thumb: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            artist_id: None,
            album_name: Some("Album X".into()),
            album_id: Some(format!("MPREb_{artist}")),
            duration_ms: Some(dur_ms),
            duration_text: Some("3:10".into()),
            thumbnail_url: Some(thumb.into()),
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[test]
    fn deduplicates_song_versions_preferring_studio_audio() {
        let mv = Track {
            album_id: None,
            ..mk(
                "vidMV",
                "Softly (Official Video)",
                "Karan Aujla",
                155_000,
                "https://i.ytimg.com/vi/vidMV/hqdefault.jpg",
            )
        };
        let studio = mk(
            "vidATV",
            "Softly",
            "Karan Aujla",
            155_000,
            "https://lh3.googleusercontent.com/studio=w544-h544-l90-rj",
        );
        let dedup = distinct_song_identities(vec![mv, studio], &[]);
        assert_eq!(dedup.len(), 1);
        assert_eq!(dedup[0].id, "vidATV");
    }

    #[test]
    fn daily_mixes_are_stable_and_exclude_early_skips() {
        let tracks: Vec<Track> = (0..8).map(|i| mk(&format!("id{i}"), &format!("Song {i}"), "Artist", 180_000, "u")).collect();
        let history: Vec<PlaySignal<'_>> = tracks.iter().enumerate().map(|(i, track)| PlaySignal { track, played_at_ms: 1_000_000 + i as i64 * 180_000, heard_ms: Some(if i == 7 { 5_000 } else { 160_000 }) }).collect();
        let first = build_daily_mixes(&history, 3_000_000);
        let second = build_daily_mixes(&history, 3_000_000);
        assert!(!first.is_empty());
        assert_eq!(first.iter().map(|mix| (&mix.id, &mix.tracks)).collect::<Vec<_>>(), second.iter().map(|mix| (&mix.id, &mix.tracks)).collect::<Vec<_>>());
        assert!(first.iter().flat_map(|mix| &mix.tracks).all(|track| track.id != "id7"));
    }

    #[test]
    fn sequence_enforces_artist_spacing_and_learns_from_skip() {
        let a1 = mk("a1", "One", "Karan Aujla", 180_000, "u");
        let a2 = mk("a2", "Two", "Karan Aujla", 180_000, "u");
        let b1 = mk("b1", "Three", "Diljit Dosanjh", 180_000, "u");
        let c1 = mk("c1", "Four", "AP Dhillon", 180_000, "u");
        let liked_ids = HashSet::from(["a1".to_string()]);
        let history = vec![PlaySignal {
            track: &b1,
            played_at_ms: 1_000_000,
            heard_ms: Some(10_000), // skipped!
        }];
        let profile = ListenerTasteProfile::build(&history, &[a1.clone()], &liked_ids, 2_000_000);
        let sess = SessionContext::default();
        let state = TasteModelState::default();

        let ordered = sequence_up_next(vec![a2.clone(), a1.clone(), b1, c1], &[a1], &profile, &sess, &state);
        assert_eq!(ordered.len(), 3);
        // Should not repeat Karan Aujla immediately right after `a1` when other artists exist
        assert_ne!(artist_key(&ordered[0].artist), "karanaujla");
    }
}
