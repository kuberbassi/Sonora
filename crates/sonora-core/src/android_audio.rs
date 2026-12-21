use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AndroidOutputMode {
    AAudioShared,
    AAudioExclusive,
    UsbDirectUac,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidAudioCaps {
    pub shared_sample_rate_hz: u32,
    pub exclusive_supported: bool,
    pub usb_dac_attached: bool,
    pub supported_rates_hz: Vec<u32>,
    pub supported_bit_depths: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidOutputPlan {
    pub mode: AndroidOutputMode,
    pub sample_rate_hz: u32,
    pub bit_depth: u8,
    pub resampling: bool,
}

/// Shared format negotiation contract for the upcoming `sonora-android-audio`
/// NDK backend (AAudio exclusive + USB-Direct UAC), falling back safely to shared AAudio.
pub fn negotiate_android_output(
    source_rate_hz: u32,
    source_bits: u8,
    prefer_exclusive: bool,
    prefer_usb_direct: bool,
    caps: &AndroidAudioCaps,
) -> AndroidOutputPlan {
    let pick_rate = |rates: &[u32], fallback: u32| -> (u32, bool) {
        if rates.contains(&source_rate_hz) {
            (source_rate_hz, false)
        } else if let Some(&best) = rates.iter().max() {
            (best, best != source_rate_hz)
        } else {
            (fallback, fallback != source_rate_hz)
        }
    };
    let pick_bits = |bits: &[u8]| -> u8 {
        if bits.contains(&source_bits) {
            source_bits
        } else {
            bits.iter().copied().max().unwrap_or(16)
        }
    };

    if prefer_usb_direct && caps.usb_dac_attached {
        let (rate, resampled) = pick_rate(&caps.supported_rates_hz, caps.shared_sample_rate_hz);
        return AndroidOutputPlan {
            mode: AndroidOutputMode::UsbDirectUac,
            sample_rate_hz: rate,
            bit_depth: pick_bits(&caps.supported_bit_depths),
            resampling: resampled,
        };
    }

    if prefer_exclusive && caps.exclusive_supported {
        let (rate, resampled) = pick_rate(&caps.supported_rates_hz, caps.shared_sample_rate_hz);
        return AndroidOutputPlan {
            mode: AndroidOutputMode::AAudioExclusive,
            sample_rate_hz: rate,
            bit_depth: pick_bits(&caps.supported_bit_depths),
            resampling: resampled,
        };
    }

    AndroidOutputPlan {
        mode: AndroidOutputMode::AAudioShared,
        sample_rate_hz: caps.shared_sample_rate_hz.max(44_100),
        bit_depth: 32,
        resampling: source_rate_hz != caps.shared_sample_rate_hz.max(44_100),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiates_usb_direct_then_exclusive_then_shared_safely() {
        let caps = AndroidAudioCaps {
            shared_sample_rate_hz: 48_000,
            exclusive_supported: true,
            usb_dac_attached: true,
            supported_rates_hz: vec![44_100, 48_000, 96_000],
            supported_bit_depths: vec![16, 24],
        };
        let usb = negotiate_android_output(96_000, 24, true, true, &caps);
        assert_eq!(usb.mode, AndroidOutputMode::UsbDirectUac);
        assert_eq!(usb.sample_rate_hz, 96_000);
        assert_eq!(usb.bit_depth, 24);
        assert!(!usb.resampling);

        let excl = negotiate_android_output(44_100, 16, true, false, &caps);
        assert_eq!(excl.mode, AndroidOutputMode::AAudioExclusive);
        assert!(!excl.resampling);

        let shared = negotiate_android_output(44_100, 16, false, false, &caps);
        assert_eq!(shared.mode, AndroidOutputMode::AAudioShared);
        assert_eq!(shared.sample_rate_hz, 48_000);
        assert!(shared.resampling);
    }
}
