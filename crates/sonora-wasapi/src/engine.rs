use std::collections::VecDeque;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use serde::{Deserialize, Serialize};
use sonora_audio_core::{
    AudioPolicyMode, BitPerfectVerdict, ChannelLayout, DeviceOutputSummary, DspStageSummary,
    ImmersionKind, MediaSource, PcmAudioDecoder, PcmFormat, PcmResampler, PlaybackHealthMetrics,
    ResampleStatus, SignalPathSnapshot, SourceFormat,
};
use sonora_dsp::{DspChain, DspConfig, MeterSnapshot};
use sonora_spatial::{SpatialConfig, SpatialRenderer, SpatialStudioMode};

use crate::devices::{SupportedFormatEntry, WasapiFailure, WasapiShareMode};

pub enum TrackSource {
    File(PathBuf),
    Bytes {
        data: Vec<u8>,
        ext: Option<String>,
        mime: Option<String>,
        bitrate_kbps: Option<u32>,
    },
    Reader {
        source: Box<dyn MediaSource>,
        ext: Option<String>,
        mime: Option<String>,
        bitrate_kbps: Option<u32>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackEngineConfig {
    #[serde(default)]
    pub track_id: String,
    pub share_mode: WasapiShareMode,
    pub device_id: Option<String>,
    pub dsp: DspConfig,
    pub spatial: SpatialConfig,
    pub software_volume: f32,
    pub source_provider: String,
}

impl Default for PlaybackEngineConfig {
    fn default() -> Self {
        Self {
            track_id: String::new(),
            share_mode: WasapiShareMode::Shared,
            device_id: None,
            dsp: DspConfig::default(),
            spatial: SpatialConfig::default(),
            software_volume: 1.0,
            source_provider: "Symphonia / WASAPI".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeTransportState {
    pub active: bool,
    pub paused: bool,
    pub ended: bool,
    pub current_track_id: String,
    pub gapless_transitions: u64,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub signal_path: SignalPathSnapshot,
}

/// Pre-opened, pre-decoded first-block container ready for zero-gap insertion into an active WASAPI stream.
pub struct PreparedTrack {
    pub track_id: String,
    decoder: PcmAudioDecoder,
    first_block: Option<sonora_audio_core::AudioBlock>,
    source_fmt: SourceFormat,
    decoder_name: String,
    cfg: PlaybackEngineConfig,
}

impl PreparedTrack {
    pub fn open(source: TrackSource, cfg: PlaybackEngineConfig) -> Result<Self, WasapiFailure> {
        let mut decoder = match source {
            TrackSource::File(path) => PcmAudioDecoder::open_file(&path)?,
            TrackSource::Bytes {
                data,
                ext,
                mime,
                bitrate_kbps,
            } => {
                let mut dec = PcmAudioDecoder::open(
                    Box::new(Cursor::new(data)),
                    ext.as_deref(),
                    mime.as_deref(),
                )?;
                if let Some(kbps) = bitrate_kbps {
                    dec.set_source_bitrate_kbps(kbps);
                }
                dec
            }
            TrackSource::Reader {
                source,
                ext,
                mime,
                bitrate_kbps,
            } => {
                let mut dec = PcmAudioDecoder::open(source, ext.as_deref(), mime.as_deref())?;
                if let Some(kbps) = bitrate_kbps {
                    dec.set_source_bitrate_kbps(kbps);
                }
                dec
            }
        };
        let first_block = decoder.next_block()?;
        let source_fmt = decoder.source_format().clone();
        let decoder_name = decoder.decoder_name().to_string();
        Ok(Self {
            track_id: cfg.track_id.clone(),
            decoder,
            first_block,
            source_fmt,
            decoder_name,
            cfg,
        })
    }
}

struct TrackBoundaryMeta {
    start_output_frame: u64,
    track_id: String,
    duration_ms: u64,
    signal_path: SignalPathSnapshot,
}

enum WorkerCommand {
    UpdateConfig {
        dsp: DspConfig,
        spatial: SpatialConfig,
    },
    QueueNext(Option<Box<PreparedTrack>>),
    Seek(u64),
    Stop,
}

struct SharedAtomics {
    position_frames: AtomicU64,
    output_rate_hz: AtomicU32,
    duration_ms: AtomicU64,
    paused: AtomicBool,
    ended: AtomicBool,
    active: AtomicBool,
    underruns: AtomicU64,
    device_errors: AtomicU64,
    volume_bits: AtomicU32,
    muted: AtomicBool,
    flush_ring: AtomicBool,
    seeking_ms: AtomicU64,
    stop_flag: AtomicBool,
}

impl SharedAtomics {
    fn new(volume: f32, muted: bool) -> Self {
        Self {
            position_frames: AtomicU64::new(0),
            output_rate_hz: AtomicU32::new(48_000),
            duration_ms: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            active: AtomicBool::new(false),
            underruns: AtomicU64::new(0),
            device_errors: AtomicU64::new(0),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            muted: AtomicBool::new(muted),
            flush_ring: AtomicBool::new(false),
            seeking_ms: AtomicU64::new(u64::MAX),
            stop_flag: AtomicBool::new(false),
        }
    }

    fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    fn set_volume(&self, v: f32) {
        self.volume_bits
            .store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    #[allow(dead_code)]
    fn position_ms(&self) -> u64 {
        let rate = u64::from(self.output_rate_hz.load(Ordering::Relaxed).max(1));
        let frames = self.position_frames.load(Ordering::Relaxed);
        (frames * 1000) / rate
    }
}

/// Pure ITU-R BS.775 / stereo channel adaptation without allocations inside existing scratch buffer.
pub fn adapt_channels_explicit(
    src: &[f32],
    src_layout: ChannelLayout,
    dst_channels: u16,
    dst: &mut Vec<f32>,
) -> Option<String> {
    let src_ch = src_layout.channel_count() as usize;
    let dst_ch = dst_channels.max(1) as usize;
    dst.clear();
    if src_ch == dst_ch {
        dst.extend_from_slice(src);
        return None;
    }

    let frames = src.len() / src_ch.max(1);
    dst.resize(frames * dst_ch, 0.0);

    if src_ch == 1 && dst_ch >= 2 {
        for f in 0..frames {
            let m = src[f];
            dst[f * dst_ch] = m;
            dst[f * dst_ch + 1] = m;
        }
        return Some(format!("Mono upmixed to {}ch front pair", dst_ch));
    }

    if dst_ch == 1 {
        let inv = 1.0 / (src_ch as f32);
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..src_ch {
                sum += src[f * src_ch + c];
            }
            dst[f] = sum * inv;
        }
        return Some(format!("{src_ch}ch summed to Mono"));
    }

    if src_ch > 2 && dst_ch == 2 {
        // Standard BS.775 stereo folddown from FL(0), FR(1), FC(2), LFE(3), RL/SL(4..), RR/SR(5..)
        const C_ATTEN: f32 = 0.707_106_77;
        const SURR_ATTEN: f32 = 0.707_106_77;
        for f in 0..frames {
            let base = f * src_ch;
            let fl = src[base];
            let fr = src[base + 1];
            let fc = if src_ch >= 3 { src[base + 2] * C_ATTEN } else { 0.0 };
            let (sl, sr) = match src_ch {
                6 => (src[base + 4] * SURR_ATTEN, src[base + 5] * SURR_ATTEN),
                8 => (
                    (src[base + 4] + src[base + 6]) * 0.5 * SURR_ATTEN,
                    (src[base + 5] + src[base + 7]) * 0.5 * SURR_ATTEN,
                ),
                4 => (src[base + 2] * SURR_ATTEN, src[base + 3] * SURR_ATTEN),
                _ => (0.0, 0.0),
            };
            dst[f * 2] = fl + fc + sl;
            dst[f * 2 + 1] = fr + fc + sr;
        }
        return Some(format!("{} downmixed to Stereo (ITU BS.775)", src_layout.label()));
    }

    if src_ch == 2 && dst_ch > 2 {
        // Place stereo strictly on FL/FR (silent surround/LFE channels)
        for f in 0..frames {
            dst[f * dst_ch] = src[f * 2];
            dst[f * dst_ch + 1] = src[f * 2 + 1];
        }
        return Some(format!("Stereo routed to {dst_ch}ch FL/FR bed"));
    }

    let copy_ch = src_ch.min(dst_ch);
    for f in 0..frames {
        for c in 0..copy_ch {
            dst[f * dst_ch + c] = src[f * src_ch + c];
        }
    }
    Some(format!("{src_ch}ch remapped to {dst_ch}ch"))
}

/// Studio perceptual volume taper (`0.0 ..= 1.0` UI fader -> linear amplitude multiplier).
/// Maps `1.0` to `0.0 dB` (`1.0`), `0.5` to `-18 dB`, `0.15` to `-38 dB`, with a smooth
/// linear floor ramp below `4%` down to `0.0` so low-volume listening is ultra-fine and natural.
pub fn perceptual_volume_gain(volume: f32) -> f32 {
    let v = volume.clamp(0.0, 1.0);
    if v <= 0.000_5 {
        return 0.0;
    }
    if (v - 1.0).abs() <= 0.000_5 {
        return 1.0;
    }
    const KNEE: f32 = 0.04;
    const DB_RANGE: f32 = 44.0;
    if v < KNEE {
        let knee_db = (KNEE.powf(0.75) - 1.0) * DB_RANGE;
        let knee_gain = 10.0_f32.powf(knee_db / 20.0);
        (v / KNEE) * knee_gain
    } else {
        let shaped = v.powf(0.75);
        let db = (shaped - 1.0) * DB_RANGE;
        10.0_f32.powf(db / 20.0)
    }
}

/// Real-time safe PCM byte encoder supporting Float32, PCM S32LE, PCM S24-in-32LE, packed S24LE, and S16LE.
/// Performs zero allocations, smooth per-frame gain slewing (eliminating volume zipper clicks),
/// and strictly clamps all samples into valid numeric range.
pub fn pack_pcm_samples_slewed(
    interleaved: &[f32],
    channels: usize,
    current_gain: &mut f32,
    target_gain: f32,
    slew_coeff: f32,
    out_bytes: &mut [u8],
    store_bits: u16,
    valid_bits: u16,
    is_float: bool,
) {
    let ch = channels.max(1);
    let mut g = *current_gain;
    let close_enough = (g - target_gain).abs() <= 0.000_05;
    if close_enough {
        *current_gain = target_gain;
        if target_gain == 0.0 {
            out_bytes.fill(0);
            return;
        }
        pack_pcm_samples(interleaved, target_gain, out_bytes, store_bits, valid_bits, is_float);
        return;
    }

    if is_float && store_bits == 32 {
        for (idx, &sample) in interleaved.iter().enumerate() {
            if idx % ch == 0 {
                g += (target_gain - g) * slew_coeff;
            }
            let v = if sample.is_finite() {
                (sample * g).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let pos = idx * 4;
            if pos + 4 <= out_bytes.len() {
                out_bytes[pos..pos + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        *current_gain = g;
        return;
    }

    match (store_bits, valid_bits) {
        (32, 24) => {
            const SCALE_24_IN_32: f64 = 2_147_483_392.0;
            for (idx, &sample) in interleaved.iter().enumerate() {
                if idx % ch == 0 {
                    g += (target_gain - g) * slew_coeff;
                }
                let s = if sample.is_finite() {
                    (f64::from(sample) * f64::from(g)).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = ((s * SCALE_24_IN_32).round() as i32) & !0xFF;
                let pos = idx * 4;
                if pos + 4 <= out_bytes.len() {
                    out_bytes[pos..pos + 4].copy_from_slice(&q.to_le_bytes());
                }
            }
        }
        (32, _) => {
            const SCALE_32: f64 = 2_147_483_647.0;
            for (idx, &sample) in interleaved.iter().enumerate() {
                if idx % ch == 0 {
                    g += (target_gain - g) * slew_coeff;
                }
                let s = if sample.is_finite() {
                    (f64::from(sample) * f64::from(g)).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = (s * SCALE_32).round() as i32;
                let pos = idx * 4;
                if pos + 4 <= out_bytes.len() {
                    out_bytes[pos..pos + 4].copy_from_slice(&q.to_le_bytes());
                }
            }
        }
        (24, _) => {
            const SCALE_24: f64 = 8_388_607.0;
            for (idx, &sample) in interleaved.iter().enumerate() {
                if idx % ch == 0 {
                    g += (target_gain - g) * slew_coeff;
                }
                let s = if sample.is_finite() {
                    (f64::from(sample) * f64::from(g)).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = (s * SCALE_24).round() as i32;
                let b = q.to_le_bytes();
                let pos = idx * 3;
                if pos + 3 <= out_bytes.len() {
                    out_bytes[pos] = b[0];
                    out_bytes[pos + 1] = b[1];
                    out_bytes[pos + 2] = b[2];
                }
            }
        }
        _ => {
            const SCALE_16: f32 = 32_767.0;
            for (idx, &sample) in interleaved.iter().enumerate() {
                if idx % ch == 0 {
                    g += (target_gain - g) * slew_coeff;
                }
                let s = if sample.is_finite() {
                    (sample * g).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = (s * SCALE_16).round() as i16;
                let pos = idx * 2;
                if pos + 2 <= out_bytes.len() {
                    out_bytes[pos..pos + 2].copy_from_slice(&q.to_le_bytes());
                }
            }
        }
    }
    *current_gain = g;
}

/// Real-time safe PCM byte encoder supporting Float32, PCM S32LE, PCM S24-in-32LE, packed S24LE, and S16LE.
/// Performs zero allocations and strictly clamps all samples into valid numeric range.
pub fn pack_pcm_samples(
    interleaved: &[f32],
    gain: f32,
    out_bytes: &mut [u8],
    store_bits: u16,
    valid_bits: u16,
    is_float: bool,
) {
    if is_float && store_bits == 32 {
        for (idx, &sample) in interleaved.iter().enumerate() {
            let v = if sample.is_finite() {
                (sample * gain).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let pos = idx * 4;
            if pos + 4 <= out_bytes.len() {
                out_bytes[pos..pos + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        return;
    }

    match (store_bits, valid_bits) {
        (32, 24) => {
            const SCALE_24_IN_32: f64 = 2_147_483_392.0; // 8388607 << 8 scaled evenly
            for (idx, &sample) in interleaved.iter().enumerate() {
                let s = if sample.is_finite() {
                    (f64::from(sample) * f64::from(gain)).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = ((s * SCALE_24_IN_32).round() as i32) & !0xFF;
                let pos = idx * 4;
                if pos + 4 <= out_bytes.len() {
                    out_bytes[pos..pos + 4].copy_from_slice(&q.to_le_bytes());
                }
            }
        }
        (32, _) => {
            const SCALE_32: f64 = 2_147_483_647.0;
            for (idx, &sample) in interleaved.iter().enumerate() {
                let s = if sample.is_finite() {
                    (f64::from(sample) * f64::from(gain)).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = (s * SCALE_32).round() as i32;
                let pos = idx * 4;
                if pos + 4 <= out_bytes.len() {
                    out_bytes[pos..pos + 4].copy_from_slice(&q.to_le_bytes());
                }
            }
        }
        (24, _) => {
            const SCALE_24: f64 = 8_388_607.0;
            for (idx, &sample) in interleaved.iter().enumerate() {
                let s = if sample.is_finite() {
                    (f64::from(sample) * f64::from(gain)).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = (s * SCALE_24).round() as i32;
                let b = q.to_le_bytes();
                let pos = idx * 3;
                if pos + 3 <= out_bytes.len() {
                    out_bytes[pos] = b[0];
                    out_bytes[pos + 1] = b[1];
                    out_bytes[pos + 2] = b[2];
                }
            }
        }
        _ => {
            const SCALE_16: f32 = 32_767.0;
            for (idx, &sample) in interleaved.iter().enumerate() {
                let s = if sample.is_finite() {
                    (sample * gain).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = (s * SCALE_16).round() as i16;
                let pos = idx * 2;
                if pos + 2 <= out_bytes.len() {
                    out_bytes[pos..pos + 2].copy_from_slice(&q.to_le_bytes());
                }
            }
        }
    }
}

pub struct WasapiEngine {
    atomics: Arc<SharedAtomics>,
    master_volume_bits: AtomicU32,
    master_muted: AtomicBool,
    signal_path: Arc<RwLock<SignalPathSnapshot>>,
    current_track_id: Arc<RwLock<String>>,
    track_base_frame: Arc<AtomicU64>,
    gapless_transitions: Arc<AtomicU64>,
    timeline: Arc<Mutex<VecDeque<TrackBoundaryMeta>>>,
    cmd_tx: Option<Sender<WorkerCommand>>,
    worker: Option<JoinHandle<()>>,
}

impl WasapiEngine {
    pub fn new() -> Self {
        Self::new_with_volume(1.0, false)
    }

    pub fn new_with_volume(volume: f32, muted: bool) -> Self {
        let clamped = volume.clamp(0.0, 1.0);
        let eff = if muted { 0.0 } else { clamped };
        Self {
            atomics: Arc::new(SharedAtomics::new(eff, muted)),
            master_volume_bits: AtomicU32::new(clamped.to_bits()),
            master_muted: AtomicBool::new(muted),
            signal_path: Arc::new(RwLock::new(default_idle_signal_path())),
            current_track_id: Arc::new(RwLock::new(String::new())),
            track_base_frame: Arc::new(AtomicU64::new(0)),
            gapless_transitions: Arc::new(AtomicU64::new(0)),
            timeline: Arc::new(Mutex::new(VecDeque::new())),
            cmd_tx: None,
            worker: None,
        }
    }

    pub fn master_volume(&self) -> f32 {
        f32::from_bits(self.master_volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    pub fn is_muted(&self) -> bool {
        self.master_muted.load(Ordering::Relaxed)
    }

    pub fn effective_volume(&self) -> f32 {
        if self.is_muted() {
            0.0
        } else {
            self.master_volume()
        }
    }

    pub fn stop(&mut self) {
        self.atomics.stop_flag.store(true, Ordering::SeqCst);
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(WorkerCommand::Stop);
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        self.atomics.active.store(false, Ordering::Relaxed);
        if let Ok(mut tl) = self.timeline.lock() {
            tl.clear();
        }
    }

    pub fn queue_next(&self, prepared: Option<PreparedTrack>) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(WorkerCommand::QueueNext(prepared.map(Box::new)));
        }
    }

    pub fn pause(&self) {
        self.atomics.paused.store(true, Ordering::Relaxed);
    }

    pub fn resume(&self) {
        self.atomics.paused.store(false, Ordering::Relaxed);
    }

    pub fn set_volume(&self, linear: f32) {
        let clamped = linear.clamp(0.0, 1.0);
        self.master_volume_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
        let eff = if self.is_muted() { 0.0 } else { clamped };
        self.atomics.set_volume(eff);
        self.refresh_signal_path_volume(eff);
    }

    pub fn set_muted(&self, muted: bool) {
        self.master_muted.store(muted, Ordering::Relaxed);
        let eff = if muted { 0.0 } else { self.master_volume() };
        self.atomics.set_muted(muted);
        self.atomics.set_volume(eff);
        self.refresh_signal_path_volume(eff);
    }

    fn refresh_signal_path_volume(&self, effective: f32) {
        if let Ok(mut snap) = self.signal_path.write() {
            snap.dsp.software_volume_db = linear_to_db(perceptual_volume_gain(effective));
            let exclusive = snap
                .output
                .as_ref()
                .map(|o| o.share_mode == "WASAPI Exclusive")
                .unwrap_or(false);
            snap.bit_perfect = SignalPathSnapshot::evaluate_bit_perfect(
                snap.source.as_ref(),
                &snap.dsp,
                snap.output.as_ref(),
                exclusive,
            );
        }
    }

    pub fn seek(&self, position_ms: u64) {
        self.atomics.seeking_ms.store(position_ms, Ordering::Release);
        self.atomics.flush_ring.store(true, Ordering::Release);
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(WorkerCommand::Seek(position_ms));
        }
    }

    pub fn update_processing(&self, dsp: DspConfig, spatial: SpatialConfig) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(WorkerCommand::UpdateConfig { dsp, spatial });
        }
    }

    pub fn state(&self) -> NativeTransportState {
        let rt_frames = self.atomics.position_frames.load(Ordering::Relaxed);
        if let Ok(mut tl) = self.timeline.lock() {
            while let Some(front) = tl.front() {
                if rt_frames >= front.start_output_frame {
                    let Some(meta) = tl.pop_front() else { break; };
                    self.track_base_frame.store(meta.start_output_frame, Ordering::Relaxed);
                    self.atomics.duration_ms.store(meta.duration_ms, Ordering::Relaxed);
                    self.gapless_transitions.fetch_add(1, Ordering::Relaxed);
                    if let Ok(mut id_w) = self.current_track_id.write() {
                        *id_w = meta.track_id;
                    }
                    if let Ok(mut sp_w) = self.signal_path.write() {
                        *sp_w = meta.signal_path;
                    }
                } else {
                    break;
                }
            }
        }

        let mut snap = self
            .signal_path
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| default_idle_signal_path());
        snap.health.underruns = self.atomics.underruns.load(Ordering::Relaxed);
        snap.health.device_errors = self.atomics.device_errors.load(Ordering::Relaxed);
        let exclusive = snap
            .output
            .as_ref()
            .map(|o| o.share_mode == "WASAPI Exclusive")
            .unwrap_or(false);
        snap.dsp.software_volume_db = linear_to_db(perceptual_volume_gain(self.atomics.volume()));
        snap.bit_perfect = SignalPathSnapshot::evaluate_bit_perfect(
            snap.source.as_ref(),
            &snap.dsp,
            snap.output.as_ref(),
            exclusive,
        );

        let pending_seek = self.atomics.seeking_ms.load(Ordering::Acquire);
        let base = self.track_base_frame.load(Ordering::Relaxed);
        let rel_frames = rt_frames.saturating_sub(base);
        let rate = u64::from(self.atomics.output_rate_hz.load(Ordering::Relaxed).max(1));
        let pos_ms = if pending_seek != u64::MAX {
            pending_seek
        } else {
            (rel_frames * 1000) / rate
        };
        let current_track_id = self
            .current_track_id
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();

        NativeTransportState {
            active: self.atomics.active.load(Ordering::Relaxed),
            paused: self.atomics.paused.load(Ordering::Relaxed),
            ended: self.atomics.ended.load(Ordering::Relaxed),
            current_track_id,
            gapless_transitions: self.gapless_transitions.load(Ordering::Relaxed),
            position_ms: pos_ms,
            duration_ms: self.atomics.duration_ms.load(Ordering::Relaxed),
            volume: self.atomics.volume(),
            signal_path: snap,
        }
    }

    pub fn start_track(
        &mut self,
        source: TrackSource,
        cfg: PlaybackEngineConfig,
    ) -> Result<NativeTransportState, WasapiFailure> {
        let prepared = PreparedTrack::open(source, cfg)?;
        self.start_prepared(prepared)
    }

    pub fn start_prepared(
        &mut self,
        prepared: PreparedTrack,
    ) -> Result<NativeTransportState, WasapiFailure> {
        self.stop();

        let decoder = prepared.decoder;
        let first_block = prepared.first_block;
        let source_fmt = prepared.source_fmt;
        let decoder_name = prepared.decoder_name;
        let mut cfg = prepared.cfg;
        let muted = self.is_muted();
        let eff_volume = self.effective_volume();
        cfg.software_volume = eff_volume;

        let atomics = Arc::new(SharedAtomics::new(eff_volume, muted));
        atomics
            .duration_ms
            .store(source_fmt.duration_ms.unwrap_or(0), Ordering::Relaxed);
        atomics.active.store(true, Ordering::Relaxed);
        self.track_base_frame.store(0, Ordering::Relaxed);
        if let Ok(mut id_w) = self.current_track_id.write() {
            *id_w = cfg.track_id.clone();
        }
        if let Ok(mut tl) = self.timeline.lock() {
            tl.clear();
        }

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let signal_path = Arc::clone(&self.signal_path);
        let atomics_clone = Arc::clone(&atomics);
        let timeline_clone = Arc::clone(&self.timeline);
        let base_frame_clone = Arc::clone(&self.track_base_frame);

        #[cfg(windows)]
        let worker = {
            let (ready_tx, ready_rx) = mpsc::channel::<Result<(), WasapiFailure>>();
            let handle = std::thread::Builder::new()
                .name("sonora-audio-decode".into())
                .spawn(move || {
                    run_windows_playback_worker(
                        decoder,
                        first_block,
                        source_fmt,
                        decoder_name,
                        cfg,
                        atomics_clone,
                        signal_path,
                        timeline_clone,
                        base_frame_clone,
                        cmd_rx,
                        ready_tx,
                    );
                })
                .map_err(|e| WasapiFailure::Device(e.to_string()))?;

            match ready_rx.recv() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    let _ = handle.join();
                    return Err(e);
                }
                Err(_) => {
                    let _ = handle.join();
                    return Err(WasapiFailure::Device(
                        "WASAPI playback worker terminated unexpectedly".into(),
                    ));
                }
            }
            handle
        };

        #[cfg(not(windows))]
        let worker = {
            let _ = (
                first_block,
                cmd_rx,
                signal_path,
                timeline_clone,
                base_frame_clone,
                decoder,
                decoder_name,
            );
            return Err(WasapiFailure::UnsupportedPlatform);
        };

        self.atomics = atomics;
        self.cmd_tx = Some(cmd_tx);
        self.worker = Some(worker);
        Ok(self.state())
    }
}

impl Drop for WasapiEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn default_idle_signal_path() -> SignalPathSnapshot {
    SignalPathSnapshot {
        source_provider: "Symphonia".into(),
        source: None,
        decoder_name: "Idle".into(),
        decoded_pcm: None,
        dsp: DspStageSummary {
            policy: AudioPolicyMode::Reference,
            reference_bypass: true,
            active_effects: Vec::new(),
            gain_db: 0.0,
            software_volume_db: 0.0,
            resampling: ResampleStatus::None,
            downmix: None,
        },
        output: None,
        health: PlaybackHealthMetrics {
            underruns: 0,
            device_errors: 0,
            peak_dbfs: -120.0,
            short_term_lufs: None,
            stereo_correlation: None,
        },
        immersion: ImmersionKind::OrdinaryStereo,
        bit_perfect: BitPerfectVerdict::NotBitPerfect {
            reason: "Idle".into(),
        },
    }
}

fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.000_01 {
        -100.0
    } else if (linear - 1.0).abs() < 0.001 {
        0.0
    } else {
        20.0 * linear.log10()
    }
}

fn build_dsp_and_policy_summary(
    cfg: &PlaybackEngineConfig,
    source: &SourceFormat,
    dsp_chain: &DspChain,
    spatial_renderer: &SpatialRenderer,
    resampling: ResampleStatus,
    downmix: Option<String>,
) -> (DspStageSummary, ImmersionKind) {
    let reference = cfg.dsp.reference_bypass && spatial_renderer.mode() == SpatialStudioMode::ReferenceStereo;
    let mut effects = if reference {
        Vec::new()
    } else {
        let mut e = dsp_chain.active_effect_labels();
        if let Some(s) = spatial_renderer.active_label() {
            e.push(s.to_string());
        }
        e
    };
    effects.dedup();

    let policy = if source.native_immersive {
        AudioPolicyMode::NativeImmersive
    } else if reference {
        AudioPolicyMode::Reference
    } else {
        AudioPolicyMode::SonoraStudio
    };

    let immersion = if source.native_immersive {
        ImmersionKind::NativeImmersive
    } else if !effects.is_empty() && !reference {
        ImmersionKind::SonoraProcessed
    } else if source.channels > 2 {
        ImmersionKind::MultichannelPcm
    } else {
        ImmersionKind::OrdinaryStereo
    };

    let net_gain_db = if reference {
        0.0
    } else {
        cfg.dsp.preamp_db
            + if cfg.dsp.dynamics.normalize_enabled {
                cfg.dsp.dynamics.track_gain_db
            } else {
                0.0
            }
    };

    let summary = DspStageSummary {
        policy,
        reference_bypass: reference,
        active_effects: effects,
        gain_db: net_gain_db,
        software_volume_db: linear_to_db(perceptual_volume_gain(cfg.software_volume)),
        resampling,
        downmix,
    };
    (summary, immersion)
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn run_windows_playback_worker(
    decoder: PcmAudioDecoder,
    mut pending_first: Option<sonora_audio_core::AudioBlock>,
    source_fmt: SourceFormat,
    decoder_name: String,
    cfg: PlaybackEngineConfig,
    atomics: Arc<SharedAtomics>,
    signal_path: Arc<RwLock<SignalPathSnapshot>>,
    timeline: Arc<Mutex<VecDeque<TrackBoundaryMeta>>>,
    track_base_frame: Arc<AtomicU64>,
    cmd_rx: Receiver<WorkerCommand>,
    ready_tx: Sender<Result<(), WasapiFailure>>,
) {
    let _ = wasapi::initialize_mta();

    let Ok(caps) = crate::format_probe::probe_device_capabilities(cfg.device_id.as_deref()) else {
        let _ = ready_tx.send(Err(WasapiFailure::DeviceNotFound(
            cfg.device_id.unwrap_or_else(|| "default".into()),
        )));
        return;
    };

    let mut actual_share_mode = cfg.share_mode;
    let negotiated = match actual_share_mode {
        WasapiShareMode::Exclusive => {
            if let Some(best) = crate::format_probe::select_best_format(
                source_fmt.sample_rate_hz,
                source_fmt.bit_depth,
                source_fmt.channel_layout,
                &caps.supported_exclusive_formats,
            ) {
                best
            } else {
                // Device or driver rejects exclusive formats cleanly; fall back to Shared mixer.
                actual_share_mode = WasapiShareMode::Shared;
                shared_mix_negotiated(&caps.endpoint, &source_fmt)
            }
        }
        WasapiShareMode::Shared => shared_mix_negotiated(&caps.endpoint, &source_fmt),
    };

    let target_rate = negotiated.entry.sample_rate_hz;
    let target_channels = negotiated.entry.channels;
    atomics.output_rate_hz.store(target_rate, Ordering::Relaxed);

    let ring_samples = (target_rate as usize) * usize::from(target_channels) * 4;
    let ring = HeapRb::<f32>::new(ring_samples.max(65_536));
    let (mut prod, cons) = ring.split();

    let (rt_ready_tx, rt_ready_rx) = mpsc::channel::<Result<(u32, String), WasapiFailure>>();
    let rt_atomics = Arc::clone(&atomics);
    let rt_entry = negotiated.entry.clone();
    let rt_device_id = caps.endpoint.id.clone();

    let rt_handle = match std::thread::Builder::new()
        .name("sonora-wasapi-rt".into())
        .spawn(move || {
            run_rt_wasapi_render_loop(
                rt_device_id,
                actual_share_mode,
                rt_entry,
                cons,
                rt_atomics,
                rt_ready_tx,
            );
        }) {
        Ok(h) => h,
        Err(e) => {
            let _ = ready_tx.send(Err(WasapiFailure::Device(e.to_string())));
            return;
        }
    };

    let (buffer_frames, effective_share_mode, final_entry, final_exclusive, final_rt_handle) =
        match rt_ready_rx.recv() {
            Ok(Ok(info)) => (
                info.0,
                info.1,
                negotiated.entry,
                actual_share_mode == WasapiShareMode::Exclusive,
                rt_handle,
            ),
            Ok(Err(_)) if actual_share_mode == WasapiShareMode::Exclusive => {
                let _ = rt_handle.join();
                // Retry cleanly once in Shared mode if exclusive stream acquisition failed (e.g. device busy)
                let shared_neg = shared_mix_negotiated(&caps.endpoint, &source_fmt);
                atomics
                    .output_rate_hz
                    .store(shared_neg.entry.sample_rate_hz, Ordering::Relaxed);
                let ring2 = HeapRb::<f32>::new(
                    ((shared_neg.entry.sample_rate_hz as usize)
                        * usize::from(shared_neg.entry.channels)
                        * 4)
                        .max(65_536),
                );
                let (prod2, cons2) = ring2.split();
                prod = prod2;
                let (rt2_tx, rt2_rx) = mpsc::channel();
                let rt2_atomics = Arc::clone(&atomics);
                let dev2 = caps.endpoint.id.clone();
                let entry2 = shared_neg.entry.clone();
                let h2 = match std::thread::Builder::new()
                    .name("sonora-wasapi-rt".into())
                    .spawn(move || {
                        run_rt_wasapi_render_loop(
                            dev2,
                            WasapiShareMode::Shared,
                            entry2,
                            cons2,
                            rt2_atomics,
                            rt2_tx,
                        );
                    }) {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = ready_tx.send(Err(WasapiFailure::Device(e.to_string())));
                        return;
                    }
                };
                match rt2_rx.recv() {
                    Ok(Ok(info)) => (info.0, info.1, shared_neg.entry, false, h2),
                    Ok(Err(e)) => {
                        let _ = h2.join();
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                    Err(_) => {
                        let _ = h2.join();
                        let _ = ready_tx.send(Err(WasapiFailure::Device(
                            "WASAPI shared fallback failed".into(),
                        )));
                        return;
                    }
                }
            }
            Ok(Err(e)) => {
                let _ = rt_handle.join();
                let _ = ready_tx.send(Err(e));
                return;
            }
            Err(_) => {
                let _ = rt_handle.join();
                let _ = ready_tx.send(Err(WasapiFailure::Device(
                    "WASAPI render thread terminated during startup".into(),
                )));
                return;
            }
        };

    run_decode_feed_loop(
        decoder,
        pending_first.take(),
        source_fmt,
        decoder_name,
        cfg,
        final_entry,
        buffer_frames,
        effective_share_mode,
        final_exclusive,
        caps.endpoint.name,
        caps.endpoint.spatial.spatial_sound_enabled,
        atomics,
        signal_path,
        timeline,
        track_base_frame,
        cmd_rx,
        prod,
        ready_tx,
        final_rt_handle,
    );
}

#[allow(clippy::too_many_arguments)]
fn run_decode_feed_loop<P: Producer<Item = f32> + Observer>(
    mut decoder: PcmAudioDecoder,
    mut pending_first: Option<sonora_audio_core::AudioBlock>,
    mut source_fmt: SourceFormat,
    mut decoder_name: String,
    mut cfg: PlaybackEngineConfig,
    out_entry: SupportedFormatEntry,
    buffer_frames: u32,
    effective_share_mode: String,
    exclusive: bool,
    device_name: String,
    spatial_sound_enabled: bool,
    atomics: Arc<SharedAtomics>,
    signal_path: Arc<RwLock<SignalPathSnapshot>>,
    timeline: Arc<Mutex<VecDeque<TrackBoundaryMeta>>>,
    track_base_frame: Arc<AtomicU64>,
    cmd_rx: Receiver<WorkerCommand>,
    mut prod: P,
    ready_tx: Sender<Result<(), WasapiFailure>>,
    rt_handle: JoinHandle<()>,
) {
    let mut dsp_chain = DspChain::new(source_fmt.sample_rate_hz, source_fmt.channels);
    dsp_chain.configure(source_fmt.sample_rate_hz, source_fmt.channels, &cfg.dsp);

    let mut spatial = SpatialRenderer::new(source_fmt.sample_rate_hz, source_fmt.channels);
    spatial.configure(source_fmt.sample_rate_hz, source_fmt.channels, &cfg.spatial);

    let make_resampler = |in_hz: u32| -> (Option<PcmResampler>, ResampleStatus) {
        if out_entry.sample_rate_hz != in_hz {
            let r = PcmResampler::new(in_hz, out_entry.sample_rate_hz, out_entry.channels).ok();
            let status = match r.as_ref() {
                Some(rs) => ResampleStatus::Active {
                    from_hz: rs.input_rate(),
                    to_hz: rs.output_rate(),
                    resampler: "Rubato FFT".into(),
                },
                None => ResampleStatus::None,
            };
            (r, status)
        } else {
            (None, ResampleStatus::None)
        }
    };

    let (mut resampler, mut resample_status) = make_resampler(source_fmt.sample_rate_hz);

    let mut downmix_note = if out_entry.channels != source_fmt.channels {
        Some(format!(
            "{} -> {}",
            source_fmt.channel_layout.label(),
            out_entry.channel_layout.label()
        ))
    } else {
        None
    };

    let mut decoded_pcm = PcmFormat::float32_interleaved(
        source_fmt.sample_rate_hz,
        source_fmt.channel_layout,
    );
    let output_summary = DeviceOutputSummary {
        device_name,
        backend: "WASAPI".into(),
        share_mode: effective_share_mode,
        sample_rate_hz: out_entry.sample_rate_hz,
        bit_depth: out_entry.valid_bits as u8,
        is_float: out_entry.is_float,
        channel_layout: out_entry.channel_layout.label(),
        buffer_frames,
        buffer_ms: ((u64::from(buffer_frames) * 1000) / u64::from(out_entry.sample_rate_hz.max(1))) as u32,
        platform_spatial_active: spatial_sound_enabled && !exclusive,
    };

    let mut last_meter = MeterSnapshot {
        peak_dbfs: -120.0,
        short_term_lufs: None,
        stereo_correlation: None,
    };

    let build_snapshot = |dsp: &DspChain,
                          sp: &SpatialRenderer,
                          cfg_ref: &PlaybackEngineConfig,
                          src_f: &SourceFormat,
                          dec_n: &str,
                          dec_p: &PcmFormat,
                          rs_st: &ResampleStatus,
                          dm_note: &Option<String>,
                          meter: MeterSnapshot| {
        let (dsp_summary, immersion) = build_dsp_and_policy_summary(
            cfg_ref,
            src_f,
            dsp,
            sp,
            rs_st.clone(),
            dm_note.clone(),
        );
        let bit_perfect = SignalPathSnapshot::evaluate_bit_perfect(
            Some(src_f),
            &dsp_summary,
            Some(&output_summary),
            exclusive,
        );
        SignalPathSnapshot {
            source_provider: cfg_ref.source_provider.clone(),
            source: Some(src_f.clone()),
            decoder_name: dec_n.to_string(),
            decoded_pcm: Some(dec_p.clone()),
            dsp: dsp_summary,
            output: Some(output_summary.clone()),
            health: PlaybackHealthMetrics {
                underruns: atomics.underruns.load(Ordering::Relaxed),
                device_errors: atomics.device_errors.load(Ordering::Relaxed),
                peak_dbfs: meter.peak_dbfs,
                short_term_lufs: meter.short_term_lufs,
                stereo_correlation: meter.stereo_correlation,
            },
            immersion,
            bit_perfect,
        }
    };

    let write_live_snapshot = |snap: SignalPathSnapshot| {
        if let Ok(mut dst) = signal_path.write() {
            *dst = snap;
        }
    };

    write_live_snapshot(build_snapshot(
        &dsp_chain,
        &spatial,
        &cfg,
        &source_fmt,
        &decoder_name,
        &decoded_pcm,
        &resample_status,
        &downmix_note,
        last_meter,
    ));
    let _ = ready_tx.send(Ok(()));

    let out_ch = usize::from(out_entry.channels.max(1));
    let mut ch_buf = Vec::<f32>::with_capacity(8192);
    let mut resampled_buf = Vec::<f32>::with_capacity(8192);
    let mut queued_next: Option<Box<PreparedTrack>> = None;
    let mut frames_pushed_total: u64 = 0;
    let mut eof = false;

    while !atomics.stop_flag.load(Ordering::Relaxed) {
        let mut coalesced_seek_ms: Option<u64> = None;
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                WorkerCommand::UpdateConfig {
                    dsp: new_dsp,
                    spatial: new_spatial,
                } => {
                    cfg.dsp = new_dsp;
                    cfg.spatial = new_spatial;
                    dsp_chain.configure(
                        source_fmt.sample_rate_hz,
                        source_fmt.channels,
                        &cfg.dsp,
                    );
                    spatial.configure(
                        source_fmt.sample_rate_hz,
                        source_fmt.channels,
                        &cfg.spatial,
                    );
                    write_live_snapshot(build_snapshot(
                        &dsp_chain,
                        &spatial,
                        &cfg,
                        &source_fmt,
                        &decoder_name,
                        &decoded_pcm,
                        &resample_status,
                        &downmix_note,
                        last_meter,
                    ));
                }
                WorkerCommand::QueueNext(next) => {
                    queued_next = next;
                }
                WorkerCommand::Seek(ms) => {
                    coalesced_seek_ms = Some(ms);
                }
                WorkerCommand::Stop => {
                    atomics.stop_flag.store(true, Ordering::SeqCst);
                    break;
                }
            }
        }
        if atomics.stop_flag.load(Ordering::Relaxed) {
            break;
        }
        if let Some(ms) = coalesced_seek_ms {
            if let Ok(actual) = decoder.seek_ms(ms) {
                pending_first = None;
                eof = false;
                atomics.ended.store(false, Ordering::Relaxed);
                if resampler.is_some() {
                    let (next_r, _) = make_resampler(source_fmt.sample_rate_hz);
                    resampler = next_r;
                }
                atomics.flush_ring.store(true, Ordering::Release);
                let timeline_ms = if ms == 0 { 0 } else { actual };
                let target_frames = (timeline_ms * u64::from(out_entry.sample_rate_hz)) / 1000;
                track_base_frame.store(0, Ordering::Relaxed);
                atomics.position_frames.store(target_frames, Ordering::Relaxed);
                frames_pushed_total = target_frames;
                if let Ok(mut tl) = timeline.lock() {
                    tl.clear();
                }
            }
            atomics.seeking_ms.store(u64::MAX, Ordering::Release);
        }

        if !eof {
            let next_block = match pending_first.take() {
                Some(b) => Ok(Some(b)),
                None => decoder.next_block(),
            };
            match next_block {
                Ok(Some(mut block)) => {
                    dsp_chain.configure(
                        block.format.sample_rate_hz,
                        block.format.channels,
                        &cfg.dsp,
                    );
                    last_meter = dsp_chain.process_interleaved(&mut block.samples);
                    if cfg.spatial.mode != SpatialStudioMode::ReferenceStereo
                        && !cfg.dsp.reference_bypass
                        && !cfg.dsp.ab_bypass_matched
                        && block.format.channels == 2
                    {
                        spatial.process_interleaved(&mut block.samples);
                    }

                    let _ = adapt_channels_explicit(
                        &block.samples,
                        block.format.channel_layout,
                        out_entry.channels,
                        &mut ch_buf,
                    );

                    let final_slice: &[f32] = if let Some(ref mut r) = resampler {
                        resampled_buf.clear();
                        if r.push_interleaved(&ch_buf, &mut resampled_buf).is_ok() {
                            &resampled_buf
                        } else {
                            &ch_buf
                        }
                    } else {
                        &ch_buf
                    };

                    let mut offset = 0usize;
                    while offset < final_slice.len()
                        && !atomics.stop_flag.load(Ordering::Relaxed)
                    {
                        let pushed = prod.push_slice(&final_slice[offset..]);
                        offset += pushed;
                        frames_pushed_total += (pushed / out_ch) as u64;
                        if offset < final_slice.len() {
                            std::thread::sleep(Duration::from_millis(3));
                        }
                    }
                    // Update live snapshot ONLY when no gapless boundary is still queued ahead of RT playback
                    let has_pending_boundary = timeline.lock().map(|g| !g.is_empty()).unwrap_or(false);
                    if !has_pending_boundary {
                        write_live_snapshot(build_snapshot(
                            &dsp_chain,
                            &spatial,
                            &cfg,
                            &source_fmt,
                            &decoder_name,
                            &decoded_pcm,
                            &resample_status,
                            &downmix_note,
                            last_meter,
                        ));
                    }
                }
                Ok(None) => {
                    if let Some(ref mut r) = resampler {
                        resampled_buf.clear();
                        if r.finish(&mut resampled_buf).is_ok() && !resampled_buf.is_empty() {
                            let mut off = 0usize;
                            while off < resampled_buf.len()
                                && !atomics.stop_flag.load(Ordering::Relaxed)
                            {
                                let pushed = prod.push_slice(&resampled_buf[off..]);
                                off += pushed;
                                frames_pushed_total += (pushed / out_ch) as u64;
                                if off < resampled_buf.len() {
                                    std::thread::sleep(Duration::from_millis(3));
                                }
                            }
                        }
                    }

                    // Check if a pre-opened next track can hand off sample-accurately inside this live WASAPI stream
                    let can_gapless = queued_next.as_ref().is_some_and(|next| {
                        next.cfg.share_mode == cfg.share_mode
                            && next.cfg.device_id == cfg.device_id
                            && (!exclusive || next.source_fmt.sample_rate_hz == out_entry.sample_rate_hz)
                    });

                    if let Some(next_box) = can_gapless.then(|| queued_next.take()).flatten() {
                        let next = *next_box;
                        decoder = next.decoder;
                        pending_first = next.first_block;
                        source_fmt = next.source_fmt;
                        decoder_name = next.decoder_name;
                        cfg.track_id = next.track_id.clone();
                        cfg.source_provider = next.cfg.source_provider;
                        cfg.software_volume = atomics.volume();
                        cfg.dsp = next.cfg.dsp;
                        cfg.spatial = next.cfg.spatial;

                        let rate_changed = decoded_pcm.sample_rate_hz != source_fmt.sample_rate_hz
                            || decoded_pcm.channels != source_fmt.channels;
                        if rate_changed {
                            dsp_chain.configure(
                                source_fmt.sample_rate_hz,
                                source_fmt.channels,
                                &cfg.dsp,
                            );
                            spatial.configure(
                                source_fmt.sample_rate_hz,
                                source_fmt.channels,
                                &cfg.spatial,
                            );
                        }
                        let (next_r, next_rs_status) = make_resampler(source_fmt.sample_rate_hz);
                        resampler = next_r;
                        resample_status = next_rs_status;
                        downmix_note = if out_entry.channels != source_fmt.channels {
                            Some(format!(
                                "{} -> {}",
                                source_fmt.channel_layout.label(),
                                out_entry.channel_layout.label()
                            ))
                        } else {
                            None
                        };
                        decoded_pcm = PcmFormat::float32_interleaved(
                            source_fmt.sample_rate_hz,
                            source_fmt.channel_layout,
                        );

                        let next_snap = build_snapshot(
                            &dsp_chain,
                            &spatial,
                            &cfg,
                            &source_fmt,
                            &decoder_name,
                            &decoded_pcm,
                            &resample_status,
                            &downmix_note,
                            last_meter,
                        );
                        if let Ok(mut tl) = timeline.lock() {
                            tl.push_back(TrackBoundaryMeta {
                                start_output_frame: frames_pushed_total,
                                track_id: next.track_id,
                                duration_ms: source_fmt.duration_ms.unwrap_or(0),
                                signal_path: next_snap,
                            });
                        }
                        eof = false;
                        continue;
                    }

                    eof = true;
                }
                Err(_) => {
                    atomics.device_errors.fetch_add(1, Ordering::Relaxed);
                    atomics.ended.store(true, Ordering::Relaxed);
                    eof = true;
                }
            }
        } else {
            if prod.is_empty() && !atomics.paused.load(Ordering::Relaxed) {
                atomics.ended.store(true, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(12));
            } else {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    }

    let _ = rt_handle.join();
}

#[cfg(windows)]
fn shared_mix_negotiated(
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
fn run_rt_wasapi_render_loop<C: Consumer<Item = f32> + Observer>(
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
fn initialize_wasapi_client(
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
