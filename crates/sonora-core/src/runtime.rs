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
        let cfg = self.config.read().await.clone();
        let cookie = self.ytm_cookie()?;
        let prefer_lossless = cfg.audio_quality.eq_ignore_ascii_case("lossless");
        let hint = match (title, artist) {
            (Some(t), Some(a)) => Some((t, a)),
            _ => None,
        };
        Ok(self
            .ytm
            .resolve_stream_with_quality(
                video_id,
                cookie.as_deref(),
                cfg.endpoints.lossless_addon_url.as_deref(),
                prefer_lossless,
                cfg.endpoints.jiosaavn_direct_enabled,
                hint,
            )
            .await?)
    }

    pub fn list_local_library(&self) -> CoreResult<LocalLibraryBundle> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(LocalLibraryBundle {
            folders: db.list_local_folders()?,
            tracks: db.list_local_tracks()?,
        })
    }

    pub async fn add_local_folder(&self, raw_path: &str) -> CoreResult<LocalLibraryBundle> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("Folder path is empty".into()));
        }
        let dir = PathBuf::from(trimmed);
        if !dir.is_dir() {
            return Err(CoreError::InvalidInput(
                "Selected path is not an accessible folder".into(),
            ));
        }
        let canonical = std::fs::canonicalize(&dir)
            .unwrap_or(dir)
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string();

        {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.add_local_folder(&canonical, now_ms())?;
        }

        let scan_path = PathBuf::from(&canonical);
        let entries = tokio::task::spawn_blocking(move || scan_local_folder(&scan_path))
            .await
            .map_err(|e| CoreError::InvalidInput(e.to_string()))?;

        {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.replace_local_tracks_for_folder(&canonical, &entries, now_ms())?;
        }
        self.list_local_library()
    }

    pub fn remove_local_folder(&self, path: &str) -> CoreResult<LocalLibraryBundle> {
        {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.remove_local_folder(path)?;
        }
        self.list_local_library()
    }

    pub async fn scan_local_folders(&self) -> CoreResult<LocalLibraryBundle> {
        let folders = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.list_local_folders()?
        };
        for folder in folders {
            let scan_path = PathBuf::from(&folder.path);
            let entries = tokio::task::spawn_blocking(move || scan_local_folder(&scan_path))
                .await
                .map_err(|e| CoreError::InvalidInput(e.to_string()))?;
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.replace_local_tracks_for_folder(&folder.path, &entries, now_ms())?;
        }
        self.list_local_library()
    }

    // ---- Library Proxies -----------------------------------------------------------------

    pub fn set_liked(&self, track: &Track, liked: bool) -> CoreResult<()> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.set_liked(track, liked, now_ms())?;
        Ok(())
    }

    pub fn record_play_entry(
        &self,
        track: &Track,
        played_at_ms: Option<i64>,
        heard_ms: Option<i64>,
    ) -> CoreResult<()> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let ts = played_at_ms.filter(|&v| v > 0).unwrap_or_else(now_ms);
        db.record_play(track, ts, heard_ms)?;
        Ok(())
    }

    pub fn migrate_android_history(&self, entries: &[PlayEntry]) -> CoreResult<bool> {
        if entries.len() > 10_000 || entries.iter().any(|entry| entry.track.id.trim().is_empty() || entry.played_at_ms <= 0) {
            return Err(CoreError::InvalidInput("Invalid Android history migration".into()));
        }
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.migrate_android_history(entries)?)
    }

    /// Synchronize history for a currently linked device. The opaque enrollment
    /// value is checked before and after network work to prevent stale imports.
    pub async fn sync_connect_history(&self, secret: &str, device: &str, since_ms: i64, enrollment: &str) -> CoreResult<usize> {
        use crate::connect::{PlayMail, PublicationPlan, PublicationState, account_history_boxes, exchange_play_mail, history_boxes, imported_account_plays, imported_plays};
        let mail = PlayMail::from_encoded_secret(secret)?;
        let now = now_ms();
        // Respect the privacy-first pairing cutoff by default (400 days / 10k rows).
        // When the user explicitly opts into full history sync (since_ms == 0),
        // lift the 400-day cap so multi-year Wrapped history transfers completely.
        let (cutoff, row_limit) = if since_ms == 0 {
            (0i64, 200_000usize)
        } else {
            (since_ms.max(now.saturating_sub(400 * 86_400_000)), 10_000usize)
        };
        let (rows, account_rows) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            if db.get_setting("connect_enrollment")?.as_deref() != Some(enrollment) {
                return Err(CoreError::InvalidInput("Connect enrollment changed".into()));
            }
            (
                db.list_local_play_history(cutoff, row_limit)?,
                db.list_local_account_history(cutoff, row_limit)?,
            )
        };
        let mut boxes = history_boxes(device, rows);
        boxes.extend(account_history_boxes(device, account_rows));
        let mut connected = false;
        let mut received = 0usize;
        for relay in ["wss://relay.damus.io", "wss://nos.lol", "wss://relay.primal.net"] {
            let key = format!("connect_plays_publication:{}:{}:{}", mail.author(), device, relay);
            let publication = {
                let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
                if db.get_setting("connect_enrollment")?.as_deref() != Some(enrollment) {
                    return Err(CoreError::InvalidInput("Connect enrollment changed".into()));
                }
                db.get_setting(&key)?.and_then(|s| serde_json::from_str::<PublicationState>(&s).ok()).unwrap_or_default()
            };
            let plan = PublicationPlan::prepare(&mail, &boxes, publication, now)?;
            let Ok(result) = exchange_play_mail(relay, &mail, &plan.events).await else { continue; };
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            if db.get_setting("connect_enrollment")?.as_deref() != Some(enrollment) {
                return Err(CoreError::InvalidInput("Connect enrollment changed".into()));
            }
            for b in result.received {
                if b.device == device { continue; }
                let origin = format!("{}:{}", mail.author(), b.device);
                let estimates = imported_account_plays(&b);
                let entries = imported_plays(b);
                db.merge_device_plays(&origin, &entries)?;
                db.merge_device_account_plays(&origin, &estimates)?;
                received += entries.len() + estimates.len();
            }
            let state = plan.acknowledged(&result.accepted);
            db.set_setting(&key, &serde_json::to_string(&state).map_err(|_| CoreError::InvalidInput("Invalid Connect publication state".into()))?)?;
            connected = true;
        }
        if connected { Ok(received) } else { Err(crate::connect::ConnectError::Relay.into()) }
    }


    /// the apparent play time on each refresh.
    pub fn merge_account_history(&self, sections: &[crate::account_history::HistorySection], today: i64, now: i64, expected_cookie: &str) -> CoreResult<(usize, Vec<PlayEntry>)> {
        if today > now || now.saturating_sub(today) > 90_000_000 {
            return Err(CoreError::InvalidInput("Invalid local history day".into()));
        }
        if self.ytm_cookie()?.as_deref() != Some(expected_cookie) {
            return Err(CoreError::InvalidInput("The account changed during history sync. Try again.".into()));
        }
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let existing = db.play_identities_since(today.saturating_sub(7 * 86_400_000))?.into_iter()
            .map(|(video_id, played_at_ms)| crate::account_history::HistoryIdentity { video_id, played_at_ms }).collect::<Vec<_>>();
        let additions = crate::account_history::plan_account_listens(&existing, sections, now, today);
        let pairs = additions.into_iter().map(|p| (p.track, p.played_at_ms)).collect::<Vec<_>>();
        let count = db.merge_remote_plays(&pairs, 0)?;
        Ok((count, db.list_recent(40)?))
    }

    pub fn list_spotify_syncs(&self) -> CoreResult<Vec<SpotifySyncLink>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_spotify_syncs()?)
    }

    pub fn list_downloads(&self) -> CoreResult<Vec<DownloadedTrack>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_downloads()?)
    }

    pub fn replay_stats(&self, since_ms: i64) -> CoreResult<ReplayStats> {
        self.replay_stats_with_estimates(since_ms, false)
    }

    pub fn replay_stats_with_estimates(&self, since_ms: i64, estimate_missing: bool) -> CoreResult<ReplayStats> {
        let (mut stats, weights) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (db.replay_stats_with_estimates(since_ms, estimate_missing)?, db.replay_sound_weights(since_ms)?)
        };
        let model = self.taste_state.lock().map_err(|_| CoreError::LockPoisoned)?.clone();
        let traits = self.snapshot_traits_map();
        let measured = weights.iter()
            .filter_map(|(id, weight)| traits.get(id).map(|track| (track, *weight)))
            .collect::<Vec<_>>();
        let sound = sonora_mix::SoundTaste::from_heard(&measured);
        let percent = |value: f64| (value.clamp(0.0, 1.0) * 100.0).round() as u32;
        let baseline = TasteModelState::default().normalized_weights();
        let names = [
            "Baseline", "Radio ranking", "Artist familiarity", "Artist completion",
            "Previous skips", "Liked songs", "Video uploads", "Alternate versions",
            "New songs", "Recent artist affinity", "Skipped artists",
            "Completed artists", "Time of day", "Replay fatigue", "Song engagement", "Repeat listening",
        ];
        let mut shifts: Vec<_> = model.normalized_weights().iter().zip(baseline)
            .zip(names).skip(1).filter_map(|((current, start), feature)| {
                let change = ((current.abs() - start.abs()) / start.abs().max(0.01) * 100.0).round() as i32;
                (change.abs() > 0).then(|| sonora_model::ReplayWeightShift {
                    feature: feature.to_string(),
                    change_percent: change,
                })
            }).collect();
        shifts.sort_by_key(|shift| std::cmp::Reverse(shift.change_percent.abs()));
        shifts.truncate(4);
        stats.engine = Some(sonora_model::ReplayEngineInsight {
            learned_plays: model.learned,
            discovery_percent: percent(model.discovery_share()),
            new_artist_completion_percent: percent(model.new_artist_rate),
            known_artist_completion_percent: percent(model.known_artist_rate),
            analyzed_songs: measured.len(),
            weight_shifts: shifts,
            sound_energy_percent: (sound.weight >= sonora_mix::traits::SOUND_TASTE_MIN_WEIGHT).then(|| percent(sound.energy_mean)),
            sound_bpm: sound.bpm_mean.map(|bpm| bpm.round() as u32),
            sound_minor_percent: sound.minor_share.map(percent),
        });
        Ok(stats)
    }

    // ---- Automix, Preload & Smart Downloads ----------------------------------------------

    pub fn record_song_traits(&self, video_id: &str, traits: SongTraits) -> CoreResult<()> {
        let mut store = self.trait_store.lock().map_err(|_| CoreError::LockPoisoned)?;
        let now = now_ms();
        store.add(video_id, traits, now);
        store.save_to_path(&self.data_dir.join("song_traits.tsv"), now)?;
        Ok(())
    }

    pub fn get_song_traits(&self, video_id: &str) -> CoreResult<Option<SongTraits>> {
        let mut store = self.trait_store.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(store.get(video_id, now_ms()))
    }

    pub fn plan_automix(
        &self,
        duration_ms: i64,
        ending: Option<&Ending>,
        opening: Option<&Opening>,
        options: &AutomixOptions,
    ) -> MixPlan {
        automix_plan(duration_ms, ending, opening, options)
    }

    pub fn evaluate_queue_preload(
        &self,
        unmetered: bool,
        boost: bool,
    ) -> CoreResult<QueuePreloadPlan> {
        let (records, liked) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (db.list_play_history(600)?, db.liked_ids()?)
        };
        let history = PreloadHistory::build(&records, liked);
        let q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let snap = q.snapshot();
        let upcoming: Vec<&QueuedTrack> = match snap.current_index {
            Some(cur) if cur + 1 < snap.items.len() => snap.items[cur + 1..].iter().collect(),
            None => snap.items.iter().collect(),
            _ => Vec::new(),
        };
        Ok(plan_for_queue_tracks(&upcoming, &history, unmetered, boost))
    }

    pub fn record_origin_impression(&self, origin_key: &str, started: bool) -> CoreResult<f64> {
        let origin = OriginStats::origin(origin_key);
        let mut stats = self.origin_stats.lock().map_err(|_| CoreError::LockPoisoned)?;
        stats.record_shown(origin);
        if started {
            stats.record_started(origin);
        }
        Ok(stats.factor(origin))
    }

    pub fn evaluate_smart_download_candidates(
        &self,
        extra_mix_tracks: &[Vec<Track>],
        limit: usize,
        hide_explicit: bool,
    ) -> CoreResult<Vec<Track>> {
        let (liked, recent, existing_downloads) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (
                db.list_liked()?,
                db.list_play_history(600)?,
                db.list_downloads()?,
            )
        };
        let mut totals: HashMap<String, (i64, i64, Track)> = HashMap::new();
        for p in recent {
            if !is_youtube_id(&p.track.id) {
                continue;
            }
            let entry = totals
                .entry(p.track.id.clone())
                .or_insert_with(|| (0, p.played_at_ms, p.track.clone()));
            entry.0 += p.heard_ms.unwrap_or(0).max(0);
            if p.played_at_ms > entry.1 {
                entry.1 = p.played_at_ms;
                entry.2 = p.track;
            }
        }
        let mut favourites: Vec<(i64, Track)> = totals
            .into_values()
            .map(|(heard, _, tr)| (heard, tr))
            .collect();
        favourites.sort_by(|a, b| b.0.cmp(&a.0));

        let mixes = weave_mix_starts(extra_mix_tracks);
        let mut combined = Vec::with_capacity(mixes.len() + liked.len() + favourites.len());
        combined.extend(mixes);
        combined.extend(liked);
        combined.extend(favourites.into_iter().map(|(_, t)| t));
        combined.retain(|t| is_youtube_id(&t.id) && (!hide_explicit || !t.is_explicit));

        let mut managed: HashMap<String, ManagedDownloadEntry> = HashMap::new();
        for d in existing_downloads {
            managed.insert(
                d.track.id.clone(),
                ManagedDownloadEntry {
                    track: d.track,
                    state: DownloadState::Done,
                    smart_download: false,
                    bytes: d.size_bytes,
                    codec: None,
                    bits: None,
                    sample_rate: None,
                    source: Some(d.format_label),
                    lossless_miss: None,
                },
            );
        }
        Ok(smart_download_selection(&combined, &managed, limit))
    }

    pub fn evaluate_download_playback_policy(
        &self,
        track_id: &str,
        choice: DownloadedPlayback,
        online: bool,
        metered: bool,
        only_if_better: bool,
        best_stream_kbps: u32,
    ) -> CoreResult<bool> {
        let dl = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.get_download(track_id)?
        };
        let Some(entry) = dl else {
            return Ok(false);
        };
        let fk = crate::downloads::file_kbps(&entry, None, None);
        let stream_better = crate::downloads::stream_beats_file(fk, best_stream_kbps);
        Ok(plays_downloaded_file(
            choice,
            online,
            metered,
            only_if_better,
            stream_better,
        ))
    }

    pub fn plan_download_ranges(&self, total_bytes: u64, is_lossless_addon: bool) -> Vec<ByteRange> {
        let chunk = if is_lossless_addon {
            ADDON_RANGED_CHUNK_BYTES
        } else {
            LOSSY_CDN_CHUNK_BYTES
        };
        build_range_plan(total_bytes, chunk)
    }

    pub async fn download_track_to_dir(
        &self,
        track: &Track,
        downloads_dir: &Path,
    ) -> CoreResult<DownloadedTrack> {
        let stream = self
            .resolve_stream(&track.id, Some(&track.title), Some(&track.artist))
            .await?;
        let ext = if stream.mime_type.contains("flac") {
            "flac"
        } else if stream.mime_type.contains("mp4") {
            "m4a"
        } else {
            "webm"
        };
        let safe_id: String = track
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_id.is_empty() {
            return Err(CoreError::InvalidInput("empty track id".to_string()));
        }
        let dest = downloads_dir.join(format!("{safe_id}.{ext}"));
        let chunk_bytes = if stream.lossless {
            ADDON_RANGED_CHUNK_BYTES
        } else {
            LOSSY_CDN_CHUNK_BYTES
        };
        let report = download_url_ranged(
            self.ytm.http_client(),
            &stream.url,
            &stream.user_agent,
            stream.origin.as_deref(),
            &dest,
            chunk_bytes,
            None,
        )
        .await
        .map_err(CoreError::InvalidInput)?;

        let entry = DownloadedTrack {
            track: track.clone(),
            file_path: dest.to_string_lossy().to_string(),
            size_bytes: report.bytes_written,
            format_label: stream.source_label,
            downloaded_at_ms: now_ms(),
        };
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.upsert_download(&entry)?;
        Ok(entry)
    }

    // ---- AutoEq Headphone Profiles -------------------------------------------------------

    pub async fn search_autoeq(&self, query: &str, limit: usize) -> CoreResult<Vec<AutoEqEntry>> {
        let autoeq_dir = self.data_dir.join("autoeq");
        let index_path = autoeq_dir.join("INDEX.md");
        let fresh_text = std::fs::metadata(&index_path)
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|mtime| {
                let age_ms = std::time::SystemTime::now()
                    .duration_since(mtime)
                    .ok()?
                    .as_millis() as i64;
                (age_ms < AUTOEQ_INDEX_MAX_AGE_MS).then(|| std::fs::read_to_string(&index_path).ok()).flatten()
            });

        let index_text = if let Some(cached) = fresh_text {
            cached
        } else {
            let url = format!("{AUTOEQ_RAW_BASE}/INDEX.md");
            let fetched = match self
                .ytm
                .http_client()
                .get(&url)
                .timeout(std::time::Duration::from_secs(15))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => resp.text().await.ok(),
                _ => None,
            };
            match fetched {
                Some(text) => {
                    let _ = std::fs::create_dir_all(&autoeq_dir);
                    let tmp = index_path.with_extension("md.tmp");
                    if std::fs::write(&tmp, &text).is_ok() {
                        let _ = std::fs::rename(&tmp, &index_path);
                    }
                    text
                }
                None => std::fs::read_to_string(&index_path)
                    .map_err(|e| CoreError::InvalidInput(format!("AutoEq offline: {e}")))?,
            }
        };

        let all = parse_autoeq_index(&index_text);
        let hits = search_autoeq_index(&all, query, limit.clamp(1, 100))
            .into_iter()
            .cloned()
            .collect();
        Ok(hits)
    }

    pub async fn load_autoeq_profile(&self, entry: &AutoEqEntry) -> CoreResult<AutoEqProfile> {
        let url = autoeq_profile_url(entry);
        let resp = self
            .ytm
            .http_client()
            .get(&url)
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| CoreError::InvalidInput(format!("AutoEq fetch failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::InvalidInput(format!(
                "AutoEq answered HTTP {}",
                resp.status().as_u16()
            )));
        }
        let body = resp
            .text()
            .await
            .map_err(|e| CoreError::InvalidInput(format!("AutoEq read failed: {e}")))?;
        parse_autoeq_parametric(&body, &entry.name, &entry.source)
            .map_err(CoreError::InvalidInput)
    }

    // ---- Podcasts, Comments, Followed Releases, Subsonic & Audiobooks --------------------

    fn ytm_cookie(&self) -> CoreResult<Option<String>> {
        if let Some(cookie) = self.session_cookie.lock().map_err(|_| CoreError::LockPoisoned)?.as_ref() {
            return Ok(cookie.clone());
        }
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .get_setting("ytm_cookie")?)
    }

    /// Set a process-only session, including an explicit signed-out state.
    pub fn set_ytm_session_cookie(&self, cookie: Option<&str>) -> CoreResult<()> {
        let session = cookie.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        *self.session_cookie.lock().map_err(|_| CoreError::LockPoisoned)? = Some(session);
        Ok(())
    }

    fn spotify_sp_dc(&self) -> CoreResult<Option<String>> {
        if let Some(sp) = self.session_spotify.lock().map_err(|_| CoreError::LockPoisoned)?.as_ref() {
            return Ok(sp.clone());
        }
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .get_setting("spotify_sp_dc")?
            .filter(|s| !s.trim().is_empty()))
    }

    /// Set a process-only Spotify cookie override so sealed DB blobs are never read directly.
    pub fn set_spotify_session_cookie(&self, sp_dc: Option<&str>) -> CoreResult<()> {
        let session = sp_dc.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        *self.session_spotify.lock().map_err(|_| CoreError::LockPoisoned)? = Some(session);
        Ok(())
    }

    pub fn set_ytm_cookie(&self, cookie: Option<&str>) -> CoreResult<()> {
        let cleaned = cookie.map(str::trim).unwrap_or("");
        self.db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .set_setting("ytm_cookie", cleaned)?;
        Ok(())
    }

    /// Set an in-memory Subsonic session without changing the stored desktop server.
    pub fn sync_subsonic_session_config(&self, cfg: Option<&SubsonicServerConfig>) -> CoreResult<SubsonicStatus> {
        if cfg.is_some_and(|server| server.url.trim().is_empty() || server.user.trim().is_empty()) {
            return Err(CoreError::InvalidInput("Subsonic server URL and username are required".into()));
        }
        let status = cfg.map(SubsonicStatus::from_config).unwrap_or_else(SubsonicStatus::disconnected);
        *self.session_subsonic.lock().map_err(|_| CoreError::LockPoisoned)? = Some(cfg.cloned());
        Ok(status)
    }

    fn subsonic_config(&self) -> CoreResult<Option<SubsonicServerConfig>> {
        if let Some(cfg) = self.session_subsonic.lock().map_err(|_| CoreError::LockPoisoned)?.as_ref() {
            return Ok(cfg.clone());
        }
        Ok(self.db.lock().map_err(|_| CoreError::LockPoisoned)?.get_subsonic_server()?)
    }

    pub fn sync_subsonic_config(&self, cfg: Option<&SubsonicServerConfig>) -> CoreResult<SubsonicStatus> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        match cfg {
            Some(server) if !server.url.trim().is_empty() && !server.user.trim().is_empty() => {
                db.save_subsonic_server(server)?;
                Ok(SubsonicStatus::from_config(server))
            }
            _ => {
                db.clear_subsonic_server()?;
                Ok(SubsonicStatus::disconnected())
            }
        }
    }

    fn subsonic_cfg(&self) -> CoreResult<SubsonicServerConfig> {
        self.subsonic_config()?
            .ok_or_else(|| CoreError::InvalidInput("Subsonic server not connected".to_string()))
    }

    pub async fn browse_podcast_show(&self, show_id: &str) -> CoreResult<PodcastShowPage> {
        let trimmed = show_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("show_id cannot be empty".into()));
        }
        let cookie = self.ytm_cookie()?;
        Ok(self
            .ytm
            .browse_podcast_show(trimmed, cookie.as_deref())
            .await?)
    }

    pub async fn search_rss_podcasts(&self, query: &str) -> CoreResult<Vec<PodcastShow>> {
        self.search_rss_podcasts_for_country(query, None).await
    }

    pub async fn search_rss_podcasts_for_country(&self, query: &str, country: Option<&str>) -> CoreResult<Vec<PodcastShow>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self.ytm.search_rss_podcasts_for_country(trimmed, country).await?)
    }

    pub async fn open_comment_thread(&self, video_id: &str) -> CoreResult<CommentThread> {
        let trimmed = video_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("video_id cannot be empty".into()));
        }
        let cookie = self.ytm_cookie()?;
        Ok(self
            .ytm
            .open_comment_thread(trimmed, cookie.as_deref())
            .await?)
    }

    pub async fn fetch_comment_page(&self, continuation_token: &str) -> CoreResult<CommentPage> {
        let trimmed = continuation_token.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput(
                "continuation_token cannot be empty".into(),
            ));
        }
        let cookie = self.ytm_cookie()?;
        Ok(self
            .ytm
            .fetch_comment_page(trimmed, cookie.as_deref())
            .await?)
    }

    pub async fn mutate_comment(&self, kind: &str, params: &str, text: Option<&str>) -> CoreResult<CommentPage> {
        let cookie = self.ytm_cookie()?.ok_or_else(|| CoreError::InvalidInput("Sign in to YouTube to change comments".into()))?;
        Ok(self.ytm.mutate_comment(kind, params, text, &cookie).await?)
    }

    /// Import an Android follow list once after validating the entire payload.
    pub fn migrate_android_followed_artists(&self, artists: &[FollowedArtist]) -> CoreResult<bool> {
        if artists.iter().any(|artist| artist.browse_id.trim().is_empty() || artist.name.trim().is_empty()) {
            return Err(CoreError::InvalidInput("Followed artist id and name must not be empty".into()));
        }
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.migrate_android_followed_artists(artists)?)
    }

    pub fn follow_artist(
        &self,
        browse_id: &str,
        name: &str,
        thumbnail_url: Option<String>,
        known_release_ids: Vec<String>,
    ) -> CoreResult<Vec<FollowedArtist>> {
        let id = browse_id.trim();
        let artist_name = name.trim();
        if id.is_empty() || artist_name.is_empty() {
            return Err(CoreError::InvalidInput(
                "browse_id and name must be non-empty".into(),
            ));
        }
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.upsert_followed_artist(&FollowedArtist {
            browse_id: id.to_string(),
            name: artist_name.to_string(),
            thumbnail_url: thumbnail_url.filter(|s| !s.trim().is_empty()),
            known_release_ids,
            followed_at_ms: now_ms(),
        })?;
        Ok(db.list_followed_artists()?)
    }

    /// Update the seen releases only if the artist is still followed.
    pub fn update_followed_known(&self, browse_id: &str, known_release_ids: &[String]) -> CoreResult<()> {
        let id = browse_id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("browse_id must not be empty".into()));
        }
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.update_followed_known(id, known_release_ids)?;
        Ok(())
    }

    pub fn unfollow_artist(&self, browse_id: &str) -> CoreResult<Vec<FollowedArtist>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let _ = db.remove_followed_artist(browse_id.trim())?;
        Ok(db.list_followed_artists()?)
    }

    pub fn list_followed_artists(&self) -> CoreResult<Vec<FollowedArtist>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_followed_artists()?)
    }

    pub async fn check_followed_releases(&self) -> CoreResult<Vec<ArtistReleaseAlert>> {
        let cookie = self.ytm_cookie()?;
        let followed = self.db.lock().map_err(|_| CoreError::LockPoisoned)?.list_followed_artists()?;
        if followed.is_empty() {
            return Ok(Vec::new());
        }
        let (alerts, updated) = self
            .ytm
            .check_followed_releases(&followed, cookie.as_deref())
            .await;
        if !updated.is_empty() {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            for artist in &updated {
                let _ = db.upsert_followed_artist(artist);
                let _ = db.update_followed_known(&artist.browse_id, &artist.known_release_ids);
            }
        }
        Ok(alerts)
    }


    pub async fn search_audiobooks(
        &self,
        query: Option<&str>,
        page: usize,
    ) -> CoreResult<Vec<AudiobookItem>> {
        Ok(self.ytm.search_audiobooks(query, page.max(1)).await?)
    }

    pub async fn fetch_audiobook(&self, id: &str) -> CoreResult<AudiobookPage> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("audiobook id cannot be empty".into()));
        }
        Ok(self.ytm.fetch_audiobook(trimmed).await?)
    }

    pub fn audiobook_chapter_url(&self, chapter_id: &str) -> Option<String> {
        chapter_stream_url(chapter_id.trim())
    }

    // ---- Account-Scoped Library & Settings Sync -------------------------------------------
}

#[cfg(test)]
mod tests;
