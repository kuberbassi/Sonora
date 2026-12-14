use std::io::Cursor;
use std::sync::OnceLock;

use symphonia::core::audio::Channels;
use symphonia::core::codecs::audio::well_known::{
    CODEC_ID_AAC, CODEC_ID_AC3, CODEC_ID_ALAC, CODEC_ID_DCA, CODEC_ID_EAC3, CODEC_ID_FLAC,
    CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3, CODEC_ID_OPUS, CODEC_ID_PCM_F32BE,
    CODEC_ID_PCM_F32BE_PLANAR, CODEC_ID_PCM_F32LE, CODEC_ID_PCM_F32LE_PLANAR,
    CODEC_ID_PCM_F64BE, CODEC_ID_PCM_F64BE_PLANAR, CODEC_ID_PCM_F64LE,
    CODEC_ID_PCM_F64LE_PLANAR, CODEC_ID_PCM_S16BE, CODEC_ID_PCM_S16BE_PLANAR,
    CODEC_ID_PCM_S16LE, CODEC_ID_PCM_S16LE_PLANAR, CODEC_ID_PCM_S24BE,
    CODEC_ID_PCM_S24BE_PLANAR, CODEC_ID_PCM_S24LE, CODEC_ID_PCM_S24LE_PLANAR,
    CODEC_ID_PCM_S32BE, CODEC_ID_PCM_S32BE_PLANAR, CODEC_ID_PCM_S32LE,
    CODEC_ID_PCM_S32LE_PLANAR, CODEC_ID_PCM_S8, CODEC_ID_PCM_S8_PLANAR,
    CODEC_ID_PCM_U16BE, CODEC_ID_PCM_U16BE_PLANAR, CODEC_ID_PCM_U16LE,
    CODEC_ID_PCM_U16LE_PLANAR, CODEC_ID_PCM_U24BE, CODEC_ID_PCM_U24BE_PLANAR,
    CODEC_ID_PCM_U24LE, CODEC_ID_PCM_U24LE_PLANAR, CODEC_ID_PCM_U32BE,
    CODEC_ID_PCM_U32BE_PLANAR, CODEC_ID_PCM_U32LE, CODEC_ID_PCM_U32LE_PLANAR,
    CODEC_ID_PCM_U8, CODEC_ID_PCM_U8_PLANAR, CODEC_ID_TRUEHD, CODEC_ID_VORBIS,
    profiles::{
        CODEC_PROFILE_AAC_HE, CODEC_PROFILE_AAC_HE_V2, CODEC_PROFILE_AAC_LC,
        CODEC_PROFILE_AAC_LTP, CODEC_PROFILE_AAC_MAIN, CODEC_PROFILE_AAC_SSR,
        CODEC_PROFILE_AAC_USAC,
    },
};
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::codecs::{CodecParameters, CodecProfile};
use symphonia::core::common::Tier;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::well_known::{
    FORMAT_ID_ADTS, FORMAT_ID_AIFF, FORMAT_ID_CAF, FORMAT_ID_FLAC, FORMAT_ID_ISOMP4,
    FORMAT_ID_MKV, FORMAT_ID_MP3, FORMAT_ID_OGG, FORMAT_ID_WAVE,
};
use symphonia::core::formats::{FormatId, FormatOptions, FormatReader, SeekMode, SeekTo, Track, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::{MetadataOptions, StandardTag};
use symphonia::core::units::{Time, TimeBase};
use symphonia_opus::OpusDecoder;
use thiserror::Error;

use crate::{AudioBlock, ChannelLayout, PcmFormat, SourceCodec, SourceFormat};

#[derive(Debug, Error)]
pub enum DecodeFailure {
    #[error("container probe failed: {0}")]
    Probe(String),
    #[error("no playable audio track found")]
    NoAudioTrack,
    #[error("unsupported audio codec: {0}")]
    UnsupportedCodec(String),
    #[error("audio decode error: {0}")]
    Decode(String),
    #[error("seek failed: {0}")]
    Seek(String),
    #[error("invalid I/O source: {0}")]
    Io(#[from] std::io::Error),
}

fn codec_registry() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut reg = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut reg);
        reg.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
        reg
    })
}

fn map_channels(ch: &Channels) -> ChannelLayout {
    match ch {
        Channels::Positioned(pos) => {
            let count = pos.bits().count_ones() as u16;
            let mask = (pos.bits() & 0xFFFF_FFFF) as u32;
            ChannelLayout::from_channels_and_mask(count, mask)
        }
        other => ChannelLayout::from_channel_count(other.count() as u16),
    }
}

fn map_container_name(id: FormatId, short_name: &str) -> String {
    match id {
        FORMAT_ID_WAVE => "WAV".into(),
        FORMAT_ID_AIFF => "AIFF".into(),
        FORMAT_ID_FLAC => "FLAC".into(),
        FORMAT_ID_OGG => "Ogg".into(),
        FORMAT_ID_ISOMP4 => "MP4/M4A".into(),
        FORMAT_ID_MKV => "Matroska/WebM".into(),
        FORMAT_ID_MP3 => "MP3".into(),
        FORMAT_ID_ADTS => "ADTS".into(),
        FORMAT_ID_CAF => "CAF".into(),
        _ => short_name.to_uppercase(),
    }
}

fn map_codec(params: &AudioCodecParameters, format_id: FormatId) -> (SourceCodec, Option<u8>, Option<String>) {
    let profile_str = params.profile.map(|p| map_profile(p));
    let id = params.codec;
    let source_codec = match id {
        CODEC_ID_FLAC => SourceCodec::Flac,
        CODEC_ID_ALAC => SourceCodec::Alac,
        CODEC_ID_AAC => SourceCodec::AacLc,
        CODEC_ID_OPUS => SourceCodec::Opus,
        CODEC_ID_MP1 | CODEC_ID_MP2 | CODEC_ID_MP3 => SourceCodec::Mp3,
        CODEC_ID_VORBIS => SourceCodec::Vorbis,
        CODEC_ID_EAC3 => SourceCodec::Eac3,
        CODEC_ID_AC3 => SourceCodec::Ac3,
        CODEC_ID_DCA => SourceCodec::Dts,
        CODEC_ID_TRUEHD => SourceCodec::TrueHd,
        x if is_pcm_codec(x) => {
            if format_id == FORMAT_ID_AIFF {
                SourceCodec::AiffPcm
            } else {
                SourceCodec::WavPcm
            }
        }
        other => SourceCodec::Unknown(format!("Codec({other})")),
    };

    // Preserve reported encoded/container bit depth accurately. Never synthesize 32-bit
    // from internal Float32 decode buffers unless the container genuinely stores 32-bit PCM.
    let container_bits = params
        .bits_per_sample
        .or(params.bits_per_coded_sample)
        .and_then(|b| u8::try_from(b).ok())
        .filter(|&b| b > 0 && b <= 64);

    let bit_depth = if source_codec.is_lossless() || is_pcm_codec(id) {
        container_bits
    } else {
        None
    };

    (source_codec, bit_depth, profile_str)
}

fn map_profile(profile: CodecProfile) -> String {
    match profile {
        CODEC_PROFILE_AAC_MAIN => "AAC-Main".into(),
        CODEC_PROFILE_AAC_LC => "AAC-LC".into(),
        CODEC_PROFILE_AAC_SSR => "AAC-SSR".into(),
        CODEC_PROFILE_AAC_LTP => "AAC-LTP".into(),
        CODEC_PROFILE_AAC_HE => "HE-AAC".into(),
        CODEC_PROFILE_AAC_HE_V2 => "HE-AACv2".into(),
        CODEC_PROFILE_AAC_USAC => "xHE-AAC".into(),
        other => format!("Profile({other:?})"),
    }
}

fn is_pcm_codec(id: symphonia::core::codecs::audio::AudioCodecId) -> bool {
    matches!(
        id,
        CODEC_ID_PCM_S32BE
            | CODEC_ID_PCM_S32BE_PLANAR
            | CODEC_ID_PCM_S32LE
            | CODEC_ID_PCM_S32LE_PLANAR
            | CODEC_ID_PCM_S24LE
            | CODEC_ID_PCM_S24LE_PLANAR
            | CODEC_ID_PCM_S24BE
            | CODEC_ID_PCM_S24BE_PLANAR
            | CODEC_ID_PCM_S16LE
            | CODEC_ID_PCM_S16LE_PLANAR
            | CODEC_ID_PCM_S16BE
            | CODEC_ID_PCM_S16BE_PLANAR
            | CODEC_ID_PCM_S8
            | CODEC_ID_PCM_S8_PLANAR
            | CODEC_ID_PCM_U32LE
            | CODEC_ID_PCM_U32LE_PLANAR
            | CODEC_ID_PCM_U32BE
            | CODEC_ID_PCM_U32BE_PLANAR
            | CODEC_ID_PCM_U24LE
            | CODEC_ID_PCM_U24LE_PLANAR
            | CODEC_ID_PCM_U24BE
            | CODEC_ID_PCM_U24BE_PLANAR
            | CODEC_ID_PCM_U16LE
            | CODEC_ID_PCM_U16LE_PLANAR
            | CODEC_ID_PCM_U16BE
            | CODEC_ID_PCM_U16BE_PLANAR
            | CODEC_ID_PCM_U8
            | CODEC_ID_PCM_U8_PLANAR
            | CODEC_ID_PCM_F32LE
            | CODEC_ID_PCM_F32LE_PLANAR
            | CODEC_ID_PCM_F32BE
            | CODEC_ID_PCM_F32BE_PLANAR
            | CODEC_ID_PCM_F64LE
            | CODEC_ID_PCM_F64LE_PLANAR
            | CODEC_ID_PCM_F64BE
            | CODEC_ID_PCM_F64BE_PLANAR
    )
}

fn build_source_format(track: &Track, params: &AudioCodecParameters, format_id: FormatId, short_name: &str) -> SourceFormat {
    let (codec, bit_depth, profile) = map_codec(params, format_id);
    let sample_rate_hz = params.sample_rate.unwrap_or(48_000);
    let channel_layout = params
        .channels
        .as_ref()
        .map(map_channels)
        .unwrap_or(ChannelLayout::Stereo);
    let channels = channel_layout.channel_count();
    let duration_ms = track
        .time_base
        .and_then(|tb| track.duration.and_then(|dur| tb.calc_duration(dur).map(|t| t.as_millis().max(0) as u64)))
        .or_else(|| {
            track.num_frames.and_then(|frames| {
                if sample_rate_hz > 0 {
                    Some((frames * 1000) / u64::from(sample_rate_hz))
                } else {
                    None
                }
            })
        });
    let lossless = codec.is_lossless();
    let native_immersive = codec.is_native_immersive();
    SourceFormat {
        codec,
        profile,
        container: map_container_name(format_id, short_name),
        sample_rate_hz,
        bit_depth,
        channels,
        channel_layout,
        bitrate_kbps: None,
        duration_ms,
        total_frames: track.num_frames,
        lossless,
        native_immersive,
    }
}

/// Pure-Rust streaming audio decoder backed by Symphonia 0.6 + `symphonia-opus`.
/// Emits `AudioBlock` frames of interleaved Float32 PCM alongside verified `SourceFormat` metadata.
pub struct PcmAudioDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    source_format: SourceFormat,
    decoder_name: String,
    scratch: Vec<f32>,
    decoded_frames: u64,
}

impl PcmAudioDecoder {
    pub fn open(
        source: Box<dyn MediaSource>,
        extension_hint: Option<&str>,
        mime_hint: Option<&str>,
    ) -> Result<Self, DecodeFailure> {
        let mss = MediaSourceStream::new(source, MediaSourceStreamOptions::default());
        let mut hint = Hint::new();
        if let Some(ext) = extension_hint.filter(|s| !s.is_empty()) {
            hint.with_extension(ext.trim_start_matches('.'));
        }
        if let Some(mime) = mime_hint.filter(|s| !s.is_empty()) {
            hint.mime_type(mime);
        }

        let format = symphonia::default::get_probe()
            .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| DecodeFailure::Probe(e.to_string()))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or(DecodeFailure::NoAudioTrack)?
            .clone();

        let audio_params = match track.codec_params.as_ref() {
            Some(CodecParameters::Audio(p)) => p.clone(),
            _ => return Err(DecodeFailure::NoAudioTrack),
        };

        let decoder_opts = AudioDecoderOptions::default().gapless(true);
        let decoder = codec_registry()
            .make_audio_decoder(&audio_params, &decoder_opts)
            .map_err(|e| DecodeFailure::UnsupportedCodec(e.to_string()))?;

        let fmt_info = format.format_info();
        let source_format = build_source_format(
            &track,
            &audio_params,
            fmt_info.format,
            fmt_info.short_name,
        );
        let decoder_name = format!("Symphonia 0.6 ({})", source_format.codec.display_name());

        Ok(Self {
            format,
            decoder,
            track_id: track.id,
            time_base: track.time_base,
            source_format,
            decoder_name,
            scratch: Vec::with_capacity(8192),
            decoded_frames: 0,
        })
    }

    pub fn open_bytes(
        bytes: Vec<u8>,
        extension_hint: Option<&str>,
        mime_hint: Option<&str>,
    ) -> Result<Self, DecodeFailure> {
        Self::open(Box::new(Cursor::new(bytes)), extension_hint, mime_hint)
    }

    pub fn open_file(path: &std::path::Path) -> Result<Self, DecodeFailure> {
        let file = std::fs::File::open(path)?;
        let ext = path.extension().and_then(|s| s.to_str());
        Self::open(Box::new(file), ext, None)
    }

    pub fn source_format(&self) -> &SourceFormat {
        &self.source_format
    }

    pub fn decoder_name(&self) -> &str {
        &self.decoder_name
    }

    pub fn set_source_bitrate_kbps(&mut self, kbps: u32) {
        if kbps > 0 {
            self.source_format.bitrate_kbps = Some(kbps);
        }
    }

    pub fn seek_ms(&mut self, position_ms: u64) -> Result<u64, DecodeFailure> {
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::from_millis_u64(position_ms),
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| DecodeFailure::Seek(e.to_string()))?;
        self.decoder.reset();
        let actual_ms = self
            .time_base
            .and_then(|tb| tb.calc_time(seeked.actual_ts).map(|t| t.as_millis().max(0) as u64))
            .unwrap_or(position_ms);
        let sr = u64::from(self.source_format.sample_rate_hz.max(1));
        self.decoded_frames = (actual_ms * sr) / 1000;
        Ok(actual_ms)
    }

    /// Decodes the next non-empty audio packet into interleaved `f32` PCM frames.
    /// Returns `Ok(None)` cleanly on EOF.
    pub fn next_block(&mut self) -> Result<Option<AudioBlock>, DecodeFailure> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(pkt)) => pkt,
                Ok(None) => return Ok(None),
                Err(SymphoniaError::ResetRequired) => {
                    return Ok(None);
                }
                Err(err) => return Err(DecodeFailure::Decode(err.to_string())),
            };

            if packet.track_id != self.track_id {
                continue;
            }

            let audio_buf = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => continue,
                Err(err) => return Err(DecodeFailure::Decode(err.to_string())),
            };

            let frames = audio_buf.frames();
            if frames == 0 {
                continue;
            }

            let spec = audio_buf.spec().clone();
            let layout = map_channels(spec.channels());
            let rate = if spec.rate() > 0 {
                spec.rate()
            } else {
                self.source_format.sample_rate_hz
            };
            let interleaved_len = audio_buf.samples_interleaved();
            self.scratch.resize(interleaved_len, 0.0);
            audio_buf.copy_to_slice_interleaved(&mut self.scratch);

            let pts_ms = self
                .time_base
                .and_then(|tb| tb.calc_time(packet.pts).map(|t| t.as_millis().max(0) as u64))
                .unwrap_or_else(|| {
                    (self.decoded_frames * 1000) / u64::from(rate.max(1))
                });
            self.decoded_frames = self.decoded_frames.saturating_add(frames as u64);

            let pcm_fmt = PcmFormat::float32_interleaved(rate, layout);
            return Ok(Some(AudioBlock::new(
                pcm_fmt,
                self.scratch[..interleaved_len].to_vec(),
                pts_ms,
            )));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocalAudioMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub duration_ms: Option<u64>,
    pub format_label: String,
    pub mime_type: String,
    pub sample_rate_hz: u32,
    pub bit_depth: Option<u8>,
    pub lossless: bool,
    pub replaygain_db: Option<f32>,
}

fn codec_to_mime(codec: &SourceCodec, container: &str) -> String {
    match codec {
        SourceCodec::Flac => "audio/flac".into(),
        SourceCodec::Alac => "audio/mp4".into(),
        SourceCodec::AacLc => "audio/mp4".into(),
        SourceCodec::WavPcm => "audio/wav".into(),
        SourceCodec::AiffPcm => "audio/aiff".into(),
        SourceCodec::Mp3 => "audio/mpeg".into(),
        SourceCodec::Opus => {
            if container.contains("Matroska") || container.contains("WebM") {
                "audio/webm".into()
            } else {
                "audio/ogg".into()
            }
        }
        SourceCodec::Vorbis => "audio/ogg".into(),
        _ => "audio/octet-stream".into(),
    }
}

fn parse_replaygain_db(raw: &str) -> Option<f32> {
    let token = raw
        .split_whitespace()
        .next()?
        .trim_end_matches("dB")
        .trim_end_matches("db");
    token.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Pure-Rust Symphonia container + tag inspector for local lossless/lossy libraries.
/// Probes container, sample rate, bit depth, duration, and ID3/Vorbis/MP4/RIFF metadata
/// without decoding sample frames.
pub fn probe_local_audio_file(path: &std::path::Path) -> Result<LocalAudioMetadata, DecodeFailure> {
    let file = std::fs::File::open(path)?;
    let ext = path.extension().and_then(|s| s.to_str());
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(e) = ext.filter(|s| !s.is_empty()) {
        hint.with_extension(e.trim_start_matches('.'));
    }

    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| DecodeFailure::Probe(e.to_string()))?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or(DecodeFailure::NoAudioTrack)?
        .clone();
    let audio_params = match track.codec_params.as_ref() {
        Some(CodecParameters::Audio(p)) => p.clone(),
        _ => return Err(DecodeFailure::NoAudioTrack),
    };
    let fmt_info = format.format_info();
    let source_fmt = build_source_format(
        &track,
        &audio_params,
        fmt_info.format,
        fmt_info.short_name,
    );

    let mut title: Option<String> = None;
    let mut artist: Option<String> = None;
    let mut album_artist: Option<String> = None;
    let mut album: Option<String> = None;
    let mut track_number: Option<u32> = None;
    let mut replaygain_db: Option<f32> = None;

    let mut meta_log = format.metadata();
    meta_log.skip_to_latest();
    if let Some(rev) = meta_log.current() {
        let mut handle_tag = |tag: &symphonia::core::meta::Tag| {
            if let Some(std_tag) = &tag.std {
                match std_tag {
                    StandardTag::TrackTitle(v) if title.is_none() => {
                        let s = v.trim();
                        if !s.is_empty() {
                            title = Some(s.to_string());
                        }
                    }
                    StandardTag::Artist(v) if artist.is_none() => {
                        let s = v.trim();
                        if !s.is_empty() {
                            artist = Some(s.to_string());
                        }
                    }
                    StandardTag::AlbumArtist(v) if album_artist.is_none() => {
                        let s = v.trim();
                        if !s.is_empty() {
                            album_artist = Some(s.to_string());
                        }
                    }
                    StandardTag::Album(v) if album.is_none() => {
                        let s = v.trim();
                        if !s.is_empty() {
                            album = Some(s.to_string());
                        }
                    }
                    StandardTag::TrackNumber(n) if track_number.is_none() => {
                        track_number = u32::try_from(*n).ok();
                    }
                    StandardTag::ReplayGainTrackGain(v) if replaygain_db.is_none() => {
                        replaygain_db = parse_replaygain_db(v.as_str());
                    }
                    _ => {}
                }
            }
        };
        for tag in &rev.media.tags {
            handle_tag(tag);
        }
        for pt in &rev.per_track {
            for tag in &pt.metadata.tags {
                handle_tag(tag);
            }
        }
    }

    Ok(LocalAudioMetadata {
        title,
        artist: artist.or(album_artist),
        album,
        track_number,
        duration_ms: source_fmt.duration_ms,
        mime_type: codec_to_mime(&source_fmt.codec, &source_fmt.container),
        format_label: source_fmt.summary_line(),
        sample_rate_hz: source_fmt.sample_rate_hz,
        bit_depth: source_fmt.bit_depth,
        lossless: source_fmt.lossless,
        replaygain_db,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_wav_pcm16(sample_rate: u32, channels: u16, frames: usize, sine_hz: f32) -> Vec<u8> {
        let bits_per_sample: u16 = 16;
        let block_align = channels * (bits_per_sample / 8);
        let byte_rate = sample_rate * u32::from(block_align);
        let data_bytes = (frames * usize::from(block_align)) as u32;
        let riff_size = 36 + data_bytes;

        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&bits_per_sample.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());

        for i in 0..frames {
            let phase = 2.0 * std::f32::consts::PI * sine_hz * (i as f32) / (sample_rate as f32);
            let s = (phase.sin() * 0.5 * 32767.0) as i16;
            for _ in 0..channels {
                buf.extend_from_slice(&s.to_le_bytes());
            }
        }
        buf
    }

    fn build_wav_pcm24_extensible(
        sample_rate: u32,
        channels: u16,
        channel_mask: u32,
        frames: usize,
    ) -> Vec<u8> {
        let container_bits: u16 = 24;
        let valid_bits: u16 = 24;
        let block_align = channels * 3;
        let byte_rate = sample_rate * u32::from(block_align);
        let data_bytes = (frames * usize::from(block_align)) as u32;
        let riff_size = 12 + 48 + data_bytes;

        let mut buf = Vec::with_capacity(riff_size as usize + 8);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&40u32.to_le_bytes());
        buf.extend_from_slice(&0xFFFEu16.to_le_bytes());
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&container_bits.to_le_bytes());
        buf.extend_from_slice(&22u16.to_le_bytes());
        buf.extend_from_slice(&valid_bits.to_le_bytes());
        buf.extend_from_slice(&channel_mask.to_le_bytes());
        // KSDATAFORMAT_SUBTYPE_PCM GUID
        let subformat_pcm: [u8; 16] = [
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38,
            0x9B, 0x71,
        ];
        buf.extend_from_slice(&subformat_pcm);
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());

        for i in 0..frames {
            let phase = 2.0 * std::f32::consts::PI * 997.0 * (i as f32) / (sample_rate as f32);
            let s24 = (phase.sin() * 0.4 * 8_388_607.0) as i32;
            let bytes = s24.to_le_bytes();
            for ch in 0..channels {
                let scale = if ch == 3 { 0 } else { 1 };
                if scale == 0 {
                    buf.extend_from_slice(&[0, 0, 0]);
                } else {
                    buf.extend_from_slice(&bytes[..3]);
                }
            }
        }
        buf
    }

    #[test]
    fn decodes_16bit_44100_stereo_wav_with_accurate_metadata() {
        let wav = build_wav_pcm16(44_100, 2, 4410, 1000.0);
        let mut dec = PcmAudioDecoder::open_bytes(wav, Some("wav"), None).unwrap();
        let src = dec.source_format().clone();
        assert_eq!(src.codec, SourceCodec::WavPcm);
        assert_eq!(src.sample_rate_hz, 44_100);
        assert_eq!(src.bit_depth, Some(16));
        assert_eq!(src.channel_layout, ChannelLayout::Stereo);
        assert!(src.lossless);

        let mut total_frames = 0usize;
        let mut peak = 0.0f32;
        while let Some(block) = dec.next_block().unwrap() {
            total_frames += block.frames;
            for &s in &block.samples {
                peak = peak.max(s.abs());
            }
        }
        assert_eq!(total_frames, 4410);
        assert!((peak - 0.5).abs() < 0.02, "peak was {peak}");
    }

    #[test]
    fn decodes_24bit_96000_multichannel_wav_preserves_bit_depth_and_layout() {
        let wav = build_wav_pcm24_extensible(96_000, 6, 0x3F, 4800);
        let mut dec = PcmAudioDecoder::open_bytes(wav, Some("wav"), None).unwrap();
        let src = dec.source_format().clone();
        assert_eq!(src.sample_rate_hz, 96_000);
        assert_eq!(src.bit_depth, Some(24));
        assert_eq!(src.channels, 6);
        assert_eq!(src.channel_layout, ChannelLayout::Surround51);

        let mut frames = 0usize;
        while let Some(block) = dec.next_block().unwrap() {
            assert_eq!(block.format.channels, 6);
            assert_eq!(block.format.channel_layout, ChannelLayout::Surround51);
            frames += block.frames;
        }
        assert_eq!(frames, 4800);
    }

    #[test]
    fn corrupted_container_fails_gracefully_without_panic() {
        let garbage = vec![0x52, 0x49, 0x46, 0x00, 0xDE, 0xAD, 0xBE, 0xEF];
        let res = PcmAudioDecoder::open_bytes(garbage, Some("flac"), None);
        assert!(matches!(res, Err(DecodeFailure::Probe(_))));
    }

    #[test]
    fn seek_resets_and_continues_cleanly() {
        let wav = build_wav_pcm16(48_000, 2, 48_000, 440.0);
        let mut dec = PcmAudioDecoder::open_bytes(wav, Some("wav"), None).unwrap();
        let first = dec.next_block().unwrap().unwrap();
        assert!(first.frames > 0);
        let actual_ms = dec.seek_ms(500).unwrap();
        assert!(actual_ms <= 550);
        let after_seek = dec.next_block().unwrap().unwrap();
        assert!(after_seek.frames > 0);
    }

    #[test]
    fn probes_local_wav_metadata_without_full_decode() {
        let wav = build_wav_pcm24_extensible(96_000, 2, 0x03, 96_000);
        let tmp = std::env::temp_dir().join("sonora_probe_test_24_96.wav");
        std::fs::write(&tmp, wav).unwrap();
        let meta = probe_local_audio_file(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(meta.sample_rate_hz, 96_000);
        assert_eq!(meta.bit_depth, Some(24));
        assert!(meta.lossless);
        assert_eq!(meta.mime_type, "audio/wav");
        assert!(meta.duration_ms.unwrap_or(0) >= 900);
        assert!(meta.format_label.contains("24-bit"));
        assert!(meta.format_label.contains("96 kHz"));
    }
}
