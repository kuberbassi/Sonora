    use super::*;

    #[test]
    fn session_cookie_overrides_persisted_cookie_without_writing_it() {
        let dir = std::env::temp_dir().join(format!("sonora_session_{}_{}", std::process::id(), now_ms()));
        let core = SonoraCore::open(&dir).unwrap();
        core.set_ytm_cookie(Some("desktop-cookie")).unwrap();
        core.set_ytm_session_cookie(Some("android-cookie")).unwrap();
        assert_eq!(core.ytm_cookie().unwrap().as_deref(), Some("android-cookie"));
        assert_eq!(core.db.lock().unwrap().get_setting("ytm_cookie").unwrap().as_deref(), Some("desktop-cookie"));
        assert!(core.snapshot().unwrap().ytm_signed_in);
        core.set_ytm_session_cookie(None).unwrap();
        assert_eq!(core.ytm_cookie().unwrap(), None);
        assert!(!core.snapshot().unwrap().ytm_signed_in);
        assert_eq!(core.db.lock().unwrap().get_setting("ytm_cookie").unwrap().as_deref(), Some("desktop-cookie"));
        drop(core);
        let reopened = SonoraCore::open(&dir).unwrap();
        assert_eq!(reopened.ytm_cookie().unwrap().as_deref(), Some("desktop-cookie"));
        drop(reopened);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn session_subsonic_switch_and_disconnect_do_not_write_persisted_server() {
        let dir = std::env::temp_dir().join(format!("sonora_subsonic_session_{}_{}", std::process::id(), now_ms()));
        let core = SonoraCore::open(&dir).unwrap();
        let server = |host: &str| SubsonicServerConfig {
            url: format!("https://{host}.example"), user: "listener".into(), token: "token".into(),
            salt: "salt".into(), server_type: None,
        };
        core.sync_subsonic_config(Some(&server("stored"))).unwrap();
        core.sync_subsonic_session_config(Some(&server("first"))).unwrap();
        assert!(core.subsonic_stream_url("subsonic:track").unwrap().starts_with("https://first.example/"));
        core.sync_subsonic_session_config(Some(&server("second"))).unwrap();
        assert!(core.subsonic_stream_url("subsonic:track").unwrap().starts_with("https://second.example/"));
        assert_eq!(core.db.lock().unwrap().get_subsonic_server().unwrap().unwrap().url, "https://stored.example");
        core.sync_subsonic_session_config(None).unwrap();
        assert!(!core.subsonic_status().unwrap().connected);
        assert!(core.subsonic_stream_url("subsonic:track").is_err());
        drop(core);
        let reopened = SonoraCore::open(&dir).unwrap();
        assert!(reopened.subsonic_stream_url("subsonic:track").unwrap().starts_with("https://stored.example/"));
        drop(reopened);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn updating_seen_releases_never_recreates_an_unfollowed_artist() {
        let dir = std::env::temp_dir().join(format!("sonora_known_{}_{}", std::process::id(), now_ms()));
        let core = SonoraCore::open(&dir).unwrap();
        core.follow_artist("UCtest", "Artist", None, vec!["old".into()]).unwrap();
        core.update_followed_known("UCtest", &["new".into()]).unwrap();
        assert_eq!(core.list_followed_artists().unwrap()[0].known_release_ids, vec!["new"]);
        core.unfollow_artist("UCtest").unwrap();
        core.update_followed_known("UCtest", &["late".into()]).unwrap();
        assert!(core.list_followed_artists().unwrap().is_empty());
        drop(core);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn mk(id: &str, artist: &str) -> Track {
        Track {
            id: id.into(),
            title: format!("Song {id}"),
            artist: artist.into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(180_000),
            duration_text: Some("3:00".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[tokio::test]
    async fn core_initializes_persists_config_likes_queue_and_sleep_timer() {
        let dir = std::env::temp_dir().join(format!("sonora_core_rt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let core = SonoraCore::open(&dir).unwrap();
        let (active, snap) = core
            .play_tracks(vec![mk("t1", "Arijit Singh"), mk("t2", "Badshah")], 0, None, false)
            .unwrap();
        assert_eq!(active.unwrap().id, "t1");
        assert_eq!(snap.items.len(), 2);

        core.set_liked(&mk("t1", "Arijit Singh"), true).unwrap();
        let liked = core.db.lock().unwrap().liked_ids().unwrap();
        assert!(liked.contains("t1"));

        let timer = core
            .set_sleep_timer(SleepTimerState::start_minutes(15, 1_000_000))
            .unwrap();
        assert!(matches!(timer, SleepTimerState::UntilEpochMs { .. }));

        let mut cfg = core.get_config().await;
        cfg.country_code = "IN".into();
        let saved = core.save_config(cfg).await.unwrap();
        assert_eq!(saved.country_code, "IN");

        drop(core);
        let reopened = SonoraCore::open(&dir).unwrap();
        assert_eq!(reopened.get_config().await.country_code, "IN");
        assert!(reopened.db.lock().unwrap().liked_ids().unwrap().contains("t1"));

        reopened
            .record_song_traits("t1", SongTraits::new(Some(128.0), Some(8), Some(true), 0.75, 1))
            .unwrap();
        let reopened_snap = reopened.snapshot_async().await.unwrap();
        assert_eq!(reopened_snap.queue.items.len(), 2);
        assert_eq!(reopened_snap.player.status, PlaybackStatus::Paused);
        let preload = reopened.evaluate_queue_preload(true, false).unwrap();
        assert_eq!(preload.high_bitrate_indices, vec![0]);

        let loaded_traits = SonoraCore::open(&dir)
            .unwrap()
            .get_song_traits("t1")
            .unwrap();
        assert_eq!(loaded_traits.and_then(|t| t.camelot), Some(8));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn backup_v2_exports_restores_clean_and_merges_idempotently_with_wrapped_totals() {
        let src_dir = std::env::temp_dir().join(format!("sonora_bak_src_{}", std::process::id()));
        let dst_dir = std::env::temp_dir().join(format!("sonora_bak_dst_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&src_dir);
        let _ = std::fs::remove_dir_all(&dst_dir);

        let src = SonoraCore::open(&src_dir).unwrap();
        let t1 = mk("vid00000001", "Arijit Singh");
        let t2 = mk("vid00000002", "Halsey");
        let t3 = mk("vid00000003", "Alan Walker");

        {
            let mut db = src.db.lock().unwrap();
            db.set_liked(&t1, true, 1_750_000_000_000).unwrap();
            db.set_liked(&t2, true, 1_760_000_000_000).unwrap();
            db.create_playlist_folder("fld_1", "Workout", None, 1_700_000_000_000).unwrap();
            db.create_playlist("pl_1", "Late Night").unwrap();
            db.update_playlist_details(
                "pl_1",
                Some("Late Night"),
                Some("Atmospheric picks"),
                Some("https://example.com/pl.jpg"),
                1_790_000_000_000,
            ).unwrap();
            db.move_playlist_to_folder("pl_1", Some("fld_1"), 1_790_000_000_000).unwrap();
            db.set_playlist_pinned("pl_1", true, 1_790_000_000_000).unwrap();
            db.replace_playlist_tracks("pl_1", &[t2.clone(), t1.clone()]).unwrap();
            db.upsert_followed_artist(&FollowedArtist {
                browse_id: "UC_ARTIST_1".into(),
                name: "Halsey".into(),
                thumbnail_url: Some("https://example.com/halsey.jpg".into()),
                known_release_ids: vec!["MPRE_1".into()],
                followed_at_ms: 1_740_000_000_000,
            }).unwrap();
            db.upsert_spotify_sync(&SpotifySyncLink {
                id: "sp_link_1".into(),
                source_url: "https://open.spotify.com/playlist/xyz".into(),
                title: "Spotify Import".into(),
                local_playlist_id: "pl_1".into(),
                auto_sync: true,
                last_synced_at_ms: 1_790_000_000_000,
                track_count: 2,
                cover_url: None,
                folder_name: Some("Workout".into()),
                owner_name: Some("Kuber".into()),
                revision: Some("rev42".into()),
                source_count: Some(2),
                unmatched_tracks: vec![],
            }).unwrap();
            // Multi-year play history (2024, 2025, 2026) totaling 12 qualified minutes
            db.record_play(&t1, 1_710_000_000_000, Some(180_000)).unwrap(); // 3 min (2024)
            db.record_play(&t2, 1_745_000_000_000, Some(240_000)).unwrap(); // 4 min (2025)
            db.record_play(&t3, 1_790_000_000_000, Some(300_000)).unwrap(); // 5 min (2026)
            // Short 5-second skip should NOT count toward Wrapped minutes
            db.record_play(&t3, 1_791_000_000_000, Some(5_000)).unwrap();
        }
        let mut cfg = src.get_config().await;
        cfg.country_code = "IN".into();
        let _ = src.save_config(cfg).await.unwrap();

        let exported = src.export_backup_json().await.unwrap();
        // Credentials must never appear in exported backup JSON
        assert!(!exported.contains("ytm_cookie"));
        assert!(!exported.contains("spotify_sp_dc"));

        // Corrupt copy must be rejected
        let tampered = exported.replace("Atmospheric picks", "Tampered picks");
        assert!(src.preview_backup_import(&tampered).is_err());

        // Restore into a clean installation
        let dst = SonoraCore::open(&dst_dir).unwrap();
        let preview = dst.preview_backup_import(&exported).unwrap();
        assert_eq!(preview.incoming.schema_version, 2);
        assert!(preview.incoming.checksum_verified);
        assert_eq!(preview.incoming.liked_count, 2);
        assert_eq!(preview.incoming.folder_count, 1);
        assert_eq!(preview.incoming.playlist_count, 1);
        assert_eq!(preview.incoming.playlist_track_count, 2);
        assert_eq!(preview.incoming.play_history_count, 4);
        assert_eq!(preview.incoming.spotify_sync_count, 1);
        assert_eq!(preview.incoming_wrapped_minutes, 12);
        assert_eq!(preview.current_wrapped_minutes, 0);

        let report = dst.restore_backup_json(&exported, true).await.unwrap();
        assert_eq!(report.liked_applied, 2);
        assert_eq!(report.folders_applied, 1);
        assert_eq!(report.playlists_applied, 1);
        assert_eq!(report.playlist_tracks_applied, 2);
        assert_eq!(report.play_history_applied, 4);
        assert_eq!(report.spotify_syncs_applied, 1);
        assert_eq!(report.wrapped_minutes_before, 0);
        assert_eq!(report.wrapped_minutes_after, 12);
        let snap_path = report.pre_restore_snapshot.clone().expect("pre-restore snapshot");
        assert!(std::path::Path::new(&snap_path).is_file());
        let snap_db = sonora_db::SonoraDb::open(std::path::Path::new(&snap_path)).unwrap();
        snap_db.verify_integrity().unwrap();
        drop(snap_db);
        assert_eq!(dst.get_config().await.country_code, "IN");

        // Verify exact playlist track order, metadata, folder, pinning, and history
        {
            let db = dst.db.lock().unwrap();
            db.verify_integrity().unwrap();
            let ordered = db.list_playlist_tracks("pl_1").unwrap();
            assert_eq!(ordered.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["vid00000002", "vid00000001"]);
            let pls = db.list_playlists().unwrap();
            assert_eq!(pls[0].description.as_deref(), Some("Atmospheric picks"));
            assert!(pls[0].pinned);
            assert_eq!(pls[0].folder_id.as_deref(), Some("fld_1"));
            assert_eq!(db.list_spotify_syncs().unwrap()[0].revision.as_deref(), Some("rev42"));
            let liked_order = db.list_liked_with_timestamps().unwrap();
            assert_eq!(liked_order[0].0.id, "vid00000002");
            assert_eq!(liked_order[1].0.id, "vid00000001");
            assert_eq!(db.list_all_play_history().unwrap().len(), 4);
        }

        // Repeated merge import must be 100% idempotent with zero duplication
        let merge_report = dst.restore_backup_json(&exported, false).await.unwrap();
        assert_eq!(merge_report.liked_applied, 0);
        assert_eq!(merge_report.playlist_tracks_applied, 0);
        assert_eq!(merge_report.play_history_applied, 0);
        assert_eq!(merge_report.wrapped_minutes_after, 12);
        assert!(merge_report.skipped_duplicates >= 8);

        let _ = std::fs::remove_dir_all(&src_dir);
        let _ = std::fs::remove_dir_all(&dst_dir);
    }

    #[tokio::test]
    async fn persisted_queue_survives_reopen_paused_and_previous_restart_preserves_status() {
        let dir = std::env::temp_dir().join(format!(
            "sonora_core_queue_persist_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);

        {
            let core = SonoraCore::open(&dir).expect("open core");
            core.play_tracks_with_options(
                vec![mk("t1", "A"), mk("t2", "B"), mk("t3", "C")],
                1,
                Some("PL_PERSIST".into()),
                false,
                false,
                false,
                11,
            )
            .unwrap();
            core.enqueue_next(vec![mk("t_next", "N")]).unwrap();
            core.set_playback_status(PlaybackStatus::Playing, Some(45_000))
                .unwrap();

            // Restarting current track past 3s preserves Playing status and resets position to 0.
            let (outcome, snap) = core.previous_track(45_000).unwrap();
            assert!(matches!(outcome, StepPreviousOutcome::RestartCurrent(_)));
            let st = core.player_state().unwrap();
            assert_eq!(st.status, PlaybackStatus::Playing);
            assert_eq!(st.position_ms, 0);
            assert_eq!(st.epoch, snap.epoch);

            core.set_playback_status(PlaybackStatus::Paused, Some(45_000))
                .unwrap();
        }

        let reopened = SonoraCore::open(&dir).expect("reopen core");
        let snap = reopened.snapshot_async().await.expect("snapshot");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(snap.queue.items.len(), 4);
        assert_eq!(snap.queue.current_index, Some(1));
        assert_eq!(snap.queue.items[1].track.id, "t2");
        assert_eq!(snap.queue.items[2].track.id, "t_next");
        assert_eq!(snap.player.status, PlaybackStatus::Paused);
        assert_eq!(snap.player.position_ms, 45_000);
        assert!(snap.queue.epoch >= 1);
        assert!(snap.queue.revision >= 1);
    }

    #[tokio::test]
    async fn android_backup_restores_on_windows_and_corrupt_backup_leaves_db_untouched() {
        let dir = std::env::temp_dir().join(format!(
            "sonora_android_to_win_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let core = SonoraCore::open(&dir).expect("open core");

        let android_backup = r#"{
            "app": "Sonora",
            "version": 1,
            "settings": {"theme": "dark"},
            "history": [
                {"videoId": "vid00000010", "title": "Night Drive", "artist": "Artist X", "durationText": "3:00", "playedAt": 1790000000000, "listenedMs": 180000, "fromAccount": false}
            ],
            "library": {
                "liked": [{"videoId": "vid00000010", "title": "Night Drive", "artist": "Artist X", "durationText": "3:00"}],
                "playlists": [
                    {"id": "apl_mix", "name": "Mobile Mix", "createdAt": 1789000000000, "songs": [{"videoId": "vid00000010", "title": "Night Drive", "artist": "Artist X", "durationText": "3:00"}]}
                ]
            }
        }"#;

        let report = core.restore_backup_json(android_backup, true).await.expect("restore android");
        assert_eq!(report.liked_applied, 1);
        assert_eq!(report.playlists_applied, 1);
        assert_eq!(report.play_history_applied, 1);
        assert_eq!(report.wrapped_minutes_after, 3);

        // Tampered or truncated backup must fail without touching existing restored data.
        assert!(core.restore_backup_json(r#"{"app":"Sonora","version":1"#, true).await.is_err());
        let db = core.db.lock().unwrap();
        assert_eq!(db.liked_ids().unwrap().len(), 1);
        assert_eq!(db.list_playlists().unwrap().len(), 1);
        assert_eq!(db.list_all_play_history().unwrap().len(), 1);
        drop(db);

        // Repeated merge is idempotent (zero duplicate rows).
        let merge = core.restore_backup_json(android_backup, false).await.expect("merge android");
        assert_eq!(merge.liked_applied, 0);
        assert_eq!(merge.play_history_applied, 0);
        assert_eq!(merge.wrapped_minutes_after, 3);

        // Explicit playlist position 0 must survive when other playlists have non-zero positions.
        let mut exported_doc = core.export_backup_document().await.unwrap();
        exported_doc.playlists.push(crate::backup::BackupPlaylist {
            id: "apl_two".into(),
            name: "Second".into(),
            position: 2,
            description: None,
            cover_url: None,
            folder_id: None,
            folder_name: None,
            source: None,
            owner_name: None,
            spotify_revision: None,
            pinned: false,
            pin_position: 0,
            updated_at_ms: 1789000000001,
            tracks: vec![],
        });
        exported_doc.playlists[0].position = 0;
        let stamped = crate::backup::serialize_backup(&exported_doc).unwrap();
        core.restore_backup_json(&stamped, true).await.unwrap();
        let restored_pls = core.db.lock().unwrap().list_playlists().unwrap();
        let p0 = restored_pls.iter().find(|p| p.id == "apl_mix").unwrap();
        let p2 = restored_pls.iter().find(|p| p.id == "apl_two").unwrap();
        assert_eq!(p0.position, 0);
        assert_eq!(p2.position, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
