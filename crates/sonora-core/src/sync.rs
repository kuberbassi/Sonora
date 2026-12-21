//! Version-vector conflict preservation and encrypted Nostr relay transport
//! for account-scoped library and non-device-specific settings synchronization.

use crate::connect::{
    CONNECT_RELAYS, ConnectError, MAX_EVENT_BYTES, NostrEvent, PLAY_MAIL_KIND, derive,
    group_secret, hex, open_bytes, seal_bytes,
};
use futures_util::{SinkExt, StreamExt};
use k256::schnorr::SigningKey;
use ring::aead;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::time::Duration;
use thiserror::Error;
use tokio_tungstenite::tungstenite::{Message, protocol::WebSocketConfig};

pub const SYNC_MAIL_KIND: u32 = PLAY_MAIL_KIND;
pub const SYNC_MAX_CHUNK_BYTES: usize = 32_768;
pub const SYNC_SETTINGS_ALLOWLIST: &[&str] = &[
    "theme_mode",
    "pure_black",
    "color_from_artwork",
    "reduce_motion",
    "auto_play_radio",
    "compact_rows",
    "lyrics_blur_lines",
    "country_code",
    "taste_genres",
    "taste_artists",
];

pub fn is_syncable_setting(key: &str) -> bool {
    SYNC_SETTINGS_ALLOWLIST.contains(&key)
}

pub fn filter_syncable_settings(settings: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    settings
        .iter()
        .filter(|(k, _)| is_syncable_setting(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// A version vector whose entries are durable, monotonically increasing device counters.
pub type SyncClock = BTreeMap<String, u64>;

/// A record value or an explicit deletion marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum SyncValue {
    Present(Value),
    Deleted,
}

/// One causally identified version of a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncVersion {
    pub clock: SyncClock,
    pub value: SyncValue,
}

/// All unresolved versions of an identified record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRecord {
    pub collection: String,
    pub key: String,
    pub versions: Vec<SyncVersion>,
}

/// Current version of the experimental sync document format.
pub const SYNC_SCHEMA_VERSION: u32 = 1;
const MAX_RECORDS: usize = 100_000;
const MAX_VERSIONS_PER_RECORD: usize = 128;
const MAX_CLOCK_ACTORS: usize = 128;
const MAX_IDENTIFIER_BYTES: usize = 512;

/// A transport-independent set of records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncDocument {
    pub schema_version: u32,
    pub records: Vec<SyncRecord>,
}

impl Default for SyncDocument {
    fn default() -> Self {
        Self {
            schema_version: SYNC_SCHEMA_VERSION,
            records: Vec::new(),
        }
    }
}

/// An invalid or contradictory input cannot be safely merged.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SyncError {
    #[error("unsupported sync document schema")]
    UnsupportedSchema,
    #[error("invalid sync record or clock")]
    InvalidRecord,
    #[error("the same record clock identifies different values")]
    ClockCollision,
    #[error("sync document exceeds merge resource limits")]
    ResourceLimit,
}

fn strictly_dominates(left: &SyncClock, right: &SyncClock) -> bool {
    right
        .iter()
        .all(|(device, counter)| left.get(device).copied().unwrap_or(0) >= *counter)
        && left
            .iter()
            .any(|(device, counter)| *counter > right.get(device).copied().unwrap_or(0))
}

/// Merge two documents, preserving concurrent values and explicit deletions.
///
/// # Errors
/// Returns an error for unsupported schemas, invalid records, resource limits, or conflicting clock reuse.
pub fn merge_documents(
    local: &SyncDocument,
    remote: &SyncDocument,
) -> Result<SyncDocument, SyncError> {
    if local.schema_version != SYNC_SCHEMA_VERSION || remote.schema_version != SYNC_SCHEMA_VERSION {
        return Err(SyncError::UnsupportedSchema);
    }
    if local.records.len() > MAX_RECORDS || remote.records.len() > MAX_RECORDS {
        return Err(SyncError::ResourceLimit);
    }
    let mut groups: BTreeMap<(String, String), BTreeMap<SyncClock, SyncValue>> = BTreeMap::new();
    for record in local.records.iter().chain(&remote.records) {
        if record.collection.len() > MAX_IDENTIFIER_BYTES
            || record.key.len() > MAX_IDENTIFIER_BYTES
            || record.versions.len() > MAX_VERSIONS_PER_RECORD
        {
            return Err(SyncError::ResourceLimit);
        }
        if record.collection.trim().is_empty()
            || record.key.trim().is_empty()
            || record.versions.is_empty()
        {
            return Err(SyncError::InvalidRecord);
        }
        let group = groups
            .entry((record.collection.clone(), record.key.clone()))
            .or_default();
        for version in &record.versions {
            if version.clock.len() > MAX_CLOCK_ACTORS
                || version
                    .clock
                    .keys()
                    .any(|device| device.len() > MAX_IDENTIFIER_BYTES)
            {
                return Err(SyncError::ResourceLimit);
            }
            if version.clock.is_empty()
                || version
                    .clock
                    .iter()
                    .any(|(device, count)| device.trim().is_empty() || *count == 0)
            {
                return Err(SyncError::InvalidRecord);
            }
            if let Some(existing) = group.get(&version.clock) {
                if existing != &version.value {
                    return Err(SyncError::ClockCollision);
                }
            } else {
                group.insert(version.clock.clone(), version.value.clone());
                if group.len() > MAX_VERSIONS_PER_RECORD {
                    return Err(SyncError::ResourceLimit);
                }
            }
        }
    }
    if groups.len() > MAX_RECORDS {
        return Err(SyncError::ResourceLimit);
    }
    let records = groups
        .into_iter()
        .map(|((collection, key), versions)| {
            let maximal = versions
                .iter()
                .filter(|(clock, _)| {
                    !versions
                        .keys()
                        .any(|other| strictly_dominates(other, clock))
                })
                .map(|(clock, value)| SyncVersion {
                    clock: clock.clone(),
                    value: value.clone(),
                })
                .collect();
            SyncRecord {
                collection,
                key,
                versions: maximal,
            }
        })
        .collect();
    Ok(SyncDocument {
        schema_version: SYNC_SCHEMA_VERSION,
        records,
    })
}

/// Returns the winning value for a merged record. When concurrent edit and
/// deletion collide, `Present` wins conservatively so user data is not dropped.
pub fn resolve_winning_value(record: &SyncRecord) -> Option<&SyncValue> {
    if record.versions.len() == 1 {
        return record.versions.first().map(|v| &v.value);
    }
    record
        .versions
        .iter()
        .find(|v| matches!(v.value, SyncValue::Present(_)))
        .or_else(|| record.versions.first())
        .map(|v| &v.value)
}

/// Inserts a causally dominating local edit or tombstone for `(collection, key)`,
/// incrementing `counter` monotonically so clocks are never reused.
pub fn record_local_change(
    doc: &mut SyncDocument,
    device_id: &str,
    counter: &mut u64,
    collection: &str,
    key: &str,
    value: SyncValue,
) {
    let mut clock = SyncClock::new();
    if let Some(existing) = doc
        .records
        .iter()
        .find(|r| r.collection == collection && r.key == key)
    {
        for v in &existing.versions {
            for (actor, cnt) in &v.clock {
                let entry = clock.entry(actor.clone()).or_insert(0);
                if *cnt > *entry {
                    *entry = *cnt;
                }
            }
        }
    }
    let next_local = clock.get(device_id).copied().unwrap_or(0).max(*counter).saturating_add(1);
    *counter = next_local;
    clock.insert(device_id.to_string(), next_local);

    let new_ver = SyncVersion { clock, value };
    if let Some(existing) = doc
        .records
        .iter_mut()
        .find(|r| r.collection == collection && r.key == key)
    {
        existing.versions = vec![new_ver];
    } else {
        doc.records.push(SyncRecord {
            collection: collection.to_string(),
            key: key.to_string(),
            versions: vec![new_ver],
        });
    }
}

/// Splits a document into bounded chunks suitable for relay event size limits.
pub fn chunk_document(doc: &SyncDocument, max_bytes: usize) -> Vec<SyncDocument> {
    if doc.records.is_empty() {
        return Vec::new();
    }
    let budget = max_bytes.max(1024);
    let mut chunks = Vec::new();
    let mut current = SyncDocument::default();
    let mut approx_bytes = 64usize;
    for rec in &doc.records {
        let rec_bytes = serde_json::to_vec(rec).map(|b| b.len()).unwrap_or(256);
        if !current.records.is_empty() && approx_bytes.saturating_add(rec_bytes) > budget {
            chunks.push(current);
            current = SyncDocument::default();
            approx_bytes = 64;
        }
        approx_bytes = approx_bytes.saturating_add(rec_bytes);
        current.records.push(rec.clone());
    }
    if !current.records.is_empty() {
        chunks.push(current);
    }
    chunks
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SyncEnvelope {
    device: String,
    chunk: u32,
    doc: SyncDocument,
}

/// Domain-separated encrypted NIP-78 sync transport sharing the Connect group secret.
pub struct SyncMail {
    signing: SigningKey,
    key: aead::LessSafeKey,
    salt: [u8; 32],
    author: String,
}

impl SyncMail {
    pub fn from_encoded_secret(secret: &str) -> Result<Self, ConnectError> {
        let raw = group_secret(secret)?;
        let signing = SigningKey::from_bytes(&derive::<32>(&raw, "sonora/sync/sign")?)
            .map_err(|_| ConnectError::InvalidData)?;
        let author = hex(&signing.verifying_key().to_bytes());
        let key = aead::UnboundKey::new(
            &aead::AES_256_GCM,
            &derive::<32>(&raw, "sonora/sync/key")?,
        )
        .map_err(|_| ConnectError::InvalidData)?;
        Ok(Self {
            signing,
            key: aead::LessSafeKey::new(key),
            salt: derive(&raw, "sonora/sync/d")?,
            author,
        })
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    fn tag(&self, device: &str, chunk: u32) -> Result<String, ConnectError> {
        let mut ikm = self.salt.to_vec();
        ikm.extend_from_slice(format!("sync/v1/{device}/{chunk}").as_bytes());
        Ok(hex(&derive::<16>(&ikm, "sonora/sync/tag")?))
    }

    pub fn seal_chunk(
        &self,
        device_id: &str,
        chunk_index: u32,
        doc: &SyncDocument,
        created_at: u64,
    ) -> Result<NostrEvent, ConnectError> {
        let tag = self.tag(device_id, chunk_index)?;
        let envelope = SyncEnvelope {
            device: device_id.to_string(),
            chunk: chunk_index,
            doc: doc.clone(),
        };
        let bytes = serde_json::to_vec(&envelope)?;
        let content = seal_bytes(&self.key, &tag, bytes)?;
        let mut event = NostrEvent {
            id: String::new(),
            pubkey: self.author.clone(),
            created_at,
            kind: SYNC_MAIL_KIND,
            tags: vec![vec!["d".into(), tag]],
            content,
            sig: String::new(),
        };
        event.sign(&self.signing)?;
        Ok(event)
    }

    pub fn open_chunk(&self, event: &NostrEvent) -> Result<SyncDocument, ConnectError> {
        if event.kind != SYNC_MAIL_KIND
            || event.pubkey != self.author
            || event.content.len() > MAX_EVENT_BYTES
        {
            return Err(ConnectError::InvalidData);
        }
        event.verify()?;
        let tag = event
            .tags
            .iter()
            .find(|t| t.first().map(String::as_str) == Some("d"))
            .and_then(|t| t.get(1))
            .ok_or(ConnectError::InvalidData)?;
        let plain = open_bytes(&self.key, tag, &event.content)?;
        let env: SyncEnvelope = serde_json::from_slice(&plain)?;
        if env.doc.schema_version != SYNC_SCHEMA_VERSION {
            return Err(ConnectError::InvalidData);
        }
        Ok(env.doc)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncStatus {
    pub linked: bool,
    pub device_id: Option<String>,
    pub counter: u64,
    pub last_sync_ms: i64,
    pub record_count: usize,
    pub conflict_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncReport {
    pub pushed_events: usize,
    pub received_chunks: usize,
    pub merged_records: usize,
    pub conflicts: usize,
    pub last_sync_ms: i64,
}

/// Exchanges encrypted sync chunks with one allowed Connect relay.
pub async fn exchange_sync_chunks(
    relay: &str,
    mail: &SyncMail,
    outgoing: &[NostrEvent],
) -> Result<(Vec<SyncDocument>, HashSet<String>), ConnectError> {
    if !CONNECT_RELAYS.contains(&relay) || outgoing.len() > 64 {
        return Err(ConnectError::InvalidData);
    }
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_EVENT_BYTES * 2))
        .max_frame_size(Some(MAX_EVENT_BYTES * 2));
    tokio::time::timeout(Duration::from_secs(25), async {
        let (mut socket, _) =
            tokio_tungstenite::connect_async_with_config(relay, Some(config), false)
                .await
                .map_err(|_| ConnectError::Relay)?;
        let sub = serde_json::json!([
            "REQ",
            "sonora-sync",
            { "kinds": [SYNC_MAIL_KIND], "authors": [mail.author()] }
        ]);
        socket
            .send(Message::Text(sub.to_string().into()))
            .await
            .map_err(|_| ConnectError::Relay)?;

        let mut received = Vec::new();
        let mut accepted = HashSet::new();
        let mut pending: HashSet<String> = outgoing.iter().map(|e| e.id.clone()).collect();
        let mut seen = HashSet::new();
        let mut eose = false;

        loop {
            match socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    let Ok(arr) = serde_json::from_str::<Vec<Value>>(&text) else {
                        continue;
                    };
                    match arr.first().and_then(Value::as_str) {
                        Some("EVENT") if arr.get(1).and_then(Value::as_str) == Some("sonora-sync") => {
                            if let Some(ev_val) = arr.get(2) {
                                if let Ok(ev) = serde_json::from_value::<NostrEvent>(ev_val.clone()) {
                                    if seen.insert(ev.id.clone()) && seen.len() <= 256 {
                                        if let Ok(doc) = mail.open_chunk(&ev) {
                                            received.push(doc);
                                        }
                                    }
                                }
                            }
                        }
                        Some("EOSE") if arr.get(1).and_then(Value::as_str) == Some("sonora-sync") => {
                            eose = true;
                            for ev in outgoing {
                                let frame = serde_json::json!(["EVENT", ev]).to_string();
                                socket
                                    .send(Message::Text(frame.into()))
                                    .await
                                    .map_err(|_| ConnectError::Relay)?;
                            }
                            if pending.is_empty() {
                                break;
                            }
                        }
                        Some("OK") => {
                            if let (Some(id), Some(ok)) = (
                                arr.get(1).and_then(Value::as_str),
                                arr.get(2).and_then(Value::as_bool),
                            ) {
                                if pending.remove(id) && ok {
                                    accepted.insert(id.to_string());
                                }
                                if eose && pending.is_empty() {
                                    break;
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Some(Ok(Message::Ping(p))) => {
                    let _ = socket.send(Message::Pong(p)).await;
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            }
        }
        let _ = socket.send(Message::Close(None)).await;
        Ok((received, accepted))
    })
    .await
    .map_err(|_| ConnectError::Relay)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn version(clock: &[(&str, u64)], value: SyncValue) -> SyncVersion {
        SyncVersion {
            clock: clock
                .iter()
                .map(|(id, count)| ((*id).to_string(), *count))
                .collect(),
            value,
        }
    }

    fn doc(versions: Vec<SyncVersion>) -> SyncDocument {
        SyncDocument {
            records: vec![SyncRecord {
                collection: "playlists".into(),
                key: "playlist-1".into(),
                versions,
            }],
            ..SyncDocument::default()
        }
    }

    #[test]
    fn causally_newer_edits_win_even_without_wall_clock_time() {
        let old = doc(vec![version(
            &[("desktop", 1)],
            SyncValue::Present(json!("old")),
        )]);
        let newer = doc(vec![version(
            &[("desktop", 2)],
            SyncValue::Present(json!("new")),
        )]);
        let merged = merge_documents(&newer, &old).unwrap();
        assert_eq!(merged, newer);
    }

    #[test]
    fn concurrent_edit_and_deletion_are_both_preserved() {
        let a = doc(vec![version(&[("desktop", 2)], SyncValue::Deleted)]);
        let b = doc(vec![version(
            &[("desktop", 1), ("phone", 1)],
            SyncValue::Present(json!("phone edit")),
        )]);
        let merged = merge_documents(&a, &b).unwrap();
        assert_eq!(merged.records[0].versions.len(), 2);
        assert!(
            merged.records[0]
                .versions
                .iter()
                .any(|v| v.value == SyncValue::Deleted)
        );
        assert!(
            merged.records[0]
                .versions
                .iter()
                .any(|v| v.value == SyncValue::Present(json!("phone edit")))
        );
        assert_eq!(merged, merge_documents(&b, &a).unwrap());
        assert_eq!(merged, merge_documents(&merged, &merged).unwrap());
    }

    #[test]
    fn identical_clocks_with_different_content_are_rejected() {
        let a = doc(vec![version(
            &[("phone", 1)],
            SyncValue::Present(json!("a")),
        )]);
        let b = doc(vec![version(
            &[("phone", 1)],
            SyncValue::Present(json!("b")),
        )]);
        assert!(matches!(
            merge_documents(&a, &b),
            Err(SyncError::ClockCollision)
        ));
    }

    #[test]
    fn causal_tombstone_survives_stale_data_and_can_be_restored() {
        let initial = doc(vec![version(
            &[("phone", 1)],
            SyncValue::Present(json!("old")),
        )]);
        let deleted = doc(vec![version(&[("phone", 2)], SyncValue::Deleted)]);
        let restored = doc(vec![version(
            &[("phone", 2), ("desktop", 1)],
            SyncValue::Present(json!("restored")),
        )]);
        assert_eq!(merge_documents(&initial, &deleted).unwrap(), deleted);
        assert_eq!(merge_documents(&deleted, &restored).unwrap(), restored);
    }

    #[test]
    fn merging_valid_documents_is_associative() {
        let a = doc(vec![version(
            &[("desktop", 1)],
            SyncValue::Present(json!("desktop")),
        )]);
        let b = doc(vec![version(
            &[("phone", 1)],
            SyncValue::Present(json!("phone")),
        )]);
        let c = doc(vec![version(
            &[("desktop", 1), ("tablet", 1)],
            SyncValue::Present(json!("tablet")),
        )]);
        let first = merge_documents(&merge_documents(&a, &b).unwrap(), &c).unwrap();
        let second = merge_documents(&a, &merge_documents(&b, &c).unwrap()).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.records[0].versions.len(), 2);
    }

    #[test]
    fn rejects_unknown_schema_instead_of_overwriting_future_data() {
        let mut future = SyncDocument::default();
        future.schema_version = SYNC_SCHEMA_VERSION + 1;
        assert!(matches!(
            merge_documents(&SyncDocument::default(), &future),
            Err(SyncError::UnsupportedSchema)
        ));
    }

    #[test]
    fn absent_records_are_not_deletions_and_json_round_trips() {
        let original = doc(vec![version(
            &[("phone", 1)],
            SyncValue::Present(json!({"title":"Song"})),
        )]);
        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: SyncDocument = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, original);
        assert_eq!(
            merge_documents(&decoded, &SyncDocument::default()).unwrap(),
            original
        );
    }

    #[test]
    fn supports_explicit_null_as_distinct_from_a_deletion() {
        let null = doc(vec![version(
            &[("phone", 1)],
            SyncValue::Present(Value::Null),
        )]);
        let deleted = doc(vec![version(&[("desktop", 1)], SyncValue::Deleted)]);
        let merged = merge_documents(&null, &deleted).unwrap();
        assert_eq!(merged.records[0].versions.len(), 2);
        let encoded = serde_json::to_string(&merged).unwrap();
        assert_eq!(
            serde_json::from_str::<SyncDocument>(&encoded).unwrap(),
            merged
        );
    }

    #[test]
    fn oversized_conflict_sets_are_rejected_without_losing_versions() {
        let versions = (0..=MAX_VERSIONS_PER_RECORD)
            .map(|i| version(&[(format!("device-{i}").as_str(), 1)], SyncValue::Deleted))
            .collect();
        let oversized = doc(versions);
        assert!(matches!(
            merge_documents(&SyncDocument::default(), &oversized),
            Err(SyncError::ResourceLimit)
        ));
    }

    #[test]
    fn combined_conflicts_cannot_exceed_limit() {
        let make = |start: usize, end: usize| {
            doc((start..end)
                .map(|i| version(&[(format!("device-{i}").as_str(), 1)], SyncValue::Deleted))
                .collect())
        };
        let a = make(0, MAX_VERSIONS_PER_RECORD);
        let b = make(MAX_VERSIONS_PER_RECORD, MAX_VERSIONS_PER_RECORD + 1);
        assert!(matches!(
            merge_documents(&a, &b),
            Err(SyncError::ResourceLimit)
        ));
        assert_eq!(a.records[0].versions.len(), MAX_VERSIONS_PER_RECORD);
        assert_eq!(b.records[0].versions.len(), 1);
    }

    #[test]
    fn invalid_keys_and_clocks_are_rejected() {
        let bad = doc(vec![version(&[("phone", 0)], SyncValue::Deleted)]);
        assert!(matches!(
            merge_documents(&SyncDocument::default(), &bad),
            Err(SyncError::InvalidRecord)
        ));
    }

    #[test]
    fn sync_mail_roundtrips_and_rejects_tampering() {
        let secret = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE";
        let mail = SyncMail::from_encoded_secret(secret).unwrap();
        let d = doc(vec![version(
            &[("desk", 1)],
            SyncValue::Present(json!({"name": "Favorites"})),
        )]);
        let mut ev = mail.seal_chunk("desk", 0, &d, 1_800_000_000).unwrap();
        assert_eq!(mail.open_chunk(&ev).unwrap(), d);
        ev.content.push('A');
        assert!(mail.open_chunk(&ev).is_err());
    }

    #[test]
    fn record_local_change_supersedes_prior_and_preserves_tombstones() {
        let mut d = SyncDocument::default();
        let mut counter = 0u64;
        record_local_change(
            &mut d,
            "desk",
            &mut counter,
            "likes",
            "vid1",
            SyncValue::Present(json!({"id": "vid1"})),
        );
        assert_eq!(counter, 1);
        record_local_change(
            &mut d,
            "desk",
            &mut counter,
            "likes",
            "vid1",
            SyncValue::Deleted,
        );
        assert_eq!(counter, 2);
        assert_eq!(d.records[0].versions.len(), 1);
        assert_eq!(d.records[0].versions[0].value, SyncValue::Deleted);
    }

    #[test]
    fn settings_allowlist_excludes_credentials_and_device_output() {
        assert!(is_syncable_setting("theme_mode"));
        assert!(is_syncable_setting("country_code"));
        assert!(!is_syncable_setting("ytm_cookie"));
        assert!(!is_syncable_setting("spotify_sp_dc"));
        assert!(!is_syncable_setting("output_device_id"));
        assert!(!is_syncable_setting("dac_passthrough"));
    }

    #[test]
    fn chunk_document_splits_large_documents_under_budget() {
        let mut d = SyncDocument::default();
        let mut counter = 0u64;
        for i in 0..40 {
            record_local_change(
                &mut d,
                "desk",
                &mut counter,
                "likes",
                &format!("vid{i:03}"),
                SyncValue::Present(json!({"title": "x".repeat(120)})),
            );
        }
        let chunks = chunk_document(&d, 1500);
        assert!(chunks.len() > 1);
        let total: usize = chunks.iter().map(|c| c.records.len()).sum();
        assert_eq!(total, 40);
    }
}
