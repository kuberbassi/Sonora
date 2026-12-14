use serde::{Deserialize, Serialize};

use crate::ChannelLayout;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PcmSampleFormat {
    Float32,
}

/// Documented internal PCM stream contract passed between decoder, DSP, spatializer, resampler, and output.
/// Always carries interleaved IEEE Float32 samples alongside explicit rate and layout metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcmFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub channel_layout: ChannelLayout,
    pub sample_format: PcmSampleFormat,
    pub interleaved: bool,
}

impl PcmFormat {
    pub fn float32_interleaved(sample_rate_hz: u32, channel_layout: ChannelLayout) -> Self {
        Self {
            sample_rate_hz,
            channels: channel_layout.channel_count(),
            channel_layout,
            sample_format: PcmSampleFormat::Float32,
            interleaved: true,
        }
    }

    pub fn summary_line(&self) -> String {
        let rate_str = if self.sample_rate_hz % 1000 == 0 {
            format!("{} kHz", self.sample_rate_hz / 1000)
        } else {
            format!("{:.1} kHz", self.sample_rate_hz as f64 / 1000.0)
        };
        format!("Float32 · {rate_str} · {}", self.channel_layout.label())
    }
}

/// Owned block of interleaved Float32 PCM frames with presentation timestamp.
#[derive(Debug, Clone)]
pub struct AudioBlock {
    pub format: PcmFormat,
    pub frames: usize,
    pub pts_ms: u64,
    pub samples: Vec<f32>,
}

impl AudioBlock {
    pub fn new(format: PcmFormat, samples: Vec<f32>, pts_ms: u64) -> Self {
        let ch = format.channels.max(1) as usize;
        let frames = samples.len() / ch;
        Self {
            format,
            frames,
            pts_ms,
            samples,
        }
    }
}
