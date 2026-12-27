use super::*;

impl SonoraCore {
    pub fn list_local_library(&self) -> CoreResult<LocalLibraryBundle> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(LocalLibraryBundle {
            folders: db.list_local_folders()?,
            tracks: db.list_local_tracks()?,
        })
    }

    pub async fn add_local_folder(&self, raw_path: &str) -> CoreResult<LocalLibraryBundle> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("Folder path is empty".into()));
        }
        let dir = PathBuf::from(trimmed);
        if !dir.is_dir() {
            return Err(CoreError::InvalidInput(
                "Selected path is not an accessible folder".into(),
            ));
        }
        let canonical = std::fs::canonicalize(&dir)
            .unwrap_or(dir)
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string();

        {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.add_local_folder(&canonical, now_ms())?;
        }

        let scan_path = PathBuf::from(&canonical);
        let entries = tokio::task::spawn_blocking(move || scan_local_folder(&scan_path))
            .await
            .map_err(|e| CoreError::InvalidInput(e.to_string()))?;

        {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.replace_local_tracks_for_folder(&canonical, &entries, now_ms())?;
        }
        self.list_local_library()
    }

    pub fn remove_local_folder(&self, path: &str) -> CoreResult<LocalLibraryBundle> {
        {
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.remove_local_folder(path)?;
        }
        self.list_local_library()
    }

    pub async fn scan_local_folders(&self) -> CoreResult<LocalLibraryBundle> {
        let folders = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.list_local_folders()?
        };
        for folder in folders {
            let scan_path = PathBuf::from(&folder.path);
            let entries = tokio::task::spawn_blocking(move || scan_local_folder(&scan_path))
                .await
                .map_err(|e| CoreError::InvalidInput(e.to_string()))?;
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.replace_local_tracks_for_folder(&folder.path, &entries, now_ms())?;
        }
        self.list_local_library()
    }

    // ---- Library Proxies -----------------------------------------------------------------

    pub fn set_liked(&self, track: &Track, liked: bool) -> CoreResult<()> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.set_liked(track, liked, now_ms())?;
        Ok(())
    }

    pub fn record_play_entry(
        &self,
        track: &Track,
        played_at_ms: Option<i64>,
        heard_ms: Option<i64>,
    ) -> CoreResult<()> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let ts = played_at_ms.filter(|&v| v > 0).unwrap_or_else(now_ms);
        db.record_play(track, ts, heard_ms)?;
        Ok(())
    }

    pub fn migrate_android_history(&self, entries: &[PlayEntry]) -> CoreResult<bool> {
        if entries.len() > 10_000 || entries.iter().any(|entry| entry.track.id.trim().is_empty() || entry.played_at_ms <= 0) {
            return Err(CoreError::InvalidInput("Invalid Android history migration".into()));
        }
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.migrate_android_history(entries)?)
    }

    /// Synchronize history for a currently linked device. The opaque enrollment
    /// value is checked before and after network work to prevent stale imports.
    pub async fn sync_connect_history(&self, secret: &str, device: &str, since_ms: i64, enrollment: &str) -> CoreResult<usize> {
        use crate::connect::{PlayMail, PublicationPlan, PublicationState, account_history_boxes, exchange_play_mail, history_boxes, imported_account_plays, imported_plays};
        let mail = PlayMail::from_encoded_secret(secret)?;
        let now = now_ms();
        // Respect the privacy-first pairing cutoff by default (400 days / 10k rows).
        // When the user explicitly opts into full history sync (since_ms == 0),
        // lift the 400-day cap so multi-year Wrapped history transfers completely.
        let (cutoff, row_limit) = if since_ms == 0 {
            (0i64, 200_000usize)
        } else {
            (since_ms.max(now.saturating_sub(400 * 86_400_000)), 10_000usize)
        };
        let (rows, account_rows) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            if db.get_setting("connect_enrollment")?.as_deref() != Some(enrollment) {
                return Err(CoreError::InvalidInput("Connect enrollment changed".into()));
            }
            (
                db.list_local_play_history(cutoff, row_limit)?,
                db.list_local_account_history(cutoff, row_limit)?,
            )
        };
        let mut boxes = history_boxes(device, rows);
        boxes.extend(account_history_boxes(device, account_rows));
        let mut connected = false;
        let mut received = 0usize;
        for relay in ["wss://relay.damus.io", "wss://nos.lol", "wss://relay.primal.net"] {
            let key = format!("connect_plays_publication:{}:{}:{}", mail.author(), device, relay);
            let publication = {
                let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
                if db.get_setting("connect_enrollment")?.as_deref() != Some(enrollment) {
                    return Err(CoreError::InvalidInput("Connect enrollment changed".into()));
                }
                db.get_setting(&key)?.and_then(|s| serde_json::from_str::<PublicationState>(&s).ok()).unwrap_or_default()
            };
            let plan = PublicationPlan::prepare(&mail, &boxes, publication, now)?;
            let Ok(result) = exchange_play_mail(relay, &mail, &plan.events).await else { continue; };
            let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            if db.get_setting("connect_enrollment")?.as_deref() != Some(enrollment) {
                return Err(CoreError::InvalidInput("Connect enrollment changed".into()));
            }
            for b in result.received {
                if b.device == device { continue; }
                let origin = format!("{}:{}", mail.author(), b.device);
                let estimates = imported_account_plays(&b);
                let entries = imported_plays(b);
                db.merge_device_plays(&origin, &entries)?;
                db.merge_device_account_plays(&origin, &estimates)?;
                received += entries.len() + estimates.len();
            }
            let state = plan.acknowledged(&result.accepted);
            db.set_setting(&key, &serde_json::to_string(&state).map_err(|_| CoreError::InvalidInput("Invalid Connect publication state".into()))?)?;
            connected = true;
        }
        if connected { Ok(received) } else { Err(crate::connect::ConnectError::Relay.into()) }
    }


    /// the apparent play time on each refresh.
    pub fn merge_account_history(&self, sections: &[crate::account_history::HistorySection], today: i64, now: i64, expected_cookie: &str) -> CoreResult<(usize, Vec<PlayEntry>)> {
        if today > now || now.saturating_sub(today) > 90_000_000 {
            return Err(CoreError::InvalidInput("Invalid local history day".into()));
        }
        if self.ytm_cookie()?.as_deref() != Some(expected_cookie) {
            return Err(CoreError::InvalidInput("The account changed during history sync. Try again.".into()));
        }
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let existing = db.play_identities_since(today.saturating_sub(7 * 86_400_000))?.into_iter()
            .map(|(video_id, played_at_ms)| crate::account_history::HistoryIdentity { video_id, played_at_ms }).collect::<Vec<_>>();
        let additions = crate::account_history::plan_account_listens(&existing, sections, now, today);
        let pairs = additions.into_iter().map(|p| (p.track, p.played_at_ms)).collect::<Vec<_>>();
        let count = db.merge_remote_plays(&pairs, 0)?;
        Ok((count, db.list_recent(40)?))
    }

    pub fn list_spotify_syncs(&self) -> CoreResult<Vec<SpotifySyncLink>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_spotify_syncs()?)
    }

    pub fn list_downloads(&self) -> CoreResult<Vec<DownloadedTrack>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_downloads()?)
    }

    pub fn replay_stats(&self, since_ms: i64) -> CoreResult<ReplayStats> {
        self.replay_stats_with_estimates(since_ms, false)
    }

    pub fn replay_stats_with_estimates(&self, since_ms: i64, estimate_missing: bool) -> CoreResult<ReplayStats> {
        let (mut stats, weights) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (db.replay_stats_with_estimates(since_ms, estimate_missing)?, db.replay_sound_weights(since_ms)?)
        };
        let model = self.taste_state.lock().map_err(|_| CoreError::LockPoisoned)?.clone();
        let traits = self.snapshot_traits_map();
        let measured = weights.iter()
            .filter_map(|(id, weight)| traits.get(id).map(|track| (track, *weight)))
            .collect::<Vec<_>>();
        let sound = sonora_mix::SoundTaste::from_heard(&measured);
        let percent = |value: f64| (value.clamp(0.0, 1.0) * 100.0).round() as u32;
        let baseline = TasteModelState::default().normalized_weights();
        let names = [
            "Baseline", "Radio ranking", "Artist familiarity", "Artist completion",
            "Previous skips", "Liked songs", "Video uploads", "Alternate versions",
            "New songs", "Recent artist affinity", "Skipped artists",
            "Completed artists", "Time of day", "Replay fatigue", "Song engagement", "Repeat listening",
        ];
        let mut shifts: Vec<_> = model.normalized_weights().iter().zip(baseline)
            .zip(names).skip(1).filter_map(|((current, start), feature)| {
                let change = ((current.abs() - start.abs()) / start.abs().max(0.01) * 100.0).round() as i32;
                (change.abs() > 0).then(|| sonora_model::ReplayWeightShift {
                    feature: feature.to_string(),
                    change_percent: change,
                })
            }).collect();
        shifts.sort_by_key(|shift| std::cmp::Reverse(shift.change_percent.abs()));
        shifts.truncate(4);
        stats.engine = Some(sonora_model::ReplayEngineInsight {
            learned_plays: model.learned,
            discovery_percent: percent(model.discovery_share()),
            new_artist_completion_percent: percent(model.new_artist_rate),
            known_artist_completion_percent: percent(model.known_artist_rate),
            analyzed_songs: measured.len(),
            weight_shifts: shifts,
            sound_energy_percent: (sound.weight >= sonora_mix::traits::SOUND_TASTE_MIN_WEIGHT).then(|| percent(sound.energy_mean)),
            sound_bpm: sound.bpm_mean.map(|bpm| bpm.round() as u32),
            sound_minor_percent: sound.minor_share.map(percent),
        });
        Ok(stats)
    }

    // ---- Automix, Preload & Smart Downloads ----------------------------------------------

    pub fn record_song_traits(&self, video_id: &str, traits: SongTraits) -> CoreResult<()> {
        let mut store = self.trait_store.lock().map_err(|_| CoreError::LockPoisoned)?;
        let now = now_ms();
        store.add(video_id, traits, now);
        store.save_to_path(&self.data_dir.join("song_traits.tsv"), now)?;
        Ok(())
    }

    pub fn get_song_traits(&self, video_id: &str) -> CoreResult<Option<SongTraits>> {
        let mut store = self.trait_store.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(store.get(video_id, now_ms()))
    }

    pub fn plan_automix(
        &self,
        duration_ms: i64,
        ending: Option<&Ending>,
        opening: Option<&Opening>,
        options: &AutomixOptions,
    ) -> MixPlan {
        automix_plan(duration_ms, ending, opening, options)
    }

    pub fn evaluate_queue_preload(
        &self,
        unmetered: bool,
        boost: bool,
    ) -> CoreResult<QueuePreloadPlan> {
        let (records, liked) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (db.list_play_history(600)?, db.liked_ids()?)
        };
        let history = PreloadHistory::build(&records, liked);
        let q = self.queue.lock().map_err(|_| CoreError::LockPoisoned)?;
        let snap = q.snapshot();
        let upcoming: Vec<&QueuedTrack> = match snap.current_index {
            Some(cur) if cur + 1 < snap.items.len() => snap.items[cur + 1..].iter().collect(),
            None => snap.items.iter().collect(),
            _ => Vec::new(),
        };
        Ok(plan_for_queue_tracks(&upcoming, &history, unmetered, boost))
    }

    pub fn record_origin_impression(&self, origin_key: &str, started: bool) -> CoreResult<f64> {
        let origin = OriginStats::origin(origin_key);
        let mut stats = self.origin_stats.lock().map_err(|_| CoreError::LockPoisoned)?;
        stats.record_shown(origin);
        if started {
            stats.record_started(origin);
        }
        Ok(stats.factor(origin))
    }

    pub fn evaluate_smart_download_candidates(
        &self,
        extra_mix_tracks: &[Vec<Track>],
        limit: usize,
        hide_explicit: bool,
    ) -> CoreResult<Vec<Track>> {
        let (liked, recent, existing_downloads) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (
                db.list_liked()?,
                db.list_play_history(600)?,
                db.list_downloads()?,
            )
        };
        let mut totals: HashMap<String, (i64, i64, Track)> = HashMap::new();
        for p in recent {
            if !is_youtube_id(&p.track.id) {
                continue;
            }
            let entry = totals
                .entry(p.track.id.clone())
                .or_insert_with(|| (0, p.played_at_ms, p.track.clone()));
            entry.0 += p.heard_ms.unwrap_or(0).max(0);
            if p.played_at_ms > entry.1 {
                entry.1 = p.played_at_ms;
                entry.2 = p.track;
            }
        }
        let mut favourites: Vec<(i64, Track)> = totals
            .into_values()
            .map(|(heard, _, tr)| (heard, tr))
            .collect();
        favourites.sort_by(|a, b| b.0.cmp(&a.0));

        let mixes = weave_mix_starts(extra_mix_tracks);
        let mut combined = Vec::with_capacity(mixes.len() + liked.len() + favourites.len());
        combined.extend(mixes);
        combined.extend(liked);
        combined.extend(favourites.into_iter().map(|(_, t)| t));
        combined.retain(|t| is_youtube_id(&t.id) && (!hide_explicit || !t.is_explicit));

        let mut managed: HashMap<String, ManagedDownloadEntry> = HashMap::new();
        for d in existing_downloads {
            managed.insert(
                d.track.id.clone(),
                ManagedDownloadEntry {
                    track: d.track,
                    state: DownloadState::Done,
                    smart_download: false,
                    bytes: d.size_bytes,
                    codec: None,
                    bits: None,
                    sample_rate: None,
                    source: Some(d.format_label),
                    lossless_miss: None,
                },
            );
        }
        Ok(smart_download_selection(&combined, &managed, limit))
    }

    pub fn evaluate_download_playback_policy(
        &self,
        track_id: &str,
        choice: DownloadedPlayback,
        online: bool,
        metered: bool,
        only_if_better: bool,
        best_stream_kbps: u32,
    ) -> CoreResult<bool> {
        let dl = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.get_download(track_id)?
        };
        let Some(entry) = dl else {
            return Ok(false);
        };
        let fk = crate::downloads::file_kbps(&entry, None, None);
        let stream_better = crate::downloads::stream_beats_file(fk, best_stream_kbps);
        Ok(plays_downloaded_file(
            choice,
            online,
            metered,
            only_if_better,
            stream_better,
        ))
    }

    pub fn plan_download_ranges(&self, total_bytes: u64, is_lossless_addon: bool) -> Vec<ByteRange> {
        let chunk = if is_lossless_addon {
            ADDON_RANGED_CHUNK_BYTES
        } else {
            LOSSY_CDN_CHUNK_BYTES
        };
        build_range_plan(total_bytes, chunk)
    }

    pub async fn download_track_to_dir(
        &self,
        track: &Track,
        downloads_dir: &Path,
    ) -> CoreResult<DownloadedTrack> {
        let stream = self
            .resolve_stream(&track.id, Some(&track.title), Some(&track.artist))
            .await?;
        let ext = if stream.mime_type.contains("flac") {
            "flac"
        } else if stream.mime_type.contains("mp4") {
            "m4a"
        } else {
            "webm"
        };
        let safe_id: String = track
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_id.is_empty() {
            return Err(CoreError::InvalidInput("empty track id".to_string()));
        }
        let dest = downloads_dir.join(format!("{safe_id}.{ext}"));
        let chunk_bytes = if stream.lossless {
            ADDON_RANGED_CHUNK_BYTES
        } else {
            LOSSY_CDN_CHUNK_BYTES
        };
        let report = download_url_ranged(
            self.ytm.http_client(),
            &stream.url,
            &stream.user_agent,
            stream.origin.as_deref(),
            &dest,
            chunk_bytes,
            None,
        )
        .await
        .map_err(CoreError::InvalidInput)?;

        let entry = DownloadedTrack {
            track: track.clone(),
            file_path: dest.to_string_lossy().to_string(),
            size_bytes: report.bytes_written,
            format_label: stream.source_label,
            downloaded_at_ms: now_ms(),
        };
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.upsert_download(&entry)?;
        Ok(entry)
    }

    // ---- AutoEq Headphone Profiles -------------------------------------------------------

    pub async fn search_autoeq(&self, query: &str, limit: usize) -> CoreResult<Vec<AutoEqEntry>> {
        let autoeq_dir = self.data_dir.join("autoeq");
        let index_path = autoeq_dir.join("INDEX.md");
        let fresh_text = std::fs::metadata(&index_path)
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|mtime| {
                let age_ms = std::time::SystemTime::now()
                    .duration_since(mtime)
                    .ok()?
                    .as_millis() as i64;
                (age_ms < AUTOEQ_INDEX_MAX_AGE_MS).then(|| std::fs::read_to_string(&index_path).ok()).flatten()
            });

        let index_text = if let Some(cached) = fresh_text {
            cached
        } else {
            let url = format!("{AUTOEQ_RAW_BASE}/INDEX.md");
            let fetched = match self
                .ytm
                .http_client()
                .get(&url)
                .timeout(std::time::Duration::from_secs(15))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => resp.text().await.ok(),
                _ => None,
            };
            match fetched {
                Some(text) => {
                    let _ = std::fs::create_dir_all(&autoeq_dir);
                    let tmp = index_path.with_extension("md.tmp");
                    if std::fs::write(&tmp, &text).is_ok() {
                        let _ = std::fs::rename(&tmp, &index_path);
                    }
                    text
                }
                None => std::fs::read_to_string(&index_path)
                    .map_err(|e| CoreError::InvalidInput(format!("AutoEq offline: {e}")))?,
            }
        };

        let all = parse_autoeq_index(&index_text);
        let hits = search_autoeq_index(&all, query, limit.clamp(1, 100))
            .into_iter()
            .cloned()
            .collect();
        Ok(hits)
    }

    pub async fn load_autoeq_profile(&self, entry: &AutoEqEntry) -> CoreResult<AutoEqProfile> {
        let url = autoeq_profile_url(entry);
        let resp = self
            .ytm
            .http_client()
            .get(&url)
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| CoreError::InvalidInput(format!("AutoEq fetch failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::InvalidInput(format!(
                "AutoEq answered HTTP {}",
                resp.status().as_u16()
            )));
        }
        let body = resp
            .text()
            .await
            .map_err(|e| CoreError::InvalidInput(format!("AutoEq read failed: {e}")))?;
        parse_autoeq_parametric(&body, &entry.name, &entry.source)
            .map_err(CoreError::InvalidInput)
    }

    // ---- Podcasts, Comments, Followed Releases, Subsonic & Audiobooks --------------------

    pub(super) fn ytm_cookie(&self) -> CoreResult<Option<String>> {
        if let Some(cookie) = self.session_cookie.lock().map_err(|_| CoreError::LockPoisoned)?.as_ref() {
            return Ok(cookie.clone());
        }
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .get_setting("ytm_cookie")?)
    }

    /// Set a process-only session, including an explicit signed-out state.
    pub fn set_ytm_session_cookie(&self, cookie: Option<&str>) -> CoreResult<()> {
        let session = cookie.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        *self.session_cookie.lock().map_err(|_| CoreError::LockPoisoned)? = Some(session);
        Ok(())
    }

    pub(super) fn spotify_sp_dc(&self) -> CoreResult<Option<String>> {
        if let Some(sp) = self.session_spotify.lock().map_err(|_| CoreError::LockPoisoned)?.as_ref() {
            return Ok(sp.clone());
        }
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .get_setting("spotify_sp_dc")?
            .filter(|s| !s.trim().is_empty()))
    }

    /// Set a process-only Spotify cookie override so sealed DB blobs are never read directly.
    pub fn set_spotify_session_cookie(&self, sp_dc: Option<&str>) -> CoreResult<()> {
        let session = sp_dc.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        *self.session_spotify.lock().map_err(|_| CoreError::LockPoisoned)? = Some(session);
        Ok(())
    }

    pub fn set_ytm_cookie(&self, cookie: Option<&str>) -> CoreResult<()> {
        let cleaned = cookie.map(str::trim).unwrap_or("");
        self.db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .set_setting("ytm_cookie", cleaned)?;
        Ok(())
    }

    /// Set an in-memory Subsonic session without changing the stored desktop server.
    pub fn sync_subsonic_session_config(&self, cfg: Option<&SubsonicServerConfig>) -> CoreResult<SubsonicStatus> {
        if cfg.is_some_and(|server| server.url.trim().is_empty() || server.user.trim().is_empty()) {
            return Err(CoreError::InvalidInput("Subsonic server URL and username are required".into()));
        }
        let status = cfg.map(SubsonicStatus::from_config).unwrap_or_else(SubsonicStatus::disconnected);
        *self.session_subsonic.lock().map_err(|_| CoreError::LockPoisoned)? = Some(cfg.cloned());
        Ok(status)
    }

    pub(super) fn subsonic_config(&self) -> CoreResult<Option<SubsonicServerConfig>> {
        if let Some(cfg) = self.session_subsonic.lock().map_err(|_| CoreError::LockPoisoned)?.as_ref() {
            return Ok(cfg.clone());
        }
        Ok(self.db.lock().map_err(|_| CoreError::LockPoisoned)?.get_subsonic_server()?)
    }

    pub fn sync_subsonic_config(&self, cfg: Option<&SubsonicServerConfig>) -> CoreResult<SubsonicStatus> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        match cfg {
            Some(server) if !server.url.trim().is_empty() && !server.user.trim().is_empty() => {
                db.save_subsonic_server(server)?;
                Ok(SubsonicStatus::from_config(server))
            }
            _ => {
                db.clear_subsonic_server()?;
                Ok(SubsonicStatus::disconnected())
            }
        }
    }

    pub(super) fn subsonic_cfg(&self) -> CoreResult<SubsonicServerConfig> {
        self.subsonic_config()?
            .ok_or_else(|| CoreError::InvalidInput("Subsonic server not connected".to_string()))
    }

    pub async fn browse_podcast_show(&self, show_id: &str) -> CoreResult<PodcastShowPage> {
        let trimmed = show_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("show_id cannot be empty".into()));
        }
        let cookie = self.ytm_cookie()?;
        Ok(self
            .ytm
            .browse_podcast_show(trimmed, cookie.as_deref())
            .await?)
    }

    pub async fn search_rss_podcasts(&self, query: &str) -> CoreResult<Vec<PodcastShow>> {
        self.search_rss_podcasts_for_country(query, None).await
    }

    pub async fn search_rss_podcasts_for_country(&self, query: &str, country: Option<&str>) -> CoreResult<Vec<PodcastShow>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self.ytm.search_rss_podcasts_for_country(trimmed, country).await?)
    }

    pub async fn open_comment_thread(&self, video_id: &str) -> CoreResult<CommentThread> {
        let trimmed = video_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("video_id cannot be empty".into()));
        }
        let cookie = self.ytm_cookie()?;
        Ok(self
            .ytm
            .open_comment_thread(trimmed, cookie.as_deref())
            .await?)
    }

    pub async fn fetch_comment_page(&self, continuation_token: &str) -> CoreResult<CommentPage> {
        let trimmed = continuation_token.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput(
                "continuation_token cannot be empty".into(),
            ));
        }
        let cookie = self.ytm_cookie()?;
        Ok(self
            .ytm
            .fetch_comment_page(trimmed, cookie.as_deref())
            .await?)
    }

    pub async fn mutate_comment(&self, kind: &str, params: &str, text: Option<&str>) -> CoreResult<CommentPage> {
        let cookie = self.ytm_cookie()?.ok_or_else(|| CoreError::InvalidInput("Sign in to YouTube to change comments".into()))?;
        Ok(self.ytm.mutate_comment(kind, params, text, &cookie).await?)
    }

    /// Import an Android follow list once after validating the entire payload.
    pub fn migrate_android_followed_artists(&self, artists: &[FollowedArtist]) -> CoreResult<bool> {
        if artists.iter().any(|artist| artist.browse_id.trim().is_empty() || artist.name.trim().is_empty()) {
            return Err(CoreError::InvalidInput("Followed artist id and name must not be empty".into()));
        }
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.migrate_android_followed_artists(artists)?)
    }

    pub fn follow_artist(
        &self,
        browse_id: &str,
        name: &str,
        thumbnail_url: Option<String>,
        known_release_ids: Vec<String>,
    ) -> CoreResult<Vec<FollowedArtist>> {
        let id = browse_id.trim();
        let artist_name = name.trim();
        if id.is_empty() || artist_name.is_empty() {
            return Err(CoreError::InvalidInput(
                "browse_id and name must be non-empty".into(),
            ));
        }
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.upsert_followed_artist(&FollowedArtist {
            browse_id: id.to_string(),
            name: artist_name.to_string(),
            thumbnail_url: thumbnail_url.filter(|s| !s.trim().is_empty()),
            known_release_ids,
            followed_at_ms: now_ms(),
        })?;
        Ok(db.list_followed_artists()?)
    }

    /// Update the seen releases only if the artist is still followed.
    pub fn update_followed_known(&self, browse_id: &str, known_release_ids: &[String]) -> CoreResult<()> {
        let id = browse_id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("browse_id must not be empty".into()));
        }
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.update_followed_known(id, known_release_ids)?;
        Ok(())
    }

    pub fn unfollow_artist(&self, browse_id: &str) -> CoreResult<Vec<FollowedArtist>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let _ = db.remove_followed_artist(browse_id.trim())?;
        Ok(db.list_followed_artists()?)
    }

    pub fn list_followed_artists(&self) -> CoreResult<Vec<FollowedArtist>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_followed_artists()?)
    }

    pub async fn check_followed_releases(&self) -> CoreResult<Vec<ArtistReleaseAlert>> {
        let cookie = self.ytm_cookie()?;
        let followed = self.db.lock().map_err(|_| CoreError::LockPoisoned)?.list_followed_artists()?;
        if followed.is_empty() {
            return Ok(Vec::new());
        }
        let (alerts, updated) = self
            .ytm
            .check_followed_releases(&followed, cookie.as_deref())
            .await;
        if !updated.is_empty() {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            for artist in &updated {
                let _ = db.upsert_followed_artist(artist);
                let _ = db.update_followed_known(&artist.browse_id, &artist.known_release_ids);
            }
        }
        Ok(alerts)
    }


    pub async fn search_audiobooks(
        &self,
        query: Option<&str>,
        page: usize,
    ) -> CoreResult<Vec<AudiobookItem>> {
        Ok(self.ytm.search_audiobooks(query, page.max(1)).await?)
    }

    pub async fn fetch_audiobook(&self, id: &str) -> CoreResult<AudiobookPage> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("audiobook id cannot be empty".into()));
        }
        Ok(self.ytm.fetch_audiobook(trimmed).await?)
    }

    pub fn audiobook_chapter_url(&self, chapter_id: &str) -> Option<String> {
        chapter_stream_url(chapter_id.trim())
    }

    // ---- Account-Scoped Library & Settings Sync -------------------------------------------
}
