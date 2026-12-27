mod media;
mod playlists;
mod subsonic;
mod sync_backup;
pub use self::subsonic::*;

use crate::downloads::{
    build_range_plan, download_url_ranged, is_youtube_id, plays_downloaded_file,
    smart_download_selection, weave_mix_starts, ByteRange, DownloadState, DownloadedPlayback,
    ManagedDownloadEntry, ADDON_RANGED_CHUNK_BYTES, LOSSY_CDN_CHUNK_BYTES,
};
use crate::player_state::{
    scan_local_folder, PlaybackStatus, PlayerSessionState, SleepTimerState,
};
use crate::preload::{
    plan_for_queue_tracks, AudioBudget, OriginStats, PreloadHistory, QueuePreloadPlan,
    ReadiedSongs,
};
use crate::queue::{
    PersistedQueueState, PlaybackQueueEngine, QueueSnapshot, QueuedTrack, ShuffleMode,
    StepPreviousOutcome,
};
use serde::{Deserialize, Serialize};
use sonora_config::{AppConfig, ConfigError};
use sonora_db::{DbError, PlayEntry, PlaylistFolder, PlaylistSummary, SonoraDb, SpotifySyncLink};
use sonora_dsp::{
    autoeq_profile_url, parse_autoeq_index, parse_autoeq_parametric, search_autoeq_index,
    AutoEqEntry, AutoEqProfile, AUTOEQ_INDEX_MAX_AGE_MS, AUTOEQ_RAW_BASE,
};
use sonora_mix::{
    automix_plan, AutomixOptions, Ending, MixPlan, Opening, SongTraitStore, SongTraits,
};
use sonora_model::{
    parse_duration_ms, format_duration_sec, ArtistReleaseAlert, AudiobookItem, AudiobookPage,
    CommentPage, CommentThread, DownloadedTrack, FollowedArtist, LocalFolderEntry,
    LocalTrackEntry, LyricsBundle, PodcastShow, PodcastShowPage, RepeatMode, ReplayStats,
    ResolvedStream, SearchBundle, SubsonicAlbum, SubsonicArtist, SubsonicPlaylist,
    SubsonicSearchResults, SubsonicServerConfig, Track,
};
use sonora_ytm::audiobooks::chapter_stream_url;
use sonora_ytm::reco::{
    artist_key, blend_radios, build_daily_mixes, distinct_song_identities, sequence_up_next,
    GeneratedMix, ListenerTasteProfile, PlaySignal, SessionContext, TasteModelState,
};
use sonora_ytm::subsonic::{resolve_cover_url as subsonic_cover_url, stream_url as subsonic_track_stream_url};
use sonora_ytm::{BrowsePage, YtmClient, YtmError};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use thiserror::Error;
use tokio::sync::RwLock;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("config error: {0}")]
    Config(#[from] ConfigError),
    #[error("database error: {0}")]
    Db(#[from] DbError),
    #[error("youtube music error: {0}")]
    Ytm(#[from] YtmError),
    #[error("connect error: {0}")]
    Connect(#[from] crate::connect::ConnectError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("internal lock poisoned")]
    LockPoisoned,
    #[error("{0}")]
    InvalidInput(String),
}

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreSnapshot {
    pub player: PlayerSessionState,
    pub queue: QueueSnapshot,
    pub config: AppConfig,
    pub ytm_signed_in: bool,
    pub spotify_connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeRecommendationsBundle {
    pub daily_mixes: Vec<GeneratedMix>,
    pub taste_picks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalLibraryBundle {
    pub folders: Vec<LocalFolderEntry>,
    pub tracks: Vec<LocalTrackEntry>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// First 4 lowercase hex digits of SHA-256(`video_id`) for privacy-preserving SponsorBlock queries.
pub fn sponsorblock_hash_prefix(video_id: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, video_id.as_bytes());
    let b = digest.as_ref();
    format!("{:02x}{:02x}", b[0], b[1])
}

/// Platform-neutral core service powering both Windows Desktop and Android.
pub struct SonoraCore {
    pub data_dir: PathBuf,
    pub config_path: PathBuf,
    pub db: Mutex<SonoraDb>,
    session_cookie: Mutex<Option<Option<String>>>,
    session_spotify: Mutex<Option<Option<String>>>,
    session_subsonic: Mutex<Option<Option<SubsonicServerConfig>>>,
    pub config: RwLock<AppConfig>,
    pub ytm: Arc<YtmClient>,
    pub queue: Mutex<PlaybackQueueEngine>,
    pub player: Mutex<PlayerSessionState>,
    pub taste_session: Mutex<SessionContext>,
    pub taste_state: Mutex<TasteModelState>,
    pub trait_store: Mutex<SongTraitStore>,
    pub origin_stats: Mutex<OriginStats>,
    pub preload_budget: Mutex<AudioBudget>,
    pub readied_songs: Mutex<ReadiedSongs>,
    pub connect_guards: Mutex<HashMap<String, crate::connect_session::ConnectReplayGuard>>,
}

impl SonoraCore {
    pub fn open(data_dir: &Path) -> CoreResult<Self> {
        std::fs::create_dir_all(data_dir)?;
        let config_path = data_dir.join("config.json");
        let cfg = AppConfig::load_or_default(&config_path)?;
        let db = SonoraDb::open(&data_dir.join("library.db"))?;
        let taste_state = Self::load_taste_state(&db);
        let mut trait_store = SongTraitStore::new();
        let _ = trait_store.load_from_path(&data_dir.join("song_traits.tsv"), now_ms());
        let ytm = YtmClient::new(None)?;
        ytm.set_country_code(&cfg.country_code);

        let mut queue_engine = PlaybackQueueEngine::default();
        let mut player_state = PlayerSessionState::default();
        if let Some(persisted) = Self::load_persisted_queue(&db) {
            let pos_ms = persisted.position_ms;
            queue_engine.restore_persisted(persisted);
            if let Some(cur) = queue_engine.current_track() {
                player_state.status = PlaybackStatus::Paused;
                player_state.epoch = queue_engine.epoch();
                player_state.position_ms = pos_ms;
                player_state.duration_ms = cur.duration_ms;
            }
        }

        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            config_path,
            db: Mutex::new(db),
            session_cookie: Mutex::new(if cfg!(target_os = "android") { Some(None) } else { None }),
            session_spotify: Mutex::new(if cfg!(target_os = "android") { Some(None) } else { None }),
            session_subsonic: Mutex::new(if cfg!(target_os = "android") { Some(None) } else { None }),
            config: RwLock::new(cfg),
            ytm: Arc::new(ytm),
            queue: Mutex::new(queue_engine),
            player: Mutex::new(player_state),
            taste_session: Mutex::new(SessionContext::default()),
            taste_state: Mutex::new(taste_state),
            trait_store: Mutex::new(trait_store),
            origin_stats: Mutex::new(OriginStats::default()),
            preload_budget: Mutex::new(AudioBudget::default()),
            readied_songs: Mutex::new(ReadiedSongs::default()),
            connect_guards: Mutex::new(HashMap::new()),
        })
    }

    fn load_persisted_queue(db: &SonoraDb) -> Option<PersistedQueueState> {
        db.get_setting("playback_queue_v1")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    fn persist_queue_state(&self) {
        let pos_ms = self.player.lock().ok().map(|p| p.position_ms).unwrap_or(0);
        let persisted = self
            .queue
            .lock()
            .ok()
            .map(|q| q.export_persisted(pos_ms));
        if let Some(state) = persisted
            && let Ok(raw) = serde_json::to_string(&state)
            && let Ok(db) = self.db.lock()
        {
            let _ = db.set_setting("playback_queue_v1", &raw);
        }
    }

    pub fn load_taste_state(db: &SonoraDb) -> TasteModelState {
        db.get_setting("taste_model_v1")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_taste_state(db: &SonoraDb, model: &TasteModelState) {
        if let Ok(raw) = serde_json::to_string(model) {
            let _ = db.set_setting("taste_model_v1", &raw);
        }
    }

    pub fn snapshot(&self) -> CoreResult<CoreSnapshot> {
        let config = self.config.blocking_read().clone();
        self.snapshot_with_config(config)
    }

    pub async fn snapshot_async(&self) -> CoreResult<CoreSnapshot> {
        let config = self.config.read().await.clone();
        self.snapshot_with_config(config)
    }

    fn snapshot_with_config(&self, config: AppConfig) -> CoreResult<CoreSnapshot> {
        let queue = self
            .queue
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .snapshot();
        let player = self
            .player
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .clone();
        let ytm_signed_in = self.ytm_cookie()?.is_some_and(|s| !s.trim().is_empty());
        let spotify_connected = self.spotify_sp_dc()?.is_some_and(|s| !s.trim().is_empty());
        Ok(CoreSnapshot {
            player,
            queue,
            config,
            ytm_signed_in,
            spotify_connected,
        })
    }

    pub async fn get_config(&self) -> AppConfig {
        self.config.read().await.clone()
    }

    pub async fn save_config(&self, next: AppConfig) -> CoreResult<AppConfig> {
        next.save(&self.config_path)?;
        self.ytm.set_country_code(&next.country_code);
        *self.config.write().await = next.clone();
        Ok(next)
    }

    // ---- Queue & Sleep Timer -------------------------------------------------------------

    pub fn player_state(&self) -> CoreResult<PlayerSessionState> {
        let p = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(p.clone())
    }

    pub fn play_tracks(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        origin_playlist_id: Option<String>,
        smart_available: bool,
    ) -> CoreResult<(Option<Track>, QueueSnapshot)> {
        let (active, snap, _) = self.play_tracks_with_options(
            tracks,
            start_index,
            origin_playlist_id,
            smart_available,
            false,
            false,
            0,
        )?;
        Ok((active, snap))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_tracks_with_options(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        origin_playlist_id: Option<String>,
        smart_available: bool,
        preserve_shuffle: bool,
        start_shuffled: bool,
        seed: u64,
    ) -> CoreResult<(Option<Track>, QueueSnapshot, PlayerSessionState)> {
        let (profile, traits_map) = if preserve_shuffle || start_shuffled {
            (self.build_profile_from_db().ok(), Some(self.snapshot_traits_map()))
        } else {
            (None, None)
        };
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let active = q.replace_with_list_options(
            tracks,
            start_index,
            origin_playlist_id,
            smart_available,
            preserve_shuffle,
            start_shuffled,
            seed,
            profile.as_ref(),
            traits_map.as_ref(),
        );
        let snap = q.snapshot();
        drop(q);

        let player_snap = {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            if let Some(ref tr) = active {
                player.begin_track_transition(snap.epoch, tr.duration_ms);
            } else {
                player.status = PlaybackStatus::Idle;
                player.position_ms = 0;
            }
            player.clone()
        };
        self.persist_queue_state();
        Ok((active, snap, player_snap))
    }

    pub fn enqueue_next(&self, tracks: Vec<Track>) -> CoreResult<QueueSnapshot> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let started = q.enqueue_next(tracks);
        let snap = q.snapshot();
        drop(q);
        if let Some(tr) = started {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            player.begin_track_transition(snap.epoch, tr.duration_ms);
        }
        self.persist_queue_state();
        Ok(snap)
    }

    pub fn enqueue_last(&self, tracks: Vec<Track>) -> CoreResult<QueueSnapshot> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let started = q.enqueue_last(tracks);
        let snap = q.snapshot();
        drop(q);
        if let Some(tr) = started {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            player.begin_track_transition(snap.epoch, tr.duration_ms);
        }
        self.persist_queue_state();
        Ok(snap)
    }

    pub fn append_autoplay(&self, tracks: Vec<Track>, seed: u64) -> CoreResult<(usize, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let added = q.append_autoplay(tracks, seed);
        let snap = q.snapshot();
        drop(q);
        if added > 0 {
            self.persist_queue_state();
        }
        Ok((added, snap))
    }

    pub fn replace_upcoming(&self, tracks: Vec<Track>) -> CoreResult<QueueSnapshot> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        q.replace_upcoming(tracks);
        let snap = q.snapshot();
        drop(q);
        self.persist_queue_state();
        Ok(snap)
    }

    pub fn patch_queue_tracks(
        &self,
        patches: HashMap<String, (Option<u64>, Option<String>)>,
    ) -> CoreResult<QueueSnapshot> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let changed = q.patch_tracks(&patches);
        let snap = q.snapshot();
        drop(q);
        if changed {
            self.persist_queue_state();
        }
        Ok(snap)
    }

    pub fn next_track(&self, auto_advance: bool) -> CoreResult<(Option<Track>, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let next = q.step_next(auto_advance);
        let snap = q.snapshot();
        drop(q);

        {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            if let Some(ref tr) = next {
                player.begin_track_transition(snap.epoch, tr.duration_ms);
            } else if auto_advance {
                player.status = PlaybackStatus::Ended;
            }
        }
        self.persist_queue_state();
        Ok((next, snap))
    }

    pub fn previous_track(
        &self,
        position_ms: u64,
    ) -> CoreResult<(StepPreviousOutcome, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let outcome = q.step_previous(position_ms);
        let snap = q.snapshot();
        drop(q);

        {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            match &outcome {
                StepPreviousOutcome::RestartCurrent(_) => {
                    player.epoch = snap.epoch;
                    player.position_ms = 0;
                    player.last_error = None;
                    if matches!(player.status, PlaybackStatus::Idle | PlaybackStatus::Ended) {
                        player.status = PlaybackStatus::Buffering;
                    }
                }
                StepPreviousOutcome::Switched(_, tr) => {
                    player.begin_track_transition(snap.epoch, tr.duration_ms);
                }
                StepPreviousOutcome::Empty => {}
            }
        }
        self.persist_queue_state();
        Ok((outcome, snap))
    }

    pub fn cycle_repeat(&self) -> CoreResult<(RepeatMode, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let mode = q.cycle_repeat();
        let snap = q.snapshot();
        drop(q);
        self.persist_queue_state();
        Ok((mode, snap))
    }

    pub fn set_repeat(&self, repeat: RepeatMode) -> CoreResult<(RepeatMode, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        q.set_repeat(repeat);
        let snap = q.snapshot();
        drop(q);
        self.persist_queue_state();
        Ok((repeat, snap))
    }

    pub fn toggle_shuffle(&self, seed: u64) -> CoreResult<(ShuffleMode, QueueSnapshot)> {
        let profile = self.build_profile_from_db().ok();
        let traits_map = self.snapshot_traits_map();
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let mode = q.toggle_shuffle_with_traits(seed, profile.as_ref(), Some(&traits_map));
        let snap = q.snapshot();
        drop(q);
        self.persist_queue_state();
        Ok((mode, snap))
    }

    pub fn set_shuffle_mode(
        &self,
        target: ShuffleMode,
        seed: u64,
    ) -> CoreResult<(ShuffleMode, QueueSnapshot)> {
        let profile = self.build_profile_from_db().ok();
        let traits_map = self.snapshot_traits_map();
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        q.set_shuffle_mode_with_traits(target, seed, profile.as_ref(), Some(&traits_map));
        let mode = q.shuffle_mode();
        let snap = q.snapshot();
        drop(q);
        self.persist_queue_state();
        Ok((mode, snap))
    }

    fn snapshot_traits_map(&self) -> HashMap<String, SongTraits> {
        let now = now_ms();
        self.trait_store
            .lock()
            .ok()
            .map(|store| {
                store
                    .snapshot(now)
                    .into_iter()
                    .map(|(id, traits, _)| (id, traits))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn remove_queue_item(&self, index: usize) -> CoreResult<(Option<Option<Track>>, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let changed = q.remove_at(index);
        let snap = q.snapshot();
        drop(q);
        if let Some(ref active) = changed {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            if let Some(tr) = active {
                player.begin_track_transition(snap.epoch, tr.duration_ms);
            } else {
                player.status = PlaybackStatus::Idle;
                player.position_ms = 0;
            }
        }
        self.persist_queue_state();
        Ok((changed, snap))
    }

    pub fn move_queue_item(&self, from: usize, to: usize) -> CoreResult<(bool, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let moved = q.move_item(from, to);
        let snap = q.snapshot();
        drop(q);
        if moved {
            self.persist_queue_state();
        }
        Ok((moved, snap))
    }

    pub fn clear_upcoming(&self) -> CoreResult<(usize, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let count = q.clear_upcoming();
        let snap = q.snapshot();
        drop(q);
        if count > 0 {
            self.persist_queue_state();
        }
        Ok((count, snap))
    }

    pub fn jump_to_index(&self, index: usize) -> CoreResult<(Option<Track>, QueueSnapshot)> {
        let mut q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let tr = q.jump_to(index);
        let snap = q.snapshot();
        drop(q);
        if let Some(ref track) = tr {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            player.begin_track_transition(snap.epoch, track.duration_ms);
        }
        self.persist_queue_state();
        Ok((tr, snap))
    }

    pub fn set_sleep_timer(&self, state: SleepTimerState) -> CoreResult<SleepTimerState> {
        let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
        player.sleep_timer = state.clone();
        Ok(state)
    }

    pub fn set_playback_status(
        &self,
        status: PlaybackStatus,
        position_ms: Option<u64>,
    ) -> CoreResult<PlayerSessionState> {
        let out = {
            let mut player = self.player.lock().map_err(|_| CoreError::LockPoisoned)?;
            player.status = status;
            if let Some(pos) = position_ms {
                player.position_ms = pos;
            }
            player.clone()
        };
        if matches!(
            status,
            PlaybackStatus::Paused | PlaybackStatus::Idle | PlaybackStatus::Ended
        ) {
            self.persist_queue_state();
        }
        Ok(out)
    }

    // ---- Recommendations & Profile -------------------------------------------------------

    pub fn build_profile_from_db(&self) -> CoreResult<ListenerTasteProfile> {
        let (history_entries, liked_tracks, liked_ids) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (
                db.list_play_history(600)?,
                db.list_liked()?,
                db.liked_ids()?,
            )
        };
        let signals: Vec<PlaySignal<'_>> = history_entries
            .iter()
            .map(|p| PlaySignal {
                track: &p.track,
                played_at_ms: p.played_at_ms,
                heard_ms: p.heard_ms,
            })
            .collect();
        Ok(ListenerTasteProfile::build(
            &signals,
            &liked_tracks,
            &liked_ids,
            now_ms(),
        ))
    }

    pub fn build_profile_snapshot(
        &self,
        history_entries: &[PlayEntry],
        liked_tracks: &[Track],
        liked_ids: &HashSet<String>,
    ) -> (ListenerTasteProfile, SessionContext, TasteModelState) {
        let signals: Vec<PlaySignal<'_>> = history_entries
            .iter()
            .map(|p| PlaySignal {
                track: &p.track,
                played_at_ms: p.played_at_ms,
                heard_ms: p.heard_ms,
            })
            .collect();
        let profile = ListenerTasteProfile::build(&signals, liked_tracks, liked_ids, now_ms());
        let sess = self
            .taste_session
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_default();
        let model = self
            .taste_state
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_default();
        (profile, sess, model)
    }

    pub fn record_listen_outcome(
        &self,
        track: &Track,
        heard_ms: i64,
        length_ms: Option<i64>,
        from_autoplay: bool,
        upcoming_autoplay: Vec<Track>,
        played_at_ms: Option<i64>,
    ) -> CoreResult<Option<Vec<Track>>> {
        if heard_ms < 1_000 {
            return Ok(None);
        }
        let dur = length_ms.filter(|&d| d > 0).or_else(|| {
            track
                .duration_ms
                .or_else(|| track.duration_text.as_deref().and_then(parse_duration_ms))
                .map(|d| d as i64)
        });
        let skipped = heard_ms < 30_000;
        let played_through = match dur {
            Some(len) if len > 0 => heard_ms >= (len * 6 / 10).min(120_000),
            _ => !skipped && heard_ms >= 60_000,
        };

        let (history_entries, liked_tracks, liked_ids) = {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            if let Some(at) = played_at_ms {
                db.record_play(track, at, Some(heard_ms))?;
            } else {
                db.update_latest_play_heard(&track.id, heard_ms)?;
            }
            (
                db.list_play_history(600).unwrap_or_default(),
                db.list_liked().unwrap_or_default(),
                db.liked_ids().unwrap_or_default(),
            )
        };

        let signals: Vec<PlaySignal<'_>> = history_entries
            .iter()
            .map(|p| PlaySignal {
                track: &p.track,
                played_at_ms: p.played_at_ms,
                heard_ms: p.heard_ms,
            })
            .collect();
        let profile = ListenerTasteProfile::build(&signals, &liked_tracks, &liked_ids, now_ms());
        let familiar = profile.knows_artist(&track.artist);

        if let Ok(mut sess) = self.taste_session.lock() {
            let ak = artist_key(&track.artist);
            if skipped {
                sess.skipped_ids.insert(track.id.clone());
                if !ak.is_empty() {
                    *sess.skipped_artists.entry(ak).or_insert(0) += 1;
                }
                if from_autoplay {
                    sess.autoplay_skip_streak = sess.autoplay_skip_streak.saturating_add(1);
                }
            } else if played_through {
                sess.autoplay_skip_streak = 0;
                if !ak.is_empty() {
                    sess.played_through_artists.insert(ak);
                }
                sess.played_through_tracks.retain(|t| t.id != track.id);
                sess.played_through_tracks.insert(0, track.clone());
                if sess.played_through_tracks.len() > 16 {
                    sess.played_through_tracks.truncate(16);
                }
            }
        }

        if skipped || played_through {
            let sess_snap = self
                .taste_session
                .lock()
                .ok()
                .map(|s| s.clone())
                .unwrap_or_default();
            if let Ok(mut model) = self.taste_state.lock() {
                let step = if from_autoplay { 1.0 } else { 0.4 };
                profile.learn(&mut model, track, played_through, &sess_snap, 0.5, step);
                if from_autoplay {
                    model.observe_habit(familiar, played_through);
                }
                if let Ok(db) = self.db.lock() {
                    Self::save_taste_state(&db, &model);
                }
            }
        }

        if skipped && upcoming_autoplay.len() >= 2 {
            let sess_snap = self
                .taste_session
                .lock()
                .ok()
                .map(|s| s.clone())
                .unwrap_or_default();
            let model_snap = self
                .taste_state
                .lock()
                .ok()
                .map(|m| m.clone())
                .unwrap_or_default();
            let ordered = sequence_up_next(
                upcoming_autoplay,
                std::slice::from_ref(track),
                &profile,
                &sess_snap,
                &model_snap,
            );
            let traits_map = self.snapshot_traits_map();
            let smoothed =
                PlaybackQueueEngine::smooth_tracks_by_traits(ordered, Some(track), &traits_map);
            let steered = self
                .queue
                .lock()
                .ok()
                .is_some_and(|mut q| q.steer_upcoming_autoplay(smoothed.clone()));
            if steered {
                self.persist_queue_state();
            }
            return Ok(Some(smoothed));
        }

        Ok(None)
    }

    pub async fn fill_missing_track_durations(&self, tracks: &mut [Track]) {
        let missing_ids: Vec<String> = tracks
            .iter()
            .filter(|t| {
                t.duration_text.as_deref().is_none_or(|s| s.trim().is_empty())
                    && !t.id.is_empty()
                    && t.id.len() == 11
            })
            .map(|t| t.id.clone())
            .collect();
        if missing_ids.is_empty() {
            return;
        }

        let cached: HashMap<String, String> = self
            .db
            .lock()
            .ok()
            .and_then(|db| db.cached_durations(&missing_ids).ok())
            .unwrap_or_default();

        let mut to_fetch = Vec::new();
        for t in tracks.iter_mut() {
            if t.duration_text.as_deref().is_some_and(|s| !s.trim().is_empty()) {
                if t.duration_ms.is_none() {
                    t.duration_ms = t.duration_text.as_deref().and_then(parse_duration_ms);
                }
                continue;
            }
            if let Some(txt) = cached.get(&t.id) {
                t.duration_text = Some(txt.clone());
                if t.duration_ms.is_none() {
                    t.duration_ms = parse_duration_ms(txt);
                }
            } else if t.id.len() == 11 && !to_fetch.contains(&t.id) {
                to_fetch.push(t.id.clone());
            }
        }
        if to_fetch.is_empty() {
            return;
        }

        let fetched = self.ytm.hydrate_durations_batch(&to_fetch, 15).await;
        if fetched.is_empty() {
            return;
        }
        if let Ok(db) = self.db.lock() {
            for (id, secs) in &fetched {
                let txt = format_duration_sec(*secs);
                let _ = db.fill_track_duration(id, &txt);
            }
        }
        for t in tracks.iter_mut() {
            if let Some(&secs) = fetched.get(&t.id) {
                t.duration_ms = Some((secs as u64) * 1000);
                t.duration_text = Some(format_duration_sec(secs));
            }
        }
    }

    pub async fn recommend_up_next(
        &self,
        seed: &Track,
        queue_context: &[Track],
    ) -> CoreResult<Vec<Track>> {
        let cookie = self.ytm_cookie()?;
        let sp_dc = self.spotify_sp_dc()?;
        let (history_entries, liked_tracks, liked_ids) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (
                db.list_play_history(600).unwrap_or_default(),
                db.list_liked().unwrap_or_default(),
                db.liked_ids().unwrap_or_default(),
            )
        };
        let (profile, session, model_state) =
            self.build_profile_snapshot(&history_entries, &liked_tracks, &liked_ids);

        let mut seeds = vec![seed.clone()];
        let mut used_artists = HashSet::from([artist_key(&seed.artist)]);
        for q in queue_context.iter().rev().take(12) {
            if seeds.len() >= 3 {
                break;
            }
            if session.skipped_ids.contains(&q.id) || q.id == seed.id {
                continue;
            }
            let ak = artist_key(&q.artist);
            if !ak.is_empty() && used_artists.insert(ak) {
                seeds.push(q.clone());
            }
        }

        let dur_ms = seed
            .duration_ms
            .or_else(|| seed.duration_text.as_deref().and_then(parse_duration_ms))
            .unwrap_or(0);
        let sp_fut = async {
            tokio::time::timeout(
                std::time::Duration::from_secs(4),
                self.ytm.spotify_song_radio(
                    &seed.title,
                    &seed.artist,
                    seed.album_name.as_deref(),
                    dur_ms,
                    sp_dc.as_deref(),
                ),
            )
            .await
            .unwrap_or_default()
        };
        let primary_fut = async {
            tokio::time::timeout(
                std::time::Duration::from_secs(6),
                self.ytm.next_up(&seeds[0].id, None, cookie.as_deref()),
            )
            .await
            .unwrap_or_else(|_| Err(sonora_ytm::YtmError::Parse("Radio request timed out".into())))
        };
        let extra1_fut = async {
            if seeds.len() > 1 {
                tokio::time::timeout(
                    std::time::Duration::from_secs(4),
                    self.ytm.next_up(&seeds[1].id, None, cookie.as_deref()),
                )
                .await
                .ok()
                .and_then(Result::ok)
            } else {
                None
            }
        };
        let extra2_fut = async {
            if seeds.len() > 2 {
                tokio::time::timeout(
                    std::time::Duration::from_secs(4),
                    self.ytm.next_up(&seeds[2].id, None, cookie.as_deref()),
                )
                .await
                .ok()
                .and_then(Result::ok)
            } else {
                None
            }
        };

        let (primary_res, sp_picks, extra1, extra2) =
            tokio::join!(primary_fut, sp_fut, extra1_fut, extra2_fut);

        let mut radios: Vec<Vec<Track>> = Vec::new();
        if let Ok(primary) = primary_res {
            radios.push(primary);
        }

        if !sp_picks.is_empty() {
            let top_sp: Vec<_> = sp_picks.into_iter().take(10).collect();
            let uris: Vec<String> = top_sp.iter().map(|i| i.uri.clone()).collect();
            let sp_cache = self
                .db
                .lock()
                .ok()
                .and_then(|db| db.get_spotify_track_matches(&uris).ok())
                .unwrap_or_default();
            if let Ok((matched_sp, newly_cached, _)) = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                self.ytm
                    .match_spotify_tracks_concurrent(&top_sp, &sp_cache, dur_ms > 0),
            )
            .await
            {
                if !newly_cached.is_empty() {
                    if let Ok(mut db) = self.db.lock() {
                        let _ = db.put_spotify_track_matches(&newly_cached, now_ms());
                    }
                }
                if !matched_sp.is_empty() {
                    radios.push(matched_sp);
                }
            }
        }

        if let Some(e1) = extra1 {
            radios.push(e1);
        }
        if let Some(e2) = extra2 {
            radios.push(e2);
        }

        let blended = blend_radios(radios, queue_context);
        let mut before: Vec<Track> = queue_context.to_vec();
        if !before.iter().any(|t| t.id == seed.id) {
            before.push(seed.clone());
        }
        let mut ordered = sequence_up_next(blended, &before, &profile, &session, &model_state);
        let traits_map = self.snapshot_traits_map();
        ordered = PlaybackQueueEngine::smooth_tracks_by_traits(ordered, before.last(), &traits_map);
        self.fill_missing_track_durations(&mut ordered).await;
        Ok(ordered)
    }

    pub async fn fetch_home_recommendations(&self) -> CoreResult<HomeRecommendationsBundle> {
        let cookie = self.ytm_cookie()?;
        let (history_entries, liked_tracks, liked_ids) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (
                db.list_play_history(800).unwrap_or_default(),
                db.list_liked().unwrap_or_default(),
                db.liked_ids().unwrap_or_default(),
            )
        };
        let cfg = self.config.read().await.clone();

        let signals: Vec<PlaySignal<'_>> = history_entries
            .iter()
            .map(|p| PlaySignal {
                track: &p.track,
                played_at_ms: p.played_at_ms,
                heard_ms: p.heard_ms,
            })
            .collect();
        let mut daily_mixes = build_daily_mixes(&signals, now_ms());
        let (profile, session, model_state) =
            self.build_profile_snapshot(&history_entries, &liked_tracks, &liked_ids);

        let mut seed_tracks: Vec<Track> = Vec::new();
        let mut seed_artists = HashSet::new();
        for mix in daily_mixes.iter().take(3) {
            if let Some(t) = mix.tracks.first() {
                let ak = artist_key(&t.artist);
                if seed_artists.insert(ak) {
                    seed_tracks.push(t.clone());
                }
            }
        }
        for p in history_entries.iter().take(25) {
            if seed_tracks.len() >= 3 {
                break;
            }
            if p.heard_ms.is_some_and(|h| h > 0 && h < 30_000) {
                continue;
            }
            let ak = artist_key(&p.track.artist);
            if !ak.is_empty() && seed_artists.insert(ak) {
                seed_tracks.push(p.track.clone());
            }
        }
        for t in &liked_tracks {
            if seed_tracks.len() >= 3 {
                break;
            }
            let ak = artist_key(&t.artist);
            if !ak.is_empty() && seed_artists.insert(ak) {
                seed_tracks.push(t.clone());
            }
        }

        let mut radios = Vec::new();
        let mut seed_radios = HashMap::new();
        if !seed_tracks.is_empty() {
            let mut set = tokio::task::JoinSet::new();
            for st in seed_tracks.iter().take(3).cloned() {
                let ytm = self.ytm.clone();
                let ck = cookie.clone();
                set.spawn(async move { (st.id.clone(), ytm.next_up(&st.id, None, ck.as_deref()).await.ok()) });
            }
            while let Some(res) = set.join_next().await {
                if let Ok((seed, Some(list))) = res {
                    seed_radios.insert(seed, list.clone());
                    radios.push(list);
                }
            }
        }
        let familiar_ids: HashSet<String> = history_entries.iter().map(|p| p.track.id.clone()).collect();
        let mut discoveries = HashSet::new();
        for mix in daily_mixes.iter_mut().filter(|mix| mix.id.starts_with("daily-artist-")) {
            let Some(seed) = mix.tracks.first() else { continue; };
            let Some(related) = seed_radios.remove(&seed.id) else { continue; };
            let candidates = related.into_iter().filter(|t| !familiar_ids.contains(&t.id) && !discoveries.contains(&t.id)).collect();
            let fresh = distinct_song_identities(sequence_up_next(candidates, &mix.tracks, &profile, &session, &model_state), &mix.tracks);
            let mut additions = fresh.into_iter().take(6);
            let mut blended = Vec::new();
            for (index, track) in mix.tracks.drain(..).enumerate() {
                blended.push(track);
                if index % 3 == 2 {
                    if let Some(track) = additions.next() {
                        discoveries.insert(track.id.clone());
                        blended.push(track);
                    }
                }
            }
            blended.truncate(30);
            mix.tracks = blended;
        }

        let taste_queries: Vec<String> = cfg
            .taste_artists
            .iter()
            .take(2)
            .chain(cfg.taste_genres.iter().take(1))
            .cloned()
            .collect();
        if !taste_queries.is_empty() {
            let mut set = tokio::task::JoinSet::new();
            for q in taste_queries {
                let ytm = self.ytm.clone();
                let ck = cookie.clone();
                set.spawn(async move { ytm.search_songs(&q, ck.as_deref()).await.ok() });
            }
            while let Some(res) = set.join_next().await {
                if let Ok(Some(list)) = res {
                    radios.push(list.into_iter().take(8).collect());
                }
            }
        }

        let known_recent: Vec<Track> = history_entries
            .iter()
            .take(8)
            .map(|p| p.track.clone())
            .collect();
        let blended = blend_radios(radios, &known_recent);
        let mut ranked = sequence_up_next(blended, &[], &profile, &session, &model_state);
        let recent_ids: HashSet<String> = history_entries
            .iter()
            .take_while(|p| now_ms() - p.played_at_ms < 3 * 60 * 60 * 1000)
            .map(|p| p.track.id.clone())
            .collect();
        let fresh_only: Vec<Track> = ranked
            .iter()
            .filter(|t| !recent_ids.contains(&t.id))
            .cloned()
            .collect();
        if fresh_only.len() >= 6 {
            ranked = fresh_only;
        }
        ranked.truncate(15);
        ranked = distinct_song_identities(ranked, &[]);
        self.fill_missing_track_durations(&mut ranked).await;

        Ok(HomeRecommendationsBundle {
            daily_mixes,
            taste_picks: ranked,
        })
    }

    // ---- Search, Browse, Lyrics, Stream & Local Library ----------------------------------

    pub async fn search_all(&self, query: &str) -> CoreResult<SearchBundle> {
        let cookie = self.ytm_cookie()?;
        Ok(self.ytm.search_all(query, cookie.as_deref()).await?)
    }

    pub async fn browse(&self, browse_id: &str) -> CoreResult<BrowsePage> {
        let cookie = self.ytm_cookie()?;
        Ok(self.ytm.browse(browse_id, cookie.as_deref()).await?)
    }

    pub async fn fetch_lyrics(
        &self,
        video_id: Option<&str>,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_s: Option<u64>,
    ) -> CoreResult<Option<LyricsBundle>> {
        Ok(self
            .ytm
            .fetch_lyrics_with_id(video_id, title, artist, album, duration_s)
            .await?)
    }

    pub async fn resolve_stream(
        &self,
        video_id: &str,
        title: Option<&str>,
        artist: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        self.resolve_stream_with_potoken(video_id, title, artist, None)
            .await
    }

    pub async fn resolve_stream_with_potoken(
        &self,
        video_id: &str,
        title: Option<&str>,
        artist: Option<&str>,
        po_token: Option<&sonora_ytm::PoTokenBundle>,
    ) -> CoreResult<ResolvedStream> {
        let cfg = self.config.read().await.clone();
        let cookie = self.ytm_cookie()?;
        let prefer_lossless = cfg.audio_quality.eq_ignore_ascii_case("lossless");
        let hint = match (title, artist) {
            (Some(t), Some(a)) => Some((t, a)),
            _ => None,
        };
        Ok(self
            .ytm
            .resolve_stream_with_potoken(
                video_id,
                cookie.as_deref(),
                cfg.endpoints.lossless_addon_url.as_deref(),
                prefer_lossless,
                cfg.endpoints.jiosaavn_direct_enabled,
                hint,
                po_token,
            )
            .await?)
    }
}

#[cfg(test)]
mod tests;
