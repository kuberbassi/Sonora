use crate::downloads::DownloadedPlayback;
use crate::player_state::{PlaybackStatus, SleepTimerState};
use crate::runtime::{now_ms, SonoraCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sonora_config::AppConfig;
use sonora_dsp::AutoEqEntry;
use sonora_mix::{AutomixOptions, Ending, Opening, SongTraits};
use sonora_model::{SubsonicServerConfig, Track};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use tokio::runtime::Runtime;

const CORE_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");

/// Opaque FFI handle owning a `SonoraCore` instance and dedicated multi-threaded Tokio runtime.
pub struct SonoraHandle {
    core: SonoraCore,
    tokio: Runtime,
}

#[derive(Debug, Serialize)]
struct FfiEnvelope<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ok_json<T: Serialize>(data: T) -> String {
    serde_json::to_string(&FfiEnvelope {
        ok: true,
        data: Some(data),
        error: None,
    })
    .unwrap_or_else(|e| err_json(e.to_string()))
}

fn err_json(msg: impl Into<String>) -> String {
    serde_json::to_string(&FfiEnvelope::<Value> {
        ok: false,
        data: None,
        error: Some(msg.into()),
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"serialization error"}"#.to_string())
}

fn into_raw_c_string(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(cs) => cs.into_raw(),
        Err(_) => CString::new(r#"{"ok":false,"error":"interior nul byte"}"#)
            .expect("static CString")
            .into_raw(),
    }
}

unsafe fn read_c_str<'a>(ptr: *const c_char) -> Result<&'a str, String> {
    if ptr.is_null() {
        return Err("null string pointer".to_string());
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map_err(|e| format!("invalid utf-8: {e}"))
}

#[derive(Debug, Deserialize)]
struct PlayTracksArgs {
    tracks: Vec<Track>,
    #[serde(default)]
    start_index: usize,
    origin_playlist_id: Option<String>,
    #[serde(default)]
    smart_available: bool,
}

#[derive(Debug, Deserialize)]
struct TracksArg {
    tracks: Vec<Track>,
}

#[derive(Debug, Deserialize)]
struct IndexArg {
    index: usize,
}

#[derive(Debug, Deserialize)]
struct MoveArg {
    from: usize,
    to: usize,
}

#[derive(Debug, Deserialize)]
struct BoolArg {
    #[serde(default)]
    auto_advance: bool,
}

#[derive(Debug, Deserialize)]
struct PositionArg {
    position_ms: u64,
}

#[derive(Debug, Deserialize)]
struct SeedArg {
    #[serde(default = "default_seed")]
    seed: u64,
}

fn default_seed() -> u64 {
    now_ms().unsigned_abs()
}

#[derive(Debug, Deserialize)]
struct QueryArg {
    query: String,
}

#[derive(Debug, Deserialize)]
struct PodcastQueryArg {
    query: String,
    #[serde(default)]
    country: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BrowseArg {
    browse_id: String,
}

#[derive(Debug, Deserialize)]
struct LyricsArg {
    video_id: Option<String>,
    title: String,
    artist: String,
    album: Option<String>,
    duration_s: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct StreamArg {
    video_id: String,
    title: Option<String>,
    artist: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SetLikeArg {
    track: Track,
    liked: bool,
}

#[derive(Debug, Deserialize)]
struct PathArg {
    path: String,
}

#[derive(Debug, Deserialize)]
struct SinceArg {
    since_ms: i64,
}

#[derive(Debug, Deserialize)]
struct StatusArg {
    status: PlaybackStatus,
    position_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct SleepTimerArg {
    mode: String,
    minutes: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct PreloadEvalArg {
    #[serde(default)]
    unmetered: bool,
    #[serde(default)]
    boost: bool,
}

#[derive(Debug, Deserialize)]
struct OriginImpressionArg {
    origin_key: String,
    #[serde(default)]
    started: bool,
}

#[derive(Debug, Deserialize)]
struct RecordTraitsArg {
    video_id: String,
    traits: SongTraits,
}

#[derive(Debug, Deserialize)]
struct VideoIdArg {
    video_id: String,
}

#[derive(Debug, Deserialize)]
struct PlanAutomixArg {
    duration_ms: i64,
    #[serde(default)]
    ending: Option<Ending>,
    #[serde(default)]
    opening: Option<Opening>,
    #[serde(default)]
    options: AutomixOptions,
}

#[derive(Debug, Deserialize)]
struct SmartDownloadsEvalArg {
    #[serde(default)]
    mix_tracks: Vec<Vec<Track>>,
    #[serde(default = "default_smart_limit")]
    limit: usize,
    #[serde(default)]
    hide_explicit: bool,
}

fn default_smart_limit() -> usize {
    50
}

#[derive(Debug, Deserialize)]
struct DownloadPlaybackArg {
    track_id: String,
    choice: DownloadedPlayback,
    #[serde(default)]
    online: bool,
    #[serde(default)]
    metered: bool,
    #[serde(default)]
    only_if_better: bool,
    #[serde(default)]
    best_stream_kbps: u32,
}

#[derive(Debug, Deserialize)]
struct AutoEqSearchArg {
    query: String,
    #[serde(default = "default_autoeq_limit")]
    limit: usize,
}

#[derive(Debug, Deserialize)]
struct RecordPlayArg {
    track: Track,
    played_at_ms: Option<i64>,
    heard_ms: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct ListenOutcomeArg {
    track: Track,
    heard_ms: i64,
    played_at_ms: Option<i64>,
    length_ms: Option<i64>,
    #[serde(default)]
    from_autoplay: bool,
    #[serde(default)]
    upcoming_autoplay: Vec<Track>,
}

fn default_autoeq_limit() -> usize {
    60
}

#[derive(Debug, Deserialize)]
struct ShowIdArg {
    show_id: String,
}

#[derive(Debug, Deserialize)]
struct TokenArg {
    continuation_token: String,
}

#[derive(Debug, Deserialize)]
struct ImportFollowedArtistsArg {
    artists: Vec<sonora_model::FollowedArtist>,
}

#[derive(Debug, Deserialize)]
struct UpdateFollowedKnownArg {
    browse_id: String,
    known_release_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FollowArtistArg {
    browse_id: String,
    name: String,
    #[serde(default)]
    thumbnail_url: Option<String>,
    #[serde(default)]
    known_release_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct SubsonicConnectArg {
    address: String,
    user: String,
    #[serde(default)]
    password: String,
}

fn default_subsonic_list_type() -> String {
    "newest".to_string()
}

fn default_subsonic_size() -> usize {
    40
}

fn default_subsonic_cover_size() -> u32 {
    600
}

fn default_one_usize() -> usize {
    1
}

#[derive(Debug, Deserialize)]
struct SubsonicAlbumsArg {
    #[serde(default = "default_subsonic_list_type")]
    list_type: String,
    #[serde(default = "default_subsonic_size")]
    size: usize,
}

#[derive(Debug, Deserialize)]
struct AlbumIdArg {
    album_id: String,
}

#[derive(Debug, Deserialize)]
struct SongIdArg {
    song_id: String,
}

#[derive(Debug, Deserialize)]
struct SubsonicCoverArg {
    cover_ref: String,
    #[serde(default = "default_subsonic_cover_size")]
    size: u32,
}

#[derive(Debug, Deserialize)]
struct SubsonicScrobbleArg {
    song_id: String,
    time_ms: i64,
    #[serde(default)]
    submission: bool,
}

#[derive(Debug, Deserialize)]
struct AudiobooksSearchArg {
    #[serde(default)]
    query: Option<String>,
    #[serde(default = "default_one_usize")]
    page: usize,
}

#[derive(Debug, Deserialize)]
struct IdArg {
    id: String,
}

#[derive(Debug, Deserialize)]
struct ChapterIdArg {
    chapter_id: String,
}

#[derive(Debug, Deserialize)]
struct CookieArg {
    #[serde(default)]
    cookie: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SyncSubsonicArg {
    #[serde(default)]
    config: Option<SubsonicServerConfig>,
}

fn dispatch_inner(handle: &SonoraHandle, action: &str, payload: &str) -> Result<Value, String> {
    let payload_str = if payload.trim().is_empty() { "{}" } else { payload };
    match action {
        "snapshot" => {
            let snap = handle
                .tokio
                .block_on(handle.core.snapshot_async())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(snap).map_err(|e| e.to_string())
        }
        "get_config" => {
            let cfg = handle.tokio.block_on(handle.core.get_config());
            serde_json::to_value(cfg).map_err(|e| e.to_string())
        }
        "save_config" => {
            let next: AppConfig =
                serde_json::from_str(payload_str).map_err(|e| format!("invalid config: {e}"))?;
            let saved = handle
                .tokio
                .block_on(handle.core.save_config(next))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(saved).map_err(|e| e.to_string())
        }
        "play_tracks" => {
            let args: PlayTracksArgs =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (active, snap) = handle
                .core
                .play_tracks(
                    args.tracks,
                    args.start_index,
                    args.origin_playlist_id,
                    args.smart_available,
                )
                .map_err(|e| e.to_string())?;
            Ok(json!({ "active": active, "queue": snap }))
        }
        "enqueue_next" => {
            let args: TracksArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let snap = handle
                .core
                .enqueue_next(args.tracks)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(snap).map_err(|e| e.to_string())
        }
        "enqueue_last" => {
            let args: TracksArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let snap = handle
                .core
                .enqueue_last(args.tracks)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(snap).map_err(|e| e.to_string())
        }
        "next_track" => {
            let args: BoolArg = serde_json::from_str(payload_str).unwrap_or(BoolArg { auto_advance: false });
            let (track, snap) = handle
                .core
                .next_track(args.auto_advance)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "track": track, "queue": snap }))
        }
        "previous_track" => {
            let args: PositionArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (outcome, snap) = handle
                .core
                .previous_track(args.position_ms)
                .map_err(|e| e.to_string())?;
            let restarted = matches!(outcome, crate::queue::StepPreviousOutcome::RestartCurrent(_));
            let track = match outcome {
                crate::queue::StepPreviousOutcome::RestartCurrent(t)
                | crate::queue::StepPreviousOutcome::Switched(_, t) => Some(t),
                crate::queue::StepPreviousOutcome::Empty => None,
            };
            Ok(json!({ "restarted": restarted, "track": track, "queue": snap }))
        }
        "cycle_repeat" => {
            let (repeat, snap) = handle.core.cycle_repeat().map_err(|e| e.to_string())?;
            Ok(json!({ "repeat": repeat, "queue": snap }))
        }
        "toggle_shuffle" => {
            let args: SeedArg =
                serde_json::from_str(payload_str).unwrap_or_else(|_| SeedArg { seed: default_seed() });
            let (shuffle_mode, snap) = handle
                .core
                .toggle_shuffle(args.seed)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "shuffle_mode": shuffle_mode, "queue": snap }))
        }
        "remove_queue_item" => {
            let args: IndexArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (changed, snap) = handle
                .core
                .remove_queue_item(args.index)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "changed_active": changed, "queue": snap }))
        }
        "move_queue_item" => {
            let args: MoveArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (moved, snap) = handle
                .core
                .move_queue_item(args.from, args.to)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "moved": moved, "queue": snap }))
        }
        "clear_upcoming" => {
            let (removed, snap) = handle.core.clear_upcoming().map_err(|e| e.to_string())?;
            Ok(json!({ "removed": removed, "queue": snap }))
        }
        "jump_to_index" => {
            let args: IndexArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (track, snap) = handle
                .core
                .jump_to_index(args.index)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "track": track, "queue": snap }))
        }
        "set_playback_status" => {
            let args: StatusArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let st = handle
                .core
                .set_playback_status(args.status, args.position_ms)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(st).map_err(|e| e.to_string())
        }
        "set_sleep_timer" => {
            let args: SleepTimerArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let state = match args.mode.as_str() {
                "off" => SleepTimerState::Off,
                "end_of_track" => SleepTimerState::EndOfTrack,
                "minutes" => SleepTimerState::start_minutes(args.minutes.unwrap_or(15), now_ms()),
                other => return Err(format!("unknown sleep timer mode: {other}")),
            };
            let out = handle
                .core
                .set_sleep_timer(state)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(out).map_err(|e| e.to_string())
        }
        "search_all" => {
            let args: QueryArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.search_all(&args.query))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "browse" => {
            let args: BrowseArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.browse(&args.browse_id))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "fetch_lyrics" => {
            let args: LyricsArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.fetch_lyrics(
                    args.video_id.as_deref(),
                    &args.title,
                    &args.artist,
                    args.album.as_deref(),
                    args.duration_s,
                ))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "resolve_stream" => {
            let args: StreamArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.resolve_stream(
                    &args.video_id,
                    args.title.as_deref(),
                    args.artist.as_deref(),
                ))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "set_liked" => {
            let args: SetLikeArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle
                .core
                .set_liked(&args.track, args.liked)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "liked": args.liked }))
        }
        "record_play" => {
            let args: RecordPlayArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle
                .core
                .record_play_entry(&args.track, args.played_at_ms, args.heard_ms)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "recorded": true }))
        }
        "migrate_android_history" => {
            let entries: Vec<sonora_db::PlayEntry> = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let imported = handle.core.migrate_android_history(&entries).map_err(|e| e.to_string())?;
            Ok(json!({ "imported": imported }))
        }
        "connect_play_mail_author" | "connect_play_mail_seal" | "connect_play_mail_open" => {
            #[derive(Deserialize)]
            struct Args {
                secret: String,
                #[serde(default)]
                box_data: Option<crate::connect::PlaysBox>,
                #[serde(default)]
                created_at: Option<u64>,
                #[serde(default)]
                event: Option<crate::connect::NostrEvent>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|_| "Invalid Connect payload".to_string())?;
            let mail = crate::connect::PlayMail::from_encoded_secret(&args.secret).map_err(|e| e.to_string())?;
            match action {
                "connect_play_mail_author" => Ok(json!(mail.author())),
                "connect_play_mail_seal" => {
                    let b = args.box_data.ok_or("Missing Connect box")?;
                    let event = mail.seal(&b, args.created_at.ok_or("Missing Connect timestamp")?).map_err(|e| e.to_string())?;
                    serde_json::to_value(event).map_err(|e| e.to_string())
                }
                _ => {
                    let event = args.event.ok_or("Missing Connect event")?;
                    let b = mail.open(&event).map_err(|e| e.to_string())?;
                    serde_json::to_value(b).map_err(|e| e.to_string())
                }
            }
        }
        "connect_group_tag" | "connect_group_seal" | "connect_group_open" => {
            #[derive(Deserialize)]
            struct Args { secret: String, text: Option<String> }
            let args: Args = serde_json::from_str(payload_str).map_err(|_| "Invalid Connect group payload".to_string())?;
            let group = crate::connect::GroupCipher::from_encoded_secret(&args.secret).map_err(|e| e.to_string())?;
            match action {
                "connect_group_tag" => Ok(json!(group.tag)),
                "connect_group_seal" => Ok(json!(group.seal(&args.text.ok_or("Missing Connect text")?).map_err(|e| e.to_string())?)),
                _ => Ok(json!(group.open(&args.text.ok_or("Missing Connect text")?).map_err(|e| e.to_string())?)),
            }
        }
        "connect_event_sign" => {
            #[derive(Deserialize)]
            struct Args { key: String, kind: u32, tags: Vec<Vec<String>>, content: String, created_at: u64 }
            let args: Args = serde_json::from_str(payload_str).map_err(|_| "Invalid Connect event payload".to_string())?;
            let event = crate::connect::NostrEvent::sign_device_event(&args.key, args.kind, args.tags, args.content, args.created_at).map_err(|e| e.to_string())?;
            serde_json::to_value(event).map_err(|e| e.to_string())
        }
        "connect_event_verify" => {
            let event: crate::connect::NostrEvent = serde_json::from_str(payload_str).map_err(|_| "Invalid Connect event".to_string())?;
            Ok(json!(event.verify().is_ok()))
        }
        "record_listen_outcome" => {
            let args: ListenOutcomeArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let reordered = handle
                .core
                .record_listen_outcome(
                    &args.track,
                    args.heard_ms,
                    args.length_ms,
                    args.from_autoplay,
                    args.upcoming_autoplay,
                    args.played_at_ms,
                )
                .map_err(|e| e.to_string())?;
            serde_json::to_value(reordered).map_err(|e| e.to_string())
        }
        "list_playlists" => {
            let list = handle.core.list_playlists().map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "project_android_library" => {
            let projection: sonora_db::AndroidLibraryProjection = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle.core.project_android_library(&projection).map_err(|e| e.to_string())?;
            Ok(json!({"projected": true}))
        }
        "playlist_unique_append" => {
            #[derive(Deserialize)]
            struct Args { existing: Vec<String>, incoming: Vec<String> }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!(sonora_db::unique_append_indices(&args.existing, &args.incoming)))
        }
        "plan_account_listens" => {
            #[derive(Deserialize)]
            struct Args { existing: Vec<crate::account_history::HistoryIdentity>, sections: Vec<crate::account_history::HistorySection>, now: i64, today: i64 }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            if args.existing.len() > 100_000 || args.today > args.now || args.now.saturating_sub(args.today) > 90_000_000 || args.sections.iter().map(|s| s.tracks.len()).sum::<usize>() > 10_000 {
                return Err("Invalid account history input".into());
            }
            serde_json::to_value(crate::account_history::plan_account_listens(&args.existing, &args.sections, args.now, args.today)).map_err(|e| e.to_string())
        }
        "replay_stats" => {
            let args: SinceArg =
                serde_json::from_str(payload_str).unwrap_or(SinceArg { since_ms: 0 });
            let stats = handle
                .core
                .replay_stats(args.since_ms)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(stats).map_err(|e| e.to_string())
        }
        "list_local_library" => {
            let lib = handle.core.list_local_library().map_err(|e| e.to_string())?;
            serde_json::to_value(lib).map_err(|e| e.to_string())
        }
        "add_local_folder" => {
            let args: PathArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let lib = handle
                .tokio
                .block_on(handle.core.add_local_folder(&args.path))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(lib).map_err(|e| e.to_string())
        }
        "remove_local_folder" => {
            let args: PathArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let lib = handle
                .core
                .remove_local_folder(&args.path)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(lib).map_err(|e| e.to_string())
        }
        "scan_local_folders" => {
            let lib = handle
                .tokio
                .block_on(handle.core.scan_local_folders())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(lib).map_err(|e| e.to_string())
        }
        "fetch_home_recommendations" => {
            let bundle = handle
                .tokio
                .block_on(handle.core.fetch_home_recommendations())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(bundle).map_err(|e| e.to_string())
        }
        "evaluate_queue_preload" => {
            let args: PreloadEvalArg = serde_json::from_str(payload_str)
                .unwrap_or(PreloadEvalArg { unmetered: false, boost: false });
            let plan = handle
                .core
                .evaluate_queue_preload(args.unmetered, args.boost)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(plan).map_err(|e| e.to_string())
        }
        "record_origin_impression" => {
            let args: OriginImpressionArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let factor = handle
                .core
                .record_origin_impression(&args.origin_key, args.started)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "factor": factor }))
        }
        "record_song_traits" => {
            let args: RecordTraitsArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle
                .core
                .record_song_traits(&args.video_id, args.traits)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "saved": true }))
        }
        "get_song_traits" => {
            let args: VideoIdArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let traits = handle
                .core
                .get_song_traits(&args.video_id)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(traits).map_err(|e| e.to_string())
        }
        "plan_automix" => {
            let args: PlanAutomixArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let plan = handle.core.plan_automix(
                args.duration_ms,
                args.ending.as_ref(),
                args.opening.as_ref(),
                &args.options,
            );
            serde_json::to_value(plan).map_err(|e| e.to_string())
        }
        "evaluate_smart_downloads" => {
            let args: SmartDownloadsEvalArg = serde_json::from_str(payload_str)
                .unwrap_or(SmartDownloadsEvalArg {
                    mix_tracks: Vec::new(),
                    limit: 50,
                    hide_explicit: false,
                });
            let list = handle
                .core
                .evaluate_smart_download_candidates(
                    &args.mix_tracks,
                    args.limit,
                    args.hide_explicit,
                )
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "evaluate_download_playback" => {
            let args: DownloadPlaybackArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let use_file = handle
                .core
                .evaluate_download_playback_policy(
                    &args.track_id,
                    args.choice,
                    args.online,
                    args.metered,
                    args.only_if_better,
                    args.best_stream_kbps,
                )
                .map_err(|e| e.to_string())?;
            Ok(json!({ "use_file": use_file }))
        }
        "autoeq_search" => {
            let args: AutoEqSearchArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let list = handle
                .tokio
                .block_on(handle.core.search_autoeq(&args.query, args.limit))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "autoeq_load" => {
            let entry: AutoEqEntry =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let profile = handle
                .tokio
                .block_on(handle.core.load_autoeq_profile(&entry))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(profile).map_err(|e| e.to_string())
        }
        "browse_podcast_show" => {
            let args: ShowIdArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let page = handle
                .tokio
                .block_on(handle.core.browse_podcast_show(&args.show_id))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(page).map_err(|e| e.to_string())
        }
        "search_rss_podcasts" => {
            let args: PodcastQueryArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let list = handle
                .tokio
                .block_on(handle.core.search_rss_podcasts_for_country(&args.query, args.country.as_deref()))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "open_comment_thread" => {
            let args: VideoIdArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let thread = handle
                .tokio
                .block_on(handle.core.open_comment_thread(&args.video_id))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(thread).map_err(|e| e.to_string())
        }
        "fetch_comment_page" => {
            let args: TokenArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let page = handle
                .tokio
                .block_on(handle.core.fetch_comment_page(&args.continuation_token))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(page).map_err(|e| e.to_string())
        }
        "migrate_android_followed_artists" => {
            let args: ImportFollowedArtistsArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let imported = handle.core.migrate_android_followed_artists(&args.artists).map_err(|e| e.to_string())?;
            Ok(json!({ "imported": imported }))
        }
        "follow_artist" => {
            let args: FollowArtistArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let list = handle
                .core
                .follow_artist(
                    &args.browse_id,
                    &args.name,
                    args.thumbnail_url,
                    args.known_release_ids,
                )
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "update_followed_known" => {
            let args: UpdateFollowedKnownArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle.core.update_followed_known(&args.browse_id, &args.known_release_ids).map_err(|e| e.to_string())?;
            Ok(json!({ "processed": true }))
        }
        "unfollow_artist" => {
            let args: BrowseArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let list = handle
                .core
                .unfollow_artist(&args.browse_id)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "list_followed_artists" => {
            let list = handle
                .core
                .list_followed_artists()
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "check_followed_releases" => {
            let alerts = handle
                .tokio
                .block_on(handle.core.check_followed_releases())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(alerts).map_err(|e| e.to_string())
        }
        "set_ytm_session_cookie" => {
            let payload: Value = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            if payload.get("cookie").is_none() {
                return Err("cookie field is required".to_string());
            }
            let args: CookieArg = serde_json::from_value(payload).map_err(|e| e.to_string())?;
            handle.core.set_ytm_session_cookie(args.cookie.as_deref()).map_err(|e| e.to_string())?;
            Ok(json!({ "updated": true }))
        }
        "set_ytm_cookie" => {
            let args: CookieArg =
                serde_json::from_str(payload_str).unwrap_or(CookieArg { cookie: None });
            handle
                .core
                .set_ytm_cookie(args.cookie.as_deref())
                .map_err(|e| e.to_string())?;
            Ok(json!({ "saved": true }))
        }
        "sync_subsonic_session_config" => {
            let payload: Value = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            if payload.get("config").is_none() {
                return Err("config field is required".to_string());
            }
            let args: SyncSubsonicArg = serde_json::from_value(payload).map_err(|e| e.to_string())?;
            let status = handle.core.sync_subsonic_session_config(args.config.as_ref()).map_err(|e| e.to_string())?;
            serde_json::to_value(status).map_err(|e| e.to_string())
        }
        "sync_subsonic_config" => {
            let args: SyncSubsonicArg =
                serde_json::from_str(payload_str).unwrap_or(SyncSubsonicArg { config: None });
            let status = handle
                .core
                .sync_subsonic_config(args.config.as_ref())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(status).map_err(|e| e.to_string())
        }
        "subsonic_connect" => {
            let args: SubsonicConnectArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let status = handle
                .tokio
                .block_on(handle.core.subsonic_connect(
                    &args.address,
                    &args.user,
                    &args.password,
                ))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(status).map_err(|e| e.to_string())
        }
        "subsonic_disconnect" => {
            let status = handle.core.subsonic_disconnect().map_err(|e| e.to_string())?;
            serde_json::to_value(status).map_err(|e| e.to_string())
        }
        "subsonic_status" => {
            let status = handle.core.subsonic_status().map_err(|e| e.to_string())?;
            serde_json::to_value(status).map_err(|e| e.to_string())
        }
        "subsonic_search" => {
            let args: QueryArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.subsonic_search(&args.query))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_albums" => {
            let args: SubsonicAlbumsArg = serde_json::from_str(payload_str).unwrap_or(
                SubsonicAlbumsArg {
                    list_type: default_subsonic_list_type(),
                    size: default_subsonic_size(),
                },
            );
            let res = handle
                .tokio
                .block_on(handle.core.subsonic_albums(&args.list_type, args.size))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_album" => {
            let args: AlbumIdArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.subsonic_album(&args.album_id))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_artists" => {
            let res = handle
                .tokio
                .block_on(handle.core.subsonic_artists())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_artist" => {
            let args: IdArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle.tokio.block_on(handle.core.subsonic_artist(&args.id)).map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_playlist" => {
            let args: IdArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle.tokio.block_on(handle.core.subsonic_playlist(&args.id)).map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_random_songs" => {
            let args: SubsonicAlbumsArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle.tokio.block_on(handle.core.subsonic_random_songs(args.size)).map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_playlists" => {
            let res = handle
                .tokio
                .block_on(handle.core.subsonic_playlists())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "subsonic_stream_url" => {
            let args: SongIdArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let url = handle
                .core
                .subsonic_stream_url(&args.song_id)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "url": url }))
        }
        "subsonic_resolve_cover_url" => {
            let args: SubsonicCoverArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let url = handle
                .core
                .subsonic_resolve_cover_url(&args.cover_ref, args.size)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "url": url }))
        }
        "subsonic_scrobble" => {
            let args: SubsonicScrobbleArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle
                .tokio
                .block_on(
                    handle
                        .core
                        .subsonic_scrobble(&args.song_id, args.time_ms, args.submission),
                )
                .map_err(|e| e.to_string())?;
            Ok(json!({ "scrobbled": true }))
        }
        "search_audiobooks" => {
            let args: AudiobooksSearchArg = serde_json::from_str(payload_str).unwrap_or(
                AudiobooksSearchArg {
                    query: None,
                    page: 1,
                },
            );
            let res = handle
                .tokio
                .block_on(handle.core.search_audiobooks(args.query.as_deref(), args.page))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "fetch_audiobook" => {
            let args: IdArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.fetch_audiobook(&args.id))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "audiobook_chapter_url" => {
            let args: ChapterIdArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "url": handle.core.audiobook_chapter_url(&args.chapter_id) }))
        }
        other => Err(format!("unknown sonora-core action: {other}")),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_version() -> *const c_char {
    CORE_VERSION.as_ptr() as *const c_char
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_init(data_dir: *const c_char) -> *mut SonoraHandle {
    let Ok(dir_str) = (unsafe { read_c_str(data_dir) }) else {
        return std::ptr::null_mut();
    };
    let Ok(tokio) = Runtime::new() else {
        return std::ptr::null_mut();
    };
    let Ok(core) = SonoraCore::open(Path::new(dir_str)) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(SonoraHandle { core, tokio }))
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_free(handle: *mut SonoraHandle) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_snapshot_json(handle: *mut SonoraHandle) -> *mut c_char {
    if handle.is_null() {
        return into_raw_c_string(err_json("null handle"));
    }
    let h = unsafe { &*handle };
    let body = match dispatch_inner(h, "snapshot", "{}") {
        Ok(val) => ok_json(val),
        Err(msg) => err_json(msg),
    };
    into_raw_c_string(body)
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_dispatch_json(
    handle: *mut SonoraHandle,
    action: *const c_char,
    payload_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() {
        return into_raw_c_string(err_json("null handle"));
    }
    let h = unsafe { &*handle };
    let action_str = match unsafe { read_c_str(action) } {
        Ok(s) => s,
        Err(e) => return into_raw_c_string(err_json(e)),
    };
    let payload_str = if payload_json.is_null() {
        "{}"
    } else {
        match unsafe { read_c_str(payload_json) } {
            Ok(s) => s,
            Err(e) => return into_raw_c_string(err_json(e)),
        }
    };
    let body = match dispatch_inner(h, action_str, payload_str) {
        Ok(val) => ok_json(val),
        Err(msg) => err_json(msg),
    };
    into_raw_c_string(body)
}

#[unsafe(no_mangle)]
pub extern "C" fn sonora_core_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_abi_roundtrips_snapshot_play_shuffle_and_handles_nulls() {
        assert!(sonora_core_init(std::ptr::null()).is_null());

        let dir = std::env::temp_dir().join(format!("sonora_ffi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dir_c = CString::new(dir.to_string_lossy().as_ref()).unwrap();

        let handle = sonora_core_init(dir_c.as_ptr());
        assert!(!handle.is_null());

        let act_play = CString::new("play_tracks").unwrap();
        let payload = CString::new(
            r#"{
              "tracks":[
                {"id":"a","title":"One","artist":"Artist 1","artist_id":null,"album_name":null,"album_id":null,"duration_ms":120000,"duration_text":"2:00","thumbnail_url":null,"is_explicit":false,"queue_source":null},
                {"id":"b","title":"Two","artist":"Artist 2","artist_id":null,"album_name":null,"album_id":null,"duration_ms":150000,"duration_text":"2:30","thumbnail_url":null,"is_explicit":false,"queue_source":null}
              ],
              "start_index": 0,
              "smart_available": true
            }"#,
        )
        .unwrap();

        let resp_ptr = sonora_core_dispatch_json(handle, act_play.as_ptr(), payload.as_ptr());
        let resp_str = unsafe { CStr::from_ptr(resp_ptr) }.to_str().unwrap().to_owned();
        sonora_core_string_free(resp_ptr);

        let parsed: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["data"]["active"]["id"], "a");
        assert_eq!(parsed["data"]["queue"]["items"].as_array().unwrap().len(), 2);

        let snap_ptr = sonora_core_snapshot_json(handle);
        let snap_str = unsafe { CStr::from_ptr(snap_ptr) }.to_str().unwrap().to_owned();
        sonora_core_string_free(snap_ptr);
        let snap: Value = serde_json::from_str(&snap_str).unwrap();
        assert_eq!(snap["ok"], true);
        assert_eq!(snap["data"]["player"]["status"], "Buffering");

        let call = |action: &str, body: &str| -> Value {
            let a = CString::new(action).unwrap();
            let b = CString::new(body).unwrap();
            let ptr = sonora_core_dispatch_json(handle, a.as_ptr(), b.as_ptr());
            let s = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_owned();
            sonora_core_string_free(ptr);
            serde_json::from_str(&s).unwrap()
        };

        let session = call("set_ytm_session_cookie", r#"{"cookie":"session-only"}"#);
        assert_eq!(session["ok"], true);
        let bad_session = call("set_ytm_session_cookie", "{}");
        assert_eq!(bad_session["ok"], false);
        let snap_ptr = sonora_core_snapshot_json(handle);
        let snapshot: Value = serde_json::from_str(unsafe { CStr::from_ptr(snap_ptr) }.to_str().unwrap()).unwrap();
        sonora_core_string_free(snap_ptr);
        assert_eq!(snapshot["data"]["ytm_signed_in"], true);
        let signed_out = call("set_ytm_session_cookie", r#"{"cookie":null}"#);
        assert_eq!(signed_out["ok"], true);

        let traits_saved = call(
            "record_song_traits",
            r#"{"video_id":"a","traits":{"bpm":124.0,"camelot":8,"minor":true,"energy":0.7,"reads":1}}"#,
        );
        assert_eq!(traits_saved["ok"], true);

        let traits_read = call("get_song_traits", r#"{"video_id":"a"}"#);
        assert_eq!(traits_read["data"]["camelot"], 8);

        let preload = call("evaluate_queue_preload", r#"{"unmetered":true,"boost":false}"#);
        assert_eq!(preload["ok"], true);
        assert_eq!(preload["data"]["high_bitrate_indices"], json!([0]));

        let mix = call("plan_automix", r#"{"duration_ms":180000}"#);
        assert_eq!(mix["ok"], true);
        assert_eq!(mix["data"]["out_end_ms"], 180000);

        let rec = call(
            "record_play",
            r#"{"track":{"id":"a","title":"One","artist":"Artist 1","artist_id":null,"album_name":null,"album_id":null,"duration_ms":120000,"duration_text":"2:00","thumbnail_url":null,"is_explicit":false,"queue_source":null},"played_at_ms":1700000000000,"heard_ms":95000}"#,
        );
        assert_eq!(rec["ok"], true);

        let replay = call("replay_stats", r#"{"since_ms":0}"#);
        assert_eq!(replay["ok"], true);
        assert_eq!(replay["data"]["total_plays"], 1);

        let migration = r#"[{"track":{"id":"legacy","title":"Legacy","artist":"Artist","is_explicit":false},"played_at_ms":1700000010000,"heard_ms":45000}]"#;
        assert_eq!(call("migrate_android_history", migration)["data"]["imported"], true);
        assert_eq!(call("migrate_android_history", migration)["data"]["imported"], false);
        assert_eq!(call("replay_stats", r#"{"since_ms":0}"#)["data"]["total_plays"], 2);
        let projection = json!({"likes": [{"track": {"id":"liked-test","title":"Liked","artist":"Artist","is_explicit":false},"liked_at_ms":20}], "playlists": [{"id":"android-list","name":"Android list","tracks":[{"id":"track-test","title":"Track","artist":"Artist","is_explicit":false}]}]});
        assert_eq!(call("project_android_library", &projection.to_string())["data"]["projected"], true);
        assert_eq!(call("list_playlists", "{}")["data"][0]["id"], "android-list");
        assert_eq!(call("playlist_unique_append", r#"{"existing":["a"],"incoming":["a","b","b","c"]}"#)["data"], json!([1,3]));
        let history = json!({"existing": [], "sections": [{"title":"Today","tracks":[{"id":"history-track","title":"Track","artist":"Artist","is_explicit":false,"duration_ms":120000}]}], "now": 1800043200000i64, "today":1800000000000i64});
        let planned = call("plan_account_listens", &history.to_string());
        assert_eq!(planned["data"][0]["track"]["id"], "history-track");
        assert_eq!(planned["data"][0]["heard_ms"], 120000);
        let control: Value = serde_json::from_str(include_str!("../../../web/app/src/connect/vectors.json")).unwrap();
        let group = call("connect_group_tag", &json!({"secret": control["secret"]}).to_string());
        assert_eq!(group["data"], control["tag"]);
        let opened_control = call("connect_group_open", &json!({"secret": control["secret"], "text": control["sealed"]}).to_string());
        assert_eq!(opened_control["data"], control["plain"]);
        let signed_control = call("connect_event_sign", &json!({"key": control["secret"], "kind": 21421, "tags": [["t", control["tag"]]], "content": control["sealed"], "created_at": 1800000000}).to_string());
        assert_eq!(signed_control["ok"], true);
        assert_eq!(call("connect_event_verify", &signed_control["data"].to_string())["data"], true);
        let vector: Value = serde_json::from_str(include_str!("../../../web/app/src/connect/playsVectors.json")).unwrap();
        let args = json!({"secret": vector["secret"], "event": vector["event"]});
        let opened = call("connect_play_mail_open", &args.to_string());
        assert_eq!(opened["ok"], true);
        let sealed = call("connect_play_mail_seal", &json!({"secret": vector["secret"], "box_data": opened["data"], "created_at": 1800000000}).to_string());
        assert_eq!(sealed["ok"], true);
        assert_eq!(call("connect_play_mail_open", &json!({"secret": vector["secret"], "event": sealed["data"]}).to_string())["data"], opened["data"]);

        let sub_session = call("sync_subsonic_session_config", r#"{"config":{"url":"https://music.example","user":"test","token":"sample","salt":"sample","server_type":null}}"#);
        assert_eq!(sub_session["data"]["connected"], true);
        let bad_sub_session = call("sync_subsonic_session_config", "{}");
        assert_eq!(bad_sub_session["ok"], false);
        assert_eq!(call("subsonic_status", "{}")["data"]["connected"], true);
        assert_eq!(call("sync_subsonic_session_config", r#"{"config":null}"#)["data"]["connected"], false);

        let sub_status = call("subsonic_status", "{}");
        assert_eq!(sub_status["ok"], true);
        assert_eq!(sub_status["data"]["connected"], false);

        let followed = call(
            "follow_artist",
            r#"{"browse_id":"UCartist1","name":"Test Artist","known_release_ids":["MPREb_1"]}"#,
        );
        assert_eq!(followed["ok"], true);
        assert_eq!(followed["data"].as_array().unwrap().len(), 1);

        let unfollowed = call("unfollow_artist", r#"{"browse_id":"UCartist1"}"#);
        assert_eq!(unfollowed["ok"], true);
        assert!(unfollowed["data"].as_array().unwrap().is_empty());

        let invalid = call("migrate_android_followed_artists", r#"{"artists":[{"browse_id":"","name":"Bad","followed_at_ms":1}]}"#);
        assert_eq!(invalid["ok"], false);
        let migration = call("migrate_android_followed_artists", r#"{"artists":[{"browse_id":"UClegacy","name":"Legacy","thumbnail_url":null,"known_release_ids":["release"],"followed_at_ms":42}]}"#);
        assert_eq!(migration["data"]["imported"], true);
        let imported = call("list_followed_artists", "{}");
        assert_eq!(imported["data"][0]["known_release_ids"], json!(["release"]));
        assert_eq!(imported["data"][0]["followed_at_ms"], 42);
        assert_eq!(call("migrate_android_followed_artists", r#"{"artists":[]}"#)["data"]["imported"], false);
        let known = call("update_followed_known", r#"{"browse_id":"UClegacy","known_release_ids":["next"]}"#);
        assert_eq!(known["ok"], true);
        assert_eq!(call("list_followed_artists", "{}")["data"][0]["known_release_ids"], json!(["next"]));
        assert_eq!(call("unfollow_artist", r#"{"browse_id":"UClegacy"}"#)["ok"], true);
        assert_eq!(call("update_followed_known", r#"{"browse_id":"UClegacy","known_release_ids":["late"]}"#)["ok"], true);
        assert!(call("list_followed_artists", "{}")["data"].as_array().unwrap().is_empty());

        let chapter_url = call(
            "audiobook_chapter_url",
            r#"{"chapter_id":"book:pride_prejudice/ch01.mp3"}"#,
        );
        assert_eq!(
            chapter_url["data"]["url"],
            "https://archive.org/download/pride_prejudice/ch01.mp3"
        );

        let unknown_act = CString::new("nope").unwrap();
        let err_ptr = sonora_core_dispatch_json(handle, unknown_act.as_ptr(), std::ptr::null());
        let err_str = unsafe { CStr::from_ptr(err_ptr) }.to_str().unwrap().to_owned();
        sonora_core_string_free(err_ptr);
        let err_val: Value = serde_json::from_str(&err_str).unwrap();
        assert_eq!(err_val["ok"], false);

        sonora_core_free(handle);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
