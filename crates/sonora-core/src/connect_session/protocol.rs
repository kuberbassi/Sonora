use super::*;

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

