use super::*;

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

pub(super) fn pearson_r(a: &[f64; 12], b: &[f64; 12]) -> f64 {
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

pub(super) fn fft_radix2(re: &mut [f64], im: &mut [f64]) {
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
