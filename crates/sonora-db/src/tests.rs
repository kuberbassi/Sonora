    use super::*;

    fn sample_track(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: "Unknown Brain, Chris Linton".into(),
            artist_id: Some("UCartist1".into()),
            album_name: Some("NCS".into()),
            album_id: Some("MPREb_1".into()),
            duration_ms: Some(185_000),
            duration_text: Some("3:05".into()),
            thumbnail_url: Some(format!("https://lh3.googleusercontent.com/{id}=w544-h544-l90-rj")),
            is_explicit: false,
            queue_source: None,
            is_video: false,
        }
    }

    #[test]
    fn legacy_follow_migration_is_atomic_idempotent_and_preserves_existing_rows() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let artist = |id: &str, name: &str| FollowedArtist {
            browse_id: id.into(), name: name.into(), thumbnail_url: None,
            known_release_ids: vec!["release-1".into()], followed_at_ms: 123,
        };
        let mut existing = artist("existing", "Rust");
        existing.known_release_ids = vec!["rust-release".into()];
        db.upsert_followed_artist(&existing).unwrap();
        db.conn.execute_batch("CREATE TRIGGER fail_follow_import BEFORE INSERT ON followed_artists WHEN NEW.browse_id = 'fail' BEGIN SELECT RAISE(ABORT, 'test failure'); END;").unwrap();
        assert!(db.migrate_android_followed_artists(&[artist("new", "New"), artist("fail", "Fail")]).is_err());
        assert_eq!(db.list_followed_artists().unwrap().len(), 1);
        db.conn.execute_batch("DROP TRIGGER fail_follow_import;").unwrap();
        assert_eq!(db.migrate_android_followed_artists(&[artist("existing", "Old"), artist("new", "New")]).unwrap(), true);
        let entries = db.list_followed_artists().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries.iter().find(|a| a.browse_id == "existing").unwrap().name, "Rust");
        assert_eq!(entries.iter().find(|a| a.browse_id == "existing").unwrap().known_release_ids, vec!["rust-release", "release-1"]);
        assert_eq!(entries.iter().find(|a| a.browse_id == "new").unwrap().followed_at_ms, 123);
        db.remove_followed_artist("new").unwrap();
        assert_eq!(db.migrate_android_followed_artists(&[artist("new", "New")]).unwrap(), false);
        assert_eq!(db.list_followed_artists().unwrap().len(), 1);
    }

    #[test]
    fn migrates_legacy_schema_without_new_columns() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE songs(id TEXT PRIMARY KEY, title TEXT NOT NULL, artist TEXT NOT NULL, cover TEXT, length TEXT);
             CREATE TABLE liked(id TEXT PRIMARY KEY, at INTEGER NOT NULL);
             CREATE TABLE plays(id TEXT NOT NULL, at INTEGER NOT NULL);
             CREATE TABLE playlists(id TEXT PRIMARY KEY, name TEXT NOT NULL, position INTEGER NOT NULL);
             CREATE TABLE playlist_songs(playlist TEXT NOT NULL, position INTEGER NOT NULL, id TEXT NOT NULL);
             CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO songs VALUES('v1', 'Old Song', 'Artist', NULL, '2:50');
             INSERT INTO plays VALUES('v1', 1000);",
        )
        .unwrap();

        let db = SonoraDb::init(conn).unwrap();
        let recent = db.list_recent(10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].track.title, "Old Song");
        assert_eq!(recent[0].heard_ms, None);
    }

    #[test]
    fn delayed_play_update_targets_original_listen() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "Superhero");
        db.record_play(&track, 1000, Some(30_000)).unwrap();
        db.record_play(&track, 2000, Some(5000)).unwrap();
        db.record_play(&track, 1000, Some(90_000)).unwrap();
        db.record_play(&track, 1000, Some(40_000)).unwrap();
        let rows = db.list_play_history(10).unwrap();
        assert_eq!(rows[0].heard_ms, Some(5000));
        assert_eq!(rows[1].heard_ms, Some(90_000));
        db.record_play(&track, 1000, Some(30_000)).unwrap();
        assert_eq!(db.list_play_history(10).unwrap().len(), 2);
        assert_eq!(db.list_recent(10).unwrap()[0].heard_ms, Some(5000));
    }

    #[test]
    fn android_history_migration_preserves_existing_and_is_idempotent() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "Superhero");
        db.record_play(&track, 1000, Some(90_000)).unwrap();
        let entries = vec![
            PlayEntry { track: track.clone(), played_at_ms: 1000, heard_ms: Some(30_000) },
            PlayEntry { track, played_at_ms: 2000, heard_ms: Some(40_000) },
        ];
        assert!(db.migrate_android_history(&entries).unwrap());
        assert!(!db.migrate_android_history(&entries).unwrap());
        let rows = db.list_play_history(10).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].heard_ms, Some(90_000));
    }

    #[test]
    fn imported_device_plays_are_idempotent_and_never_exported_as_local() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "Superhero");
        db.record_play(&track, 1000, Some(30_000)).unwrap();
        let entry = PlayEntry { track: track.clone(), played_at_ms: 1000, heard_ms: Some(90_000) };
        db.merge_device_plays("phone", &[entry.clone()]).unwrap();
        db.merge_device_plays("phone", &[PlayEntry { heard_ms: Some(40_000), ..entry }]).unwrap();
        db.record_play(&track, 1000, Some(50_000)).unwrap();
        assert_eq!(db.list_play_history(10).unwrap().len(), 2);
        let local = db.list_local_play_history(0, 10).unwrap();
        assert_eq!(local.len(), 1);
        assert_eq!(local[0].heard_ms, Some(50_000));
    }

    #[test]
    fn linked_history_replaces_account_echo_with_measured_play() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("echo", "A song");
        db.merge_remote_plays(&[(track.clone(), 1000)], 0).unwrap();
        db.merge_device_plays("phone", &[PlayEntry { track, played_at_ms: 3000, heard_ms: Some(93_000) }]).unwrap();
        let stats = db.replay_stats(0).unwrap();
        assert_eq!(stats.total_plays, 1);
        assert_eq!(stats.total_heard_ms, 93_000);
        assert_eq!(stats.active_days, 1);
        assert!(db.list_local_play_history(0, 10).unwrap().is_empty());
    }

    #[test]
    fn android_library_projection_preserves_native_rows_and_playlist_order() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let a = sample_track("songA", "A");
        let b = sample_track("songB", "B");
        let c = sample_track("songC", "C");
        db.create_playlist("native", "Native").unwrap();
        db.add_to_playlist("native", &c).unwrap();
        db.set_liked(&c, true, 10).unwrap();
        let mut projection = AndroidLibraryProjection {
            likes: vec![AndroidLibraryLike { track: a.clone(), liked_at_ms: 20 }],
            playlists: vec![AndroidLibraryPlaylist { id: "phone".into(), name: "Phone".into(), tracks: vec![b.clone(), a.clone()] }],
        };
        db.project_android_library(&projection).unwrap();
        db.project_android_library(&projection).unwrap();
        assert_eq!(db.list_playlist_tracks("phone").unwrap().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["songB", "songA"]);
        let conflict = AndroidLibraryProjection { likes: vec![], playlists: vec![AndroidLibraryPlaylist { id: "native".into(), name: "Conflict".into(), tracks: vec![a.clone()] }] };
        assert!(matches!(db.project_android_library(&conflict), Err(DbError::LibraryIdentityConflict)));
        assert_eq!(db.list_playlist_tracks("phone").unwrap().len(), 2);
        assert_eq!(db.list_playlist_tracks("native").unwrap()[0].id, "songC");
        projection.playlists[0].tracks = vec![a.clone(), b];
        projection.playlists[0].name = "Renamed".into();
        projection.likes.clear();
        db.project_android_library(&projection).unwrap();
        assert_eq!(db.list_playlist_tracks("phone").unwrap()[0].id, "songA");
        assert_eq!(db.list_liked().unwrap().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["songC"]);
        projection.playlists.clear();
        db.project_android_library(&projection).unwrap();
        assert_eq!(db.list_playlists().unwrap().len(), 1);
        assert_eq!(db.list_playlist_tracks("native").unwrap()[0].id, "songC");
        db.add_to_playlist("native", &c).unwrap();
        assert_eq!(db.list_playlist_tracks("native").unwrap().len(), 1);
    }

    #[test]
    fn playlist_append_preserves_first_occurrence_and_order() {
        let existing = vec!["a".into()];
        let incoming = vec!["a".into(), "b".into(), "b".into(), "c".into()];
        assert_eq!(unique_append_indices(&existing, &incoming), vec![1, 3]);
    }

    #[test]
    fn replay_qualifies_listens_and_merges_shared_account_estimates() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let track = sample_track("songA", "A");
        db.record_play(&track, 1000, None).unwrap();
        db.record_play(&track, 2000, Some(5000)).unwrap();
        assert_eq!(db.replay_stats(0).unwrap().total_plays,0);
        let estimate = PlayEntry { track:track.clone(), played_at_ms:3000, heard_ms:Some(180_000) };
        db.merge_device_account_plays("phone",&[estimate.clone()]).unwrap();
        db.merge_device_account_plays("phone",&[estimate]).unwrap();
        assert_eq!(db.replay_stats(0).unwrap().total_plays,1);
        db.merge_device_plays("phone",&[PlayEntry {track,played_at_ms:4000,heard_ms:Some(90_000)}]).unwrap();
        let stats = db.replay_stats(0).unwrap();
        assert_eq!(stats.total_plays,1);
        assert_eq!(stats.total_heard_ms,90_000);
    }

    #[test]
    fn manages_liked_playlists_and_deduplicated_history() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let a = sample_track("songA", "Superhero");
        let b = sample_track("songB", "Afterlight");

        db.set_liked(&a, true, 100).unwrap();
        db.set_liked(&b, true, 200).unwrap();
        assert_eq!(db.list_liked().unwrap().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["songB", "songA"]);

        db.set_liked(&b, false, 300).unwrap();
        assert!(db.liked_ids().unwrap().contains("songA"));
        assert!(!db.liked_ids().unwrap().contains("songB"));

        db.record_play(&a, 10_000, Some(95_000)).unwrap();
        let added = db
            .merge_remote_plays(&[(a.clone(), 12_000), (b.clone(), 20_000)], 60_000)
            .unwrap();
        assert_eq!(added, 1);
        assert_eq!(db.list_recent(10).unwrap().len(), 2);

        let stats = db.replay_stats(0).unwrap();
        assert_eq!(stats.total_plays, 2);
        assert_eq!(stats.unique_tracks, 2);
        assert_eq!(stats.unique_artists, 1);
        assert_eq!(stats.unique_albums, 1);
        assert_eq!(stats.hour_heard_ms.iter().sum::<i64>(), stats.total_heard_ms);
        assert_eq!(stats.weekday_heard_ms.iter().sum::<i64>(), stats.total_heard_ms);
        assert_eq!(stats.daily_heard_ms.values().sum::<i64>(), stats.total_heard_ms);
        assert_eq!(stats.top_artists[0].artist, "Unknown Brain");
        assert_eq!(stats.top_artists[0].total_heard_ms, stats.total_heard_ms);
        assert_eq!(stats.active_days, 1);
        assert_eq!(stats.longest_streak_days, 1);
        assert_eq!(stats.hour_buckets.len(), 24);
        assert_eq!(stats.hour_buckets.iter().sum::<u32>(), 2);
        assert_eq!(stats.habits.first_listens, 2);
        assert_eq!(stats.habits.timed_plays, 1);
        assert_eq!(stats.habits.measured_listening_ms, 95_000);
        assert_eq!(stats.total_heard_ms, 280_000);
        let wrapped = db.replay_stats_with_estimates(0, true).unwrap();
        assert_eq!(wrapped.total_heard_ms, 280_000);
        assert_eq!(wrapped.hour_heard_ms.iter().sum::<i64>(), wrapped.total_heard_ms);
        assert_eq!(stats.habits.sessions, 1);
        assert_eq!(stats.top_albums.first().map(|a| a.title.as_str()), Some("NCS"));

        db.create_playlist("pl1", "Gym").unwrap();
        db.add_to_playlist("pl1", &a).unwrap();
        db.add_to_playlist("pl1", &b).unwrap();
        let pls = db.list_playlists().unwrap();
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].track_count, 2);
        assert_eq!(pls[0].cover_url.as_deref(), a.thumbnail_url.as_deref());

        db.replace_playlist_tracks("pl1", &[b.clone()]).unwrap();
        assert_eq!(db.list_playlist_tracks("pl1").unwrap().len(), 1);

        db.upsert_spotify_sync(&SpotifySyncLink {
            id: "sp1".into(),
            source_url: "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M".into(),
            title: "Today's Top Hits".into(),
            local_playlist_id: "pl1".into(),
            auto_sync: true,
            last_synced_at_ms: 55_000,
            track_count: 50,
            cover_url: None,
            folder_name: None,
            owner_name: None,
            revision: None,
            source_count: Some(52),
            unmatched_tracks: vec!["Missing track - Artist".into()],
        })
        .unwrap();
        assert_eq!(db.list_spotify_syncs().unwrap().len(), 1);

        let local_item = LocalTrackEntry {
            track: Track {
                id: "local_deadbeef".into(),
                title: "Master Take".into(),
                artist: "Studio Artist".into(),
                artist_id: None,
                album_name: Some("Masters Vol 1".into()),
                album_id: None,
                duration_ms: Some(212_000),
                duration_text: Some("3:32".into()),
                thumbnail_url: None,
                is_explicit: false,
                queue_source: Some("local".into()),
                is_video: false,
            },
            folder_path: "C:\\Music".into(),
            file_path: "C:\\Music\\01.flac".into(),
            size_bytes: 42_000_000,
            modified_ms: 99_000,
            format_label: "FLAC · 24-bit · 96 kHz · Stereo".into(),
            mime_type: "audio/flac".into(),
            track_number: 1,
            replaygain_db: Some(-4.2),
        };
        db.add_local_folder("C:\\Music", 1000).unwrap();
        db.replace_local_tracks_for_folder("C:\\Music", &[local_item], 2000)
            .unwrap();
        assert_eq!(db.list_local_folders().unwrap()[0].track_count, 1);
        assert_eq!(db.list_local_tracks().unwrap().len(), 1);
        assert!(db.get_local_track("local_deadbeef").unwrap().is_some());
        db.remove_local_folder("C:\\Music").unwrap();
        assert!(db.list_local_tracks().unwrap().is_empty());
    }

    #[test]
    fn followed_artists_and_subsonic_server_roundtrip() {
        let db = SonoraDb::open_in_memory().unwrap();
        let artist = FollowedArtist {
            browse_id: "UCartist1".into(),
            name: "Karan Aujla".into(),
            thumbnail_url: Some("https://img.example/a.jpg".into()),
            known_release_ids: vec!["MPREb_1".into(), "MPREb_2".into()],
            followed_at_ms: 123_456,
        };
        db.upsert_followed_artist(&artist).unwrap();
        let listed = db.list_followed_artists().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].known_release_ids, vec!["MPREb_1", "MPREb_2"]);

        db.update_followed_known("UCartist1", &["MPREb_1".into(), "MPREb_3".into()])
            .unwrap();
        assert_eq!(
            db.list_followed_artists().unwrap()[0].known_release_ids,
            vec!["MPREb_1", "MPREb_3"]
        );
        assert!(db.remove_followed_artist("UCartist1").unwrap());
        assert!(db.list_followed_artists().unwrap().is_empty());

        let cfg = SubsonicServerConfig {
            url: "https://navidrome.example".into(),
            user: "kuber".into(),
            token: "deadbeef".into(),
            salt: "salty".into(),
            server_type: Some("navidrome".into()),
        };
        db.save_subsonic_server(&cfg).unwrap();
        assert_eq!(db.get_subsonic_server().unwrap(), Some(cfg));
        db.clear_subsonic_server().unwrap();
        assert!(db.get_subsonic_server().unwrap().is_none());
    }

    #[test]
    fn spotify_playlist_folders_pins_reorder_and_metadata_roundtrip() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        let t1 = sample_track("t1", "Alpha");
        let t2 = sample_track("t2", "Beta");
        let t3 = sample_track("t3", "Gamma");

        db.create_playlist_folder("f_root", "Root Folder", None, 100)
            .unwrap();
        db.create_playlist_folder("f_sub", "Anime OSTs", Some("f_root"), 110)
            .unwrap();
        db.create_playlist("p1", "List One").unwrap();
        db.create_playlist("p2", "List Two").unwrap();
        db.create_playlist("OLAK5uy_ost", "Album Not Editable").unwrap();

        db.move_playlist_to_folder("p1", Some("f_sub"), 200).unwrap();
        db.update_playlist_details(
            "p1",
            Some("List One Renamed"),
            Some("My curated OST rotation"),
            Some("https://img.example/cover.jpg"),
            210,
        )
        .unwrap();
        assert_eq!(
            db.add_tracks_to_playlist("p1", &[t1.clone(), t2.clone(), t1.clone()], true, 220)
                .unwrap(),
            2
        );
        db.add_tracks_to_playlist("p1", &[t3.clone()], true, 230)
            .unwrap();
        db.reorder_playlist_tracks("p1", 2, 0, 240).unwrap();
        assert_eq!(
            db.list_playlist_tracks("p1")
                .unwrap()
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["t3", "t1", "t2"]
        );

        db.duplicate_playlist("p1", "p1_copy", "List One Copy", 250)
            .unwrap();
        assert_eq!(db.list_playlist_tracks("p1_copy").unwrap().len(), 3);
        assert_eq!(
            db.remove_tracks_from_playlist("p1_copy", &[0, 2], 260)
                .unwrap(),
            2
        );
        assert_eq!(db.list_playlist_tracks("p1_copy").unwrap()[0].id, "t1");

        db.set_playlist_pinned("p2", true, 270).unwrap();
        db.reorder_playlists(&["p1_copy".into(), "p1".into(), "p2".into()], 280)
            .unwrap();
        let lists = db.list_playlists().unwrap();
        // Pinned playlist always comes first regardless of base position.
        assert_eq!(lists[0].id, "p2");
        assert!(lists[0].pinned);
        let p1 = lists.iter().find(|p| p.id == "p1").unwrap();
        assert_eq!(p1.name, "List One Renamed");
        assert_eq!(p1.description.as_deref(), Some("My curated OST rotation"));
        assert_eq!(p1.folder_name.as_deref(), Some("Anime OSTs"));
        assert!(p1.is_editable);
        let olak = lists.iter().find(|p| p.id == "OLAK5uy_ost").unwrap();
        assert!(!olak.is_editable);

        db.rename_playlist_folder("f_sub", "Film & Anime OSTs")
            .unwrap();
        assert_eq!(
            db.list_playlists()
                .unwrap()
                .iter()
                .find(|p| p.id == "p1")
                .unwrap()
                .folder_name
                .as_deref(),
            Some("Film & Anime OSTs")
        );
        // Deleting child folder promotes playlists up to parent folder without deleting them.
        db.delete_playlist_folder("f_sub").unwrap();
        let p1_after = db
            .list_playlists()
            .unwrap()
            .into_iter()
            .find(|p| p.id == "p1")
            .unwrap();
        assert_eq!(p1_after.folder_id.as_deref(), Some("f_root"));
        assert_eq!(p1_after.folder_name.as_deref(), Some("Root Folder"));
        assert_eq!(db.list_playlist_folders().unwrap().len(), 1);
    }

    #[test]
    fn lists_playlist_ids_containing_track_without_full_playlist_scan() {
        let mut db = SonoraDb::open_in_memory().unwrap();
        db.create_playlist("p1", "One").unwrap();
        db.create_playlist("p2", "Two").unwrap();
        db.create_playlist("p3", "Three").unwrap();
        let t1 = sample_track("t1", "Song One");
        let t2 = sample_track("t2", "Song Two");
        db.add_tracks_to_playlist("p1", &[t1.clone()], true, 1000).unwrap();
        db.add_tracks_to_playlist("p3", &[t1], true, 1000).unwrap();
        db.add_tracks_to_playlist("p2", &[t2], true, 1000).unwrap();

        let mut ids = db.list_playlist_ids_containing_track("t1").unwrap();
        ids.sort();
        assert_eq!(ids, vec!["p1".to_string(), "p3".to_string()]);
        assert_eq!(
            db.list_playlist_ids_containing_track("t2").unwrap(),
            vec!["p2".to_string()]
        );
        assert!(
            db.list_playlist_ids_containing_track("missing")
                .unwrap()
                .is_empty()
        );
        db.remove_from_playlist("p1", 0).unwrap();
        assert_eq!(
            db.list_playlist_ids_containing_track("t1").unwrap(),
            vec!["p3".to_string()]
        );
    }
