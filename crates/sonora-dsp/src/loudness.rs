use crate::eq::MAX_CHANNELS;
use crate::filters::{Biquad, FilterKind};

/// Simplified ITU-R BS.1770 / EBU R128 K-weighted short-term loudness & true-peak monitor.
pub struct LufsAndPeakMeter {
    channels: usize,
    sample_rate: f64,
    pre_shelf: [Biquad; MAX_CHANNELS],
    pre_hp: [Biquad; MAX_CHANNELS],
    energy_window: Vec<f64>,
    window_pos: usize,
    window_filled: usize,
    accum_energy: f64,
    accum_frames: usize,
    block_frames: usize,
    peak_linear: f32,
}

impl LufsAndPeakMeter {
    pub fn new(sample_rate_hz: u32, channels: u16) -> Self {
        let fs = sample_rate_hz.max(8000) as f64;
        let ch = (channels as usize).clamp(1, MAX_CHANNELS);
        let mut meter = Self {
            channels: ch,
            sample_rate: fs,
            pre_shelf: [Biquad::bypass(); MAX_CHANNELS],
            pre_hp: [Biquad::bypass(); MAX_CHANNELS],
            energy_window: vec![0.0; 30], // 30 x 100ms = 3.0s EBU R128 short-term window
            window_pos: 0,
            window_filled: 0,
            accum_energy: 0.0,
            accum_frames: 0,
            block_frames: (fs * 0.1).round().max(1.0) as usize,
            peak_linear: 0.0,
        };
        meter.configure(sample_rate_hz, channels);
        meter
    }

    pub fn configure(&mut self, sample_rate_hz: u32, channels: u16) {
        self.channels = (channels as usize).clamp(1, MAX_CHANNELS);
        self.sample_rate = sample_rate_hz.max(8000) as f64;
        self.block_frames = (self.sample_rate * 0.1).round().max(1.0) as usize;
        for ch in 0..self.channels {
            // BS.1770 Stage 1 (+4 dB high-shelf ~1.5 kHz) + Stage 2 (38 Hz RLB high-pass)
            self.pre_shelf[ch].set_params(FilterKind::HighShelf, self.sample_rate, 1681.97, std::f64::consts::FRAC_1_SQRT_2, 4.0);
            self.pre_hp[ch].set_params(FilterKind::HighPass, self.sample_rate, 38.13, 0.5003, 0.0);
        }
    }

    #[inline]
    pub fn observe_interleaved(&mut self, samples: &[f32]) {
        let ch_count = self.channels;
        self.peak_linear *= 0.85;
        for frame in samples.chunks_exact(ch_count) {
            let mut frame_energy = 0.0;
            for (ch, &s) in frame.iter().enumerate() {
                let abs = s.abs();
                if abs > self.peak_linear {
                    self.peak_linear = abs;
                }
                let kw = self.pre_hp[ch].process(self.pre_shelf[ch].process(s as f64));
                // Surrounds (ch >= 4) carry 1.41x weighting per BS.1770 when present
                let ch_weight = if ch >= 4 { 1.4125 } else { 1.0 };
                frame_energy += kw * kw * ch_weight;
            }
            self.accum_energy += frame_energy;
            self.accum_frames += 1;
            if self.accum_frames >= self.block_frames {
                let mean = self.accum_energy / self.accum_frames as f64;
                self.energy_window[self.window_pos] = mean;
                self.window_pos = (self.window_pos + 1) % self.energy_window.len();
                if self.window_filled < self.energy_window.len() {
                    self.window_filled += 1;
                }
                self.accum_energy = 0.0;
                self.accum_frames = 0;
            }
        }
    }

    pub fn peak_dbfs(&self) -> f32 {
        if self.peak_linear <= 1e-6 {
            -120.0
        } else {
            20.0 * self.peak_linear.log10()
        }
    }

    pub fn short_term_lufs(&self) -> Option<f32> {
        if self.window_filled == 0 {
            return None;
        }
        let avg: f64 = self.energy_window[..self.window_filled].iter().sum::<f64>()
            / self.window_filled as f64;
        if avg <= 1e-12 {
            None
        } else {
            Some((-0.691 + 10.0 * avg.log10()) as f32)
        }
    }

    pub fn reset(&mut self) {
        self.energy_window.fill(0.0);
        self.window_pos = 0;
        self.window_filled = 0;
        self.accum_energy = 0.0;
        self.accum_frames = 0;
        self.peak_linear = 0.0;
        for ch in 0..MAX_CHANNELS {
            self.pre_shelf[ch].reset();
            self.pre_hp[ch].reset();
        }
    }
}
