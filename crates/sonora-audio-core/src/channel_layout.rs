use serde::{Deserialize, Serialize};

/// Explicit channel speaker masks aligned with `ksmedia.h` / `WAVEFORMATEXTENSIBLE`.
pub const SPEAKER_FRONT_LEFT: u32 = 0x1;
pub const SPEAKER_FRONT_RIGHT: u32 = 0x2;
pub const SPEAKER_FRONT_CENTER: u32 = 0x4;
pub const SPEAKER_LOW_FREQUENCY: u32 = 0x8;
pub const SPEAKER_BACK_LEFT: u32 = 0x10;
pub const SPEAKER_BACK_RIGHT: u32 = 0x20;
pub const SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x40;
pub const SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x80;
pub const SPEAKER_BACK_CENTER: u32 = 0x100;
pub const SPEAKER_SIDE_LEFT: u32 = 0x200;
pub const SPEAKER_SIDE_RIGHT: u32 = 0x400;

/// Documented multi-channel speaker layout carried alongside interleaved `f32` PCM frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Stereo21,
    Quad,
    Surround40,
    Surround51,
    Surround51Side,
    Surround71,
    Custom { channels: u16, mask: u32 },
}

impl Default for ChannelLayout {
    fn default() -> Self {
        Self::Stereo
    }
}

impl ChannelLayout {
    pub fn from_channels_and_mask(channels: u16, mask: u32) -> Self {
        match (channels, mask) {
            (1, _) => Self::Mono,
            (2, _) => Self::Stereo,
            (3, m) if m == (SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_LOW_FREQUENCY) => {
                Self::Stereo21
            }
            (4, m)
                if m == (SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_BACK_LEFT
                    | SPEAKER_BACK_RIGHT) =>
            {
                Self::Quad
            }
            (4, m)
                if m == (SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_BACK_CENTER) =>
            {
                Self::Surround40
            }
            (6, m)
                if m == (SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_LOW_FREQUENCY
                    | SPEAKER_SIDE_LEFT
                    | SPEAKER_SIDE_RIGHT) =>
            {
                Self::Surround51Side
            }
            (6, _) => Self::Surround51,
            (8, _) => Self::Surround71,
            _ if channels == 0 => Self::Stereo,
            _ => Self::Custom { channels, mask },
        }
    }

    pub fn from_channel_count(channels: u16) -> Self {
        match channels {
            1 => Self::Mono,
            2 => Self::Stereo,
            3 => Self::Stereo21,
            4 => Self::Quad,
            6 => Self::Surround51,
            8 => Self::Surround71,
            n => Self::Custom {
                channels: n.max(1),
                mask: 0,
            },
        }
    }

    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Stereo21 => 3,
            Self::Quad | Self::Surround40 => 4,
            Self::Surround51 | Self::Surround51Side => 6,
            Self::Surround71 => 8,
            Self::Custom { channels, .. } => channels.max(1),
        }
    }

    pub fn wasapi_mask(self) -> u32 {
        match self {
            Self::Mono => SPEAKER_FRONT_CENTER,
            Self::Stereo => SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
            Self::Stereo21 => {
                SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_LOW_FREQUENCY
            }
            Self::Quad => {
                SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_BACK_LEFT | SPEAKER_BACK_RIGHT
            }
            Self::Surround40 => {
                SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_FRONT_CENTER | SPEAKER_BACK_CENTER
            }
            Self::Surround51 => {
                SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_LOW_FREQUENCY
                    | SPEAKER_BACK_LEFT
                    | SPEAKER_BACK_RIGHT
            }
            Self::Surround51Side => {
                SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_LOW_FREQUENCY
                    | SPEAKER_SIDE_LEFT
                    | SPEAKER_SIDE_RIGHT
            }
            Self::Surround71 => {
                SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_LOW_FREQUENCY
                    | SPEAKER_BACK_LEFT
                    | SPEAKER_BACK_RIGHT
                    | SPEAKER_SIDE_LEFT
                    | SPEAKER_SIDE_RIGHT
            }
            Self::Custom { mask, channels } => {
                if mask != 0 {
                    mask
                } else {
                    (1u32.checked_shl(channels as u32).unwrap_or(0)).wrapping_sub(1)
                }
            }
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Mono => "Mono".to_string(),
            Self::Stereo => "Stereo".to_string(),
            Self::Stereo21 => "2.1".to_string(),
            Self::Quad => "Quad".to_string(),
            Self::Surround40 => "4.0 Surround".to_string(),
            Self::Surround51 | Self::Surround51Side => "5.1 Surround".to_string(),
            Self::Surround71 => "7.1 Surround".to_string(),
            Self::Custom { channels, .. } => format!("{channels} ch"),
        }
    }

    /// Explicit ITU-R BS.775 stereo downmix; returns `None` when input is already Stereo.
    /// Callers must record this downmix visibly in `SignalPathSnapshot`.
    pub fn downmix_interleaved_to_stereo(self, input: &[f32]) -> Vec<f32> {
        let ch = self.channel_count() as usize;
        if ch == 2 {
            return input.to_vec();
        }
        let frames = input.len() / ch.max(1);
        let mut out = Vec::with_capacity(frames * 2);
        let c_gain = std::f32::consts::FRAC_1_SQRT_2; // -3.01 dB center fold
        let s_gain = std::f32::consts::FRAC_1_SQRT_2; // -3.01 dB surround fold
        for frame in input.chunks_exact(ch) {
            let (l, r) = match self {
                Self::Mono => (frame[0], frame[0]),
                Self::Stereo => (frame[0], frame[1]),
                Self::Stereo21 => {
                    let lfe = frame[2] * 0.5;
                    ((frame[0] + lfe) * 0.85, (frame[1] + lfe) * 0.85)
                }
                Self::Quad => ((frame[0] + frame[2] * s_gain) * 0.72, (frame[1] + frame[3] * s_gain) * 0.72),
                Self::Surround40 => (
                    (frame[0] + frame[2] * c_gain + frame[3] * 0.5) * 0.68,
                    (frame[1] + frame[2] * c_gain + frame[3] * 0.5) * 0.68,
                ),
                Self::Surround51 | Self::Surround51Side => {
                    // FL, FR, FC, LFE, BL/SL, BR/SR
                    let c = frame[2] * c_gain;
                    let norm = 1.0 / (1.0 + c_gain + s_gain);
                    (
                        (frame[0] + c + frame[4] * s_gain) * norm,
                        (frame[1] + c + frame[5] * s_gain) * norm,
                    )
                }
                Self::Surround71 => {
                    // FL, FR, FC, LFE, BL, BR, SL, SR
                    let c = frame[2] * c_gain;
                    let norm = 1.0 / (1.0 + c_gain + s_gain * 1.4);
                    (
                        (frame[0] + c + (frame[4] + frame[6]) * s_gain) * norm,
                        (frame[1] + c + (frame[5] + frame[7]) * s_gain) * norm,
                    )
                }
                Self::Custom { .. } => {
                    if ch >= 2 {
                        (frame[0], frame[1])
                    } else {
                        (frame[0], frame[0])
                    }
                }
            };
            out.push(l);
            out.push(r);
        }
        out
    }
}
