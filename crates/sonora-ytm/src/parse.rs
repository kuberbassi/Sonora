mod items;
pub use self::items::*;
use super::*;

pub fn parse_account_profile(root: &Value) -> Option<AccountProfile> {
    fn find_header(node: &Value) -> Option<&Value> {
        match node {
            Value::Object(map) => {
                if let Some(hdr) = map.get("activeAccountHeaderRenderer") {
                    return Some(hdr);
                }
                map.values().find_map(find_header)
            }
            Value::Array(arr) => arr.iter().find_map(find_header),
            _ => None,
        }
    }

    let hdr = find_header(root)?;
    let name = hdr
        .get("accountName")
        .and_then(runs_text)
        .filter(|s| !s.trim().is_empty())?;
    let handle = hdr
        .get("channelHandle")
        .and_then(runs_text)
        .or_else(|| hdr.get("email").and_then(runs_text))
        .unwrap_or_default();
    let avatar_url = extract_best_thumbnail(hdr.pointer("/accountPhoto/thumbnails"), 256);
    Some(AccountProfile {
        name,
        handle,
        avatar_url,
    })
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PageCredit {
    artist_name: Option<String>,
    artist_id: Option<String>,
    album_name: Option<String>,
    album_id: Option<String>,
    cover_url: Option<String>,
}

fn extract_row_playlist_id(row: &Value) -> Option<String> {
    let direct = row
        .pointer("/navigationEndpoint/watchEndpoint/playlistId")
        .or_else(|| row.pointer("/navigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/playlistId"))
        .or_else(|| row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/playlistId"))
        .or_else(|| row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(pid) = direct {
        return Some(pid.to_string());
    }
    if let Some(items) = row.pointer("/menu/menuRenderer/items").and_then(Value::as_array) {
        for item in items {
            let nav = item
                .pointer("/menuNavigationItemRenderer/navigationEndpoint")
                .or_else(|| item.pointer("/menuServiceItemRenderer/serviceEndpoint"));
            if let Some(pid) = nav
                .and_then(|n| {
                    n.pointer("/watchEndpoint/playlistId")
                        .or_else(|| n.pointer("/watchPlaylistEndpoint/playlistId"))
                })
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(pid.to_string());
            }
        }
    }
    None
}

pub fn parse_browse_page(root: &Value, cover_px: u32) -> BrowsePage {
    let responsive_hdr = root.pointer(
        "/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer",
    );
    let immersive_hdr = root.pointer("/header/musicImmersiveHeaderRenderer");
    let detail_hdr = root.pointer("/header/musicDetailHeaderRenderer");
    let visual_hdr = root.pointer("/header/musicVisualHeaderRenderer");

    let title = detail_hdr
        .and_then(|h| h.get("title"))
        .or_else(|| immersive_hdr.and_then(|h| h.get("title")))
        .or_else(|| visual_hdr.and_then(|h| h.get("title")))
        .or_else(|| responsive_hdr.and_then(|h| h.get("title")))
        .and_then(runs_text);

    let subtitle = detail_hdr
        .and_then(|h| h.get("subtitle"))
        .or_else(|| detail_hdr.and_then(|h| h.get("description")))
        .or_else(|| immersive_hdr.and_then(|h| h.get("description")))
        .or_else(|| responsive_hdr.and_then(|h| h.get("subtitle")))
        .or_else(|| responsive_hdr.and_then(|h| h.get("straplineTextOne")))
        .and_then(runs_text);

    let header_thumb = extract_best_thumbnail(
        detail_hdr.and_then(|h| h.pointer("/thumbnail/croppedSquareThumbnailRenderer/thumbnail/thumbnails")),
        cover_px.max(720),
    )
    .or_else(|| {
        extract_best_thumbnail(
            immersive_hdr.and_then(|h| h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        extract_best_thumbnail(
            visual_hdr.and_then(|h| h.pointer("/foregroundThumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        extract_best_thumbnail(
            visual_hdr.and_then(|h| h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
            cover_px.max(720),
        )
    })
    .or_else(|| {
        responsive_hdr.and_then(|h| {
            extract_best_thumbnail(
                h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
                cover_px.max(720),
            )
            .or_else(|| {
                extract_best_thumbnail(
                    h.pointer("/thumbnail/croppedSquareThumbnailRenderer/thumbnail/thumbnails"),
                    cover_px.max(720),
                )
            })
        })
    });

    // Extract album/artist header fallback credit so album tracks share the official square album cover
    // instead of video frame thumbnails and never miss artist/album links
    let mut fallback = PageCredit::default();
    let hdr_browse_id = root
        .pointer("/responseContext/serviceTrackingParams/0/params")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .find(|p| p.get("key").and_then(Value::as_str) == Some("browse_id"))
                .and_then(|p| p.get("value"))
                .and_then(Value::as_str)
        });
    let subtitle_low = subtitle.as_deref().unwrap_or("").to_lowercase();
    let looks_like_album_sub = subtitle_low.starts_with("album")
        || subtitle_low.starts_with("ep")
        || subtitle_low.starts_with("single")
        || subtitle_low.contains("• album")
        || subtitle_low.contains("• ep")
        || subtitle_low.contains("• single");
    let is_album_page = hdr_browse_id.is_some_and(|b| b.starts_with("MPREb_"))
        || (detail_hdr.is_some() && looks_like_album_sub)
        || (responsive_hdr.is_some() && looks_like_album_sub);

    if let Some(bid) = hdr_browse_id {
        if bid.starts_with("MPREb_") {
            fallback.album_id = Some(bid.to_string());
            fallback.album_name = title.clone();
        } else if bid.starts_with("UC") {
            fallback.artist_id = Some(bid.to_string());
            fallback.artist_name = title.clone();
        }
    }
    if is_album_page {
        fallback.cover_url = header_thumb.clone();
    }
    for hdr in [detail_hdr, responsive_hdr].into_iter().flatten() {
        for key in ["subtitle", "straplineTextOne", "secondSubtitle"] {
            if let Some(txt) = hdr.get(key) {
                let (a_name, a_id, _, _) = extract_credits(txt);
                if !a_name.is_empty() && fallback.artist_name.is_none() {
                    fallback.artist_name = Some(a_name);
                }
                if a_id.is_some() && fallback.artist_id.is_none() {
                    fallback.artist_id = a_id;
                }
            }
        }
    }

    let sub_btn = immersive_hdr
        .and_then(|h| h.pointer("/subscriptionButton/subscribeButtonRenderer"))
        .or_else(|| visual_hdr.and_then(|h| h.pointer("/subscriptionButton/subscribeButtonRenderer")));
    let channel_id = sub_btn
        .and_then(|b| b.get("channelId"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .or_else(|| hdr_browse_id.filter(|b| b.starts_with("UC")).map(ToString::to_string));
    let is_subscribed = sub_btn
        .and_then(|b| b.get("subscribed"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let subscriber_count = sub_btn
        .and_then(|b| {
            b.get("subscriberCountText")
                .or_else(|| b.get("longSubscriberCountText"))
                .or_else(|| b.get("shortSubscriberCountText"))
        })
        .and_then(runs_text);

    let (playlist_id, is_saved) = extract_header_playlist_state(root);

    let mut chips = Vec::new();
    let mut moods = Vec::new();
    let mut sections = Vec::new();
    let mut tracks = Vec::new();

    collect_chips(root, &mut chips);

    if let Some(tabs) = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs")
        .and_then(Value::as_array)
        .or_else(|| {
            root.pointer("/contents/twoColumnBrowseResultsRenderer/secondaryContents/sectionListRenderer/contents")
                .and_then(Value::as_array)
        })
    {
        for node in tabs {
            collect_section_nodes(node, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
        }
    }

    if let Some(primary) = root
        .pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for node in primary {
            collect_section_nodes(node, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
        }
    }

    // Also parse continuation payloads (`musicPlaylistShelfContinuation`, `sectionListContinuation`, etc.)
    if let Some(cont) = root.get("continuationContents") {
        collect_section_nodes(cont, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
        if let Some(arr) = cont
            .pointer("/musicPlaylistShelfContinuation/contents")
            .or_else(|| cont.pointer("/musicShelfContinuation/contents"))
            .and_then(Value::as_array)
        {
            for entry in arr {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(t) = parse_responsive_track(row, cover_px, Some(&fallback)) {
                        tracks.push(t);
                    }
                }
            }
        }
        if let Some(list) = cont
            .pointer("/sectionListContinuation/contents")
            .and_then(Value::as_array)
        {
            for node in list {
                collect_section_nodes(node, cover_px, &fallback, &mut sections, &mut tracks, &mut moods);
            }
        }
        if let Some(arr) = cont.pointer("/gridContinuation/items").and_then(Value::as_array) {
            let mut items = Vec::new();
            for entry in arr {
                if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(it) = parse_two_row_item(two_row, cover_px) {
                        items.push(it);
                    }
                }
            }
            if !items.is_empty() {
                sections.push(ShelfSection {
                    title: String::new(),
                    items,
                    more_browse_id: None,
                    more_params: None,
                });
            }
        }
    }

    let thumbnail_url = header_thumb.or_else(|| {
        tracks
            .iter()
            .find_map(|t| t.thumbnail_url.clone())
            .or_else(|| {
                sections
                    .iter()
                    .flat_map(|s| s.items.iter())
                    .find_map(|i| i.thumbnail_url.clone())
            })
    });

    if !tracks.is_empty() {
        sections.retain(|s| {
            let low = s.title.trim().to_lowercase();
            !(low == "top songs" || low == "songs")
        });
    }

    let continuation = find_continuation_token(root);
    let mut track_play_counts = std::collections::HashMap::new();
    collect_play_counts(root, &mut track_play_counts);

    BrowsePage {
        title,
        subtitle,
        thumbnail_url,
        playlist_id,
        channel_id,
        subscriber_count,
        is_saved,
        is_subscribed,
        chips,
        moods,
        continuation,
        track_play_counts,
        sections,
        tracks,
    }
}

fn extract_row_play_count(row: &Value) -> Option<String> {
    let cols = row.get("flexColumns").and_then(Value::as_array)?;
    for col in cols.iter().skip(1) {
        let Some(runs) = col
            .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(Value::as_array)
        else {
            continue;
        };
        for run in runs {
            let Some(txt) = run.get("text").and_then(Value::as_str) else {
                continue;
            };
            for seg in txt.split(['•', '·']) {
                let s = seg.trim();
                let low = s.to_lowercase();
                if (low.ends_with(" plays") || low.ends_with(" play") || low.ends_with(" views"))
                    && low.chars().next().is_some_and(|c| c.is_ascii_digit())
                {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

fn collect_play_counts(node: &Value, out: &mut std::collections::HashMap<String, String>) {
    match node {
        Value::Object(map) => {
            if let Some(row) = map.get("musicResponsiveListItemRenderer") {
                let vid = row
                    .pointer("/playlistItemData/videoId")
                    .and_then(Value::as_str)
                    .or_else(|| {
                        row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                            .and_then(Value::as_str)
                    })
                    .or_else(|| {
                        row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
                            .and_then(Value::as_str)
                    });
                if let (Some(id), Some(count)) = (vid, extract_row_play_count(row)) {
                    out.entry(id.to_string()).or_insert(count);
                }
            }
            for v in map.values() {
                collect_play_counts(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_play_counts(v, out);
            }
        }
        _ => {}
    }
}

fn extract_header_playlist_state(node: &Value) -> (Option<String>, bool) {
    fn walk(v: &Value) -> Option<(Option<String>, bool)> {
        match v {
            Value::Object(map) => {
                if let Some(like_btn) = map.get("likeButtonRenderer") {
                    let pid = like_btn
                        .pointer("/target/playlistId")
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                    let saved = like_btn
                        .get("likeStatus")
                        .and_then(Value::as_str)
                        == Some("LIKE");
                    if pid.is_some() {
                        return Some((pid, saved));
                    }
                }
                if let Some(toggle) = map.get("toggleButtonRenderer") {
                    let toggled = toggle.get("isToggled").and_then(Value::as_bool).unwrap_or(false);
                    let pid = toggle
                        .pointer("/defaultServiceEndpoint/likeEndpoint/target/playlistId")
                        .or_else(|| toggle.pointer("/toggledServiceEndpoint/likeEndpoint/target/playlistId"))
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                    if pid.is_some() {
                        return Some((pid, toggled));
                    }
                }
                for child in map.values() {
                    if let Some(found) = walk(child) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk),
            _ => None,
        }
    }
    walk(node).unwrap_or((None, false))
}

fn collect_chips(node: &Value, out: &mut Vec<BrowseChip>) {
    match node {
        Value::Object(map) => {
            if let Some(chip) = map.get("chipCloudChipRenderer") {
                if let Some(label) = chip.get("text").and_then(runs_text) {
                    if let Some(ep) = chip.pointer("/navigationEndpoint/browseEndpoint") {
                        if let Some(browse_id) = ep.get("browseId").and_then(Value::as_str) {
                            let params = ep.get("params").and_then(Value::as_str).map(ToString::to_string);
                            let selected = chip.get("isSelected").and_then(Value::as_bool).unwrap_or(false);
                            if !out.iter().any(|c| c.label == label) {
                                out.push(BrowseChip {
                                    label,
                                    browse_id: browse_id.to_string(),
                                    params,
                                    selected,
                                });
                            }
                        }
                    }
                }
            }
            for child in map.values() {
                collect_chips(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_chips(child, out);
            }
        }
        _ => {}
    }
}

fn find_continuation_token(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(tok) = node
                .pointer("/continuationItemRenderer/continuationEndpoint/continuationCommand/token")
                .or_else(|| node.pointer("/nextContinuationData/continuation"))
                .and_then(Value::as_str)
            {
                return Some(tok.to_string());
            }
            for child in map.values() {
                if let Some(found) = find_continuation_token(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_continuation_token),
        _ => None,
    }
}

fn collect_section_nodes(
    node: &Value,
    cover_px: u32,
    fallback: &PageCredit,
    sections: &mut Vec<ShelfSection>,
    tracks: &mut Vec<Track>,
    moods: &mut Vec<MoodGenreItem>,
) {
    if let Some(section_contents) = node
        .pointer("/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for child in section_contents {
            collect_section_nodes(child, cover_px, fallback, sections, tracks, moods);
        }
        return;
    }

    if let Some(grid) = node.get("gridRenderer") {
        let heading = grid
            .pointer("/header/gridHeaderRenderer/title")
            .and_then(runs_text)
            .unwrap_or_default();
        let mut items = Vec::new();
        if let Some(arr) = grid.get("items").and_then(Value::as_array) {
            for entry in arr {
                if let Some(nav) = entry.get("musicNavigationButtonRenderer") {
                    let label = nav.get("buttonText").and_then(runs_text).unwrap_or_default();
                    let ep = nav
                        .pointer("/clickCommand/browseEndpoint")
                        .or_else(|| nav.pointer("/navigationEndpoint/browseEndpoint"));
                    if let Some(bid) = ep.and_then(|e| e.get("browseId")).and_then(Value::as_str) {
                        let params = ep.and_then(|e| e.get("params")).and_then(Value::as_str).map(ToString::to_string);
                        let stripe = nav
                            .pointer("/solid/leftStripeColor")
                            .and_then(Value::as_u64)
                            .map(|c| c as u32);
                        if !label.is_empty() {
                            moods.push(MoodGenreItem {
                                label,
                                browse_id: bid.to_string(),
                                params,
                                color_stripe: stripe,
                            });
                        }
                    }
                } else if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two_row, cover_px) {
                        items.push(item);
                    }
                } else if let Some(lockup) = entry.get("lockupViewModel") {
                    if let Some(item) = parse_lockup_view_model(lockup, cover_px) {
                        items.push(item);
                    }
                }
            }
        }
        if !items.is_empty() {
            sections.push(ShelfSection {
                title: heading,
                items,
                more_browse_id: None,
                more_params: None,
            });
        }
    }

    if let Some(carousel) = node.get("musicCarouselShelfRenderer") {
        let hdr = carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer");
        let heading = hdr.and_then(|h| h.get("title")).and_then(runs_text).unwrap_or_default();
        let more_ep = hdr.and_then(|h| {
            h.pointer("/moreContentButton/buttonRenderer/navigationEndpoint/browseEndpoint")
                .or_else(|| h.pointer("/title/runs/0/navigationEndpoint/browseEndpoint"))
        });
        let more_browse_id = more_ep
            .and_then(|e| e.get("browseId"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let more_params = more_ep
            .and_then(|e| e.get("params"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let mut items = Vec::new();
        if let Some(contents) = carousel.get("contents").and_then(Value::as_array) {
            for entry in contents {
                    if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two_row, cover_px) {
                        items.push(item);
                    }
                } else if let Some(lockup) = entry.get("lockupViewModel") {
                    if let Some(item) = parse_lockup_view_model(lockup, cover_px) {
                        items.push(item);
                    }
                } else if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(mut t) = parse_responsive_track(row, cover_px, Some(fallback)) {
                        if heading.to_lowercase().contains("video") && t.album_id.is_none() {
                            t.is_video = true;
                            if t.queue_source.is_none() {
                                t.queue_source = Some("video".to_string());
                            }
                        }
                        let is_vid = t.is_video;
                        let mut row_playlist_id = extract_row_playlist_id(row);
                        if row_playlist_id.is_none() && heading.to_lowercase().contains("mix") {
                            row_playlist_id = Some(format!("RDAMVM{}", t.id));
                        }
                        tracks.push(t.clone());
                        items.push(ShelfItem {
                            title: t.title,
                            subtitle: t.artist,
                            thumbnail_url: t.thumbnail_url,
                            video_id: Some(t.id),
                            browse_id: t.artist_id,
                            is_explicit: t.is_explicit,
                            params: None,
                            playlist_id: row_playlist_id,
                            is_artist: false,
                            is_video: is_vid,
                        });
                    } else if let Some(item) = parse_responsive_browse_item(row, cover_px) {
                        items.push(item);
                    }
                }
            }
        }
        if !items.is_empty() {
            sections.push(ShelfSection {
                title: heading,
                items,
                more_browse_id,
                more_params,
            });
        }
    }

    if let Some(shelf) = node.get("musicShelfRenderer") {
        let heading = shelf.get("title").and_then(runs_text).unwrap_or_default();
        let more_ep = shelf.pointer("/bottomEndpoint/browseEndpoint");
        let more_browse_id = more_ep
            .and_then(|e| e.get("browseId"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let more_params = more_ep
            .and_then(|e| e.get("params"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let mut items = Vec::new();
        if let Some(contents) = shelf.get("contents").and_then(Value::as_array) {
            for entry in contents {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(mut t) = parse_responsive_track(row, cover_px, Some(fallback)) {
                        if heading.to_lowercase().contains("video") && t.album_id.is_none() {
                            t.is_video = true;
                            if t.queue_source.is_none() {
                                t.queue_source = Some("video".to_string());
                            }
                        }
                        let is_vid = t.is_video;
                        let mut row_playlist_id = extract_row_playlist_id(row);
                        if row_playlist_id.is_none() && heading.to_lowercase().contains("mix") {
                            row_playlist_id = Some(format!("RDAMVM{}", t.id));
                        }
                        tracks.push(t.clone());
                        items.push(ShelfItem {
                            title: t.title,
                            subtitle: t.artist,
                            thumbnail_url: t.thumbnail_url,
                            video_id: Some(t.id),
                            browse_id: t.artist_id,
                            is_explicit: t.is_explicit,
                            params: None,
                            playlist_id: row_playlist_id,
                            is_artist: false,
                            is_video: is_vid,
                        });
                    } else if let Some(item) = parse_responsive_browse_item(row, cover_px) {
                        items.push(item);
                    }
                }
            }
        }
        if !items.is_empty() {
            sections.push(ShelfSection {
                title: heading,
                items,
                more_browse_id,
                more_params,
            });
        }
    }

    if let Some(ps) = node.get("musicPlaylistShelfRenderer") {
        if let Some(contents) = ps.get("contents").and_then(Value::as_array) {
            for entry in contents {
                if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(t) = parse_responsive_track(row, cover_px, Some(fallback)) {
                        tracks.push(t);
                    }
                }
            }
        }
    }
}

pub fn parse_top_card_shelf(root: &Value, cover_px: u32) -> (Option<Track>, Option<ShelfItem>) {
    fn find_card(node: &Value) -> Option<&Value> {
        match node {
            Value::Object(map) => {
                if let Some(c) = map.get("musicCardShelfRenderer") {
                    return Some(c);
                }
                map.values().find_map(find_card)
            }
            Value::Array(arr) => arr.iter().find_map(find_card),
            _ => None,
        }
    }
    let Some(card) = find_card(root) else {
        return (None, None);
    };
    let title = match card.get("title").and_then(runs_text) {
        Some(t) => t,
        None => return (None, None),
    };
    let subtitle_val = card.get("subtitle");
    let subtitle = subtitle_val.and_then(runs_text).unwrap_or_default();
    let thumb = extract_best_thumbnail(
        card.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    );

    if let Some(vid) = card.pointer("/onTap/watchEndpoint/videoId").and_then(Value::as_str) {
        let (artist, artist_id, album_name, album_id) =
            subtitle_val.map(extract_credits).unwrap_or_default();
        let duration_text = subtitle_val.and_then(|s| extract_duration_from_runs(s.get("runs")));
        let duration_ms = duration_text.as_deref().and_then(parse_duration_ms);
        let mvt = extract_music_video_type(card);
        let is_video = music_video_type_is_video(mvt, album_id.as_deref());
        let track = Track {
            id: vid.to_string(),
            title,
            artist,
            artist_id,
            album_name,
            album_id,
            duration_ms,
            duration_text,
            thumbnail_url: thumb,
            is_explicit: has_explicit_badge(card.get("subtitleBadges")),
            queue_source: is_video.then(|| "video".to_string()),
            is_video,
        };
        return (Some(track), None);
    }

    if let Some(ep) = card.pointer("/onTap/browseEndpoint") {
        if let Some(browse_id) = ep.get("browseId").and_then(Value::as_str) {
            let params = ep.get("params").and_then(Value::as_str).map(ToString::to_string);
            let item = ShelfItem {
                title,
                subtitle,
                thumbnail_url: thumb,
                video_id: None,
                browse_id: Some(browse_id.to_string()),
                is_explicit: has_explicit_badge(card.get("subtitleBadges")),
                params,
                playlist_id: None,
                is_artist: ep
                    .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
                    .and_then(Value::as_str)
                    == Some("MUSIC_PAGE_TYPE_ARTIST")
                    || browse_id.starts_with("UC"),
                is_video: false,
            };
            return (None, Some(item));
        }
    }

    (None, None)
}

pub fn parse_search_tracks(root: &Value, cover_px: u32) -> Vec<Track> {
    let mut tracks = Vec::new();
    let Some(tabs) = root
        .pointer("/contents/tabbedSearchResultsRenderer/tabs")
        .and_then(Value::as_array)
    else {
        return tracks;
    };
    for tab in tabs {
        if let Some(contents) = tab
            .pointer("/tabRenderer/content/sectionListRenderer/contents")
            .and_then(Value::as_array)
        {
            for sec in contents {
                if let Some(rows) = sec.pointer("/musicShelfRenderer/contents").and_then(Value::as_array) {
                    for entry in rows {
                        if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                            if let Some(t) = parse_responsive_track(row, cover_px, None) {
                                tracks.push(t);
                            }
                        }
                    }
                }
            }
        }
    }
    tracks
}

pub fn parse_search_shelf_items(root: &Value, cover_px: u32) -> Vec<ShelfItem> {
    let mut items = Vec::new();
    let Some(tabs) = root
        .pointer("/contents/tabbedSearchResultsRenderer/tabs")
        .and_then(Value::as_array)
    else {
        return items;
    };
    for tab in tabs {
        if let Some(contents) = tab
            .pointer("/tabRenderer/content/sectionListRenderer/contents")
            .and_then(Value::as_array)
        {
            for sec in contents {
                if let Some(rows) = sec.pointer("/musicShelfRenderer/contents").and_then(Value::as_array) {
                    for entry in rows {
                        if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
                            if let Some(item) = parse_responsive_browse_item(row, cover_px) {
                                items.push(item);
                            }
                        } else if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                            if let Some(item) = parse_two_row_item(two_row, cover_px) {
                                items.push(item);
                            }
                        } else if let Some(lockup) = entry.get("lockupViewModel") {
                            if let Some(item) = parse_lockup_view_model(lockup, cover_px) {
                                items.push(item);
                            }
                        }
                    }
                }
            }
        }
    }
    items
}

pub fn parse_next_tracks(root: &Value, cover_px: u32) -> Vec<Track> {
    let mut tracks = Vec::new();
    let Some(contents) = root
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/contents")
        .and_then(Value::as_array)
    else {
        return tracks;
    };
    for entry in contents {
        let item = if let Some(direct) = entry.get("playlistPanelVideoRenderer") {
            direct
        } else if let Some(wrapper) = entry.get("playlistPanelVideoWrapperRenderer") {
            let primary = wrapper.pointer("/primaryRenderer/playlistPanelVideoRenderer");
            let alt = wrapper.pointer("/counterpart/0/counterpartRenderer/playlistPanelVideoRenderer");
            let pick_alt = primary.is_some_and(panel_item_looks_like_video)
                && alt.is_some_and(|a| !panel_item_looks_like_video(a));
            match if pick_alt { alt } else { primary.or(alt) } {
                Some(chosen) => chosen,
                None => continue,
            }
        } else {
            continue;
        };

        let Some(video_id) = item.get("videoId").and_then(Value::as_str) else {
            continue;
        };
        let title = item.get("title").and_then(runs_text).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let (artist, artist_id, album_name, album_id) = item
            .get("longBylineText")
            .or_else(|| item.get("shortBylineText"))
            .map(extract_credits)
            .unwrap_or_default();
        let duration_text = item
            .get("lengthText")
            .and_then(runs_text)
            .filter(|s| looks_like_duration(s.trim()))
            .map(|s| s.trim().to_string())
            .or_else(|| {
                item.pointer("/lengthText/accessibility/accessibilityData/label")
                    .and_then(Value::as_str)
                    .and_then(parse_accessibility_duration)
            })
            .or_else(|| {
                item.pointer("/navigationEndpoint/watchEndpoint/accessibility/accessibilityData/label")
                    .and_then(Value::as_str)
                    .and_then(parse_accessibility_duration)
            });
        let duration_ms = duration_text.as_deref().and_then(parse_duration_ms);
        let thumbnail_url = extract_best_thumbnail(item.pointer("/thumbnail/thumbnails"), cover_px)
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
        let is_explicit = has_explicit_badge(item.get("badges"));
        let is_video = music_video_type_is_video(extract_music_video_type(item), album_id.as_deref());
        tracks.push(Track {
            id: video_id.to_string(),
            title,
            artist,
            artist_id,
            album_name,
            album_id,
            duration_ms,
            duration_text,
            thumbnail_url,
            is_explicit,
            queue_source: is_video.then(|| "video".to_string()),
            is_video,
        });
    }
    tracks
}

fn panel_item_looks_like_video(item: &Value) -> bool {
    let mvt = item
        .pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .and_then(Value::as_str)
        .unwrap_or("");
    if mvt == "MUSIC_VIDEO_TYPE_OMV" {
        return true;
    }
    if mvt == "MUSIC_VIDEO_TYPE_ATV" {
        return false;
    }
    item.get("longBylineText")
        .and_then(runs_text)
        .is_some_and(|s| s.to_lowercase().contains("views"))
}

/// Extracts an Official Music Video (`MUSIC_VIDEO_TYPE_OMV`) counterpart ID for `video_id`
/// from a `/youtubei/v1/next` response when an audio art track (`ATV`) links to one.
pub fn parse_music_video_counterpart(root: &Value, video_id: &str) -> Option<String> {
    let contents = root
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/contents")
        .and_then(Value::as_array)?;
    for entry in contents {
        let Some(wrapper) = entry.get("playlistPanelVideoWrapperRenderer") else {
            continue;
        };
        let primary = wrapper.pointer("/primaryRenderer/playlistPanelVideoRenderer");
        let alt = wrapper.pointer("/counterpart/0/counterpartRenderer/playlistPanelVideoRenderer");
        let p_id = primary.and_then(|v| v.get("videoId")).and_then(Value::as_str);
        let a_id = alt.and_then(|v| v.get("videoId")).and_then(Value::as_str);
        if p_id == Some(video_id) {
            if let (Some(a), Some(aid)) = (alt, a_id) {
                if panel_item_looks_like_video(a) {
                    return Some(aid.to_string());
                }
            }
        } else if a_id == Some(video_id) {
            if let (Some(p), Some(pid)) = (primary, p_id) {
                if panel_item_looks_like_video(p) {
                    return Some(pid.to_string());
                }
            }
        }
    }
    None
}
