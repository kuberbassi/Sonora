use super::*;

#[cfg(windows)]
pub(super) fn shared_mix_negotiated(
    endpoint: &crate::devices::DeviceEndpointInfo,
    source_fmt: &SourceFormat,
) -> crate::format_probe::NegotiatedFormat {
    let entry = SupportedFormatEntry {
        sample_rate_hz: endpoint.mix_sample_rate_hz,
        store_bits: endpoint.mix_bits_per_sample,
        valid_bits: endpoint.mix_bits_per_sample,
        is_float: endpoint.mix_is_float,
        channels: endpoint.mix_channels,
        channel_layout: endpoint.mix_channel_layout,
    };
    crate::format_probe::NegotiatedFormat {
        resampled: entry.sample_rate_hz != source_fmt.sample_rate_hz,
        downmixed: entry.channels < source_fmt.channels,
        notes: None,
        entry,
    }
}

#[cfg(windows)]
pub(super) fn run_rt_wasapi_render_loop<C: Consumer<Item = f32> + Observer>(
    device_id: String,
    share_mode: WasapiShareMode,
    entry: SupportedFormatEntry,
    mut cons: C,
    atomics: Arc<SharedAtomics>,
    ready_tx: Sender<Result<(u32, String), WasapiFailure>>,
) {
    let _ = wasapi::initialize_mta();

    let Ok((device, _, _)) = crate::devices::find_render_device(Some(device_id.as_str())) else {
        let _ = ready_tx.send(Err(WasapiFailure::DeviceNotFound(device_id)));
        return;
    };

    let sample_type = if entry.is_float {
        wasapi::SampleType::Float
    } else {
        wasapi::SampleType::Int
    };
    let mask = if entry.channel_layout == ChannelLayout::Stereo {
        None
    } else {
        Some(match entry.channel_layout {
            ChannelLayout::Surround51 => 0x3F,
            ChannelLayout::Surround51Side => 0x60F,
            ChannelLayout::Surround71 => 0x63F,
            _ => 0,
        })
    };

    let mut wave = wasapi::WaveFormat::new(
        usize::from(entry.store_bits),
        usize::from(entry.valid_bits),
        sample_type,
        entry.sample_rate_hz as usize,
        usize::from(entry.channels),
        mask,
    );

    let init_result = initialize_wasapi_client(&device, share_mode, &mut wave);
    let (client, render_client, h_event, buffer_frames, share_label) = match init_result {
        Ok(v) => v,
        Err(e) => {
            let _ = ready_tx.send(Err(e));
            return;
        }
    };

    let ch = usize::from(wave.get_nchannels().max(1));
    let block_align = wave.get_blockalign() as usize;
    let store_bits = wave.get_bitspersample();
    let valid_bits = wave.get_validbitspersample();
    let is_float = matches!(wave.get_subformat(), Ok(wasapi::SampleType::Float));

    // Pre-allocate scratch vectors ONCE before starting real-time playback loop.
    // ZERO allocations happen inside the event loop below.
    let cap_frames = (buffer_frames as usize).max(512);
    let mut float_scratch = vec![0.0f32; cap_frames * ch];
    let mut byte_scratch = vec![0u8; cap_frames * block_align];
    // ~12 ms one-pole gain slew constant across device sample rates so rapid volume drags never click/zipper.
    let slew_coeff = (1.0 - (-1.0 / (entry.sample_rate_hz.max(8000) as f32 * 0.012)).exp()).clamp(0.0005, 0.05);
    let mut current_gain = if atomics.muted.load(Ordering::Relaxed) {
        0.0
    } else {
        perceptual_volume_gain(atomics.volume())
    };

    // Pre-fill initial silent/buffered frames and start stream.
    if let Ok(avail) = client.get_available_space_in_frames() {
        let n = (avail as usize).min(cap_frames);
        let samples = n * ch;
        let bytes = n * block_align;
        let got = cons.pop_slice(&mut float_scratch[..samples]);
        if got < samples {
            float_scratch[got..samples].fill(0.0);
        }
        pack_pcm_samples(
            &float_scratch[..samples],
            current_gain,
            &mut byte_scratch[..bytes],
            store_bits,
            valid_bits,
            is_float,
        );
        let _ = render_client.write_to_device(&byte_scratch[..bytes], None);
    }

    if let Err(e) = client.start_stream() {
        let _ = ready_tx.send(Err(WasapiFailure::Device(e.to_string())));
        return;
    }
    let _ = ready_tx.send(Ok((buffer_frames, share_label)));

    while !atomics.stop_flag.load(Ordering::Relaxed) {
        if h_event.wait_for_event(250).is_err() {
            if atomics.stop_flag.load(Ordering::Relaxed) {
                break;
            }
            continue;
        }
        if atomics.stop_flag.load(Ordering::Relaxed) {
            break;
        }

        let avail = match client.get_available_space_in_frames() {
            Ok(n) => n as usize,
            Err(_) => {
                atomics.device_errors.fetch_add(1, Ordering::Relaxed);
                break;
            }
        };
        if avail == 0 {
            continue;
        }
        let n = avail.min(cap_frames);
        let samples = n * ch;
        let bytes = n * block_align;

        let paused = atomics.paused.load(Ordering::Relaxed);
        let muted = atomics.muted.load(Ordering::Relaxed);
        let target_gain = if paused || muted {
            0.0
        } else {
            perceptual_volume_gain(atomics.volume())
        };

        if atomics.flush_ring.swap(false, Ordering::AcqRel) {
            let _ = cons.clear();
        }

        if paused {
            current_gain = 0.0;
            byte_scratch[..bytes].fill(0);
        } else {
            let got = cons.pop_slice(&mut float_scratch[..samples]);
            let got_frames = got / ch;
            if got_frames > 0 {
                atomics.position_frames.fetch_add(got_frames as u64, Ordering::Relaxed);
            }
            if got < samples {
                float_scratch[got..samples].fill(0.0);
                if !atomics.ended.load(Ordering::Relaxed) && got == 0 {
                    atomics.underruns.fetch_add(1, Ordering::Relaxed);
                }
            }
            if target_gain == 0.0 && current_gain <= 0.000_5 {
                current_gain = 0.0;
                byte_scratch[..bytes].fill(0);
            } else {
                pack_pcm_samples_slewed(
                    &float_scratch[..samples],
                    ch,
                    &mut current_gain,
                    target_gain,
                    slew_coeff,
                    &mut byte_scratch[..bytes],
                    store_bits,
                    valid_bits,
                    is_float,
                );
                if target_gain == 0.0 && current_gain <= 0.000_5 {
                    current_gain = 0.0;
                }
            }
        }

        if let Err(_) = render_client.write_to_device(&byte_scratch[..bytes], None) {
            atomics.device_errors.fetch_add(1, Ordering::Relaxed);
            break;
        }
    }

    let _ = client.stop_stream();
}

#[cfg(windows)]
pub(super) fn initialize_wasapi_client(
    device: &wasapi::Device,
    share_mode: WasapiShareMode,
    wave: &mut wasapi::WaveFormat,
) -> Result<
    (
        wasapi::AudioClient,
        wasapi::AudioRenderClient,
        wasapi::Handle,
        u32,
        String,
    ),
    WasapiFailure,
> {
    let mut client = device
        .get_iaudioclient()
        .map_err(|e| WasapiFailure::Device(e.to_string()))?;

    let (def_period, min_period) = client
        .get_device_period()
        .map_err(|e| WasapiFailure::Device(e.to_string()))?;

    let share_label = match share_mode {
        WasapiShareMode::Shared => {
            client
                .initialize_client(
                    wave,
                    wasapi::Direction::Render,
                    wasapi::StreamMode::EventsShared {
                        autoconvert: false,
                        buffer_duration_hns: def_period,
                    },
                    None,
                )
                .map_err(|e| WasapiFailure::Device(e.to_string()))?;
            "WASAPI Shared".to_string()
        }
        WasapiShareMode::Exclusive => {
            *wave = client
                .is_supported_exclusive_with_quirks(wave)
                .map_err(|e| WasapiFailure::Device(e.to_string()))?;
            let desired = min_period.max(100_000); // >= 10 ms period
            let aligned = client
                .calculate_aligned_period_near(desired, Some(128), wave)
                .unwrap_or(desired);

            let init_attempt = client.initialize_client(
                wave,
                wasapi::Direction::Render,
                wasapi::StreamMode::EventsExclusive {
                    period_hns: aligned,
                },
                None,
            );

            if let Err(err) = init_attempt {
                // Retry once for AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED by reading client buffer size.
                if err.to_string().contains("0x88890019") {
                    if let Ok(buf_frames) = client.get_buffer_size() {
                        let new_period = wasapi::calculate_period_100ns(
                            i64::from(buf_frames),
                            i64::from(wave.get_samplespersec()),
                        );
                        client = device
                            .get_iaudioclient()
                            .map_err(|e| WasapiFailure::Device(e.to_string()))?;
                        client
                            .initialize_client(
                                wave,
                                wasapi::Direction::Render,
                                wasapi::StreamMode::EventsExclusive {
                                    period_hns: new_period,
                                },
                                None,
                            )
                            .map_err(|e| WasapiFailure::Device(e.to_string()))?;
                    } else {
                        return Err(WasapiFailure::Device(err.to_string()));
                    }
                } else {
                    return Err(WasapiFailure::Device(err.to_string()));
                }
            }
            "WASAPI Exclusive".to_string()
        }
    };

    let h_event = client
        .set_get_eventhandle()
        .map_err(|e| WasapiFailure::Device(e.to_string()))?;
    let buffer_frames = client
        .get_buffer_size()
        .map_err(|e| WasapiFailure::Device(e.to_string()))?;
    let render_client = client
        .get_audiorenderclient()
        .map_err(|e| WasapiFailure::Device(e.to_string()))?;

    Ok((client, render_client, h_event, buffer_frames, share_label))
}

#[cfg(test)]
mod mute_policy_tests {
    use super::*;

    #[test]
    fn master_mute_survives_volume_changes_and_outputs_zero_effective_gain() {
        let eng = WasapiEngine::new_with_volume(0.65, false);
        assert!((eng.master_volume() - 0.65).abs() < 1e-6);
        assert!(!eng.is_muted());
        assert!((eng.effective_volume() - 0.65).abs() < 1e-6);

        // Mute forces effective volume and active atomics to literal 0 while preserving 0.65.
        eng.set_muted(true);
        assert!(eng.is_muted());
        assert_eq!(eng.effective_volume(), 0.0);
        assert_eq!(eng.atomics.volume(), 0.0);
        assert!(eng.atomics.muted.load(Ordering::Relaxed));
        assert!((eng.master_volume() - 0.65).abs() < 1e-6);

        // Changing slider volume while muted updates target without unmuting.
        eng.set_volume(0.35);
        assert!(eng.is_muted());
        assert_eq!(eng.effective_volume(), 0.0);
        assert_eq!(eng.atomics.volume(), 0.0);
        assert!((eng.master_volume() - 0.35).abs() < 1e-6);

        // Unmuting restores the newly chosen 0.35 level.
        eng.set_muted(false);
        assert!(!eng.is_muted());
        assert!((eng.effective_volume() - 0.35).abs() < 1e-6);
        assert!((eng.atomics.volume() - 0.35).abs() < 1e-6);

        // Zero volume stays zero when initialized from persisted config.
        let zero_eng = WasapiEngine::new_with_volume(0.0, false);
        assert_eq!(zero_eng.master_volume(), 0.0);
        assert_eq!(zero_eng.effective_volume(), 0.0);
        assert_eq!(perceptual_volume_gain(0.0), 0.0);
    }

    #[test]
    fn slewed_packing_zeros_samples_when_muted() {
        let input = [0.8_f32, -0.8, 0.5, -0.5];
        let mut out = vec![0u8; input.len() * 4];
        let mut cur = 0.0_f32;
        pack_pcm_samples_slewed(&input, 2, &mut cur, 0.0, 0.05, &mut out, 32, 32, true);
        assert_eq!(cur, 0.0);
        assert!(out.iter().all(|&b| b == 0));
    }
}
