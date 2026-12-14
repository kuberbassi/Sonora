use serde::{Deserialize, Serialize};
use thiserror::Error;

use sonora_audio_core::ChannelLayout;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WasapiShareMode {
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportedFormatEntry {
    pub sample_rate_hz: u32,
    pub store_bits: u16,
    pub valid_bits: u16,
    pub is_float: bool,
    pub channels: u16,
    pub channel_layout: ChannelLayout,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialEndpointInfo {
    pub spatial_client_available: bool,
    pub spatial_sound_enabled: bool,
    pub max_dynamic_objects: u32,
    pub detail: String,
}

impl Default for SpatialEndpointInfo {
    fn default() -> Self {
        Self {
            spatial_client_available: false,
            spatial_sound_enabled: false,
            max_dynamic_objects: 0,
            detail: "Unavailable".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceEndpointInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub mix_sample_rate_hz: u32,
    pub mix_channels: u16,
    pub mix_channel_layout: ChannelLayout,
    pub mix_bits_per_sample: u16,
    pub mix_is_float: bool,
    pub spatial: SpatialEndpointInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub endpoint: DeviceEndpointInfo,
    pub exclusive_supported: bool,
    pub supported_exclusive_formats: Vec<SupportedFormatEntry>,
}

#[derive(Debug, Error)]
pub enum WasapiFailure {
    #[error("WASAPI is only available on Windows")]
    UnsupportedPlatform,
    #[error("COM initialization failed: {0}")]
    ComInit(String),
    #[error("requested output device not found: {0}")]
    DeviceNotFound(String),
    #[error("WASAPI device error: {0}")]
    Device(String),
    #[error("decoder error: {0}")]
    Decode(#[from] sonora_audio_core::DecodeFailure),
    #[error("resampler error: {0}")]
    Resample(#[from] sonora_audio_core::ResampleFailure),
}

#[cfg(windows)]
pub(crate) fn run_in_mta<F, T>(f: F) -> Result<T, WasapiFailure>
where
    F: FnOnce() -> Result<T, WasapiFailure> + Send + 'static,
    T: Send + 'static,
{
    const RPC_E_CHANGED_MODE_I32: i32 = -2147417850; // 0x80010106
    let hr = wasapi::initialize_mta();
    if hr.is_ok() {
        return f();
    }
    if hr.0 == RPC_E_CHANGED_MODE_I32 {
        return std::thread::Builder::new()
            .name("sonora-wasapi-mta".into())
            .spawn(move || {
                let _ = wasapi::initialize_mta();
                f()
            })
            .map_err(|e| WasapiFailure::ComInit(e.to_string()))?
            .join()
            .map_err(|_| WasapiFailure::ComInit("MTA worker thread panicked".into()))?;
    }
    Err(WasapiFailure::ComInit(format!("HRESULT {:#010x}", hr.0)))
}

#[cfg(windows)]
pub(crate) fn wave_to_channel_layout(wave: &wasapi::WaveFormat) -> ChannelLayout {
    ChannelLayout::from_channels_and_mask(wave.get_nchannels(), wave.get_dwchannelmask())
}

#[cfg(windows)]
pub(crate) fn find_render_device(
    device_id: Option<&str>,
) -> Result<(wasapi::Device, String, bool), WasapiFailure> {
    let enumerator =
        wasapi::DeviceEnumerator::new().map_err(|e| WasapiFailure::Device(e.to_string()))?;
    let default_dev = enumerator.get_default_device(wasapi::Direction::Render).ok();
    let default_id = default_dev
        .as_ref()
        .and_then(|d| d.get_id().ok())
        .unwrap_or_default();

    let requested = device_id.map(str::trim).filter(|s| !s.is_empty());
    if let Some(target_id) = requested {
        let collection = enumerator
            .get_device_collection(wasapi::Direction::Render)
            .map_err(|e| WasapiFailure::Device(e.to_string()))?;
        let count = collection
            .get_nbr_devices()
            .map_err(|e| WasapiFailure::Device(e.to_string()))?;
        for idx in 0..count {
            if let Ok(dev) = collection.get_device_at_index(idx) {
                let id = dev.get_id().unwrap_or_default();
                if id == target_id {
                    return Ok((dev, id.clone(), id == default_id));
                }
            }
        }
    }

    let dev = default_dev.ok_or_else(|| {
        WasapiFailure::DeviceNotFound(
            requested.unwrap_or("default render endpoint").to_string(),
        )
    })?;
    let id = dev.get_id().unwrap_or_default();
    Ok((dev, id, true))
}

#[cfg(windows)]
pub fn enumerate_render_devices() -> Result<Vec<DeviceEndpointInfo>, WasapiFailure> {
    run_in_mta(|| {
        let enumerator =
            wasapi::DeviceEnumerator::new().map_err(|e| WasapiFailure::Device(e.to_string()))?;
        let default_id = enumerator
            .get_default_device(wasapi::Direction::Render)
            .ok()
            .and_then(|d| d.get_id().ok())
            .unwrap_or_default();

        let collection = enumerator
            .get_device_collection(wasapi::Direction::Render)
            .map_err(|e| WasapiFailure::Device(e.to_string()))?;
        let count = collection
            .get_nbr_devices()
            .map_err(|e| WasapiFailure::Device(e.to_string()))?;

        let mut list = Vec::new();
        for idx in 0..count {
            let Ok(dev) = collection.get_device_at_index(idx) else {
                continue;
            };
            if dev.get_state().ok() != Some(wasapi::DeviceState::Active) {
                continue;
            }
            let id = dev.get_id().unwrap_or_default();
            let name = dev
                .get_friendlyname()
                .unwrap_or_else(|_| "Unknown Audio Output".into());
            let mut rate = 48_000u32;
            let mut channels = 2u16;
            let mut layout = ChannelLayout::Stereo;
            let mut bits = 32u16;
            let mut is_float = true;

            if let Ok(client) = dev.get_iaudioclient() {
                if let Ok(mix) = client.get_mixformat() {
                    rate = mix.get_samplespersec();
                    channels = mix.get_nchannels();
                    layout = wave_to_channel_layout(&mix);
                    bits = mix.get_bitspersample();
                    is_float = matches!(mix.get_subformat(), Ok(wasapi::SampleType::Float));
                }
            }

            let spatial = crate::spatial_probe::probe_spatial_endpoint(&id);
            list.push(DeviceEndpointInfo {
                is_default: !default_id.is_empty() && id == default_id,
                id,
                name,
                mix_sample_rate_hz: rate,
                mix_channels: channels,
                mix_channel_layout: layout,
                mix_bits_per_sample: bits,
                mix_is_float: is_float,
                spatial,
            });
        }
        list.sort_by_key(|d| (!d.is_default, d.name.clone()));
        Ok(list)
    })
}

#[cfg(not(windows))]
pub fn enumerate_render_devices() -> Result<Vec<DeviceEndpointInfo>, WasapiFailure> {
    Err(WasapiFailure::UnsupportedPlatform)
}
