    use super::*;

    #[test]
    fn selects_javascript_bundle_after_stylesheet_and_preloads() {
        let html = r#"<link rel="stylesheet" href="https://open.spotifycdn.com/cdn/build/web-player/web-player.389320c9.css"/>
            <link rel="preload" href="https://open.spotifycdn.com/cdn/generated-locales/web-player/en.a8c0e62f.js"/>
            <script src="https://open.spotifycdn.com/cdn/build/web-player/web-player.91595595.js"></script>"#;
        assert_eq!(find_web_player_bundle_url(html).as_deref(), Some("https://open.spotifycdn.com/cdn/build/web-player/web-player.91595595.js"));
        assert!(find_web_player_bundle_url(r#"<link href="https://open.spotifycdn.com/cdn/build/web-player/web-player.abc.css">"#).is_none());
    }

    #[test]
    fn parses_library_v3_folders_and_created_playlists() {
        let root = json!({
            "data": {
                "me": {
                    "libraryV3": {
                        "totalCount": 3,
                        "items": [
                            {
                                "item": {
                                    "__typename": "FolderResponseWrapper",
                                    "_uri": "spotify:user:me:folder:abc123",
                                    "data": { "name": "Gym Mixes" }
                                }
                            },
                            {
                                "item": {
                                    "__typename": "PlaylistResponseWrapper",
                                    "_uri": "spotify:playlist:myCreated123",
                                    "data": {
                                        "__typename": "Playlist",
                                        "name": "Late Night Drive",
                                        "ownerV2": { "data": { "name": "Kuber", "uri": "spotify:user:kuberbassi" } },
                                        "images": { "items": [{ "sources": [{ "url": "https://img/cover.jpg", "width": 640 }] }] }
                                    }
                                }
                            }
                        ]
                    }
                }
            }
        });
        let (pls, folders, raw, total) =
            parse_library_v3_page(&root, None, Some("kuberbassi"), Some("Kuber"));
        assert_eq!(raw, 2);
        assert_eq!(total, 3);
        assert_eq!(folders, vec![("spotify:user:me:folder:abc123".into(), "Gym Mixes".into())]);
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].id, "myCreated123");
        assert!(pls[0].is_owned);
        assert_eq!(pls[0].cover_url.as_deref(), Some("https://img/cover.jpg"));
    }

    #[test]
    fn matches_spotify_tracks_strictly_without_wrong_artist() {
        let sp = SpotifyTrackItem {
            title: "Softly (Explicit)".into(),
            artist: "Karan Aujla, Ikky".into(),
            album: Some("Making Memories".into()),
            isrc: None,
            duration_ms: 155_000,
            uri: "spotify:track:test".into(),
            is_explicit: true,
        };
        let wrong_artist = Track {
            id: "bad1".into(),
            title: "Softly".into(),
            artist: "Other Singer".into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(155_000),
            duration_text: Some("2:35".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let good = Track {
            id: "good1".into(),
            title: "Softly".into(),
            artist: "Karan Aujla".into(),
            artist_id: None,
            album_name: Some("Making Memories".into()),
            album_id: None,
            duration_ms: Some(155_000),
            duration_text: Some("2:35".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let matched = pick_best_ytm_spotify_match(&sp, &[wrong_artist, good], true).unwrap();
        assert_eq!(matched.id, "good1");
    }

    #[test]
    fn matches_cyrillic_and_rejects_slowed_variants() {
        let sp = SpotifyTrackItem {
            title: "kompa pasión".into(),
            artist: "фрози".into(),
            album: None,
            isrc: None,
            duration_ms: 148_000,
            uri: "spotify:track:1EwIdgeVfiXTIDfFHpgqfI".into(),
            is_explicit: false,
        };
        let slowed = Track {
            id: "slowed1".into(),
            title: "kompa pasión (slowed)".into(),
            artist: "Frozy".into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(174_000),
            duration_text: Some("2:54".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let clean = Track {
            id: "KM1LU0qbb9U".into(),
            title: "kompa pasión".into(),
            artist: "Frozy".into(),
            artist_id: None,
            album_name: None,
            album_id: None,
            duration_ms: Some(148_000),
            duration_text: Some("2:28".into()),
            thumbnail_url: None,
            is_explicit: false,
            queue_source: None,
            is_video: false,
        };
        let matched = pick_best_ytm_spotify_match(&sp, &[slowed, clean], false).unwrap();
        assert_eq!(matched.id, "KM1LU0qbb9U");
    }
