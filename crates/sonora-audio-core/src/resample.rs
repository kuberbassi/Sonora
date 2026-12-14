use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ResampleFailure {
    #[error("invalid sample rate: {0} -> {1}")]
    InvalidRate(u32, u32),
    #[error("rubato construction failed: {0}")]
    Init(String),
    #[error("rubato processing failed: {0}")]
    Process(String),
}

/// Explicit high-precision synchronous FFT resampler built on `rubato::Fft`.
/// Instantiated only when the output device rejects the source's native rate.
pub struct PcmResampler {
    from_hz: u32,
    to_hz: u32,
    channels: usize,
    resampler: Fft<f32>,
    in_chunk_frames: usize,
    in_scratch: Vec<f32>,
    out_scratch: Vec<f32>,
    pending_in: Vec<f32>,
}

impl PcmResampler {
    pub fn new(from_hz: u32, to_hz: u32, channels: u16) -> Result<Self, ResampleFailure> {
        if from_hz == 0 || to_hz == 0 {
            return Err(ResampleFailure::InvalidRate(from_hz, to_hz));
        }
        let ch = channels.max(1) as usize;
        let resampler = Fft::<f32>::new(
            from_hz as usize,
            to_hz as usize,
            1024,
            ch,
            FixedSync::Input,
        )
        .map_err(|e| ResampleFailure::Init(e.to_string()))?;

        let in_chunk_frames = resampler.input_frames_max();
        let out_chunk_frames = resampler.output_frames_max();
        Ok(Self {
            from_hz,
            to_hz,
            channels: ch,
            resampler,
            in_chunk_frames,
            in_scratch: vec![0.0; in_chunk_frames * ch],
            out_scratch: vec![0.0; out_chunk_frames * ch],
            pending_in: Vec::with_capacity(in_chunk_frames * ch * 2),
        })
    }

    pub fn ratio(&self) -> f64 {
        self.to_hz as f64 / self.from_hz as f64
    }

    pub fn input_rate(&self) -> u32 {
        self.from_hz
    }

    pub fn output_rate(&self) -> u32 {
        self.to_hz
    }

    /// Processes interleaved `f32` samples through `rubato::Fft` with zero allocations inside the inner chunk loop.
    pub fn push_interleaved(&mut self, interleaved: &[f32], out: &mut Vec<f32>) -> Result<(), ResampleFailure> {
        self.pending_in.extend_from_slice(interleaved);
        let ch = self.channels;
        loop {
            let needed_frames = self.resampler.input_frames_next();
            let needed_samples = needed_frames * ch;
            if self.pending_in.len() < needed_samples {
                break;
            }
            if self.in_scratch.len() < needed_samples {
                self.in_scratch.resize(needed_samples, 0.0);
            }
            self.in_scratch[..needed_samples].copy_from_slice(&self.pending_in[..needed_samples]);
            self.pending_in.drain(..needed_samples);

            let out_max_frames = self.resampler.output_frames_max();
            if self.out_scratch.len() < out_max_frames * ch {
                self.out_scratch.resize(out_max_frames * ch, 0.0);
            }

            let in_adapter = InterleavedSlice::new(&self.in_scratch[..needed_samples], ch, needed_frames)
                .map_err(|e| ResampleFailure::Process(e.to_string()))?;
            let out_cap_frames = self.out_scratch.len() / ch;
            let mut out_adapter =
                InterleavedSlice::new_mut(&mut self.out_scratch, ch, out_cap_frames)
                    .map_err(|e| ResampleFailure::Process(e.to_string()))?;

            let (_consumed, written) = self
                .resampler
                .process_into_buffer(&in_adapter, &mut out_adapter, None)
                .map_err(|e| ResampleFailure::Process(e.to_string()))?;

            out.extend_from_slice(&self.out_scratch[..written * ch]);
        }
        Ok(())
    }

    /// Flushes any remaining frames at EOF, padding the final chunk with zeros cleanly.
    pub fn finish(&mut self, out: &mut Vec<f32>) -> Result<(), ResampleFailure> {
        let ch = self.channels;
        if !self.pending_in.is_empty() {
            let remaining_frames = self.pending_in.len() / ch;
            let needed_frames = self.resampler.input_frames_next();
            let needed_samples = needed_frames * ch;
            self.in_scratch.fill(0.0);
            let copy_len = self.pending_in.len().min(needed_samples);
            self.in_scratch[..copy_len].copy_from_slice(&self.pending_in[..copy_len]);
            self.pending_in.clear();

            let indexing = rubato::Indexing {
                input_offset: 0,
                output_offset: 0,
                partial_len: Some(remaining_frames),
                active_channels_mask: None,
            };
            let in_adapter = InterleavedSlice::new(&self.in_scratch[..needed_samples], ch, needed_frames)
                .map_err(|e| ResampleFailure::Process(e.to_string()))?;
            let out_cap_frames = self.out_scratch.len() / ch;
            let mut out_adapter =
                InterleavedSlice::new_mut(&mut self.out_scratch, ch, out_cap_frames)
                    .map_err(|e| ResampleFailure::Process(e.to_string()))?;

            let (_consumed, written) = self
                .resampler
                .process_into_buffer(&in_adapter, &mut out_adapter, Some(&indexing))
                .map_err(|e| ResampleFailure::Process(e.to_string()))?;
            let expected_out = ((remaining_frames as f64) * self.ratio()).round() as usize;
            let take_frames = written.min(expected_out);
            out.extend_from_slice(&self.out_scratch[..take_frames * ch]);
        }
        self.resampler.reset();
        Ok(())
    }

    pub fn chunk_frames(&self) -> usize {
        self.in_chunk_frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_sine_interleaved(rate: u32, channels: u16, frames: usize, freq_hz: f32) -> Vec<f32> {
        let ch = channels as usize;
        let mut out = vec![0.0; frames * ch];
        for i in 0..frames {
            let phase = 2.0 * std::f32::consts::PI * freq_hz * (i as f32) / (rate as f32);
            let sample = phase.sin() * 0.5;
            for c in 0..ch {
                out[i * ch + c] = sample;
            }
        }
        out
    }

    fn verify_resample_pair(from_hz: u32, to_hz: u32, channels: u16, freq_hz: f32) {
        let mut r = PcmResampler::new(from_hz, to_hz, channels).unwrap();
        let in_frames = (from_hz as usize) / 2;
        let input = synth_sine_interleaved(from_hz, channels, in_frames, freq_hz);
        let mut output = Vec::new();
        r.push_interleaved(&input, &mut output).unwrap();
        r.finish(&mut output).unwrap();

        let ch = channels as usize;
        let out_frames = output.len() / ch;
        let expected_frames = ((in_frames as f64) * (to_hz as f64 / from_hz as f64)).round() as usize;
        assert!(
            out_frames.abs_diff(expected_frames) <= 2048,
            "unexpected frame count {out_frames} vs expected ~{expected_frames} for {from_hz}->{to_hz}"
        );

        // Verify steady-state RMS amplitude (0.5 / sqrt(2) ~= 0.3535) after filter settle window.
        let skip = out_frames / 4;
        let end = (out_frames * 3) / 4;
        let mut sum_sq = 0.0f64;
        let mut count = 0usize;
        for f in skip..end {
            let v = f64::from(output[f * ch]);
            sum_sq += v * v;
            count += 1;
        }
        let rms = (sum_sq / count as f64).sqrt();
        assert!(
            (rms - 0.3535).abs() < 0.03,
            "RMS {rms:.4} drifted out of tolerance for {from_hz} -> {to_hz} ({ch}ch)"
        );
    }

    #[test]
    fn resamples_standard_audiophile_ratios_accurately() {
        verify_resample_pair(44_100, 48_000, 2, 1000.0);
        verify_resample_pair(48_000, 96_000, 2, 1000.0);
        verify_resample_pair(96_000, 44_100, 6, 1000.0);
        verify_resample_pair(192_000, 48_000, 2, 1000.0);
    }
}
