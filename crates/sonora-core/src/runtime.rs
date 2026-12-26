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

    pub fn list_playlists(&self) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_playlists()?)
    }

    pub fn list_liked(&self) -> CoreResult<Vec<Track>> {
        Ok(self.db.lock().map_err(|_| CoreError::LockPoisoned)?.list_liked()?)
    }

    pub fn playlist_tracks(&self, id: &str) -> CoreResult<Vec<Track>> {
        Ok(self.db.lock().map_err(|_| CoreError::LockPoisoned)?.list_playlist_tracks(id)?)
    }

    pub fn playlist_ids_for_track(&self, track_id: &str) -> CoreResult<Vec<String>> {
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .list_playlist_ids_containing_track(track_id)?)
    }

    fn random_local_id(prefix: &str) -> CoreResult<String> {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        use ring::rand::{SecureRandom, SystemRandom};
        let mut random = [0u8; 16];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| CoreError::InvalidInput("ID generation failed".into()))?;
        Ok(format!("{prefix}-{}", URL_SAFE_NO_PAD.encode(random)))
    }

    pub fn create_local_playlist(&self, name: &str) -> CoreResult<Vec<PlaylistSummary>> {
        let id = Self::random_local_id("pl")?;
        let name = name.trim();
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.create_playlist(&id, if name.is_empty() { "New playlist" } else { name })?;
        Ok(db.list_playlists()?)
    }

    pub fn list_playlist_folders(&self) -> CoreResult<Vec<PlaylistFolder>> {
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .list_playlist_folders()?)
    }

    pub fn create_playlist_folder(
        &self,
        name: &str,
        parent_id: Option<&str>,
    ) -> CoreResult<Vec<PlaylistFolder>> {
        let id = Self::random_local_id("fld")?;
        let clean = name.trim();
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.create_playlist_folder(
            &id,
            if clean.is_empty() { "New folder" } else { clean },
            parent_id.map(str::trim).filter(|s| !s.is_empty()),
            now_ms(),
        )?;
        Ok(db.list_playlist_folders()?)
    }

    pub fn rename_playlist_folder(&self, id: &str, name: &str) -> CoreResult<Vec<PlaylistFolder>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.rename_playlist_folder(id.trim(), name)?;
        Ok(db.list_playlist_folders()?)
    }

    pub fn delete_playlist_folder(&self, id: &str) -> CoreResult<(Vec<PlaylistFolder>, Vec<PlaylistSummary>)> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.delete_playlist_folder(id.trim())?;
        Ok((db.list_playlist_folders()?, db.list_playlists()?))
    }

    pub fn reorder_playlist_folders(&self, folder_ids: &[String]) -> CoreResult<Vec<PlaylistFolder>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.reorder_playlist_folders(folder_ids)?;
        Ok(db.list_playlist_folders()?)
    }

    pub fn move_playlist_to_folder(
        &self,
        playlist_id: &str,
        folder_id: Option<&str>,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.move_playlist_to_folder(playlist_id.trim(), folder_id, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn set_playlist_pinned(
        &self,
        playlist_id: &str,
        pinned: bool,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.set_playlist_pinned(playlist_id.trim(), pinned, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn reorder_playlists(&self, playlist_ids: &[String]) -> CoreResult<Vec<PlaylistSummary>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.reorder_playlists(playlist_ids, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn update_playlist_details(
        &self,
        playlist_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        cover_url: Option<&str>,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.update_playlist_details(playlist_id.trim(), name, description, cover_url, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn reorder_playlist_tracks(
        &self,
        playlist_id: &str,
        from_index: usize,
        to_index: usize,
    ) -> CoreResult<Vec<Track>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.reorder_playlist_tracks(playlist_id.trim(), from_index, to_index, now_ms())?;
        Ok(db.list_playlist_tracks(playlist_id.trim())?)
    }

    pub fn add_tracks_to_playlist(
        &self,
        playlist_id: &str,
        tracks: &[Track],
        skip_duplicates: bool,
    ) -> CoreResult<(usize, Vec<PlaylistSummary>)> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let added = db.add_tracks_to_playlist(playlist_id.trim(), tracks, skip_duplicates, now_ms())?;
        Ok((added, db.list_playlists()?))
    }

    pub fn remove_tracks_from_playlist(
        &self,
        playlist_id: &str,
        positions: &[usize],
    ) -> CoreResult<(usize, Vec<Track>)> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let removed = db.remove_tracks_from_playlist(playlist_id.trim(), positions, now_ms())?;
        Ok((removed, db.list_playlist_tracks(playlist_id.trim())?))
    }

    pub fn duplicate_local_playlist(
        &self,
        source_id: &str,
        new_name: Option<&str>,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let new_id = Self::random_local_id("pl")?;
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let fallback_name = db
            .list_playlists()?
            .into_iter()
            .find(|p| p.id == source_id.trim())
            .map(|p| format!("{} (Copy)", p.name))
            .unwrap_or_else(|| "Playlist Copy".to_string());
        let label = new_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&fallback_name);
        db.duplicate_playlist(source_id.trim(), &new_id, label, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn rename_local_playlist(&self, id: &str, name: &str) -> CoreResult<Vec<PlaylistSummary>> {
        let name = name.trim();
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        if !name.is_empty() { db.rename_playlist(id, name)?; }
        Ok(db.list_playlists()?)
    }

    pub fn delete_local_playlist(&self, id: &str) -> CoreResult<Vec<PlaylistSummary>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.delete_playlist(id)?;
        Ok(db.list_playlists()?)
    }

    pub fn add_playlist_track(&self, id: &str, track: &Track) -> CoreResult<Vec<PlaylistSummary>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.add_to_playlist(id, track)?;
        Ok(db.list_playlists()?)
    }

    pub fn remove_playlist_track(&self, id: &str, position: usize) -> CoreResult<Vec<Track>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.remove_from_playlist(id, position)?;
        Ok(db.list_playlist_tracks(id)?)
    }

    pub fn project_android_library(&self, projection: &sonora_db::AndroidLibraryProjection) -> CoreResult<()> {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        let tracks = projection.playlists.iter().try_fold(0usize, |count, p| count.checked_add(p.tracks.len()));
        if projection.likes.len() > 100_000 || projection.playlists.len() > 10_000 || tracks.is_none_or(|n| n > 100_000)
            || projection.playlists.iter().any(|p| p.id.trim().is_empty() || p.name.trim().is_empty() || !ids.insert(&p.id) || p.tracks.iter().any(|t| t.id.trim().is_empty()))
            || projection.likes.iter().any(|l| l.track.id.trim().is_empty() || l.liked_at_ms < 0) {
            return Err(CoreError::InvalidInput("Invalid Android library projection".into()));
        }
        self.db.lock().map_err(|_| CoreError::LockPoisoned)?.project_android_library(projection)?;
        Ok(())
    }

    /// Merge the coarse date groups supplied by the account without shifting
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

    pub async fn subsonic_connect(
        &self,
        address: &str,
        user: &str,
        password: &str,
    ) -> CoreResult<SubsonicStatus> {
        if address.trim().is_empty() || user.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "Subsonic server URL and username are required".into(),
            ));
        }
        let cfg = self.ytm.subsonic_connect(address, user, password).await?;
        let status = SubsonicStatus::from_config(&cfg);
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.save_subsonic_server(&cfg)?;
        Ok(status)
    }

    pub fn subsonic_disconnect(&self) -> CoreResult<SubsonicStatus> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.clear_subsonic_server()?;
        Ok(SubsonicStatus::disconnected())
    }

    pub fn subsonic_status(&self) -> CoreResult<SubsonicStatus> {
        Ok(match self.subsonic_config()? {
            Some(cfg) => SubsonicStatus::from_config(&cfg),
            None => SubsonicStatus::disconnected(),
        })
    }

    pub async fn subsonic_search(&self, query: &str) -> CoreResult<SubsonicSearchResults> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_search(&cfg, query.trim()).await?)
    }

    pub async fn subsonic_albums(
        &self,
        list_type: &str,
        size: usize,
    ) -> CoreResult<Vec<SubsonicAlbum>> {
        let cfg = self.subsonic_cfg()?;
        let kind = if list_type.trim().is_empty() {
            "newest"
        } else {
            list_type.trim()
        };
        Ok(self
            .ytm
            .subsonic_albums(&cfg, kind, size.clamp(1, 200))
            .await?)
    }

    pub async fn subsonic_album(&self, album_id: &str) -> CoreResult<SubsonicAlbumPage> {
        let cfg = self.subsonic_cfg()?;
        let (album, songs) = self.ytm.subsonic_album(&cfg, album_id.trim()).await?;
        Ok(SubsonicAlbumPage { album, songs })
    }

    pub async fn subsonic_artists(&self) -> CoreResult<Vec<SubsonicArtist>> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_artists(&cfg).await?)
    }

    pub async fn subsonic_artist(&self, id: &str) -> CoreResult<SubsonicArtistPage> {
        let cfg = self.subsonic_cfg()?;
        let (artist, albums) = self.ytm.subsonic_artist(&cfg, id.trim()).await?;
        Ok(SubsonicArtistPage { artist, albums })
    }

    pub async fn subsonic_playlist(&self, id: &str) -> CoreResult<SubsonicPlaylistPage> {
        let cfg = self.subsonic_cfg()?;
        let (playlist, songs) = self.ytm.subsonic_playlist(&cfg, id.trim()).await?;
        Ok(SubsonicPlaylistPage { playlist, songs })
    }

    pub async fn subsonic_random_songs(&self, size: usize) -> CoreResult<Vec<Track>> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_random_songs(&cfg, size.clamp(1, 500)).await?)
    }

    pub async fn subsonic_playlists(&self) -> CoreResult<Vec<SubsonicPlaylist>> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_playlists(&cfg).await?)
    }

    pub fn subsonic_stream_url(&self, song_id: &str) -> CoreResult<String> {
        let cfg = self.subsonic_cfg()?;
        Ok(subsonic_track_stream_url(&cfg, song_id.trim())?)
    }

    pub fn subsonic_resolve_cover_url(&self, cover_ref: &str, size: u32) -> CoreResult<String> {
        let cfg = self.subsonic_cfg()?;
        Ok(subsonic_cover_url(&cfg, cover_ref.trim(), size.clamp(64, 1600))?)
    }

    pub async fn subsonic_scrobble(
        &self,
        song_id: &str,
        time_ms: i64,
        submission: bool,
    ) -> CoreResult<()> {
        let cfg = self.subsonic_cfg()?;
        Ok(self
            .ytm
            .subsonic_scrobble(&cfg, song_id.trim(), time_ms, submission)
            .await?)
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

    pub fn get_sync_status(&self) -> CoreResult<crate::sync::SyncStatus> {
        let row = self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .load_sync_state()?;
        let Some(row) = row else {
            return Ok(crate::sync::SyncStatus::default());
        };
        let doc: crate::sync::SyncDocument =
            serde_json::from_str(&row.doc_json).unwrap_or_default();
        let conflict_count = doc.records.iter().filter(|r| r.versions.len() > 1).count();
        Ok(crate::sync::SyncStatus {
            linked: true,
            device_id: Some(row.device_id),
            counter: row.counter,
            last_sync_ms: row.last_sync_ms,
            record_count: doc.records.len(),
            conflict_count,
        })
    }

    fn record_if_changed(
        doc: &mut crate::sync::SyncDocument,
        device_id: &str,
        counter: &mut u64,
        collection: &str,
        key: &str,
        new_value: crate::sync::SyncValue,
    ) {
        let unchanged = doc
            .records
            .iter()
            .find(|r| r.collection == collection && r.key == key)
            .and_then(crate::sync::resolve_winning_value)
            .is_some_and(|existing| existing == &new_value);
        if !unchanged {
            crate::sync::record_local_change(doc, device_id, counter, collection, key, new_value);
        }
    }

    pub async fn sync_library_and_settings(
        &self,
        secret: &str,
        device_id: &str,
    ) -> CoreResult<crate::sync::SyncReport> {
        let mail = crate::sync::SyncMail::from_encoded_secret(secret)
            .map_err(|e| CoreError::InvalidInput(e.to_string()))?;
        let cfg = self.config.read().await.clone();

        let (mut doc, counter, was_empty) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            let row = db.load_sync_state()?;
            let (mut doc, mut counter) = match row {
                Some(r) => (
                    serde_json::from_str::<crate::sync::SyncDocument>(&r.doc_json)
                        .unwrap_or_default(),
                    r.counter,
                ),
                None => (crate::sync::SyncDocument::default(), 0u64),
            };
            let was_empty = doc.records.is_empty();

            // 1. Export liked tracks with their real liked_at_ms timestamps
            let liked = db.list_liked_with_timestamps().unwrap_or_default();
            let liked_keys: HashSet<String> = liked.iter().map(|(t, _)| t.id.clone()).collect();
            for (t, liked_at_ms) in &liked {
                if let Ok(mut val) = serde_json::to_value(t) {
                    if let Some(obj) = val.as_object_mut() {
                        obj.insert("liked_at_ms".to_string(), serde_json::json!(*liked_at_ms));
                    }
                    Self::record_if_changed(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "likes",
                        &t.id,
                        crate::sync::SyncValue::Present(val),
                    );
                }
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "likes"
                            && !liked_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "likes",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 2a. Export playlist folders (with tombstones on local deletion after first sync)
            let folders = db.list_playlist_folders().unwrap_or_default();
            let folder_keys: HashSet<String> = folders.iter().map(|f| f.id.clone()).collect();
            for fld in &folders {
                if let Ok(val) = serde_json::to_value(fld) {
                    Self::record_if_changed(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "playlist_folders",
                        &fld.id,
                        crate::sync::SyncValue::Present(val),
                    );
                }
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "playlist_folders"
                            && !folder_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "playlist_folders",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 2b. Export local playlists with full Spotify-style metadata (skip Spotify-linked mirrors)
            let playlists = db.list_playlists().unwrap_or_default();
            let playlist_keys: HashSet<String> = playlists
                .iter()
                .filter(|p| p.source.is_none())
                .map(|p| p.id.clone())
                .collect();
            for pl in playlists.iter().filter(|p| p.source.is_none()) {
                let tracks = db.list_playlist_tracks(&pl.id).unwrap_or_default();
                let val = serde_json::json!({
                    "id": pl.id,
                    "name": pl.name,
                    "position": pl.position,
                    "description": pl.description,
                    "cover_url": pl.cover_url,
                    "folder_id": pl.folder_id,
                    "pinned": pl.pinned,
                    "pin_position": pl.pin_position,
                    "tracks": tracks,
                });
                Self::record_if_changed(
                    &mut doc,
                    device_id,
                    &mut counter,
                    "playlists",
                    &pl.id,
                    crate::sync::SyncValue::Present(val),
                );
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "playlists"
                            && !playlist_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "playlists",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 3. Export followed artists (with tombstones on unfollow after first sync)
            let followed = db.list_followed_artists().unwrap_or_default();
            let followed_keys: HashSet<String> =
                followed.iter().map(|a| a.browse_id.clone()).collect();
            for artist in &followed {
                if let Ok(val) = serde_json::to_value(artist) {
                    Self::record_if_changed(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "followed",
                        &artist.browse_id,
                        crate::sync::SyncValue::Present(val),
                    );
                }
            }
            if !was_empty {
                let removed: Vec<String> = doc
                    .records
                    .iter()
                    .filter(|r| {
                        r.collection == "followed"
                            && !followed_keys.contains(&r.key)
                            && matches!(
                                crate::sync::resolve_winning_value(r),
                                Some(crate::sync::SyncValue::Present(_))
                            )
                    })
                    .map(|r| r.key.clone())
                    .collect();
                for k in removed {
                    crate::sync::record_local_change(
                        &mut doc,
                        device_id,
                        &mut counter,
                        "followed",
                        &k,
                        crate::sync::SyncValue::Deleted,
                    );
                }
            }

            // 4. Export allowlisted non-device-specific settings only
            if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(&cfg) {
                for (k, v) in map {
                    if crate::sync::is_syncable_setting(&k) {
                        Self::record_if_changed(
                            &mut doc,
                            device_id,
                            &mut counter,
                            "settings",
                            &k,
                            crate::sync::SyncValue::Present(v),
                        );
                    }
                }
            }

            (doc, counter, was_empty)
        };

        let _ = was_empty;
        let chunks = crate::sync::chunk_document(&doc, crate::sync::SYNC_MAX_CHUNK_BYTES);
        let created_at = (now_ms() / 1000).max(0) as u64;
        let mut outgoing = Vec::with_capacity(chunks.len());
        for (idx, chunk) in chunks.iter().enumerate() {
            if let Ok(ev) = mail.seal_chunk(device_id, idx as u32, chunk, created_at) {
                outgoing.push(ev);
            }
        }

        let mut received_chunks = 0usize;
        let mut pushed_events = 0usize;
        let mut relays_reachable = 0usize;
        for &relay in crate::connect_session::DEFAULT_CONTROL_RELAYS {
            if let Ok((remote_docs, accepted)) =
                crate::sync::exchange_sync_chunks(relay, &mail, &outgoing).await
            {
                relays_reachable += 1;
                pushed_events = pushed_events.max(accepted.len());
                received_chunks += remote_docs.len();
                for remote in remote_docs {
                    if let Ok(merged) = crate::sync::merge_documents(&doc, &remote) {
                        doc = merged;
                    }
                }
            }
        }
        if relays_reachable == 0 {
            return Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "No sync relays reachable; local changes preserved",
            )));
        }

        // Apply winning remote records conservatively into SQLite/config.
        let mut config_changed = false;
        let mut next_cfg = cfg.clone();
        {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            // First pass: ensure playlist_folders exist before assigning playlists to folders
            for rec in &doc.records {
                if rec.collection != "playlist_folders" {
                    continue;
                }
                if let Some(crate::sync::SyncValue::Present(v)) =
                    crate::sync::resolve_winning_value(rec)
                {
                    if let Ok(fld) = serde_json::from_value::<PlaylistFolder>(v.clone()) {
                        let _ = db.create_playlist_folder(
                            &fld.id,
                            &fld.name,
                            fld.parent_id.as_deref(),
                            fld.created_at_ms,
                        );
                        let _ = db.rename_playlist_folder(&fld.id, &fld.name);
                    }
                }
            }
            for rec in &doc.records {
                let Some(val) = crate::sync::resolve_winning_value(rec) else {
                    continue;
                };
                match (rec.collection.as_str(), val) {
                    ("likes", crate::sync::SyncValue::Present(v)) => {
                        if let Ok(track) = serde_json::from_value::<Track>(v.clone()) {
                            let remote_at = v
                                .get("liked_at_ms")
                                .and_then(serde_json::Value::as_i64)
                                .filter(|&ts| ts > 0);
                            if let Some(ts) = remote_at {
                                // Only insert if missing so local newest-liked chronological order is NEVER scrambled!
                                let _ = db.ensure_liked(&track, ts);
                            } else {
                                let _ = db.ensure_liked(&track, now_ms());
                            }
                        }
                    }
                    ("likes", crate::sync::SyncValue::Deleted) => {
                        if let Ok(Some(t)) = db.list_liked().map(|ls| {
                            ls.into_iter().find(|item| item.id == rec.key)
                        }) {
                            let _ = db.set_liked(&t, false, now_ms());
                        }
                    }
                    ("playlists", crate::sync::SyncValue::Present(v)) => {
                        if let (Some(id), Some(name)) = (
                            v.get("id").and_then(serde_json::Value::as_str),
                            v.get("name").and_then(serde_json::Value::as_str),
                        ) {
                            let existing = db.list_playlists().ok().and_then(|list| {
                                list.into_iter().find(|p| p.id == id)
                            });
                            if existing.is_none() {
                                let _ = db.create_playlist(id, name);
                            }
                            let desc = v.get("description").and_then(serde_json::Value::as_str);
                            let cover = v.get("cover_url").and_then(serde_json::Value::as_str);
                            let meta_changed = existing.as_ref().is_none_or(|p| {
                                p.name != name
                                    || (desc.is_some() && p.description.as_deref() != desc)
                                    || (cover.is_some() && p.cover_url.as_deref() != cover)
                            });
                            if meta_changed {
                                let _ = db.update_playlist_details(id, Some(name), desc, cover, now_ms());
                            }
                            if let Some(folder_val) = v.get("folder_id") {
                                let target_folder = folder_val.as_str();
                                if existing.as_ref().is_none_or(|p| p.folder_id.as_deref() != target_folder) {
                                    let _ = db.move_playlist_to_folder(
                                        id,
                                        target_folder,
                                        now_ms(),
                                    );
                                }
                            }
                            if let Some(pinned) = v.get("pinned").and_then(serde_json::Value::as_bool) {
                                if existing.as_ref().is_none_or(|p| p.pinned != pinned) {
                                    let _ = db.set_playlist_pinned(id, pinned, now_ms());
                                }
                            }
                            if let Some(tracks_val) = v.get("tracks") {
                                if let Ok(tracks) =
                                    serde_json::from_value::<Vec<Track>>(tracks_val.clone())
                                {
                                    if !tracks.is_empty() {
                                        let _ = db.replace_playlist_tracks(id, &tracks);
                                    }
                                }
                            }
                        }
                    }
                    ("playlists", crate::sync::SyncValue::Deleted) => {
                        let _ = db.delete_playlist(&rec.key);
                    }
                    ("playlist_folders", crate::sync::SyncValue::Deleted) => {
                        let _ = db.delete_playlist_folder(&rec.key);
                    }
                    ("followed", crate::sync::SyncValue::Present(v)) => {
                        if let Ok(artist) = serde_json::from_value::<FollowedArtist>(v.clone()) {
                            let _ = db.upsert_followed_artist(&artist);
                        }
                    }
                    ("followed", crate::sync::SyncValue::Deleted) => {
                        let _ = db.remove_followed_artist(&rec.key);
                    }
                    ("settings", crate::sync::SyncValue::Present(v)) => {
                        if crate::sync::is_syncable_setting(&rec.key) {
                            if let Ok(serde_json::Value::Object(mut obj)) =
                                serde_json::to_value(&next_cfg)
                            {
                                if obj.get(&rec.key) != Some(v) {
                                    obj.insert(rec.key.clone(), v.clone());
                                    if let Ok(updated) = serde_json::from_value::<AppConfig>(
                                        serde_json::Value::Object(obj),
                                    ) {
                                        next_cfg = updated;
                                        config_changed = true;
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            let last_sync_ms = now_ms();
            let doc_json = serde_json::to_string(&doc).unwrap_or_default();
            let _ = db.save_sync_state(&sonora_db::SyncStateRow {
                device_id: device_id.to_string(),
                counter,
                doc_json,
                last_sync_ms,
                acked_fingerprints: String::new(),
            });
        }

        if config_changed {
            let _ = self.save_config(next_cfg).await;
        }

        let conflicts = doc.records.iter().filter(|r| r.versions.len() > 1).count();
        Ok(crate::sync::SyncReport {
            pushed_events,
            received_chunks,
            merged_records: doc.records.len(),
            conflicts,
            last_sync_ms: now_ms(),
        })
    }

    /// Builds a complete BackupDocument v2 including liked timestamps, folders,
    /// full playlist metadata and ordering, followed artists, multi-year play history
    /// (for exact Wrapped/Replay restoration), Spotify sync mappings, and allowlisted settings.
    pub async fn export_backup_document(&self) -> CoreResult<crate::backup::BackupDocument> {
        let cfg = self.config.read().await.clone();
        let raw_cfg = serde_json::to_value(&cfg).unwrap_or(serde_json::Value::Null);
        let settings = crate::backup::sanitize_backup_settings(&raw_cfg);

        let (liked, liked_timestamps, folders, playlists, followed_artists, play_history, spotify_syncs) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            let liked_with_ts = db.list_liked_with_timestamps()?;
            let mut liked = Vec::with_capacity(liked_with_ts.len());
            let mut liked_timestamps = std::collections::BTreeMap::new();
            for (track, ts) in liked_with_ts {
                liked_timestamps.insert(track.id.clone(), ts);
                liked.push(track);
            }
            let folders = db.list_playlist_folders()?;
            let summaries = db.list_playlists()?;
            let mut playlists = Vec::with_capacity(summaries.len());
            for pl in summaries {
                let tracks = db.list_playlist_tracks(&pl.id)?;
                playlists.push(crate::backup::BackupPlaylist {
                    id: pl.id,
                    name: pl.name,
                    position: pl.position,
                    description: pl.description,
                    cover_url: pl.cover_url,
                    folder_id: pl.folder_id,
                    folder_name: pl.folder_name,
                    source: pl.source,
                    owner_name: pl.owner_name,
                    spotify_revision: pl.spotify_revision,
                    pinned: pl.pinned,
                    pin_position: pl.pin_position,
                    updated_at_ms: pl.updated_at_ms,
                    tracks,
                });
            }
            let followed_artists = db.list_followed_artists()?;
            let play_history = db.list_all_play_history()?;
            let spotify_syncs = db.list_spotify_syncs()?;
            (liked, liked_timestamps, folders, playlists, followed_artists, play_history, spotify_syncs)
        };

        Ok(crate::backup::BackupDocument {
            format: crate::backup::BACKUP_FORMAT_MARKER.into(),
            schema_version: crate::backup::BACKUP_SCHEMA_VERSION,
            exported_at_ms: now_ms(),
            liked,
            liked_timestamps,
            folders,
            playlists,
            followed_artists,
            play_history,
            spotify_syncs,
            settings,
            checksum_sha256: None,
        })
    }

    pub async fn export_backup_json(&self) -> CoreResult<String> {
        let doc = self.export_backup_document().await?;
        crate::backup::serialize_backup(&doc).map_err(CoreError::InvalidInput)
    }

    /// Validates an incoming backup JSON file and compares counts and Wrapped minutes
    /// against the current database without mutating anything.
    pub fn preview_backup_import(
        &self,
        raw_json: &str,
    ) -> CoreResult<crate::backup::BackupPreviewReport> {
        let doc = crate::backup::parse_and_validate_backup(raw_json)
            .map_err(CoreError::InvalidInput)?;
        let incoming = crate::backup::validate_backup_document(&doc)
            .map_err(CoreError::InvalidInput)?;
        let incoming_wrapped_minutes = crate::backup::estimate_wrapped_minutes(&doc.play_history);

        let (
            current_liked_count,
            current_folder_count,
            current_playlist_count,
            current_followed_count,
            current_play_history_count,
            current_spotify_sync_count,
            current_wrapped_minutes,
        ) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            let liked = db.liked_ids()?.len();
            let folders = db.list_playlist_folders()?.len();
            let playlists = db.list_playlists()?.len();
            let followed = db.list_followed_artists()?.len();
            let history = db.list_all_play_history()?;
            let syncs = db.list_spotify_syncs()?.len();
            let mins = crate::backup::estimate_wrapped_minutes(&history);
            (liked, folders, playlists, followed, history.len(), syncs, mins)
        };

        Ok(crate::backup::BackupPreviewReport {
            incoming,
            current_liked_count,
            current_folder_count,
            current_playlist_count,
            current_followed_count,
            current_play_history_count,
            current_spotify_sync_count,
            current_wrapped_minutes,
            incoming_wrapped_minutes,
        })
    }

    /// Validates, snapshots the current SQLite DB (after integrity check), and restores
    /// a backup atomically in either merge or replace mode.
    pub async fn restore_backup_json(
        &self,
        raw_json: &str,
        replace_existing: bool,
    ) -> CoreResult<crate::backup::BackupRestoreReport> {
        let doc = crate::backup::parse_and_validate_backup(raw_json)
            .map_err(CoreError::InvalidInput)?;
        let summary = crate::backup::validate_backup_document(&doc)
            .map_err(CoreError::InvalidInput)?;

        let liked_rows: Vec<(Track, i64)> = doc
            .liked
            .iter()
            .enumerate()
            .map(|(idx, track)| {
                let fallback = doc.exported_at_ms.saturating_sub(idx as i64);
                let ts = doc.liked_timestamps.get(&track.id).copied().unwrap_or(fallback);
                (track.clone(), ts)
            })
            .collect();

        let all_positions_zero = doc.playlists.iter().all(|p| p.position == 0);
        let playlist_rows: Vec<sonora_db::RestorePlaylistRecord> = doc
            .playlists
            .iter()
            .enumerate()
            .map(|(idx, pl)| sonora_db::RestorePlaylistRecord {
                id: pl.id.clone(),
                name: pl.name.clone(),
                position: if all_positions_zero { idx as i64 } else { pl.position },
                description: pl.description.clone(),
                cover_url: pl.cover_url.clone(),
                folder_id: pl.folder_id.clone(),
                folder_name: pl.folder_name.clone(),
                source: pl.source.clone(),
                owner_name: pl.owner_name.clone(),
                spotify_revision: pl.spotify_revision.clone(),
                pinned: pl.pinned,
                pin_position: pl.pin_position,
                updated_at_ms: pl.updated_at_ms,
                tracks: pl.tracks.clone(),
            })
            .collect();

        let backup_dir = self.data_dir.join("backups");
        let snapshot_path = backup_dir.join(format!("pre-restore-{}.db", now_ms()));

        let (counts, pre_restore_snapshot, wrapped_minutes_before, wrapped_minutes_after) = {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.verify_integrity()?;
            let before_history = db.list_all_play_history()?;
            let wrapped_before = crate::backup::estimate_wrapped_minutes(&before_history);
            db.create_snapshot(&snapshot_path)?;
            crate::backup::prune_old_snapshots(&backup_dir, 5);

            let counts = db.restore_backup_atomic(
                &liked_rows,
                &doc.folders,
                &playlist_rows,
                &doc.followed_artists,
                &doc.play_history,
                &doc.spotify_syncs,
                replace_existing,
            )?;

            let after_history = db.list_all_play_history()?;
            let wrapped_after = crate::backup::estimate_wrapped_minutes(&after_history);
            (
                counts,
                Some(snapshot_path.to_string_lossy().to_string()),
                wrapped_before,
                wrapped_after,
            )
        };

        let mut warnings = summary.warnings;
        let mut settings_applied = 0usize;
        if !doc.settings.is_empty() {
            let current_cfg = self.config.read().await.clone();
            if let Ok(mut val) = serde_json::to_value(&current_cfg)
                && let Some(obj) = val.as_object_mut()
            {
                let mut candidate_count = 0usize;
                for (k, v) in &doc.settings {
                    if crate::sync::is_syncable_setting(k) {
                        obj.insert(k.clone(), v.clone());
                        candidate_count += 1;
                    }
                }
                if candidate_count > 0 {
                    match serde_json::from_value::<AppConfig>(val) {
                        Ok(updated) => match self.save_config(updated).await {
                            Ok(_) => settings_applied = candidate_count,
                            Err(e) => warnings.push(format!("Library restored, but settings could not be saved: {e}")),
                        },
                        Err(e) => warnings.push(format!("Library restored, but imported settings were incompatible: {e}")),
                    }
                }
            }
        }

        Ok(crate::backup::BackupRestoreReport {
            replace_existing,
            liked_applied: counts.liked,
            folders_applied: counts.folders,
            playlists_applied: counts.playlists,
            playlist_tracks_applied: counts.playlist_tracks,
            followed_applied: counts.followed_artists,
            play_history_applied: counts.play_history,
            spotify_syncs_applied: counts.spotify_syncs,
            settings_applied,
            skipped_duplicates: counts.skipped_duplicates,
            pre_restore_snapshot,
            wrapped_minutes_before,
            wrapped_minutes_after,
            warnings,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicStatus {
    pub connected: bool,
    pub url: Option<String>,
    pub user: Option<String>,
    pub server_type: Option<String>,
}

impl SubsonicStatus {
    fn from_config(cfg: &SubsonicServerConfig) -> Self {
        Self {
            connected: true,
            url: Some(cfg.url.clone()),
            user: Some(cfg.user.clone()),
            server_type: cfg.server_type.clone(),
        }
    }

    fn disconnected() -> Self {
        Self {
            connected: false,
            url: None,
            user: None,
            server_type: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicAlbumPage {
    pub album: SubsonicAlbum,
    pub songs: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicArtistPage {
    pub artist: SubsonicArtist,
    pub albums: Vec<SubsonicAlbum>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicPlaylistPage {
    pub playlist: SubsonicPlaylist,
    pub songs: Vec<Track>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_cookie_overrides_persisted_cookie_without_writing_it() {
        let dir = std::env::temp_dir().join(format!("sonora_session_{}_{}", std::process::id(), now_ms()));
        let core = SonoraCore::open(&dir).unwrap();
        core.set_ytm_cookie(Some("desktop-cookie")).unwrap();
        core.set_ytm_session_cookie(Some("android-cookie")).unwrap();
        assert_eq!(core.ytm_cookie().unwrap().as_deref(), Some("android-cookie"));
        assert_eq!(core.db.lock().unwrap().get_setting("ytm_cookie").unwrap().as_deref(), Some("desktop-cookie"));
        assert!(core.snapshot().unwrap().ytm_signed_in);
        core.set_ytm_session_cookie(None).unwrap();
        assert_eq!(core.ytm_cookie().unwrap(), None);
        assert!(!core.snapshot().unwrap().ytm_signed_in);
        assert_eq!(core.db.lock().unwrap().get_setting("ytm_cookie").unwrap().as_deref(), Some("desktop-cookie"));
        drop(core);
        let reopened = SonoraCore::open(&dir).unwrap();
        assert_eq!(reopened.ytm_cookie().unwrap().as_deref(), Some("desktop-cookie"));
        drop(reopened);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn session_subsonic_switch_and_disconnect_do_not_write_persisted_server() {
        let dir = std::env::temp_dir().join(format!("sonora_subsonic_session_{}_{}", std::process::id(), now_ms()));
        let core = SonoraCore::open(&dir).unwrap();
        let server = |host: &str| SubsonicServerConfig {
            url: format!("https://{host}.example"), user: "listener".into(), token: "token".into(),
            salt: "salt".into(), server_type: None,
        };
        core.sync_subsonic_config(Some(&server("stored"))).unwrap();
        core.sync_subsonic_session_config(Some(&server("first"))).unwrap();
        assert!(core.subsonic_stream_url("subsonic:track").unwrap().starts_with("https://first.example/"));
        core.sync_subsonic_session_config(Some(&server("second"))).unwrap();
        assert!(core.subsonic_stream_url("subsonic:track").unwrap().starts_with("https://second.example/"));
        assert_eq!(core.db.lock().unwrap().get_subsonic_server().unwrap().unwrap().url, "https://stored.example");
        core.sync_subsonic_session_config(None).unwrap();
        assert!(!core.subsonic_status().unwrap().connected);
        assert!(core.subsonic_stream_url("subsonic:track").is_err());
        drop(core);
        let reopened = SonoraCore::open(&dir).unwrap();
        assert!(reopened.subsonic_stream_url("subsonic:track").unwrap().starts_with("https://stored.example/"));
        drop(reopened);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn updating_seen_releases_never_recreates_an_unfollowed_artist() {
        let dir = std::env::temp_dir().join(format!("sonora_known_{}_{}", std::process::id(), now_ms()));
        let core = SonoraCore::open(&dir).unwrap();
        core.follow_artist("UCtest", "Artist", None, vec!["old".into()]).unwrap();
        core.update_followed_known("UCtest", &["new".into()]).unwrap();
        assert_eq!(core.list_followed_artists().unwrap()[0].known_release_ids, vec!["new"]);
        core.unfollow_artist("UCtest").unwrap();
        core.update_followed_known("UCtest", &["late".into()]).unwrap();
        assert!(core.list_followed_artists().unwrap().is_empty());
        drop(core);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn mk(id: &str, artist: &str) -> Track {
        Track {
            id: id.into(),
            title: format!("Song {id}"),
            artist: artist.into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(180_000),
            duration_text: Some("3:00".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[tokio::test]
    async fn core_initializes_persists_config_likes_queue_and_sleep_timer() {
        let dir = std::env::temp_dir().join(format!("sonora_core_rt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let core = SonoraCore::open(&dir).unwrap();
        let (active, snap) = core
            .play_tracks(vec![mk("t1", "Arijit Singh"), mk("t2", "Badshah")], 0, None, false)
            .unwrap();
        assert_eq!(active.unwrap().id, "t1");
        assert_eq!(snap.items.len(), 2);

        core.set_liked(&mk("t1", "Arijit Singh"), true).unwrap();
        let liked = core.db.lock().unwrap().liked_ids().unwrap();
        assert!(liked.contains("t1"));

        let timer = core
            .set_sleep_timer(SleepTimerState::start_minutes(15, 1_000_000))
            .unwrap();
        assert!(matches!(timer, SleepTimerState::UntilEpochMs { .. }));

        let mut cfg = core.get_config().await;
        cfg.country_code = "IN".into();
        let saved = core.save_config(cfg).await.unwrap();
        assert_eq!(saved.country_code, "IN");

        drop(core);
        let reopened = SonoraCore::open(&dir).unwrap();
        assert_eq!(reopened.get_config().await.country_code, "IN");
        assert!(reopened.db.lock().unwrap().liked_ids().unwrap().contains("t1"));

        reopened
            .record_song_traits("t1", SongTraits::new(Some(128.0), Some(8), Some(true), 0.75, 1))
            .unwrap();
        let reopened_snap = reopened.snapshot_async().await.unwrap();
        assert_eq!(reopened_snap.queue.items.len(), 2);
        assert_eq!(reopened_snap.player.status, PlaybackStatus::Paused);
        let preload = reopened.evaluate_queue_preload(true, false).unwrap();
        assert_eq!(preload.high_bitrate_indices, vec![0]);

        let loaded_traits = SonoraCore::open(&dir)
            .unwrap()
            .get_song_traits("t1")
            .unwrap();
        assert_eq!(loaded_traits.and_then(|t| t.camelot), Some(8));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn backup_v2_exports_restores_clean_and_merges_idempotently_with_wrapped_totals() {
        let src_dir = std::env::temp_dir().join(format!("sonora_bak_src_{}", std::process::id()));
        let dst_dir = std::env::temp_dir().join(format!("sonora_bak_dst_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&src_dir);
        let _ = std::fs::remove_dir_all(&dst_dir);

        let src = SonoraCore::open(&src_dir).unwrap();
        let t1 = mk("vid00000001", "Arijit Singh");
        let t2 = mk("vid00000002", "Halsey");
        let t3 = mk("vid00000003", "Alan Walker");

        {
            let mut db = src.db.lock().unwrap();
            db.set_liked(&t1, true, 1_750_000_000_000).unwrap();
            db.set_liked(&t2, true, 1_760_000_000_000).unwrap();
            db.create_playlist_folder("fld_1", "Workout", None, 1_700_000_000_000).unwrap();
            db.create_playlist("pl_1", "Late Night").unwrap();
            db.update_playlist_details(
                "pl_1",
                Some("Late Night"),
                Some("Atmospheric picks"),
                Some("https://example.com/pl.jpg"),
                1_790_000_000_000,
            ).unwrap();
            db.move_playlist_to_folder("pl_1", Some("fld_1"), 1_790_000_000_000).unwrap();
            db.set_playlist_pinned("pl_1", true, 1_790_000_000_000).unwrap();
            db.replace_playlist_tracks("pl_1", &[t2.clone(), t1.clone()]).unwrap();
            db.upsert_followed_artist(&FollowedArtist {
                browse_id: "UC_ARTIST_1".into(),
                name: "Halsey".into(),
                thumbnail_url: Some("https://example.com/halsey.jpg".into()),
                known_release_ids: vec!["MPRE_1".into()],
                followed_at_ms: 1_740_000_000_000,
            }).unwrap();
            db.upsert_spotify_sync(&SpotifySyncLink {
                id: "sp_link_1".into(),
                source_url: "https://open.spotify.com/playlist/xyz".into(),
                title: "Spotify Import".into(),
                local_playlist_id: "pl_1".into(),
                auto_sync: true,
                last_synced_at_ms: 1_790_000_000_000,
                track_count: 2,
                cover_url: None,
                folder_name: Some("Workout".into()),
                owner_name: Some("Kuber".into()),
                revision: Some("rev42".into()),
                source_count: Some(2),
                unmatched_tracks: vec![],
            }).unwrap();
            // Multi-year play history (2024, 2025, 2026) totaling 12 qualified minutes
            db.record_play(&t1, 1_710_000_000_000, Some(180_000)).unwrap(); // 3 min (2024)
            db.record_play(&t2, 1_745_000_000_000, Some(240_000)).unwrap(); // 4 min (2025)
            db.record_play(&t3, 1_790_000_000_000, Some(300_000)).unwrap(); // 5 min (2026)
            // Short 5-second skip should NOT count toward Wrapped minutes
            db.record_play(&t3, 1_791_000_000_000, Some(5_000)).unwrap();
        }
        let mut cfg = src.get_config().await;
        cfg.country_code = "IN".into();
        let _ = src.save_config(cfg).await.unwrap();

        let exported = src.export_backup_json().await.unwrap();
        // Credentials must never appear in exported backup JSON
        assert!(!exported.contains("ytm_cookie"));
        assert!(!exported.contains("spotify_sp_dc"));

        // Corrupt copy must be rejected
        let tampered = exported.replace("Atmospheric picks", "Tampered picks");
        assert!(src.preview_backup_import(&tampered).is_err());

        // Restore into a clean installation
        let dst = SonoraCore::open(&dst_dir).unwrap();
        let preview = dst.preview_backup_import(&exported).unwrap();
        assert_eq!(preview.incoming.schema_version, 2);
        assert!(preview.incoming.checksum_verified);
        assert_eq!(preview.incoming.liked_count, 2);
        assert_eq!(preview.incoming.folder_count, 1);
        assert_eq!(preview.incoming.playlist_count, 1);
        assert_eq!(preview.incoming.playlist_track_count, 2);
        assert_eq!(preview.incoming.play_history_count, 4);
        assert_eq!(preview.incoming.spotify_sync_count, 1);
        assert_eq!(preview.incoming_wrapped_minutes, 12);
        assert_eq!(preview.current_wrapped_minutes, 0);

        let report = dst.restore_backup_json(&exported, true).await.unwrap();
        assert_eq!(report.liked_applied, 2);
        assert_eq!(report.folders_applied, 1);
        assert_eq!(report.playlists_applied, 1);
        assert_eq!(report.playlist_tracks_applied, 2);
        assert_eq!(report.play_history_applied, 4);
        assert_eq!(report.spotify_syncs_applied, 1);
        assert_eq!(report.wrapped_minutes_before, 0);
        assert_eq!(report.wrapped_minutes_after, 12);
        let snap_path = report.pre_restore_snapshot.clone().expect("pre-restore snapshot");
        assert!(std::path::Path::new(&snap_path).is_file());
        let snap_db = sonora_db::SonoraDb::open(std::path::Path::new(&snap_path)).unwrap();
        snap_db.verify_integrity().unwrap();
        drop(snap_db);
        assert_eq!(dst.get_config().await.country_code, "IN");

        // Verify exact playlist track order, metadata, folder, pinning, and history
        {
            let db = dst.db.lock().unwrap();
            db.verify_integrity().unwrap();
            let ordered = db.list_playlist_tracks("pl_1").unwrap();
            assert_eq!(ordered.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["vid00000002", "vid00000001"]);
            let pls = db.list_playlists().unwrap();
            assert_eq!(pls[0].description.as_deref(), Some("Atmospheric picks"));
            assert!(pls[0].pinned);
            assert_eq!(pls[0].folder_id.as_deref(), Some("fld_1"));
            assert_eq!(db.list_spotify_syncs().unwrap()[0].revision.as_deref(), Some("rev42"));
            let liked_order = db.list_liked_with_timestamps().unwrap();
            assert_eq!(liked_order[0].0.id, "vid00000002");
            assert_eq!(liked_order[1].0.id, "vid00000001");
            assert_eq!(db.list_all_play_history().unwrap().len(), 4);
        }

        // Repeated merge import must be 100% idempotent with zero duplication
        let merge_report = dst.restore_backup_json(&exported, false).await.unwrap();
        assert_eq!(merge_report.liked_applied, 0);
        assert_eq!(merge_report.playlist_tracks_applied, 0);
        assert_eq!(merge_report.play_history_applied, 0);
        assert_eq!(merge_report.wrapped_minutes_after, 12);
        assert!(merge_report.skipped_duplicates >= 8);

        let _ = std::fs::remove_dir_all(&src_dir);
        let _ = std::fs::remove_dir_all(&dst_dir);
    }

    #[tokio::test]
    async fn persisted_queue_survives_reopen_paused_and_previous_restart_preserves_status() {
        let dir = std::env::temp_dir().join(format!(
            "sonora_core_queue_persist_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);

        {
            let core = SonoraCore::open(&dir).expect("open core");
            core.play_tracks_with_options(
                vec![mk("t1", "A"), mk("t2", "B"), mk("t3", "C")],
                1,
                Some("PL_PERSIST".into()),
                false,
                false,
                false,
                11,
            )
            .unwrap();
            core.enqueue_next(vec![mk("t_next", "N")]).unwrap();
            core.set_playback_status(PlaybackStatus::Playing, Some(45_000))
                .unwrap();

            // Restarting current track past 3s preserves Playing status and resets position to 0.
            let (outcome, snap) = core.previous_track(45_000).unwrap();
            assert!(matches!(outcome, StepPreviousOutcome::RestartCurrent(_)));
            let st = core.player_state().unwrap();
            assert_eq!(st.status, PlaybackStatus::Playing);
            assert_eq!(st.position_ms, 0);
            assert_eq!(st.epoch, snap.epoch);

            core.set_playback_status(PlaybackStatus::Paused, Some(45_000))
                .unwrap();
        }

        let reopened = SonoraCore::open(&dir).expect("reopen core");
        let snap = reopened.snapshot_async().await.expect("snapshot");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(snap.queue.items.len(), 4);
        assert_eq!(snap.queue.current_index, Some(1));
        assert_eq!(snap.queue.items[1].track.id, "t2");
        assert_eq!(snap.queue.items[2].track.id, "t_next");
        assert_eq!(snap.player.status, PlaybackStatus::Paused);
        assert_eq!(snap.player.position_ms, 45_000);
        assert!(snap.queue.epoch >= 1);
        assert!(snap.queue.revision >= 1);
    }

    #[tokio::test]
    async fn android_backup_restores_on_windows_and_corrupt_backup_leaves_db_untouched() {
        let dir = std::env::temp_dir().join(format!(
            "sonora_android_to_win_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let core = SonoraCore::open(&dir).expect("open core");

        let android_backup = r#"{
            "app": "Sonora",
            "version": 1,
            "settings": {"theme": "dark"},
            "history": [
                {"videoId": "vid00000010", "title": "Night Drive", "artist": "Artist X", "durationText": "3:00", "playedAt": 1790000000000, "listenedMs": 180000, "fromAccount": false}
            ],
            "library": {
                "liked": [{"videoId": "vid00000010", "title": "Night Drive", "artist": "Artist X", "durationText": "3:00"}],
                "playlists": [
                    {"id": "apl_mix", "name": "Mobile Mix", "createdAt": 1789000000000, "songs": [{"videoId": "vid00000010", "title": "Night Drive", "artist": "Artist X", "durationText": "3:00"}]}
                ]
            }
        }"#;

        let report = core.restore_backup_json(android_backup, true).await.expect("restore android");
        assert_eq!(report.liked_applied, 1);
        assert_eq!(report.playlists_applied, 1);
        assert_eq!(report.play_history_applied, 1);
        assert_eq!(report.wrapped_minutes_after, 3);

        // Tampered or truncated backup must fail without touching existing restored data.
        assert!(core.restore_backup_json(r#"{"app":"Sonora","version":1"#, true).await.is_err());
        let db = core.db.lock().unwrap();
        assert_eq!(db.liked_ids().unwrap().len(), 1);
        assert_eq!(db.list_playlists().unwrap().len(), 1);
        assert_eq!(db.list_all_play_history().unwrap().len(), 1);
        drop(db);

        // Repeated merge is idempotent (zero duplicate rows).
        let merge = core.restore_backup_json(android_backup, false).await.expect("merge android");
        assert_eq!(merge.liked_applied, 0);
        assert_eq!(merge.play_history_applied, 0);
        assert_eq!(merge.wrapped_minutes_after, 3);

        // Explicit playlist position 0 must survive when other playlists have non-zero positions.
        let mut exported_doc = core.export_backup_document().await.unwrap();
        exported_doc.playlists.push(crate::backup::BackupPlaylist {
            id: "apl_two".into(),
            name: "Second".into(),
            position: 2,
            description: None,
            cover_url: None,
            folder_id: None,
            folder_name: None,
            source: None,
            owner_name: None,
            spotify_revision: None,
            pinned: false,
            pin_position: 0,
            updated_at_ms: 1789000000001,
            tracks: vec![],
        });
        exported_doc.playlists[0].position = 0;
        let stamped = crate::backup::serialize_backup(&exported_doc).unwrap();
        core.restore_backup_json(&stamped, true).await.unwrap();
        let restored_pls = core.db.lock().unwrap().list_playlists().unwrap();
        let p0 = restored_pls.iter().find(|p| p.id == "apl_mix").unwrap();
        let p2 = restored_pls.iter().find(|p| p.id == "apl_two").unwrap();
        assert_eq!(p0.position, 0);
        assert_eq!(p2.position, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
