use crate::contract::{extract_epoch, ContractDescriptor, ContractEnvelope, ContractError};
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

fn ok_json<T: Serialize>(data: T, epoch: Option<u64>) -> String {
    serde_json::to_string(&ContractEnvelope::ok(data, epoch))
        .unwrap_or_else(|e| err_json(e.to_string(), epoch))
}

fn err_json(msg: impl Into<String>, epoch: Option<u64>) -> String {
    serde_json::to_string(&ContractEnvelope::err(ContractError::from_message(msg), epoch))
        .unwrap_or_else(|_| {
            r#"{"v":1,"ok":false,"error":"serialization error","error_info":{"code":"internal","message":"serialization error","retryable":false}}"#.to_string()
        })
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
        "contract_info" => {
            serde_json::to_value(ContractDescriptor::current()).map_err(|e| e.to_string())
        }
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
        "connect_play_mail_author" | "connect_play_mail_tag" | "connect_play_mail_seal" | "connect_play_mail_open" => {
            #[derive(Deserialize)]
            struct Args {
                secret: String,
                #[serde(default)]
                device: Option<String>,
                #[serde(default)]
                day: Option<String>,
                #[serde(default)]
                part: Option<u32>,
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
                "connect_play_mail_tag" => {
                    let dev = args.device.ok_or("Missing Connect device")?;
                    let day = args.day.ok_or("Missing Connect day")?;
                    let part = args.part.ok_or("Missing Connect part")?;
                    Ok(json!(mail.tag_for(&dev, &day, part).map_err(|e| e.to_string())?))
                }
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
        "connect_guard_reset" => {
            #[derive(Deserialize, Default)]
            struct Args {
                #[serde(default)]
                my_id: Option<String>,
            }
            let args: Args = serde_json::from_str(payload_str).unwrap_or_default();
            let mut guards = handle
                .core
                .connect_guards
                .lock()
                .map_err(|_| "connect guard lock poisoned".to_string())?;
            if let Some(id) = args.my_id.filter(|s| !s.is_empty()) {
                guards.remove(&id);
            } else {
                guards.clear();
            }
            Ok(json!({ "reset": true }))
        }
        "connect_guard_accept" => {
            #[derive(Deserialize)]
            struct Args { my_id: String, msg_json: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|_| "Invalid Connect guard payload".to_string())?;
            let msg = crate::connect_session::ConnectMsg::decode(&args.msg_json)
                .ok_or_else(|| "Invalid Connect message".to_string())?;
            let decision = handle
                .core
                .connect_guards
                .lock()
                .map_err(|_| "connect guard lock poisoned".to_string())?
                .entry(args.my_id.clone())
                .or_default()
                .accept(&args.my_id, &msg);
            Ok(json!({ "decision": decision, "kind": msg.kind_name() }))
        }
        "connect_active_device" => {
            #[derive(Deserialize)]
            struct Args {
                my_id: String,
                #[serde(default)]
                mine: Option<crate::connect_session::LocalSnapshot>,
                #[serde(default)]
                mine_at: i64,
                #[serde(default)]
                others: Vec<crate::connect_session::RemoteDevice>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|_| "Invalid Connect active payload".to_string())?;
            let active_id = crate::connect_session::select_active_device(
                &args.my_id,
                args.mine.as_ref(),
                args.mine_at,
                &args.others,
            );
            Ok(json!({ "active_id": active_id }))
        }
        "connect_fit_msg" => {
            #[derive(Deserialize)]
            struct Args {
                secret: String,
                msg_json: String,
                #[serde(default = "default_connect_limit")]
                limit: usize,
            }
            fn default_connect_limit() -> usize { crate::connect_session::MAX_SEALED }
            let args: Args = serde_json::from_str(payload_str).map_err(|_| "Invalid Connect fit payload".to_string())?;
            let cipher = crate::connect::GroupCipher::from_encoded_secret(&args.secret).map_err(|e| e.to_string())?;
            let msg = crate::connect_session::ConnectMsg::decode(&args.msg_json)
                .ok_or_else(|| "Invalid Connect message".to_string())?;
            let sealed = crate::connect_session::fit_sealed(&msg, &cipher, args.limit).map_err(|e| e.to_string())?;
            Ok(json!({ "sealed": sealed }))
        }
        "sync_status" => {
            let status = handle.core.get_sync_status().map_err(|e| e.to_string())?;
            serde_json::to_value(status).map_err(|e| e.to_string())
        }
        "sync_seal_chunk" => {
            #[derive(Deserialize)]
            struct Args {
                secret: String,
                device_id: String,
                chunk_index: u32,
                doc_json: String,
                created_at: u64,
            }
            let args: Args = serde_json::from_str(payload_str)
                .map_err(|_| "Invalid sync seal payload".to_string())?;
            let mail = crate::sync::SyncMail::from_encoded_secret(&args.secret)
                .map_err(|e| e.to_string())?;
            let doc: crate::sync::SyncDocument = serde_json::from_str(&args.doc_json)
                .map_err(|_| "Invalid sync document".to_string())?;
            let ev = mail
                .seal_chunk(&args.device_id, args.chunk_index, &doc, args.created_at)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(ev).map_err(|e| e.to_string())
        }
        "sync_open_chunk" => {
            #[derive(Deserialize)]
            struct Args {
                secret: String,
                event: crate::connect::NostrEvent,
            }
            let args: Args = serde_json::from_str(payload_str)
                .map_err(|_| "Invalid sync open payload".to_string())?;
            let mail = crate::sync::SyncMail::from_encoded_secret(&args.secret)
                .map_err(|e| e.to_string())?;
            let doc = mail.open_chunk(&args.event).map_err(|e| e.to_string())?;
            serde_json::to_value(doc).map_err(|e| e.to_string())
        }
        "sync_merge_documents" => {
            #[derive(Deserialize)]
            struct Args {
                local_json: String,
                remote_json: String,
            }
            let args: Args = serde_json::from_str(payload_str)
                .map_err(|_| "Invalid sync merge payload".to_string())?;
            let local: crate::sync::SyncDocument = serde_json::from_str(&args.local_json)
                .map_err(|_| "Invalid local sync document".to_string())?;
            let remote: crate::sync::SyncDocument = serde_json::from_str(&args.remote_json)
                .map_err(|_| "Invalid remote sync document".to_string())?;
            let merged =
                crate::sync::merge_documents(&local, &remote).map_err(|e| e.to_string())?;
            serde_json::to_value(merged).map_err(|e| e.to_string())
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
        "list_playlist_folders" => {
            let folders = handle.core.list_playlist_folders().map_err(|e| e.to_string())?;
            serde_json::to_value(folders).map_err(|e| e.to_string())
        }
        "backup_validate" => {
            let doc = crate::backup::parse_and_validate_backup(payload_str)?;
            let summary = crate::backup::validate_backup_document(&doc)?;
            serde_json::to_value(summary).map_err(|e| e.to_string())
        }
        "parse_music_link" => {
            #[derive(Deserialize)]
            struct Args { url: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            serde_json::to_value(sonora_ytm::links::parse_music_link(&args.url))
                .map_err(|e| e.to_string())
        }
        "external_link_in_text" => {
            #[derive(Deserialize)]
            struct Args { text: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "url": sonora_ytm::links::external_link_in_text(&args.text) }))
        }
        "parse_unitune_found" => {
            #[derive(Deserialize)]
            struct Args { body: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            serde_json::to_value(sonora_ytm::links::parse_unitune_found(&args.body))
                .map_err(|e| e.to_string())
        }
        "parse_unitune_platforms" => {
            #[derive(Deserialize)]
            struct Args { body: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            serde_json::to_value(sonora_ytm::links::parse_unitune_platforms(&args.body))
                .map_err(|e| e.to_string())
        }
        "addon_validate_manifest" => {
            let manifest = crate::addons::parse_manifest(payload_str)?;
            serde_json::to_value(manifest).map_err(|e| e.to_string())
        }
        "tg_valid_id" => {
            #[derive(Deserialize)]
            struct Args { text: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "id": crate::telegram::valid_telegram_api_id(&args.text) }))
        }
        "tg_valid_hash" => {
            #[derive(Deserialize)]
            struct Args { text: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "hash": crate::telegram::valid_telegram_api_hash(&args.text) }))
        }
        "smart_download_allowed" => {
            #[derive(Deserialize)]
            struct Args {
                enabled: bool,
                wifi: bool,
                charging: bool,
                battery: i32,
                minimum: i32,
                free_bytes: u64,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({
                "allowed": crate::downloads::smart_download_allowed(
                    args.enabled,
                    args.wifi,
                    args.charging,
                    args.battery,
                    args.minimum,
                    args.free_bytes,
                )
            }))
        }
        "trait_tempo_gap" => {
            #[derive(Deserialize)]
            struct Args { a: f32, b: f32 }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "gap": sonora_mix::traits::tempo_gap(args.a, args.b) }))
        }
        "trait_key_steps" => {
            #[derive(Deserialize)]
            struct Args { a: u8, a_minor: bool, b: u8, b_minor: bool }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "steps": sonora_mix::traits::key_steps(args.a, args.a_minor, args.b, args.b_minor) }))
        }
        "trait_roughness" => {
            #[derive(Deserialize)]
            struct Args {
                from: Option<sonora_mix::traits::SongTraits>,
                to: Option<sonora_mix::traits::SongTraits>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "roughness": sonora_mix::traits::roughness(args.from.as_ref(), args.to.as_ref()) }))
        }
        "releases_diff" => {
            #[derive(Deserialize)]
            struct Args {
                known_ids: Vec<String>,
                current_ids: Vec<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let followed = sonora_model::FollowedArtist {
                browse_id: String::new(),
                name: String::new(),
                thumbnail_url: None,
                known_release_ids: args.known_ids,
                followed_at_ms: 0,
            };
            let current: Vec<sonora_model::ShelfItem> = args
                .current_ids
                .into_iter()
                .map(|id| sonora_model::ShelfItem {
                    title: String::new(),
                    subtitle: String::new(),
                    thumbnail_url: None,
                    browse_id: Some(id),
                    video_id: None,
                    playlist_id: None,
                    is_artist: false,
                    is_video: false,
                    is_explicit: false,
                    params: None,
                })
                .collect();
            let (fresh, known) = sonora_ytm::releases::diff_artist_releases(&followed, &current);
            let fresh_ids: Vec<String> = fresh.into_iter().filter_map(|i| i.browse_id).collect();
            Ok(json!({ "fresh_ids": fresh_ids, "known": known }))
        }
        "tg_parse_id" => {
            let args: IdArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(match crate::telegram::parse_telegram_track_id(&args.id) {
                Some((chat_id, message_id)) => json!({ "valid": true, "chat_id": chat_id, "message_id": message_id }),
                None => json!({ "valid": false }),
            })
        }
        "tg_cache_filename" => {
            #[derive(Deserialize)]
            struct Args { file_unique_id: String, ext: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "filename": crate::telegram::telegram_cache_filename(&args.file_unique_id, &args.ext) }))
        }
        "together_valid_code" => {
            #[derive(Deserialize)]
            struct Args { code: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "valid": crate::together::is_valid_room_code(&args.code) }))
        }
        "together_parse_code" => {
            #[derive(Deserialize)]
            struct Args { text: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "code": crate::together::parse_room_code(&args.text) }))
        }
        "eq_presets" => {
            let mut map = serde_json::Map::new();
            for (name, bands) in sonora_dsp::eq::GRAPHIC_EQ_PRESETS {
                map.insert((*name).to_string(), json!(bands));
            }
            Ok(Value::Object(map))
        }
        "should_report_youtube_play" => {
            #[derive(Deserialize)]
            struct Args { video_id: String, heard_ms: i64, duration_ms: i64 }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "report": crate::account_history::should_report_youtube_play(&args.video_id, args.heard_ms, args.duration_ms) }))
        }
        "album_bare_title" => {
            #[derive(Deserialize)]
            struct Args { title: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "title": sonora_model::album_bare_title(&args.title) }))
        }
        "album_same_title" => {
            #[derive(Deserialize)]
            struct Args { a: String, b: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "same": sonora_model::album_same_title(&args.a, &args.b) }))
        }
        "album_from_title" => {
            #[derive(Deserialize)]
            struct Args { title: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "from": sonora_model::album_from_title(&args.title) }))
        }
        "album_shares_artist" => {
            #[derive(Deserialize)]
            struct Args { theirs: String, ours: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "shares": sonora_model::album_shares_artist(&args.theirs, &args.ours) }))
        }
        "together_pack_voice" => {
            #[derive(Deserialize)]
            struct Args { frames: Vec<Vec<u8>> }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let packed = crate::together::pack_voice_frames(&args.frames)?;
            Ok(json!({ "packed": packed }))
        }
        "together_unpack_voice" => {
            #[derive(Deserialize)]
            struct Args { data: Vec<u8> }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let frames = crate::together::unpack_voice_frames(&args.data)
                .ok_or_else(|| "invalid voice frame packet".to_string())?;
            Ok(json!({ "frames": frames }))
        }
        "addon_parse_flac_info" => {
            #[derive(Deserialize)]
            struct Args { header_bytes: Vec<u8> }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let info = crate::addons::parse_flac_streaminfo(&args.header_bytes)?;
            serde_json::to_value(info).map_err(|e| e.to_string())
        }
        "recognize_fingerprint" => {
            #[derive(Deserialize)]
            struct Args { samples: Vec<f32>, sample_rate_hz: u32 }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let fp = crate::recognize::extract_fingerprint(&args.samples, args.sample_rate_hz)?;
            serde_json::to_value(fp).map_err(|e| e.to_string())
        }
        "android_negotiate_output" => {
            #[derive(Deserialize)]
            struct Args {
                source_rate_hz: u32,
                source_bits: u8,
                prefer_exclusive: bool,
                prefer_usb_direct: bool,
                caps: crate::android_audio::AndroidAudioCaps,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let plan = crate::android_audio::negotiate_android_output(
                args.source_rate_hz,
                args.source_bits,
                args.prefer_exclusive,
                args.prefer_usb_direct,
                &args.caps,
            );
            serde_json::to_value(plan).map_err(|e| e.to_string())
        }
        "create_playlist_folder" => {
            #[derive(Deserialize)]
            struct Args {
                name: String,
                #[serde(default)]
                parent_id: Option<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let folders = handle
                .core
                .create_playlist_folder(&args.name, args.parent_id.as_deref())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(folders).map_err(|e| e.to_string())
        }
        "rename_playlist_folder" => {
            #[derive(Deserialize)]
            struct Args {
                id: String,
                name: String,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let folders = handle
                .core
                .rename_playlist_folder(&args.id, &args.name)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(folders).map_err(|e| e.to_string())
        }
        "delete_playlist_folder" => {
            let args: IdArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (folders, playlists) = handle
                .core
                .delete_playlist_folder(&args.id)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "folders": folders, "playlists": playlists }))
        }
        "reorder_playlist_folders" => {
            #[derive(Deserialize)]
            struct Args {
                folder_ids: Vec<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let folders = handle
                .core
                .reorder_playlist_folders(&args.folder_ids)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(folders).map_err(|e| e.to_string())
        }
        "move_playlist_to_folder" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_id: String,
                #[serde(default)]
                folder_id: Option<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let playlists = handle
                .core
                .move_playlist_to_folder(&args.playlist_id, args.folder_id.as_deref())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(playlists).map_err(|e| e.to_string())
        }
        "set_playlist_pinned" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_id: String,
                pinned: bool,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let playlists = handle
                .core
                .set_playlist_pinned(&args.playlist_id, args.pinned)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(playlists).map_err(|e| e.to_string())
        }
        "reorder_playlists" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_ids: Vec<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let playlists = handle
                .core
                .reorder_playlists(&args.playlist_ids)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(playlists).map_err(|e| e.to_string())
        }
        "update_playlist_details" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_id: String,
                #[serde(default)]
                name: Option<String>,
                #[serde(default)]
                description: Option<String>,
                #[serde(default)]
                cover_url: Option<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let playlists = handle
                .core
                .update_playlist_details(
                    &args.playlist_id,
                    args.name.as_deref(),
                    args.description.as_deref(),
                    args.cover_url.as_deref(),
                )
                .map_err(|e| e.to_string())?;
            serde_json::to_value(playlists).map_err(|e| e.to_string())
        }
        "reorder_playlist_tracks" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_id: String,
                from_index: usize,
                to_index: usize,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let tracks = handle
                .core
                .reorder_playlist_tracks(&args.playlist_id, args.from_index, args.to_index)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(tracks).map_err(|e| e.to_string())
        }
        "add_tracks_to_playlist" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_id: String,
                tracks: Vec<sonora_model::Track>,
                #[serde(default = "default_true")]
                skip_duplicates: bool,
            }
            fn default_true() -> bool {
                true
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (added, playlists) = handle
                .core
                .add_tracks_to_playlist(&args.playlist_id, &args.tracks, args.skip_duplicates)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "added": added, "playlists": playlists }))
        }
        "remove_tracks_from_playlist" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_id: String,
                positions: Vec<usize>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let (removed, tracks) = handle
                .core
                .remove_tracks_from_playlist(&args.playlist_id, &args.positions)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "removed": removed, "tracks": tracks }))
        }
        "duplicate_playlist" => {
            #[derive(Deserialize)]
            struct Args {
                playlist_id: String,
                #[serde(default)]
                new_name: Option<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let playlists = handle
                .core
                .duplicate_local_playlist(&args.playlist_id, args.new_name.as_deref())
                .map_err(|e| e.to_string())?;
            serde_json::to_value(playlists).map_err(|e| e.to_string())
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
        "fetch_radio_stations" => {
            #[derive(Deserialize)]
            struct Args { #[serde(default)] query: Option<String> }
            let args: Args = serde_json::from_str(payload_str).unwrap_or(Args { query: None });
            let list = handle
                .tokio
                .block_on(handle.core.ytm.fetch_radio_stations(args.query.as_deref()))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "sponsorblock_hash_prefix" => {
            let args: VideoIdArg = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            Ok(json!({ "prefix": crate::sponsorblock_hash_prefix(&args.video_id) }))
        }
        "sponsorblock_parse_prefix" => {
            #[derive(Deserialize)]
            struct Args { body: String, video_id: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let list = sonora_ytm::lyrics::parse_sponsorblock_prefix_response(&args.body, &args.video_id);
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "fetch_sponsorblock" => {
            #[derive(Deserialize)]
            struct Args {
                video_id: String,
                #[serde(default)]
                categories: Vec<String>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let cats = if args.categories.is_empty() {
                vec!["music_offtopic".to_string(), "intro".to_string(), "outro".to_string()]
            } else {
                args.categories
            };
            let prefix = crate::sponsorblock_hash_prefix(&args.video_id);
            let list = handle
                .tokio
                .block_on(handle.core.ytm.fetch_sponsorblock_by_prefix(&prefix, &args.video_id, &cats))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "lastfm_start_auth" => {
            #[derive(Deserialize)]
            struct Args { api_key: String, secret: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.ytm.lastfm_start_auth(&args.api_key, &args.secret))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "lastfm_finish_auth" => {
            #[derive(Deserialize)]
            struct Args { api_key: String, secret: String, token: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let res = handle
                .tokio
                .block_on(handle.core.ytm.lastfm_finish_auth(&args.api_key, &args.secret, &args.token))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "lastfm_now_playing" => {
            #[derive(Deserialize)]
            struct Args {
                api_key: String,
                secret: String,
                session_key: String,
                track: Track,
                #[serde(default)]
                duration_s: Option<u64>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle
                .tokio
                .block_on(handle.core.ytm.lastfm_now_playing(
                    &args.api_key,
                    &args.secret,
                    &args.session_key,
                    &args.track,
                    args.duration_s,
                ))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true }))
        }
        "lastfm_scrobble" => {
            #[derive(Deserialize)]
            struct Args {
                api_key: String,
                secret: String,
                session_key: String,
                track: Track,
                timestamp_s: u64,
                #[serde(default)]
                duration_s: Option<u64>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle
                .tokio
                .block_on(handle.core.ytm.lastfm_scrobble(
                    &args.api_key,
                    &args.secret,
                    &args.session_key,
                    &args.track,
                    args.timestamp_s,
                    args.duration_s,
                ))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true }))
        }
        "listenbrainz_validate" => {
            #[derive(Deserialize)]
            struct Args { token: String }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let user = handle
                .tokio
                .block_on(handle.core.ytm.listenbrainz_validate(&args.token))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "user_name": user }))
        }
        "listenbrainz_submit" => {
            #[derive(Deserialize)]
            struct Args {
                token: String,
                track: Track,
                #[serde(default)]
                timestamp_s: Option<u64>,
                #[serde(default)]
                duration_ms: Option<u64>,
            }
            let args: Args = serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            handle
                .tokio
                .block_on(handle.core.ytm.listenbrainz_submit(
                    &args.token,
                    &args.track,
                    args.timestamp_s,
                    args.duration_ms,
                ))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true }))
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
        return into_raw_c_string(err_json("null handle", None));
    }
    let h = unsafe { &*handle };
    let body = match dispatch_inner(h, "snapshot", "{}") {
        Ok(val) => ok_json(val, None),
        Err(msg) => err_json(msg, None),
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
        return into_raw_c_string(err_json("null handle", None));
    }
    let h = unsafe { &*handle };
    let action_str = match unsafe { read_c_str(action) } {
        Ok(s) => s,
        Err(e) => return into_raw_c_string(err_json(e, None)),
    };
    let payload_str = if payload_json.is_null() {
        "{}"
    } else {
        match unsafe { read_c_str(payload_json) } {
            Ok(s) => s,
            Err(e) => return into_raw_c_string(err_json(e, None)),
        }
    };
    let epoch = extract_epoch(payload_str);
    let body = match dispatch_inner(h, action_str, payload_str) {
        Ok(val) => ok_json(val, epoch),
        Err(msg) => err_json(msg, epoch),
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

/// Direct host-JVM JNI entry points for Windows/Linux/macOS Gradle unit tests.
/// On Android, `libsonora_core_jni.so` provides these symbols instead via NDK `dlopen`.
#[cfg(not(target_os = "android"))]
mod host_jvm_jni {
    use super::*;
    use std::ffi::c_void;

    type JNIEnv = *mut *const *const c_void;
    type JObject = *mut c_void;
    type JString = *mut c_void;
    type FnNewStringUTF = unsafe extern "system" fn(JNIEnv, *const c_char) -> JString;
    type FnGetStringUTFChars = unsafe extern "system" fn(JNIEnv, JString, *mut u8) -> *const c_char;
    type FnReleaseStringUTFChars = unsafe extern "system" fn(JNIEnv, JString, *const c_char);

    const SLOT_NEW_STRING_UTF: usize = 167;
    const SLOT_GET_STRING_UTF_CHARS: usize = 169;
    const SLOT_RELEASE_STRING_UTF_CHARS: usize = 170;

    unsafe fn jni_new_string(env: JNIEnv, c_str: *const c_char) -> JString {
        if env.is_null() || c_str.is_null() {
            return std::ptr::null_mut();
        }
        let table = unsafe { *env };
        let func: FnNewStringUTF = unsafe { std::mem::transmute(*table.add(SLOT_NEW_STRING_UTF)) };
        unsafe { func(env, c_str) }
    }

    unsafe fn jni_consume_owned(env: JNIEnv, owned: *mut c_char) -> JString {
        if owned.is_null() {
            return std::ptr::null_mut();
        }
        let out = unsafe { jni_new_string(env, owned) };
        sonora_core_string_free(owned);
        out
    }

    struct BorrowedJString {
        env: JNIEnv,
        jstr: JString,
        ptr: *const c_char,
    }

    impl BorrowedJString {
        unsafe fn acquire(env: JNIEnv, jstr: JString) -> Option<Self> {
            if env.is_null() || jstr.is_null() {
                return None;
            }
            let table = unsafe { *env };
            let get_fn: FnGetStringUTFChars =
                unsafe { std::mem::transmute(*table.add(SLOT_GET_STRING_UTF_CHARS)) };
            let ptr = unsafe { get_fn(env, jstr, std::ptr::null_mut()) };
            if ptr.is_null() {
                None
            } else {
                Some(Self { env, jstr, ptr })
            }
        }
    }

    impl Drop for BorrowedJString {
        fn drop(&mut self) {
            if !self.env.is_null() && !self.jstr.is_null() && !self.ptr.is_null() {
                unsafe {
                    let table = *self.env;
                    let rel_fn: FnReleaseStringUTFChars =
                        std::mem::transmute(*table.add(SLOT_RELEASE_STRING_UTF_CHARS));
                    rel_fn(self.env, self.jstr, self.ptr);
                }
            }
        }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeIsLoaded(
        _env: JNIEnv,
        _thiz: JObject,
    ) -> u8 {
        1
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeVersion(
        env: JNIEnv,
        _thiz: JObject,
    ) -> JString {
        unsafe { jni_new_string(env, sonora_core_version()) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeInit(
        env: JNIEnv,
        _thiz: JObject,
        data_dir: JString,
    ) -> i64 {
        let Some(dir) = (unsafe { BorrowedJString::acquire(env, data_dir) }) else {
            return 0;
        };
        sonora_core_init(dir.ptr) as usize as i64
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeFree(
        _env: JNIEnv,
        _thiz: JObject,
        handle: i64,
    ) {
        if handle != 0 {
            sonora_core_free(handle as usize as *mut SonoraHandle);
        }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeSnapshotJson(
        env: JNIEnv,
        _thiz: JObject,
        handle: i64,
    ) -> JString {
        if handle == 0 {
            return std::ptr::null_mut();
        }
        let owned = sonora_core_snapshot_json(handle as usize as *mut SonoraHandle);
        unsafe { jni_consume_owned(env, owned) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn Java_com_sonora_core_RustCore_nativeDispatchJson(
        env: JNIEnv,
        _thiz: JObject,
        handle: i64,
        action: JString,
        payload_json: JString,
    ) -> JString {
        if handle == 0 {
            return std::ptr::null_mut();
        }
        let Some(act) = (unsafe { BorrowedJString::acquire(env, action) }) else {
            return std::ptr::null_mut();
        };
        let payload = unsafe { BorrowedJString::acquire(env, payload_json) };
        let payload_ptr = payload.as_ref().map_or(std::ptr::null(), |b| b.ptr);
        let owned =
            sonora_core_dispatch_json(handle as usize as *mut SonoraHandle, act.ptr, payload_ptr);
        unsafe { jni_consume_owned(env, owned) }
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
        assert_eq!(
            call("parse_music_link", r#"{"url":"https://www.deezer.com/track/3135556"}"#)["data"]["kind"],
            "deezer_track"
        );
        assert_eq!(
            call("external_link_in_text", r#"{"text":"Listen: https://music.apple.com/us/album/hello/1"}"#)["data"]["url"],
            "https://music.apple.com/us/album/hello/1"
        );
        assert_eq!(
            call("parse_unitune_found", r#"{"body":"{\"entityUniqueId\":\"K\",\"entitiesByUniqueId\":{\"K\":{\"title\":\"Hello\",\"artistName\":\"Adele\"}}}"}"#)["data"]["title"],
            "Hello"
        );
        assert_eq!(
            call("parse_unitune_platforms", r#"{"body":"{\"linksByPlatform\":{\"spotify\":{\"url\":\"https://open.spotify.com/track/1\"}}}"}"#)["data"]["spotify"],
            "https://open.spotify.com/track/1"
        );
        assert_eq!(
            call("addon_validate_manifest", r#"{"id":"monochrome","name":"Monochrome","version":"1.0","allowDownloads":0,"checkValidLossless":"1"}"#)["data"]["allow_downloads"],
            false
        );
        assert_eq!(call("tg_valid_id", r#"{"text":" 12345 "}"#)["data"]["id"], 12345);
        assert_eq!(
            call("tg_valid_hash", r#"{"text":"0123456789ABCDEF0123456789ABCDEF"}"#)["data"]["hash"],
            "0123456789abcdef0123456789abcdef"
        );
        assert_eq!(
            call("smart_download_allowed", r#"{"enabled":true,"wifi":true,"charging":false,"battery":50,"minimum":30,"free_bytes":600000000}"#)["data"]["allowed"],
            true
        );
        assert_eq!(
            call("smart_download_allowed", r#"{"enabled":true,"wifi":true,"charging":false,"battery":20,"minimum":30,"free_bytes":600000000}"#)["data"]["allowed"],
            false
        );
        assert_eq!(call("trait_key_steps", r#"{"a":8,"a_minor":true,"b":8,"b_minor":false}"#)["data"]["steps"], 0);
        assert!(call("trait_tempo_gap", r#"{"a":70.0,"b":140.0}"#)["data"]["gap"].as_f64().unwrap() < 0.01);
        assert!(call("trait_roughness", r#"{"from":{"bpm":120.0,"camelot":8,"minor":true,"energy":0.5,"reads":1},"to":{"bpm":120.0,"camelot":8,"minor":true,"energy":0.5,"reads":1}}"#)["data"]["roughness"].as_f64().unwrap() < 0.01);
        assert_eq!(
            call("releases_diff", r#"{"known_ids":["MPRE1"],"current_ids":["MPRE2","MPRE1"]}"#)["data"]["fresh_ids"],
            json!(["MPRE2"])
        );
        assert_eq!(call("tg_parse_id", r#"{"id":"tg:-100123:99"}"#)["data"]["valid"], true);
        let cache_name = call("tg_cache_filename", r#"{"file_unique_id":"../abc","ext":"flac"}"#);
        assert!(cache_name["data"]["filename"].as_str().unwrap().ends_with(".flac"));
        assert!(!cache_name["data"]["filename"].as_str().unwrap().contains(".."));
        assert_eq!(call("together_valid_code", r#"{"code":"K7QXM2PA9DTE"}"#)["data"]["valid"], true);
        assert_eq!(call("together_valid_code", r#"{"code":"AB12CD"}"#)["data"]["valid"], false);
        assert_eq!(call("together_parse_code", r#"{"text":"https://sonora.kuberbassi.com/together/#code=k7qx-m2pa-9dte"}"#)["data"]["code"], "K7QXM2PA9DTE");
        assert_eq!(call("eq_presets", "{}")["data"]["Bass Boost"][0], 6.0);
        assert_eq!(call("should_report_youtube_play", r#"{"video_id":"dQw4w9WgXcQ","heard_ms":30000,"duration_ms":212000}"#)["data"]["report"], true);
        assert_eq!(call("should_report_youtube_play", r#"{"video_id":"local_12345","heard_ms":60000,"duration_ms":120000}"#)["data"]["report"], false);
        assert_eq!(call("album_bare_title", r#"{"title":"Song (From \"Film\")"}"#)["data"]["title"], "Song");
        assert_eq!(call("album_same_title", r#"{"a":"Song (Official Video)","b":"Song"}"#)["data"]["same"], true);
        assert_eq!(call("album_from_title", r#"{"title":"Song [From the film \"Jeeva\"]"}"#)["data"]["from"], "Jeeva");
        assert_eq!(call("album_shares_artist", r#"{"theirs":"Asha Bhosle & R. D. Burman","ours":"Rahul Dev Burman"}"#)["data"]["shares"], true);
        let packed = call("together_pack_voice", r#"{"frames":[[1,2,3],[4,5]]}"#);
        let unpacked = call("together_unpack_voice", &json!({"data": packed["data"]["packed"]}).to_string());
        assert_eq!(unpacked["data"]["frames"], json!([[1,2,3],[4,5]]));
        let plan = call(
            "android_negotiate_output",
            r#"{"source_rate_hz":96000,"source_bits":24,"prefer_exclusive":true,"prefer_usb_direct":true,"caps":{"shared_sample_rate_hz":48000,"exclusive_supported":true,"usb_dac_attached":true,"supported_rates_hz":[44100,48000,96000],"supported_bit_depths":[16,24]}}"#,
        );
        assert_eq!(plan["data"]["mode"], "UsbDirectUac");
        let created_folders = call("create_playlist_folder", r#"{"name":"Favorites"}"#);
        assert_eq!(created_folders["ok"], true);
        let folder_id = created_folders["data"][0]["id"].as_str().unwrap().to_string();
        assert_eq!(call("list_playlist_folders", "{}")["data"][0]["name"], "Favorites");
        assert_eq!(
            call("rename_playlist_folder", &json!({"id": folder_id, "name": "Top Picks"}).to_string())["data"][0]["name"],
            "Top Picks"
        );
        let moved = call("move_playlist_to_folder", &json!({"playlist_id": "android-list", "folder_id": folder_id}).to_string());
        assert_eq!(moved["data"][0]["folder_id"], folder_id);
        let pinned = call("set_playlist_pinned", r#"{"playlist_id":"android-list","pinned":true}"#);
        assert_eq!(pinned["data"][0]["pinned"], true);
        let updated = call(
            "update_playlist_details",
            r#"{"playlist_id":"android-list","description":"Updated desc"}"#,
        );
        assert_eq!(updated["data"][0]["description"], "Updated desc");
        let dup = call("duplicate_playlist", r#"{"playlist_id":"android-list","new_name":"Android list Copy"}"#);
        assert_eq!(dup["data"].as_array().unwrap().len(), 2);
        let bulk_add = call(
            "add_tracks_to_playlist",
            r#"{"playlist_id":"android-list","tracks":[{"id":"track-test","title":"Track","artist":"Artist","is_explicit":false},{"id":"track-2","title":"Track 2","artist":"Artist","is_explicit":false}],"skip_duplicates":true}"#,
        );
        assert_eq!(bulk_add["data"]["added"], 1);
        let reordered_t = call("reorder_playlist_tracks", r#"{"playlist_id":"android-list","from_index":1,"to_index":0}"#);
        assert_eq!(reordered_t["data"][0]["id"], "track-2");
        let removed_t = call("remove_tracks_from_playlist", r#"{"playlist_id":"android-list","positions":[1]}"#);
        assert_eq!(removed_t["data"]["removed"], 1);
        let deleted_folder = call("delete_playlist_folder", &json!({"id": folder_id}).to_string());
        assert_eq!(deleted_folder["data"]["folders"].as_array().unwrap().len(), 0);
        assert_eq!(deleted_folder["data"]["playlists"][0]["folder_id"].is_null(), true);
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
        assert_eq!(call("connect_guard_reset", "{}")["data"]["reset"], true);
        let p_msg = r#"{"type":"presence","from":"phone1","seq":10,"at":10,"name":"Phone","form":"phone","active":false}"#;
        assert_eq!(
            call("connect_guard_accept", &json!({"my_id": "desk1", "msg_json": p_msg}).to_string())["data"]["decision"],
            "accept"
        );
        assert_eq!(
            call("connect_guard_accept", &json!({"my_id": "desk1", "msg_json": p_msg}).to_string())["data"]["decision"],
            "drop"
        );
        let fit_res = call("connect_fit_msg", &json!({"secret": control["secret"], "msg_json": p_msg}).to_string());
        assert_eq!(fit_res["ok"], true);
        let active_res = call(
            "connect_active_device",
            &json!({"my_id": "desk1", "mine": null, "mine_at": 0, "others": []}).to_string(),
        );
        assert!(active_res["data"]["active_id"].is_null());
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

        let sb_prefix = call("sponsorblock_hash_prefix", r#"{"video_id":"dQw4w9WgXcQ"}"#);
        assert_eq!(sb_prefix["data"]["prefix"].as_str().unwrap().len(), 4);
        assert_eq!(sb_prefix["data"]["prefix"], "5f6b");
        let sb_parsed = call(
            "sponsorblock_parse_prefix",
            &json!({
                "video_id": "wantedVideo",
                "body": r#"[{"videoID":"other","segments":[{"segment":[1,2],"category":"sponsor","actionType":"skip"}]},{"videoID":"wantedVideo","segments":[{"segment":[200.5,231.0],"category":"music_offtopic","actionType":"skip","UUID":"b","videoDuration":240.2},{"segment":[0,12.25],"category":"intro","actionType":"skip","UUID":"a","videoDuration":240.2},{"segment":[50,60],"category":"sponsor","actionType":"mute"},{"segment":[70,65],"category":"sponsor","actionType":"skip"}]}]"#
            }).to_string(),
        );
        assert_eq!(sb_parsed["data"].as_array().unwrap().len(), 2);
        assert_eq!(sb_parsed["data"][0]["start_ms"], 0);
        assert_eq!(sb_parsed["data"][0]["end_ms"], 12250);
        assert_eq!(sb_parsed["data"][0]["uuid"], "a");
        assert_eq!(sb_parsed["data"][0]["video_duration_ms"], 240200);
        assert_eq!(sb_parsed["data"][1]["start_ms"], 200500);
        assert_eq!(sb_parsed["data"][1]["uuid"], "b");

        let chapter_url = call(
            "audiobook_chapter_url",
            r#"{"chapter_id":"book:pride_prejudice/ch01.mp3"}"#,
        );
        assert_eq!(
            chapter_url["data"]["url"],
            "https://archive.org/download/pride_prejudice/ch01.mp3"
        );

        let contract = call("contract_info", r#"{"_epoch":7}"#);
        assert_eq!(contract["v"], 1);
        assert_eq!(contract["ok"], true);
        assert_eq!(contract["epoch"], 7);
        assert_eq!(contract["data"]["version"], 1);
        assert_eq!(contract["data"]["supports_epoch"], true);
        assert_eq!(contract["data"]["supports_cancel"], true);

        let unknown_act = CString::new("nope").unwrap();
        let err_ptr = sonora_core_dispatch_json(handle, unknown_act.as_ptr(), std::ptr::null());
        let err_str = unsafe { CStr::from_ptr(err_ptr) }.to_str().unwrap().to_owned();
        sonora_core_string_free(err_ptr);
        let err_val: Value = serde_json::from_str(&err_str).unwrap();
        assert_eq!(err_val["v"], 1);
        assert_eq!(err_val["ok"], false);
        assert_eq!(err_val["error_info"]["code"], "invalid_input");
        assert_eq!(err_val["error_info"]["retryable"], false);

        sonora_core_free(handle);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
