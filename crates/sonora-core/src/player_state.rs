use serde::{Deserialize, Serialize};
use sonora_model::{format_duration_sec, AudioQuality, LocalTrackEntry, Track};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackStatus {
    Idle,
    Buffering,
    Playing,
    Paused,
    Ended,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum SleepTimerState {
    Off,
    UntilEpochMs {
        ends_at_ms: i64,
        started_at_ms: i64,
    },
    EndOfTrack,
}

impl Default for SleepTimerState {
    fn default() -> Self {
        Self::Off
    }
}

impl SleepTimerState {
    pub fn start_minutes(minutes: u32, now_ms: i64) -> Self {
        let total = (minutes.max(1) as i64) * 60_000;
        Self::UntilEpochMs {
            ends_at_ms: now_ms.saturating_add(total),
            started_at_ms: now_ms,
        }
    }

    pub fn add_minutes(&mut self, minutes: u32) {
        if let Self::UntilEpochMs { ends_at_ms, .. } = self {
            *ends_at_ms = ends_at_ms.saturating_add((minutes as i64) * 60_000);
        }
    }

    /// Cosine-squared fade length matching Android SleepTimer (`min(3m, total / 3)`, at least 5s).
    pub fn fade_ms_for(total_ms: i64) -> i64 {
        (total_ms / 3).min(3 * 60_000).max(5_000)
    }

    /// Cosine-squared gain multiplier (`1.0` at `fraction=0`, smoothly fading to `0.0` at `fraction=1`).
    pub fn gain_at(fraction: f32) -> f32 {
        let f = fraction.clamp(0.0, 1.0);
        let c = (f * std::f32::consts::FRAC_PI_2).cos();
        c * c
    }

    /// Returns `(remaining_ms, wind_down_fraction 0..1, gain 0..1)` when timer is timed.
    pub fn evaluate_at(&self, now_ms: i64) -> (Option<i64>, f32, f32) {
        match *self {
            Self::UntilEpochMs {
                ends_at_ms,
                started_at_ms,
            } => {
                let remaining = (ends_at_ms - now_ms).max(0);
                let total = (ends_at_ms - started_at_ms).max(1);
                let fade_ms = Self::fade_ms_for(total);
                if remaining >= fade_ms {
                    (Some(remaining), 0.0, 1.0)
                } else {
                    let frac = 1.0 - (remaining as f32 / fade_ms as f32);
                    (Some(remaining), frac.clamp(0.0, 1.0), Self::gain_at(frac))
                }
            }
            Self::EndOfTrack | Self::Off => (None, 0.0, 1.0),
        }
    }

    pub fn should_stop_now(&self, now_ms: i64) -> bool {
        matches!(*self, Self::UntilEpochMs { ends_at_ms, .. } if now_ms >= ends_at_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSessionState {
    pub status: PlaybackStatus,
    pub epoch: u64,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub active_quality: Option<AudioQuality>,
    pub last_error: Option<String>,
    pub sleep_timer: SleepTimerState,
}

impl Default for PlayerSessionState {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Idle,
            epoch: 0,
            position_ms: 0,
            duration_ms: None,
            active_quality: None,
            last_error: None,
            sleep_timer: SleepTimerState::Off,
        }
    }
}

impl PlayerSessionState {
    /// Transitions to loading/playing a fresh track epoch so stale stream results never bleed across skips.
    pub fn begin_track_transition(&mut self, epoch: u64, duration_ms: Option<u64>) {
        self.epoch = epoch;
        self.status = PlaybackStatus::Buffering;
        self.position_ms = 0;
        self.duration_ms = duration_ms;
        self.active_quality = None;
        self.last_error = None;
    }

    /// Rejects late async updates originating from a superseded track transition epoch.
    pub fn apply_stream_ready(&mut self, epoch: u64, quality: AudioQuality, duration_ms: Option<u64>) -> bool {
        if epoch != self.epoch {
            return false;
        }
        self.active_quality = Some(quality);
        if duration_ms.is_some() {
            self.duration_ms = duration_ms;
        }
        if self.status == PlaybackStatus::Buffering {
            self.status = PlaybackStatus::Playing;
        }
        true
    }

    pub fn apply_error(&mut self, epoch: u64, message: impl Into<String>) -> bool {
        if epoch != self.epoch {
            return false;
        }
        self.status = PlaybackStatus::Error;
        self.last_error = Some(message.into());
        true
    }
}

pub fn hash_local_track_id(path: &Path) -> String {
    let norm = path.to_string_lossy().to_ascii_lowercase();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in norm.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("local_{hash:016x}")
}

pub fn is_supported_audio_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "flac" | "wav" | "aiff" | "aif" | "m4a" | "mp3" | "ogg" | "opus" | "aac"
    )
}

pub fn clean_filename_stem_title(stem: &str) -> String {
    let trimmed = stem.trim();
    for sep in [" - ", ". "] {
        if let Some((left, right)) = trimmed.split_once(sep)
            && !left.is_empty()
            && left.chars().all(|c| c.is_ascii_digit())
        {
            return right.trim().to_string();
        }
    }
    trimmed.to_string()
}

/// Scans a local directory tree for lossless/lossy audio files using `sonora-audio-core`.
pub fn scan_local_folder(folder: &Path) -> Vec<LocalTrackEntry> {
    let mut stack = vec![folder.to_path_buf()];
    let mut files: Vec<PathBuf> = Vec::new();

    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if is_supported_audio_ext(&p) {
                files.push(p);
            }
        }
    }
    files.sort();

    let mut out = Vec::with_capacity(files.len());
    for file_path in files {
        let Ok(meta) = std::fs::metadata(&file_path) else {
            continue;
        };
        let size_bytes = meta.len();
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        let Ok(probed) = sonora_audio_core::probe_local_audio_file(&file_path) else {
            continue;
        };

        let stem = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Track");
        let parent_name = file_path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty());
        let grandparent_name = file_path
            .parent()
            .and_then(|p| p.parent())
            .filter(|gp| *gp != folder)
            .and_then(|gp| gp.file_name())
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty());

        let title = probed
            .title
            .unwrap_or_else(|| clean_filename_stem_title(stem));
        let artist = probed
            .artist
            .or_else(|| grandparent_name.map(ToString::to_string))
            .unwrap_or_else(|| "Local Library".to_string());
        let album = probed
            .album
            .or_else(|| parent_name.map(ToString::to_string));

        let duration_text = probed
            .duration_ms
            .map(|ms| format_duration_sec((ms / 1000) as u32));

        let id = hash_local_track_id(&file_path);
        out.push(LocalTrackEntry {
            track: Track {
                id,
                title,
                artist,
                artist_id: None,
                album_name: album,
                album_id: None,
                duration_ms: probed.duration_ms,
                duration_text,
                thumbnail_url: None,
                is_explicit: false,
                queue_source: Some("local".to_string()),
                is_video: false,
            },
            folder_path: folder.to_string_lossy().to_string(),
            file_path: file_path.to_string_lossy().to_string(),
            size_bytes,
            modified_ms,
            format_label: probed.format_label,
            mime_type: probed.mime_type,
            track_number: probed.track_number.unwrap_or(0),
            replaygain_db: probed.replaygain_db,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_timer_fades_smoothly_and_triggers_stop() {
        let mut timer = SleepTimerState::start_minutes(3, 1_000_000);
        // 3 minutes -> fade starts at 1m (60_000ms remaining)
        let (rem_early, frac_early, gain_early) = timer.evaluate_at(1_060_000);
        assert_eq!(rem_early, Some(120_000));
        assert_eq!(frac_early, 0.0);
        assert_eq!(gain_early, 1.0);

        // Halfway into the 60s wind-down (30s left) -> gain = cos^2(pi/4) = 0.5
        let (rem_mid, frac_mid, gain_mid) = timer.evaluate_at(1_150_000);
        assert_eq!(rem_mid, Some(30_000));
        assert!((frac_mid - 0.5).abs() < 1e-4);
        assert!((gain_mid - 0.5).abs() < 1e-4);
        assert!(!timer.should_stop_now(1_150_000));

        timer.add_minutes(1);
        assert!(!timer.should_stop_now(1_180_000));
        assert!(timer.should_stop_now(1_240_000));
    }

    #[test]
    fn stale_track_epoch_cannot_overwrite_active_state() {
        let mut st = PlayerSessionState::default();
        st.begin_track_transition(5, Some(200_000));
        assert!(!st.apply_error(4, "stale 403"));
        assert_eq!(st.status, PlaybackStatus::Buffering);

        let q = AudioQuality {
            source: "YouTube Music".into(),
            detail: "OPUS 160 kbps".into(),
            sample_rate_hz: 48_000,
            bit_depth: None,
            lossless: false,
        };
        assert!(st.apply_stream_ready(5, q, Some(210_000)));
        assert_eq!(st.status, PlaybackStatus::Playing);
        assert_eq!(st.duration_ms, Some(210_000));
    }

    #[test]
    fn scans_local_wav_folder_and_parses_artist_album_hierarchy() {
        let base = std::env::temp_dir().join(format!("sonora_local_scan_{}", std::process::id()));
        let album_dir = base.join("Karan Aujla").join("Making Memories");
        std::fs::create_dir_all(&album_dir).unwrap();
        let wav_path = album_dir.join("01 - Softly.wav");

        // Write a tiny valid 16-bit 44.1kHz stereo PCM WAV (44 bytes header + 4 frames)
        let mut bytes = Vec::with_capacity(60);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&52u32.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&2u16.to_le_bytes()); // Stereo
        bytes.extend_from_slice(&44100u32.to_le_bytes());
        bytes.extend_from_slice(&(44100u32 * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 16]);
        std::fs::write(&wav_path, bytes).unwrap();

        let scanned = scan_local_folder(&base);
        let _ = std::fs::remove_dir_all(&base);

        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].track.title, "Softly");
        assert_eq!(scanned[0].track.artist, "Karan Aujla");
        assert_eq!(
            scanned[0].track.album_name.as_deref(),
            Some("Making Memories")
        );
        assert_eq!(scanned[0].mime_type, "audio/wav");
    }
}
