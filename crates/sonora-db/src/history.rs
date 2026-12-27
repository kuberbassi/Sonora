use super::*;

impl SonoraDb {
    pub fn record_play(&mut self, track: &Track, at_ms: i64, heard_ms: Option<i64>) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        Self::record_play_on(&tx, track, at_ms, heard_ms)?;
        tx.commit()?;
        Ok(())
    }

    fn record_play_on(conn: &Connection, track: &Track, at_ms: i64, heard_ms: Option<i64>) -> DbResult<()> {
        Self::upsert_song_on(conn, track)?;
        let changed = conn.execute(
            "UPDATE plays SET heard = CASE WHEN from_account = 1 THEN ?3 WHEN ?3 IS NULL THEN heard
                ELSE MAX(COALESCE(heard, 0), ?3) END, from_account = 0 WHERE id = ?1 AND at = ?2 AND origin_device IS NULL",
            params![track.id, at_ms, heard_ms.map(|ms| ms.max(0))],
        )?;
        if changed == 0 {
            conn.execute(
                "INSERT INTO plays(id, at, heard) VALUES (?1, ?2, ?3)",
                params![track.id, at_ms, heard_ms.map(|ms| ms.max(0))],
            )?;
        }
        let threshold = track.duration_ms.or_else(||track.duration_text.as_deref().and_then(sonora_model::parse_duration_ms))
            .filter(|ms|*ms>0).map_or(30_000, |ms| (ms / 2).min(30_000));
        if heard_ms.is_some_and(|heard| heard >= threshold as i64) {
            conn.execute("DELETE FROM plays WHERE id = ?1 AND from_account = 1 AND at > ?2 - 86400000 AND at < ?2 + 86400000", params![track.id,at_ms])?;
        }
        Ok(())
    }

    /// Import the Android history once, preserving existing exact play records.
    pub fn migrate_android_history(&mut self, entries: &[PlayEntry]) -> DbResult<bool> {
        const MARKER: &str = "migration.android_history.v1";
        let tx = self.conn.transaction()?;
        let done = tx.query_row("SELECT 1 FROM settings WHERE key = ?1", [MARKER], |row| row.get::<_, i64>(0)).optional()?.is_some();
        if done { return Ok(false); }
        for entry in entries {
            Self::record_play_on(&tx, &entry.track, entry.played_at_ms, entry.heard_ms)?;
        }
        tx.execute("INSERT INTO settings(key, value) VALUES (?1, '1')", [MARKER])?;
        tx.commit()?;
        Ok(true)
    }

    /// Merges remote YT Music history tracks without duplicating plays already recorded nearby.
    pub fn merge_remote_plays(&mut self, entries: &[(Track, i64)], dedup_window_ms: i64) -> DbResult<usize> {
        let tx = self.conn.transaction()?;
        let mut inserted = 0usize;
        for (track, at_ms) in entries {
            Self::upsert_song_on(&tx, track)?;
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM replay_plays WHERE id = ?1 AND at >= ?2 - ?3 AND at <= ?2 + ?3 LIMIT 1",
                    params![track.id, at_ms, dedup_window_ms],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_none() {
                let estimated = track.duration_ms.or_else(|| track.duration_text.as_deref().and_then(sonora_model::parse_duration_ms))
                    .filter(|ms| *ms > 0).unwrap_or(180_000) as i64;
                let changed = tx.execute(
                    "UPDATE plays SET heard = ?3, from_account = 1 WHERE id = ?1 AND at = ?2 AND origin_device IS NULL AND COALESCE(from_account,0) = 0",
                    params![track.id, at_ms, estimated],
                )?;
                if changed == 0 {
                    tx.execute("INSERT INTO plays(id, at, heard, from_account) VALUES (?1, ?2, ?3, 1)", params![track.id, at_ms, estimated])?;
                }
                inserted += 1;
            }
        }
        tx.commit()?;
        Ok(inserted)
    }

    pub fn list_recent(&self, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at AS latest_at, p.heard AS latest_heard,
                    COALESCE(s.is_video, 0) AS is_video, p.rowid AS latest_rowid
             FROM plays p JOIN songs s ON p.id = s.id
             WHERE p.rowid = (SELECT q.rowid FROM plays q WHERE q.id = p.id ORDER BY q.at DESC, q.rowid DESC LIMIT 1)
             ORDER BY latest_at DESC, latest_rowid DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(PlayEntry {
                track: row_to_track(row)?,
                played_at_ms: row.get(8)?,
                heard_ms: row.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Raw chronological listen log (newest first) used by the TasteModel and DailyMixes engine.
    pub fn list_play_history(&self, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at, p.heard, COALESCE(s.is_video, 0) AS is_video, p.rowid
             FROM plays p JOIN songs s ON p.id = s.id
             ORDER BY p.at DESC, p.rowid DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(PlayEntry {
                track: row_to_track(row)?,
                played_at_ms: row.get(8)?,
                heard_ms: row.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Measured listening time by song for an acoustic listening profile.
    pub fn replay_sound_weights(&self, since_ms: i64) -> DbResult<Vec<(String, f64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, SUM(MAX(heard, 0)) / 180000.0
             FROM plays WHERE at >= ?1 AND heard > 0 GROUP BY id",
        )?;
        let rows = stmt.query_map([since_ms], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_listening_timestamps(&self) -> DbResult<Vec<i64>> {
        let mut stmt = self.conn.prepare("SELECT at FROM replay_plays ORDER BY at DESC")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn cached_track_album(&self, id: &str) -> DbResult<Option<(String, String)>> {
        Ok(self.conn.query_row(
            "SELECT album, album_id FROM songs WHERE id = ?1 AND album IS NOT NULL AND album != '' AND album_id IS NOT NULL AND album_id != ''",
            [id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?)
    }

    pub fn play_identities_since(&self, since_ms: i64) -> DbResult<Vec<(String, i64)>> {
        let mut stmt = self.conn.prepare("SELECT id, at FROM replay_plays WHERE at >= ?1")?;
        let rows = stmt.query_map([since_ms], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Only local listening events may be published back to linked devices.
    pub fn list_local_play_history(&self, since_ms: i64, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at, p.heard, COALESCE(s.is_video, 0)
             FROM plays p JOIN songs s ON p.id = s.id
             WHERE p.origin_device IS NULL AND COALESCE(p.from_account, 0) = 0 AND p.heard IS NOT NULL AND p.at >= ?1
             ORDER BY p.at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![since_ms, limit as i64], |row| Ok(PlayEntry {
            track: row_to_track(row)?, played_at_ms: row.get(8)?, heard_ms: row.get(9)?,
        }))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// The account estimates originated on this peer and may be shared inside its linked group.
    pub fn list_local_account_history(&self, since_ms: i64, limit: usize) -> DbResult<Vec<PlayEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    p.at, p.heard, COALESCE(s.is_video, 0)
             FROM plays p JOIN songs s ON p.id = s.id
             WHERE p.origin_device IS NULL AND COALESCE(p.from_account,0) = 1 AND p.at >= ?1
             ORDER BY p.at DESC LIMIT ?2"
        )?;
        let rows = stmt.query_map(params![since_ms, limit as i64], |row| Ok(PlayEntry {
            track: row_to_track(row)?, played_at_ms: row.get(8)?, heard_ms: row.get(9)?,
        }))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Account estimates are lower confidence than actual listens. Deduplicate within
    /// the same conservative day window and keep the earliest estimate consistently.
    pub fn merge_device_account_plays(&mut self, device: &str, entries: &[PlayEntry]) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        for entry in entries {
            let actual: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM replay_plays WHERE id = ?1 AND COALESCE(from_account,0) = 0 AND at > ?2 - 86400000 AND at < ?2 + 86400000)",
                params![entry.track.id, entry.played_at_ms], |row| row.get(0))?;
            if actual { continue; }
            Self::upsert_song_on(&tx, &entry.track)?;
            let existing = tx.query_row(
                "SELECT rowid, at, COALESCE(heard,0) FROM plays WHERE id = ?1 AND from_account = 1 AND at > ?2 - 86400000 AND at < ?2 + 86400000 ORDER BY at ASC LIMIT 1",
                params![entry.track.id,entry.played_at_ms], |row| Ok((row.get::<_,i64>(0)?,row.get::<_,i64>(1)?,row.get::<_,i64>(2)?))).optional()?;
            let heard = entry.heard_ms.unwrap_or(0).max(0);
            if let Some((rowid, at, previous_heard)) = existing {
                if entry.played_at_ms < at {
                    tx.execute("UPDATE plays SET at = ?2, heard = ?3, origin_device = ?4 WHERE rowid = ?1",
                        params![rowid,entry.played_at_ms,heard.max(previous_heard),device])?;
                } else if heard > previous_heard {
                    tx.execute("UPDATE plays SET heard = ?2 WHERE rowid = ?1", params![rowid,heard])?;
                }
            } else {
                tx.execute("INSERT INTO plays(id,at,heard,origin_device,from_account) VALUES (?1,?2,?3,?4,1)",
                    params![entry.track.id,entry.played_at_ms,heard,device])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Merge authenticated device history without re-publishing imported plays.
    pub fn merge_device_plays(&mut self, device: &str, entries: &[PlayEntry]) -> DbResult<()> {
        let tx = self.conn.transaction()?;
        for entry in entries {
            let known = tx.query_row("SELECT 1 FROM songs WHERE id = ?1", [&entry.track.id], |row| row.get::<_, i64>(0)).optional()?.is_some();
            if !known { Self::upsert_song_on(&tx, &entry.track)?; }
            let changed = tx.execute(
                "UPDATE plays SET heard = MAX(COALESCE(heard, 0), ?3)
                 WHERE id = ?1 AND at = ?2 AND origin_device = ?4 AND COALESCE(from_account,0) = 0",
                params![entry.track.id, entry.played_at_ms, entry.heard_ms.unwrap_or(0).max(0), device],
            )?;
            if changed == 0 {
                tx.execute("INSERT INTO plays(id, at, heard, origin_device) VALUES (?1, ?2, ?3, ?4)",
                    params![entry.track.id, entry.played_at_ms, entry.heard_ms, device])?;
            }
            // A dated account-history approximation should not count again when the linked device supplies the actual listen.
            tx.execute("DELETE FROM plays WHERE id = ?1 AND from_account = 1 AND at > ?2 - 86400000 AND at < ?2 + 86400000", params![entry.track.id, entry.played_at_ms])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_latest_play_heard(&self, video_id: &str, heard_ms: i64) -> DbResult<()> {
        self.conn.execute(
            "UPDATE plays SET heard = ?2
             WHERE rowid = (
                 SELECT rowid FROM plays WHERE id = ?1 AND origin_device IS NULL AND from_account = 0 ORDER BY at DESC LIMIT 1
             )",
            params![video_id, heard_ms],
        )?;
        Ok(())
    }

    pub fn replay_stats(&self, since_ms: i64) -> DbResult<ReplayStats> {
        self.replay_stats_with_estimates(since_ms, false)
    }

    /// Replay reports measured time. Wrapped estimates otherwise untimed listens using the same fallback as Android.
    pub fn replay_stats_with_estimates(&self, since_ms: i64, estimate_missing: bool) -> DbResult<ReplayStats> {
        let estimated_duration = |length: Option<&str>| -> i64 {
            if estimate_missing { length.and_then(sonora_model::parse_duration_ms).map(|ms| ms as i64).unwrap_or(180_000) } else { 0 }
        };
        let (total_plays_i, unique_tracks_i): (i64, i64) = self.conn.query_row(
            "SELECT COUNT(*), COUNT(DISTINCT id)
             FROM replay_plays WHERE at >= ?1",
            params![since_ms],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.artist, s.cover, s.length, s.album, s.album_id, s.artist_id,
                    COUNT(*) AS cnt, COALESCE(SUM(MAX(COALESCE(p.heard, 0), 0)), 0) AS heard_sum,
                    SUM(CASE WHEN COALESCE(p.heard, 0) <= 0 THEN 1 ELSE 0 END) AS untimed
             FROM replay_plays p JOIN songs s ON p.id = s.id
             WHERE p.at >= ?1
             GROUP BY p.id
             ORDER BY cnt DESC, heard_sum DESC",
        )?;
        let mut top_tracks: Vec<ReplayTrackCount> = stmt
            .query_map(params![since_ms], |row| {
                let track = row_to_track(row)?;
                let heard: i64 = row.get(9)?;
                let untimed: i64 = row.get(10)?;
                let total_heard_ms = heard + untimed * estimated_duration(track.duration_text.as_deref());
                Ok(ReplayTrackCount {
                    track,
                    play_count: row.get::<_, i64>(8)?.max(0) as usize,
                    total_heard_ms,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        top_tracks.sort_by(|a,b| b.play_count.cmp(&a.play_count).then_with(|| b.total_heard_ms.cmp(&a.total_heard_ms)).then_with(|| a.track.id.cmp(&b.track.id)));
        top_tracks.truncate(25);

        let mut habits = sonora_model::ReplayListeningHabits::default();
        let primary_name = |raw: &str| raw.split(',').next().unwrap_or_default().split(" & ").next().unwrap_or_default().trim().to_string();
        let mut first_artist_seen = HashMap::<String, i64>::new();
        let mut first_artist_stmt = self.conn.prepare("SELECT s.artist, MIN(p.at) FROM replay_plays p JOIN songs s ON p.id = s.id GROUP BY s.artist")?;
        for row in first_artist_stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))? {
            let (artist, at) = row?;
            let key = primary_name(&artist).to_lowercase();
            if !key.is_empty() { first_artist_seen.entry(key).and_modify(|old| *old = (*old).min(at)).or_insert(at); }
        }
        habits.known_artists = first_artist_seen.len();
        if first_artist_seen.values().any(|at| *at < since_ms) {
            habits.new_artists = Some(first_artist_seen.values().filter(|at| **at >= since_ms).count());
        }
        habits.first_listens = self.conn.query_row(
            "SELECT COUNT(*) FROM (SELECT MIN(at) AS first_at FROM replay_plays GROUP BY id) WHERE first_at >= ?1",
            [since_ms], |row| row.get(0),
        )?;
        habits.repeat_plays = self.conn.query_row(
            "SELECT COALESCE(SUM(play_count), 0) FROM (
                SELECT COUNT(*) AS play_count FROM replay_plays WHERE at >= ?1 GROUP BY id HAVING COUNT(*) >= 5
            )",
            [since_ms], |row| row.get(0),
        )?;
        let mut hour_buckets = vec![0u32; 24];
        let mut total_heard_ms = 0i64;
        let mut hour_heard_ms = vec![0i64; 24];
        let mut weekday_heard_ms = vec![0i64; 7];
        let mut daily_heard_ms = std::collections::BTreeMap::new();
        let mut active_days = 0usize;
        let mut longest_streak_days = 0usize;
        let mut cur_streak = 0usize;
        let mut prev_day: Option<i64> = None;
        let mut time_stmt = self.conn.prepare(
            "SELECT CAST(strftime('%H', at / 1000, 'unixepoch', 'localtime') AS INTEGER),
                    CAST(julianday(date(p.at / 1000, 'unixepoch', 'localtime')) AS INTEGER),
                    p.at, p.heard, s.length,
                    CAST(strftime('%w', p.at / 1000, 'unixepoch', 'localtime') AS INTEGER),
                    date(p.at / 1000, 'unixepoch', 'localtime'), COALESCE(p.from_account, 0)
             FROM replay_plays p LEFT JOIN songs s ON p.id = s.id
             WHERE p.at >= ?1
             ORDER BY p.at ASC",
        )?;
        let time_rows = time_stmt.query_map(params![since_ms], |row| {
            Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, Option<i64>>(1)?,
                row.get::<_, i64>(2)?, row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<String>>(4)?, row.get::<_, Option<i64>>(5)?, row.get::<_, Option<String>>(6)?, row.get::<_, i64>(7)?))
        })?;
        let mut last_session_end: Option<i64> = None;
        for r in time_rows {
            let (hr_opt, day_opt, at, heard, length, weekday, date, from_account) = r?;
            let estimated_ms = heard.filter(|ms| *ms > 0).unwrap_or_else(|| estimated_duration(length.as_deref()));
            total_heard_ms += estimated_ms;
            if let Some(weekday) = weekday.filter(|day| (0..7).contains(day)) {
                weekday_heard_ms[((weekday + 6) % 7) as usize] += estimated_ms;
            }
            if let Some(date) = date {
                *daily_heard_ms.entry(date).or_insert(0) += estimated_ms;
            }
            if matches!(weekday, Some(0 | 6)) { habits.weekend_plays += 1; }
            if last_session_end.is_none_or(|end| at.saturating_sub(end) >= 30 * 60_000) {
                habits.sessions += 1;
            }
            let heard_ms = if from_account != 0 { 0 } else { heard.unwrap_or(0).max(0) };
            habits.measured_listening_ms += heard_ms;
            last_session_end = Some(last_session_end.unwrap_or(at).max(at.saturating_add(heard_ms)));
            if heard_ms > 0 {
                habits.timed_plays += 1;
                if heard_ms < 30_000 { habits.skipped_plays += 1; }
                if let Some(duration) = length.as_deref().and_then(sonora_model::parse_duration_ms) {
                    if duration > 0 && (heard_ms as u64 >= duration * 8 / 10 || heard_ms as u64 >= duration.saturating_sub(15_000)) {
                        habits.finished_plays += 1;
                    }
                }
            }
            if let Some(hr) = hr_opt
                && (0..24).contains(&hr)
            {
                hour_buckets[hr as usize] += 1;
                hour_heard_ms[hr as usize] += estimated_ms;
            }
            if let Some(day) = day_opt {
                match prev_day {
                    None => {
                        active_days = 1;
                        cur_streak = 1;
                        longest_streak_days = 1;
                    }
                    Some(prev) if day != prev => {
                        active_days += 1;
                        if day == prev + 1 {
                            cur_streak += 1;
                        } else {
                            cur_streak = 1;
                        }
                        longest_streak_days = longest_streak_days.max(cur_streak);
                    }
                    Some(_) => {}
                }
                prev_day = Some(day);
            }
        }

        let mut agg_stmt = self.conn.prepare(
            "SELECT s.artist, s.artist_id, s.cover, s.album, s.album_id, COUNT(*) AS cnt,
                    COALESCE(SUM(MAX(COALESCE(p.heard, 0), 0)), 0),
                    SUM(CASE WHEN COALESCE(p.heard, 0) <= 0 THEN 1 ELSE 0 END), s.length
             FROM replay_plays p JOIN songs s ON p.id = s.id
             WHERE p.at >= ?1
             GROUP BY p.id",
        )?;
        let mut primary_artist_counts: HashMap<String, usize> = HashMap::new();
        let mut artist_counts: HashMap<String, (Option<String>, usize, Option<String>, i64)> = HashMap::new();
        let mut album_counts: HashMap<String, (Option<String>, String, Option<String>, usize, i64)> = HashMap::new();
        let agg_rows = agg_stmt.query_map(params![since_ms], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?.max(0) as usize,
                row.get::<_, i64>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })?;
        for r in agg_rows {
            let (artist_raw, artist_id, cover, album_opt, album_id, cnt, heard_sum, untimed, length) = r?;
            let heard_sum = heard_sum + untimed * estimated_duration(length.as_deref());
            let artist = primary_name(&artist_raw);
            if !artist.is_empty() {
                *primary_artist_counts.entry(artist.to_lowercase()).or_default() += cnt;
                let entry = artist_counts
                    .entry(artist)
                    .or_insert_with(|| (artist_id.clone(), 0, cover.clone(), 0));
                entry.1 += cnt;
                entry.3 += heard_sum;
                if entry.0.is_none() {
                    entry.0 = artist_id.clone();
                }
                if entry.2.is_none() {
                    entry.2 = cover.clone();
                }
            }
            if let Some(alb) = album_opt.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                let entry = album_counts
                    .entry(alb)
                    .or_insert_with(|| (album_id.clone(), artist_raw.clone(), cover.clone(), 0, 0));
                entry.3 += cnt;
                entry.4 += heard_sum;
                if entry.0.is_none() {
                    entry.0 = album_id.clone();
                }
                if entry.2.is_none() {
                    entry.2 = cover.clone();
                }
            }
        }
        let mut primary_counts: Vec<_> = primary_artist_counts.into_values().collect();
        primary_counts.sort_unstable_by(|a, b| b.cmp(a));
        habits.top_artist_plays = primary_counts.into_iter().take(5).sum();
        let unique_artists = artist_counts.len();
        let mut top_artists: Vec<ReplayArtistCount> = artist_counts
            .into_iter()
            .map(|(artist, (artist_id, play_count, thumbnail_url, total_heard_ms))| ReplayArtistCount {
                artist,
                artist_id,
                play_count,
                thumbnail_url,
                total_heard_ms,
            })
            .collect();
        top_artists.sort_by(|a, b| b.play_count.cmp(&a.play_count).then_with(|| b.total_heard_ms.cmp(&a.total_heard_ms)).then_with(|| a.artist.cmp(&b.artist)));
        top_artists.truncate(25);

        let unique_albums = album_counts.len();
        let mut top_albums: Vec<sonora_model::ReplayAlbumCount> = album_counts
            .into_iter()
            .map(|(title, (album_id, artist, thumbnail_url, play_count, total_heard_ms))| sonora_model::ReplayAlbumCount {
                title,
                album_id,
                artist,
                thumbnail_url,
                play_count,
                total_heard_ms,
            })
            .collect();
        top_albums.sort_by(|a, b| b.play_count.cmp(&a.play_count).then_with(|| b.total_heard_ms.cmp(&a.total_heard_ms)).then_with(|| a.title.cmp(&b.title)));
        top_albums.truncate(25);

        Ok(ReplayStats {
            total_plays: total_plays_i.max(0) as usize,
            unique_tracks: unique_tracks_i.max(0) as usize,
            unique_artists,
            active_days,
            longest_streak_days,
            total_heard_ms,
            hour_buckets,
            hour_heard_ms,
            weekday_heard_ms,
            daily_heard_ms,
            unique_albums,
            top_tracks,
            top_artists,
            top_albums,
            habits,
            engine: None,
        })
    }
}
