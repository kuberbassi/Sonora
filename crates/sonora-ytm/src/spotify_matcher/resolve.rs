use super::*;

pub fn build_track_identity(sp: &SpotifyTrackItem) -> TrackIdentity {
    let track_id = sp.uri.rsplit(':').next().unwrap_or("").trim().to_string();
    let separated = sp.artist.replace(['\u{3001}', '\u{ff0c}'], ", ");
    let mut artists: Vec<String> = split_artists(&separated)
        .into_iter()
        .map(str::to_string)
        .collect();
    let (feats, _) = extract_feat_segments(&sp.title);
    for (_, credit) in feats {
        for part in split_artists(&credit) {
            if !artists
                .iter()
                .any(|existing| normalize(existing) == normalize(part))
            {
                artists.push(part.to_string());
            }
        }
    }
    let primary_artist = artists.first().cloned().unwrap_or_default();
    let duration = if sp.duration_ms > 0 {
        Some((sp.duration_ms + 500) / 1000)
    } else {
        None
    };
    TrackIdentity {
        track_id,
        title: sp.title.clone(),
        artist: sp.artist.clone(),
        artists,
        primary_artist,
        album: sp.album.clone(),
        duration,
        explicit: if sp.is_explicit { Some(true) } else { None },
        isrc: sp.isrc.clone(),
    }
}

pub(super) fn track_to_candidate(t: &Track, odesli_linked: bool) -> MatchCandidate {
    let artists: Vec<String> = split_artists(&t.artist)
        .into_iter()
        .map(str::to_string)
        .collect();
    let dur_ms = t
        .duration_ms
        .or_else(|| t.duration_text.as_deref().and_then(parse_duration_ms));
    let duration = dur_ms.filter(|&d| d > 0).map(|d| (d + 500) / 1000);
    let result_type = if t.is_video || t.queue_source.as_deref() == Some("video") {
        if t.album_id.is_some() {
            "video"
        } else {
            "generic-video"
        }
    } else {
        "song"
    };
    MatchCandidate {
        video_id: t.id.clone(),
        result_type: result_type.to_string(),
        title: t.title.clone(),
        artists,
        artist: Some(t.artist.clone()).filter(|s| !s.trim().is_empty()),
        uploader: Some(t.artist.clone()).filter(|s| !s.trim().is_empty()),
        album: t.album_name.clone(),
        duration,
        explicit: if t.is_explicit { Some(true) } else { None },
        isrc: None,
        verified: result_type == "song",
        odesli_linked,
    }
}

pub(super) fn format_mm_ss(sec: u64) -> String {
    let mins = sec / 60;
    let rem = sec % 60;
    format!("{mins}:{rem:02}")
}

pub(super) fn finalized_track(
    sp: &SpotifyTrackItem,
    cand: &MatchCandidate,
    existing: Option<&Track>,
) -> Track {
    if let Some(t) = existing {
        let mut cloned = t.clone();
        if (cloned.artist.trim().is_empty() || is_placeholder_artist(&normalize(&cloned.artist)))
            && !sp.artist.trim().is_empty()
        {
            cloned.artist = sp.artist.clone();
            cloned.artist_id = None;
        }
        if cloned.duration_ms.unwrap_or(0) == 0 && sp.duration_ms > 0 {
            cloned.duration_ms = Some(sp.duration_ms);
            cloned.duration_text = Some(format_mm_ss((sp.duration_ms + 500) / 1000));
        }
        return cloned;
    }

    let dur_ms = cand.duration.map(|s| s * 1000).or(if sp.duration_ms > 0 {
        Some(sp.duration_ms)
    } else {
        None
    });
    let dur_text = dur_ms.map(|ms| format_mm_ss((ms + 500) / 1000));
    let artist = if sp.artist.trim().is_empty() {
        cand.artist.clone().unwrap_or_default()
    } else {
        sp.artist.clone()
    };
    let is_video = cand.result_type != "song";
    Track {
        id: cand.video_id.clone(),
        title: sp.title.clone(),
        artist,
        artist_id: None,
        album_name: cand.album.clone().or_else(|| sp.album.clone()),
        album_id: None,
        duration_ms: dur_ms,
        duration_text: dur_text,
        thumbnail_url: Some(format!(
            "https://i.ytimg.com/vi/{}/hqdefault.jpg",
            cand.video_id
        )),
        is_explicit: sp.is_explicit || cand.explicit == Some(true),
        queue_source: Some(if is_video { "video" } else { "song" }.to_string()),
        is_video,
    }
}

pub(super) async fn lookup_odesli_candidates(
    http: &reqwest::Client,
    spotify_track_id: &str,
) -> Vec<MatchCandidate> {
    if spotify_track_id.len() < 10 {
        return Vec::new();
    }
    let sp_url = format!("https://open.spotify.com/track/{spotify_track_id}");
    let Ok(url) = reqwest::Url::parse_with_params(
        "https://api.song.link/v1-alpha.1/links",
        &[("url", sp_url.as_str())],
    ) else {
        return Vec::new();
    };
    let Ok(resp) = http
        .get(url)
        .timeout(Duration::from_secs(4))
        .header("User-Agent", crate::USER_AGENT)
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(payload) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(entities) = payload.get("entitiesByUniqueId").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (platform_key, result_type) in [("youtubeMusic", "song"), ("youtube", "video")] {
        let Some(uid) = payload
            .pointer(&format!("/linksByPlatform/{platform_key}/entityUniqueId"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let Some(entity) = entities.get(uid) else {
            continue;
        };
        let Some(video_id) = entity.get("id").and_then(Value::as_str) else {
            continue;
        };
        if video_id.len() != 11 {
            continue;
        }
        let Some(title) = entity
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
        else {
            continue;
        };
        let artist_name = entity
            .get("artistName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let artists: Vec<String> = match &artist_name {
            Some(a) => split_artists(a).into_iter().map(str::to_string).collect(),
            None => continue,
        };
        out.push(MatchCandidate {
            video_id: video_id.to_string(),
            result_type: result_type.to_string(),
            title,
            artists,
            artist: artist_name.clone(),
            uploader: artist_name,
            album: None,
            duration: None,
            explicit: None,
            isrc: None,
            verified: result_type == "song",
            odesli_linked: true,
        });
    }
    out
}

pub fn pick_best_ytm_spotify_match(
    sp: &SpotifyTrackItem,
    candidates: &[Track],
    exact_length: bool,
) -> Option<Track> {
    let identity = build_track_identity(sp);
    let cand_vec: Vec<MatchCandidate> = candidates
        .iter()
        .map(|t| track_to_candidate(t, false))
        .collect();
    if let Some(best) = confident_match(&identity, &cand_vec, exact_length) {
        let existing = candidates.iter().find(|t| t.id == best.candidate.video_id);
        return Some(finalized_track(sp, &best.candidate, existing));
    }
    let best = corroborated_match(&identity, &cand_vec, exact_length)?;
    let existing = candidates.iter().find(|t| t.id == best.candidate.video_id);
    Some(finalized_track(sp, &best.candidate, existing))
}

pub async fn resolve_spotify_track_on_ytm(
    ytm: &YtmClient,
    sp: &SpotifyTrackItem,
    exact_length: bool,
) -> Option<Track> {
    let identity = build_track_identity(sp);
    let clean_title = clean_search_title(&sp.title);
    if clean_title.trim().is_empty() {
        return None;
    }

    let q_all = if identity.artists.is_empty() {
        clean_title.clone()
    } else {
        format!("{} - {}", identity.artists.join(", "), clean_title)
    };
    let q_title_artist = if identity.primary_artist.is_empty() {
        clean_title.clone()
    } else {
        format!("{clean_title} {}", identity.primary_artist)
    };

    // Stage 1: parallel YTM Songs + Odesli cross-platform verification
    let (odesli_res, ytm_all, ytm_title_artist) = tokio::join!(
        lookup_odesli_candidates(&ytm.http, &identity.track_id),
        ytm.search_songs(&q_all, None),
        async {
            if q_title_artist.eq_ignore_ascii_case(&q_all) {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_title_artist, None).await
            }
        }
    );

    let odesli_ids: HashSet<String> = odesli_res.iter().map(|c| c.video_id.clone()).collect();
    let mut track_by_id: HashMap<String, Track> = HashMap::new();
    let mut pool: Vec<MatchCandidate> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for batch in [
        ytm_all.unwrap_or_default(),
        ytm_title_artist.unwrap_or_default(),
    ] {
        for t in batch {
            let odesli = odesli_ids.contains(&t.id);
            if seen_ids.insert(t.id.clone()) {
                pool.push(track_to_candidate(&t, odesli));
            }
            track_by_id.entry(t.id.clone()).or_insert(t);
        }
    }
    for c in odesli_res {
        if seen_ids.insert(c.video_id.clone()) {
            pool.push(c);
        }
    }

    if let Some(best) = confident_match(&identity, &pool, exact_length) {
        let existing = track_by_id.get(&best.candidate.video_id);
        return Some(finalized_track(sp, &best.candidate, existing));
    }

    // Stage 2: transliterated ASCII, primary artist only, feature-stripped, and YTM Video fallback
    let q_primary = if identity.artists.len() > 1 && !identity.primary_artist.is_empty() {
        format!("{} - {clean_title}", identity.primary_artist)
    } else {
        String::new()
    };
    let ascii_title = transliterate_ascii(&clean_title);
    let ascii_artist = transliterate_ascii(&identity.primary_artist);
    let q_ascii = format!("{ascii_title} {ascii_artist}").trim().to_string();
    let plain_title = feature_agnostic_title(&clean_title);
    let q_plain = if !plain_title.eq_ignore_ascii_case(&clean_title) && !plain_title.is_empty() {
        if identity.primary_artist.is_empty() {
            plain_title
        } else {
            format!("{plain_title} {}", identity.primary_artist)
        }
    } else {
        String::new()
    };

    let (ytm_primary, ytm_ascii, ytm_plain, ytm_videos) = tokio::join!(
        async {
            if q_primary.is_empty() {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_primary, None).await
            }
        },
        async {
            if q_ascii.is_empty() || q_ascii.eq_ignore_ascii_case(&q_title_artist) {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_ascii, None).await
            }
        },
        async {
            if q_plain.is_empty() {
                Ok(Vec::new())
            } else {
                ytm.search_songs(&q_plain, None).await
            }
        },
        ytm.search_tracks_with_params(&q_all, SEARCH_PARAMS_VIDEOS, None)
    );

    for batch in [
        ytm_primary.unwrap_or_default(),
        ytm_ascii.unwrap_or_default(),
        ytm_plain.unwrap_or_default(),
        ytm_videos.unwrap_or_default(),
    ] {
        for t in batch {
            let odesli = odesli_ids.contains(&t.id);
            if seen_ids.insert(t.id.clone()) {
                pool.push(track_to_candidate(&t, odesli));
            }
            track_by_id.entry(t.id.clone()).or_insert(t);
        }
    }

    if let Some(best) = confident_match(&identity, &pool, exact_length) {
        let existing = track_by_id.get(&best.candidate.video_id);
        return Some(finalized_track(sp, &best.candidate, existing));
    }

    // Some releases are indexed only under their album, localized title, or punctuation-free credit.
    let album_query = identity
        .album
        .as_deref()
        .map(|album| format!("{clean_title} {album} {}", identity.primary_artist));
    let normalized_query = format!("{} {}", normalize(&clean_title), identity.primary_artist);
    let mut searched: HashSet<String> = [&q_all, &q_title_artist, &q_primary, &q_ascii, &q_plain]
        .into_iter()
        .filter(|query| !query.is_empty())
        .map(|query| query.to_lowercase())
        .collect();
    let extra_queries: Vec<String> = [
        album_query,
        Some(normalized_query),
        Some(clean_title.clone()),
    ]
    .into_iter()
    .flatten()
    .filter(|query| searched.insert(query.to_lowercase()))
    .collect();
    for query in extra_queries {
        if let Ok(tracks) = ytm.search_songs(&query, None).await {
            for track in tracks {
                if seen_ids.insert(track.id.clone()) {
                    pool.push(track_to_candidate(&track, odesli_ids.contains(&track.id)));
                    track_by_id.insert(track.id.clone(), track);
                }
            }
        }
        if let Some(best) = confident_match(&identity, &pool, exact_length) {
            return Some(finalized_track(
                sp,
                &best.candidate,
                track_by_id.get(&best.candidate.video_id),
            ));
        }
    }

    let base_video_query = format!(
        "{} {}",
        recording_base_title(&sp.title),
        identity.primary_artist
    );
    let album_video_query = identity
        .album
        .as_deref()
        .map(|album| format!("{} {}", album, identity.primary_artist));
    let mut video_queries = HashSet::from([q_all.to_lowercase()]);
    for query in [
        Some(format!("{clean_title} {}", identity.primary_artist)),
        Some(base_video_query),
        album_video_query,
    ]
    .into_iter()
    .flatten()
    .filter(|query| video_queries.insert(query.to_lowercase()))
    {
        if let Ok(tracks) = ytm
            .search_tracks_with_params(&query, SEARCH_PARAMS_VIDEOS, None)
            .await
        {
            for track in tracks {
                if seen_ids.insert(track.id.clone()) {
                    pool.push(track_to_candidate(&track, odesli_ids.contains(&track.id)));
                    track_by_id.insert(track.id.clone(), track);
                }
            }
        }
        if let Some(best) = confident_match(&identity, &pool, exact_length) {
            return Some(finalized_track(
                sp,
                &best.candidate,
                track_by_id.get(&best.candidate.video_id),
            ));
        }
    }

    // Search the release itself when a soundtrack or alternate edition is absent from song search.
    if let Some(album) = identity
        .album
        .as_deref()
        .filter(|album| !album.trim().is_empty())
    {
        let album_query = format!("{album} {}", identity.primary_artist);
        if let Ok(releases) = ytm
            .search_shelf(&album_query, "EgWKAQIYAWoMEAMQBBAJEAoQBRAV", None)
            .await
        {
            for release in releases
                .into_iter()
                .filter(|release| text_similarity(album, &release.title) >= 0.93)
                .take(2)
            {
                if let Some(browse_id) = release.browse_id.as_deref() {
                    if let Ok(page) = ytm
                        .browse_with_params(browse_id, release.params.as_deref(), None)
                        .await
                    {
                        for track in page.tracks {
                            if seen_ids.insert(track.id.clone()) {
                                pool.push(track_to_candidate(
                                    &track,
                                    odesli_ids.contains(&track.id),
                                ));
                                track_by_id.insert(track.id.clone(), track);
                            }
                        }
                    }
                }
            }
        }
        if let Some(best) = confident_match(&identity, &pool, exact_length) {
            return Some(finalized_track(
                sp,
                &best.candidate,
                track_by_id.get(&best.candidate.video_id),
            ));
        }
    }

    let best = corroborated_match(&identity, &pool, exact_length)?;
    let existing = track_by_id.get(&best.candidate.video_id);
    Some(finalized_track(sp, &best.candidate, existing))
}

