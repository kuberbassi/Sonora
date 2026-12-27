mod args;
mod exports;
use self::args::*;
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
        "resolve_stream_potoken" => {
            let args: StreamPoTokenArg =
                serde_json::from_str(payload_str).map_err(|e| e.to_string())?;
            let bundle = sonora_ytm::PoTokenBundle {
                player_po_token: args.player_po_token,
                streaming_po_token: args.streaming_po_token,
                visitor_data: args.visitor_data,
            };
            let res = handle
                .tokio
                .block_on(handle.core.resolve_stream_with_potoken(
                    &args.video_id,
                    args.title.as_deref(),
                    args.artist.as_deref(),
                    Some(&bundle),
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

pub use self::exports::*;
#[cfg(test)]
mod tests;
