use serde::{Deserialize, Serialize};

use crate::eq::MAX_CHANNELS;
use crate::filters::{Biquad, FilterKind};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BassConfig {
    pub enabled: bool,
    /// Sub-bass low-shelf boost centered at 55 Hz (dB, 0..10).
    pub sub_shelf_db: f32,
    /// Soft second/third harmonic warmth (0.0..1.0) preserving upper bass clarity.
    pub harmonic_warmth: f32,
    /// Tight subsonic high-pass at 24 Hz to keep low end clean and protect excursion headroom.
    pub subsonic_filter: bool,
}

impl Default for BassConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            sub_shelf_db: 0.0,
            harmonic_warmth: 0.0,
            subsonic_filter: true,
        }
    }
}

/// Sculpted bass processor separating sub-bass weight from muddy mid-bass (150-300 Hz).
pub struct BassEngine {
    channels: usize,
    enabled: bool,
    sub_shelf: [Biquad; MAX_CHANNELS],
    mud_dip: [Biquad; MAX_CHANNELS],
    subsonic_hp: [Biquad; MAX_CHANNELS],
    lp_split: [Biquad; MAX_CHANNELS],
    warmth: f64,
    subsonic: bool,
}

impl BassEngine {
    pub fn new(sample_rate_hz: u32, channels: u16) -> Self {
        let mut engine = Self {
            channels: (channels as usize).clamp(1, MAX_CHANNELS),
            enabled: false,
            sub_shelf: [Biquad::bypass(); MAX_CHANNELS],
            mud_dip: [Biquad::bypass(); MAX_CHANNELS],
            subsonic_hp: [Biquad::bypass(); MAX_CHANNELS],
            lp_split: [Biquad::bypass(); MAX_CHANNELS],
            warmth: 0.0,
            subsonic: false,
        };
        engine.configure(sample_rate_hz, channels, &BassConfig::default());
        engine
    }

    pub fn configure(&mut self, sample_rate_hz: u32, channels: u16, cfg: &BassConfig) {
        self.channels = (channels as usize).clamp(1, MAX_CHANNELS);
        let fs = sample_rate_hz.max(8000) as f64;
        self.enabled = cfg.enabled && (cfg.sub_shelf_db.abs() > 0.05 || cfg.harmonic_warmth > 0.01);
        self.warmth = (cfg.harmonic_warmth as f64).clamp(0.0, 1.0);
        self.subsonic = cfg.subsonic_filter;

        let shelf_db = (cfg.sub_shelf_db as f64).clamp(0.0, 10.0);
        // Gently scoop -1.5 dB at 190 Hz when boosting bass strongly so vocals never mask
        let anti_mud_db = -(shelf_db * 0.22).min(2.2);
        for ch in 0..self.channels {
            self.sub_shelf[ch].set_params(FilterKind::LowShelf, fs, 62.0, 0.72, shelf_db);
            self.mud_dip[ch].set_params(FilterKind::Peaking, fs, 195.0, 1.1, anti_mud_db);
            self.subsonic_hp[ch].set_params(FilterKind::HighPass, fs, 24.0, std::f64::consts::FRAC_1_SQRT_2, 0.0);
            self.lp_split[ch].set_params(FilterKind::LowPass, fs, 110.0, std::f64::consts::FRAC_1_SQRT_2, 0.0);
        }
    }

    pub fn is_active(&self) -> bool {
        self.enabled
    }

    #[inline]
    pub fn process_interleaved(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        let ch_count = self.channels;
        for frame in samples.chunks_exact_mut(ch_count) {
            for (ch, s) in frame.iter_mut().enumerate() {
                let mut v = *s as f64;
                if self.subsonic {
                    v = self.subsonic_hp[ch].process(v);
                }
                v = self.sub_shelf[ch].process(v);
                v = self.mud_dip[ch].process(v);
                if self.warmth > 0.01 {
                    let low = self.lp_split[ch].process(v);
                    // Even + odd subtle saturation strictly on <= 110 Hz sub band
                    let sat = (low * (1.0 + self.warmth * 1.4)).tanh() - low;
                    v += sat * (self.warmth * 0.45);
                }
                *s = v as f32;
            }
        }
    }

    pub fn reset(&mut self) {
        for ch in 0..MAX_CHANNELS {
            self.sub_shelf[ch].reset();
            self.mud_dip[ch].reset();
            self.subsonic_hp[ch].reset();
            self.lp_split[ch].reset();
        }
    }
}
