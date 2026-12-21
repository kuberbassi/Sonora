//! Followed artists and new album/single release diff detection.

use crate::{BrowsePage, YtmClient};
use sonora_model::{ArtistReleaseAlert, FollowedArtist, ShelfItem};
use std::collections::HashSet;

pub const MAX_KNOWN_RELEASES: usize = 300;

fn is_release_shelf(title: &str) -> bool {
    let low = title.to_ascii_lowercase();
    low.contains("album")
        || low.contains("single")
        || low.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "ep")
}

/// Extracts album/single/EP browse items (`MPRE*`) from an artist `BrowsePage`, newest first.
pub fn extract_artist_releases(page: &BrowsePage) -> Vec<ShelfItem> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for section in &page.sections {
        if !is_release_shelf(&section.title) {
            continue;
        }
        for item in &section.items {
            let Some(ref bid) = item.browse_id else {
                continue;
            };
            if !bid.starts_with("MPRE") {
                continue;
            }
            if seen.insert(bid.clone()) {
                out.push(item.clone());
            }
        }
    }
    out
}

/// Computes newly spotted releases plus updated capped seen IDs.
/// An artist with an empty `known_release_ids` records current items silently without alerting.
pub fn diff_artist_releases(
    followed: &FollowedArtist,
    current: &[ShelfItem],
) -> (Vec<ShelfItem>, Vec<String>) {
    let existing: HashSet<&str> = followed
        .known_release_ids
        .iter()
        .map(String::as_str)
        .collect();
    let fresh = if followed.known_release_ids.is_empty() {
        Vec::new()
    } else {
        current
            .iter()
            .filter(|item| {
                item.browse_id
                    .as_deref()
                    .is_some_and(|id| !existing.contains(id))
            })
            .cloned()
            .collect()
    };

    let mut merged = Vec::new();
    let mut seen = HashSet::new();
    for id in current
        .iter()
        .filter_map(|i| i.browse_id.as_ref())
        .chain(followed.known_release_ids.iter())
    {
        if seen.insert(id.clone()) {
            merged.push(id.clone());
            if merged.len() >= MAX_KNOWN_RELEASES {
                break;
            }
        }
    }
    (fresh, merged)
}

impl YtmClient {
    pub async fn check_followed_releases(
        &self,
        followed: &[FollowedArtist],
        cookie: Option<&str>,
    ) -> (Vec<ArtistReleaseAlert>, Vec<FollowedArtist>) {
        let mut alerts = Vec::new();
        let mut updated_artists = Vec::with_capacity(followed.len());
        for artist in followed {
            match self.browse(&artist.browse_id, cookie).await {
                Ok(page) => {
                    let current = extract_artist_releases(&page);
                    let (fresh, known) = diff_artist_releases(artist, &current);
                    for item in fresh {
                        alerts.push(ArtistReleaseAlert {
                            artist_browse_id: artist.browse_id.clone(),
                            artist_name: artist.name.clone(),
                            item,
                        });
                    }
                    updated_artists.push(FollowedArtist {
                        browse_id: artist.browse_id.clone(),
                        name: page
                            .title
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| artist.name.clone()),
                        thumbnail_url: page
                            .thumbnail_url
                            .or_else(|| artist.thumbnail_url.clone()),
                        known_release_ids: known,
                        followed_at_ms: artist.followed_at_ms,
                    });
                }
                Err(_) => updated_artists.push(artist.clone()),
            }
        }
        (alerts, updated_artists)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShelfSection;

    fn mk_shelf(bid: &str, title: &str) -> ShelfItem {
        ShelfItem {
            title: title.into(),
            subtitle: "2026".into(),
            thumbnail_url: None,
            video_id: None,
            browse_id: Some(bid.into()),
            is_explicit: false,
            params: None,
            playlist_id: None,
            is_artist: false,
            is_video: false,
        }
    }

    #[test]
    fn silent_seed_then_alerts_only_unseen_releases() {
        let page = BrowsePage {
            title: Some("Artist".into()),
            subtitle: None,
            thumbnail_url: None,
            playlist_id: None,
            channel_id: None,
            subscriber_count: None,
            is_saved: false,
            is_subscribed: false,
            chips: vec![],
            moods: vec![],
            continuation: None,
            track_play_counts: Default::default(),
            sections: vec![ShelfSection {
                title: "Singles & EPs".into(),
                items: vec![mk_shelf("MPRE_new", "New Single"), mk_shelf("MPRE_old", "Old EP")],
                more_browse_id: None,
                more_params: None,
            }],
            tracks: vec![],
        };
        let releases = extract_artist_releases(&page);
        assert_eq!(releases.len(), 2);

        let initial = FollowedArtist {
            browse_id: "UC1".into(),
            name: "Artist".into(),
            thumbnail_url: None,
            known_release_ids: vec![],
            followed_at_ms: 1000,
        };
        let (fresh0, known0) = diff_artist_releases(&initial, &releases);
        assert!(fresh0.is_empty());
        assert_eq!(known0.len(), 2);

        let existing = FollowedArtist {
            known_release_ids: vec!["MPRE_old".into()],
            ..initial
        };
        let (fresh1, known1) = diff_artist_releases(&existing, &releases);
        assert_eq!(fresh1.len(), 1);
        assert_eq!(fresh1[0].browse_id.as_deref(), Some("MPRE_new"));
        assert!(known1.contains(&"MPRE_new".to_string()));
    }
}
