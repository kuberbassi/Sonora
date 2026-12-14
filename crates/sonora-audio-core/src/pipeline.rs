use serde::{Deserialize, Serialize};

use crate::{PcmFormat, SourceFormat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioPolicyMode {
    Reference,
    SonoraStudio,
    PlatformSpatialized,
    NativeImmersive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImmersionKind {
    OrdinaryStereo,
    MultichannelPcm,
    SonoraProcessed,
    PlatformSpatialized,
    NativeImmersive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResampleStatus {
    None,
    Active {
        from_hz: u32,
        to_hz: u32,
        resampler: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BitPerfectVerdict {
    VerifiedBitExact,
    NotBitPerfect { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DspStageSummary {
    pub policy: AudioPolicyMode,
    pub reference_bypass: bool,
    pub active_effects: Vec<String>,
    pub gain_db: f32,
    pub software_volume_db: f32,
    pub resampling: ResampleStatus,
    pub downmix: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceOutputSummary {
    pub device_name: String,
    pub backend: String,
    pub share_mode: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u8,
    pub is_float: bool,
    pub channel_layout: String,
    pub buffer_frames: u32,
    pub buffer_ms: u32,
    pub platform_spatial_active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackHealthMetrics {
    pub underruns: u64,
    pub device_errors: u64,
    pub peak_dbfs: f32,
    pub short_term_lufs: Option<f32>,
    pub stereo_correlation: Option<f32>,
}

/// First-class 4-stage runtime Signal Path report matching Section 5 of the Sonora Audio Evolution Plan.
/// Never infers bit depth from Float32 internal PCM and never claims bit-perfect status unless
/// reference bypass, 0 dB gain, zero resampling, zero downmix, and exclusive hardware output all hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalPathSnapshot {
    pub source_provider: String,
    pub source: Option<SourceFormat>,
    pub decoder_name: String,
    pub decoded_pcm: Option<PcmFormat>,
    pub dsp: DspStageSummary,
    pub output: Option<DeviceOutputSummary>,
    pub health: PlaybackHealthMetrics,
    pub immersion: ImmersionKind,
    pub bit_perfect: BitPerfectVerdict,
}

impl SignalPathSnapshot {
    pub fn evaluate_bit_perfect(
        source: Option<&SourceFormat>,
        dsp: &DspStageSummary,
        output: Option<&DeviceOutputSummary>,
        exclusive: bool,
    ) -> BitPerfectVerdict {
        let Some(src) = source else {
            return BitPerfectVerdict::NotBitPerfect {
                reason: "Awaiting decoded source stream".into(),
            };
        };
        let Some(out) = output else {
            return BitPerfectVerdict::NotBitPerfect {
                reason: "No native hardware output open".into(),
            };
        };
        if !exclusive {
            return BitPerfectVerdict::NotBitPerfect {
                reason: format!("Shared OS mixer active ({})", out.backend),
            };
        }
        if !dsp.reference_bypass || !dsp.active_effects.is_empty() {
            return BitPerfectVerdict::NotBitPerfect {
                reason: "DSP effects active".into(),
            };
        }
        if dsp.gain_db.abs() > 0.05 {
            return BitPerfectVerdict::NotBitPerfect {
                reason: format!("Loudness normalization ({:+.1} dB)", dsp.gain_db),
            };
        }
        if dsp.software_volume_db.abs() > 0.05 {
            return BitPerfectVerdict::NotBitPerfect {
                reason: format!("Software volume scaling ({:+.1} dB)", dsp.software_volume_db),
            };
        }
        if !matches!(dsp.resampling, ResampleStatus::None) {
            return BitPerfectVerdict::NotBitPerfect {
                reason: "Sample rate converted to match device".into(),
            };
        }
        if dsp.downmix.is_some() {
            return BitPerfectVerdict::NotBitPerfect {
                reason: "Channel layout converted".into(),
            };
        }
        if src.sample_rate_hz != out.sample_rate_hz {
            return BitPerfectVerdict::NotBitPerfect {
                reason: format!(
                    "Rate mismatch ({} Hz vs {} Hz)",
                    src.sample_rate_hz, out.sample_rate_hz
                ),
            };
        }
        if let Some(src_bits) = src.bit_depth {
            if out.bit_depth < src_bits {
                return BitPerfectVerdict::NotBitPerfect {
                    reason: format!("Output truncated from {src_bits}-bit to {}-bit", out.bit_depth),
                };
            }
        }
        BitPerfectVerdict::VerifiedBitExact
    }
}
