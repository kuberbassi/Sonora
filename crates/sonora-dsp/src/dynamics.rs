use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicsConfig {
    pub normalize_enabled: bool,
    /// Optional ReplayGain / LUFS gain trim measured from metadata or track analysis (dB).
    pub track_gain_db: f32,
    /// Enables smooth peak limiting (-1.0 dBTP) when boosts approach full scale.
    pub true_peak_limiter: bool,
}

impl Default for DynamicsConfig {
    fn default() -> Self {
        Self {
            normalize_enabled: false,
            track_gain_db: 0.0,
            true_peak_limiter: true,
        }
    }
}

/// Optional ReplayGain scaler and smooth look-ahead-free peak safety limiter.
/// Strictly inactive when `Reference` bypass is active or gain/limiter are disabled.
pub struct DynamicsProcessor {
    channels: usize,
    gain_linear: f32,
    limiter_enabled: bool,
    env: f32,
    release_coeff: f32,
}

impl DynamicsProcessor {
    pub fn new(sample_rate_hz: u32, channels: u16) -> Self {
        let fs = sample_rate_hz.max(8000) as f32;
        Self {
            channels: (channels as usize).clamp(1, 8),
            gain_linear: 1.0,
            limiter_enabled: false,
            env: 0.0,
            release_coeff: (-1.0 / (fs * 0.08)).exp(),
        }
    }

    pub fn configure(&mut self, sample_rate_hz: u32, channels: u16, cfg: &DynamicsConfig) {
        self.channels = (channels as usize).clamp(1, 8);
        let fs = sample_rate_hz.max(8000) as f32;
        self.release_coeff = (-1.0 / (fs * 0.08)).exp();
        self.gain_linear = if cfg.normalize_enabled {
            10.0_f32.powf(cfg.track_gain_db.clamp(-18.0, 12.0) / 20.0)
        } else {
            1.0
        };
        self.limiter_enabled = cfg.true_peak_limiter;
    }

    pub fn is_active(&self) -> bool {
        (self.gain_linear - 1.0).abs() > 0.002 || self.limiter_enabled
    }

    #[inline]
    pub fn process_interleaved(&mut self, samples: &mut [f32]) {
        if !self.is_active() {
            return;
        }
        let gain = self.gain_linear;
        let limit_ceil = 0.89125_f32; // -1.0 dBTP
        let ch = self.channels;
        for frame in samples.chunks_exact_mut(ch) {
            let mut max_s = 0.0_f32;
            for s in frame.iter_mut() {
                *s *= gain;
                let a = s.abs();
                if a > max_s {
                    max_s = a;
                }
            }
            if self.limiter_enabled {
                if max_s > self.env {
                    self.env = max_s;
                } else {
                    self.env = self.env * self.release_coeff + max_s * (1.0 - self.release_coeff);
                }
                if self.env > limit_ceil {
                    let attn = limit_ceil / self.env;
                    for s in frame.iter_mut() {
                        *s *= attn;
                    }
                }
            }
        }
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
    }
}
