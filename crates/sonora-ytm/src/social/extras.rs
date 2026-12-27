use super::*;

impl YtmClient {
    /// Smart Spotify collection reader: resolves `spotify.link` short links, handles both playlists & albums,
    /// prefers authenticated Pathfinder when `sp_dc` is connected (avoiding `/embed/` 504 on personalized mixes),
    /// and retries transient gateway timeouts cleanly on embed fallback.
    pub async fn fetch_spotify_playlist_smart(
        &self,
        url_or_id: &str,
        sp_dc: Option<&str>,
    ) -> YtmResult<SpotifyPlaylist> {
        let trimmed = url_or_id.trim();
        if trimmed.eq_ignore_ascii_case("liked") {
            let dc = sp_dc.filter(|s| !s.trim().is_empty()).ok_or_else(|| {
                YtmError::Parse("Connect your Spotify account to sync Liked Songs.".into())
            })?;
            return self.fetch_spotify_pathfinder_playlist(dc, "liked").await;
        }

        let resolved_ref = if let Some(parsed) = parse_spotify_link(trimmed) {
            parsed
        } else if trimmed.contains("spotify.link") || trimmed.contains("spotify.app.link") {
            self.resolve_spotify_short_link(trimmed)
                .await
                .ok_or_else(|| YtmError::InvalidSpotifyUrl(url_or_id.to_string()))?
        } else {
            return Err(YtmError::InvalidSpotifyUrl(url_or_id.to_string()));
        };

        if resolved_ref.kind == SpotifyLinkKind::Playlist {
            let mut signed_error = None;
            if let Some(dc) = sp_dc.filter(|s| !s.trim().is_empty()) {
                match self.fetch_spotify_pathfinder_playlist(dc, &resolved_ref.id).await {
                    Ok(playlist) => return Ok(playlist),
                    Err(error) => signed_error = Some(error),
                }
            }
            if let Some(playlist) = self.fetch_spotify_anonymous_playlist(&resolved_ref.id).await { return Ok(playlist); }
            if let Some(error) = signed_error { return Err(error); }
            return Err(YtmError::Parse("Connect Spotify to sync the complete playlist. The public preview may stop at 100 songs.".into()));
        }

        let kind_str = match resolved_ref.kind {
            SpotifyLinkKind::Playlist => "playlist",
            SpotifyLinkKind::Album => "album",
            SpotifyLinkKind::Track => "track",
        };
        let mut pl = self
            .fetch_spotify_embed_with_retry(kind_str, &resolved_ref.id)
            .await?;
        if pl.id.is_empty() {
            pl.id = resolved_ref.id;
        }
        Ok(pl)
    }

    async fn fetch_spotify_anonymous_playlist(&self, playlist_id: &str) -> Option<SpotifyPlaylist> {
        let bundle = self.read_web_player_bundle(false).await;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let code = spotify_totp(&bundle.totp_codes, now_ms);
        let token_url = url::Url::parse_with_params(
            &format!("{SPOTIFY_WEB}/api/token"),
            &[
                ("reason", "init"),
                ("productType", "web-player"),
                ("totp", code.as_str()),
                ("totpServer", code.as_str()),
                ("totpVer", &bundle.totp_ver.to_string()),
            ],
        )
        .ok()?;
        let resp = self
            .http
            .get(token_url)
            .timeout(Duration::from_secs(8))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .header("Accept", "application/json")
            .header("Referer", format!("{SPOTIFY_WEB}/"))
            .send()
            .await
            .ok()?;
        let body: Value = resp.json().await.ok()?;
        let access_token = body.get("accessToken").and_then(Value::as_str)?;
        let client_token = match body.get("clientId").and_then(Value::as_str) {
            Some(cid) => self.fetch_spotify_client_token(&bundle.client_version, cid).await,
            None => None,
        };
        let sha = bundle.hashes.get("fetchPlaylist")?.clone();

        let mut all_tracks = Vec::new();
        let mut offset = 0usize;
        let mut title = "Spotify Playlist".to_string();
        let mut cover_url = None;
        let mut owner_name = None;
        let mut revision_id = None;
        let mut expected_total = 0usize;
        let mut complete = false;

        while offset < MAX_PLAYLIST_TRACKS {
            let payload = json!({
                "variables": {
                    "uri": format!("spotify:playlist:{playlist_id}"),
                    "offset": offset,
                    "limit": 100,
                    "enableWatchFeedEntrypoint": false
                },
                "operationName": "fetchPlaylist",
                "extensions": {
                    "persistedQuery": {
                        "version": 1,
                        "sha256Hash": sha
                    }
                }
            });
            let mut req = self
                .http
                .post(SPOTIFY_PATHFINDER)
                .timeout(Duration::from_secs(12))
                .header("Authorization", format!("Bearer {access_token}"))
                .header("Accept", "application/json")
                .header("Content-Type", "application/json;charset=UTF-8")
                .header("App-Platform", "WebPlayer")
                .header("Origin", SPOTIFY_WEB)
                .header("Referer", format!("{SPOTIFY_WEB}/"))
                .header("User-Agent", SPOTIFY_USER_AGENT)
                .body(payload.to_string());
            if let Some(ref ct) = client_token {
                req = req.header("Client-Token", ct);
            }
            let Ok(r) = req.send().await else { break };
            if !r.status().is_success() {
                break;
            }
            let Ok(root) = r.json::<Value>().await else { break };
            let Some(pl) = root.pointer("/data/playlistV2") else { break };
            if offset == 0 {
                if let Some(n) = pl.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    title = n.to_string();
                }
                cover_url = largest_spotify_image(pl.pointer("/images/items/0/sources"));
                owner_name = pl
                    .pointer("/ownerV2/data/name")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                revision_id = pl
                    .get("revisionId")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
            }
            let content = pl.get("content");
            let total = content
                .and_then(|c| c.get("totalCount"))
                .or_else(|| content.and_then(|c| c.pointer("/pagingInfo/totalCount")))
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            if total > expected_total {
                expected_total = total;
            }
            let Some(arr) = content.and_then(|c| c.get("items")).and_then(Value::as_array) else {
                break;
            };
            let raw_len = arr.len();
            if raw_len == 0 {
                complete = offset >= expected_total;
                break;
            }
            for entry in arr {
                let Some(data) = entry
                    .pointer("/itemV2/data")
                    .or_else(|| entry.pointer("/item/data"))
                else {
                    continue;
                };
                if let Some(track) = parse_pathfinder_track(data, data.get("uri")) {
                    all_tracks.push(track);
                }
            }
            offset += raw_len;
            if expected_total > 0 {
                if offset == expected_total && offset != 100 && offset != 99 {
                    complete = true;
                    break;
                }
            }
        }

        (complete && offset >= expected_total).then_some(SpotifyPlaylist {
            id: playlist_id.to_string(),
            title,
            cover_url,
            tracks: all_tracks,
            source_count: Some(offset),
            owner_name,
            folder_name: None,
            revision_id,
            is_owned: false,
        })
    }

    async fn resolve_spotify_short_link(&self, short_url: &str) -> Option<SpotifyLinkRef> {
        let resp = self
            .http
            .get(short_url)
            .timeout(Duration::from_secs(8))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .send()
            .await
            .ok()?;
        let final_url = resp.url().to_string();
        if let Some(parsed) = parse_spotify_link(&final_url) {
            return Some(parsed);
        }
        let body = resp.text().await.unwrap_or_default();
        parse_spotify_link(&body)
    }

    async fn fetch_spotify_embed_with_retry(
        &self,
        kind: &str,
        id: &str,
    ) -> YtmResult<SpotifyPlaylist> {
        let embed_url = format!("{SPOTIFY_WEB}/embed/{kind}/{id}");
        for attempt in 0..3u32 {
            let resp = self
                .http
                .get(&embed_url)
                .timeout(Duration::from_secs(12))
                .header("Accept", "text/html,application/xhtml+xml")
                .header("User-Agent", SPOTIFY_USER_AGENT)
                .send()
                .await;
            match resp {
                Ok(r) => {
                    let status = r.status().as_u16();
                    if status == 404 {
                        return Err(YtmError::Parse(
                            "Spotify doesn't have this playlist or it is private. Connect Spotify to sync private playlists and mixes.".into(),
                        ));
                    }
                    if (status == 429 || (500..=504).contains(&status)) && attempt < 2 {
                        tokio::time::sleep(Duration::from_millis(600 * (attempt as u64 + 1))).await;
                        continue;
                    }
                    if !(200..300).contains(&status) {
                        return Err(YtmError::Parse(format!(
                            "Spotify embed timed out or returned HTTP {status}. Connect your Spotify account to sync reliably."
                        )));
                    }
                    let html = r.text().await?;
                    return parse_spotify_embed_html(&html);
                }
                Err(_) if attempt < 2 => {
                    tokio::time::sleep(Duration::from_millis(600 * (attempt as u64 + 1))).await;
                    continue;
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(YtmError::Parse("Spotify could not be reached.".into()))
    }

    pub async fn fetch_spotify_user_playlists(&self, sp_dc: &str) -> YtmResult<Vec<SpotifyPlaylist>> {
        let index = self.fetch_spotify_library_index(sp_dc).await?;
        let mut playlists = Vec::new();
        for entry in index {
            let mut pl = match self
                .fetch_spotify_pathfinder_playlist(sp_dc, &entry.id)
                .await
            {
                Ok(p) if !p.tracks.is_empty() => p,
                _ => SpotifyPlaylist {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    cover_url: entry.cover_url.clone(),
                    tracks: Vec::new(),
                    source_count: None,
                    owner_name: entry.owner_name.clone(),
                    folder_name: entry.folder_name.clone(),
                    revision_id: None,
                    is_owned: entry.is_owned,
                },
            };
            pl.title = entry.title;
            if pl.cover_url.is_none() {
                pl.cover_url = entry.cover_url;
            }
            pl.folder_name = entry.folder_name;
            pl.owner_name = pl.owner_name.or(entry.owner_name);
            pl.is_owned = entry.is_owned;
            playlists.push(pl);
        }
        Ok(playlists)
    }

    /// Fetches personal Spotify mixes ("Made For You": Daily Mixes, Discover Weekly, Release Radar, On Repeat).
    pub async fn fetch_spotify_personal_mixes(&self, sp_dc: &str) -> YtmResult<Vec<SpotifyMix>> {
        let vars = json!({
            "homeEndUserIntegration": "INTEGRATION_WEB_PLAYER",
            "timeZone": "Asia/Kolkata",
            "sp_t": "",
            "facet": "",
            "sectionItemsLimit": 20,
            "includeHomeChapterVideoCards": false,
            "includeEpisodeContentRatingsV2": false
        });
        let root = self.spotify_pathfinder(sp_dc, "home", vars).await?;
        let mut mixes = Vec::new();
        let personal_formats = [
            "daily-mix",
            "discover-weekly",
            "release-radar",
            "on-repeat",
            "repeat-rewind",
            "daylist",
            "artist-mix-reader",
            "topic-mix",
        ];

        if let Some(sections) = root
            .pointer("/data/home/sectionContainer/sections/items")
            .and_then(Value::as_array)
        {
            for sec in sections {
                let Some(items) = sec.pointer("/sectionItems/items").and_then(Value::as_array)
                else {
                    continue;
                };
                for item in items {
                    let Some(data) = item.pointer("/content/data") else {
                        continue;
                    };
                    if data.get("__typename").and_then(Value::as_str) != Some("Playlist") {
                        continue;
                    }
                    let fmt = data.get("format").and_then(Value::as_str).unwrap_or("");
                    if !personal_formats.contains(&fmt) {
                        continue;
                    }
                    let uri = data
                        .get("uri")
                        .or_else(|| item.get("uri"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !uri.starts_with("spotify:playlist:") {
                        continue;
                    }
                    let id = uri.rsplit(':').next().unwrap_or("").to_string();
                    let title = data
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Spotify Mix")
                        .to_string();
                    let raw_desc = data
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let description = strip_html_tags(raw_desc);
                    let cover_url = largest_spotify_image(data.pointer("/images/items/0/sources"));
                    if !mixes.iter().any(|m: &SpotifyMix| m.id == id) {
                        mixes.push(SpotifyMix {
                            id,
                            title,
                            description,
                            cover_url,
                        });
                    }
                }
            }
        }
        Ok(mixes)
    }

    pub(super) async fn fetch_spotify_liked_tracks(&self, sp_dc: &str) -> YtmResult<(Vec<SpotifyTrackItem>, usize)> {
        let mut out = Vec::new();
        let mut offset = 0usize;
        let mut expected_total = 0usize;
        let mut complete = false;
        let mut request_error = None;
        while offset < MAX_PLAYLIST_TRACKS {
            let mut root_opt = None;
            for attempt in 0..3u32 {
                match self
                    .spotify_pathfinder(
                        sp_dc,
                        "fetchLibraryTracks",
                        json!({ "offset": offset, "limit": 100 }),
                    )
                    .await
                {
                    Ok(v) => {
                        root_opt = Some(v);
                        break;
                    }
                    Err(_) if attempt < 2 => {
                        tokio::time::sleep(Duration::from_millis(350 * (attempt as u64 + 1))).await;
                    }
                    Err(error) => { request_error = Some(error); break; },
                }
            }
            let Some(root) = root_opt else {
                break;
            };
            let total_count = root
                .pointer("/data/me/library/tracks/totalCount")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            if total_count > expected_total {
                expected_total = total_count;
            }
            let Some(items) = root
                .pointer("/data/me/library/tracks/items")
                .and_then(Value::as_array)
            else {
                break;
            };
            let raw_len = items.len();
            for entry in items {
                let Some(wrapper) = entry.get("track") else {
                    continue;
                };
                let Some(data) = wrapper.get("data") else {
                    continue;
                };
                if let Some(track) = parse_pathfinder_track(data, wrapper.get("_uri")) {
                    out.push(track);
                }
            }
            offset += raw_len;
            if raw_len == 0 || (expected_total > 0 && offset == expected_total && offset != 99 && offset != 100) {
                complete = offset >= expected_total;
                break;
            }
        }

        if (!complete || offset > out.len()) && offset < MAX_PLAYLIST_TRACKS
        {
            if let Ok(session) = self.open_spotify_session(sp_dc).await {
                let mut web_tracks = Vec::new();
                let mut web_count = 0usize;
                let mut web_total = 0usize;
                let mut web_complete = false;
                let mut next_url =
                    Some("https://api.spotify.com/v1/me/tracks?offset=0&limit=50".to_string());
                while let Some(url) = next_url.take() {
                    if web_count >= MAX_PLAYLIST_TRACKS {
                        break;
                    }
                    let Ok(resp) = self
                        .http
                        .get(&url)
                        .timeout(Duration::from_secs(12))
                        .header("Authorization", format!("Bearer {}", session.access_token))
                        .header("User-Agent", SPOTIFY_USER_AGENT)
                        .send()
                        .await
                    else {
                        break;
                    };
                    if !resp.status().is_success() {
                        break;
                    }
                    let Ok(page) = resp.json::<Value>().await else {
                        break;
                    };
                    let Some(items) = page.get("items").and_then(Value::as_array) else {
                        break;
                    };
                    web_count += items.len();
                    web_total = web_total.max(page.get("total").and_then(Value::as_u64).unwrap_or(0) as usize);
                    for entry in items {
                        if let Some(track) = entry.get("track").and_then(parse_web_api_track) {
                            web_tracks.push(track);
                        }
                    }
                    next_url = page
                        .get("next")
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                    web_complete = next_url.is_none() && web_count >= web_total;
                }
                if web_complete && web_count >= offset.max(expected_total) && web_tracks.len() >= out.len() {
                    out = web_tracks;
                    offset = web_count;
                    complete = true;
                }
            }
        }
        if !complete {
            return Err(request_error.unwrap_or_else(|| YtmError::Parse(format!("Spotify Liked Songs read incomplete ({offset} of {} items). Existing songs were kept.", expected_total.max(offset + 1)))));
        }
        Ok((out, offset))
    }

    /// Concurrently matches Spotify tracks onto YouTube Music using SaveWave's multi-stage
    /// transliteration, token/Levenshtein scoring, Odesli verification, and video fallback.
    pub async fn match_spotify_tracks_concurrent(
        self: &Arc<Self>,
        items: &[SpotifyTrackItem],
        cached: &HashMap<String, Track>,
        exact_length: bool,
    ) -> (Vec<Track>, Vec<(String, Track)>, Vec<usize>) {
        let sem = Arc::new(Semaphore::new(6));
        let mut set = tokio::task::JoinSet::new();

        for (idx, item) in items.iter().enumerate() {
            if !item.uri.is_empty() {
                if let Some(hit) = cached.get(&item.uri) {
                    if crate::spotify_matcher::pick_best_ytm_spotify_match(
                        item,
                        std::slice::from_ref(hit),
                        exact_length,
                    )
                    .is_some()
                    {
                        let mut cloned = hit.clone();
                        if cloned.artist.is_empty() && !item.artist.is_empty() {
                            cloned.artist = item.artist.clone();
                        }
                        let uri = item.uri.clone();
                        set.spawn(async move { (idx, uri, Some(cloned), false) });
                        continue;
                    }
                }
            }
            let ytm = Arc::clone(self);
            let permit_sem = Arc::clone(&sem);
            let sp = item.clone();
            set.spawn(async move {
                let Ok(_permit) = permit_sem.acquire().await else {
                    return (idx, sp.uri, None, false);
                };
                let picked =
                    crate::spotify_matcher::resolve_spotify_track_on_ytm(&ytm, &sp, exact_length)
                        .await;
                let uri = sp.uri.clone();
                (idx, uri, picked, true)
            });
        }

        let mut ordered: Vec<(usize, String, Option<Track>, bool)> = Vec::with_capacity(items.len());
        while let Some(res) = set.join_next().await {
            if let Ok(entry) = res {
                ordered.push(entry);
            }
        }
        ordered.sort_by_key(|e| e.0);

        let mut matched = Vec::new();
        let mut newly_cached = Vec::new();
        let mut successful = HashSet::new();

        for (index, uri, maybe_track, was_fresh) in ordered {
            match maybe_track {
                Some(t) => {
                    if was_fresh && uri.starts_with("spotify:track:") {
                        newly_cached.push((uri, t.clone()));
                    }
                    matched.push(t);
                    successful.insert(index);
                }
                None => {}
            }
        }

        // A failed worker still represents an unmatched source row.
        let unmatched = (0..items.len()).filter(|index| !successful.contains(index)).collect();
        (matched, newly_cached, unmatched)
    }

    pub async fn spotify_find_track(
        &self,
        sp_dc: &str,
        title: &str,
        artist: &str,
        duration_ms: u64,
    ) -> Option<SpotifyTrackItem> {
        let primary = primary_artist(artist);
        let term = format!("{} {}", strip_all_parens(title), primary).trim().to_string();
        if term.is_empty() {
            return None;
        }
        let root = self
            .spotify_pathfinder(
                sp_dc,
                "searchTracks",
                json!({
                    "searchTerm": term,
                    "offset": 0,
                    "limit": 10,
                    "numberOfTopResults": 5,
                    "includeAudiobooks": false,
                    "includePreReleases": false,
                    "includeAuthors": false
                }),
            )
            .await
            .ok()?;
        let items = root
            .pointer("/data/searchV2/tracksV2/items")
            .and_then(Value::as_array)?;
        let want_t = clean_title_key(title);
        let want_a = normalize_alnum(&primary);
        let mut candidates = Vec::new();
        for entry in items {
            let Some(data) = entry.pointer("/item/data") else {
                continue;
            };
            let Some(hit) = parse_pathfinder_track(data, data.get("uri")) else {
                continue;
            };
            let ct = clean_title_key(&hit.title);
            let ca = normalize_alnum(&hit.artist);
            let artist_ok =
                want_a.is_empty() || ca.contains(&want_a) || want_a.contains(&ca);
            let dur_ok = duration_ms == 0
                || hit.duration_ms == 0
                || hit.duration_ms.abs_diff(duration_ms) <= 3_500;
            if ct == want_t && artist_ok && dur_ok {
                candidates.push(hit);
            }
        }
        candidates.into_iter().next()
    }

    /// Syncs a like/unlike on YouTube Music over to the user's Spotify Liked Songs (`SpotifyLikes.kt` port).
    pub async fn sync_spotify_like(
        &self,
        sp_dc: &str,
        track: &Track,
        liked: bool,
    ) -> YtmResult<()> {
        let dur_ms = track
            .duration_ms
            .or_else(|| track.duration_text.as_deref().and_then(sonora_model::parse_duration_ms))
            .unwrap_or(0);
        let Some(hit) = self
            .spotify_find_track(sp_dc, &track.title, &track.artist, dur_ms)
            .await
        else {
            return Ok(());
        };
        let op = if liked {
            "addToLibrary"
        } else {
            "removeFromLibrary"
        };
        let vars = if liked {
            json!({ "libraryItemUris": [hit.uri], "interactionId": Value::Null })
        } else {
            json!({ "libraryItemUris": [hit.uri] })
        };
        let _ = self.spotify_pathfinder(sp_dc, op, vars).await?;
        Ok(())
    }

    /// Generates Spotify song radio picks (`spclient.wg.spotify.com/inspiredby-mix/v2/seed_to_playlist/{uri}`
    /// when connected, or ListenBrainz + `open.spotify.com/track/{id}` `internalLinkRecommender` when offline/unlinked).
    pub async fn spotify_song_radio(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_ms: u64,
        sp_dc: Option<&str>,
    ) -> Vec<SpotifyTrackItem> {
        let key = format!(
            "{}|{}|{}|{}",
            clean_title_key(title),
            normalize_alnum(&primary_artist(artist)),
            album.map(normalize_alnum).unwrap_or_default(),
            duration_ms / 1000
        );
        if let Ok(guard) = self.spotify_radio_cache.lock() {
            if let Some((at, list)) = guard.get(&key) {
                if at.elapsed() < Duration::from_secs(MIX_TTL_SECS) {
                    return list.clone();
                }
            }
        }

        let mut picks: Vec<SpotifyTrackItem> = Vec::new();

        if let Some(dc) = sp_dc.filter(|s| !s.trim().is_empty()) {
            if let Some(seed) = self
                .spotify_find_track(dc, title, artist, duration_ms)
                .await
            {
                if let Ok(sess) = self.open_spotify_session(dc).await {
                    let radio_url = format!(
                        "{SPOTIFY_SPCLIENT}/inspiredby-mix/v2/seed_to_playlist/{}?response-format=json",
                        seed.uri
                    );
                    let mut req = self
                        .http
                        .get(&radio_url)
                        .timeout(Duration::from_secs(8))
                        .header("Authorization", format!("Bearer {}", sess.access_token))
                        .header("Accept", "application/json")
                        .header("App-Platform", "WebPlayer")
                        .header("Origin", SPOTIFY_WEB)
                        .header("Referer", format!("{SPOTIFY_WEB}/"))
                        .header("User-Agent", SPOTIFY_USER_AGENT);
                    if let Some(ref ct) = sess.client_token {
                        req = req.header("Client-Token", ct);
                    }
                    if let Ok(resp) = req.send().await {
                        if resp.status().is_success() {
                            if let Ok(root) = resp.json::<Value>().await {
                                if let Some(pid) = root
                                    .get("mediaItems")
                                    .and_then(Value::as_array)
                                    .and_then(|arr| {
                                        arr.iter().find_map(|i| {
                                            i.get("uri")
                                                .and_then(Value::as_str)
                                                .and_then(|u| u.strip_prefix("spotify:playlist:"))
                                        })
                                    })
                                {
                                    if let Ok(pl) =
                                        self.fetch_spotify_pathfinder_playlist(dc, pid).await
                                    {
                                        picks = pl
                                            .tracks
                                            .into_iter()
                                            .filter(|t| t.uri != seed.uri)
                                            .collect();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if picks.is_empty() {
            if let Some(sp_id) = self.lookup_listenbrainz_spotify_id(title, &primary_artist(artist), album).await {
                picks = self.fetch_spotify_public_track_recs(&sp_id).await;
            }
        }

        if !picks.is_empty() {
            if let Ok(mut guard) = self.spotify_radio_cache.lock() {
                if guard.len() >= 128 {
                    guard.clear();
                }
                guard.insert(key, (Instant::now(), picks.clone()));
            }
        }
        picks
    }

    async fn lookup_listenbrainz_spotify_id(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
    ) -> Option<String> {
        let mut queries = Vec::new();
        if let Some(al) = album.filter(|s| !s.trim().is_empty()) {
            queries.push(json!({ "artist_name": artist, "release_name": al, "track_name": title }));
        }
        queries.push(json!({ "artist_name": artist, "release_name": "", "track_name": title }));
        let bare = strip_all_parens(title);
        if !bare.is_empty() && bare != title.trim() {
            queries.push(json!({ "artist_name": artist, "release_name": "", "track_name": bare }));
        }
        let resp = self
            .http
            .post("https://labs.api.listenbrainz.org/spotify-id-from-metadata/json")
            .timeout(Duration::from_secs(6))
            .json(&queries)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let arr: Value = resp.json().await.ok()?;
        for item in arr.as_array()? {
            if let Some(ids) = item.get("spotify_track_ids").and_then(Value::as_array) {
                for id in ids {
                    if let Some(s) = id.as_str() {
                        if s.len() == 22 && s.chars().all(|c| c.is_ascii_alphanumeric()) {
                            return Some(s.to_string());
                        }
                    }
                }
            }
        }
        None
    }

    async fn fetch_spotify_public_track_recs(&self, track_id: &str) -> Vec<SpotifyTrackItem> {
        let url = format!("{SPOTIFY_WEB}/track/{track_id}");
        let Ok(resp) = self
            .http
            .get(&url)
            .timeout(Duration::from_secs(7))
            .header("User-Agent", SPOTIFY_USER_AGENT)
            .send()
            .await
        else {
            return Vec::new();
        };
        if !resp.status().is_success() {
            return Vec::new();
        }
        let Ok(html) = resp.text().await else {
            return Vec::new();
        };
        parse_public_track_initial_state(&html)
    }

}

pub(crate) fn parse_spotify_link(input: &str) -> Option<SpotifyLinkRef> {
    let trimmed = input.trim();
    for (prefix, kind) in [
        ("spotify:playlist:", SpotifyLinkKind::Playlist),
        ("spotify:album:", SpotifyLinkKind::Album),
        ("spotify:track:", SpotifyLinkKind::Track),
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let id = rest.split([':', '?', '#']).next()?.trim();
            if !id.is_empty() {
                return Some(SpotifyLinkRef {
                    kind,
                    id: id.to_string(),
                });
            }
        }
    }
    if let Ok(parsed) = url::Url::parse(trimmed) {
        let host = parsed.host_str().unwrap_or("").to_lowercase();
        if host == "spotify.com" || host.ends_with(".spotify.com") {
            let segs: Vec<&str> = parsed.path_segments()?.collect();
            for i in 0..segs.len().saturating_sub(1) {
                let kind = match segs[i] {
                    "playlist" => Some(SpotifyLinkKind::Playlist),
                    "album" => Some(SpotifyLinkKind::Album),
                    "track" => Some(SpotifyLinkKind::Track),
                    _ => None,
                };
                if let Some(k) = kind {
                    let id = segs[i + 1].trim();
                    if !id.is_empty() {
                        return Some(SpotifyLinkRef {
                            kind: k,
                            id: id.to_string(),
                        });
                    }
                }
            }
        }
    }
    if trimmed.len() == 22 && trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(SpotifyLinkRef {
            kind: SpotifyLinkKind::Playlist,
            id: trimmed.to_string(),
        });
    }
    None
}

pub(crate) fn parse_library_v3_page(
    root: &Value,
    folder_label: Option<&str>,
    me_id: Option<&str>,
    me_name: Option<&str>,
) -> (Vec<SpotifyLibraryEntry>, Vec<(String, String)>, usize, usize) {
    let mut playlists = Vec::new();
    let mut folders = Vec::new();
    let Some(lib) = root.pointer("/data/me/libraryV3") else {
        return (playlists, folders, 0, 0);
    };
    let total_count = lib
        .get("totalCount")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let Some(items) = lib.get("items").and_then(Value::as_array) else {
        return (playlists, folders, 0, total_count);
    };
    let raw_len = items.len();

    for entry in items {
        let Some(wrapper) = entry.get("item") else {
            continue;
        };
        let typename = wrapper
            .get("__typename")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        let uri = wrapper
            .get("_uri")
            .or_else(|| entry.get("uri"))
            .and_then(Value::as_str)
            .unwrap_or("");

        if typename.contains("folder") || uri.contains(":folder:") {
            let fname = wrapper
                .pointer("/data/name")
                .or_else(|| wrapper.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("Folder")
                .trim()
                .to_string();
            if !uri.is_empty() && !fname.is_empty() {
                folders.push((uri.to_string(), fname));
            }
            continue;
        }

        if !typename.contains("playlist") {
            continue;
        }
        let Some(data) = wrapper.get("data") else {
            continue;
        };
        if data.get("__typename").and_then(Value::as_str) != Some("Playlist") {
            continue;
        }
        let id = uri.rsplit(':').next().unwrap_or("").trim().to_string();
        if id.is_empty() {
            continue;
        }
        let title = data
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Spotify Playlist")
            .trim()
            .to_string();
        let owner_name = data
            .pointer("/ownerV2/data/name")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let owner_uri = data
            .pointer("/ownerV2/data/uri")
            .or_else(|| data.pointer("/ownerV2/data/username"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let is_owned = me_id.is_some_and(|m| !m.is_empty() && owner_uri.contains(m))
            || me_name.is_some_and(|n| {
                !n.is_empty()
                    && owner_name
                        .as_deref()
                        .is_some_and(|o| o.eq_ignore_ascii_case(n))
            });
        let cover_url = largest_spotify_image(data.pointer("/images/items/0/sources"));

        playlists.push(SpotifyLibraryEntry {
            id,
            title,
            cover_url,
            owner_name,
            folder_name: folder_label.map(ToString::to_string),
            is_owned,
        });
    }

    (playlists, folders, raw_len, total_count)
}

pub(crate) fn parse_public_track_initial_state(html: &str) -> Vec<SpotifyTrackItem> {
    let marker = "id=\"initialState\"";
    let Some(idx) = html.find(marker) else {
        return Vec::new();
    };
    let Some(start) = html[idx..].find('>').map(|o| idx + o + 1) else {
        return Vec::new();
    };
    let Some(end) = html[start..].find("</script>").map(|o| start + o) else {
        return Vec::new();
    };
    let raw = html[start..end].trim();
    let json_text = if raw.starts_with('{') {
        raw.to_string()
    } else {
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw) else {
            return Vec::new();
        };
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let Ok(state) = serde_json::from_str::<Value>(&json_text) else {
        return Vec::new();
    };
    let Some(arr) = state
        .pointer("/internalLinkRecommender/tracks/data")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in arr {
        let Some(id) = entry.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(title) = entry.get("name").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        let artist = entry
            .pointer("/artists/items")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.pointer("/profile/name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        out.push(SpotifyTrackItem {
            title: title.to_string(),
            artist,
            album: None,
            isrc: None,
            duration_ms: 0,
            uri: format!("spotify:track:{id}"),
            is_explicit: false,
        });
    }
    out
}
