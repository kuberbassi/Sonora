use sonora_audio_core::ChannelLayout;

use crate::devices::{DeviceCapabilities, SupportedFormatEntry, WasapiFailure};

/// Standard PCM format probe table used both for runtime capability queries and unit-tested
/// format negotiation logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatedFormat {
    pub entry: SupportedFormatEntry,
    pub resampled: bool,
    pub downmixed: bool,
    pub notes: Option<String>,
}

/// Pure format selection routine:
/// - In Reference mode (or when matched directly), requests exact source rate, >= source depth,
///   and matching speaker layout first with zero hidden resampling or downmixing.
/// - If rejected by hardware, selects one optimal supported output format (preferring integer-multiple
///   rates, highest dynamic range, and preserving channels before stereo downmix).
pub fn select_best_format(
    source_rate_hz: u32,
    source_bits: Option<u8>,
    source_layout: ChannelLayout,
    supported: &[SupportedFormatEntry],
) -> Option<NegotiatedFormat> {
    if supported.is_empty() {
        return None;
    }

    let req_channels = source_layout.channel_count();
    let req_bits = u16::from(source_bits.unwrap_or(24));

    let score = |f: &SupportedFormatEntry| -> (u8, u8, u8, u8, i32) {
        let channel_penalty = if f.channels == req_channels {
            0
        } else if f.channels >= req_channels {
            1
        } else {
            2
        };
        let rate_penalty = if f.sample_rate_hz == source_rate_hz {
            0
        } else if f.sample_rate_hz > source_rate_hz && f.sample_rate_hz % source_rate_hz == 0 {
            1
        } else if source_rate_hz > 0 && (f.sample_rate_hz % 48_000 == 0) == (source_rate_hz % 48_000 == 0) {
            2
        } else {
            3
        };
        let depth_penalty = if f.valid_bits >= req_bits || (f.is_float && req_bits <= 24) {
            0
        } else {
            1
        };
        let float_rank = if f.is_float { 1 } else { 0 };
        let rate_diff = (f.sample_rate_hz as i32 - source_rate_hz as i32).abs();
        (channel_penalty, rate_penalty, depth_penalty, float_rank, rate_diff)
    };

    let best = supported.iter().min_by_key(|f| score(f))?.clone();
    let resampled = best.sample_rate_hz != source_rate_hz;
    let downmixed = best.channels < req_channels;
    let mut notes = Vec::new();
    if resampled {
        notes.push(format!(
            "Hardware rate {0} Hz substituted for {source_rate_hz} Hz",
            best.sample_rate_hz
        ));
    }
    if downmixed {
        notes.push(format!(
            "Downmixed {}ch -> {}ch to match device",
            req_channels, best.channels
        ));
    }

    Some(NegotiatedFormat {
        entry: best,
        resampled,
        downmixed,
        notes: (!notes.is_empty()).then(|| notes.join("; ")),
    })
}

#[cfg(windows)]
pub fn probe_device_capabilities(
    device_id: Option<&str>,
) -> Result<DeviceCapabilities, WasapiFailure> {
    let target = device_id.map(str::to_string);
    crate::devices::run_in_mta(move || {
        let (device, id, is_default) = crate::devices::find_render_device(target.as_deref())?;
        let name = device
            .get_friendlyname()
            .unwrap_or_else(|_| "Unknown Audio Output".into());
        let client = device
            .get_iaudioclient()
            .map_err(|e| WasapiFailure::Device(e.to_string()))?;
        let mix = client
            .get_mixformat()
            .map_err(|e| WasapiFailure::Device(e.to_string()))?;

        let mix_layout = crate::devices::wave_to_channel_layout(&mix);
        let spatial = crate::spatial_probe::probe_spatial_endpoint(&id);
        let endpoint = crate::devices::DeviceEndpointInfo {
            id,
            name,
            is_default,
            mix_sample_rate_hz: mix.get_samplespersec(),
            mix_channels: mix.get_nchannels(),
            mix_channel_layout: mix_layout,
            mix_bits_per_sample: mix.get_bitspersample(),
            mix_is_float: matches!(mix.get_subformat(), Ok(wasapi::SampleType::Float)),
            spatial,
        };

        let mut supported_exclusive_formats = Vec::new();
        let probe_rates = [44_100usize, 48_000, 88_200, 96_000, 176_400, 192_000];
        let mut channel_candidates = vec![2usize, usize::from(endpoint.mix_channels)];
        if endpoint.mix_channels >= 6 {
            channel_candidates.push(6);
        }
        if endpoint.mix_channels >= 8 {
            channel_candidates.push(8);
        }
        channel_candidates.sort_unstable();
        channel_candidates.dedup();

        let format_specs = [
            (32usize, 24usize, wasapi::SampleType::Int),
            (32, 32, wasapi::SampleType::Int),
            (24, 24, wasapi::SampleType::Int),
            (16, 16, wasapi::SampleType::Int),
            (32, 32, wasapi::SampleType::Float),
        ];

        for &ch in &channel_candidates {
            for &rate in &probe_rates {
                for &(store, valid, stype) in &format_specs {
                    let candidate = wasapi::WaveFormat::new(store, valid, stype, rate, ch, None);
                    if let Ok(accepted) = client.is_supported_exclusive_with_quirks(&candidate) {
                        supported_exclusive_formats.push(SupportedFormatEntry {
                            sample_rate_hz: accepted.get_samplespersec(),
                            store_bits: accepted.get_bitspersample(),
                            valid_bits: accepted.get_validbitspersample(),
                            is_float: matches!(
                                accepted.get_subformat(),
                                Ok(wasapi::SampleType::Float)
                            ),
                            channels: accepted.get_nchannels(),
                            channel_layout: crate::devices::wave_to_channel_layout(&accepted),
                        });
                    }
                }
            }
        }

        let exclusive_supported = !supported_exclusive_formats.is_empty();
        Ok(DeviceCapabilities {
            endpoint,
            exclusive_supported,
            supported_exclusive_formats,
        })
    })
}

#[cfg(not(windows))]
pub fn probe_device_capabilities(
    _device_id: Option<&str>,
) -> Result<DeviceCapabilities, WasapiFailure> {
    Err(WasapiFailure::UnsupportedPlatform)
}
