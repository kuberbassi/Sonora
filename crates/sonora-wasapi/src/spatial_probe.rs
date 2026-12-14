use crate::devices::SpatialEndpointInfo;

#[cfg(windows)]
pub fn probe_spatial_endpoint(device_id: &str) -> SpatialEndpointInfo {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IMMDeviceEnumerator, ISpatialAudioClient,
        ISpatialAudioObjectRenderStream, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    let res: windows::core::Result<SpatialEndpointInfo> = (|| unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = if device_id.trim().is_empty() {
            enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?
        } else {
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            enumerator.GetDevice(PCWSTR::from_raw(wide.as_ptr()))?
        };
        let spatial_client: ISpatialAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let max_objects = spatial_client.GetMaxDynamicObjectCount().unwrap_or(0);
        let stream_iid = ISpatialAudioObjectRenderStream::IID;
        let stream_ok = spatial_client
            .IsSpatialAudioStreamAvailable(&stream_iid, None)
            .is_ok();
        let enabled = max_objects > 0 && stream_ok;
        Ok(SpatialEndpointInfo {
            spatial_client_available: true,
            spatial_sound_enabled: enabled,
            max_dynamic_objects: max_objects,
            detail: if enabled {
                format!("Windows Spatial Audio active (max {max_objects} dynamic objects)")
            } else {
                "ISpatialAudioClient ready (enable Windows Sonic / Atmos in Sound settings)".into()
            },
        })
    })();

    match res {
        Ok(info) => info,
        Err(_) => SpatialEndpointInfo {
            spatial_client_available: false,
            spatial_sound_enabled: false,
            max_dynamic_objects: 0,
            detail: "Endpoint does not expose Windows Spatial Audio".into(),
        },
    }
}

#[cfg(not(windows))]
pub fn probe_spatial_endpoint(_device_id: &str) -> SpatialEndpointInfo {
    SpatialEndpointInfo::default()
}
