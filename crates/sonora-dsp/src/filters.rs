use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, SQRT_2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterKind {
    Peaking,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
    Notch,
}

/// 64-bit Transposed Direct Form II second-order IIR filter section.
/// Zero heap allocations during processing; designed for multi-channel audio precision.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::bypass()
    }
}

impl Biquad {
    pub const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn design(kind: FilterKind, sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let mut out = Self::bypass();
        out.set_params(kind, sample_rate, freq_hz, q, gain_db);
        out
    }

    pub fn set_params(&mut self, kind: FilterKind, sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) {
        let fs = sample_rate.max(8000.0);
        let f0 = freq_hz.clamp(10.0, fs * 0.48);
        let q = q.clamp(0.1, 24.0);
        let w0 = 2.0 * PI * f0 / fs;
        let cw = w0.cos();
        let sw = w0.sin();

        let (b0, b1, b2, a0, a1, a2) = match kind {
            FilterKind::Peaking => {
                if gain_db.abs() < 1e-4 {
                    (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
                } else {
                    let a = 10.0_f64.powf(gain_db / 40.0);
                    let alpha = sw / (2.0 * q);
                    (
                        1.0 + alpha * a,
                        -2.0 * cw,
                        1.0 - alpha * a,
                        1.0 + alpha / a,
                        -2.0 * cw,
                        1.0 - alpha / a,
                    )
                }
            }
            FilterKind::LowShelf => {
                if gain_db.abs() < 1e-4 {
                    (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
                } else {
                    let a = 10.0_f64.powf(gain_db / 40.0);
                    let alpha = sw / (2.0 * q.max(0.25));
                    let sa = 2.0 * a.sqrt() * alpha;
                    (
                        a * ((a + 1.0) - (a - 1.0) * cw + sa),
                        2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
                        a * ((a + 1.0) - (a - 1.0) * cw - sa),
                        (a + 1.0) + (a - 1.0) * cw + sa,
                        -2.0 * ((a - 1.0) + (a + 1.0) * cw),
                        (a + 1.0) + (a - 1.0) * cw - sa,
                    )
                }
            }
            FilterKind::HighShelf => {
                if gain_db.abs() < 1e-4 {
                    (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
                } else {
                    let a = 10.0_f64.powf(gain_db / 40.0);
                    let alpha = sw / (2.0 * q.max(0.25));
                    let sa = 2.0 * a.sqrt() * alpha;
                    (
                        a * ((a + 1.0) + (a - 1.0) * cw + sa),
                        -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
                        a * ((a + 1.0) + (a - 1.0) * cw - sa),
                        (a + 1.0) - (a - 1.0) * cw + sa,
                        2.0 * ((a - 1.0) - (a + 1.0) * cw),
                        (a + 1.0) - (a - 1.0) * cw - sa,
                    )
                }
            }
            FilterKind::LowPass => {
                let alpha = sw / (2.0 * q);
                ((1.0 - cw) * 0.5, 1.0 - cw, (1.0 - cw) * 0.5, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
            }
            FilterKind::HighPass => {
                let alpha = sw / (2.0 * q);
                ((1.0 + cw) * 0.5, -(1.0 + cw), (1.0 + cw) * 0.5, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
            }
            FilterKind::Notch => {
                let alpha = sw / (2.0 * q);
                (1.0, -2.0 * cw, 1.0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
            }
        };

        let inv_a0 = 1.0 / a0;
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline(always)]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let w = 2.0 * PI * freq_hz / sample_rate;
        let cw = w.cos();
        let sw = w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = (2.0 * w).sin();
        let nr = self.b0 + self.b1 * cw + self.b2 * c2;
        let ni = -(self.b1 * sw + self.b2 * s2);
        let dr = 1.0 + self.a1 * cw + self.a2 * c2;
        let di = -(self.a1 * sw + self.a2 * s2);
        let mag = ((nr * nr + ni * ni) / (dr * dr + di * di).max(1e-24)).sqrt();
        20.0 * mag.max(1e-12).log10()
    }

    pub fn butterworth_q() -> f64 {
        1.0 / SQRT_2
    }
}
