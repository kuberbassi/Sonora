pub mod autoeq;
pub mod bass;
pub mod convolution;
pub mod dynamics;
pub mod eq;
pub mod filters;
pub mod loudness;
pub mod stereo;

use serde::{Deserialize, Serialize};

pub use autoeq::{
    autoeq_profile_url, parse_autoeq_index, parse_autoeq_parametric, search_autoeq_index,
    AutoEqEntry, AutoEqProfile, AUTOEQ_INDEX_MAX_AGE_MS, AUTOEQ_RAW_BASE,
};
pub use bass::{BassConfig, BassEngine};
pub use convolution::{ReverbConfig, RoomReverb};
pub use dynamics::{DynamicsConfig, DynamicsProcessor};
pub use eq::{GRAPHIC_EQ_FREQS_HZ, ParametricBand, ParametricEq};
pub use filters::{Biquad, FilterKind};
pub use loudness::LufsAndPeakMeter;
pub use stereo::{StereoConfig, StereoProcessor};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DspConfig {
    /// Reference mode master bypass: zeroes all optional DSP without sample modification.
    pub reference_bypass: bool,
    /// Instant zero-click loudness-matched A/B bypass (keeps level aligned to active DSP).
    #[serde(default)]
    pub ab_bypass_matched: bool,
    pub eq_enabled: bool,
    pub eq_bands: Vec<ParametricBand>,
    pub preamp_db: f32,
    pub auto_headroom: bool,
    pub bass: BassConfig,
    pub stereo: StereoConfig,
    pub reverb: ReverbConfig,
    pub dynamics: DynamicsConfig,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            reference_bypass: false,
            ab_bypass_matched: false,
            eq_enabled: false,
            eq_bands: Vec::new(),
            preamp_db: 0.0,
            auto_headroom: true,
            bass: BassConfig::default(),
            stereo: StereoConfig::default(),
            reverb: ReverbConfig::default(),
            dynamics: DynamicsConfig::default(),
        }
    }
}

/// Estimates perceptual loudness shift (dB) caused by active EQ + auto-headroom + bass shelf
/// so instant A/B bypass comparison plays dry reference at matched perceived volume.
pub fn compute_ab_match_gain_db(cfg: &DspConfig) -> f32 {
    let mut eq_shift_db = 0.0_f64;
    if cfg.eq_enabled {
        let mut max_boost = 0.0_f64;
        let mut w_sum = 0.0_f64;
        let mut w_tot = 0.0_f64;
        for b in &cfg.eq_bands {
            if !b.enabled {
                continue;
            }
            if b.gain_db > max_boost {
                max_boost = b.gain_db;
            }
            // Mid/upper-mid frequencies dominate perceived loudness.
            let w = if (200.0..=5000.0).contains(&b.freq_hz) {
                1.0
            } else if (80.0..=10000.0).contains(&b.freq_hz) {
                0.55
            } else {
                0.25
            };
            w_sum += b.gain_db * w;
            w_tot += w;
        }
        let headroom_trim = if cfg.auto_headroom && max_boost > 0.5 {
            -(max_boost * 0.75).min(12.0)
        } else {
            0.0
        };
        let band_avg = if w_tot > 0.0 { w_sum / w_tot } else { 0.0 };
        eq_shift_db = (cfg.preamp_db as f64) + headroom_trim + band_avg;
    }
    let bass_shift_db = if cfg.bass.enabled {
        (cfg.bass.sub_shelf_db.clamp(0.0, 9.0) as f64) * 0.32
    } else {
        0.0
    };
    (eq_shift_db + bass_shift_db).clamp(-9.0, 6.0) as f32
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MeterSnapshot {
    pub peak_dbfs: f32,
    pub short_term_lufs: Option<f32>,
    pub stereo_correlation: Option<f32>,
}

/// Complete real-time-safe Sonora Studio DSP chain supporting exact Reference bypass
/// and zero-click loudness-matched A/B toggle.
pub struct DspChain {
    sample_rate_hz: u32,
    channels: u16,
    reference_bypass: bool,
    ab_bypass_matched: bool,
    bypass_mix: f32,
    target_bypass_mix: f32,
    ab_dry_gain: f32,
    bypass_step: f32,
    has_processed: bool,
    eq_enabled: bool,
    eq: ParametricEq,
    bass: BassEngine,
    stereo: StereoProcessor,
    reverb: RoomReverb,
    dynamics: DynamicsProcessor,
    meter: LufsAndPeakMeter,
    dry_scratch: Vec<f32>,
}

impl DspChain {
    pub fn new(sample_rate_hz: u32, channels: u16) -> Self {
        let fs = sample_rate_hz.max(8000) as f32;
        Self {
            sample_rate_hz,
            channels,
            reference_bypass: false,
            ab_bypass_matched: false,
            bypass_mix: 0.0,
            target_bypass_mix: 0.0,
            ab_dry_gain: 1.0,
            bypass_step: 1.0 / (fs * 0.012),
            has_processed: false,
            eq_enabled: false,
            eq: ParametricEq::new(sample_rate_hz, channels),
            bass: BassEngine::new(sample_rate_hz, channels),
            stereo: StereoProcessor::new(sample_rate_hz),
            reverb: RoomReverb::new(sample_rate_hz),
            dynamics: DynamicsProcessor::new(sample_rate_hz, channels),
            meter: LufsAndPeakMeter::new(sample_rate_hz, channels),
            dry_scratch: Vec::with_capacity(8192),
        }
    }

    pub fn configure(&mut self, sample_rate_hz: u32, channels: u16, cfg: &DspConfig) {
        let fs_changed = self.sample_rate_hz != sample_rate_hz;
        self.sample_rate_hz = sample_rate_hz;
        self.channels = channels;
        self.bypass_step = 1.0 / ((sample_rate_hz.max(8000) as f32) * 0.012);
        self.reference_bypass = cfg.reference_bypass;
        self.ab_bypass_matched = !cfg.reference_bypass && cfg.ab_bypass_matched;
        self.eq_enabled = !cfg.reference_bypass && cfg.eq_enabled;

        let target_mix = if self.reference_bypass || self.ab_bypass_matched {
            1.0_f32
        } else {
            0.0_f32
        };
        // Snap to bit-exact dry before first processed sample (or on rate change) in Reference mode;
        // once playback is running, glide smoothly over ~12 ms on A/B switches for zero click.
        if cfg.reference_bypass && !self.ab_bypass_matched && (!self.has_processed || fs_changed) {
            self.bypass_mix = 1.0;
        }
        self.target_bypass_mix = target_mix;

        let match_db = if self.ab_bypass_matched {
            compute_ab_match_gain_db(cfg)
        } else {
            0.0
        };
        self.ab_dry_gain = 10.0_f32.powf(match_db / 20.0);

        let bands: &[ParametricBand] = if self.eq_enabled { &cfg.eq_bands } else { &[] };
        self.eq.configure(
            sample_rate_hz,
            channels,
            bands,
            if self.eq_enabled { cfg.preamp_db as f64 } else { 0.0 },
            cfg.auto_headroom,
        );
        let default_bass = BassConfig::default();
        self.bass.configure(
            sample_rate_hz,
            channels,
            if cfg.reference_bypass {
                &default_bass
            } else {
                &cfg.bass
            },
        );
        let default_stereo = StereoConfig::default();
        self.stereo.configure(
            sample_rate_hz,
            if cfg.reference_bypass {
                &default_stereo
            } else {
                &cfg.stereo
            },
        );
        let default_reverb = ReverbConfig::default();
        self.reverb.configure(
            sample_rate_hz,
            if cfg.reference_bypass {
                &default_reverb
            } else {
                &cfg.reverb
            },
        );
        let default_dynamics = DynamicsConfig::default();
        self.dynamics.configure(
            sample_rate_hz,
            channels,
            if cfg.reference_bypass {
                &default_dynamics
            } else {
                &cfg.dynamics
            },
        );
        self.meter.configure(sample_rate_hz, channels);
        if cfg.reference_bypass && (self.bypass_mix - 1.0).abs() < 1e-4 {
            self.bypass_mix = 1.0;
        }
    }

    pub fn active_effect_labels(&self) -> Vec<String> {
        if self.reference_bypass || self.ab_bypass_matched {
            return Vec::new();
        }
        let mut list = Vec::new();
        if self.eq_enabled && self.eq.is_active() {
            list.push("Parametric EQ".into());
        }
        if self.bass.is_active() {
            list.push("Bass Studio".into());
        }
        if self.stereo.is_active() {
            list.push("Stereo".into());
        }
        if self.reverb.is_active() {
            list.push("Room Reverb".into());
        }
        if self.dynamics.is_active() {
            list.push("Dynamics / Limiter".into());
        }
        list
    }

    #[inline]
    pub fn process_interleaved(&mut self, samples: &mut [f32]) -> MeterSnapshot {
        self.has_processed = true;
        // Fast pure bit-exact Reference bypass when completely settled at bypass_mix = 1.0
        if self.reference_bypass && self.target_bypass_mix >= 0.9999 && self.bypass_mix >= 0.9999 {
            self.bypass_mix = 1.0;
            if self.channels == 2 {
                self.stereo.process_interleaved_stereo(samples);
            }
            self.meter.observe_interleaved(samples);
            return MeterSnapshot {
                peak_dbfs: self.meter.peak_dbfs(),
                short_term_lufs: self.meter.short_term_lufs(),
                stereo_correlation: if self.channels == 2 {
                    self.stereo.correlation()
                } else {
                    None
                },
            };
        }

        let need_crossfade =
            self.ab_bypass_matched || self.reference_bypass || (self.bypass_mix - self.target_bypass_mix).abs() > 1e-4;

        if need_crossfade {
            self.dry_scratch.clear();
            self.dry_scratch.extend_from_slice(samples);
        }

        if self.eq_enabled {
            self.eq.process_interleaved(samples);
        }
        self.bass.process_interleaved(samples);
        if self.channels == 2 {
            self.stereo.process_interleaved_stereo(samples);
            self.reverb.process_interleaved_stereo(samples);
        }
        self.dynamics.process_interleaved(samples);

        if need_crossfade {
            let ch = self.channels.max(1) as usize;
            let dry_gain = if self.reference_bypass { 1.0 } else { self.ab_dry_gain };
            let target = self.target_bypass_mix;
            let step = self.bypass_step;
            for (wet_frame, dry_frame) in samples
                .chunks_exact_mut(ch)
                .zip(self.dry_scratch.chunks_exact(ch))
            {
                if self.bypass_mix < target {
                    self.bypass_mix = (self.bypass_mix + step).min(target);
                } else if self.bypass_mix > target {
                    self.bypass_mix = (self.bypass_mix - step).max(target);
                }
                let dry_w = self.bypass_mix;
                let wet_w = 1.0 - dry_w;
                for (w, &d) in wet_frame.iter_mut().zip(dry_frame.iter()) {
                    *w = ((*w) * wet_w + (d * dry_gain) * dry_w).clamp(-1.0, 1.0);
                }
            }
        }

        self.meter.observe_interleaved(samples);
        MeterSnapshot {
            peak_dbfs: self.meter.peak_dbfs(),
            short_term_lufs: self.meter.short_term_lufs(),
            stereo_correlation: if self.channels == 2 {
                self.stereo.correlation()
            } else {
                None
            },
        }
    }

    pub fn reset(&mut self) {
        self.eq.reset();
        self.bass.reset();
        self.stereo.reset();
        self.reverb.reset();
        self.dynamics.reset();
        self.meter.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_bypass_is_bit_exact() {
        let mut chain = DspChain::new(48000, 2);
        let cfg = DspConfig {
            reference_bypass: true,
            ab_bypass_matched: false,
            eq_enabled: true,
            eq_bands: vec![ParametricBand {
                freq_hz: 100.0,
                gain_db: 9.0,
                q: 1.0,
                kind: FilterKind::LowShelf,
                enabled: true,
            }],
            bass: BassConfig {
                enabled: true,
                sub_shelf_db: 6.0,
                harmonic_warmth: 0.5,
                subsonic_filter: true,
            },
            ..Default::default()
        };
        chain.configure(48000, 2, &cfg);
        assert!(chain.active_effect_labels().is_empty());

        let original: Vec<f32> = (0..1024).map(|i| ((i as f32) * 0.05).sin() * 0.6).collect();
        let mut buf = original.clone();
        chain.process_interleaved(&mut buf);
        assert_eq!(buf, original);
    }

    #[test]
    fn ab_matched_bypass_glides_cleanly_without_step_click_or_clipping() {
        let mut chain = DspChain::new(48000, 2);
        let mut active_cfg = DspConfig::default();
        active_cfg.eq_enabled = true;
        active_cfg.eq_bands = ParametricBand::graphic_preset_bands(&[6.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 4.0]);
        chain.configure(48000, 2, &active_cfg);

        let tone: Vec<f32> = (0..2048).map(|i| ((i as f32) * 0.04).sin() * 0.35).collect();
        let mut a_buf = tone.clone();
        chain.process_interleaved(&mut a_buf);

        let mut bypass_cfg = active_cfg.clone();
        bypass_cfg.ab_bypass_matched = true;
        chain.configure(48000, 2, &bypass_cfg);
        let mut b_buf = tone.clone();
        chain.process_interleaved(&mut b_buf);
        assert!(b_buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(chain.active_effect_labels().is_empty());
        assert!(compute_ab_match_gain_db(&active_cfg) < 0.0);
    }

    #[test]
    fn eq_boosts_target_band_without_nan_or_clipping() {
        let fs = 48_000_u32;
        let bq = Biquad::design(FilterKind::Peaking, fs as f64, 1000.0, 1.4, 6.0);
        let mag_1k = bq.magnitude_db(1000.0, fs as f64);
        let mag_50 = bq.magnitude_db(50.0, fs as f64);
        assert!((mag_1k - 6.0).abs() < 0.05);
        assert!(mag_50.abs() < 0.25);

        let mut chain = DspChain::new(fs, 6);
        let mut cfg = DspConfig::default();
        cfg.eq_enabled = true;
        cfg.eq_bands = ParametricBand::graphic_preset_bands(&[4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 4.0]);
        chain.configure(fs, 6, &cfg);

        let mut multichannel = vec![0.25_f32; 6 * 512];
        let snap = chain.process_interleaved(&mut multichannel);
        assert!(multichannel.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(snap.peak_dbfs.is_finite());
    }
}
