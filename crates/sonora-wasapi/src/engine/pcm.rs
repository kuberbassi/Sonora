use super::*;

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
