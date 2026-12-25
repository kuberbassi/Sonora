use futures_util::{SinkExt, StreamExt};
use ring::aead;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::connect::{derive, hex, open_bytes, seal_bytes, NostrEvent, MAX_EVENT_BYTES};

pub const TOGETHER_EVENT_KIND: u32 = 21422;
/// Unambiguous 32-character alphabet (no 0/O or 1/I), matching Android `RoomCode.kt` and desktop `crypto.ts`.
pub const ROOM_CODE_ALPHABET: &str = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
pub const ROOM_CODE_LEN: usize = 12;
pub const MAX_CHAT_LEN: usize = 500;
pub const MAX_ROOM_MEMBERS: usize = 32;
pub const MEMBER_TIMEOUT_MS: i64 = 45_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub thumb: Option<String>,
    #[serde(default)]
    pub length: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomMember {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub host: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RoomMsg {
    Hello { name: String },
    Here { name: String },
    Bye,
    State {
        seq: i64,
        host: String,
        #[serde(default)]
        track: Option<RoomTrack>,
        #[serde(default)]
        private: bool,
        #[serde(default)]
        playing: bool,
        #[serde(default)]
        pos: i64,
        #[serde(default)]
        at: i64,
        #[serde(default)]
        next: Vec<RoomTrack>,
        #[serde(default)]
        members: Vec<RoomMember>,
        #[serde(default)]
        open: bool,
    },
    End,
    Ping { c: i64 },
    Pong { c: i64, h: i64, to: String },
    Ask {
        action: String,
        #[serde(default)]
        pos: i64,
        #[serde(default)]
        track: Option<RoomTrack>,
    },
    Chat { text: String },
    Pending { to: String, host: String },
    Admit {
        to: String,
        key: String,
        epoch: i32,
        host: String,
    },
    Deny {
        to: String,
        #[serde(default)]
        removed: bool,
        #[serde(default)]
        host: String,
    },
    Voice {
        seq: u32,
        data: String,
        #[serde(default)]
        done: bool,
    },
}

/// Parses a 12-character room code or Sonora invite link into its canonical uppercase form.
/// Mirrors Android `RoomCode.parse` and desktop `launcher/src/together/crypto.ts`.
pub fn parse_room_code(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let candidate = if let Some(rest) = lower.strip_prefix("sonora://together/") {
        &trimmed[trimmed.len() - rest.len()..]
    } else if let Some(pos) = lower.find("/together/#code=") {
        let prefix = &lower[..pos];
        if prefix != "https://sonora.kuberbassi.com" && prefix != "https://kuberbassi.github.io/sonora" {
            return None;
        }
        &trimmed[pos + "/together/#code=".len()..]
    } else if let Some(pos) = lower.find("/together#code=") {
        let prefix = &lower[..pos];
        if prefix != "https://sonora.kuberbassi.com" && prefix != "https://kuberbassi.github.io/sonora" {
            return None;
        }
        &trimmed[pos + "/together#code=".len()..]
    } else if trimmed.contains("://") {
        return None;
    } else {
        trimmed
    };
    let candidate = candidate.trim_matches('/');
    if !candidate
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || c == '-')
    {
        return None;
    }
    let cleaned: String = candidate
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if cleaned.len() == ROOM_CODE_LEN && cleaned.chars().all(|c| ROOM_CODE_ALPHABET.contains(c)) {
        Some(cleaned)
    } else {
        None
    }
}

pub fn is_valid_room_code(code: &str) -> bool {
    let clean = code.trim();
    clean.len() == ROOM_CODE_LEN
        && clean
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && clean.chars().all(|c| ROOM_CODE_ALPHABET.contains(c))
}

pub fn estimate_clock_offset_ms(sent_at_ms: i64, host_ms: i64, received_at_ms: i64) -> i64 {
    let mid = sent_at_ms.saturating_add(received_at_ms) / 2;
    host_ms.saturating_sub(mid)
}

#[derive(Debug, Clone, Default)]
pub struct RoomSessionState {
    pub host_id: Option<String>,
    pub last_seq: i64,
    pub track: Option<RoomTrack>,
    pub private: bool,
    pub playing: bool,
    pub pos_ms: i64,
    pub at_ms: i64,
    pub open_controls: bool,
    pub next: Vec<RoomTrack>,
    pub members: Vec<RoomMember>,
    pub ended: bool,
    seen_at: HashMap<String, i64>,
}

impl RoomSessionState {
    pub fn apply_msg(&mut self, from_id: &str, msg: RoomMsg, now_ms: i64) -> bool {
        if self.ended {
            return false;
        }
        match msg {
            RoomMsg::Hello { name } | RoomMsg::Here { name } => {
                if self.members.len() >= MAX_ROOM_MEMBERS
                    && !self.members.iter().any(|m| m.id == from_id)
                {
                    return false;
                }
                let clean_name: String = name.trim().chars().take(60).collect();
                if let Some(m) = self.members.iter_mut().find(|m| m.id == from_id) {
                    if !clean_name.is_empty() {
                        m.name = clean_name;
                    }
                } else {
                    self.members.push(RoomMember {
                        id: from_id.to_string(),
                        name: if clean_name.is_empty() { "Listener".into() } else { clean_name },
                        host: self.host_id.as_deref() == Some(from_id),
                    });
                }
                self.seen_at.insert(from_id.to_string(), now_ms);
                true
            }
            RoomMsg::Bye => {
                self.members.retain(|m| m.id != from_id);
                self.seen_at.remove(from_id);
                true
            }
            RoomMsg::State {
                seq,
                host,
                track,
                private,
                playing,
                pos,
                at,
                next,
                members,
                open,
            } => {
                if seq <= self.last_seq {
                    return false;
                }
                if let Some(ref cur_host) = self.host_id {
                    if cur_host != &host && from_id != cur_host {
                        return false;
                    }
                }
                self.last_seq = seq;
                self.host_id = Some(host);
                self.track = track;
                self.private = private;
                self.playing = playing;
                self.pos_ms = pos.max(0);
                self.at_ms = at;
                self.next = next;
                self.members = members;
                self.open_controls = open;
                self.seen_at.insert(from_id.to_string(), now_ms);
                true
            }
            RoomMsg::End => {
                if self.host_id.as_deref() == Some(from_id) || self.host_id.is_none() {
                    self.ended = true;
                    self.playing = false;
                    true
                } else {
                    false
                }
            }
            RoomMsg::Chat { text } => {
                let clean = text.trim();
                !clean.is_empty() && clean.chars().count() <= MAX_CHAT_LEN
            }
            _ => true,
        }
    }

    pub fn prune_stale_members(&mut self, now_ms: i64) {
        let host = self.host_id.clone();
        self.members.retain(|m| {
            host.as_deref() == Some(m.id.as_str())
                || self
                    .seen_at
                    .get(&m.id)
                    .is_some_and(|&t| now_ms.saturating_sub(t) <= MEMBER_TIMEOUT_MS)
        });
    }

    pub fn projected_pos_ms(&self, now_ms: i64, clock_offset_ms: i64) -> i64 {
        if !self.playing {
            return self.pos_ms;
        }
        let host_now = now_ms.saturating_add(clock_offset_ms);
        let delta = host_now.saturating_sub(self.at_ms).max(0);
        self.pos_ms.saturating_add(delta)
    }
}

/// Packs raw AAC frames identically to Android `VoiceFrames.kt`:
/// each frame prefixed with a 2-byte big-endian length.
pub fn pack_voice_frames(frames: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for f in frames {
        if f.is_empty() || f.len() > 0xFFFF {
            return Err("Invalid AAC voice frame size".into());
        }
        out.extend_from_slice(&(f.len() as u16).to_be_bytes());
        out.extend_from_slice(f);
    }
    Ok(out)
}

/// Unpacks length-prefixed AAC voice frames, returning `None` on truncation or zero length.
pub fn unpack_voice_frames(data: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut frames = Vec::new();
    let mut i = 0usize;
    while i < data.len() {
        if i + 2 > data.len() {
            return None;
        }
        let n = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
        i += 2;
        if n == 0 || i + n > data.len() {
            return None;
        }
        frames.push(data[i..i + n].to_vec());
        i += n;
    }
    Some(frames)
}

/// Domain-separated encrypted relay envelope for Together listening rooms.
#[derive(Debug, Clone)]
pub struct RoomRelayKey {
    sign_key: [u8; 32],
    enc_key: [u8; 32],
    tag: String,
}

impl RoomRelayKey {
    pub fn from_room_secret(secret: &[u8]) -> Result<Self, String> {
        if secret.len() < 16 {
            return Err("Room secret too short".into());
        }
        let sign_key: [u8; 32] = derive(secret, "sonora/together/sign").map_err(|e| e.to_string())?;
        let enc_key: [u8; 32] = derive(secret, "sonora/together/key").map_err(|e| e.to_string())?;
        let tag_bytes: [u8; 16] = derive(secret, "sonora/together/tag").map_err(|e| e.to_string())?;
        Ok(Self {
            sign_key,
            enc_key,
            tag: hex(&tag_bytes),
        })
    }

    pub fn tag(&self) -> &str {
        &self.tag
    }

    fn aead_key(&self) -> Result<aead::LessSafeKey, String> {
        let unbound = aead::UnboundKey::new(&aead::AES_256_GCM, &self.enc_key)
            .map_err(|_| "Invalid AEAD key".to_string())?;
        Ok(aead::LessSafeKey::new(unbound))
    }

    pub fn seal_msg(&self, msg: &RoomMsg, created_at: u64) -> Result<NostrEvent, String> {
        let plain = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
        let key = self.aead_key()?;
        let sealed = seal_bytes(&key, &self.tag, plain).map_err(|e| e.to_string())?;
        if sealed.len() > MAX_EVENT_BYTES {
            return Err("Room message exceeds relay byte limit".into());
        }
        let signing = k256::schnorr::SigningKey::from_bytes(&self.sign_key)
            .map_err(|_| "Invalid room signing key".to_string())?;
        let mut ev = NostrEvent {
            id: String::new(),
            pubkey: hex(&signing.verifying_key().to_bytes()),
            created_at,
            kind: TOGETHER_EVENT_KIND,
            tags: vec![vec!["t".to_string(), self.tag.clone()]],
            content: sealed,
            sig: String::new(),
        };
        ev.sign(&signing).map_err(|e| e.to_string())?;
        Ok(ev)
    }

    pub fn open_event(&self, ev: &NostrEvent) -> Result<RoomMsg, String> {
        if ev.kind != TOGETHER_EVENT_KIND {
            return Err("Unexpected room event kind".into());
        }
        ev.verify().map_err(|e| e.to_string())?;
        let matches_tag = ev
            .tags
            .iter()
            .any(|t| t.len() >= 2 && t[0] == "t" && t[1] == self.tag);
        if !matches_tag {
            return Err("Room event tag mismatch".into());
        }
        let key = self.aead_key()?;
        let plain = open_bytes(&key, &self.tag, &ev.content).map_err(|e| e.to_string())?;
        serde_json::from_slice(&plain).map_err(|e| e.to_string())
    }
}

/// Sends sealed room events and fetches recent room events over a single Nostr WebSocket relay.
pub async fn exchange_room_messages(
    relay_url: &str,
    key: &RoomRelayKey,
    outgoing: &[NostrEvent],
    since_sec: u64,
) -> Result<(Vec<RoomMsg>, usize), String> {
    let connect = tokio::time::timeout(Duration::from_secs(6), connect_async(relay_url))
        .await
        .map_err(|_| "Relay connect timeout".to_string())?
        .map_err(|e| e.to_string())?;
    let (mut ws, _) = connect;

    for ev in outgoing {
        let frame = json!(["EVENT", ev]).to_string();
        ws.send(WsMessage::Text(frame.into()))
            .await
            .map_err(|e| e.to_string())?;
    }

    let sub_id = format!("tg-{}", &key.tag[..8]);
    let req = json!([
        "REQ",
        sub_id,
        { "kinds": [TOGETHER_EVENT_KIND], "#t": [key.tag], "since": since_sec, "limit": 64 }
    ])
    .to_string();
    ws.send(WsMessage::Text(req.into()))
        .await
        .map_err(|e| e.to_string())?;

    let mut received = Vec::new();
    let mut acked = 0usize;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while tokio::time::Instant::now() < deadline {
        let Ok(Some(Ok(msg))) = tokio::time::timeout(Duration::from_millis(600), ws.next()).await else {
            break;
        };
        let WsMessage::Text(txt) = msg else {
            continue;
        };
        let Ok(arr) = serde_json::from_str::<Vec<Value>>(&txt) else {
            continue;
        };
        match arr.first().and_then(Value::as_str) {
            Some("OK") => {
                if arr.get(2).and_then(Value::as_bool) == Some(true) {
                    acked += 1;
                }
            }
            Some("EVENT") => {
                if let Some(ev_val) = arr.get(2) {
                    if let Ok(ev) = serde_json::from_value::<NostrEvent>(ev_val.clone()) {
                        if let Ok(rm) = key.open_event(&ev) {
                            received.push(rm);
                        }
                    }
                }
            }
            Some("EOSE") => break,
            _ => {}
        }
    }
    let _ = ws.send(WsMessage::Text(json!(["CLOSE", sub_id]).to_string().into())).await;
    let _ = ws.close(None).await;
    Ok((received, acked))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_wire_format_and_state_progression_match_android() {
        let msg = RoomMsg::State {
            seq: 5,
            host: "host1".into(),
            track: Some(RoomTrack {
                id: "dQw4w9WgXcQ".into(),
                title: "Song".into(),
                artist: "Artist".into(),
                thumb: None,
                length: Some("3:33".into()),
                album: None,
            }),
            private: false,
            playing: true,
            pos: 10_000,
            at: 1_000_000,
            next: vec![],
            members: vec![RoomMember { id: "host1".into(), name: "Host".into(), host: true }],
            open: true,
        };
        let encoded = serde_json::to_string(&msg).unwrap();
        assert!(encoded.contains(r#""type":"state""#));
        let mut session = RoomSessionState::default();
        assert!(session.apply_msg("host1", msg.clone(), 1_000_000));
        // Replay with same seq is rejected.
        assert!(!session.apply_msg("host1", msg, 1_001_000));
        // Clock projection advances while playing.
        let offset = estimate_clock_offset_ms(999_900, 1_000_000, 1_000_100);
        assert_eq!(offset, 0);
        assert_eq!(session.projected_pos_ms(1_002_500, offset), 12_500);
        // Host end closes room.
        assert!(session.apply_msg("host1", RoomMsg::End, 1_003_000));
        assert!(session.ended);
        assert!(!session.playing);
    }

    #[test]
    fn room_code_and_member_pruning_behave_safely() {
        assert!(is_valid_room_code("K7QXM2PA9DTE"));
        assert!(!is_valid_room_code("AB12CD"));
        assert!(!is_valid_room_code("00001111OOOO"));
        assert!(!is_valid_room_code("K7QX-M2PA-9DTE"));
        assert_eq!(parse_room_code("k7qx m2pa-9dte").as_deref(), Some("K7QXM2PA9DTE"));
        assert_eq!(
            parse_room_code("https://sonora.kuberbassi.com/together/#code=K7QX-M2PA-9DTE").as_deref(),
            Some("K7QXM2PA9DTE")
        );
        assert_eq!(
            parse_room_code("https://kuberbassi.github.io/Sonora/together/#code=k7qxm2pa9dte").as_deref(),
            Some("K7QXM2PA9DTE")
        );
        assert_eq!(
            parse_room_code("sonora://together/K7QXM2PA9DTE").as_deref(),
            Some("K7QXM2PA9DTE")
        );
        assert!(parse_room_code("https://example.com/together/#code=K7QXM2PA9DTE").is_none());
        assert!(parse_room_code("K7QX-0000-9DTE").is_none());

        let mut session = RoomSessionState::default();
        session.apply_msg("guest1", RoomMsg::Hello { name: "Guest".into() }, 1_000);
        assert_eq!(session.members.len(), 1);
        session.prune_stale_members(1_000 + MEMBER_TIMEOUT_MS + 1);
        assert!(session.members.is_empty());
    }

    #[test]
    fn voice_frames_pack_and_unpack_match_android_wire_format() {
        let frames = vec![vec![0xAA, 0xBB, 0xCC], vec![0x01, 0x02]];
        let packed = pack_voice_frames(&frames).unwrap();
        assert_eq!(packed, vec![0x00, 0x03, 0xAA, 0xBB, 0xCC, 0x00, 0x02, 0x01, 0x02]);
        assert_eq!(unpack_voice_frames(&packed).unwrap(), frames);
        assert!(unpack_voice_frames(&[0x00, 0x05, 0x01]).is_none());
        assert!(pack_voice_frames(&[vec![]]).is_err());
    }

    #[test]
    fn room_relay_key_seals_verifies_and_opens_messages() {
        let k1 = RoomRelayKey::from_room_secret(b"0123456789abcdef0123456789abcdef").unwrap();
        let k2 = RoomRelayKey::from_room_secret(b"fedcba9876543210fedcba9876543210").unwrap();
        let msg = RoomMsg::Chat { text: "hello room".into() };
        let ev = k1.seal_msg(&msg, 1_800_000_000).unwrap();
        assert_eq!(ev.kind, TOGETHER_EVENT_KIND);
        assert!(ev.verify().is_ok());
        assert_eq!(k1.open_event(&ev).unwrap(), msg);
        assert!(k2.open_event(&ev).is_err());
    }
}

/// Sign an Android-compatible room event with an ephemeral session key.
pub fn sign_room_event(
    private_key: &[u8],
    tags: Vec<Vec<String>>,
    content: String,
    created_at: u64,
) -> Result<NostrEvent, String> {
    let signing = k256::schnorr::SigningKey::from_bytes(private_key)
        .map_err(|_| "Invalid room identity".to_string())?;
    let mut event = NostrEvent {
        id: String::new(),
        pubkey: hex(&signing.verifying_key().to_bytes()),
        created_at,
        kind: 21420,
        tags,
        content,
        sig: String::new(),
    };
    if event.content.len() > MAX_EVENT_BYTES {
        return Err("Room message exceeds size limit".into());
    }
    event.sign(&signing).map_err(|e| e.to_string())?;
    Ok(event)
}

/// Derive the x-only secp256k1 shared secret used for room admission.
pub fn room_shared_secret(private_key: &[u8], public_key: &[u8]) -> Result<Vec<u8>, String> {
    use k256::elliptic_curve::sec1::ToEncodedPoint;
    let secret = k256::SecretKey::from_slice(private_key)
        .map_err(|_| "Invalid room identity".to_string())?;
    if public_key.len() != 32 {
        return Err("Invalid room public key".into());
    }
    let mut encoded = vec![2];
    encoded.extend_from_slice(public_key);
    let public = k256::PublicKey::from_sec1_bytes(&encoded)
        .map_err(|_| "Invalid room public key".to_string())?;
    let shared = k256::ProjectivePoint::from(*public.as_affine()) * *secret.to_nonzero_scalar().as_ref();
    let point = k256::AffinePoint::from(shared).to_encoded_point(true);
    Ok(point.as_bytes()[1..].to_vec())
}

#[cfg(test)]
mod desktop_room_crypto_tests {
    use super::*;

    #[test]
    fn android_room_events_are_signed_and_admission_keys_agree() {
        let alice = [1u8; 32];
        let bob = [2u8; 32];
        let tags = vec![vec!["t".to_string(), "room-tag".to_string()]];
        let a = sign_room_event(&alice, tags.clone(), "sealed".into(), 100).unwrap();
        let b = sign_room_event(&bob, tags, "sealed".into(), 101).unwrap();
        assert_eq!(a.kind, 21420);
        assert!(a.verify().is_ok());
        let a_key = k256::schnorr::SigningKey::from_bytes(&alice).unwrap().verifying_key().to_bytes();
        let b_key = k256::schnorr::SigningKey::from_bytes(&bob).unwrap().verifying_key().to_bytes();
        assert_eq!(room_shared_secret(&alice, &b_key).unwrap(), room_shared_secret(&bob, &a_key).unwrap());
        let mut tampered = b;
        tampered.content = "modified".into();
        assert!(tampered.verify().is_err());
    }
}
