//! Wire compatibility for Sonora's existing encrypted Connect play mail.

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use futures_util::{SinkExt, StreamExt};
use k256::schnorr::{Signature, SigningKey};
use ring::{
    aead, digest, hkdf,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use sonora_db::PlayEntry;
use sonora_model::Track;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::time::Duration;
use thiserror::Error;
use tokio_tungstenite::tungstenite::{Message, protocol::WebSocketConfig};

pub const PLAY_MAIL_KIND: u32 = 30078;
pub const PLAY_MAIL_LIMIT: usize = 80;
pub(crate) const MAX_EVENT_BYTES: usize = 256 * 1024;
pub const CONNECT_RELAYS: &[&str] = &[
    "wss://relay.primal.net",
    "wss://relay.snort.social",
    "wss://relay.damus.io",
    "wss://nos.lol",
    "wss://nostr.mom",
    "wss://relay.nostr.net",
    "wss://nostr-pub.wellorder.net",
    "wss://offchain.pub",
];

#[derive(Debug, Error)]
pub enum ConnectError {
    #[error("invalid Connect data")]
    InvalidData,
    #[error("Connect authentication failed")]
    Authentication,
    #[error("Connect random source unavailable")]
    Random,
    #[error("Connect serialization failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Connect relay unavailable or exchange incomplete")]
    Relay,
}

/// A completed subscription and the event IDs explicitly accepted by the relay.
#[derive(Debug, Default)]
pub struct RelayExchange {
    pub received: Vec<PlaysBox>,
    pub accepted: HashSet<String>,
}

/// Local publication state. A fingerprint is recorded only after a relay ACK.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PublicationState {
    pub fingerprints: BTreeMap<String, String>,
    pub last_full_ms: i64,
    pub last_created: u64,
    #[serde(default)]
    pub full_in_progress: bool,
}

pub struct PublicationPlan {
    pub events: Vec<NostrEvent>,
    fingerprints: BTreeMap<String, (String, String)>,
    state: PublicationState,
    complete: bool,
    now_ms: i64,
    full: bool,
}

impl PublicationPlan {
    pub fn prepare(
        mail: &PlayMail,
        boxes: &[PlaysBox],
        mut state: PublicationState,
        now_ms: i64,
    ) -> Result<Self, ConnectError> {
        let full =
            state.full_in_progress || now_ms.saturating_sub(state.last_full_ms) >= 7 * 86_400_000;
        if full && !state.full_in_progress {
            state.fingerprints.clear();
            state.full_in_progress = true;
        }
        let mut events = Vec::new();
        let mut fingerprints = BTreeMap::new();
        let mut complete = true;
        for b in boxes {
            let tag = mail.tag(b)?;
            let print = hex(digest::digest(&digest::SHA256, &serde_json::to_vec(b)?).as_ref());
            if state.fingerprints.get(&tag) == Some(&print) {
                continue;
            }
            if events.len() == 128 {
                complete = false;
                break;
            }
            state.last_created = state
                .last_created
                .saturating_add(1)
                .max(now_ms.max(0) as u64 / 1000);
            let event = mail.seal(b, state.last_created)?;
            fingerprints.insert(event.id.clone(), (tag, print));
            events.push(event);
        }
        Ok(Self {
            events,
            fingerprints,
            state,
            complete,
            now_ms,
            full,
        })
    }

    pub fn acknowledged(mut self, accepted: &HashSet<String>) -> PublicationState {
        for (id, (tag, fingerprint)) in self.fingerprints {
            if accepted.contains(&id) {
                self.state.fingerprints.insert(tag, fingerprint);
            }
        }
        if self.full
            && self.complete
            && self.events.iter().all(|event| accepted.contains(&event.id))
        {
            self.state.last_full_ms = self.now_ms;
            self.state.full_in_progress = false;
        }
        self.state
    }
}

/// Build the same UTC-day boxes as Android. Only eligible actual listens are sent.
pub fn history_boxes(device: &str, rows: Vec<PlayEntry>) -> Vec<PlaysBox> {
    let mut days: BTreeMap<String, Vec<SharedPlay>> = BTreeMap::new();
    for row in rows {
        let track = row.track;
        let Some(heard) = row.heard_ms else {
            continue;
        };
        let threshold = track
            .duration_ms
            .filter(|&n| n > 0)
            .map_or(30_000, |n| (n / 2).min(30_000));
        if heard < threshold as i64 || !crate::downloads::is_youtube_id(&track.id) {
            continue;
        }
        let Ok(at) = time::OffsetDateTime::from_unix_timestamp(row.played_at_ms.div_euclid(1000))
        else {
            continue;
        };
        days.entry(at.date().to_string())
            .or_default()
            .push(SharedPlay {
                video_id: track.id,
                title: track.title,
                artist: track.artist,
                album_name: track.album_name,
                duration_text: track.duration_text,
                thumbnail_url: track.thumbnail_url,
                played_at: row.played_at_ms,
                listened_ms: heard,
            });
    }
    let mut boxes = Vec::new();
    for (day, mut plays) in days.into_iter().rev() {
        plays.sort_by(|a, b| (a.played_at, &a.video_id).cmp(&(b.played_at, &b.video_id)));
        for (part, chunk) in plays.chunks(PLAY_MAIL_LIMIT).enumerate() {
            boxes.push(PlaysBox {
                device: device.to_owned(),
                day: day.clone(),
                part: part as u32,
                plays: chunk.to_vec(),
                account_plays: Vec::new(),
            });
        }
    }
    boxes
}

pub fn account_history_boxes(device: &str, rows: Vec<PlayEntry>) -> Vec<PlaysBox> {
    history_boxes(device, rows).into_iter().map(|mut box_data| {
        box_data.part += 10_000;
        box_data.account_plays = std::mem::take(&mut box_data.plays);
        box_data
    }).collect()
}

pub fn imported_account_plays(box_data: &PlaysBox) -> Vec<PlayEntry> {
    imported_play_entries(box_data.account_plays.clone())
}

pub fn imported_plays(b: PlaysBox) -> Vec<PlayEntry> {
    imported_play_entries(b.plays)
}

fn imported_play_entries(plays: Vec<SharedPlay>) -> Vec<PlayEntry> {
    plays.into_iter()
        .filter(|p| crate::downloads::is_youtube_id(&p.video_id))
        .map(|p| PlayEntry {
            track: Track {
                id: p.video_id,
                title: p.title,
                artist: p.artist,
                artist_id: None,
                album_name: p.album_name,
                album_id: None,
                duration_ms: p
                    .duration_text
                    .as_deref()
                    .and_then(sonora_model::parse_duration_ms),
                duration_text: p.duration_text,
                thumbnail_url: p.thumbnail_url,
                is_explicit: false,
                queue_source: None,
                is_video: false,
            },
            played_at_ms: p.played_at,
            heard_ms: Some(p.listened_ms),
        })
        .collect()
}

/// Exchange encrypted history with one of the existing Connect relays.
/// Local callers must retain pending writes until their event IDs are acknowledged.
pub async fn exchange_play_mail(
    relay: &str,
    mail: &PlayMail,
    outgoing: &[NostrEvent],
) -> Result<RelayExchange, ConnectError> {
    if !CONNECT_RELAYS.contains(&relay) || outgoing.len() > 128 {
        return Err(ConnectError::InvalidData);
    }
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_EVENT_BYTES * 2))
        .max_frame_size(Some(MAX_EVENT_BYTES * 2));
    tokio::time::timeout(Duration::from_secs(30), async {
        let (socket, _) = tokio_tungstenite::connect_async_with_config(relay, Some(config), false)
            .await
            .map_err(|_| ConnectError::Relay)?;
        exchange_socket(socket, mail, outgoing).await
    })
    .await
    .map_err(|_| ConnectError::Relay)?
}

async fn exchange_socket<S>(
    mut socket: tokio_tungstenite::WebSocketStream<S>,
    mail: &PlayMail,
    outgoing: &[NostrEvent],
) -> Result<RelayExchange, ConnectError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let subscribe = serde_json::json!(["REQ", "sonora-plays", {"kinds": [PLAY_MAIL_KIND], "authors": [mail.author()]}]);
    socket
        .send(Message::Text(subscribe.to_string().into()))
        .await
        .map_err(|_| ConnectError::Relay)?;
    let mut result = RelayExchange::default();
    let mut total = 0usize;
    let mut seen = HashSet::new();
    let mut eose = false;
    while let Some(frame) = socket.next().await {
        let frame = frame.map_err(|_| ConnectError::Relay)?;
        let Message::Text(text) = frame else {
            continue;
        };
        total = total.saturating_add(text.len());
        if total > 16 * 1024 * 1024 {
            return Err(ConnectError::InvalidData);
        }
        let Ok(message) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        match message.get(0).and_then(|v| v.as_str()) {
            Some("EOSE") if message[1] == "sonora-plays" => {
                eose = true;
                break;
            }
            Some("CLOSED") => return Err(ConnectError::Relay),
            Some("EVENT") if message[1] == "sonora-plays" => {
                if let Ok(event) = serde_json::from_value::<NostrEvent>(message[2].clone()) {
                    if let Ok(b) = mail.open(&event) {
                        if seen.insert(event.id) {
                            result.received.push(b);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if !eose {
        return Err(ConnectError::Relay);
    }
    socket
        .send(Message::Text(
            serde_json::json!(["CLOSE", "sonora-plays"])
                .to_string()
                .into(),
        ))
        .await
        .map_err(|_| ConnectError::Relay)?;
    let mut pending = HashSet::new();
    for event in outgoing {
        mail.open(event)?;
        pending.insert(event.id.clone());
        socket
            .send(Message::Text(
                serde_json::json!(["EVENT", event]).to_string().into(),
            ))
            .await
            .map_err(|_| ConnectError::Relay)?;
    }
    while !pending.is_empty() {
        let Some(frame) = socket.next().await else {
            break;
        };
        let Message::Text(text) = frame.map_err(|_| ConnectError::Relay)? else {
            continue;
        };
        total = total.saturating_add(text.len());
        if total > 16 * 1024 * 1024 {
            return Err(ConnectError::InvalidData);
        }
        let Ok(message) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        if message[0] == "OK" {
            if let Some(id) = message[1].as_str() {
                if pending.remove(id) && message[2].as_bool() == Some(true) {
                    result.accepted.insert(id.to_owned());
                }
            }
        }
    }
    Ok(result)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedPlay {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album_name: Option<String>,
    pub duration_text: Option<String>,
    pub thumbnail_url: Option<String>,
    pub played_at: i64,
    #[serde(default)]
    pub listened_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaysBox {
    pub device: String,
    pub day: String,
    pub part: u32,
    pub plays: Vec<SharedPlay>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub account_plays: Vec<SharedPlay>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NostrEvent {
    pub id: String,
    pub pubkey: String,
    pub created_at: u64,
    pub kind: u32,
    pub tags: Vec<Vec<String>>,
    pub content: String,
    pub sig: String,
}

struct KeyLength(usize);
impl hkdf::KeyType for KeyLength {
    fn len(&self) -> usize {
        self.0
    }
}

pub(crate) fn derive<const N: usize>(secret: &[u8], info: &str) -> Result<[u8; N], ConnectError> {
    let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]);
    let prk = salt.extract(secret);
    let infos = [info.as_bytes()];
    let mut out = [0; N];
    prk.expand(&infos, KeyLength(N))
        .map_err(|_| ConnectError::InvalidData)?
        .fill(&mut out)
        .map_err(|_| ConnectError::InvalidData)?;
    Ok(out)
}

pub(crate) fn group_secret(encoded: &str) -> Result<[u8; 32], ConnectError> {
    if encoded.len() != 43 {
        return Err(ConnectError::InvalidData);
    }
    URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| ConnectError::InvalidData)?
        .try_into()
        .map_err(|_| ConnectError::InvalidData)
}

pub(crate) fn seal_bytes(
    key: &aead::LessSafeKey,
    tag: &str,
    mut plain: Vec<u8>,
) -> Result<String, ConnectError> {
    if plain.len() > MAX_EVENT_BYTES / 2 {
        return Err(ConnectError::InvalidData);
    }
    let mut nonce = [0; 12];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| ConnectError::Random)?;
    key.seal_in_place_append_tag(
        aead::Nonce::assume_unique_for_key(nonce),
        aead::Aad::from(tag.as_bytes()),
        &mut plain,
    )
    .map_err(|_| ConnectError::Authentication)?;
    let mut data = nonce.to_vec();
    data.extend_from_slice(&plain);
    Ok(STANDARD.encode(data))
}

pub(crate) fn open_bytes(key: &aead::LessSafeKey, tag: &str, sealed: &str) -> Result<Vec<u8>, ConnectError> {
    if sealed.len() > MAX_EVENT_BYTES {
        return Err(ConnectError::InvalidData);
    }
    let mut data = STANDARD
        .decode(sealed)
        .map_err(|_| ConnectError::InvalidData)?;
    if data.len() < 28 {
        return Err(ConnectError::InvalidData);
    }
    let nonce: [u8; 12] = data[..12]
        .try_into()
        .map_err(|_| ConnectError::InvalidData)?;
    let plain = key
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(tag.as_bytes()),
            &mut data[12..],
        )
        .map_err(|_| ConnectError::Authentication)?;
    Ok(plain.to_vec())
}

/// The existing Connect group AES-GCM wire format, shared by control messages.
pub struct GroupCipher {
    key: aead::LessSafeKey,
    pub tag: String,
}

impl GroupCipher {
    pub fn from_encoded_secret(encoded: &str) -> Result<Self, ConnectError> {
        let secret = group_secret(encoded)?;
        let key = aead::UnboundKey::new(
            &aead::AES_256_GCM,
            &derive::<32>(&secret, "sonora/connect/key")?,
        )
        .map_err(|_| ConnectError::InvalidData)?;
        Ok(Self {
            key: aead::LessSafeKey::new(key),
            tag: hex(&derive::<16>(&secret, "sonora/connect/tag")?),
        })
    }

    pub fn seal(&self, plain: &str) -> Result<String, ConnectError> {
        seal_bytes(&self.key, &self.tag, plain.as_bytes().to_vec())
    }

    pub fn open(&self, sealed: &str) -> Result<String, ConnectError> {
        String::from_utf8(open_bytes(&self.key, &self.tag, sealed)?)
            .map_err(|_| ConnectError::InvalidData)
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("String writes cannot fail");
    }
    out
}

fn unhex<const N: usize>(value: &str) -> Result<[u8; N], ConnectError> {
    if value.len() != N * 2 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ConnectError::InvalidData);
    }
    let mut out = [0; N];
    for (i, v) in out.iter_mut().enumerate() {
        *v = u8::from_str_radix(&value[i * 2..i * 2 + 2], 16)
            .map_err(|_| ConnectError::InvalidData)?;
    }
    Ok(out)
}

impl NostrEvent {
    fn digest(&self) -> Result<digest::Digest, ConnectError> {
        let canonical = serde_json::to_vec(&(
            0,
            &self.pubkey,
            self.created_at,
            self.kind,
            &self.tags,
            &self.content,
        ))?;
        Ok(digest::digest(&digest::SHA256, &canonical))
    }

    /// Sign a protocol event with an existing device session key.
    pub fn sign_device_event(
        encoded_key: &str,
        kind: u32,
        tags: Vec<Vec<String>>,
        content: String,
        created_at: u64,
    ) -> Result<Self, ConnectError> {
        if content.len() > MAX_EVENT_BYTES
            || tags.len() > 32
            || tags
                .iter()
                .any(|t| t.len() > 16 || t.iter().any(|v| v.len() > 1024))
        {
            return Err(ConnectError::InvalidData);
        }
        let signing = SigningKey::from_bytes(&group_secret(encoded_key)?)
            .map_err(|_| ConnectError::InvalidData)?;
        let mut event = Self {
            id: String::new(),
            pubkey: hex(&signing.verifying_key().to_bytes()),
            created_at,
            kind,
            tags,
            content,
            sig: String::new(),
        };
        event.sign(&signing)?;
        Ok(event)
    }

    pub(crate) fn sign(&mut self, signing: &SigningKey) -> Result<(), ConnectError> {
        let mut aux = [0; 32];
        SystemRandom::new()
            .fill(&mut aux)
            .map_err(|_| ConnectError::Random)?;
        let id = self.digest()?;
        self.id = hex(id.as_ref());
        self.sig = hex(&signing
            .sign_raw(id.as_ref(), &aux)
            .map_err(|_| ConnectError::Authentication)?
            .to_bytes());
        Ok(())
    }

    pub fn verify(&self) -> Result<(), ConnectError> {
        if self.content.len() > MAX_EVENT_BYTES
            || self.tags.len() > 32
            || self
                .tags
                .iter()
                .any(|t| t.len() > 16 || t.iter().any(|v| v.len() > 1024))
        {
            return Err(ConnectError::InvalidData);
        }
        let id = self.digest()?;
        if hex(id.as_ref()) != self.id {
            return Err(ConnectError::Authentication);
        }
        let public = k256::schnorr::VerifyingKey::from_bytes(&unhex::<32>(&self.pubkey)?)
            .map_err(|_| ConnectError::Authentication)?;
        let sig = Signature::try_from(unhex::<64>(&self.sig)?.as_slice())
            .map_err(|_| ConnectError::Authentication)?;
        public
            .verify_raw(id.as_ref(), &sig)
            .map_err(|_| ConnectError::Authentication)
    }
}

/// Holds keys for one existing Connect group. The group secret is never serialized.
pub struct PlayMail {
    signing: SigningKey,
    key: aead::LessSafeKey,
    salt: [u8; 32],
    author: String,
}

impl PlayMail {
    pub fn from_encoded_secret(secret: &str) -> Result<Self, ConnectError> {
        let secret = group_secret(secret)?;
        let signing = SigningKey::from_bytes(&derive::<32>(&secret, "sonora/plays/sign")?)
            .map_err(|_| ConnectError::InvalidData)?;
        let author = hex(&signing.verifying_key().to_bytes());
        let key = aead::UnboundKey::new(
            &aead::AES_256_GCM,
            &derive::<32>(&secret, "sonora/plays/key")?,
        )
        .map_err(|_| ConnectError::InvalidData)?;
        Ok(Self {
            signing,
            key: aead::LessSafeKey::new(key),
            salt: derive(&secret, "sonora/plays/d")?,
            author,
        })
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn tag_for(&self, device: &str, day: &str, part: u32) -> Result<String, ConnectError> {
        let mut ikm = self.salt.to_vec();
        ikm.extend_from_slice(format!("plays/{device}/{day}/{part}").as_bytes());
        Ok(hex(&derive::<16>(&ikm, "sonora/plays/tag")?))
    }

    fn tag(&self, b: &PlaysBox) -> Result<String, ConnectError> {
        self.tag_for(&b.device, &b.day, b.part)
    }

    pub fn seal(&self, b: &PlaysBox, created_at: u64) -> Result<NostrEvent, ConnectError> {
        validate_box(b)?;
        let tag = self.tag(b)?;
        let content = seal_bytes(&self.key, &tag, serde_json::to_vec(b)?)?;
        let mut event = NostrEvent {
            id: String::new(),
            pubkey: self.author.clone(),
            created_at,
            kind: PLAY_MAIL_KIND,
            tags: vec![vec!["d".into(), tag]],
            content,
            sig: String::new(),
        };
        event.sign(&self.signing)?;
        Ok(event)
    }

    pub fn open(&self, event: &NostrEvent) -> Result<PlaysBox, ConnectError> {
        if event.kind != PLAY_MAIL_KIND
            || event.pubkey != self.author
            || event.content.len() > MAX_EVENT_BYTES
        {
            return Err(ConnectError::InvalidData);
        }
        event.verify()?;
        let tag = event
            .tags
            .iter()
            .find(|t| t.len() == 2 && t[0] == "d")
            .ok_or(ConnectError::InvalidData)?;
        let plain = open_bytes(&self.key, &tag[1], &event.content)?;
        let b: PlaysBox = serde_json::from_slice(&plain)?;
        validate_box(&b)?;
        if self.tag(&b)? != tag[1] {
            return Err(ConnectError::Authentication);
        }
        Ok(b)
    }
}

fn validate_box(b: &PlaysBox) -> Result<(), ConnectError> {
    if b.device.is_empty()
        || b.device.len() > 128
        || b.day.len() != 10
        || b.plays.len() + b.account_plays.len() > PLAY_MAIL_LIMIT
        || b.plays.iter().chain(&b.account_plays).any(|p| {
            p.video_id.is_empty() || p.video_id.len() > 512 || p.played_at <= 0 || p.listened_ms < 0
        })
    {
        return Err(ConnectError::InvalidData);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_cipher_matches_existing_control_vector() {
        let vector: serde_json::Value =
            serde_json::from_str(include_str!("../../../web/app/src/connect/vectors.json"))
                .unwrap();
        let cipher = GroupCipher::from_encoded_secret(vector["secret"].as_str().unwrap()).unwrap();
        assert_eq!(cipher.tag, vector["tag"].as_str().unwrap());
        let plain = vector["plain"].as_str().unwrap();
        assert_eq!(
            cipher.open(vector["sealed"].as_str().unwrap()).unwrap(),
            plain
        );
        let sealed = cipher.seal(plain).unwrap();
        assert_eq!(cipher.open(&sealed).unwrap(), plain);
        let other = GroupCipher::from_encoded_secret(&URL_SAFE_NO_PAD.encode([2u8; 32])).unwrap();
        assert!(other.open(&sealed).is_err());
        let mut event = NostrEvent::sign_device_event(
            &URL_SAFE_NO_PAD.encode([3u8; 32]),
            21421,
            vec![vec!["t".into(), cipher.tag.clone()]],
            sealed,
            1_800_000_000,
        )
        .unwrap();
        assert!(event.verify().is_ok());
        event.tags[0][1] = "other".into();
        assert!(event.verify().is_err());
    }

    fn fixture() -> (PlayMail, NostrEvent) {
        let vector: serde_json::Value = serde_json::from_str(include_str!(
            "../../../web/app/src/connect/playsVectors.json"
        ))
        .unwrap();
        let mail = PlayMail::from_encoded_secret(vector["secret"].as_str().unwrap()).unwrap();
        let event = serde_json::from_value(vector["event"].clone()).unwrap();
        (mail, event)
    }

    #[test]
    fn accepted_publication_is_not_repeated_until_changed() {
        let (mail, event) = fixture();
        let mut b = mail.open(&event).unwrap();
        let now = 1_800_000_000_000;
        let plan = PublicationPlan::prepare(&mail, &[b.clone()], PublicationState::default(), now)
            .unwrap();
        let accepted = plan.events.iter().map(|e| e.id.clone()).collect();
        let state = plan.acknowledged(&accepted);
        assert!(!state.full_in_progress);
        let unchanged =
            PublicationPlan::prepare(&mail, &[b.clone()], state.clone(), now + 60_000).unwrap();
        assert!(unchanged.events.is_empty());
        b.plays[0].listened_ms += 1_000;
        let changed = PublicationPlan::prepare(&mail, &[b], state, now + 60_000).unwrap();
        assert_eq!(changed.events.len(), 1);
    }

    #[tokio::test]
    async fn relay_replay_and_acknowledgement_are_distinct() {
        use tokio_tungstenite::{WebSocketStream, tungstenite::protocol::Role};
        let (mail, event) = fixture();
        let b = mail.open(&event).unwrap();
        let plan =
            PublicationPlan::prepare(&mail, &[b], PublicationState::default(), 1_800_000_000_000)
                .unwrap();
        let (client, server) = tokio::io::duplex(256 * 1024);
        let client = WebSocketStream::from_raw_socket(client, Role::Client, None).await;
        let mut server = WebSocketStream::from_raw_socket(server, Role::Server, None).await;
        let relay = tokio::spawn(async move {
            assert!(
                server
                    .next()
                    .await
                    .unwrap()
                    .unwrap()
                    .into_text()
                    .unwrap()
                    .starts_with("[\"REQ\"")
            );
            let frame = serde_json::json!(["EVENT", "sonora-plays", event]).to_string();
            for _ in 0..2 {
                server
                    .send(Message::Text(frame.clone().into()))
                    .await
                    .unwrap();
            }
            server
                .send(Message::Text(r#"["EOSE","sonora-plays"]"#.into()))
                .await
                .unwrap();
            assert!(
                server
                    .next()
                    .await
                    .unwrap()
                    .unwrap()
                    .into_text()
                    .unwrap()
                    .starts_with("[\"CLOSE\"")
            );
            let outgoing: serde_json::Value =
                serde_json::from_str(&server.next().await.unwrap().unwrap().into_text().unwrap())
                    .unwrap();
            server
                .send(Message::Text(
                    serde_json::json!(["OK", outgoing[1]["id"], false, "blocked"])
                        .to_string()
                        .into(),
                ))
                .await
                .unwrap();
        });
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            exchange_socket(client, &mail, &plan.events),
        )
        .await
        .unwrap()
        .unwrap();
        relay.await.unwrap();
        assert_eq!(result.received.len(), 1);
        assert!(result.accepted.is_empty());
        let state = plan.acknowledged(&result.accepted);
        assert!(state.fingerprints.is_empty());
        assert!(state.full_in_progress);
    }

    #[test]
    fn existing_android_web_vector_opens_and_round_trips() {
        let vector: serde_json::Value = serde_json::from_str(include_str!(
            "../../../web/app/src/connect/playsVectors.json"
        ))
        .unwrap();
        let mail = PlayMail::from_encoded_secret(vector["secret"].as_str().unwrap()).unwrap();
        assert_eq!(mail.author(), vector["author"].as_str().unwrap());
        let event: NostrEvent = serde_json::from_value(vector["event"].clone()).unwrap();
        let b = mail.open(&event).unwrap();
        assert_eq!(b.device, "phone0000001");
        assert_eq!(b.plays.len(), 2);
        let mut sealed = mail.seal(&b, event.created_at + 1).unwrap();
        assert_eq!(mail.open(&sealed).unwrap(), b);
        sealed.created_at += 1;
        assert!(mail.open(&sealed).is_err());
    }
}
