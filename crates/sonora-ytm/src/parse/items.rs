use super::*;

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

pub(super) fn first_browse_id_in(node: &Value) -> Option<String> {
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

pub(super) fn first_lockup_thumbnail(node: &Value, cover_px: u32) -> Option<String> {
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

pub(super) fn parse_two_row_item(item: &Value, cover_px: u32) -> Option<ShelfItem> {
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

pub(super) fn parse_responsive_browse_item(row: &Value, cover_px: u32) -> Option<ShelfItem> {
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

pub(super) fn extract_music_video_type(node: &Value) -> Option<&str> {
    node.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .or_else(|| node.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .or_else(|| node.pointer("/onTap/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType"))
        .and_then(Value::as_str)
}

pub(super) fn music_video_type_is_video(mvt: Option<&str>, album_id: Option<&str>) -> bool {
    if album_id.is_some() {
        return false;
    }
    matches!(
        mvt,
        Some("MUSIC_VIDEO_TYPE_OMV" | "MUSIC_VIDEO_TYPE_UGC" | "MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_FOR_MUSIC")
    )
}

pub(super) fn dedup_trailing_parens(raw: &str) -> String {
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

pub(super) fn has_explicit_badge(badges: Option<&Value>) -> bool {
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

pub(super) fn extract_duration_from_row(row: &Value, cols: &[Value]) -> Option<String> {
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

pub(super) fn extract_duration_from_runs(runs: Option<&Value>) -> Option<String> {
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

pub(super) fn is_metadata_noise_segment(s: &str) -> bool {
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

pub(super) fn extract_credits(text_obj: &Value) -> (String, Option<String>, Option<String>, Option<String>) {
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

pub(super) fn extract_best_thumbnail(arr: Option<&Value>, cover_px: u32) -> Option<String> {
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
