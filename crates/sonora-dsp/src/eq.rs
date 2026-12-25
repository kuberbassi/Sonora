use serde::{Deserialize, Serialize};

use crate::filters::{Biquad, FilterKind};

pub const GRAPHIC_EQ_FREQS_HZ: [f64; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
/// Canonical 10-band graphic EQ presets shared with desktop `AudioEngine.ts`.
pub const GRAPHIC_EQ_PRESETS: &[(&str, [f32; 10])] = &[
    ("Flat", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Acoustic", [2.0, 2.0, 1.0, 0.0, 1.0, 1.0, 2.0, 3.0, 2.0, 1.0]),
    ("Bass Boost", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]),
    ("Vocal", [-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0]),
    ("Electronic", [4.0, 3.0, 1.0, 0.0, -2.0, 0.0, 2.0, 3.0, 4.0, 4.0]),
    ("Late Night", [3.0, 2.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0, 2.0, 2.0]),
];
pub const MAX_CHANNELS: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParametricBand {
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
    pub kind: FilterKind,
    pub enabled: bool,
}

impl ParametricBand {
    pub fn graphic_preset_bands(gains_db: &[f32; 10]) -> Vec<Self> {
        GRAPHIC_EQ_FREQS_HZ
            .iter()
            .enumerate()
            .map(|(idx, &freq)| ParametricBand {
                freq_hz: freq,
                gain_db: gains_db[idx] as f64,
                q: if idx == 0 || idx == 9 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.2 },
                kind: if idx == 0 {
                    FilterKind::LowShelf
                } else if idx == 9 {
                    FilterKind::HighShelf
                } else {
                    FilterKind::Peaking
                },
                enabled: gains_db[idx].abs() > 0.01,
            })
            .collect()
    }
}

/// Multi-channel smoothed Parametric EQ bank with automatic preamp headroom scaling.
pub struct ParametricEq {
    channels: usize,
    sample_rate: f64,
    preamp_linear: f64,
    target_preamp_linear: f64,
    filters: Vec<[Biquad; MAX_CHANNELS]>,
    active_count: usize,
}

impl ParametricEq {
    pub fn new(sample_rate_hz: u32, channels: u16) -> Self {
        Self {
            channels: (channels as usize).clamp(1, MAX_CHANNELS),
            sample_rate: sample_rate_hz.max(8000) as f64,
            preamp_linear: 1.0,
            target_preamp_linear: 1.0,
            filters: Vec::with_capacity(16),
            active_count: 0,
        }
    }

    pub fn configure(&mut self, sample_rate_hz: u32, channels: u16, bands: &[ParametricBand], preamp_db: f64, auto_headroom: bool) {
        self.channels = (channels as usize).clamp(1, MAX_CHANNELS);
        self.sample_rate = sample_rate_hz.max(8000) as f64;

        let active_bands: Vec<&ParametricBand> = bands.iter().filter(|b| b.enabled).collect();
        self.active_count = active_bands.len();
        if self.filters.len() < self.active_count {
            self.filters.resize(self.active_count, [Biquad::bypass(); MAX_CHANNELS]);
        }

        let mut max_boost_db = 0.0_f64;
        for (slot, band) in active_bands.iter().enumerate() {
            if band.gain_db > max_boost_db {
                max_boost_db = band.gain_db;
            }
            for ch in 0..self.channels {
                self.filters[slot][ch].set_params(
                    band.kind,
                    self.sample_rate,
                    band.freq_hz,
                    band.q,
                    band.gain_db.clamp(-24.0, 24.0),
                );
            }
        }

        let headroom_trim = if auto_headroom && max_boost_db > 0.5 {
            -(max_boost_db * 0.75).min(12.0)
        } else {
            0.0
        };
        self.target_preamp_linear = 10.0_f64.powf((preamp_db + headroom_trim) / 20.0);
    }

    pub fn is_active(&self) -> bool {
        self.active_count > 0 || (self.target_preamp_linear - 1.0).abs() > 0.002
    }

    #[inline]
    pub fn process_interleaved(&mut self, samples: &mut [f32]) {
        if self.active_count == 0 && (self.preamp_linear - 1.0).abs() < 1e-4 && (self.target_preamp_linear - 1.0).abs() < 1e-4 {
            return;
        }
        let ch_count = self.channels;
        let alpha = 0.004_f64;
        for frame in samples.chunks_exact_mut(ch_count) {
            self.preamp_linear += (self.target_preamp_linear - self.preamp_linear) * alpha;
            for (ch, s) in frame.iter_mut().enumerate() {
                let mut v = (*s as f64) * self.preamp_linear;
                for slot in 0..self.active_count {
                    v = self.filters[slot][ch].process(v);
                }
                *s = v as f32;
            }
        }
    }

    pub fn reset(&mut self) {
        for bank in &mut self.filters {
            for bq in bank.iter_mut() {
                bq.reset();
            }
        }
    }
}
