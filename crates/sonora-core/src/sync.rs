//! Transport-independent conflict preservation for future device synchronization.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use thiserror::Error;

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
}
