    #[test]
    fn aac_bitrate_requires_container_and_full_size() {
        let prefix = b"\x00\x00\x00\x18ftypM4A ";
        assert_eq!(super::verified_aac_bitrate(prefix, Some(7_200_000), 180), Some(320));
        assert_eq!(super::verified_aac_bitrate(prefix, Some(2_160_000), 180), None);
        assert_eq!(super::verified_aac_bitrate(b"<html>not audio", Some(7_200_000), 180), None);
        assert_eq!(super::verified_aac_bitrate(prefix, None, 180), None);
        assert_eq!(super::verified_aac_bitrate(prefix, Some(u64::MAX), 180), None);
    }
    use super::*;

    #[test]
    fn prefers_highest_bitrate_opus_audio() {
        let mock = json!({
            "streamingData": {
                "adaptiveFormats": [
                    { "mimeType": "video/mp4; codecs=\"avc1\"", "bitrate": 1200000, "url": "https://example.com/v" },
                    { "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130000, "url": "https://example.com/aac" },
                    { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 162000, "url": "https://example.com/opus" }
                ]
            }
        });
        let picked = pick_best_audio_format("vid1", &mock, "UA").unwrap();
        assert_eq!(picked.url, "https://example.com/opus");
        assert_eq!(picked.mime_type, "audio/webm");
        assert_eq!(picked.bitrate_kbps, 162);
    }

    #[test]
    fn rejects_slowed_and_sped_up_version_mismatches() {
        assert!(!strict_track_match(
            "Stereo Love",
            "icxn",
            "Stereo Love (Super Slowed)",
            "icxn"
        ));
        assert!(!strict_track_match(
            "Stereo Love (Slowed)",
            "icxn",
            "Stereo Love (Super Slowed)",
            "icxn"
        ));
        assert!(!strict_track_match(
            "Stereo Love (Slowed)",
            "icxn",
            "Stereo Love (Sped Up)",
            "icxn"
        ));
        assert!(!strict_track_match_with_album(
            "Softly",
            "Karan Aujla",
            "Softly",
            "Karan Aujla, DJ Shadow",
            Some("Softly (Club Remix)")
        ));
        assert!(!strict_track_match(
            "Lose Control",
            "Teddy Swims",
            "Lose Control (Live From The Village)",
            "Teddy Swims"
        ));
        assert!(strict_track_match(
            "Stereo Love (Super Slowed)",
            "icxn",
            "Stereo Love (Super Slowed)",
            "icxn"
        ));
        assert!(strict_track_match(
            "Starboy (feat. Daft Punk)",
            "The Weeknd, Daft Punk",
            "Starboy",
            "The Weeknd"
        ));
    }

    #[test]
    fn rejects_rasputin_remixes_and_unexpected_lead_artists() {
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin",
            "Majestic, Boney M."
        ));
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (Majestic)",
            "Boney M."
        ));
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (7\" Version)",
            "Boney M."
        ));
        assert!(!strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (Radio Edit)",
            "Boney M."
        ));
        assert!(!strict_track_match_with_album(
            "Rasputin",
            "Boney M.",
            "Rasputin",
            "Boney M.",
            Some("Rasputin (Club Mix)")
        ));
        assert!(strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin",
            "Boney M"
        ));
        assert!(strict_track_match(
            "Rasputin",
            "Boney M.",
            "Rasputin (Remastered)",
            "Boney M."
        ));
        assert!(strict_track_match(
            "Softly",
            "Karan Aujla",
            "Softly",
            "Karan Aujla, Ikky"
        ));
    }

    #[test]
    fn extracts_progressive_mux_fallback_when_adaptive_missing() {
        let mock = json!({
            "videoDetails": { "lengthSeconds": "215" },
            "streamingData": {
                "adaptiveFormats": [
                    { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 160000, "signatureCipher": "s=abc&url=https://example.com" }
                ],
                "formats": [
                    { "itag": 18, "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"", "bitrate": 500000, "url": "https://example.com/prog18.mp4" }
                ]
            }
        });
        assert!(pick_best_audio_format("vid2", &mock, "UA").is_none());
        let mux = pick_mux_fallback("vid2", &mock, "UA", Some("https://www.youtube.com")).unwrap();
        assert_eq!(mux.url, "https://example.com/prog18.mp4");
        assert_eq!(mux.mime_type, "video/mp4");
        assert_eq!(mux.duration_sec, Some(215));
    }

    #[test]
    fn extracts_player_js_url_and_deciphers_audio_candidates() {
        let iframe_js = r#"var scriptUrl='https:\/\/www.youtube.com\/s\/player\/abcd1234\/player_ias.vflset\/en_US\/base.js';"#;
        let (key, url) = extract_player_js_url(iframe_js).unwrap();
        assert_eq!(key, "abcd1234");
        assert_eq!(
            url,
            "https://www.youtube.com/s/player/abcd1234/player_ias.vflset/en_US/base.js"
        );

        let mock = json!({
            "videoDetails": { "lengthSeconds": "200" },
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "mimeType": "audio/webm; codecs=\"opus\"",
                        "bitrate": 160000,
                        "signatureCipher": "s=abcdef&sp=sig&url=https%3A%2F%2Faudio.example.com%2Fvideoplayback%3Fitag%3D251"
                    }
                ]
            }
        });
        assert!(streaming_data_has_cipher(&mock));
        assert!(pick_audio_candidates("vid3", &mock, "UA", None).is_empty());

        let ops = [
            CipherOp::Swap { index: 2 },
            CipherOp::Reverse,
            CipherOp::Slice { count: 1 },
        ];
        let decoded = pick_audio_candidates_with_cipher("vid3", &mock, "UA", None, Some(&ops));
        assert_eq!(decoded.len(), 1);
        assert!(decoded[0].url.contains("sig=edabc"));
    }

    #[tokio::test]
    #[ignore]
    async fn live_youtube_stream_resolves_and_streams_audio_bytes() {
        let ytm = YtmClient::new(None).unwrap();
        let songs = ytm.search_songs("Karan Aujla Tell Me", None).await.unwrap();
        assert!(!songs.is_empty(), "expected search results from YT Music");
        let first = &songs[0];
        println!("Testing live track: {} - {} ({})", first.title, first.artist, first.id);

        let resolved = ytm
            .resolve_stream_with_quality(
                &first.id,
                None,
                None,
                false,
                true,
                Some((&first.title, &first.artist)),
            )
            .await
            .expect("resolve_stream_with_quality failed");
        println!(
            "Resolved: {} | {} kbps | {}",
            resolved.source_label, resolved.bitrate_kbps, resolved.mime_type
        );

        let resp = ytm
            .http_client()
            .get(&resolved.url)
            .header("User-Agent", &resolved.user_agent)
            .header("Range", "bytes=0-4095")
            .send()
            .await
            .expect("audio byte range fetch failed");
        let status = resp.status();
        let bytes = resp.bytes().await.unwrap();
        println!("Audio fetch HTTP {} ({} bytes)", status, bytes.len());
        assert!(
            status.is_success() || status.as_u16() == 206,
            "expected HTTP 200/206 from media server, got {status}"
        );
        assert!(bytes.len() >= 1024, "expected real audio bytes, got {}", bytes.len());
    }

    #[test]
    fn apply_potoken_to_payload_sets_non_empty_token_only() {
        let mut p = json!({ "videoId": "abc12345678" });
        apply_potoken_to_payload(&mut p, Some("  "));
        assert!(p.get("serviceIntegrityDimensions").is_none());
        apply_potoken_to_payload(&mut p, None);
        assert!(p.get("serviceIntegrityDimensions").is_none());
        apply_potoken_to_payload(&mut p, Some("tok_player_123"));
        assert_eq!(
            p.pointer("/serviceIntegrityDimensions/poToken").and_then(Value::as_str),
            Some("tok_player_123")
        );
    }

    #[test]
    fn attach_stream_po_token_appends_without_duplicating() {
        let base = "https://rr1.googlevideo.com/videoplayback?itag=251&expire=999#frag";
        assert_eq!(attach_stream_po_token(base, None), base);
        assert_eq!(attach_stream_po_token(base, Some("   ")), base);
        let with_pot = attach_stream_po_token(base, Some("pot_abc+1"));
        assert!(with_pot.contains("itag=251"));
        assert!(with_pot.contains("pot=pot_abc%2B1"));
        assert!(with_pot.ends_with("#frag"));
        assert_eq!(attach_stream_po_token(&with_pot, Some("pot_other")), with_pot);
    }

    #[test]
    fn pick_live_hls_stream_detects_live_and_ignores_vod_archives() {
        let live = json!({
            "videoDetails": { "isLive": true, "lengthSeconds": "0" },
            "playerConfig": { "audioConfig": { "loudnessDb": -2.5 } },
            "streamingData": {
                "hlsManifestUrl": "https://manifest.googlevideo.com/api/manifest/hls_variant/test.m3u8"
            }
        });
        let picked = pick_live_hls_stream("live1", &live, "UA", Some("https://www.youtube.com")).unwrap();
        assert_eq!(picked.mime_type, "application/vnd.apple.mpegurl");
        assert_eq!(picked.source_label, "LIVE · HLS");
        assert_eq!(picked.duration_sec, None);
        assert_eq!(picked.loudness_db, Some(-2.5));

        let live_content_zero = json!({
            "videoDetails": { "isLiveContent": true, "lengthSeconds": "0" },
            "streamingData": {
                "hlsManifestUrl": "https://manifest.googlevideo.com/api/manifest/hls_variant/test2.m3u8"
            }
        });
        assert!(pick_live_hls_stream("live2", &live_content_zero, "UA", None).is_some());

        let archived_vod = json!({
            "videoDetails": { "isLive": false, "isLiveContent": true, "lengthSeconds": "5400" },
            "streamingData": {
                "hlsManifestUrl": "https://manifest.googlevideo.com/api/manifest/hls_variant/vod.m3u8"
            }
        });
        assert!(!is_live_player_response(&archived_vod));
        assert!(pick_live_hls_stream("vod1", &archived_vod, "UA", None).is_none());

        let bad_scheme = json!({
            "videoDetails": { "isLive": true },
            "streamingData": { "hlsManifestUrl": "http://insecure.example/live.m3u8" }
        });
        assert!(is_live_player_response(&bad_scheme));
        assert!(pick_live_hls_stream("live3", &bad_scheme, "UA", None).is_none());
    }

    #[test]
    fn music_premium_detection_and_free_alternate_selection() {
        assert!(is_music_premium_reason(
            "This video is only available to Music Premium members"
        ));
        assert!(!is_music_premium_reason("Please sign in"));

        let unplayable = json!({
            "playabilityStatus": {
                "status": "UNPLAYABLE",
                "reason": "This video is only available to Music Premium members"
            },
            "videoDetails": {
                "title": "On The Knife",
                "author": "Future Joust - Topic",
                "lengthSeconds": "197"
            }
        });
        let (title, author, dur) = extract_player_title_artist_duration(&unplayable);
        assert_eq!(title.as_deref(), Some("On The Knife"));
        assert_eq!(author.as_deref(), Some("Future Joust"));
        assert_eq!(dur, Some(197));

        let candidates = vec![
            (
                "SOjNNGkiQIA".to_string(),
                "On The Knife".to_string(),
                "Future Joust".to_string(),
                Some(197),
            ),
            (
                "uwhcRlGbGWg".to_string(),
                "On The Knife | 8D Audio".to_string(),
                "Future Joust".to_string(),
                Some(197),
            ),
            (
                "slow1".to_string(),
                "On The Knife (Slowed + Reverb)".to_string(),
                "Future Joust".to_string(),
                Some(197),
            ),
            (
                "wrongdur".to_string(),
                "On The Knife".to_string(),
                "Future Joust".to_string(),
                Some(230),
            ),
            (
                "21inL1eHRUw".to_string(),
                "Top 25 themes / FUTURE JOUST On The Knife".to_string(),
                "TuneCrush".to_string(),
                Some(198),
            ),
            (
                "ktM-lBA5e98".to_string(),
                "On The Knife by Future Joust - [Electro Music]".to_string(),
                "Alrota Music".to_string(),
                Some(198),
            ),
            (
                "XJ8Xbl_xiWs".to_string(),
                "Future Joust - \"On The Knife\" (Official Audio)".to_string(),
                "Zardify Radio".to_string(),
                Some(197),
            ),
        ];
        let picked = select_free_alternate_ids(
            "SOjNNGkiQIA",
            "On The Knife",
            "Future Joust",
            Some(197),
            &candidates,
        );
        assert_eq!(picked, vec!["XJ8Xbl_xiWs", "ktM-lBA5e98", "21inL1eHRUw"]);
    }

    #[tokio::test]
    #[ignore]
    async fn live_music_premium_track_falls_back_to_free_alternate() {
        let ytm = YtmClient::new(None).unwrap();
        let resolved = ytm
            .resolve_stream_with_quality(
                "SOjNNGkiQIA",
                None,
                None,
                false,
                false,
                Some(("On The Knife", "Future Joust")),
            )
            .await
            .expect("expected free alternate upload for Music Premium-gated track");
        assert_eq!(resolved.video_id, "SOjNNGkiQIA");
        assert!(
            resolved.source_label.starts_with("Alt · "),
            "unexpected source_label: {}",
            resolved.source_label
        );
        let resp = ytm
            .http_client()
            .get(&resolved.url)
            .header("User-Agent", &resolved.user_agent)
            .header("Range", "bytes=0-4095")
            .send()
            .await
            .expect("alternate audio fetch failed");
        let status = resp.status();
        let bytes = resp.bytes().await.unwrap();
        println!(
            "Alt resolved: {} | {} kbps | {} | HTTP {} ({} bytes)",
            resolved.source_label,
            resolved.bitrate_kbps,
            resolved.mime_type,
            status,
            bytes.len()
        );
        assert!(status.is_success() || status.as_u16() == 206);
        assert!(bytes.len() >= 1024);
    }
