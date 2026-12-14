pub mod channel_layout;
pub mod decoder;
pub mod format;
pub mod pcm;
pub mod pipeline;
pub mod resample;

pub use channel_layout::ChannelLayout;
pub use decoder::{probe_local_audio_file, DecodeFailure, LocalAudioMetadata, PcmAudioDecoder};
pub use format::{SourceCodec, SourceFormat};
pub use pcm::{AudioBlock, PcmFormat, PcmSampleFormat};
pub use pipeline::{
    AudioPolicyMode, BitPerfectVerdict, DeviceOutputSummary, DspStageSummary, ImmersionKind,
    PlaybackHealthMetrics, ResampleStatus, SignalPathSnapshot,
};
pub use resample::{PcmResampler, ResampleFailure};
pub use symphonia::core::io::MediaSource;
