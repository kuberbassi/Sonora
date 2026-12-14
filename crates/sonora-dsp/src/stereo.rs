use serde::{Deserialize, Serialize};

use crate::filters::{Biquad, FilterKind};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StereoConfig {
    pub enabled: bool,
    /// Mid/Side width factor (`1.0` = unmodified stereo, `0.0` = mono, `1.25` = gentle wide).
    pub width: f32,
    /// Crossfeed blend for headphones (`0.0..0.4`).
    pub crossfeed: f32,
    /// Left/Right trim balance (`-1.0` = left, `0.0` = center, `1.0` = right).
    pub balance: f32,
}

impl Default for StereoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            width: 1.0,
            crossfeed: 0.0,
            balance: 0.0,
        }
    }
}

/// Mid/Side stereo stage controller, headphone crossfeed, and Pearson phase correlation estimator.
pub struct StereoProcessor {
    enabled: bool,
    width: f32,
    crossfeed: f32,
    left_trim: f32,
    right_trim: f32,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_pos: usize,
    lp_l: Biquad,
    lp_r: Biquad,
    corr_ll: f64,
    corr_rr: f64,
    corr_lr: f64,
}

impl StereoProcessor {
    pub fn new(sample_rate_hz: u32) -> Self {
        let mut p = Self {
            enabled: false,
            width: 1.0,
            crossfeed: 0.0,
            left_trim: 1.0,
            right_trim: 1.0,
            delay_l: vec![0.0; 256],
            delay_r: vec![0.0; 256],
            delay_pos: 0,
            lp_l: Biquad::bypass(),
            lp_r: Biquad::bypass(),
            corr_ll: 0.0,
            corr_rr: 0.0,
            corr_lr: 0.0,
        };
        p.configure(sample_rate_hz, &StereoConfig::default());
        p
    }

    pub fn configure(&mut self, sample_rate_hz: u32, cfg: &StereoConfig) {
        let fs = sample_rate_hz.max(8000) as f64;
        // ~0.30 ms crossfeed interaural delay matching Bauck/Cooper speaker angle
        let delay_len = ((fs * 0.0003).round() as usize).clamp(4, 256);
        if self.delay_l.len() != delay_len {
            self.delay_l.resize(delay_len, 0.0);
            self.delay_r.resize(delay_len, 0.0);
            self.delay_pos = 0;
        }
        self.lp_l.set_params(FilterKind::LowPass, fs, 720.0, std::f64::consts::FRAC_1_SQRT_2, 0.0);
        self.lp_r.set_params(FilterKind::LowPass, fs, 720.0, std::f64::consts::FRAC_1_SQRT_2, 0.0);

        self.width = cfg.width.clamp(0.0, 1.6);
        self.crossfeed = cfg.crossfeed.clamp(0.0, 0.45);
        let bal = cfg.balance.clamp(-1.0, 1.0);
        self.left_trim = if bal > 0.0 { 1.0 - bal } else { 1.0 };
        self.right_trim = if bal < 0.0 { 1.0 + bal } else { 1.0 };
        self.enabled = cfg.enabled
            && ((self.width - 1.0).abs() > 0.01
                || self.crossfeed > 0.01
                || bal.abs() > 0.01);
    }

    pub fn is_active(&self) -> bool {
        self.enabled
    }

    #[inline]
    pub fn process_interleaved_stereo(&mut self, samples: &mut [f32]) {
        let decay = 0.9992_f64;
        for frame in samples.chunks_exact_mut(2) {
            let mut l = frame[0];
            let mut r = frame[1];

            if self.enabled {
                if self.crossfeed > 0.01 {
                    let dl = self.delay_l[self.delay_pos];
                    let dr = self.delay_r[self.delay_pos];
                    self.delay_l[self.delay_pos] = l;
                    self.delay_r[self.delay_pos] = r;
                    self.delay_pos = (self.delay_pos + 1) % self.delay_l.len();

                    let xl = self.lp_l.process(dr as f64) as f32;
                    let xr = self.lp_r.process(dl as f64) as f32;
                    let direct = 1.0 - self.crossfeed * 0.35;
                    l = l * direct + xl * self.crossfeed;
                    r = r * direct + xr * self.crossfeed;
                }

                if (self.width - 1.0).abs() > 0.01 {
                    let mid = (l + r) * 0.5;
                    let side = (l - r) * 0.5 * self.width;
                    l = mid + side;
                    r = mid - side;
                }

                l *= self.left_trim;
                r *= self.right_trim;
                frame[0] = l;
                frame[1] = r;
            }

            let lf = l as f64;
            let rf = r as f64;
            self.corr_ll = self.corr_ll * decay + lf * lf;
            self.corr_rr = self.corr_rr * decay + rf * rf;
            self.corr_lr = self.corr_lr * decay + lf * rf;
        }
    }

    pub fn correlation(&self) -> Option<f32> {
        let denom = (self.corr_ll * self.corr_rr).sqrt();
        if denom <= 1e-12 {
            None
        } else {
            Some((self.corr_lr / denom).clamp(-1.0, 1.0) as f32)
        }
    }

    pub fn reset(&mut self) {
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.delay_pos = 0;
        self.lp_l.reset();
        self.lp_r.reset();
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
        self.corr_lr = 0.0;
    }
}
