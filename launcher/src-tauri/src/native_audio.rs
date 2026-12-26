use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use serde::Deserialize;
use sonora_audio_core::{
    AudioPolicyMode, ChannelLayout, DeviceOutputSummary, DspStageSummary, ImmersionKind,
    MediaSource, PcmFormat, PlaybackHealthMetrics, ResampleStatus, SignalPathSnapshot, SourceCodec,
    SourceFormat,
};
use sonora_dsp::{BassConfig, DspConfig, DynamicsConfig, ParametricBand, ReverbConfig, StereoConfig};
use sonora_spatial::{SpatialConfig, SpatialStudioMode};
use sonora_wasapi::{
    enumerate_render_devices, probe_device_capabilities, DeviceCapabilities, DeviceEndpointInfo,
    NativeTransportState, PlaybackEngineConfig, PreparedTrack, TrackSource, WasapiShareMode,
};
use tauri::State;

use crate::state::{err_str, AppState};

const CHUNK_PAGE_BYTES: u64 = 256 * 1024;
const MAX_CACHED_PAGES: usize = 48; // ~12 MiB fast loopback page cache for instant seek

/// Chunk-cached HTTP byte-range `MediaSource` backed by the local loopback stream proxy.
/// Only fetches 256 KiB pages on demand and supports instant backward seeking inside Symphonia.
pub struct LoopbackRangeSource {
    http: reqwest::Client,
    runtime: tokio::runtime::Handle,
    url: String,
    pos: u64,
    total_len: Option<u64>,
    pages: HashMap<u64, Vec<u8>>,
    page_order: Vec<u64>,
}

impl LoopbackRangeSource {
    pub fn open(
        http: reqwest::Client,
        runtime: tokio::runtime::Handle,
        url: String,
    ) -> Result<Self, String> {
        let mut src = Self {
            http,
            runtime,
            url,
            pos: 0,
            total_len: None,
            pages: HashMap::new(),
            page_order: Vec::new(),
        };
        // Fetch page 0 synchronously via runtime handle so container magic & Content-Range total size are immediately known.
        src.fetch_page(0).map_err(err_str)?;
        Ok(src)
    }

    fn fetch_page(&mut self, page_idx: u64) -> std::io::Result<()> {
        if self.pages.contains_key(&page_idx) {
            return Ok(());
        }
        let start = page_idx * CHUNK_PAGE_BYTES;
        if let Some(tot) = self.total_len {
            if start >= tot {
                return Ok(());
            }
        }
        let end = start + CHUNK_PAGE_BYTES - 1;
        let url = self.url.clone();
        let http = self.http.clone();

        let (bytes, discovered_total) = tokio::task::block_in_place(|| {
            self.runtime.block_on(async move {
                let mut last_err: Option<std::io::Error> = None;
                for attempt in 0..3u32 {
                    if attempt > 0 {
                        tokio::time::sleep(std::time::Duration::from_millis(120 * u64::from(attempt))).await;
                    }
                    let resp = match http
                        .get(&url)
                        .header("Range", format!("bytes={start}-{end}"))
                        .send()
                        .await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            last_err = Some(std::io::Error::new(std::io::ErrorKind::Other, e.to_string()));
                            continue;
                        }
                    };

                    let status = resp.status();
                    if !status.is_success() {
                        last_err = Some(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            format!("loopback HTTP {status}"),
                        ));
                        continue;
                    }

                    let total_from_cr = resp
                        .headers()
                        .get("content-range")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.rsplit('/').next())
                        .and_then(|n| n.trim().parse::<u64>().ok());

                    let clen = resp
                        .headers()
                        .get("content-length")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|n| n.trim().parse::<u64>().ok());

                    let data = match resp.bytes().await {
                        Ok(d) => d,
                        Err(e) => {
                            last_err = Some(std::io::Error::new(std::io::ErrorKind::Other, e.to_string()));
                            continue;
                        }
                    };
                    let total = total_from_cr.or_else(|| {
                        if status.as_u16() == 200 && start == 0 {
                            clen.or(Some(data.len() as u64))
                        } else {
                            None
                        }
                    });
                    return Ok((data.to_vec(), total));
                }
                Err(last_err.unwrap_or_else(|| std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "loopback chunk failed")))
            })
        })?;

        if let Some(tot) = discovered_total {
            self.total_len = Some(tot);
        }

        if !bytes.is_empty() {
            if self.page_order.len() >= MAX_CACHED_PAGES {
                if let Some(evict) = self.page_order.first().copied() {
                    if evict != 0 {
                        self.page_order.remove(0);
                        self.pages.remove(&evict);
                    } else if self.page_order.len() > 1 {
                        let ev = self.page_order.remove(1);
                        self.pages.remove(&ev);
                    }
                }
            }
            self.pages.insert(page_idx, bytes);
            self.page_order.push(page_idx);
        }
        Ok(())
    }
}

impl Read for LoopbackRangeSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if let Some(tot) = self.total_len {
            if self.pos >= tot {
                return Ok(0);
            }
        }
        let page_idx = self.pos / CHUNK_PAGE_BYTES;
        let offset_in_page = (self.pos % CHUNK_PAGE_BYTES) as usize;
        self.fetch_page(page_idx)?;

        let Some(page) = self.pages.get(&page_idx) else {
            return Ok(0);
        };
        if offset_in_page >= page.len() {
            return Ok(0);
        }
        let avail = page.len() - offset_in_page;
        let copy_len = avail.min(buf.len());
        buf[..copy_len].copy_from_slice(&page[offset_in_page..offset_in_page + copy_len]);
        self.pos += copy_len as u64;
        Ok(copy_len)
    }
}

impl Seek for LoopbackRangeSource {
    fn seek(&mut self, style: SeekFrom) -> std::io::Result<u64> {
        let next: i128 = match style {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::Current(d) => i128::from(self.pos) + i128::from(d),
            SeekFrom::End(d) => {
                let len = self.total_len.ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::Unsupported,
                        "stream total byte length unavailable",
                    )
                })?;
                i128::from(len) + i128::from(d)
            }
        };
        if next < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "negative seek position",
            ));
        }
        self.pos = next as u64;
        Ok(self.pos)
    }
}

impl MediaSource for LoopbackRangeSource {
    fn is_seekable(&self) -> bool {
        self.total_len.is_some()
    }

    fn byte_len(&self) -> Option<u64> {
        self.total_len
    }
}

pub fn build_engine_configs(
    cfg: &sonora_config::AppConfig,
    track_id: String,
    loudness_db: Option<f32>,
    software_volume: f32,
    source_provider: String,
) -> PlaybackEngineConfig {
    let reference = cfg.dac_passthrough;
    let ab_matched = !reference && cfg.ab_bypass_matched;
    let bypass_any = reference || ab_matched;
    let spatial_mode = if bypass_any {
        SpatialStudioMode::ReferenceStereo
    } else {
        SpatialStudioMode::from_config_str(&cfg.spatial_mode)
    };

    let mut eq_bands = if cfg.eq_enabled && !reference && cfg.eq_bands.len() == 10 {
        ParametricBand::graphic_preset_bands(&cfg.eq_bands)
    } else {
        Vec::new()
    };

    // Match the tuned Sonora speaker DSP curve from AudioDsp.kt (commit 495f6391):
    // 150 Hz +1.8 dB (Q 1.0), 3.2 kHz -1.2 dB (Q 0.9), 5 kHz -1.2 dB high shelf, -2 dB headroom.
    // Bypassed automatically when DAC passthrough / reference bypass is enabled.
    let tuned_preamp_db = if !reference && !cfg.dac_passthrough {
        eq_bands.push(ParametricBand {
            freq_hz: 150.0,
            gain_db: 1.8,
            q: 1.0,
            kind: sonora_dsp::FilterKind::Peaking,
            enabled: true,
        });
        eq_bands.push(ParametricBand {
            freq_hz: 3200.0,
            gain_db: -1.2,
            q: 0.9,
            kind: sonora_dsp::FilterKind::Peaking,
            enabled: true,
        });
        eq_bands.push(ParametricBand {
            freq_hz: 5000.0,
            gain_db: -1.2,
            q: std::f64::consts::FRAC_1_SQRT_2,
            kind: sonora_dsp::FilterKind::HighShelf,
            enabled: true,
        });
        -2.0
    } else {
        0.0
    };

    let target_lufs = match cfg.normalization_level.as_str() {
        "Quiet" => -18.0,
        "Loud" => -11.0,
        _ => -14.0,
    };
    let track_gain_db = if !reference && cfg.normalize_volume {
        if let Some(src_db) = loudness_db {
            (target_lufs - src_db).clamp(-12.0, 9.0)
        } else {
            0.0
        }
    } else {
        0.0
    };

    let bass_db = if reference {
        0.0
    } else {
        cfg.bass_boost_db.clamp(0.0, 9.0)
    };
    let width = if reference {
        1.0
    } else if spatial_mode == SpatialStudioMode::WideStage {
        cfg.stereo_width.max(1.18).clamp(0.5, 1.5)
    } else {
        cfg.stereo_width.clamp(0.5, 1.5)
    };
    let reverb = if reference {
        0.0
    } else {
        cfg.reverb_level.clamp(0.0, 1.0)
    };

    let share_mode = if cfg.audio_backend.eq_ignore_ascii_case("WasapiExclusive") {
        WasapiShareMode::Exclusive
    } else {
        WasapiShareMode::Shared
    };

    let crossfeed_amt = match spatial_mode {
        SpatialStudioMode::Crossfeed => 0.35,
        SpatialStudioMode::BinauralStage | SpatialStudioMode::HeadTracked => 0.22,
        _ => 0.0,
    };

    let dsp = DspConfig {
        reference_bypass: reference,
        ab_bypass_matched: ab_matched,
        eq_enabled: (cfg.eq_enabled || !cfg.dac_passthrough) && !reference,
        eq_bands,
        preamp_db: tuned_preamp_db,
        auto_headroom: true,
        bass: BassConfig {
            enabled: bass_db > 0.05 && !reference,
            sub_shelf_db: bass_db,
            harmonic_warmth: (bass_db / 12.0).clamp(0.0, 0.6),
            subsonic_filter: bass_db > 0.5 && !reference,
        },
        stereo: StereoConfig {
            enabled: !reference && ((width - 1.0).abs() > 0.01 || crossfeed_amt > 0.01),
            width,
            crossfeed: crossfeed_amt,
            balance: 0.0,
        },
        reverb: ReverbConfig {
            enabled: !reference
                && (reverb > 0.02
                    || matches!(
                        spatial_mode,
                        SpatialStudioMode::StudioSpace | SpatialStudioMode::ConcertHall
                    )),
            wet: if matches!(spatial_mode, SpatialStudioMode::ConcertHall) {
                reverb.max(0.24)
            } else if matches!(spatial_mode, SpatialStudioMode::StudioSpace) {
                reverb.max(0.14)
            } else {
                reverb
            },
            pre_delay_ms: 14.0,
            decay: if matches!(spatial_mode, SpatialStudioMode::ConcertHall) {
                0.76
            } else {
                0.48
            },
            damping: 0.42,
        },
        dynamics: DynamicsConfig {
            normalize_enabled: !reference && cfg.normalize_volume,
            track_gain_db,
            true_peak_limiter: !reference,
        },
    };

    let spatial = SpatialConfig {
        mode: spatial_mode,
        intensity: if matches!(spatial_mode, SpatialStudioMode::ReferenceStereo) {
            0.0
        } else {
            0.72
        },
        yaw_deg: 0.0,
    };

    PlaybackEngineConfig {
        track_id,
        share_mode,
        device_id: cfg.output_device_id.clone(),
        dsp,
        spatial,
        software_volume: if reference && share_mode == WasapiShareMode::Exclusive {
            // Preserve unity scaling unless user lowered volume deliberately
            software_volume.clamp(0.0, 1.0)
        } else {
            software_volume.clamp(0.0, 1.0)
        },
        source_provider,
    }
}

#[tauri::command]
pub fn audio_list_devices() -> Result<Vec<DeviceEndpointInfo>, String> {
    enumerate_render_devices().map_err(err_str)
}

#[tauri::command]
pub fn audio_probe_device(device_id: Option<String>) -> Result<DeviceCapabilities, String> {
    probe_device_capabilities(device_id.as_deref()).map_err(err_str)
}

#[derive(Debug, Deserialize)]
pub struct StartNativeTrackArgs {
    pub video_id: String,
    pub stream_url: String,
    pub mime_type: String,
    pub bitrate_kbps: u32,
    pub source_label: String,
    pub loudness_db: Option<f32>,
    pub volume: f32,
}

async fn open_track_source_for_args(
    state: &AppState,
    args: &StartNativeTrackArgs,
) -> Result<TrackSource, String> {
    let offline_path: Option<PathBuf> = {
        let db = state.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let dl_path = db
            .get_download(&args.video_id)
            .map_err(err_str)?
            .map(|dl| PathBuf::from(dl.file_path))
            .filter(|p| p.exists());
        if dl_path.is_some() {
            dl_path
        } else {
            db.get_local_track(&args.video_id)
                .map_err(err_str)?
                .map(|lt| PathBuf::from(lt.file_path))
                .filter(|p| p.exists())
        }
    };

    let ext = offline_path
        .as_ref()
        .and_then(|p| p.extension().and_then(|s| s.to_str()))
        .map(|s| s.to_string())
        .or_else(|| mime_to_ext(&args.mime_type).map(|s| s.to_string()));

    if let Some(path) = offline_path {
        Ok(TrackSource::File(path))
    } else {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .map_err(err_str)?;
        let handle = tokio::runtime::Handle::current();
        let url = args.stream_url.clone();
        let src = tokio::task::spawn_blocking(move || LoopbackRangeSource::open(http, handle, url))
            .await
            .map_err(err_str)??;
        Ok(TrackSource::Reader {
            source: Box::new(src),
            ext,
            mime: Some(args.mime_type.clone()),
            bitrate_kbps: (args.bitrate_kbps > 0).then_some(args.bitrate_kbps),
        })
    }
}

#[tauri::command]
pub async fn audio_start_track(
    state: State<'_, AppState>,
    args: StartNativeTrackArgs,
) -> Result<NativeTransportState, String> {
    use std::sync::atomic::Ordering;
    let epoch = state.audio_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    state.audio_queue_epoch.fetch_add(1, Ordering::SeqCst);
    let cfg = state.config.read().await.clone();
    let eff_vol = state
        .audio_engine
        .lock()
        .map(|eng| eng.effective_volume())
        .unwrap_or(args.volume);
    let engine_cfg = build_engine_configs(
        &cfg,
        args.video_id.clone(),
        args.loudness_db,
        eff_vol,
        args.source_label.clone(),
    );

    let track_source = open_track_source_for_args(state.inner(), &args).await?;
    // Pre-open container and probe metadata off the engine mutex so active UI/DSP controls never block.
    let prepared = tokio::task::spawn_blocking(move || PreparedTrack::open(track_source, engine_cfg))
        .await
        .map_err(err_str)?
        .map_err(err_str)?;
    let state_arc = state.inner();
    let res = {
        let mut guard = state_arc
            .audio_engine
            .lock()
            .map_err(|_| "audio engine lock poisoned".to_string())?;
        if state_arc.audio_epoch.load(Ordering::SeqCst) != epoch {
            return Err("Track start superseded".into());
        }
        guard.start_prepared(prepared)
    };
    res.map_err(err_str)
}

#[tauri::command]
pub async fn audio_queue_next(
    state: State<'_, AppState>,
    args: Option<StartNativeTrackArgs>,
) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    let epoch = state.audio_epoch.load(Ordering::SeqCst);
    let queue_epoch = state.audio_queue_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    let Some(next_args) = args else {
        let eng = state
            .audio_engine
            .lock()
            .map_err(|_| "audio engine lock poisoned".to_string())?;
        eng.queue_next(None);
        return Ok(());
    };

    let cfg = state.config.read().await.clone();
    let eff_vol = state
        .audio_engine
        .lock()
        .map(|eng| eng.effective_volume())
        .unwrap_or(next_args.volume);
    let engine_cfg = build_engine_configs(
        &cfg,
        next_args.video_id.clone(),
        next_args.loudness_db,
        eff_vol,
        next_args.source_label.clone(),
    );
    let track_source = open_track_source_for_args(state.inner(), &next_args).await?;
    // Pre-open container and first decoded block off the engine lock so active playback never stalls.
    let prepared = tokio::task::spawn_blocking(move || PreparedTrack::open(track_source, engine_cfg))
        .await
        .map_err(err_str)?
        .map_err(err_str)?;

    let eng = state
        .audio_engine
        .lock()
        .map_err(|_| "audio engine lock poisoned".to_string())?;
    if state.audio_epoch.load(Ordering::SeqCst) != epoch ||
        state.audio_queue_epoch.load(Ordering::SeqCst) != queue_epoch {
        return Err("Queued track superseded".into());
    }
    eng.queue_next(Some(prepared));
    Ok(())
}

#[tauri::command]
pub fn audio_control(
    state: State<'_, AppState>,
    action: String,
    value_f64: Option<f64>,
) -> Result<NativeTransportState, String> {
    let mut eng = state
        .audio_engine
        .lock()
        .map_err(|_| "audio engine lock poisoned".to_string())?;
    match action.as_str() {
        "pause" => eng.pause(),
        "resume" => eng.resume(),
        "stop" => {
            use std::sync::atomic::Ordering;
            state.audio_epoch.fetch_add(1, Ordering::SeqCst);
            state.audio_queue_epoch.fetch_add(1, Ordering::SeqCst);
            eng.stop()
        }
        "seek" => {
            if let Some(ms) = value_f64 {
                eng.seek(ms.max(0.0) as u64);
            }
        }
        "volume" => {
            if let Some(v) = value_f64 {
                eng.set_volume(v as f32);
            }
        }
        "mute" => {
            let muted = value_f64.unwrap_or(0.0) > 0.5;
            eng.set_muted(muted);
        }
        _ => {}
    }
    Ok(eng.state())
}

#[tauri::command]
pub async fn audio_sync_processing(
    state: State<'_, AppState>,
    loudness_db: Option<f32>,
    volume: f32,
) -> Result<NativeTransportState, String> {
    let cfg = state.config.read().await.clone();
    let eff_vol = state
        .audio_engine
        .lock()
        .map(|eng| eng.effective_volume())
        .unwrap_or(volume);
    let engine_cfg = build_engine_configs(
        &cfg,
        String::new(),
        loudness_db,
        eff_vol,
        "Sonora Engine".into(),
    );
    let eng = state
        .audio_engine
        .lock()
        .map_err(|_| "audio engine lock poisoned".to_string())?;
    // Never overwrite master volume/mute from a potentially stale processing-sync call.
    eng.update_processing(engine_cfg.dsp, engine_cfg.spatial);
    Ok(eng.state())
}

#[derive(Debug, Deserialize)]
pub struct SignalPathQueryArgs {
    pub webaudio_active: bool,
    pub webaudio_rate_hz: Option<u32>,
    pub source_label: Option<String>,
    pub mime_type: Option<String>,
    pub bitrate_kbps: Option<u32>,
    pub lossless: Option<bool>,
    pub duration_sec: Option<f64>,
    pub software_volume: Option<f32>,
}

#[tauri::command]
pub async fn audio_get_signal_path(
    state: State<'_, AppState>,
    args: SignalPathQueryArgs,
) -> Result<SignalPathSnapshot, String> {
    {
        let eng = state
            .audio_engine
            .lock()
            .map_err(|_| "audio engine lock poisoned".to_string())?;
        let native = eng.state();
        if native.active && !args.webaudio_active {
            return Ok(native.signal_path);
        }
    }

    let cfg = state.config.read().await.clone();
    let rate = args.webaudio_rate_hz.unwrap_or(48_000);
    let src_label = args.source_label.as_deref().unwrap_or("Stream");
    let mime = args.mime_type.as_deref().unwrap_or("");
    let is_lossless = args.lossless.unwrap_or(false) || mime.contains("flac");
    let codec = if is_lossless || src_label.to_uppercase().contains("FLAC") {
        SourceCodec::Flac
    } else if mime.contains("opus") || src_label.to_uppercase().contains("OPUS") {
        SourceCodec::Opus
    } else if mime.contains("mp4") || mime.contains("aac") {
        SourceCodec::AacLc
    } else {
        SourceCodec::Unknown(src_label.to_string())
    };
    let bit_depth = if is_lossless { Some(16) } else { None };
    let source_fmt = SourceFormat {
        codec,
        profile: None,
        container: if mime.contains("flac") {
            "FLAC".into()
        } else if mime.contains("webm") {
            "WebM".into()
        } else if mime.contains("mp4") {
            "MP4".into()
        } else {
            "HTTP Stream".into()
        },
        sample_rate_hz: rate,
        bit_depth,
        channels: 2,
        channel_layout: ChannelLayout::Stereo,
        bitrate_kbps: args.bitrate_kbps.filter(|&b| b > 0),
        duration_ms: args.duration_sec.map(|s| (s * 1000.0).max(0.0) as u64),
        total_frames: None,
        lossless: is_lossless,
        native_immersive: false,
    };

    let engine_cfg = build_engine_configs(
        &cfg,
        String::new(),
        None,
        args.software_volume.unwrap_or(1.0),
        src_label.to_string(),
    );
    let spatial_mode = engine_cfg.spatial.mode;
    let reference = engine_cfg.dsp.reference_bypass && !spatial_mode.is_active();
    let ab_matched = engine_cfg.dsp.ab_bypass_matched;

    let mut active_effects = Vec::new();
    if !reference && !ab_matched {
        if cfg.eq_enabled {
            active_effects.push("10-band EQ".into());
        }
        if cfg.normalize_volume {
            active_effects.push("Loudness Norm".into());
        }
        if spatial_mode.is_active() {
            active_effects.push(spatial_mode.display_label().to_string());
        }
    }

    let dsp = DspStageSummary {
        policy: if reference {
            AudioPolicyMode::Reference
        } else {
            AudioPolicyMode::SonoraStudio
        },
        reference_bypass: reference || ab_matched,
        active_effects: active_effects.clone(),
        gain_db: 0.0,
        software_volume_db: {
            let v = args.software_volume.unwrap_or(1.0).clamp(0.0, 1.0);
            if v <= 0.0001 {
                -100.0
            } else if (v - 1.0).abs() < 0.001 {
                0.0
            } else {
                20.0 * v.log10()
            }
        },
        resampling: ResampleStatus::None,
        downmix: None,
    };

    let dev_name = cfg
        .output_device_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .and_then(|id| {
            enumerate_render_devices()
                .ok()
                .and_then(|list| list.into_iter().find(|d| d.id == id).map(|d| d.name))
        })
        .unwrap_or_else(|| "Windows Default Audio Endpoint".into());

    let output = DeviceOutputSummary {
        device_name: dev_name,
        backend: "WebAudio / Chromium AudioContext".into(),
        share_mode: "OS Shared Mixer".into(),
        sample_rate_hz: rate,
        bit_depth: 32,
        is_float: true,
        channel_layout: "Stereo".into(),
        buffer_frames: 0,
        buffer_ms: 0,
        platform_spatial_active: false,
    };

    let bit_perfect = SignalPathSnapshot::evaluate_bit_perfect(
        Some(&source_fmt),
        &dsp,
        Some(&output),
        false,
    );

    Ok(SignalPathSnapshot {
        source_provider: src_label.to_string(),
        source: Some(source_fmt),
        decoder_name: "Chromium WebAudio MediaElement".into(),
        decoded_pcm: Some(PcmFormat::float32_interleaved(rate, ChannelLayout::Stereo)),
        dsp,
        output: Some(output),
        health: PlaybackHealthMetrics {
            underruns: 0,
            device_errors: 0,
            peak_dbfs: -120.0,
            short_term_lufs: None,
            stereo_correlation: None,
        },
        immersion: if !reference && !active_effects.is_empty() {
            ImmersionKind::SonoraProcessed
        } else {
            ImmersionKind::OrdinaryStereo
        },
        bit_perfect,
    })
}

fn mime_to_ext(mime: &str) -> Option<&'static str> {
    let m = mime.to_ascii_lowercase();
    if m.contains("flac") {
        Some("flac")
    } else if m.contains("mp4") || m.contains("m4a") || m.contains("aac") {
        Some("m4a")
    } else if m.contains("webm") || m.contains("opus") {
        Some("webm")
    } else if m.contains("ogg") || m.contains("vorbis") {
        Some("ogg")
    } else if m.contains("mpeg") || m.contains("mp3") {
        Some("mp3")
    } else if m.contains("wav") {
        Some("wav")
    } else if m.contains("aiff") {
        Some("aiff")
    } else {
        None
    }
}
