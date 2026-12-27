    use super::*;

    #[test]
    fn upgrades_blurry_thumbnails_to_high_resolution() {
        assert_eq!(
            upgrade_artwork_url(
                "https://lh3.googleusercontent.com/abc=w60-h60-l90-rj",
                544
            ),
            "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"
        );
        assert_eq!(
            upgrade_artwork_url(
                "https://lh3.googleusercontent.com/def=w120-h120-p-l90-rj",
                544
            ),
            "https://lh3.googleusercontent.com/def=w544-h544-p-l90-rj"
        );
        assert_eq!(
            upgrade_artwork_url("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg", 544),
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg"
        );
    }

    #[test]
    fn parses_real_spotify_embed_fixture_without_oauth() {
        let html = include_str!("../../../core/src/test/resources/spotify-embed-playlist.html");
        let parsed = parse_spotify_embed_html(html).unwrap();
        assert_eq!(parsed.id, "37i9dQZF1DXcBWIGoYBM5M");
        assert!(parsed.title.contains("Top Hits"));
        assert!(!parsed.tracks.is_empty());
        assert_eq!(parsed.tracks[0].title, "Patient Zero");
        assert_eq!(parsed.tracks[0].artist, "Taylor Swift");
        assert_eq!(
            extract_spotify_playlist_id("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=123")
                .as_deref(),
            Some("37i9dQZF1DXcBWIGoYBM5M")
        );
    }

    #[test]
    fn parses_charts_and_playlist_innertube_fixtures() {
        let charts: Value =
            serde_json::from_str(include_str!("../../../core/src/test/resources/ytm-charts-in.json"))
                .unwrap();
        let browse = parse_browse_page(&charts, 544);
        assert!(!browse.sections.is_empty());
        assert_eq!(browse.sections[0].items[0].title, "Trending 20 India");
        let artist_thumb = browse.sections[1].items[0]
            .thumbnail_url
            .as_deref()
            .unwrap();
        assert!(artist_thumb.contains("w544-h544"), "got {artist_thumb}");

        let pl: Value =
            serde_json::from_str(include_str!("../../../core/src/test/resources/ytm-playlist-page1.json"))
                .unwrap();
        let pl_browse = parse_browse_page(&pl, 544);
        assert!(!pl_browse.tracks.is_empty());
        let first_thumb = pl_browse.tracks[0].thumbnail_url.as_deref().unwrap();
        assert!(
            first_thumb.contains("w544-h544") || first_thumb.ends_with("/sddefault.jpg"),
            "unexpected thumb: {first_thumb}"
        );
    }

    #[test]
    fn extracts_simple_text_wrapper_queue_and_accessibility_durations() {
        assert_eq!(parse_accessibility_duration("Play Why Do I? - Unknown Brain - 3 minutes, 43 seconds").as_deref(), Some("3:43"));
        assert_eq!(parse_accessibility_duration("Long Set - 1 hour, 2 minutes, 5 seconds").as_deref(), Some("1:02:05"));
        assert!(looks_like_duration("1:02:05"));

        let next_mock = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [{
                                "tabRenderer": {
                                    "content": {
                                        "musicQueueRenderer": {
                                            "content": {
                                                "playlistPanelRenderer": {
                                                    "contents": [{
                                                        "playlistPanelVideoWrapperRenderer": {
                                                            "primaryRenderer": {
                                                                "playlistPanelVideoRenderer": {
                                                                    "videoId": "vidOMV00001",
                                                                    "title": { "simpleText": "Song Title" },
                                                                    "longBylineText": { "runs": [{ "text": "Artist" }, { "text": " • " }, { "text": "10M views" }] },
                                                                    "lengthText": { "simpleText": "3:45" },
                                                                    "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_OMV" } } } }
                                                                }
                                                            },
                                                            "counterpart": [{
                                                                "counterpartRenderer": {
                                                                    "playlistPanelVideoRenderer": {
                                                                        "videoId": "vidATV00001",
                                                                        "title": { "simpleText": "Song Title" },
                                                                        "longBylineText": { "runs": [{ "text": "Artist", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC123" } } }] },
                                                                        "lengthText": { "simpleText": "3:32" },
                                                                        "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_ATV" } } } }
                                                                    }
                                                                }
                                                            }]
                                                        }
                                                    }]
                                                }
                                            }
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        });
        let tracks = parse_next_tracks(&next_mock, 544);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "vidATV00001");
        assert_eq!(tracks[0].duration_text.as_deref(), Some("3:32"));
        assert_eq!(tracks[0].duration_ms, Some(212_000));
    }

    #[test]
    fn resolves_exact_artist_match_over_partial_hits() {
        let candidates = vec![
            ShelfItem {
                title: "Anjulie Remix".into(),
                subtitle: "Artist".into(),
                thumbnail_url: None,
                video_id: None,
                browse_id: Some("UCwrong999".into()),
                is_explicit: false,
                params: None,
                playlist_id: None,
                is_artist: true,
                is_video: false,
            },
            ShelfItem {
                title: "Anjulie".into(),
                subtitle: "Artist".into(),
                thumbnail_url: None,
                video_id: None,
                browse_id: Some("UCexact123".into()),
                is_explicit: false,
                params: None,
                playlist_id: None,
                is_artist: true,
                is_video: false,
            },
        ];
        let picked = pick_best_artist_match("Anjulie", candidates).unwrap();
        assert_eq!(picked.browse_id.as_deref(), Some("UCexact123"));
    }

    #[test]
    fn extracts_official_music_video_counterpart_from_wrapper() {
        let next_mock = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [{
                                "tabRenderer": {
                                    "content": {
                                        "musicQueueRenderer": {
                                            "content": {
                                                "playlistPanelRenderer": {
                                                    "contents": [{
                                                        "playlistPanelVideoWrapperRenderer": {
                                                            "primaryRenderer": {
                                                                "playlistPanelVideoRenderer": {
                                                                    "videoId": "atvSong1",
                                                                    "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_ATV" } } } }
                                                                }
                                                            },
                                                            "counterpart": [{
                                                                "counterpartRenderer": {
                                                                    "playlistPanelVideoRenderer": {
                                                                        "videoId": "omvVid1",
                                                                        "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_OMV" } } } }
                                                                    }
                                                                }
                                                            }]
                                                        }
                                                    }]
                                                }
                                            }
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        });
        assert_eq!(
            parse_music_video_counterpart(&next_mock, "atvSong1").as_deref(),
            Some("omvVid1")
        );
    }

    #[test]
    fn album_tracks_inherit_album_cover_and_song_mix_cards_are_not_artists() {
        let album_mock = json!({
            "responseContext": {
                "serviceTrackingParams": [{
                    "params": [{"key": "browse_id", "value": "MPREb_u6urJltihzT"}]
                }]
            },
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicResponsiveHeaderRenderer": {
                                            "title": {"runs": [{"text": "Making Memories"}]},
                                            "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, {"text": "2023"}]},
                                            "straplineTextOne": {"runs": [{"text": "Karan Aujla", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCaujla"}}}]},
                                            "thumbnail": {
                                                "musicThumbnailRenderer": {
                                                    "thumbnail": {
                                                        "thumbnails": [{"url": "https://yt3.googleusercontent.com/album=w544-h544-l90-rj", "width": 544}]
                                                    }
                                                }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    }],
                    "secondaryContents": {
                        "sectionListRenderer": {
                            "contents": [{
                                "musicShelfRenderer": {
                                    "contents": [{
                                        "musicResponsiveListItemRenderer": {
                                            "playlistItemData": {"videoId": "k85UB5b6pJU"},
                                            "flexColumns": [{
                                                "musicResponsiveListItemFlexColumnRenderer": {
                                                    "text": {"runs": [{"text": "Admirin' You (feat. Preston Pablo) (feat. Preston Pablo)"}]}
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }]
                        }
                    }
                }
            }
        });
        let page = parse_browse_page(&album_mock, 720);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(
            page.tracks[0].title,
            "Admirin' You (feat. Preston Pablo)"
        );
        assert_eq!(
            page.tracks[0].thumbnail_url.as_deref(),
            Some("https://yt3.googleusercontent.com/album=w720-h720-l90-rj")
        );

        let song_mix_mock = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicCarouselShelfRenderer": {
                                            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Song mixes"}]}}},
                                            "contents": [{
                                                "musicResponsiveListItemRenderer": {
                                                    "playlistItemData": {"videoId": "songMixVid1"},
                                                    "flexColumns": [
                                                        {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Ashke"}]}}},
                                                        {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Karan Aujla", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCaujla"}}}]}}}
                                                    ]
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let mix_page = parse_browse_page(&song_mix_mock, 544);
        assert_eq!(mix_page.sections[0].items.len(), 1);
        assert!(!mix_page.sections[0].items[0].is_artist);
        assert!(!page.tracks[0].is_video);
    }

    #[test]
    fn marks_only_youtube_videos_not_catalogue_songs() {
        let row_atv = json!({
            "playlistItemData": {"videoId": "atvId11"},
            "overlay": {
                "musicItemThumbnailOverlayRenderer": {
                    "content": {
                        "musicPlayButtonRenderer": {
                            "playNavigationEndpoint": {
                                "watchEndpoint": {
                                    "watchEndpointMusicSupportedConfigs": {
                                        "watchEndpointMusicConfig": {
                                            "musicVideoType": "MUSIC_VIDEO_TYPE_ATV"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Catalogue Track"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist One"}]}}}
            ]
        });
        let t_atv = parse_responsive_track(&row_atv, 544, None).unwrap();
        assert!(!t_atv.is_video);

        let row_omv_valid = json!({
            "playlistItemData": {"videoId": "omvId22"},
            "overlay": {
                "musicItemThumbnailOverlayRenderer": {
                    "content": {
                        "musicPlayButtonRenderer": {
                            "playNavigationEndpoint": {
                                "watchEndpoint": {
                                    "watchEndpointMusicSupportedConfigs": {
                                        "watchEndpointMusicConfig": {
                                            "musicVideoType": "MUSIC_VIDEO_TYPE_OMV"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Music Video Track"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist One"}]}}}
            ]
        });
        let t_omv = parse_responsive_track(&row_omv_valid, 544, None).unwrap();
        assert!(t_omv.is_video);
    }

    #[test]
    fn extracts_artist_song_play_counts_from_flex_columns() {
        let page_json = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicShelfRenderer": {
                                            "title": { "runs": [{ "text": "Top songs" }] },
                                            "contents": [
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "playlistItemData": { "videoId": "vid_plays" },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Track One" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist" }, { "text": " • " }, { "text": "12M plays" }] } } }
                                                        ]
                                                    }
                                                },
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "playlistItemData": { "videoId": "vid_views" },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Track Two" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist • 62M views" }] } } }
                                                        ]
                                                    }
                                                }
                                            ]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let parsed = parse_browse_page(&page_json, 544);
        assert_eq!(parsed.track_play_counts.get("vid_plays").map(String::as_str), Some("12M plays"));
        assert_eq!(parsed.track_play_counts.get("vid_views").map(String::as_str), Some("62M views"));
    }

    #[test]
    fn lockup_view_model_parses_ost_album_and_playlist_cards() {
        let lockup = json!({
            "contentId": "MPREb_ost123",
            "contentImage": {
                "collectionThumbnailViewModel": {
                    "primaryThumbnail": {
                        "thumbnailViewModel": {
                            "image": {
                                "sources": [{"url": "https://lh3.googleusercontent.com/abc=w120-h120"}]
                            }
                        }
                    }
                }
            },
            "metadata": {
                "lockupMetadataViewModel": {
                    "title": {"content": "Original Soundtrack (OST)"},
                    "metadata": {
                        "contentMetadataViewModel": {
                            "metadataRows": [
                                {"metadataParts": [{"text": {"content": "Album"}}, {"text": {"content": "Composer Name"}}]}
                            ]
                        }
                    }
                }
            }
        });
        let item = parse_lockup_view_model(&lockup, 544).expect("lockup parsed");
        assert_eq!(item.title, "Original Soundtrack (OST)");
        assert_eq!(item.browse_id.as_deref(), Some("MPREb_ost123"));
        assert_eq!(item.subtitle, "Album · Composer Name");
        assert!(item.thumbnail_url.as_deref().unwrap_or("").contains("w544-h544"));
        assert!(!item.is_artist);

        let search_json = json!({
            "contents": {
                "tabbedSearchResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicShelfRenderer": {
                                            "contents": [{ "lockupViewModel": lockup }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let items = parse_search_shelf_items(&search_json, 544);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].browse_id.as_deref(), Some("MPREb_ost123"));
    }

    #[test]
    fn editable_playlist_guard_rejects_olak_mpre_rd_lm_se() {
        assert!(is_editable_playlist_id("PL123456"));
        assert!(is_editable_playlist_id("VLPL123456"));
        assert!(!is_editable_playlist_id("LM"));
        assert!(!is_editable_playlist_id("VLLM"));
        assert!(!is_editable_playlist_id("SE"));
        assert!(!is_editable_playlist_id("RDAMVMabc"));
        assert!(!is_editable_playlist_id("OLAK5uy_ost123"));
        assert!(!is_editable_playlist_id("VLOLAK5uy_ost123"));
        assert!(!is_editable_playlist_id("MPREb_album1"));
        assert_eq!(
            canonical_collection_browse_id("OLAK5uy_ost123").as_deref(),
            Some("VLOLAK5uy_ost123")
        );
    }
