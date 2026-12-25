//! Shared planning for account history, whose source only supplies date groups.

use serde::{Deserialize, Serialize};
use sonora_db::PlayEntry;
use sonora_model::Track;
use std::collections::HashMap;

const DAY_MS: i64 = 86_400_000;

/// Canonical YouTube history play-reporting threshold based on actual time heard.
/// Mirrors Android and desktop `historyThreshold.ts`.
pub fn should_report_youtube_play(video_id: &str, heard_ms: i64, duration_ms: i64) -> bool {
    if video_id.starts_with("local_")
        || video_id.len() != 11
        || !video_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        || heard_ms < 0
    {
        return false;
    }
    let threshold_ms = if duration_ms > 0 {
        30_000.min(duration_ms / 2)
    } else {
        30_000
    };
    heard_ms >= threshold_ms
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryIdentity {
    pub video_id: String,
    pub played_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistorySection {
    pub title: String,
    pub tracks: Vec<Track>,
}

/// Preserve Android's conservative account deduplication when precise play
/// times are unavailable. The platform supplies its local midnight.
pub fn plan_account_listens(
    existing: &[HistoryIdentity],
    sections: &[HistorySection],
    now: i64,
    today: i64,
) -> Vec<PlayEntry> {
    let mut latest = HashMap::<&str, i64>::new();
    for entry in existing.iter().filter(|e| e.played_at_ms <= now) {
        latest
            .entry(&entry.video_id)
            .and_modify(|at| *at = (*at).max(entry.played_at_ms))
            .or_insert(entry.played_at_ms);
    }
    let mut out = Vec::new();
    for section in sections {
        let low = section.title.trim().to_ascii_lowercase();
        let (from, to) = match low.as_str() {
            "" | "today" | "recent" => (today, now),
            "yesterday" => (today.saturating_sub(DAY_MS), today),
            "this week" => (
                today.saturating_sub(6 * DAY_MS),
                today.saturating_sub(DAY_MS),
            ),
            "last week" => (
                today.saturating_sub(13 * DAY_MS),
                today.saturating_sub(6 * DAY_MS),
            ),
            "this month" => (
                today.saturating_sub(30 * DAY_MS),
                today.saturating_sub(13 * DAY_MS),
            ),
            _ => continue,
        };
        if from > to {
            continue;
        }
        let step =
            (to.saturating_sub(from) / (section.tracks.len() as i64 + 1)).clamp(1_000, 600_000);
        for (i, track) in section.tracks.iter().enumerate() {
            if latest
                .get(track.id.as_str())
                .is_some_and(|&at| at >= from.saturating_sub(DAY_MS))
            {
                continue;
            }
            let at = to
                .saturating_sub((i as i64 + 1).saturating_mul(step))
                .max(from);
            let length = track
                .duration_ms
                .or_else(|| {
                    track
                        .duration_text
                        .as_deref()
                        .and_then(sonora_model::parse_duration_ms)
                })
                .filter(|&ms| ms > 0)
                .unwrap_or(180_000);
            out.push(PlayEntry {
                track: track.clone(),
                played_at_ms: at,
                heard_ms: Some(i64::try_from(length).unwrap_or(i64::MAX)),
            });
            latest.insert(&track.id, at);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(id: &str) -> Track {
        serde_json::from_value(serde_json::json!({"id":id,"title":"Song","artist":"Artist","duration_ms":180000,"is_explicit":false})).unwrap()
    }

    #[test]
    fn account_groups_match_android_and_replay_is_idempotent() {
        let today = 1_800_000_000_000;
        let now = today + 12 * 3_600_000;
        let existing = vec![HistoryIdentity {
            video_id: "local".into(),
            played_at_ms: now - 1000,
        }];
        let sections = vec![
            HistorySection {
                title: "Today".into(),
                tracks: vec![track("local"), track("new"), track("new")],
            },
            HistorySection {
                title: "Yesterday".into(),
                tracks: vec![track("older")],
            },
            HistorySection {
                title: "October".into(),
                tracks: vec![track("ignored")],
            },
        ];
        let added = plan_account_listens(&existing, &sections, now, today);
        assert_eq!(
            added
                .iter()
                .map(|p| p.track.id.as_str())
                .collect::<Vec<_>>(),
            vec!["new", "older"]
        );
        let mut all = existing;
        all.extend(added.into_iter().map(|p| HistoryIdentity {
            video_id: p.track.id,
            played_at_ms: p.played_at_ms,
        }));
        assert!(plan_account_listens(&all, &sections, now + 3_600_000, today).is_empty());
    }
}
