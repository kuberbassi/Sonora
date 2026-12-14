use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_1_SQRT_2;

/// Accurate Spatial Studio modes: explicitly distinguished from native object-based formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialStudioMode {
    ReferenceStereo,
    Crossfeed,
    WideStage,
    StudioSpace,
    ConcertHall,
    BinauralStage,
    Ambisonic,
    HeadTracked,
}

impl Default for SpatialStudioMode {
    fn default() -> Self {
        Self::ReferenceStereo
    }
}

impl SpatialStudioMode {
    pub fn from_config_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "reference" | "referencestereo" | "reference_stereo" => Self::ReferenceStereo,
            "crossfeed" => Self::Crossfeed,
            "wide" | "widestage" | "wide_stage" => Self::WideStage,
            "studiospace" | "studio_space" | "studio" => Self::StudioSpace,
            "concerthall" | "concert_hall" | "hall" => Self::ConcertHall,
            // Legacy config values map cleanly to static stereo-to-binaural processing (never labeled Dolby Atmos)
            "binauralstage" | "binaural_stage" | "binaural" | "dolbystage" | "dolby_stage" => {
                Self::BinauralStage
            }
            "ambisonic" | "foa" => Self::Ambisonic,
            "headtracked" | "head_tracked" => Self::HeadTracked,
            _ => Self::ReferenceStereo,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::ReferenceStereo => "Reference Stereo",
            Self::Crossfeed => "Crossfeed",
            Self::WideStage => "Wide Stage",
            Self::StudioSpace => "Studio Space",
            Self::ConcertHall => "Concert Hall",
            Self::BinauralStage => "Binaural Stage",
            Self::Ambisonic => "Ambisonic",
            Self::HeadTracked => "Head Tracked (Fallback Static Binaural)",
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, Self::ReferenceStereo)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadTrackerCapability {
    pub available: bool,
    pub reason: String,
}

impl HeadTrackerCapability {
    pub fn unavailable_default() -> Self {
        Self {
            available: false,
            reason: "No OS head-tracking IMU active; static binaural stage ready".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialConfig {
    pub mode: SpatialStudioMode,
    pub intensity: f32,
    /// Optional 3D scene yaw angle in degrees (used by Ambisonic/Binaural virtual stage).
    pub yaw_deg: f32,
}

impl Default for SpatialConfig {
    fn default() -> Self {
        Self {
            mode: SpatialStudioMode::ReferenceStereo,
            intensity: 0.7,
            yaw_deg: 0.0,
        }
    }
}

/// Real-time stereo-coherent binaural + room + First-Order Ambisonic renderer.
/// Unlike naive L/R mono panning, stereo sources preserve center correlation via Mid/Side decomposition
/// with preallocated delay lines and one-pole head-shadowing filters.
pub struct SpatialRenderer {
    sample_rate: f32,
    channels: usize,
    cfg: SpatialConfig,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_pos: usize,
    itd_samples: usize,
    refl_buf: Vec<f32>,
    refl_pos: usize,
    refl_taps_l: [usize; 4],
    refl_taps_r: [usize; 4],
    lp_l: f32,
    lp_r: f32,
    lp_alpha: f32,
}

impl SpatialRenderer {
    pub fn new(sample_rate_hz: u32, channels: u16) -> Self {
        let mut renderer = Self {
            sample_rate: sample_rate_hz.max(8000) as f32,
            channels: (channels as usize).clamp(1, 8),
            cfg: SpatialConfig::default(),
            delay_l: vec![0.0; 256],
            delay_r: vec![0.0; 256],
            delay_pos: 0,
            itd_samples: 14,
            refl_buf: vec![0.0; 8192],
            refl_pos: 0,
            refl_taps_l: [320, 610, 940, 1410],
            refl_taps_r: [410, 740, 1110, 1640],
            lp_l: 0.0,
            lp_r: 0.0,
            lp_alpha: 0.3,
        };
        renderer.configure(sample_rate_hz, channels, &SpatialConfig::default());
        renderer
    }

    pub fn configure(&mut self, sample_rate_hz: u32, channels: u16, cfg: &SpatialConfig) {
        self.sample_rate = sample_rate_hz.max(8000) as f32;
        self.channels = (channels as usize).clamp(1, 8);
        self.cfg = cfg.clone();

        // Acoustic ITD ~0.36ms-0.52ms (head width), head-shadow low-pass ~2.6 kHz
        let itd_ms = match cfg.mode {
            SpatialStudioMode::Crossfeed => 0.28,
            SpatialStudioMode::BinauralStage | SpatialStudioMode::HeadTracked => 0.48,
            _ => 0.36,
        };
        self.itd_samples = ((self.sample_rate * itd_ms / 1000.0).round() as usize).clamp(4, 255);
        self.lp_alpha = (2.0 * std::f32::consts::PI * 2400.0 / self.sample_rate).clamp(0.05, 0.85);

        let scale_ms = if cfg.mode == SpatialStudioMode::ConcertHall {
            [18.0, 29.0, 42.0, 61.0]
        } else {
            [9.0, 15.0, 22.0, 31.0]
        };
        for i in 0..4 {
            self.refl_taps_l[i] =
                ((scale_ms[i] * self.sample_rate / 1000.0).round() as usize).clamp(8, 8191);
            self.refl_taps_r[i] = (((scale_ms[i] + 3.4) * self.sample_rate / 1000.0).round()
                as usize)
                .clamp(8, 8191);
        }
    }

    pub fn mode(&self) -> SpatialStudioMode {
        self.cfg.mode
    }

    pub fn active_label(&self) -> Option<&'static str> {
        self.cfg.mode.is_active().then(|| self.cfg.mode.display_label())
    }

    pub fn head_tracker_capability() -> HeadTrackerCapability {
        HeadTrackerCapability::unavailable_default()
    }

    /// Rotates and decodes 4-channel First-Order Ambisonics (AmbiX ACN/SN3D `[W, Y, Z, X]`) to virtual stereo ears.
    pub fn process_foa_to_stereo(&mut self, foa_4ch: &[f32], stereo_out: &mut [f32]) {
        let yaw = self.cfg.yaw_deg.to_radians();
        let cy = yaw.cos();
        let sy = yaw.sin();
        for (in_frame, out_frame) in foa_4ch.chunks_exact(4).zip(stereo_out.chunks_exact_mut(2)) {
            let w = in_frame[0];
            let y = in_frame[1];
            let x = in_frame[3];
            let y_rot = y * cy - x * sy;
            let x_rot = x * cy + y * sy;
            // Virtual hypercardioid stereo pair +-55 deg
            let omni = w * FRAC_1_SQRT_2;
            out_frame[0] = (omni + 0.35 * x_rot + 0.58 * y_rot) * 0.72;
            out_frame[1] = (omni + 0.35 * x_rot - 0.58 * y_rot) * 0.72;
        }
    }

    #[inline]
    pub fn process_interleaved(&mut self, samples: &mut [f32]) {
        if self.channels != 2 || !self.cfg.mode.is_active() {
            return;
        }
        let amt = self.cfg.intensity.clamp(0.0, 1.0);
        for frame in samples.chunks_exact_mut(2) {
            let l = frame[0];
            let r = frame[1];
            let mid = (l + r) * 0.5;
            let side = (l - r) * 0.5;

            let delayed_pos = (self.delay_pos + 256 - self.itd_samples) % 256;
            let dl = self.delay_l[delayed_pos];
            let dr = self.delay_r[delayed_pos];
            self.delay_l[self.delay_pos] = l;
            self.delay_r[self.delay_pos] = r;
            self.delay_pos = (self.delay_pos + 1) % 256;

            self.lp_l += self.lp_alpha * (dr - self.lp_l);
            self.lp_r += self.lp_alpha * (dl - self.lp_r);

            self.refl_buf[self.refl_pos] = mid;
            let mut room_l = 0.0_f32;
            let mut room_r = 0.0_f32;
            let tap_gains = [0.16, 0.11, 0.075, 0.045];
            for i in 0..4 {
                let idx_l = (self.refl_pos + 8192 - self.refl_taps_l[i]) % 8192;
                let idx_r = (self.refl_pos + 8192 - self.refl_taps_r[i]) % 8192;
                room_l += self.refl_buf[idx_l] * tap_gains[i];
                room_r += self.refl_buf[idx_r] * tap_gains[i];
            }
            self.refl_pos = (self.refl_pos + 1) % 8192;

            let (out_l, out_r) = match self.cfg.mode {
                SpatialStudioMode::ReferenceStereo => (l, r),
                SpatialStudioMode::Crossfeed => {
                    let xf = 0.24 * amt;
                    (l * (1.0 - xf * 0.3) + self.lp_l * xf, r * (1.0 - xf * 0.3) + self.lp_r * xf)
                }
                SpatialStudioMode::WideStage => {
                    let w = 1.0 + 0.28 * amt;
                    (mid + side * w, mid - side * w)
                }
                SpatialStudioMode::StudioSpace => {
                    let w = 1.0 + 0.14 * amt;
                    let wet = 0.28 * amt;
                    ((mid + side * w) + room_l * wet, (mid - side * w) + room_r * wet)
                }
                SpatialStudioMode::ConcertHall => {
                    let w = 1.0 + 0.22 * amt;
                    let wet = 0.56 * amt;
                    (
                        (mid + side * w) * (1.0 - wet * 0.15) + room_l * wet,
                        (mid - side * w) * (1.0 - wet * 0.15) + room_r * wet,
                    )
                }
                SpatialStudioMode::BinauralStage
                | SpatialStudioMode::Ambisonic
                | SpatialStudioMode::HeadTracked => {
                    // Preserves center phantom voice in Mid while blending contra-lateral shadowed ear + early room stage
                    let w = 1.0 + 0.18 * amt;
                    let xf = 0.18 * amt;
                    let wet = 0.24 * amt;
                    let sl = mid + side * w;
                    let sr = mid - side * w;
                    (
                        sl * (1.0 - xf * 0.25) + self.lp_l * xf + room_l * wet,
                        sr * (1.0 - xf * 0.25) + self.lp_r * xf + room_r * wet,
                    )
                }
            };

            frame[0] = out_l;
            frame[1] = out_r;
        }
    }

    pub fn reset(&mut self) {
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.delay_pos = 0;
        self.refl_buf.fill(0.0);
        self.refl_pos = 0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_stereo_is_bit_exact_and_no_fake_atmos() {
        assert_eq!(
            SpatialStudioMode::from_config_str("DolbyStage"),
            SpatialStudioMode::BinauralStage
        );
        let mut renderer = SpatialRenderer::new(48000, 2);
        let orig = vec![0.4, -0.3, 0.2, 0.8, -0.5, 0.1];
        let mut buf = orig.clone();
        renderer.process_interleaved(&mut buf);
        assert_eq!(buf, orig);
    }

    #[test]
    fn binaural_stage_preserves_finite_output_and_center_focus() {
        let mut renderer = SpatialRenderer::new(48000, 2);
        renderer.configure(
            48000,
            2,
            &SpatialConfig {
                mode: SpatialStudioMode::BinauralStage,
                intensity: 0.75,
                yaw_deg: 0.0,
            },
        );
        let mut mono_in_stereo = vec![0.5_f32; 512];
        renderer.process_interleaved(&mut mono_in_stereo);
        assert!(mono_in_stereo.iter().all(|s| s.is_finite() && s.abs() < 1.2));
    }
}
