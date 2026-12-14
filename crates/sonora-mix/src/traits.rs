//! Acoustic track fingerprints (`SongTraits`), listener sound taste (`SoundTaste`), and bounded LRU storage.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::Path;

pub const TRAIT_MAX_READS: u32 = 8;
pub const TRAIT_KEEP_MS: i64 = 30 * 24 * 60 * 60 * 1_000;
pub const TRAIT_MAX_SONGS: usize = 4_000;
pub const SOUND_TASTE_MIN_WEIGHT: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongTraits {
    /// Beats per minute when a steady beat was detected.
    pub bpm: Option<f32>,
    /// Position on the Camelot wheel (`1..=12`) when key was clear.
    pub camelot: Option<u8>,
    pub minor: Option<bool>,
    /// Normalized intensity (`0.0..=1.0`, sparse/quiet to busy/loud).
    pub energy: f32,
    pub reads: u32,
}

impl SongTraits {
    pub fn new(
        bpm: Option<f32>,
        camelot: Option<u8>,
        minor: Option<bool>,
        energy: f32,
        reads: u32,
    ) -> Self {
        Self {
            bpm,
            camelot: camelot.filter(|c| (1..=12).contains(c)),
            minor,
            energy: energy.clamp(0.0, 1.0),
            reads: reads.max(1).min(TRAIT_MAX_READS),
        }
    }

    /// Combines this reading with another reading from another stretch of the same song.
    pub fn merge(&self, other: &Self) -> Self {
        let r1 = self.reads.max(1) as f32;
        let r2 = other.reads.max(1) as f32;
        let total = self.reads.max(1).saturating_add(other.reads.max(1));
        let bpm = match (self.bpm, other.bpm) {
            (None, b) => b,
            (a, None) => a,
            (Some(a), Some(b)) => Some((a * r1 + b * r2) / (r1 + r2)),
        };
        let energy = ((self.energy * r1 + other.energy * r2) / (r1 + r2)).clamp(0.0, 1.0);
        Self {
            bpm,
            camelot: self.camelot.or(other.camelot),
            minor: self.minor.or(other.minor),
            energy,
            reads: total.min(TRAIT_MAX_READS),
        }
    }
}

/// Folds BPM into the `[80.0, 160.0)` octave so half-time and double-time align.
pub fn folded_bpm(mut bpm: f32) -> f32 {
    if bpm <= 0.0 || !bpm.is_finite() {
        return 0.0;
    }
    while bpm < 80.0 {
        bpm *= 2.0;
    }
    while bpm >= 160.0 {
        bpm /= 2.0;
    }
    bpm
}

/// Returns `0.0..=1.0` representing tempo distance (octave-folded for half/double time).
pub fn tempo_gap(a: f32, b: f32) -> f64 {
    if a <= 0.0 || b <= 0.0 || !a.is_finite() || !b.is_finite() {
        return 0.0;
    }
    let ratio = ((a as f64) / (b as f64)).ln().abs();
    let octave = 2.0_f64.ln();
    let folded = ratio.min((ratio - octave).abs());
    (folded / 0.25).clamp(0.0, 1.0)
}

/// Steps around the Camelot wheel (`0` = same or relative major/minor, `1` = neighbor).
pub fn key_steps(a: u8, a_minor: bool, b: u8, b_minor: bool) -> u8 {
    let raw = a.abs_diff(b);
    let d = raw.min(12u8.saturating_sub(raw));
    if a_minor == b_minor {
        d
    } else if d == 0 {
        0
    } else {
        d + 1
    }
}

/// Returns `0.0..=1.0` indicating how jarring transitioning from `from` to `to` sounds.
pub fn roughness(from: Option<&SongTraits>, to: Option<&SongTraits>) -> f64 {
    let (Some(a), Some(b)) = (from, to) else {
        return 0.0;
    };
    let mut sum = 0.0;
    let mut weight = 0.0;
    if let (Some(ba), Some(bb)) = (a.bpm, b.bpm) {
        sum += tempo_gap(ba, bb) * 0.35;
        weight += 0.35;
    }
    if let (Some(ca), Some(cb), Some(ma), Some(mb)) = (a.camelot, b.camelot, a.minor, b.minor) {
        let steps = key_steps(ca, ma, cb, mb);
        let penalty = ((steps.saturating_sub(1) as f64) / 3.0).min(1.0);
        sum += penalty * 0.25;
        weight += 0.25;
    }
    let energy_diff = (((a.energy - b.energy).abs() as f64) / 0.5).min(1.0);
    sum += energy_diff * 0.4;
    weight += 0.4;
    if weight <= 0.0 {
        0.0
    } else {
        (sum / weight).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundTaste {
    pub energy_mean: f64,
    energy_spread: f64,
    pub bpm_mean: Option<f64>,
    pub minor_share: Option<f64>,
    pub weight: f64,
}

impl SoundTaste {
    pub fn from_heard(heard: &[(&SongTraits, f64)]) -> Self {
        let weight: f64 = heard.iter().map(|(_, w)| (*w).max(0.0)).sum();
        let w = weight.max(1e-9);
        let energy_mean: f64 = heard
            .iter()
            .map(|(t, wt)| (t.energy as f64) * (*wt).max(0.0))
            .sum::<f64>()
            / w;
        let variance: f64 = heard
            .iter()
            .map(|(t, wt)| {
                let d = (t.energy as f64) - energy_mean;
                d * d * (*wt).max(0.0)
            })
            .sum::<f64>()
            / w;
        let energy_spread = variance.sqrt().clamp(0.08, 0.35);

        let timed_weight: f64 = heard
            .iter()
            .filter_map(|(t, wt)| t.bpm.filter(|&b| b > 0.0).map(|_| (*wt).max(0.0)))
            .sum();
        let bpm_mean = if timed_weight >= SOUND_TASTE_MIN_WEIGHT {
            let log_sum: f64 = heard
                .iter()
                .filter_map(|(t, wt)| {
                    let b = t.bpm.map(folded_bpm)?;
                    (b > 0.0).then(|| (b as f64).ln() * (*wt).max(0.0))
                })
                .sum();
            Some((log_sum / timed_weight).exp())
        } else {
            None
        };

        let keyed_weight: f64 = heard
            .iter()
            .filter_map(|(t, wt)| t.minor.map(|_| (*wt).max(0.0)))
            .sum();
        let minor_share = if keyed_weight >= SOUND_TASTE_MIN_WEIGHT {
            let minor_w: f64 = heard
                .iter()
                .filter_map(|(t, wt)| (t.minor == Some(true)).then(|| (*wt).max(0.0)))
                .sum();
            Some(minor_w / keyed_weight)
        } else {
            None
        };

        Self {
            energy_mean,
            energy_spread,
            bpm_mean,
            minor_share,
            weight,
        }
    }

    /// Returns `-1.0..=1.0` scoring how well `traits` fits this listener's sound profile.
    pub fn fit(&self, traits: Option<&SongTraits>) -> f64 {
        let Some(t) = traits else {
            return 0.0;
        };
        if self.weight < SOUND_TASTE_MIN_WEIGHT {
            return 0.0;
        }
        let mut sum = 0.0;
        let mut parts = 0.0;

        let z = ((t.energy as f64) - self.energy_mean).abs() / self.energy_spread;
        sum += 1.0 - z.min(2.0);
        parts += 1.0;

        if let (Some(mean_bpm), Some(song_bpm)) = (self.bpm_mean, t.bpm) {
            if song_bpm > 0.0 {
                sum += 1.0 - 2.0 * tempo_gap(folded_bpm(song_bpm), mean_bpm as f32);
                parts += 0.6;
            }
        }
        if let (Some(m_share), Some(is_minor)) = (self.minor_share, t.minor) {
            let share = if is_minor { m_share } else { 1.0 - m_share };
            sum += (share - 0.5) * 2.0 * 0.4;
            parts += 0.4;
        }
        (sum / parts).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptTrait {
    pub traits: SongTraits,
    pub seen_at_ms: i64,
}

#[derive(Debug, Default)]
pub struct SongTraitStore {
    entries: HashMap<String, KeptTrait>,
    order: VecDeque<String>,
    version: u64,
}

impl SongTraitStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.version = self.version.saturating_add(1);
    }

    fn bump_lru(&mut self, id: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == id) {
            self.order.remove(pos);
        }
        self.order.push_back(id.to_string());
    }

    fn enforce_cap(&mut self, now_ms: i64) {
        self.entries
            .retain(|_, v| now_ms.saturating_sub(v.seen_at_ms) < TRAIT_KEEP_MS);
        self.order.retain(|id| self.entries.contains_key(id));
        while self.entries.len() > TRAIT_MAX_SONGS {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
    }

    pub fn get(&mut self, video_id: &str, now_ms: i64) -> Option<SongTraits> {
        let expired = self
            .entries
            .get(video_id)
            .map(|k| now_ms.saturating_sub(k.seen_at_ms) >= TRAIT_KEEP_MS)?;
        if expired {
            self.entries.remove(video_id);
            self.order.retain(|id| id != video_id);
            return None;
        }
        self.bump_lru(video_id);
        self.entries.get(video_id).map(|k| k.traits.clone())
    }

    pub fn peek(&self, video_id: &str, now_ms: i64) -> Option<SongTraits> {
        let k = self.entries.get(video_id)?;
        if now_ms.saturating_sub(k.seen_at_ms) >= TRAIT_KEEP_MS {
            None
        } else {
            Some(k.traits.clone())
        }
    }

    pub fn add(&mut self, video_id: &str, traits: SongTraits, now_ms: i64) {
        if video_id.trim().is_empty() {
            return;
        }
        let merged = match self.peek(video_id, now_ms) {
            Some(prev) => prev.merge(&traits),
            None => traits,
        };
        self.entries.insert(
            video_id.to_string(),
            KeptTrait {
                traits: merged,
                seen_at_ms: now_ms,
            },
        );
        self.bump_lru(video_id);
        self.enforce_cap(now_ms);
        self.version = self.version.saturating_add(1);
    }

    pub fn touch(&mut self, video_id: &str, now_ms: i64) -> bool {
        let Some(existing) = self.peek(video_id, now_ms) else {
            return false;
        };
        self.entries.insert(
            video_id.to_string(),
            KeptTrait {
                traits: existing,
                seen_at_ms: now_ms,
            },
        );
        self.bump_lru(video_id);
        true
    }

    pub fn snapshot(&self, now_ms: i64) -> Vec<(String, SongTraits, i64)> {
        self.order
            .iter()
            .filter_map(|id| {
                let kept = self.entries.get(id)?;
                if now_ms.saturating_sub(kept.seen_at_ms) < TRAIT_KEEP_MS {
                    Some((id.clone(), kept.traits.clone(), kept.seen_at_ms))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn format_tsv_line(id: &str, traits: &SongTraits, seen_at_ms: i64) -> String {
        let bpm = traits
            .bpm
            .filter(|b| b.is_finite() && *b > 0.0)
            .map(|b| format!("{b:.1}"))
            .unwrap_or_default();
        let camelot = traits.camelot.map(|c| c.to_string()).unwrap_or_default();
        let minor = match traits.minor {
            Some(true) => "m",
            Some(false) => "M",
            None => "",
        };
        format!(
            "{id}\t{bpm}\t{camelot}\t{minor}\t{:.3}\t{}\t{seen_at_ms}",
            traits.energy.clamp(0.0, 1.0),
            traits.reads.max(1)
        )
    }

    pub fn parse_tsv_line(line: &str, fallback_now_ms: i64) -> Option<(String, SongTraits, i64)> {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 6 || parts[0].trim().is_empty() {
            return None;
        }
        let energy: f32 = parts[4].parse().ok()?;
        let bpm = parts[1]
            .parse::<f32>()
            .ok()
            .filter(|b| b.is_finite() && *b > 0.0);
        let camelot = parts[2].parse::<u8>().ok().filter(|c| (1..=12).contains(c));
        let minor = match parts[3] {
            "m" => Some(true),
            "M" => Some(false),
            _ => None,
        };
        let reads = parts[5].parse::<u32>().unwrap_or(1).max(1);
        let seen_at = parts
            .get(6)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(fallback_now_ms);
        Some((
            parts[0].to_string(),
            SongTraits::new(bpm, camelot, minor, energy, reads),
            seen_at,
        ))
    }

    pub fn load_from_path(&mut self, path: &Path, now_ms: i64) -> std::io::Result<usize> {
        let raw = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        let mut loaded = 0usize;
        let mut saw_expired = false;
        for line in raw.lines() {
            if let Some((id, traits, seen_at)) = Self::parse_tsv_line(line, now_ms) {
                if now_ms.saturating_sub(seen_at) >= TRAIT_KEEP_MS {
                    saw_expired = true;
                    continue;
                }
                if !self.entries.contains_key(&id) {
                    self.entries.insert(
                        id.clone(),
                        KeptTrait {
                            traits,
                            seen_at_ms: seen_at,
                        },
                    );
                    self.order.push_back(id);
                    loaded += 1;
                }
            }
        }
        self.enforce_cap(now_ms);
        if loaded > 0 {
            self.version = self.version.saturating_add(1);
        }
        if saw_expired {
            let _ = self.save_to_path(path, now_ms);
        }
        Ok(loaded)
    }

    pub fn save_to_path(&mut self, path: &Path, now_ms: i64) -> std::io::Result<()> {
        self.enforce_cap(now_ms);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = String::new();
        for (id, traits, seen_at) in self.snapshot(now_ms) {
            out.push_str(&Self::format_tsv_line(&id, &traits, seen_at));
            out.push('\n');
        }
        let tmp = path.with_extension("tsv.tmp");
        std::fs::write(&tmp, out)?;
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(path);
            std::fs::rename(&tmp, path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camelot_key_steps_and_roughness() {
        assert_eq!(key_steps(8, false, 8, true), 0); // Relative major/minor
        assert_eq!(key_steps(8, false, 9, false), 1); // Adjacent
        assert_eq!(key_steps(12, false, 1, false), 1); // Wrap around wheel
        assert_eq!(key_steps(1, false, 7, false), 6); // Clash

        let a = SongTraits::new(Some(120.0), Some(8), Some(false), 0.7, 1);
        let b = SongTraits::new(Some(120.0), Some(8), Some(true), 0.7, 1);
        let c = SongTraits::new(Some(150.0), Some(2), Some(false), 0.2, 1);
        assert!(roughness(Some(&a), Some(&b)) < 0.01);
        assert!(roughness(Some(&a), Some(&c)) > 0.7);
    }

    #[test]
    fn tsv_roundtrip_and_expiry() {
        let t = SongTraits::new(Some(128.0), Some(8), Some(true), 0.654, 2);
        let line = SongTraitStore::format_tsv_line("abc123", &t, 1_000_000);
        let (id, parsed, seen) = SongTraitStore::parse_tsv_line(&line, 2_000_000).unwrap();
        assert_eq!(id, "abc123");
        assert_eq!(seen, 1_000_000);
        assert_eq!(parsed.camelot, Some(8));
        assert_eq!(parsed.minor, Some(true));
        assert!((parsed.energy - 0.654).abs() < 0.002);

        let mut store = SongTraitStore::new();
        store.add("fresh", t.clone(), 1_000);
        assert!(store.get("fresh", 1_000 + TRAIT_KEEP_MS - 1).is_some());
        assert!(store.get("fresh", 1_000 + TRAIT_KEEP_MS + 1).is_none());
    }

    #[test]
    fn sound_taste_prefers_matching_energy_and_tempo() {
        let a = SongTraits::new(Some(124.0), Some(8), Some(true), 0.72, 1);
        let refs = vec![(&a, 6.0)];
        let taste = SoundTaste::from_heard(&refs);
        let close = SongTraits::new(Some(126.0), Some(9), Some(true), 0.74, 1);
        let far = SongTraits::new(Some(170.0), Some(2), Some(false), 0.12, 1);
        assert!(taste.fit(Some(&close)) > taste.fit(Some(&far)));
    }
}
