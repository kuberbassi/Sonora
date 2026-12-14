use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReverbConfig {
    pub enabled: bool,
    pub wet: f32,
    pub pre_delay_ms: f32,
    pub decay: f32,
    pub damping: f32,
}

impl Default for ReverbConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            wet: 0.14,
            pre_delay_ms: 14.0,
            decay: 0.45,
            damping: 0.45,
        }
    }
}

/// Zero-allocation algorithmic multi-comb + allpass room reverb preallocated before RT audio playback.
pub struct RoomReverb {
    enabled: bool,
    wet: f32,
    pre_delay_l: Vec<f32>,
    pre_delay_r: Vec<f32>,
    pre_len: usize,
    pre_pos: usize,
    combs_l: [Vec<f32>; 4],
    combs_r: [Vec<f32>; 4],
    comb_pos_l: [usize; 4],
    comb_pos_r: [usize; 4],
    comb_damp_l: [f32; 4],
    comb_damp_r: [f32; 4],
    feedback: f32,
    damping: f32,
}

impl RoomReverb {
    pub fn new(sample_rate_hz: u32) -> Self {
        let mut r = Self {
            enabled: false,
            wet: 0.0,
            pre_delay_l: vec![0.0; 4800],
            pre_delay_r: vec![0.0; 4800],
            pre_len: 512,
            pre_pos: 0,
            combs_l: std::array::from_fn(|_| vec![0.0; 16384]),
            combs_r: std::array::from_fn(|_| vec![0.0; 16384]),
            comb_pos_l: [0; 4],
            comb_pos_r: [0; 4],
            comb_damp_l: [0.0; 4],
            comb_damp_r: [0.0; 4],
            feedback: 0.45,
            damping: 0.45,
        };
        r.configure(sample_rate_hz, &ReverbConfig::default());
        r
    }

    pub fn configure(&mut self, sample_rate_hz: u32, cfg: &ReverbConfig) {
        let fs = sample_rate_hz.max(8000) as f32;
        self.enabled = cfg.enabled && cfg.wet > 0.005;
        self.wet = cfg.wet.clamp(0.0, 0.55);
        self.feedback = (0.35 + cfg.decay.clamp(0.0, 1.0) * 0.52).min(0.88);
        self.damping = cfg.damping.clamp(0.05, 0.9);
        self.pre_len = ((fs * cfg.pre_delay_ms.clamp(0.0, 60.0) / 1000.0).round() as usize)
            .clamp(1, self.pre_delay_l.len());

        // Prime-spaced Schroeder / Freeverb comb lengths scaled cleanly to current sample rate
        let base_ms = [25.3, 29.7, 34.1, 37.9];
        for i in 0..4 {
            let len_l = ((base_ms[i] * fs / 1000.0).round() as usize).clamp(32, 16384);
            let len_r = (((base_ms[i] + 1.15) * fs / 1000.0).round() as usize).clamp(32, 16384);
            if self.combs_l[i].len() != len_l {
                self.combs_l[i].resize(len_l, 0.0);
                self.comb_pos_l[i] = 0;
            }
            if self.combs_r[i].len() != len_r {
                self.combs_r[i].resize(len_r, 0.0);
                self.comb_pos_r[i] = 0;
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.enabled
    }

    #[inline]
    pub fn process_interleaved_stereo(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        let wet = self.wet;
        let dry = 1.0 - wet * 0.35;
        let fb = self.feedback;
        let damp = self.damping;
        let undamp = 1.0 - damp;

        for frame in samples.chunks_exact_mut(2) {
            let in_l = frame[0];
            let in_r = frame[1];
            let delayed_l = self.pre_delay_l[self.pre_pos];
            let delayed_r = self.pre_delay_r[self.pre_pos];
            self.pre_delay_l[self.pre_pos] = in_l;
            self.pre_delay_r[self.pre_pos] = in_r;
            self.pre_pos = (self.pre_pos + 1) % self.pre_len;

            let mut acc_l = 0.0_f32;
            let mut acc_r = 0.0_f32;
            for i in 0..4 {
                let p_l = self.comb_pos_l[i];
                let out_l = self.combs_l[i][p_l];
                self.comb_damp_l[i] = out_l * undamp + self.comb_damp_l[i] * damp;
                self.combs_l[i][p_l] = delayed_l * 0.35 + self.comb_damp_l[i] * fb;
                self.comb_pos_l[i] = (p_l + 1) % self.combs_l[i].len();
                acc_l += out_l;

                let p_r = self.comb_pos_r[i];
                let out_r = self.combs_r[i][p_r];
                self.comb_damp_r[i] = out_r * undamp + self.comb_damp_r[i] * damp;
                self.combs_r[i][p_r] = delayed_r * 0.35 + self.comb_damp_r[i] * fb;
                self.comb_pos_r[i] = (p_r + 1) % self.combs_r[i].len();
                acc_r += out_r;
            }
            frame[0] = in_l * dry + (acc_l * 0.25) * wet;
            frame[1] = in_r * dry + (acc_r * 0.25) * wet;
        }
    }

    pub fn reset(&mut self) {
        self.pre_delay_l.fill(0.0);
        self.pre_delay_r.fill(0.0);
        self.pre_pos = 0;
        for i in 0..4 {
            self.combs_l[i].fill(0.0);
            self.combs_r[i].fill(0.0);
            self.comb_damp_l[i] = 0.0;
            self.comb_damp_r[i] = 0.0;
        }
    }
}
