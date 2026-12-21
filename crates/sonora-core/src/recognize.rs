use serde::{Deserialize, Serialize};

pub const MIN_RECOGNIZE_SAMPLES: usize = 16_000; // 1s at 16 kHz mono
pub const MIN_SIGNAL_RMS: f32 = 0.008;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcousticLandmark {
    pub frame_index: u32,
    pub bin_index: u16,
    pub magnitude_q8: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioFingerprint {
    pub sample_rate_hz: u32,
    pub duration_ms: u64,
    pub rms: f32,
    pub landmarks: Vec<AcousticLandmark>,
}

/// Computes signal RMS so pure silence / muted mics are rejected before network lookup.
pub fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let v = if s.is_finite() { s as f64 } else { 0.0 };
            v * v
        })
        .sum();
    (sum_sq / samples.len() as f64).sqrt() as f32
}

/// Extracts compact deterministic acoustic band-energy landmarks from mono PCM samples.
/// Returns `Err` on silence or clips shorter than 1 second at 16 kHz.
pub fn extract_fingerprint(samples: &[f32], sample_rate_hz: u32) -> Result<AudioFingerprint, String> {
    if sample_rate_hz == 0 || samples.len() < MIN_RECOGNIZE_SAMPLES {
        return Err("Clip is too short for recognition".into());
    }
    let rms = compute_rms(samples);
    if rms < MIN_SIGNAL_RMS {
        return Err("Audio level is too quiet for recognition".into());
    }

    const FRAME_SIZE: usize = 1024;
    const HOP_SIZE: usize = 512;
    const BANDS: usize = 16;

    let mut landmarks = Vec::new();
    let mut frame_idx: u32 = 0;
    let mut pos = 0usize;

    while pos + FRAME_SIZE <= samples.len() && landmarks.len() < 512 {
        let frame = &samples[pos..pos + FRAME_SIZE];
        let mut best_band = 0usize;
        let mut best_energy = 0.0f32;
        let band_len = FRAME_SIZE / BANDS;

        for b in 0..BANDS {
            let start = b * band_len;
            let energy: f32 = frame[start..start + band_len]
                .iter()
                .map(|s| if s.is_finite() { s.abs() } else { 0.0 })
                .sum();
            if energy > best_energy {
                best_energy = energy;
                best_band = b;
            }
        }

        let norm = ((best_energy / band_len as f32) * 255.0).clamp(0.0, 255.0) as u8;
        if norm >= 4 {
            landmarks.push(AcousticLandmark {
                frame_index: frame_idx,
                bin_index: best_band as u16,
                magnitude_q8: norm,
            });
        }
        pos += HOP_SIZE;
        frame_idx += 1;
    }

    let duration_ms = (samples.len() as u64).saturating_mul(1000) / u64::from(sample_rate_hz);
    Ok(AudioFingerprint {
        sample_rate_hz,
        duration_ms,
        rms,
        landmarks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_silence_and_short_clips_and_fingerprints_tone() {
        let silent = vec![0.0f32; 20_000];
        assert!(extract_fingerprint(&silent, 16_000).is_err());
        assert!(extract_fingerprint(&vec![0.2f32; 100], 16_000).is_err());

        let tone: Vec<f32> = (0..24_000)
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 16_000.0).sin() * 0.4)
            .collect();
        let fp = extract_fingerprint(&tone, 16_000).unwrap();
        assert_eq!(fp.duration_ms, 1500);
        assert!(!fp.landmarks.is_empty());
        assert!(fp.rms > 0.2);
    }
}
