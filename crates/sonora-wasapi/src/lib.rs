pub mod devices;
pub mod engine;
pub mod format_probe;
pub mod spatial_probe;

pub use devices::{
    enumerate_render_devices, DeviceCapabilities, DeviceEndpointInfo, SpatialEndpointInfo,
    SupportedFormatEntry, WasapiFailure, WasapiShareMode,
};
pub use engine::{
    adapt_channels_explicit, pack_pcm_samples, NativeTransportState, PlaybackEngineConfig,
    PreparedTrack, TrackSource, WasapiEngine,
};
pub use format_probe::{probe_device_capabilities, select_best_format, NegotiatedFormat};
pub use spatial_probe::probe_spatial_endpoint;

#[cfg(test)]
mod tests {
    use super::*;
    use sonora_audio_core::ChannelLayout;

    #[test]
    fn negotiation_prefers_exact_source_rate_and_bit_depth() {
        let supported = vec![
            SupportedFormatEntry {
                sample_rate_hz: 48_000,
                store_bits: 32,
                valid_bits: 24,
                is_float: false,
                channels: 2,
                channel_layout: ChannelLayout::Stereo,
            },
            SupportedFormatEntry {
                sample_rate_hz: 96_000,
                store_bits: 32,
                valid_bits: 24,
                is_float: false,
                channels: 2,
                channel_layout: ChannelLayout::Stereo,
            },
            SupportedFormatEntry {
                sample_rate_hz: 192_000,
                store_bits: 32,
                valid_bits: 32,
                is_float: false,
                channels: 2,
                channel_layout: ChannelLayout::Stereo,
            },
        ];

        let negotiated =
            select_best_format(96_000, Some(24), ChannelLayout::Stereo, &supported).unwrap();
        assert_eq!(negotiated.entry.sample_rate_hz, 96_000);
        assert_eq!(negotiated.entry.valid_bits, 24);
        assert!(!negotiated.resampled);
        assert!(!negotiated.downmixed);
    }

    #[test]
    fn negotiation_reports_single_resampling_and_downmix_on_fallback() {
        let supported = vec![SupportedFormatEntry {
            sample_rate_hz: 48_000,
            store_bits: 16,
            valid_bits: 16,
            is_float: false,
            channels: 2,
            channel_layout: ChannelLayout::Stereo,
        }];

        let negotiated =
            select_best_format(96_000, Some(24), ChannelLayout::Surround51, &supported).unwrap();
        assert_eq!(negotiated.entry.sample_rate_hz, 48_000);
        assert!(negotiated.resampled);
        assert!(negotiated.downmixed);
        assert!(negotiated.notes.is_some());
    }

    #[test]
    fn packs_s24_and_s16_and_float32_without_nan_or_overflow() {
        let src = [0.5f32, -0.5, f32::NAN, 1.5];

        let mut f32_bytes = [0u8; 16];
        pack_pcm_samples(&src, 1.0, &mut f32_bytes, 32, 32, true);
        let out_0 = f32::from_le_bytes(f32_bytes[0..4].try_into().unwrap());
        let out_2 = f32::from_le_bytes(f32_bytes[8..12].try_into().unwrap());
        let out_3 = f32::from_le_bytes(f32_bytes[12..16].try_into().unwrap());
        assert!((out_0 - 0.5).abs() < 1e-6);
        assert_eq!(out_2, 0.0);
        assert_eq!(out_3, 1.0);

        let mut s24_bytes = [0u8; 16];
        pack_pcm_samples(&src, 1.0, &mut s24_bytes, 32, 24, false);
        let q0 = i32::from_le_bytes(s24_bytes[0..4].try_into().unwrap());
        assert_eq!(q0 & 0xFF, 0);
        assert!(q0 > 1_000_000_000);

        let mut s16_bytes = [0u8; 8];
        pack_pcm_samples(&src, 1.0, &mut s16_bytes, 16, 16, false);
        let i0 = i16::from_le_bytes(s16_bytes[0..2].try_into().unwrap());
        let i3 = i16::from_le_bytes(s16_bytes[6..8].try_into().unwrap());
        assert!((i0 - 16383).abs() <= 2);
        assert_eq!(i3, 32767);
    }

    #[test]
    fn multichannel_downmix_preserves_bs775_balance() {
        // 1 frame of 5.1 (FL, FR, FC, LFE, RL, RR) with only FC = 1.0
        let frame = [0.0f32, 0.0, 1.0, 0.0, 0.0, 0.0];
        let mut out = Vec::new();
        let note = adapt_channels_explicit(&frame, ChannelLayout::Surround51, 2, &mut out);
        assert!(note.is_some());
        assert_eq!(out.len(), 2);
        assert!((out[0] - 0.7071).abs() < 0.002);
        assert!((out[1] - 0.7071).abs() < 0.002);
    }

    #[test]
    fn windows_enumeration_handles_environment_gracefully() {
        let res = enumerate_render_devices();
        if let Ok(list) = res {
            for dev in list {
                assert!(!dev.name.is_empty());
                assert!(dev.mix_sample_rate_hz > 0);
            }
        }
    }
}
