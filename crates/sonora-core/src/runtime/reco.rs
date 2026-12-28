use super::*;

impl SonoraCore {
    pub async fn fill_missing_track_durations(&self, tracks: &mut [Track]) {
        let missing_ids: Vec<String> = tracks
            .iter()
            .filter(|t| {
                t.duration_text.as_deref().is_none_or(|s| s.trim().is_empty())
                    && !t.id.is_empty()
                    && t.id.len() == 11
            })
            .map(|t| t.id.clone())
            .collect();
        if missing_ids.is_empty() {
            return;
        }

        let cached: HashMap<String, String> = self
            .db
            .lock()
            .ok()
            .and_then(|db| db.cached_durations(&missing_ids).ok())
            .unwrap_or_default();

        let mut to_fetch = Vec::new();
        for t in tracks.iter_mut() {
            if t.duration_text.as_deref().is_some_and(|s| !s.trim().is_empty()) {
                if t.duration_ms.is_none() {
                    t.duration_ms = t.duration_text.as_deref().and_then(parse_duration_ms);
                }
                continue;
            }
            if let Some(txt) = cached.get(&t.id) {
                t.duration_text = Some(txt.clone());
                if t.duration_ms.is_none() {
                    t.duration_ms = parse_duration_ms(txt);
                }
            } else if t.id.len() == 11 && !to_fetch.contains(&t.id) {
                to_fetch.push(t.id.clone());
            }
        }
        if to_fetch.is_empty() {
            return;
        }

        let fetched = self.ytm.hydrate_durations_batch(&to_fetch, 15).await;
        if fetched.is_empty() {
            return;
        }
        if let Ok(db) = self.db.lock() {
            for (id, secs) in &fetched {
                let txt = format_duration_sec(*secs);
                let _ = db.fill_track_duration(id, &txt);
            }
        }
        for t in tracks.iter_mut() {
            if let Some(&secs) = fetched.get(&t.id) {
                t.duration_ms = Some((secs as u64) * 1000);
                t.duration_text = Some(format_duration_sec(secs));
            }
        }
    }

    pub async fn recommend_up_next(
        &self,
        seed: &Track,
        queue_context: &[Track],
    ) -> CoreResult<Vec<Track>> {
        let cookie = self.ytm_cookie()?;
        let sp_dc = self.spotify_sp_dc()?;
        let (history_entries, liked_tracks, liked_ids) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (
                db.list_play_history(600).unwrap_or_default(),
                db.list_liked().unwrap_or_default(),
                db.liked_ids().unwrap_or_default(),
            )
        };
        let (profile, session, model_state) =
            self.build_profile_snapshot(&history_entries, &liked_tracks, &liked_ids);

        let mut seeds = vec![seed.clone()];
        let mut used_artists = HashSet::from([artist_key(&seed.artist)]);
        for q in queue_context.iter().rev().take(12) {
            if seeds.len() >= 3 {
                break;
            }
            if session.skipped_ids.contains(&q.id) || q.id == seed.id {
                continue;
            }
            let ak = artist_key(&q.artist);
            if !ak.is_empty() && used_artists.insert(ak) {
                seeds.push(q.clone());
            }
        }

        let dur_ms = seed
            .duration_ms
            .or_else(|| seed.duration_text.as_deref().and_then(parse_duration_ms))
            .unwrap_or(0);
        let sp_fut = async {
            tokio::time::timeout(
                std::time::Duration::from_secs(4),
                self.ytm.spotify_song_radio(
                    &seed.title,
                    &seed.artist,
                    seed.album_name.as_deref(),
                    dur_ms,
                    sp_dc.as_deref(),
                ),
            )
            .await
            .unwrap_or_default()
        };
        let primary_fut = async {
            tokio::time::timeout(
                std::time::Duration::from_secs(6),
                self.ytm.next_up(&seeds[0].id, None, cookie.as_deref()),
            )
            .await
            .unwrap_or_else(|_| Err(sonora_ytm::YtmError::Parse("Radio request timed out".into())))
        };
        let extra1_fut = async {
            if seeds.len() > 1 {
                tokio::time::timeout(
                    std::time::Duration::from_secs(4),
                    self.ytm.next_up(&seeds[1].id, None, cookie.as_deref()),
                )
                .await
                .ok()
                .and_then(Result::ok)
            } else {
                None
            }
        };
        let extra2_fut = async {
            if seeds.len() > 2 {
                tokio::time::timeout(
                    std::time::Duration::from_secs(4),
                    self.ytm.next_up(&seeds[2].id, None, cookie.as_deref()),
                )
                .await
                .ok()
                .and_then(Result::ok)
            } else {
                None
            }
        };

        let (primary_res, sp_picks, extra1, extra2) =
            tokio::join!(primary_fut, sp_fut, extra1_fut, extra2_fut);

        let mut radios: Vec<Vec<Track>> = Vec::new();
        if let Ok(primary) = primary_res {
            radios.push(primary);
        }

        if !sp_picks.is_empty() {
            let top_sp: Vec<_> = sp_picks.into_iter().take(10).collect();
            let uris: Vec<String> = top_sp.iter().map(|i| i.uri.clone()).collect();
            let sp_cache = self
                .db
                .lock()
                .ok()
                .and_then(|db| db.get_spotify_track_matches(&uris).ok())
                .unwrap_or_default();
            if let Ok((matched_sp, newly_cached, _)) = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                self.ytm
                    .match_spotify_tracks_concurrent(&top_sp, &sp_cache, dur_ms > 0),
            )
            .await
            {
                if !newly_cached.is_empty() {
                    if let Ok(mut db) = self.db.lock() {
                        let _ = db.put_spotify_track_matches(&newly_cached, now_ms());
                    }
                }
                if !matched_sp.is_empty() {
                    radios.push(matched_sp);
                }
            }
        }

        if let Some(e1) = extra1 {
            radios.push(e1);
        }
        if let Some(e2) = extra2 {
            radios.push(e2);
        }

        let blended = blend_radios(radios, queue_context);
        let mut before: Vec<Track> = queue_context.to_vec();
        if !before.iter().any(|t| t.id == seed.id) {
            before.push(seed.clone());
        }
        let mut ordered = sequence_up_next(blended, &before, &profile, &session, &model_state);
        let traits_map = self.snapshot_traits_map();
        ordered = PlaybackQueueEngine::smooth_tracks_by_traits(ordered, before.last(), &traits_map);
        self.fill_missing_track_durations(&mut ordered).await;
        Ok(ordered)
    }

    pub async fn fetch_home_recommendations(&self) -> CoreResult<HomeRecommendationsBundle> {
        let cookie = self.ytm_cookie()?;
        let (history_entries, liked_tracks, liked_ids) = {
            let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
            (
                db.list_play_history(800).unwrap_or_default(),
                db.list_liked().unwrap_or_default(),
                db.liked_ids().unwrap_or_default(),
            )
        };
        let cfg = self.config.read().await.clone();

        let signals: Vec<PlaySignal<'_>> = history_entries
            .iter()
            .map(|p| PlaySignal {
                track: &p.track,
                played_at_ms: p.played_at_ms,
                heard_ms: p.heard_ms,
            })
            .collect();
        let mut daily_mixes = build_daily_mixes(&signals, now_ms());
        let (profile, session, model_state) =
            self.build_profile_snapshot(&history_entries, &liked_tracks, &liked_ids);

        let mut seed_tracks: Vec<Track> = Vec::new();
        let mut seed_artists = HashSet::new();
        for mix in daily_mixes.iter().take(3) {
            if let Some(t) = mix.tracks.first() {
                let ak = artist_key(&t.artist);
                if seed_artists.insert(ak) {
                    seed_tracks.push(t.clone());
                }
            }
        }
        for p in history_entries.iter().take(25) {
            if seed_tracks.len() >= 3 {
                break;
            }
            if p.heard_ms.is_some_and(|h| h > 0 && h < 30_000) {
                continue;
            }
            let ak = artist_key(&p.track.artist);
            if !ak.is_empty() && seed_artists.insert(ak) {
                seed_tracks.push(p.track.clone());
            }
        }
        for t in &liked_tracks {
            if seed_tracks.len() >= 3 {
                break;
            }
            let ak = artist_key(&t.artist);
            if !ak.is_empty() && seed_artists.insert(ak) {
                seed_tracks.push(t.clone());
            }
        }

        let mut radios = Vec::new();
        let mut seed_radios = HashMap::new();
        if !seed_tracks.is_empty() {
            let mut set = tokio::task::JoinSet::new();
            for st in seed_tracks.iter().take(3).cloned() {
                let ytm = self.ytm.clone();
                let ck = cookie.clone();
                set.spawn(async move { (st.id.clone(), ytm.next_up(&st.id, None, ck.as_deref()).await.ok()) });
            }
            while let Some(res) = set.join_next().await {
                if let Ok((seed, Some(list))) = res {
                    seed_radios.insert(seed, list.clone());
                    radios.push(list);
                }
            }
        }
        let familiar_ids: HashSet<String> = history_entries.iter().map(|p| p.track.id.clone()).collect();
        let mut discoveries = HashSet::new();
        for mix in daily_mixes.iter_mut().filter(|mix| mix.id.starts_with("daily-artist-")) {
            let Some(seed) = mix.tracks.first() else { continue; };
            let Some(related) = seed_radios.remove(&seed.id) else { continue; };
            let candidates = related.into_iter().filter(|t| !familiar_ids.contains(&t.id) && !discoveries.contains(&t.id)).collect();
            let fresh = distinct_song_identities(sequence_up_next(candidates, &mix.tracks, &profile, &session, &model_state), &mix.tracks);
            let mut additions = fresh.into_iter().take(6);
            let mut blended = Vec::new();
            for (index, track) in mix.tracks.drain(..).enumerate() {
                blended.push(track);
                if index % 3 == 2 {
                    if let Some(track) = additions.next() {
                        discoveries.insert(track.id.clone());
                        blended.push(track);
                    }
                }
            }
            blended.truncate(30);
            mix.tracks = blended;
        }

        let taste_queries: Vec<String> = cfg
            .taste_artists
            .iter()
            .take(2)
            .chain(cfg.taste_genres.iter().take(1))
            .cloned()
            .collect();
        if !taste_queries.is_empty() {
            let mut set = tokio::task::JoinSet::new();
            for q in taste_queries {
                let ytm = self.ytm.clone();
                let ck = cookie.clone();
                set.spawn(async move { ytm.search_songs(&q, ck.as_deref()).await.ok() });
            }
            while let Some(res) = set.join_next().await {
                if let Ok(Some(list)) = res {
                    radios.push(list.into_iter().take(8).collect());
                }
            }
        }

        let known_recent: Vec<Track> = history_entries
            .iter()
            .take(8)
            .map(|p| p.track.clone())
            .collect();
        let blended = blend_radios(radios, &known_recent);
        let mut ranked = sequence_up_next(blended, &[], &profile, &session, &model_state);
        let recent_ids: HashSet<String> = history_entries
            .iter()
            .take_while(|p| now_ms() - p.played_at_ms < 3 * 60 * 60 * 1000)
            .map(|p| p.track.id.clone())
            .collect();
        let fresh_only: Vec<Track> = ranked
            .iter()
            .filter(|t| !recent_ids.contains(&t.id))
            .cloned()
            .collect();
        if fresh_only.len() >= 6 {
            ranked = fresh_only;
        }
        ranked.truncate(15);
        ranked = distinct_song_identities(ranked, &[]);
        self.fill_missing_track_durations(&mut ranked).await;

        Ok(HomeRecommendationsBundle {
            daily_mixes,
            taste_picks: ranked,
        })
    }

    // ---- Search, Browse, Lyrics, Stream & Local Library ----------------------------------
}
