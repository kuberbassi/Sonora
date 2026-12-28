use super::*;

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
pub(super) fn order_items_artist_spaced(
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

pub(super) fn space_same_artist_neighbors(ordered: Vec<QueuedTrack>) -> Vec<QueuedTrack> {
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

