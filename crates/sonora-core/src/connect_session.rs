//! Shared Sonora Connect control session: wire messages, replay/sequence
//! guards, clock offset estimation, active-device selection, and relay loop.

use crate::connect::{CONNECT_RELAYS, ConnectError, GroupCipher, MAX_EVENT_BYTES, NostrEvent};
use crate::downloads::is_youtube_id;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{SinkExt, StreamExt};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use sonora_model::Track;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::{Mutex, mpsc, watch};
use tokio_tungstenite::tungstenite::{Message, protocol::WebSocketConfig};

pub const CONNECT_CONTROL_KIND: u32 = 21421;
pub const MAX_QUEUE: usize = 100;
pub const MAX_SEALED: usize = 48_000;
pub const MAX_SEEN: usize = 2_000;
pub const MAX_TRANSIT_MS: i64 = 5_000;
pub const MAX_RTT_MS: i64 = 20_000;
pub const OFFSET_KEEP_MS: i64 = 10 * 60_000;
pub const YIELD_MS: i64 = 1_500;
pub const PRESENCE_MS: i64 = 30_000;
pub const GONE_MS: i64 = 75_000;
pub const STATE_MS: i64 = 5_000;
pub const PING_RETRY_MS: i64 = 2_000;
pub const PING_TRIES: u32 = 3;
pub const COMMAND_TIMEOUT_MS: i64 = 10_000;
pub const TRANSFER_TIMEOUT_MS: i64 = 15_000;
pub const DEFAULT_CONTROL_RELAYS: &[&str] = &[
    "wss://relay.primal.net",
    "wss://relay.snort.social",
    "wss://relay.damus.io",
];

fn default_volume() -> f32 {
    1.0
}

fn default_repeat() -> String {
    "off".to_string()
}

fn default_true() -> bool {
    true
}

/// Compact track representation exchanged across Connect devices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CTrack {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
}

impl CTrack {
    /// Returns `None` for non-YouTube tracks that other devices cannot play.
    pub fn from_track(track: &Track) -> Option<Self> {
        if !is_youtube_id(&track.id) {
            return None;
        }
        Some(Self {
            id: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            thumb: track.thumbnail_url.clone(),
            length: track.duration_text.clone(),
            album: track.album_name.clone(),
        })
    }

    pub fn to_track(&self) -> Track {
        let duration_ms = self
            .length
            .as_deref()
            .and_then(sonora_model::parse_duration_ms);
        Track {
            id: self.id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            artist_id: None,
            album_name: self.album.clone(),
            album_id: None,
            duration_ms,
            duration_text: self.length.clone(),
            thumbnail_url: self.thumb.clone(),
            is_explicit: false,
            queue_source: Some("connect".to_string()),
            is_video: false,
        }
    }
}

/// Wire protocol messages matching Android `ConnectMsg` (`type` discriminator).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ConnectMsg {
    Presence {
        from: String,
        seq: i64,
        at: i64,
        name: String,
        form: String,
        #[serde(default)]
        active: bool,
    },
    State {
        from: String,
        seq: i64,
        at: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<CTrack>,
        #[serde(default)]
        private: bool,
        #[serde(default)]
        playing: bool,
        #[serde(default)]
        pos: i64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        queue: Vec<CTrack>,
        #[serde(default = "default_volume")]
        volume: f32,
        #[serde(default)]
        shuffle: bool,
        #[serde(default)]
        smart: bool,
        #[serde(default, rename = "canSmart")]
        can_smart: bool,
        #[serde(default = "default_repeat")]
        repeat: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        autoplay: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quality: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wants: Option<bool>,
    },
    Command {
        from: String,
        seq: i64,
        at: i64,
        to: String,
        id: String,
        action: String,
        #[serde(default)]
        pos: i64,
        #[serde(default)]
        value: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<CTrack>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tracks: Vec<CTrack>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<i32>,
    },
    Ack {
        from: String,
        seq: i64,
        at: i64,
        to: String,
        id: String,
        #[serde(default = "default_true")]
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    Transfer {
        from: String,
        seq: i64,
        at: i64,
        to: String,
        id: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        queue: Vec<CTrack>,
        #[serde(default)]
        index: usize,
        #[serde(default)]
        pos: i64,
        #[serde(default = "default_true")]
        playing: bool,
    },
    Leave {
        from: String,
        seq: i64,
        at: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
    Ping {
        from: String,
        seq: i64,
        at: i64,
        to: String,
        c: i64,
    },
    Pong {
        from: String,
        seq: i64,
        at: i64,
        to: String,
        c: i64,
        h: i64,
    },
}

impl ConnectMsg {
    pub fn from_id(&self) -> &str {
        match self {
            Self::Presence { from, .. }
            | Self::State { from, .. }
            | Self::Command { from, .. }
            | Self::Ack { from, .. }
            | Self::Transfer { from, .. }
            | Self::Leave { from, .. }
            | Self::Ping { from, .. }
            | Self::Pong { from, .. } => from,
        }
    }

    pub fn seq(&self) -> i64 {
        match self {
            Self::Presence { seq, .. }
            | Self::State { seq, .. }
            | Self::Command { seq, .. }
            | Self::Ack { seq, .. }
            | Self::Transfer { seq, .. }
            | Self::Leave { seq, .. }
            | Self::Ping { seq, .. }
            | Self::Pong { seq, .. } => *seq,
        }
    }

    pub fn at(&self) -> i64 {
        match self {
            Self::Presence { at, .. }
            | Self::State { at, .. }
            | Self::Command { at, .. }
            | Self::Ack { at, .. }
            | Self::Transfer { at, .. }
            | Self::Leave { at, .. }
            | Self::Ping { at, .. }
            | Self::Pong { at, .. } => *at,
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Presence { .. } => "presence",
            Self::State { .. } => "state",
            Self::Command { .. } => "command",
            Self::Ack { .. } => "ack",
            Self::Transfer { .. } => "transfer",
            Self::Leave { .. } => "leave",
            Self::Ping { .. } => "ping",
            Self::Pong { .. } => "pong",
        }
    }

    pub fn encode(&self) -> Result<String, ConnectError> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn decode(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    fn queue_len(&self) -> usize {
        match self {
            Self::State { queue, .. } => queue.len(),
            Self::Transfer { queue, .. } => queue.len(),
            Self::Command { tracks, .. } => tracks.len(),
            _ => 0,
        }
    }

    fn trimmed(&self, max: usize) -> Self {
        let mut out = self.clone();
        match &mut out {
            Self::State { queue, .. } if queue.len() > max => {
                queue.truncate(max);
            }
            Self::Transfer { queue, index, .. } if queue.len() > max => {
                let start = (*index).min(queue.len());
                let keep = max.max(1);
                let sliced: Vec<CTrack> = queue.drain(start..).take(keep).collect();
                *queue = sliced;
                *index = 0;
            }
            Self::Command { tracks, .. } if tracks.len() > max => {
                tracks.truncate(max.max(1));
            }
            _ => {}
        }
        out
    }
}

/// Seals `msg` for `cipher`, trimming trailing queue items until it fits `limit`.
pub fn fit_sealed(
    msg: &ConnectMsg,
    cipher: &GroupCipher,
    limit: usize,
) -> Result<String, ConnectError> {
    let mut current = msg.trimmed(MAX_QUEUE);
    let mut sealed = cipher.seal(&current.encode()?)?;
    while sealed.len() > limit {
        let size = current.queue_len();
        if size == 0 {
            break;
        }
        current = current.trimmed((size * 3) / 4);
        sealed = cipher.seal(&current.encode()?)?;
    }
    Ok(sealed)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalSnapshot {
    #[serde(default)]
    pub track: Option<CTrack>,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub pos: i64,
    #[serde(default)]
    pub queue: Vec<CTrack>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub smart: bool,
    #[serde(default, rename = "canSmart")]
    pub can_smart: bool,
    #[serde(default = "default_repeat")]
    pub repeat: String,
    #[serde(default)]
    pub autoplay: Option<bool>,
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default)]
    pub wants: Option<bool>,
}

impl LocalSnapshot {
    pub fn meant(&self) -> bool {
        self.wants.unwrap_or(self.playing)
    }

    pub fn has_something(&self) -> bool {
        self.track.is_some() || self.private
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteDevice {
    pub id: String,
    pub name: String,
    pub form: String,
    pub last_seen: i64,
    #[serde(default)]
    pub state: Option<ConnectMsg>,
    #[serde(default)]
    pub received_at: i64,
    #[serde(default)]
    pub since: i64,
}

impl RemoteDevice {
    pub fn has_something(&self) -> bool {
        matches!(
            &self.state,
            Some(ConnectMsg::State { track, private, .. }) if track.is_some() || *private
        )
    }

    pub fn meant(&self) -> bool {
        match &self.state {
            Some(ConnectMsg::State { wants, playing, .. }) => wants.unwrap_or(*playing),
            _ => false,
        }
    }

    pub fn position_at(&self, now_ms: i64) -> i64 {
        match &self.state {
            Some(ConnectMsg::State { playing, pos, .. }) => {
                if *playing {
                    pos.saturating_add((now_ms - self.received_at).max(0))
                } else {
                    *pos
                }
            }
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectSessionView {
    pub my_id: String,
    pub my_name: String,
    pub relays: usize,
    pub active_id: Option<String>,
    pub devices: Vec<RemoteDevice>,
    #[serde(default)]
    pub pending: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardDecision {
    Accept,
    Drop,
    StaleLeave,
}

/// Bounded O(1) duplicate, goodbye, and per-kind sequence guard shared across platforms.
#[derive(Debug, Default)]
pub struct ConnectReplayGuard {
    seen_order: VecDeque<String>,
    seen_set: HashSet<String>,
    last_seq: HashMap<String, i64>,
    last_state: HashMap<String, i64>,
    last_presence: HashMap<String, i64>,
    last_control: HashMap<String, i64>,
    left_at: HashMap<String, i64>,
}

impl ConnectReplayGuard {
    pub fn reset(&mut self) {
        self.seen_order.clear();
        self.seen_set.clear();
        self.last_seq.clear();
        self.last_state.clear();
        self.last_presence.clear();
        self.last_control.clear();
        self.left_at.clear();
    }

    fn record_seen(&mut self, key: String) -> bool {
        if !self.seen_set.insert(key.clone()) {
            return false;
        }
        self.seen_order.push_back(key);
        while self.seen_order.len() > MAX_SEEN {
            if let Some(old) = self.seen_order.pop_front() {
                self.seen_set.remove(&old);
            }
        }
        true
    }

    fn check_monotonic(map: &mut HashMap<String, i64>, from: &str, seq: i64) -> bool {
        if let Some(&prev) = map.get(from) {
            if seq <= prev {
                return false;
            }
        }
        map.insert(from.to_string(), seq);
        true
    }

    pub fn accept(&mut self, my_id: &str, msg: &ConnectMsg) -> GuardDecision {
        let from = msg.from_id();
        let seq = msg.seq();
        if from == my_id || from.is_empty() || from.len() > 128 {
            return GuardDecision::Drop;
        }
        if !self.record_seen(format!("{from}/{seq}")) {
            return GuardDecision::Drop;
        }
        if let Some(&left) = self.left_at.get(from) {
            if seq <= left {
                return GuardDecision::Drop;
            }
        }
        let latest = self.last_seq.get(from).copied().unwrap_or(i64::MIN);
        self.last_seq.insert(from.to_string(), latest.max(seq));
        match msg {
            ConnectMsg::Presence { .. } => {
                if Self::check_monotonic(&mut self.last_presence, from, seq) {
                    GuardDecision::Accept
                } else {
                    GuardDecision::Drop
                }
            }
            ConnectMsg::State { .. } => {
                if Self::check_monotonic(&mut self.last_state, from, seq) {
                    GuardDecision::Accept
                } else {
                    GuardDecision::Drop
                }
            }
            ConnectMsg::Command { to, .. } | ConnectMsg::Transfer { to, .. } => {
                if to != my_id {
                    GuardDecision::Accept
                } else if Self::check_monotonic(&mut self.last_control, from, seq) {
                    GuardDecision::Accept
                } else {
                    GuardDecision::Drop
                }
            }
            ConnectMsg::Leave { .. } => {
                if seq < latest {
                    GuardDecision::StaleLeave
                } else {
                    self.left_at.insert(from.to_string(), seq);
                    GuardDecision::Accept
                }
            }
            ConnectMsg::Ack { .. } | ConnectMsg::Ping { .. } | ConnectMsg::Pong { .. } => {
                GuardDecision::Accept
            }
        }
    }
}

/// Exact match for `ConnectSession.active()`: newest `meant` device wins,
/// falling back to the newest device that has something loaded.
pub fn select_active_device(
    my_id: &str,
    mine: Option<&LocalSnapshot>,
    mine_at: i64,
    others: &[RemoteDevice],
) -> Option<String> {
    let me_has = mine.is_some_and(LocalSnapshot::has_something);
    let me_meant = me_has && mine.is_some_and(LocalSnapshot::meant);
    let playing = others
        .iter()
        .filter(|d| d.has_something() && d.meant())
        .max_by_key(|d| d.since);
    if me_meant && playing.is_none_or(|p| mine_at >= p.since) {
        return Some(my_id.to_string());
    }
    if let Some(p) = playing {
        return Some(p.id.clone());
    }
    let newest = others
        .iter()
        .filter(|d| d.has_something())
        .max_by_key(|d| d.since);
    match newest {
        Some(n) if !me_has || n.since > mine_at => Some(n.id.clone()),
        _ if me_has => Some(my_id.to_string()),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
struct ClockOffset {
    offset_ms: i64,
    rtt_ms: i64,
    at_ms: i64,
}

#[derive(Debug, Clone, Copy)]
struct PingState {
    at_ms: i64,
    unanswered: u32,
}

#[derive(Debug, Clone)]
struct PendingReq {
    to: String,
    expires_at_ms: i64,
}

#[derive(Debug, Default)]
pub struct HandleOutcome {
    pub outgoing: Vec<ConnectMsg>,
    pub execute_command: Option<ConnectMsg>,
    pub execute_transfer: Option<(ConnectMsg, i64)>,
    pub ack_received: Option<ConnectMsg>,
    pub yield_pause: bool,
    pub left_next: Option<String>,
    pub view_changed: bool,
}

pub struct ConnectSessionCore {
    pub my_id: String,
    pub my_name: String,
    pub form: String,
    seq: i64,
    cmd_counter: u64,
    guard: ConnectReplayGuard,
    offsets: HashMap<String, ClockOffset>,
    pinged: HashMap<String, PingState>,
    devices: HashMap<String, RemoteDevice>,
    pending: HashMap<String, PendingReq>,
    mine: Option<LocalSnapshot>,
    mine_at: i64,
    last_presence_sent: i64,
    last_state_sent: i64,
    relays_connected: usize,
}

impl ConnectSessionCore {
    pub fn new(my_id: String, my_name: String, form: String, now_ms: i64) -> Self {
        Self {
            my_id,
            my_name,
            form,
            seq: now_ms,
            cmd_counter: 0,
            guard: ConnectReplayGuard::default(),
            offsets: HashMap::new(),
            pinged: HashMap::new(),
            devices: HashMap::new(),
            pending: HashMap::new(),
            mine: None,
            mine_at: 0,
            last_presence_sent: 0,
            last_state_sent: 0,
            relays_connected: 0,
        }
    }

    fn next_seq(&mut self, now_ms: i64) -> i64 {
        self.seq = self.seq.saturating_add(1).max(now_ms);
        self.seq
    }

    fn next_id(&mut self, now_ms: i64) -> String {
        self.cmd_counter = self.cmd_counter.wrapping_add(1);
        format!("{:x}{:04x}", (now_ms as u64) & 0xFFFF_FFFF, self.cmd_counter & 0xFFFF)
    }

    fn transit_ms(&self, msg: &ConnectMsg, now_ms: i64) -> i64 {
        let Some(off) = self.offsets.get(msg.from_id()) else {
            return 0;
        };
        (now_ms - (msg.at() - off.offset_ms)).clamp(0, MAX_TRANSIT_MS)
    }

    pub fn set_relays_connected(&mut self, count: usize, now_ms: i64) -> Vec<ConnectMsg> {
        let reached = self.relays_connected == 0 && count > 0;
        self.relays_connected = count;
        if !reached {
            return Vec::new();
        }
        for dev in self.devices.values_mut() {
            dev.last_seen = now_ms;
        }
        let mut out = vec![self.make_presence(now_ms)];
        if let Some(st) = self.make_state(now_ms, true) {
            out.push(st);
        }
        out
    }

    pub fn rename(&mut self, name: String, now_ms: i64) -> ConnectMsg {
        self.my_name = name;
        self.make_presence(now_ms)
    }

    pub fn set_local_snapshot(
        &mut self,
        snapshot: Option<LocalSnapshot>,
        now_ms: i64,
    ) -> Vec<ConnectMsg> {
        let before = self.mine.take();
        let started = snapshot.as_ref().is_some_and(LocalSnapshot::meant)
            && !before.as_ref().is_some_and(LocalSnapshot::meant);
        let new_song = snapshot.as_ref().and_then(|s| s.track.as_ref())
            != before.as_ref().and_then(|s| s.track.as_ref())
            || snapshot.as_ref().is_some_and(|s| s.private)
                != before.as_ref().is_some_and(|s| s.private);
        let has_now = snapshot.as_ref().is_some_and(LocalSnapshot::has_something);
        let meant_now = snapshot.as_ref().is_some_and(LocalSnapshot::meant);
        if started || (new_song && meant_now) || (self.mine_at == 0 && has_now) {
            self.mine_at = now_ms;
        }
        self.mine = snapshot;

        let mut out = Vec::new();
        if started {
            let targets: Vec<String> = self
                .devices
                .values()
                .filter(|d| d.meant())
                .map(|d| d.id.clone())
                .collect();
            for to in targets {
                out.push(self.make_command_quiet(&to, "pause", 0, 0.0, None, Vec::new(), None, None, now_ms));
            }
        }
        if let Some(st) = self.make_state(now_ms, true) {
            out.push(st);
        }
        out
    }

    pub fn make_presence(&mut self, now_ms: i64) -> ConnectMsg {
        self.last_presence_sent = now_ms;
        let active = self.active_device_id().as_deref() == Some(self.my_id.as_str());
        ConnectMsg::Presence {
            from: self.my_id.clone(),
            seq: self.next_seq(now_ms),
            at: now_ms,
            name: self.my_name.clone(),
            form: self.form.clone(),
            active,
        }
    }

    pub fn make_state(&mut self, now_ms: i64, force: bool) -> Option<ConnectMsg> {
        let s = self.mine.clone()?;
        if !s.has_something() && !force {
            return None;
        }
        self.last_state_sent = now_ms;
        let wants = s.meant();
        let mut queue = s.queue;
        queue.truncate(MAX_QUEUE);
        Some(ConnectMsg::State {
            from: self.my_id.clone(),
            seq: self.next_seq(now_ms),
            at: now_ms,
            track: s.track,
            private: s.private,
            playing: s.playing,
            pos: s.pos,
            queue,
            volume: s.volume,
            shuffle: s.shuffle,
            smart: s.smart,
            can_smart: s.can_smart,
            repeat: s.repeat,
            autoplay: s.autoplay,
            since: (self.mine_at > 0).then_some(self.mine_at),
            quality: s.quality,
            wants: Some(wants),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn make_command_quiet(
        &mut self,
        to: &str,
        action: &str,
        pos: i64,
        value: f32,
        track: Option<CTrack>,
        mut tracks: Vec<CTrack>,
        mode: Option<String>,
        index: Option<i32>,
        now_ms: i64,
    ) -> ConnectMsg {
        tracks.truncate(MAX_QUEUE);
        let id = self.next_id(now_ms);
        ConnectMsg::Command {
            from: self.my_id.clone(),
            seq: self.next_seq(now_ms),
            at: now_ms,
            to: to.to_string(),
            id,
            action: action.to_string(),
            pos,
            value,
            track,
            tracks,
            mode,
            index,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn make_command(
        &mut self,
        to: &str,
        action: &str,
        pos: i64,
        value: f32,
        track: Option<CTrack>,
        tracks: Vec<CTrack>,
        mode: Option<String>,
        index: Option<i32>,
        now_ms: i64,
    ) -> ConnectMsg {
        let msg = self.make_command_quiet(to, action, pos, value, track, tracks, mode, index, now_ms);
        if let ConnectMsg::Command { ref id, .. } = msg {
            self.pending.insert(
                id.clone(),
                PendingReq {
                    to: to.to_string(),
                    expires_at_ms: now_ms.saturating_add(COMMAND_TIMEOUT_MS),
                },
            );
        }
        msg
    }

    pub fn make_transfer(
        &mut self,
        to: &str,
        mut queue: Vec<CTrack>,
        index: usize,
        pos: i64,
        playing: bool,
        now_ms: i64,
    ) -> ConnectMsg {
        if queue.len() > MAX_QUEUE {
            let start = index.min(queue.len());
            queue = queue.drain(start..).take(MAX_QUEUE).collect();
        }
        let idx = if index >= queue.len() { 0 } else { index };
        let id = self.next_id(now_ms);
        self.pending.insert(
            id.clone(),
            PendingReq {
                to: to.to_string(),
                expires_at_ms: now_ms.saturating_add(TRANSFER_TIMEOUT_MS),
            },
        );
        ConnectMsg::Transfer {
            from: self.my_id.clone(),
            seq: self.next_seq(now_ms),
            at: now_ms,
            to: to.to_string(),
            id,
            queue,
            index: idx,
            pos,
            playing,
        }
    }

    pub fn make_ack(
        &mut self,
        to: &str,
        id: &str,
        ok: bool,
        reason: Option<String>,
        now_ms: i64,
    ) -> ConnectMsg {
        ConnectMsg::Ack {
            from: self.my_id.clone(),
            seq: self.next_seq(now_ms),
            at: now_ms,
            to: to.to_string(),
            id: id.to_string(),
            ok,
            reason,
        }
    }

    pub fn make_leave(&mut self, now_ms: i64, next: Option<String>) -> ConnectMsg {
        ConnectMsg::Leave {
            from: self.my_id.clone(),
            seq: self.next_seq(now_ms),
            at: now_ms,
            next,
        }
    }

    fn make_ping(&mut self, to: &str, now_ms: i64) -> ConnectMsg {
        let entry = self.pinged.entry(to.to_string()).or_insert(PingState {
            at_ms: now_ms,
            unanswered: 0,
        });
        entry.at_ms = now_ms;
        entry.unanswered = entry.unanswered.saturating_add(1);
        ConnectMsg::Ping {
            from: self.my_id.clone(),
            seq: self.next_seq(now_ms),
            at: now_ms,
            to: to.to_string(),
            c: now_ms,
        }
    }

    fn touch(&mut self, id: &str, now_ms: i64) {
        if let Some(d) = self.devices.get_mut(id) {
            d.last_seen = now_ms;
        }
    }

    pub fn handle_incoming(&mut self, msg: ConnectMsg, now_ms: i64) -> HandleOutcome {
        let mut out = HandleOutcome::default();
        let from = msg.from_id().to_string();
        let known_before = self.devices.contains_key(&from);

        match self.guard.accept(&self.my_id, &msg) {
            GuardDecision::Drop => {
                if known_before {
                    self.touch(&from, now_ms);
                }
                return out;
            }
            GuardDecision::StaleLeave => {
                if known_before {
                    out.outgoing.push(self.make_presence(now_ms));
                    if let Some(st) = self.make_state(now_ms, true) {
                        out.outgoing.push(st);
                    }
                }
                return out;
            }
            GuardDecision::Accept => {}
        }

        match msg {
            ConnectMsg::Presence { name, form, .. } => {
                let entry = self.devices.entry(from.clone()).or_insert(RemoteDevice {
                    id: from.clone(),
                    name: name.clone(),
                    form: form.clone(),
                    last_seen: now_ms,
                    state: None,
                    received_at: 0,
                    since: 0,
                });
                entry.name = name;
                entry.form = form;
                entry.last_seen = now_ms;
                out.view_changed = true;
                if !known_before {
                    out.outgoing.push(self.make_presence(now_ms));
                    if let Some(st) = self.make_state(now_ms, true) {
                        out.outgoing.push(st);
                    }
                    out.outgoing.push(self.make_ping(&from, now_ms));
                }
            }
            ConnectMsg::State {
                at,
                ref track,
                wants,
                playing,
                since,
                ..
            } => {
                let transit = self.transit_ms(&msg, now_ms);
                let said = now_ms - transit;
                let base = self.devices.remove(&from).unwrap_or(RemoteDevice {
                    id: from.clone(),
                    name: String::new(),
                    form: String::new(),
                    last_seen: now_ms,
                    state: None,
                    received_at: said,
                    since: 0,
                });
                let prev_track = match &base.state {
                    Some(ConnectMsg::State { track, .. }) => track.as_ref(),
                    _ => None,
                };
                let prev_meant = base.meant();
                let new_meant = wants.unwrap_or(playing);
                let computed_since = since
                    .map(|s| said - (at - s).max(0))
                    .unwrap_or_else(|| {
                        if prev_track != track.as_ref() || (new_meant && !prev_meant) {
                            now_ms
                        } else {
                            base.since
                        }
                    });
                let updated = RemoteDevice {
                    last_seen: now_ms,
                    state: Some(msg),
                    received_at: said,
                    since: computed_since,
                    ..base
                };
                let should_yield = updated.meant()
                    && updated.has_something()
                    && updated.since - self.mine_at >= YIELD_MS
                    && self
                        .mine
                        .as_ref()
                        .is_some_and(|m| m.meant() && m.has_something());
                self.devices.insert(from, updated);
                out.view_changed = true;
                if !known_before {
                    out.outgoing.push(self.make_presence(now_ms));
                }
                if should_yield {
                    out.yield_pause = true;
                }
            }
            ConnectMsg::Leave { next, .. } => {
                self.devices.remove(&from);
                self.offsets.remove(&from);
                self.pinged.remove(&from);
                out.left_next = next;
                out.view_changed = true;
            }
            ConnectMsg::Command { ref to, .. } => {
                self.touch(&from, now_ms);
                if to == &self.my_id {
                    out.execute_command = Some(msg);
                }
            }
            ConnectMsg::Transfer {
                ref to,
                pos,
                playing,
                ..
            } => {
                self.touch(&from, now_ms);
                if to == &self.my_id {
                    let adjusted = pos.saturating_add(if playing {
                        self.transit_ms(&msg, now_ms)
                    } else {
                        0
                    });
                    out.execute_transfer = Some((msg, adjusted));
                }
            }
            ConnectMsg::Ack { ref to, ref id, .. } => {
                self.touch(&from, now_ms);
                if to == &self.my_id && self.pending.remove(id).is_some() {
                    out.view_changed = true;
                    out.ack_received = Some(msg);
                }
            }
            ConnectMsg::Ping { ref to, c, .. } => {
                self.touch(&from, now_ms);
                if to == &self.my_id {
                    out.outgoing.push(ConnectMsg::Pong {
                        from: self.my_id.clone(),
                        seq: self.next_seq(now_ms),
                        at: now_ms,
                        to: from,
                        c,
                        h: now_ms,
                    });
                }
            }
            ConnectMsg::Pong { ref to, c, h, .. } => {
                self.touch(&from, now_ms);
                if to == &self.my_id {
                    let rtt = now_ms - c;
                    if (0..=MAX_RTT_MS).contains(&rtt) {
                        if let Some(p) = self.pinged.get_mut(&from) {
                            p.unanswered = 0;
                        }
                        let sample = ClockOffset {
                            offset_ms: h - (c + now_ms) / 2,
                            rtt_ms: rtt,
                            at_ms: now_ms,
                        };
                        let replace = self
                            .offsets
                            .get(&from)
                            .is_none_or(|best| rtt <= best.rtt_ms || now_ms - best.at_ms > OFFSET_KEEP_MS);
                        if replace {
                            self.offsets.insert(from, sample);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn expire_pending(&mut self, now_ms: i64) -> Vec<(String, String)> {
        let expired: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, p)| now_ms >= p.expires_at_ms)
            .map(|(id, _)| id.clone())
            .collect();
        let mut out = Vec::with_capacity(expired.len());
        for id in expired {
            if let Some(p) = self.pending.remove(&id) {
                out.push((id, p.to));
            }
        }
        out
    }

    pub fn tick(&mut self, now_ms: i64) -> (Vec<ConnectMsg>, bool) {
        let mut view_changed = false;
        if self.relays_connected > 0 {
            let gone: Vec<String> = self
                .devices
                .values()
                .filter(|d| now_ms - d.last_seen > GONE_MS)
                .map(|d| d.id.clone())
                .collect();
            if !gone.is_empty() {
                view_changed = true;
                for id in gone {
                    self.devices.remove(&id);
                    self.offsets.remove(&id);
                    self.pinged.remove(&id);
                }
            }
        }
        if !self.expire_pending(now_ms).is_empty() {
            view_changed = true;
        }
        let mut outgoing = Vec::new();
        if now_ms - self.last_presence_sent >= PRESENCE_MS {
            outgoing.push(self.make_presence(now_ms));
        }
        if self.mine.as_ref().is_some_and(|m| m.playing) && now_ms - self.last_state_sent >= STATE_MS
        {
            if let Some(st) = self.make_state(now_ms, false) {
                outgoing.push(st);
            }
        }
        let dev_ids: Vec<String> = self.devices.keys().cloned().collect();
        for id in dev_ids {
            let p = self.pinged.get(&id).copied();
            let wait = if !self.offsets.contains_key(&id)
                && p.is_none_or(|st| st.unanswered < PING_TRIES)
            {
                PRESENCE_MS.min(PING_RETRY_MS)
            } else {
                PRESENCE_MS
            };
            if p.is_none_or(|st| now_ms - st.at_ms >= wait) {
                outgoing.push(self.make_ping(&id, now_ms));
            }
        }
        (outgoing, view_changed)
    }

    pub fn active_device_id(&self) -> Option<String> {
        let others: Vec<RemoteDevice> = self.devices.values().cloned().collect();
        select_active_device(&self.my_id, self.mine.as_ref(), self.mine_at, &others)
    }

    pub fn view(&self) -> ConnectSessionView {
        let mut devices: Vec<RemoteDevice> = self.devices.values().cloned().collect();
        devices.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        let mut pending: Vec<String> = self.pending.keys().cloned().collect();
        pending.sort();
        ConnectSessionView {
            my_id: self.my_id.clone(),
            my_name: self.my_name.clone(),
            relays: self.relays_connected,
            active_id: self.active_device_id(),
            devices,
            pending,
        }
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
}

/// Callback interface implemented by platform hosts (Tauri desktop, CLI, tests).
pub trait ControlEventSink: Send + Sync + 'static {
    fn on_view(&self, view: ConnectSessionView);
    fn on_command(&self, cmd: ConnectMsg);
    fn on_transfer(&self, transfer: ConnectMsg, adjusted_pos_ms: i64);
    fn on_yield(&self);
    fn on_ack(&self, _ack: ConnectMsg) {}
    fn on_leave_next(&self, next_secret: String);
}

fn generate_ephemeral_key_b64() -> Result<String, ConnectError> {
    let mut raw = [0u8; 32];
    SystemRandom::new()
        .fill(&mut raw)
        .map_err(|_| ConnectError::Random)?;
    // Ensure valid non-zero scalar range for secp256k1.
    raw[0] &= 0x7F;
    if raw.iter().all(|&b| b == 0) {
        raw[31] = 1;
    }
    Ok(URL_SAFE_NO_PAD.encode(raw))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Runs a multi-relay encrypted Connect control loop until `shutdown` fires.
pub async fn run_control_relay_loop(
    secret: String,
    session: Arc<Mutex<ConnectSessionCore>>,
    mut outbox_rx: mpsc::Receiver<ConnectMsg>,
    shutdown: watch::Receiver<bool>,
    sink: Arc<dyn ControlEventSink>,
) -> Result<(), ConnectError> {
    let cipher = Arc::new(GroupCipher::from_encoded_secret(&secret)?);
    let ephemeral_key = Arc::new(generate_ephemeral_key_b64()?);
    let my_pubkey = {
        let probe = NostrEvent::sign_device_event(
            &ephemeral_key,
            CONNECT_CONTROL_KIND,
            vec![vec!["t".into(), cipher.tag.clone()]],
            String::new(),
            0,
        )?;
        probe.pubkey
    };

    let (pub_tx, _) = tokio::sync::broadcast::channel::<String>(128);
    let connected_count = Arc::new(AtomicUsize::new(0));

    let mut relay_handles = Vec::new();
    for &relay in DEFAULT_CONTROL_RELAYS {
        if !CONNECT_RELAYS.contains(&relay) {
            continue;
        }
        let relay_url = relay.to_string();
        let cipher_r = cipher.clone();
        let session_r = session.clone();
        let sink_r = sink.clone();
        let mut pub_rx = pub_tx.subscribe();
        let mut stop_rx = shutdown.clone();
        let connected = connected_count.clone();
        let my_pub = my_pubkey.clone();
        let key_r = ephemeral_key.clone();
        let pub_tx_r = pub_tx.clone();

        relay_handles.push(tokio::spawn(async move {
            let mut backoff_s = 2u64;
            while !*stop_rx.borrow() {
                let ws_cfg = WebSocketConfig::default()
                    .max_message_size(Some(MAX_EVENT_BYTES * 2))
                    .max_frame_size(Some(MAX_EVENT_BYTES * 2));
                let conn = tokio::time::timeout(
                    Duration::from_secs(12),
                    tokio_tungstenite::connect_async_with_config(&relay_url, Some(ws_cfg), false),
                )
                .await;
                let Ok(Ok((mut ws, _))) = conn else {
                    tokio::select! {
                        _ = stop_rx.changed() => break,
                        _ = tokio::time::sleep(Duration::from_secs(backoff_s)) => {}
                    }
                    backoff_s = (backoff_s * 2).min(30);
                    continue;
                };
                backoff_s = 2;
                let count = connected.fetch_add(1, Ordering::AcqRel) + 1;
                let hello = {
                    let mut guard = session_r.lock().await;
                    let msgs = guard.set_relays_connected(count, now_ms());
                    sink_r.on_view(guard.view());
                    msgs
                };
                for msg in hello {
                    if let Ok(frame) = sign_wire_frame(&key_r, &cipher_r, &msg) {
                        let _ = ws.send(Message::Text(frame.into())).await;
                    }
                }
                let since_sec = (now_ms() / 1000).saturating_sub(120);
                let sub = serde_json::json!([
                    "REQ",
                    "sonora-ctrl",
                    { "kinds": [CONNECT_CONTROL_KIND], "#t": [cipher_r.tag], "since": since_sec }
                ]);
                let _ = ws.send(Message::Text(sub.to_string().into())).await;

                loop {
                    tokio::select! {
                        _ = stop_rx.changed() => break,
                        Ok(frame) = pub_rx.recv() => {
                            if ws.send(Message::Text(frame.into())).await.is_err() {
                                break;
                            }
                        }
                        incoming = ws.next() => {
                            match incoming {
                                Some(Ok(Message::Text(txt))) => {
                                    if let Some(msg) = decode_relay_event(&txt, &my_pub, &cipher_r) {
                                        let (outcome, view) = {
                                            let mut guard = session_r.lock().await;
                                            let o = guard.handle_incoming(msg, now_ms());
                                            let v = o.view_changed.then(|| guard.view());
                                            (o, v)
                                        };
                                        if let Some(v) = view {
                                            sink_r.on_view(v);
                                        }
                                        if outcome.yield_pause {
                                            sink_r.on_yield();
                                        }
                                        if let Some(cmd) = outcome.execute_command {
                                            sink_r.on_command(cmd);
                                        }
                                        if let Some((tr, pos)) = outcome.execute_transfer {
                                            sink_r.on_transfer(tr, pos);
                                        }
                                        if let Some(ack) = outcome.ack_received {
                                            sink_r.on_ack(ack);
                                        }
                                        if let Some(next) = outcome.left_next {
                                            sink_r.on_leave_next(next);
                                        }
                                        for reply in outcome.outgoing {
                                            if let Ok(frame) = sign_wire_frame(&key_r, &cipher_r, &reply) {
                                                let _ = pub_tx_r.send(frame);
                                            }
                                        }
                                    }
                                }
                                Some(Ok(Message::Ping(payload))) => {
                                    let _ = ws.send(Message::Pong(payload)).await;
                                }
                                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                                _ => {}
                            }
                        }
                    }
                }
                let prev = connected.fetch_sub(1, Ordering::AcqRel);
                let after = prev.saturating_sub(1);
                let mut guard = session_r.lock().await;
                let _ = guard.set_relays_connected(after, now_ms());
                sink_r.on_view(guard.view());
                if *stop_rx.borrow() {
                    break;
                }
                tokio::select! {
                    _ = stop_rx.changed() => break,
                    _ = tokio::time::sleep(Duration::from_secs(backoff_s)) => {}
                }
                backoff_s = (backoff_s * 2).min(30);
            }
        }));
    }

    let mut stop_main = shutdown.clone();
    let mut ticker = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = stop_main.changed() => {
                if *stop_main.borrow() {
                    let leave = session.lock().await.make_leave(now_ms(), None);
                    if let Ok(frame) = sign_wire_frame(&ephemeral_key, &cipher, &leave) {
                        let _ = pub_tx.send(frame);
                    }
                    tokio::time::sleep(Duration::from_millis(350)).await;
                    break;
                }
            }
            Some(msg) = outbox_rx.recv() => {
                if let Ok(frame) = sign_wire_frame(&ephemeral_key, &cipher, &msg) {
                    let _ = pub_tx.send(frame);
                }
            }
            _ = ticker.tick() => {
                let (msgs, changed, view) = {
                    let mut guard = session.lock().await;
                    let (m, c) = guard.tick(now_ms());
                    let v = c.then(|| guard.view());
                    (m, c, v)
                };
                if changed {
                    if let Some(v) = view {
                        sink.on_view(v);
                    }
                }
                for m in msgs {
                    if let Ok(frame) = sign_wire_frame(&ephemeral_key, &cipher, &m) {
                        let _ = pub_tx.send(frame);
                    }
                }
            }
        }
    }
    for h in relay_handles {
        h.abort();
    }
    Ok(())
}

fn sign_wire_frame(
    encoded_key: &str,
    cipher: &GroupCipher,
    msg: &ConnectMsg,
) -> Result<String, ConnectError> {
    let sealed = fit_sealed(msg, cipher, MAX_SEALED)?;
    let event = NostrEvent::sign_device_event(
        encoded_key,
        CONNECT_CONTROL_KIND,
        vec![vec!["t".into(), cipher.tag.clone()]],
        sealed,
        (now_ms() / 1000).max(0) as u64,
    )?;
    Ok(serde_json::json!(["EVENT", event]).to_string())
}

fn decode_relay_event(raw: &str, my_pubkey: &str, cipher: &GroupCipher) -> Option<ConnectMsg> {
    let arr: Vec<serde_json::Value> = serde_json::from_str(raw).ok()?;
    if arr.first()?.as_str()? != "EVENT" {
        return None;
    }
    let event: NostrEvent = serde_json::from_value(arr.get(2)?.clone()).ok()?;
    if event.kind != CONNECT_CONTROL_KIND || event.pubkey == my_pubkey {
        return None;
    }
    event.verify().ok()?;
    let plain = cipher.open(&event.content).ok()?;
    ConnectMsg::decode(&plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, title: &str) -> CTrack {
        CTrack {
            id: id.into(),
            title: title.into(),
            artist: "Artist".into(),
            thumb: None,
            length: Some("3:10".into()),
            album: None,
        }
    }

    #[test]
    fn wire_format_matches_android_json_discriminator_and_camel_case() {
        let msg = ConnectMsg::State {
            from: "phone1".into(),
            seq: 100,
            at: 200,
            track: Some(track("dQw4w9WgXcQ", "Song")),
            private: false,
            playing: true,
            pos: 15_000,
            queue: vec![track("aaaaaaaaaaa", "Next")],
            volume: 0.8,
            shuffle: true,
            smart: true,
            can_smart: true,
            repeat: "all".into(),
            autoplay: Some(true),
            since: Some(150),
            quality: Some("Lossless".into()),
            wants: Some(true),
        };
        let encoded = msg.encode().unwrap();
        let val: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(val["type"], "state");
        assert_eq!(val["canSmart"], true);
        let decoded = ConnectMsg::decode(&encoded).unwrap();
        assert_eq!(decoded, msg);
    }

    #[test]
    fn fit_sealed_trims_queue_while_preserving_transfer_start_track() {
        let cipher =
            GroupCipher::from_encoded_secret("AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE")
                .unwrap();
        let queue: Vec<CTrack> = (0..120)
            .map(|i| track(&format!("vid{i:08}"), "Long Title With Padding"))
            .collect();
        let msg = ConnectMsg::Transfer {
            from: "a".into(),
            seq: 1,
            at: 10,
            to: "b".into(),
            id: "req1".into(),
            queue,
            index: 5,
            pos: 4000,
            playing: true,
        };
        let sealed = fit_sealed(&msg, &cipher, 2_000).unwrap();
        assert!(sealed.len() <= 2_000);
        let opened = ConnectMsg::decode(&cipher.open(&sealed).unwrap()).unwrap();
        match opened {
            ConnectMsg::Transfer { queue, index, .. } => {
                assert_eq!(index, 0);
                assert_eq!(queue[0].id, "vid00000005");
            }
            _ => panic!("expected transfer"),
        }
    }

    #[test]
    fn replay_guard_drops_duplicates_out_of_order_and_pre_leave_messages() {
        let mut g = ConnectReplayGuard::default();
        let p1 = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 10,
            at: 10,
            name: "Phone".into(),
            form: "phone".into(),
            active: false,
        };
        let p_old = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 9,
            at: 9,
            name: "Old".into(),
            form: "phone".into(),
            active: false,
        };
        let leave = ConnectMsg::Leave {
            from: "phone".into(),
            seq: 20,
            at: 20,
            next: None,
        };
        let p_pre_leave = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 15,
            at: 15,
            name: "Pre".into(),
            form: "phone".into(),
            active: false,
        };
        assert_eq!(g.accept("desk", &p1), GuardDecision::Accept);
        assert_eq!(g.accept("desk", &p1), GuardDecision::Drop);
        assert_eq!(g.accept("desk", &p_old), GuardDecision::Drop);
        assert_eq!(g.accept("desk", &leave), GuardDecision::Accept);
        assert_eq!(g.accept("desk", &p_pre_leave), GuardDecision::Drop);
    }

    #[test]
    fn stale_leave_triggers_reannounce_instead_of_dropping_device() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 100);
        let p = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 200,
            at: 200,
            name: "Phone".into(),
            form: "phone".into(),
            active: false,
        };
        let _ = core.handle_incoming(p, 200);
        let stale_leave = ConnectMsg::Leave {
            from: "phone".into(),
            seq: 150,
            at: 150,
            next: Some("newsecret".into()),
        };
        let out = core.handle_incoming(stale_leave, 210);
        assert!(out.left_next.is_none());
        assert!(core.view().devices.iter().any(|d| d.id == "phone"));
        assert!(
            out.outgoing
                .iter()
                .any(|m| matches!(m, ConnectMsg::Presence { .. }))
        );
    }

    #[test]
    fn clock_offset_prefers_lowest_rtt_and_adjusts_transfer_pos() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 1_000);
        let _ = core.handle_incoming(
            ConnectMsg::Pong {
                from: "phone".into(),
                seq: 1,
                at: 5_000,
                to: "desk".into(),
                c: 1_000,
                h: 5_200,
            },
            1_400,
        );
        // Phone clock is ~4,000 ms ahead of desk clock (offset = 5200 - 1200 = 4000).
        let transfer = ConnectMsg::Transfer {
            from: "phone".into(),
            seq: 2,
            at: 6_000,
            to: "desk".into(),
            id: "tr1".into(),
            queue: vec![track("dQw4w9WgXcQ", "Song")],
            index: 0,
            pos: 10_000,
            playing: true,
        };
        let outcome = core.handle_incoming(transfer, 2_500);
        let (_, adjusted) = outcome.execute_transfer.expect("transfer accepted");
        // transit = 2500 - (6000 - 4000) = 500 ms -> adjusted = 10500 ms.
        assert_eq!(adjusted, 10_500);
    }

    #[test]
    fn active_device_and_yield_follow_latest_meant_takeover() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 1_000);
        let _ = core.set_local_snapshot(
            Some(LocalSnapshot {
                track: Some(track("aaaaaaaaaaa", "Local")),
                private: false,
                playing: true,
                pos: 0,
                queue: vec![],
                volume: 1.0,
                shuffle: false,
                smart: false,
                can_smart: false,
                repeat: "off".into(),
                autoplay: Some(true),
                quality: None,
                wants: Some(true),
            }),
            1_000,
        );
        assert_eq!(core.active_device_id().as_deref(), Some("desk"));
        let st = ConnectMsg::State {
            from: "phone".into(),
            seq: 5,
            at: 5_000,
            track: Some(track("bbbbbbbbbbb", "Remote")),
            private: false,
            playing: true,
            pos: 0,
            queue: vec![],
            volume: 1.0,
            shuffle: false,
            smart: false,
            can_smart: false,
            repeat: "off".into(),
            autoplay: Some(true),
            since: Some(5_000),
            quality: None,
            wants: Some(true),
        };
        let outcome = core.handle_incoming(st, 5_000);
        assert!(outcome.yield_pause);
        assert_eq!(core.active_device_id().as_deref(), Some("phone"));
    }

    #[test]
    fn tick_prunes_gone_devices_only_when_relays_connected() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 0);
        let _ = core.handle_incoming(
            ConnectMsg::Presence {
                from: "phone".into(),
                seq: 1,
                at: 1_000,
                name: "Phone".into(),
                form: "phone".into(),
                active: false,
            },
            1_000,
        );
        // No relays connected: device stays alive even past GONE_MS.
        let (_, changed_offline) = core.tick(100_000);
        assert!(!changed_offline);
        assert_eq!(core.view().devices.len(), 1);
        // Relays connected: now stale device is pruned after GONE_MS.
        let _ = core.set_relays_connected(1, 100_000);
        let (_, changed_online) = core.tick(200_000);
        assert!(changed_online);
        assert!(core.view().devices.is_empty());
    }
}
