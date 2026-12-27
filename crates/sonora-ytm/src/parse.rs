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

/// Matches Android `InnertubeParser.isEditablePlaylist`: excludes Liked Music,
/// Episodes for Later, generated radio mixes (`RD*`), and albums (`OLAK*`/`MPRE*`).
pub fn is_editable_playlist_id(browse_id: &str) -> bool {
    let id = browse_id.trim().strip_prefix("VL").unwrap_or(browse_id.trim());
    !id.is_empty()
        && id != "LM"
        && id != "SE"
        && !id.starts_with("RD")
        && !id.starts_with("OLAK")
        && !id.starts_with("MPRE")
}

/// Normalizes a raw collection ID (`PL*`, `RD*`, `OLAK*`) into its `VL*` browse ID.
pub fn canonical_collection_browse_id(raw_id: &str) -> Option<String> {
    let id = raw_id.trim();
    if id.is_empty() {
        return None;
    }
    if id.starts_with("VL") || id.starts_with("MPRE") || id.starts_with("UC") {
        return Some(id.to_string());
    }
    if id.starts_with("PL") || id.starts_with("RD") || id.starts_with("OLAK") {
        return Some(format!("VL{id}"));
    }
    Some(id.to_string())
}

fn first_browse_id_in(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(id) = map
                .get("browseEndpoint")
                .and_then(|ep| ep.get("browseId"))
                .and_then(Value::as_str)
            {
                return canonical_collection_browse_id(id);
            }
            for v in map.values() {
                if let Some(found) = first_browse_id_in(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(first_browse_id_in),
        _ => None,
    }
}

fn first_lockup_thumbnail(node: &Value, cover_px: u32) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(thumbs) = map.get("thumbnails") {
                if let Some(url) = extract_best_thumbnail(Some(thumbs), cover_px) {
                    return Some(url);
                }
            }
            if let Some(sources) = map.get("sources") {
                if let Some(url) = extract_best_thumbnail(Some(sources), cover_px) {
                    return Some(url);
                }
            }
            for v in map.values() {
                if let Some(url) = first_lockup_thumbnail(v, cover_px) {
                    return Some(url);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|v| first_lockup_thumbnail(v, cover_px)),
        _ => None,
    }
}

/// Parses newer YouTube Music `lockupViewModel` cards (used for OST albums & playlists).
pub(crate) fn parse_lockup_view_model(lockup: &Value, cover_px: u32) -> Option<ShelfItem> {
    let raw_id = lockup
        .get("contentId")
        .and_then(Value::as_str)
        .and_then(canonical_collection_browse_id)
        .or_else(|| first_browse_id_in(lockup))?;
    let meta = lockup.pointer("/metadata/lockupMetadataViewModel");
    let title = meta
        .and_then(|m| m.pointer("/title/content"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| meta.and_then(|m| m.get("title")).and_then(runs_text))?;
    let subtitle = meta
        .and_then(|m| m.pointer("/metadata/contentMetadataViewModel/metadataRows"))
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|r| r.get("metadataParts").and_then(Value::as_array))
                .flatten()
                .filter_map(|p| p.pointer("/text/content").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != title)
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default();
    let thumbnail_url = first_lockup_thumbnail(lockup.get("contentImage").unwrap_or(lockup), cover_px);
    let playlist_id = raw_id
        .strip_prefix("VL")
        .filter(|id| id.starts_with("PL") || id.starts_with("OLAK") || id.starts_with("RD"))
        .map(ToString::to_string);
    let is_artist = raw_id.starts_with("UC");
    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id: None,
        browse_id: Some(raw_id),
        is_explicit: false,
        params: None,
        playlist_id,
        is_artist,
        is_video: false,
    })
}

fn parse_two_row_item(item: &Value, cover_px: u32) -> Option<ShelfItem> {
    let title = item.get("title").and_then(runs_text)?;
    let subtitle = item.get("subtitle").and_then(runs_text).unwrap_or_default();
    let thumbnail_url = extract_best_thumbnail(
        item.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    );
    let ep_browse = item.pointer("/navigationEndpoint/browseEndpoint");
    let browse_id = ep_browse
        .and_then(|e| e.get("browseId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let page_type = ep_browse
        .and_then(|e| e.pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType"))
        .and_then(Value::as_str);
    let params = ep_browse
        .and_then(|e| e.get("params"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let watch_ep = item.pointer("/navigationEndpoint/watchEndpoint");
    let video_id = watch_ep
        .and_then(|e| e.get("videoId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let playlist_id = watch_ep
        .and_then(|e| e.get("playlistId"))
        .or_else(|| item.pointer("/navigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| item.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId"))
        .or_else(|| item.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/playlistId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let is_artist = page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
        || (video_id.is_none()
            && playlist_id.is_none()
            && browse_id.as_deref().is_some_and(|b| b.starts_with("UC")));
    let is_video = video_id.is_some()
        && music_video_type_is_video(extract_music_video_type(item), None);

    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id,
        browse_id,
        is_explicit: has_explicit_badge(item.get("subtitleBadges")),
        params,
        playlist_id,
        is_artist,
        is_video,
    })
}

fn parse_responsive_browse_item(row: &Value, cover_px: u32) -> Option<ShelfItem> {
    let cols = row.get("flexColumns").and_then(Value::as_array)?;
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .and_then(runs_text)?;
    let subtitle = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .and_then(runs_text)
        .unwrap_or_default();
    let thumbnail_url = extract_best_thumbnail(
        row.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    );
    let ep_browse = row.pointer("/navigationEndpoint/browseEndpoint");
    let browse_id = ep_browse
        .and_then(|e| e.get("browseId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let page_type = ep_browse
        .and_then(|e| e.pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType"))
        .and_then(Value::as_str);
    let params = ep_browse
        .and_then(|e| e.get("params"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let is_artist = page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
        || browse_id.as_deref().is_some_and(|b| b.starts_with("UC"));

    Some(ShelfItem {
        title,
        subtitle,
        thumbnail_url,
        video_id: None,
        browse_id,
        is_explicit: has_explicit_badge(row.get("badges")),
        params,
        playlist_id: None,
        is_artist,
        is_video: false,
    })
}

fn extract_music_video_type(node: &Value) -> Option<&str> {
    node.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .or_else(|| node.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/onTap/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .and_then(Value::as_str)
}

fn music_video_type_is_video(mvt: Option<&str>, album_id: Option<&str>) -> bool {
    if album_id.is_some() {
        return false;
    }
    matches!(
        mvt,
        Some("MUSIC_VIDEO_TYPE_OMV" | "MUSIC_VIDEO_TYPE_UGC" | "MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_FOR_MUSIC")
    )
}

fn dedup_trailing_parens(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    loop {
        if let Some(last_open) = s.rfind('(') {
            if s.ends_with(')') {
                let tail = &s[last_open..];
                let before = s[..last_open].trim_end();
                if tail.len() >= 4 && before.to_lowercase().ends_with(&tail.to_lowercase()) {
                    s = before.to_string();
                    continue;
                }
            }
        }
        break;
    }
    s
}

pub(crate) fn parse_responsive_track(
    row: &Value,
    cover_px: u32,
    fallback: Option<&PageCredit>,
) -> Option<Track> {
    let video_id = row
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })
        .or_else(|| {
            row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })?
        .to_string();

    let cols = row.get("flexColumns").and_then(Value::as_array)?;
    let title = dedup_trailing_parens(
        &cols
            .first()
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
            .and_then(runs_text)?,
    );

    let second_text = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"));
    let (mut artist, mut artist_id, mut album_name, mut album_id) =
        second_text.map(extract_credits).unwrap_or_default();
    // Some search/playlist layouts spread album link into flexColumns[2]
    if album_id.is_none() {
        for col in cols.iter().skip(2) {
            if let Some(txt) = col.pointer("/musicResponsiveListItemFlexColumnRenderer/text") {
                let (ca, cid, calb, calb_id) = extract_credits(txt);
                if artist.is_empty() && !ca.is_empty() {
                    artist = ca;
                }
                if artist_id.is_none() {
                    artist_id = cid;
                }
                if calb.is_some() {
                    album_name = calb;
                    album_id = calb_id;
                    break;
                }
            }
        }
    }
    if let Some(fb) = fallback {
        if artist.is_empty() {
            if let Some(ref a) = fb.artist_name {
                artist = a.clone();
            }
        }
        if artist_id.is_none() {
            artist_id = fb.artist_id.clone();
        }
        if album_name.is_none() {
            album_name = fb.album_name.clone();
        }
        if album_id.is_none() {
            album_id = fb.album_id.clone();
        }
    }

    let duration_text = extract_duration_from_row(row, cols);
    let duration_ms = duration_text.as_deref().and_then(parse_duration_ms);

    let thumbnail_url = extract_best_thumbnail(
        row.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        cover_px,
    )
    .or_else(|| fallback.and_then(|fb| fb.cover_url.clone()))
    .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
    let is_explicit = has_explicit_badge(row.get("badges"));
    let is_video = music_video_type_is_video(extract_music_video_type(row), album_id.as_deref());

    Some(Track {
        id: video_id,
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
    })
}

fn has_explicit_badge(badges: Option<&Value>) -> bool {
    badges
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|b| {
                b.pointer("/musicInlineBadgeRenderer/icon/iconType")
                    .and_then(Value::as_str)
                    == Some("MUSIC_EXPLICIT_BADGE")
            })
        })
}

fn extract_duration_from_row(row: &Value, cols: &[Value]) -> Option<String> {
    if let Some(fixed) = row.get("fixedColumns").and_then(Value::as_array) {
        for col in fixed {
            if let Some(t) = col
                .pointer("/musicResponsiveListItemFixedColumnRenderer/text")
                .and_then(runs_text)
            {
                let trimmed = t.trim();
                if looks_like_duration(trimmed) {
                    return Some(trimmed.to_string());
                }
            }
            if let Some(label) = col
                .pointer("/musicResponsiveListItemFixedColumnRenderer/text/accessibility/accessibilityData/label")
                .and_then(Value::as_str)
                .and_then(parse_accessibility_duration)
            {
                return Some(label);
            }
        }
    }

    for col in cols.iter().skip(1) {
        if let Some(text_obj) = col.pointer("/musicResponsiveListItemFlexColumnRenderer/text") {
            if let Some(dur) = extract_duration_from_runs(text_obj.get("runs")) {
                return Some(dur);
            }
            if let Some(full) = runs_text(text_obj) {
                for seg in full.split("•") {
                    let s = seg.trim();
                    if looks_like_duration(s) {
                        return Some(s.to_string());
                    }
                }
            }
        }
    }

    row.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/accessibilityPlayData/accessibilityData/label")
        .or_else(|| row.pointer("/accessibility/accessibilityData/label"))
        .and_then(Value::as_str)
        .and_then(parse_accessibility_duration)
}

fn extract_duration_from_runs(runs: Option<&Value>) -> Option<String> {
    let arr = runs?.as_array()?;
    for r in arr.iter().rev() {
        if let Some(t) = r.get("text").and_then(Value::as_str) {
            let trimmed = t.trim();
            if looks_like_duration(trimmed) {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Extracts `"M:SS"` or `"H:MM:SS"` from YouTube accessibility descriptions like
/// `"Play Why Do I? - Unknown Brain - 3 minutes, 43 seconds"`.
pub fn parse_accessibility_duration(label: &str) -> Option<String> {
    let lower = label.to_lowercase();
    let mut hours: u32 = 0;
    let mut mins: u32 = 0;
    let mut secs: u32 = 0;
    let mut found = false;
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    for pair in tokens.windows(2) {
        let Ok(num) = pair[0].parse::<u32>() else {
            continue;
        };
        let unit = pair[1];
        if unit == "hour" || unit == "hours" || unit == "hr" || unit == "hrs" {
            hours = num;
            found = true;
        } else if unit == "minute" || unit == "minutes" || unit == "min" || unit == "mins" {
            mins = num;
            found = true;
        } else if unit == "second" || unit == "seconds" || unit == "sec" || unit == "secs" {
            secs = num;
            found = true;
        }
    }
    if !found {
        return None;
    }
    let total = hours * 3600 + mins * 60 + secs;
    (total > 0).then(|| sonora_model::format_duration_sec(total))
}

fn is_metadata_noise_segment(s: &str) -> bool {
    let low = s.trim().to_lowercase();
    if low.is_empty()
        || matches!(
            low.as_str(),
            "song" | "video" | "single" | "ep" | "album" | "podcast" | "episode"
        )
    {
        return true;
    }
    if (low.len() == 4 && low.chars().all(|c| c.is_ascii_digit())) || looks_like_duration(&low) {
        return true;
    }
    low.ends_with(" views")
        || low.ends_with(" plays")
        || low.ends_with(" likes")
        || low.ends_with(" listeners")
        || low.ends_with(" subscribers")
}

fn extract_credits(text_obj: &Value) -> (String, Option<String>, Option<String>, Option<String>) {
    let Some(runs) = text_obj.get("runs").and_then(Value::as_array) else {
        return (String::new(), None, None, None);
    };
    let mut artists = Vec::new();
    let mut primary_artist_id = None;
    let mut album_name = None;
    let mut album_id = None;

    for run in runs {
        let Some(txt) = run.get("text").and_then(Value::as_str) else {
            continue;
        };
        let browse_id = run
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str);
        let page_type = run
            .pointer("/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
            .and_then(Value::as_str);

        if page_type == Some("MUSIC_PAGE_TYPE_ALBUM")
            || browse_id.is_some_and(|b| b.starts_with("MPREb_"))
        {
            let t = txt.trim();
            if !t.is_empty() && album_name.is_none() {
                album_name = Some(t.to_string());
                album_id = browse_id.map(ToString::to_string);
            }
            continue;
        }
        if page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
            || browse_id.is_some_and(|b| b.starts_with("UC"))
        {
            let t = txt.trim();
            if !t.is_empty() && !is_metadata_noise_segment(t) {
                if !artists.iter().any(|a: &String| a.eq_ignore_ascii_case(t)) {
                    artists.push(t.to_string());
                }
                if primary_artist_id.is_none() {
                    primary_artist_id = browse_id.map(ToString::to_string);
                }
            }
            continue;
        }

        // Unlinked text run may carry `"TheFatRat & Anjulie • 62M views"` or `"Song • icxn"`
        for seg in txt.split(['•', '·']) {
            let clean = seg.trim().trim_matches(|c| c == ',' || c == '&').trim();
            if clean.is_empty() || is_metadata_noise_segment(clean) {
                continue;
            }
            if artists.is_empty() {
                artists.push(clean.to_string());
            }
        }
    }

    (artists.join(", "), primary_artist_id, album_name, album_id)
}

fn extract_best_thumbnail(arr: Option<&Value>, cover_px: u32) -> Option<String> {
    let list = arr.and_then(Value::as_array)?;
    let raw = list
        .iter()
        .max_by_key(|item| item.get("width").and_then(Value::as_u64).unwrap_or(0))
        .and_then(|item| item.get("url"))
        .and_then(Value::as_str)?;
    Some(upgrade_artwork_url(raw, cover_px))
}

pub(crate) fn runs_text(v: &Value) -> Option<String> {
    if let Some(runs) = v.get("runs").and_then(Value::as_array) {
        let mut out = String::new();
        for r in runs {
            if let Some(t) = r.get("text").and_then(Value::as_str) {
                out.push_str(t);
            }
        }
        if !out.is_empty() {
            return Some(out);
        }
    }
    v.get("simpleText")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn looks_like_duration(s: &str) -> bool {
    parse_duration_ms(s).is_some()
}

pub(crate) fn pick_best_artist_match(target: &str, candidates: Vec<ShelfItem>) -> Option<ShelfItem> {
    let norm = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let want = norm(target);
    let mut uc_items: Vec<ShelfItem> = candidates
        .into_iter()
        .filter(|i| i.browse_id.as_deref().is_some_and(|b| b.starts_with("UC")))
        .collect();
    if uc_items.is_empty() {
        return None;
    }
    if !want.is_empty() {
        if let Some(pos) = uc_items.iter().position(|i| norm(&i.title) == want) {
            return Some(uc_items.remove(pos));
        }
        if let Some(pos) = uc_items
            .iter()
            .position(|i| norm(&i.title).starts_with(&want) || want.starts_with(&norm(&i.title)))
        {
            return Some(uc_items.remove(pos));
        }
    }
    uc_items.into_iter().next()
}
