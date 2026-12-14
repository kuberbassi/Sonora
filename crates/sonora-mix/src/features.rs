//! Acoustic feature metering, beat-grid & downbeat detection, vocal-ending estimation,
//! 4096-pt FFT chromagram key estimation, level curves, and ending/opening analyzers.

use crate::traits::SongTraits;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const ENDING_SPAN_MS: i64 = 45_000;
pub const OPENING_SPAN_MS: i64 = 30_000;
pub const TRAITS_SPAN_MS: i64 = 30_000;
pub const LONG_ENDING_SPAN_MS: i64 = 60_000;
pub const LONG_OPENING_SPAN_MS: i64 = 40_000;
pub const BEAT_SURE_CONFIDENCE: f32 = 1.8;
pub const KEY_SURE_CONFIDENCE: f32 = 0.02;

const HOP_MS: f64 = 10.0;
const LOW_HZ: f64 = 150.0;
const KEY_RATE: f64 = 11_025.0;
const ONSET_MEAN_MS: f64 = 250.0;
const ENDING_READ_SLACK_MS: i64 = 1_500;
const MIN_OPENING_READ_MS: i64 = 6_000;

const MIN_BPM: f64 = 70.0;
const MAX_BPM: f64 = 180.0;
const LEAN_BPM: f64 = 120.0;
const LEAN_OCTAVES: f64 = 1.0;
const DOWNBEAT_SURE: f64 = 1.15;
const MIN_BARS: usize = 3;

const SILENCE_BELOW_DB: f32 = 32.0;
const OUTRO_BELOW_DB: f32 = 6.0;
const QUIET_INTRO_DB: f32 = 7.0;
const END_MARGIN_MS: i64 = 150;
const START_MARGIN_MS: i64 = 30;
const INTRO_SPAN_MS: i64 = 5_000;
const BEAT_SPAN_MS: i64 = 20_000;
const FADE_OUT_MS: f64 = 2_500.0;
const FADE_STARTS_DB: f32 = 1.5;
const TAIL_BELOW_DB: f32 = 20.0;
const MIN_TAIL_MS: f64 = 1_200.0;
const TAIL_DROP_MS: f64 = 900.0;
const MIN_BEAT_READ_MS: i64 = 6_000;
const MIN_BODY_HOPS: usize = 100;
const BODY_REACHED_DB: f32 = 3.0;
const VOCAL_SPREAD_DB: f32 = 2.5;
const VOCAL_HOLD_MS: f64 = 1_500.0;

const CAUTION_MS: f64 = 400.0;
const FULL_WITHIN_DB: f64 = 2.0;

const TRAIT_MIN_READ_MS: f64 = 6_000.0;
const BUSY_AT: f64 = 6.0;
const PUNCH_AT: f64 = 3.0;
const QUIET_DB: f32 = -26.0;
const LOUD_DB: f32 = -8.0;

const MAJOR_PROFILE: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR_PROFILE: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];
const KEY_NOTES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

#[inline]
pub(crate) fn db(power: f32) -> f32 {
    if power <= 1e-12 {
        -120.0
    } else {
        10.0 * power.log10()
    }
}

#[inline]
fn compress_energy(e: f32) -> f32 {
    (1.0 + 1_000.0 * e.max(0.0)).ln()
}

pub(crate) fn percentile(values: &[f32], q: f32) -> f32 {
    if values.is_empty() {
        return -120.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let idx = (((sorted.len() - 1) as f32) * q.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Per-hop acoustic summary over a decoded audio stretch (~10 ms hops).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Features {
    pub start_ms: i64,
    pub hop_ms: f64,
    pub power_db: Vec<f32>,
    pub onset: Vec<f32>,
    pub bass: Vec<f32>,
    pub mid_db: Option<Vec<f32>>,
}

impl Features {
    pub fn from_energies(
        start_ms: i64,
        hop_ms: f64,
        energy: &[f32],
        low: &[f32],
        mid: Option<&[f32]>,
    ) -> Self {
        let n = energy.len().min(low.len());
        let mut power_db = Vec::with_capacity(n);
        let mut raw = vec![0.0f32; n];
        let mut bass = vec![0.0f32; n];
        for i in 0..n {
            power_db.push(db(energy[i]));
            if i > 0 {
                let dl = compress_energy(low[i]) - compress_energy(low[i - 1]);
                let df = compress_energy(energy[i]) - compress_energy(energy[i - 1]);
                bass[i] = dl.max(0.0);
                raw[i] = dl.max(0.0) * 1.5 + df.max(0.0);
            }
        }
        let w = (ONSET_MEAN_MS / hop_ms.max(1e-3)).round().max(1.0) as usize;
        let mut prefix = vec![0.0f64; n + 1];
        for i in 0..n {
            prefix[i + 1] = prefix[i] + raw[i] as f64;
        }
        let mut onset = vec![0.0f32; n];
        for i in 0..n {
            let a = i.saturating_sub(w);
            let b = (i + w + 1).min(n);
            let mean = (prefix[b] - prefix[a]) / (b - a).max(1) as f64;
            onset[i] = ((raw[i] as f64) - mean).max(0.0) as f32;
        }
        let mid_db = mid.map(|m| m.iter().map(|&v| db(v)).collect());
        Self {
            start_ms,
            hop_ms,
            power_db,
            onset,
            bass,
            mid_db,
        }
    }

    pub fn len(&self) -> usize {
        self.power_db.len()
    }

    pub fn is_empty(&self) -> bool {
        self.power_db.is_empty()
    }

    pub fn end_ms(&self) -> i64 {
        self.time_of(self.len() as f64)
    }

    pub fn time_of(&self, index: f64) -> i64 {
        self.start_ms + (index * self.hop_ms).round() as i64
    }

    pub fn index_of(&self, ms: i64) -> usize {
        if self.is_empty() {
            return 0;
        }
        let raw = (((ms - self.start_ms) as f64) / self.hop_ms.max(1e-6)).round() as isize;
        raw.clamp(0, (self.len() - 1) as isize) as usize
    }
}

/// Difference-of-low-pass filter isolating the ~300 Hz..3.4 kHz vocal band.
#[derive(Debug, Clone)]
pub struct VoiceBand {
    a_low: f32,
    a_high: f32,
    l1: f32,
    l2: f32,
    h1: f32,
    h2: f32,
}

impl VoiceBand {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(1) as f64;
        Self {
            a_low: (1.0 - (-2.0 * PI * 300.0 / sr).exp()) as f32,
            a_high: (1.0 - (-2.0 * PI * 3_400.0 / sr).exp()) as f32,
            l1: 0.0,
            l2: 0.0,
            h1: 0.0,
            h2: 0.0,
        }
    }

    #[inline]
    pub fn next(&mut self, x: f32) -> f32 {
        self.h1 += self.a_high * (x - self.h1);
        self.h2 += self.a_high * (self.h1 - self.h2);
        self.l1 += self.a_low * (x - self.l1);
        self.l2 += self.a_low * (self.l1 - self.l2);
        self.h2 - self.l2
    }
}

/// Streams decoded mono PCM samples into `Features` (~10 ms hops) and a ~11.025 kHz chromagram buffer.
#[derive(Debug, Clone)]
pub struct FeatureMeter {
    sample_rate: u32,
    start_ms: i64,
    hop_samples: usize,
    alpha: f32,
    decimate: usize,
    voice: VoiceBand,
    lp1: f32,
    lp2: f32,
    in_hop: usize,
    sum_sq: f64,
    low_sq: f64,
    mid_sq: f64,
    slow_sum: f32,
    slow_count: usize,
    energy: Vec<f32>,
    low: Vec<f32>,
    mid: Vec<f32>,
    slow: Vec<f32>,
}

impl FeatureMeter {
    pub fn new(sample_rate: u32, start_ms: i64) -> Self {
        let sr = sample_rate.max(1);
        let hop_samples = ((sr as f64 * HOP_MS / 1000.0).round() as usize).max(1);
        let alpha = (1.0 - (-2.0 * PI * LOW_HZ / sr as f64).exp()) as f32;
        let decimate = ((sr as f64 / KEY_RATE).round() as usize).max(1);
        Self {
            sample_rate: sr,
            start_ms,
            hop_samples,
            alpha,
            decimate,
            voice: VoiceBand::new(sr),
            lp1: 0.0,
            lp2: 0.0,
            in_hop: 0,
            sum_sq: 0.0,
            low_sq: 0.0,
            mid_sq: 0.0,
            slow_sum: 0.0,
            slow_count: 0,
            energy: Vec::with_capacity(4096),
            low: Vec::with_capacity(4096),
            mid: Vec::with_capacity(4096),
            slow: Vec::with_capacity(16_384),
        }
    }

    pub fn hops(&self) -> usize {
        self.energy.len()
    }

    pub fn push(&mut self, x: f32) {
        self.slow_sum += x;
        self.slow_count += 1;
        if self.slow_count >= self.decimate {
            self.slow.push(self.slow_sum / self.slow_count as f32);
            self.slow_sum = 0.0;
            self.slow_count = 0;
        }
        self.lp1 += self.alpha * (x - self.lp1);
        self.lp2 += self.alpha * (self.lp1 - self.lp2);
        let xd = x as f64;
        let ld = self.lp2 as f64;
        let vd = self.voice.next(x) as f64;
        self.sum_sq += xd * xd;
        self.low_sq += ld * ld;
        self.mid_sq += vd * vd;
        self.in_hop += 1;
        if self.in_hop >= self.hop_samples {
            let n = self.in_hop as f64;
            self.energy.push((self.sum_sq / n) as f32);
            self.low.push((self.low_sq / n) as f32);
            self.mid.push((self.mid_sq / n) as f32);
            self.in_hop = 0;
            self.sum_sq = 0.0;
            self.low_sq = 0.0;
            self.mid_sq = 0.0;
        }
    }

    pub fn push_slice(&mut self, samples: &[f32]) {
        for &s in samples {
            self.push(s);
        }
    }

    pub fn features(&self) -> Features {
        let hop_ms = self.hop_samples as f64 * 1000.0 / self.sample_rate as f64;
        Features::from_energies(
            self.start_ms,
            hop_ms,
            &self.energy,
            &self.low,
            Some(&self.mid),
        )
    }

    pub fn chroma(&self) -> Option<[f32; 12]> {
        let rate = (self.sample_rate / self.decimate.max(1) as u32).max(1);
        chroma(&self.slow, rate)
    }
}

pub fn reading_covers(
    ending: bool,
    from_ms: i64,
    to_ms: i64,
    got_to_ms: i64,
    broke_off: bool,
) -> bool {
    if !broke_off {
        true
    } else if ending {
        got_to_ms >= to_ms - ENDING_READ_SLACK_MS
    } else {
        got_to_ms - from_ms >= MIN_OPENING_READ_MS
    }
}

pub(crate) fn smoothed_db(f: &Features, window_ms: f64) -> Vec<f32> {
    let n = f.len();
    if n == 0 {
        return Vec::new();
    }
    let w = (window_ms / f.hop_ms.max(1e-6) / 2.0).round().max(0.0) as usize;
    let mut prefix = vec![0.0f64; n + 1];
    for i in 0..n {
        prefix[i + 1] = prefix[i] + 10.0_f64.powf(f.power_db[i] as f64 / 10.0);
    }
    (0..n)
        .map(|i| {
            let a = i.saturating_sub(w);
            let b = (i + w + 1).min(n);
            db(((prefix[b] - prefix[a]) / (b - a).max(1) as f64) as f32)
        })
        .collect()
}

pub(crate) fn body_level(f: &Features, from: usize, to: usize) -> f32 {
    let smoothed = smoothed_db(f, 400.0);
    let end = to.min(smoothed.len());
    let start = from.min(end);
    percentile(&smoothed[start..end], 0.8)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    pub period_ms: f64,
    pub anchor_ms: f64,
    pub confidence: f32,
    pub downbeat_ms: Option<f64>,
    pub group_beats: usize,
}

impl Beat {
    pub fn bpm(&self) -> f64 {
        60_000.0 / self.period_ms.max(1e-6)
    }

    pub fn is_sure(&self) -> bool {
        self.confidence >= BEAT_SURE_CONFIDENCE
    }

    pub fn group_nearest(&self, ms: i64, beats: Option<usize>) -> i64 {
        let Some(d) = self.downbeat_ms else {
            return self.nearest(ms);
        };
        let b = beats.unwrap_or(self.group_beats).max(1) as f64;
        let g = self.period_ms * b;
        (d + ((ms as f64 - d) / g).round() * g).round() as i64
    }

    pub fn group_at_or_before(&self, ms: i64, beats: Option<usize>) -> i64 {
        let after = self.group_at_or_after(ms, beats);
        if after <= ms {
            return after;
        }
        let g = match self.downbeat_ms {
            Some(_) => self.period_ms * beats.unwrap_or(self.group_beats).max(1) as f64,
            None => self.period_ms,
        };
        (after as f64 - g).round() as i64
    }

    pub fn group_at_or_after(&self, ms: i64, beats: Option<usize>) -> i64 {
        let Some(d) = self.downbeat_ms else {
            return self.at_or_after(ms);
        };
        let b = beats.unwrap_or(self.group_beats).max(1) as f64;
        let g = self.period_ms * b;
        (d + ((ms as f64 - d) / g - 1e-6).ceil() * g).round() as i64
    }

    pub fn nearest(&self, ms: i64) -> i64 {
        (self.anchor_ms + ((ms as f64 - self.anchor_ms) / self.period_ms).round() * self.period_ms)
            .round() as i64
    }

    pub fn at_or_after(&self, ms: i64) -> i64 {
        (self.anchor_ms
            + ((ms as f64 - self.anchor_ms) / self.period_ms - 1e-6).ceil() * self.period_ms)
            .round() as i64
    }
}

/// Estimates tempo, phase, and sub-hop linear refinement from onset curves.
pub fn beat_grid(f: &Features, from_ms: Option<i64>, to_ms: Option<i64>) -> Option<Beat> {
    if f.is_empty() {
        return None;
    }
    let a = f.index_of(from_ms.unwrap_or(f.start_ms));
    let b = f.len().min(f.index_of(to_ms.unwrap_or_else(|| f.end_ms())) + 1);
    if b <= a {
        return None;
    }
    let n = b - a;
    let min_lag = (60_000.0 / MAX_BPM / f.hop_ms) as usize;
    let max_lag = (60_000.0 / MIN_BPM / f.hop_ms) as usize + 1;
    if min_lag == 0 || n < max_lag * 6 {
        return None;
    }
    let mean: f64 = f.onset[a..b].iter().map(|&v| v as f64).sum::<f64>() / n as f64;
    if mean <= 1e-6 {
        return None;
    }

    let mut r = vec![0.0f64; max_lag + 2];
    for lag in min_lag..=max_lag + 1 {
        let mut s = 0.0;
        for i in a..(b - lag) {
            s += (f.onset[i] as f64) * (f.onset[i + lag] as f64);
        }
        r[lag] = s / (n - lag).max(1) as f64;
    }
    let mut best_lag = None;
    let mut best_score = 0.0;
    for lag in min_lag..=max_lag {
        let bpm = 60_000.0 / (lag as f64 * f.hop_ms);
        let lean = (-0.5 * ((bpm / LEAN_BPM).log2() / LEAN_OCTAVES).powi(2)).exp();
        let score = r[lag] * lean;
        if score > best_score {
            best_score = score;
            best_lag = Some(lag);
        }
    }
    let best_lag = best_lag?;
    let y0 = r[best_lag - 1];
    let y1 = r[best_lag];
    let y2 = r[best_lag + 1];
    let curve = y0 - 2.0 * y1 + y2;
    let lag = best_lag as f64
        + if curve < 0.0 {
            (0.5 * (y0 - y2) / curve).clamp(-0.5, 0.5)
        } else {
            0.0
        };

    let mut best_period = lag;
    let mut best_phase = 0.0;
    let mut best_comb = -1.0;
    for step in -20..=20 {
        let period = lag * (1.0 + step as f64 / 1000.0);
        let mut phase = 0.0;
        while phase < period {
            let mut sum = 0.0;
            let mut count = 0usize;
            let mut t = a as f64 + phase;
            while t < b as f64 {
                let i = (t.round() as usize).clamp(a, b - 1);
                let mut m = f.onset[i];
                if i > a {
                    m = m.max(f.onset[i - 1]);
                }
                if i + 1 < b {
                    m = m.max(f.onset[i + 1]);
                }
                sum += m as f64;
                count += 1;
                t += period;
            }
            let score = sum / count.max(1) as f64;
            if score > best_comb {
                best_comb = score;
                best_period = period;
                best_phase = phase;
            }
            phase += 1.0;
        }
    }

    let mut spread = 0.0;
    for i in a..b {
        let mut m = f.onset[i];
        if i > a {
            m = m.max(f.onset[i - 1]);
        }
        if i + 1 < b {
            m = m.max(f.onset[i + 1]);
        }
        spread += m as f64;
    }
    spread /= n as f64;
    let confidence = (best_comb / spread.max(1e-9)) as f32;
    let (fine, fine_phase) = refine_beat(&f.onset, a, b, best_period, best_phase);
    Some(Beat {
        period_ms: fine * f.hop_ms,
        anchor_ms: f.start_ms as f64 + (a as f64 + fine_phase) * f.hop_ms,
        confidence,
        downbeat_ms: None,
        group_beats: 1,
    })
}

fn refine_beat(o: &[f32], a: usize, b: usize, period: f64, phase: f64) -> (f64, f64) {
    let mean = o[a..b].iter().map(|&v| v as f64).sum::<f64>() / (b - a).max(1) as f64;
    let (mut sw, mut sk, mut st, mut skk, mut skt) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut hits = 0usize;
    let mut k = 0usize;
    let mut t = a as f64 + phase;
    while t < b as f64 {
        let c = t.round() as isize;
        let mut w = 0.0;
        let mut m = 0.0;
        for j in (c - 2)..=(c + 2) {
            if j >= a as isize && j < b as isize {
                let val = o[j as usize] as f64;
                w += val;
                m += val * j as f64;
            }
        }
        if w > mean * 3.0 {
            let at = m / w;
            let kf = k as f64;
            sw += w;
            sk += w * kf;
            st += w * at;
            skk += w * kf * kf;
            skt += w * kf * at;
            hits += 1;
        }
        k += 1;
        t += period;
    }
    if hits < 6 {
        return (period, phase);
    }
    let det = sw * skk - sk * sk;
    if det.abs() < 1e-9 || sw.abs() < 1e-9 {
        return (period, phase);
    }
    let slope = (sw * skt - sk * st) / det;
    let intercept = (st - slope * sk) / sw;
    if (slope / period - 1.0).abs() > 0.01
        || (intercept - (a as f64 + phase)).abs() > period * 0.15
    {
        return (period, phase);
    }
    let mut p = intercept - a as f64;
    while p < 0.0 {
        p += slope;
    }
    (slope, p)
}

/// Identifies 4-beat bar starts or 2-beat kick/snare pairs using weighted bass strength.
pub fn with_downbeat(f: &Features, beat: Beat, from_ms: i64, to_ms: i64) -> Beat {
    if f.is_empty() || beat.period_ms <= 0.0 {
        return beat;
    }
    let mut sums = [0.0f64; 4];
    let mut counts = [0usize; 4];
    let from = from_ms.max(f.start_ms);
    let mut t = beat.anchor_ms
        + ((from as f64 - beat.anchor_ms) / beat.period_ms - 1e-6).ceil() * beat.period_ms;
    let first = t;
    let mut k = 0usize;
    let to = to_ms.min(f.end_ms()) as f64;
    while t < to {
        let i = f.index_of(t.round() as i64) as isize;
        let mut m = 0.0f32;
        for j in (i - 2)..=(i + 2) {
            if j >= 0 && (j as usize) < f.len() {
                let ju = j as usize;
                m = m.max(f.bass[ju] + 0.5 * f.onset[ju]);
            }
        }
        sums[k % 4] += m as f64;
        counts[k % 4] += 1;
        k += 1;
        t += beat.period_ms;
    }
    if counts.iter().any(|&c| c < MIN_BARS) {
        return beat;
    }
    let bar = [
        sums[0] / counts[0] as f64,
        sums[1] / counts[1] as f64,
        sums[2] / counts[2] as f64,
        sums[3] / counts[3] as f64,
    ];
    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&a, &b| bar[b].total_cmp(&bar[a]));
    if bar[order[0]] >= bar[order[1]] * DOWNBEAT_SURE {
        return Beat {
            downbeat_ms: Some(first + order[0] as f64 * beat.period_ms),
            group_beats: 4,
            ..beat
        };
    }
    let pair = [
        (sums[0] + sums[2]) / (counts[0] + counts[2]) as f64,
        (sums[1] + sums[3]) / (counts[1] + counts[3]) as f64,
    ];
    let strong = if pair[0] >= pair[1] { 0 } else { 1 };
    if pair[strong] >= pair[1 - strong] * DOWNBEAT_SURE {
        return Beat {
            downbeat_ms: Some(first + strong as f64 * beat.period_ms),
            group_beats: 2,
            ..beat
        };
    }
    beat
}

/// Estimates when sustained singing drops out toward a track ending.
pub fn vocals_end(f: &Features, from_ms: Option<i64>, to_ms: Option<i64>) -> Option<i64> {
    let mid = f.mid_db.as_ref()?;
    let n = f.len().min(mid.len());
    if n < 200 {
        return None;
    }
    let w = (500.0 / f.hop_ms.max(1e-6)).round().max(1.0) as usize;
    let mut mid_sum = vec![0.0f64; n + 1];
    let mut all_sum = vec![0.0f64; n + 1];
    for i in 0..n {
        mid_sum[i + 1] = mid_sum[i] + 10.0_f64.powf(mid[i] as f64 / 10.0);
        all_sum[i + 1] = all_sum[i] + 10.0_f64.powf(f.power_db[i] as f64 / 10.0);
    }
    let smooth: Vec<f32> = (0..n)
        .map(|i| {
            let a = i.saturating_sub(w);
            let b = (i + w + 1).min(n);
            db(((mid_sum[b] - mid_sum[a]) / (all_sum[b] - all_sum[a]).max(1e-12)) as f32)
        })
        .collect();

    let a = f.index_of(from_ms.unwrap_or(f.start_ms));
    let b = n.min(f.index_of(to_ms.unwrap_or_else(|| f.end_ms())) + 1);
    if b <= a {
        return None;
    }
    let body = percentile(&f.power_db[a..b], 0.8);
    let heard: Vec<f32> = (a..b)
        .filter(|&i| f.power_db[i] > body - 25.0)
        .map(|i| smooth[i])
        .collect();
    if heard.len() < 200 {
        return None;
    }
    let high = percentile(&heard, 0.85);
    let low = percentile(&heard, 0.15);
    if high - low < VOCAL_SPREAD_DB {
        return None;
    }
    let line = (high + low) / 2.0;
    let hold = (VOCAL_HOLD_MS / f.hop_ms.max(1e-6)).round().max(1.0) as usize;
    let mut run = 0usize;
    for i in (a..b).rev() {
        if f.power_db[i] > body - 25.0 && smooth[i] > line {
            run += 1;
            if run >= hold {
                let mut e = i;
                while e + 1 < b && smooth[e + 1] > line {
                    e += 1;
                }
                return Some(f.time_of(e as f64));
            }
        } else {
            run = 0;
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelCurve {
    pub start_ms: i64,
    pub step_ms: i64,
    pub amp: Vec<f32>,
}

impl LevelCurve {
    pub fn from_features(f: &Features, from: usize, to: usize, step_ms: i64) -> Self {
        let s = smoothed_db(f, 800.0);
        if s.is_empty() {
            return Self {
                start_ms: f.start_ms,
                step_ms: step_ms.max(1),
                amp: vec![1.0],
            };
        }
        let end = to.min(s.len()).max(1);
        let start = from.min(end - 1);
        let body = percentile(&s[start..end], 0.5) as f64;
        let step = ((step_ms as f64 / f.hop_ms.max(1e-6)).round() as usize).max(1);
        let n = (s.len() + step - 1) / step;
        let full = 10.0_f64.powf(-FULL_WITHIN_DB / 20.0);
        let raw: Vec<f32> = (0..n)
            .map(|k| {
                let idx = (k * step).min(s.len() - 1);
                let val = 10.0_f64.powf((s[idx] as f64 - body) / 20.0) / full;
                (val as f32).clamp(0.0, 1.0)
            })
            .collect();
        let reach = ((CAUTION_MS / (step as f64 * f.hop_ms.max(1e-6))).round() as usize).max(1);
        let amp: Vec<f32> = (0..n)
            .map(|k| {
                let lo = k.saturating_sub(reach);
                let hi = (k + reach).min(n - 1);
                raw[lo..=hi].iter().copied().fold(raw[k], f32::min)
            })
            .collect();
        Self {
            start_ms: f.start_ms,
            step_ms: (step as f64 * f.hop_ms).round().max(1.0) as i64,
            amp,
        }
    }

    pub fn at(&self, ms: i64) -> f32 {
        if self.amp.is_empty() {
            return 1.0;
        }
        let x = (ms - self.start_ms) as f64 / self.step_ms.max(1) as f64;
        if x <= 0.0 {
            return self.amp[0];
        }
        let i = x as usize;
        if i >= self.amp.len() - 1 {
            return self.amp[self.amp.len() - 1];
        }
        let frac = (x - i as f64) as f32;
        self.amp[i] + (self.amp[i + 1] - self.amp[i]) * frac
    }

    pub fn peak(&self, from_ms: i64, to_ms: i64) -> f32 {
        let step = self.step_ms.max(1);
        let mut m = self.at(from_ms);
        let mut t = from_ms + step;
        while t < to_ms {
            m = m.max(self.at(t));
            t += step;
        }
        m.max(self.at(to_ms))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wave {
    pub start_ms: i64,
    pub end_ms: i64,
    pub values: Vec<f32>,
}

impl Wave {
    pub fn from_features(f: &Features, points: usize) -> Self {
        let count = points.max(1);
        if f.is_empty() {
            return Self {
                start_ms: f.start_ms,
                end_ms: f.end_ms(),
                values: vec![0.0; count],
            };
        }
        let per = f.len() as f64 / count as f64;
        let mut values = Vec::with_capacity(count);
        for i in 0..count {
            let a = (i as f64 * per) as usize;
            let b = (((i + 1) as f64 * per) as usize)
                .min(f.len())
                .max(a + 1)
                .min(f.len());
            let mut top = -120.0f32;
            for k in a.min(f.len() - 1)..b {
                top = top.max(f.power_db[k]);
            }
            values.push(((top + 60.0) / 60.0).clamp(0.0, 1.0));
        }
        Self {
            start_ms: f.start_ms,
            end_ms: f.end_ms(),
            values,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub tonic: u8,
    pub minor: bool,
    pub confidence: f32,
}

impl Key {
    pub fn camelot_number(&self) -> u8 {
        let major = if self.minor {
            (self.tonic + 3) % 12
        } else {
            self.tonic
        };
        (((major as u16 * 7) % 12 + 7) % 12 + 1) as u8
    }

    pub fn camelot(&self) -> String {
        format!(
            "{}{}",
            self.camelot_number(),
            if self.minor { 'A' } else { 'B' }
        )
    }

    pub fn name(&self) -> String {
        let note = KEY_NOTES.get(self.tonic as usize).copied().unwrap_or("C");
        format!("{} {}", note, if self.minor { "minor" } else { "major" })
    }

    pub fn distance(&self, other: &Self) -> u8 {
        let a = self.camelot_number();
        let b = other.camelot_number();
        let diff = a.abs_diff(b);
        let d = diff.min(12 - diff);
        if self.minor == other.minor {
            d
        } else if d == 0 {
            0
        } else {
            d + 1
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ending {
    pub end_ms: i64,
    pub outro_ms: i64,
    pub beat: Option<Beat>,
    pub wave: Option<Wave>,
    pub key: Option<Key>,
    pub level_db: Option<f32>,
    pub vocals_end_ms: Option<i64>,
    pub levels: Option<LevelCurve>,
    pub tail_to_ms: Option<i64>,
}

impl Ending {
    pub fn outro_length_ms(&self) -> i64 {
        self.end_ms - self.outro_ms
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    pub start_ms: i64,
    pub quiet_intro: bool,
    pub beat: Option<Beat>,
    pub wave: Option<Wave>,
    pub key: Option<Key>,
    pub level_db: Option<f32>,
    pub body_at_ms: Option<i64>,
    pub levels: Option<LevelCurve>,
    pub beat_of_intro: bool,
}

pub fn analyze_ending(
    f: &Features,
    duration_ms: i64,
    chroma_vec: Option<&[f32; 12]>,
) -> Option<Ending> {
    if f.len() < 100 {
        return None;
    }
    let s = smoothed_db(f, 400.0);
    let body_end = ((f.len() as f64 * 0.6) as usize).max(1);
    let body = percentile(&s[..body_end], 0.8);
    if body < -60.0 {
        return None;
    }
    let floor = (body - SILENCE_BELOW_DB).max(-65.0);
    let mut last = f.len() - 1;
    while last > 0 && s[last] < floor {
        last -= 1;
    }
    if last == 0 {
        return None;
    }

    let mut music = last;
    while music > 0 && s[music] < body - TAIL_BELOW_DB {
        music -= 1;
    }
    let mut tail_to: Option<i64> = None;
    if music >= 1 && music < last && ((last - music) as f64) * f.hop_ms >= MIN_TAIL_MS {
        let drop_hops = (TAIL_DROP_MS / f.hop_ms.max(1e-6)).round() as usize;
        let before = music.saturating_sub(drop_hops);
        if s[before] >= body - OUTRO_BELOW_DB {
            tail_to = Some(duration_ms.min(f.time_of((last + 1) as f64)));
            last = music;
        }
    }
    let end = duration_ms.min(f.time_of((last + 1) as f64) + END_MARGIN_MS);
    let mut k = last;
    while k > 0 && s[k] < body - OUTRO_BELOW_DB {
        k -= 1;
    }
    if ((last - k) as f64) > FADE_OUT_MS / f.hop_ms.max(1e-6) {
        let slow = smoothed_db(f, 2_000.0);
        while k > 0 && slow[k] < body - FADE_STARTS_DB {
            k -= 1;
        }
    }
    let outro = end.min(f.time_of(k as f64));
    let from = f.start_ms.max(outro - BEAT_SPAN_MS);
    let to = outro.max(f.start_ms + BEAT_SPAN_MS / 2);
    let beat = beat_grid(f, Some(from), Some(to)).map(|b| with_downbeat(f, b, from, to));
    let level = body_level(f, 0, body_end);
    Some(Ending {
        end_ms: end,
        outro_ms: outro,
        beat,
        wave: Some(Wave::from_features(f, 240)),
        key: chroma_vec.and_then(|c| estimate_key(Some(c))),
        level_db: Some(level),
        vocals_end_ms: vocals_end(f, Some(f.start_ms), Some(end)).filter(|&v| v < end),
        levels: Some(LevelCurve::from_features(f, 0, body_end, 50)),
        tail_to_ms: tail_to.filter(|&t| t > end),
    })
}

pub fn analyze_opening(f: &Features, chroma_vec: Option<&[f32; 12]>) -> Option<Opening> {
    if f.len() < 100 {
        return None;
    }
    let s = smoothed_db(f, 200.0);
    let body = percentile(&s, 0.8);
    if body < -60.0 {
        return None;
    }
    let floor = (body - SILENCE_BELOW_DB).max(-65.0);
    let mut first = 0usize;
    while first < f.len() && f.power_db[first] < floor {
        first += 1;
    }
    if first >= f.len() {
        return None;
    }
    let start = (f.time_of(first as f64) - START_MARGIN_MS).max(0);
    let intro = smoothed_db(f, 1_000.0);
    let a = f.index_of(start);
    let b = f.len().min(f.index_of(start + INTRO_SPAN_MS) + 1);
    let mut power = 0.0;
    for i in a..b {
        power += 10.0_f64.powf(intro[i] as f64 / 10.0);
    }
    let intro_db = db((power / b.saturating_sub(a).max(1) as f64) as f32);
    let full = body.max(percentile(&intro[a..], 0.9));
    let quiet = intro_db <= full - QUIET_INTRO_DB;
    let body_at = if !quiet {
        None
    } else {
        let mut i = a;
        while i < f.len() && intro[i] < full - BODY_REACHED_DB {
            i += 1;
        }
        if i < f.len() {
            let lead_hops = (1_000.0 / f.hop_ms.max(1e-6)).round() as usize;
            let mut j = i.saturating_sub(lead_hops).max(a);
            while j + 1 < f.len() && s[j] < full - BODY_REACHED_DB {
                j += 1;
            }
            Some(f.time_of(j as f64))
        } else {
            None
        }
    };
    let beat_from = body_at
        .filter(|&at| f.end_ms() - at >= MIN_BEAT_READ_MS)
        .unwrap_or(start);
    let beat_of_intro = quiet && beat_from == start;
    let beat = beat_grid(f, Some(beat_from), Some(beat_from + BEAT_SPAN_MS))
        .map(|b| with_downbeat(f, b, beat_from, beat_from + BEAT_SPAN_MS));
    let body_from = body_at
        .map(|at| f.index_of(at))
        .filter(|&idx| f.len().saturating_sub(idx) >= MIN_BODY_HOPS)
        .unwrap_or(0);
    let level = body_level(f, body_from, f.len());
    Some(Opening {
        start_ms: start,
        quiet_intro: quiet,
        beat,
        wave: Some(Wave::from_features(f, 240)),
        key: chroma_vec.and_then(|c| estimate_key(Some(c))),
        level_db: Some(level),
        body_at_ms: body_at,
        levels: Some(LevelCurve::from_features(f, body_from, f.len(), 50)),
        beat_of_intro,
    })
}

/// Counts clear peaks per second in an onset curve at least 120 ms apart.
pub fn onsets_per_second(onset: &[f32], hop_ms: f64) -> f64 {
    if onset.len() < 3 || hop_ms <= 0.0 {
        return 0.0;
    }
    let n = onset.len() as f64;
    let mean = onset.iter().map(|&v| v as f64).sum::<f64>() / n;
    let var = onset
        .iter()
        .map(|&v| {
            let d = v as f64 - mean;
            d * d
        })
        .sum::<f64>()
        / n;
    let line = mean + var.sqrt();
    let gap = (120.0 / hop_ms).round().max(1.0) as isize;
    let mut count = 0usize;
    let mut last = -gap;
    for i in 1..(onset.len() - 1) {
        let v = onset[i] as f64;
        if v > line
            && onset[i] >= onset[i - 1]
            && onset[i] >= onset[i + 1]
            && (i as isize - last) >= gap
        {
            count += 1;
            last = i as isize;
        }
    }
    count as f64 / (n * hop_ms / 1000.0)
}

/// Extracts `SongTraits` from a decoded stretch when sufficiently long and audible.
pub fn traits_of(f: &Features, key: Option<&Key>) -> Option<SongTraits> {
    let duration_ms = f.len() as f64 * f.hop_ms;
    if duration_ms < TRAIT_MIN_READ_MS {
        return None;
    }
    let level = body_level(f, 0, f.len());
    if level < -60.0 {
        return None;
    }
    let beat = beat_grid(f, None, None);
    let busy = (onsets_per_second(&f.onset, f.hop_ms) / BUSY_AT).clamp(0.0, 1.0);
    let punch = (onsets_per_second(&f.bass, f.hop_ms) / PUNCH_AT).clamp(0.0, 1.0);
    let loud = (((level - QUIET_DB) / (LOUD_DB - QUIET_DB)) as f64).clamp(0.0, 1.0);
    let drive = if beat.as_ref().is_some_and(Beat::is_sure) {
        0.1
    } else {
        0.0
    };
    let energy = ((0.3 * busy + 0.2 * punch) * (0.5 + 0.5 * loud) + 0.4 * loud + drive)
        .clamp(0.0, 1.0);
    let sure_key = key.filter(|k| k.confidence >= KEY_SURE_CONFIDENCE);
    Some(SongTraits::new(
        beat.filter(Beat::is_sure).map(|b| b.bpm() as f32),
        sure_key.map(Key::camelot_number),
        sure_key.map(|k| k.minor),
        energy as f32,
        1,
    ))
}

/// Matches a 12-bin chromagram (C..B) against Krumhansl-Kessler major and minor profiles.
pub fn estimate_key(chroma_vec: Option<&[f32; 12]>) -> Option<Key> {
    let c = chroma_vec?;
    if c.iter().all(|&v| v <= 0.0) {
        return None;
    }
    let mut best = -2.0f64;
    let mut second = -2.0f64;
    let mut best_tonic = 0u8;
    let mut best_minor = false;
    for minor in [false, true] {
        let profile = if minor { &MINOR_PROFILE } else { &MAJOR_PROFILE };
        for tonic in 0..12 {
            let mut rotated = [0.0f64; 12];
            for i in 0..12 {
                rotated[i] = c[(i + tonic) % 12] as f64;
            }
            let r = pearson_r(&rotated, profile);
            if r > best {
                second = best;
                best = r;
                best_tonic = tonic as u8;
                best_minor = minor;
            } else if r > second {
                second = r;
            }
        }
    }
    if best < 0.5 {
        return None;
    }
    Some(Key {
        tonic: best_tonic,
        minor: best_minor,
        confidence: (best - second) as f32,
    })
}

fn pearson_r(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let ma = a.iter().sum::<f64>() / 12.0;
    let mb = b.iter().sum::<f64>() / 12.0;
    let (mut num, mut da, mut db_sum) = (0.0, 0.0, 0.0);
    for i in 0..12 {
        let x = a[i] - ma;
        let y = b[i] - mb;
        num += x * y;
        da += x * x;
        db_sum += y * y;
    }
    if da <= 0.0 || db_sum <= 0.0 {
        0.0
    } else {
        num / (da * db_sum).sqrt()
    }
}

/// Computes normalized 12-pitch-class energy (`C..B`) via 4096-pt half-overlapping Hann FFTs.
pub fn chroma(samples: &[f32], sample_rate: u32) -> Option<[f32; 12]> {
    const N: usize = 4096;
    if samples.len() < N * 4 || sample_rate == 0 {
        return None;
    }
    let window: Vec<f64> = (0..N)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / (N - 1) as f64).cos())
        .collect();
    let lo = ((55.0 * N as f64 / sample_rate as f64) as usize).max(1);
    let hi = ((1_800.0 * N as f64 / sample_rate as f64) as usize).min(N / 2 - 1);
    if lo > hi {
        return None;
    }
    let note_of: Vec<i8> = (0..=hi)
        .map(|k| {
            if k < lo {
                -1
            } else {
                let freq = k as f64 * sample_rate as f64 / N as f64;
                let midi = 69.0 + 12.0 * (freq / 440.0).log2();
                (midi.round() as i32).rem_euclid(12) as i8
            }
        })
        .collect();

    let mut out = [0.0f64; 12];
    let mut re = vec![0.0f64; N];
    let mut im = vec![0.0f64; N];
    let mut start = 0usize;
    while start + N <= samples.len() {
        for i in 0..N {
            re[i] = samples[start + i] as f64 * window[i];
            im[i] = 0.0;
        }
        fft_radix2(&mut re, &mut im);
        for k in lo..=hi {
            let note = note_of[k];
            if note >= 0 {
                let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
                out[note as usize] += mag.sqrt();
            }
        }
        start += N / 2;
    }
    let top = out.iter().copied().fold(0.0f64, f64::max);
    if top <= 0.0 {
        return None;
    }
    let mut res = [0.0f32; 12];
    for i in 0..12 {
        res[i] = (out[i] / top) as f32;
    }
    Some(res)
}

fn fft_radix2(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let ang = -2.0 * PI / len as f64;
        let wr = ang.cos();
        let wi = ang.sin();
        let mut i = 0usize;
        while i < n {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..(len / 2) {
                let u = i + k;
                let v = u + len / 2;
                let ar = re[v] * cr - im[v] * ci;
                let ai = re[v] * ci + im[v] * cr;
                re[v] = re[u] - ar;
                im[v] = im[u] - ai;
                re[u] += ar;
                im[u] += ai;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
            i += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_click_track(sample_rate: u32, duration_sec: f64, bpm: f64, kick_every: usize) -> Vec<f32> {
        let total = (sample_rate as f64 * duration_sec) as usize;
        let mut out = vec![0.005f32; total];
        let beat_sec = 60.0 / bpm;
        let mut t_sec = 0.0;
        let mut beat_idx = 0usize;
        while t_sec < duration_sec {
            let start = (t_sec * sample_rate as f64) as usize;
            let len = (sample_rate as usize / 20).min(total.saturating_sub(start));
            let is_kick = beat_idx % kick_every == 0;
            let freq = if is_kick { 75.0 } else { 900.0 };
            let amp = if is_kick { 0.9 } else { 0.45 };
            for i in 0..len {
                let env = (-(i as f64) / (sample_rate as f64 * 0.015)).exp();
                out[start + i] +=
                    (amp * env * (2.0 * PI * freq * i as f64 / sample_rate as f64).sin()) as f32;
            }
            beat_idx += 1;
            t_sec += beat_sec;
        }
        out
    }

    #[test]
    fn beat_grid_and_downbeat_detect_120_bpm_clicks() {
        let sr = 22_050;
        let pcm = synth_click_track(sr, 16.0, 120.0, 4);
        let mut meter = FeatureMeter::new(sr, 0);
        meter.push_slice(&pcm);
        let feat = meter.features();
        let beat = beat_grid(&feat, None, None).expect("beat detected");
        assert!((beat.bpm() - 120.0).abs() < 2.0, "got bpm={}", beat.bpm());
        assert!(beat.confidence >= BEAT_SURE_CONFIDENCE);
        let with_bar = with_downbeat(&feat, beat, 0, 16_000);
        assert!(with_bar.group_beats == 4 || with_bar.group_beats == 2);
        let t = traits_of(&feat, None).expect("traits extracted");
        assert!(t.bpm.is_some());
        assert!(t.energy > 0.15);
    }

    #[test]
    fn chroma_and_estimate_key_identify_c_major_triad() {
        let sr = 11_025;
        let total = sr * 4;
        let mut samples = vec![0.0f32; total];
        // Strong C4 (261.63), E4 (329.63), G4 (392.00) chord
        for i in 0..total {
            let t = i as f64 / sr as f64;
            samples[i] = (0.4 * (2.0 * PI * 261.63 * t).sin()
                + 0.35 * (2.0 * PI * 329.63 * t).sin()
                + 0.35 * (2.0 * PI * 392.00 * t).sin()) as f32;
        }
        let ch = chroma(&samples, sr as u32).expect("chroma computed");
        let k = estimate_key(Some(&ch)).expect("key estimated");
        assert_eq!(k.tonic, 0);
        assert!(!k.minor);
        assert_eq!(k.camelot(), "8B");
    }
}
