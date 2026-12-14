use serde::{Deserialize, Serialize};

use crate::ChannelLayout;

/// Identified source stream codec prior to decoding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceCodec {
    Flac,
    Alac,
    AacLc,
    Opus,
    Mp3,
    Vorbis,
    WavPcm,
    AiffPcm,
    Eac3,
    Eac3Joc,
    Ac3,
    Dts,
    TrueHd,
    Iamf,
    Unknown(String),
}

impl SourceCodec {
    pub fn display_name(&self) -> &str {
        match self {
            Self::Flac => "FLAC",
            Self::Alac => "ALAC",
            Self::AacLc => "AAC-LC",
            Self::Opus => "Opus",
            Self::Mp3 => "MP3",
            Self::Vorbis => "Vorbis",
            Self::WavPcm => "PCM (WAV)",
            Self::AiffPcm => "PCM (AIFF)",
            Self::Eac3 => "E-AC-3",
            Self::Eac3Joc => "E-AC-3 JOC",
            Self::Ac3 => "AC-3",
            Self::Dts => "DTS",
            Self::TrueHd => "TrueHD",
            Self::Iamf => "IAMF",
            Self::Unknown(s) => s.as_str(),
        }
    }

    pub fn is_lossless(&self) -> bool {
        matches!(
            self,
            Self::Flac | Self::Alac | Self::WavPcm | Self::AiffPcm | Self::TrueHd
        )
    }

    pub fn is_native_immersive(&self) -> bool {
        matches!(self, Self::Eac3Joc | Self::Iamf)
    }
}

/// Source format metadata preserved separately from internal decoded Float32 PCM representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFormat {
    pub codec: SourceCodec,
    pub profile: Option<String>,
    pub container: String,
    pub sample_rate_hz: u32,
    /// Original bit depth reported by the container/codec (never inferred as 32 from Float32 decoding).
    pub bit_depth: Option<u8>,
    pub channels: u16,
    pub channel_layout: ChannelLayout,
    pub bitrate_kbps: Option<u32>,
    pub duration_ms: Option<u64>,
    pub total_frames: Option<u64>,
    pub lossless: bool,
    pub native_immersive: bool,
}

impl SourceFormat {
    pub fn summary_line(&self) -> String {
        let mut parts = vec![self.codec.display_name().to_string()];
        if let Some(bits) = self.bit_depth {
            parts.push(format!("{bits}-bit"));
        } else if let Some(kbps) = self.bitrate_kbps {
            parts.push(format!("{kbps} kbps"));
        }
        if self.sample_rate_hz % 1000 == 0 {
            parts.push(format!("{} kHz", self.sample_rate_hz / 1000));
        } else {
            parts.push(format!("{:.1} kHz", self.sample_rate_hz as f64 / 1000.0));
        }
        parts.push(self.channel_layout.label());
        parts.join(" · ")
    }
}
