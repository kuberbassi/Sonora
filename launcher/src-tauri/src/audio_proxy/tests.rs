    use super::*;

    #[test]
    fn hls_helpers_pick_audio_playlist_and_extract_segments() {
        let master = "#EXTM3U\n\
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"main\",URI=\"audio_234.m3u8\"\n\
#EXT-X-STREAM-INF:BANDWIDTH=800000\n\
video_high.m3u8\n\
#EXT-X-STREAM-INF:BANDWIDTH=200000\n\
video_low.m3u8\n";
        assert_eq!(
            pick_hls_media_playlist("https://manifest.googlevideo.com/api/manifest/hls_variant/master.m3u8", master),
            Some("https://manifest.googlevideo.com/api/manifest/hls_variant/audio_234.m3u8".to_string())
        );

        let fallback_master = "#EXTM3U\n\
#EXT-X-STREAM-INF:BANDWIDTH=800000\n\
high.m3u8\n\
#EXT-X-STREAM-INF:BANDWIDTH=200000\n\
low.m3u8\n";
        assert_eq!(
            pick_hls_media_playlist("https://example.com/live/master.m3u8", fallback_master),
            Some("https://example.com/live/low.m3u8".to_string())
        );

        let media = "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:42\n#EXTINF:2.0,\nseg42.ts\n#EXTINF:2.0,\nhttps://cdn.example.com/seg43.ts\n";
        let (seq, dur, segs) = extract_hls_segments("https://example.com/live/index.m3u8", media);
        assert_eq!(seq, 42);
        assert!((dur - 2.0).abs() < 0.01);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0], (42, "https://example.com/live/seg42.ts".to_string()));
        assert_eq!(segs[1], (43, "https://cdn.example.com/seg43.ts".to_string()));
    }

    #[tokio::test]
    async fn subsonic_resolution_tracks_current_server_and_never_caches_credentials() {
        let st = StreamProxyState {
            ytm: Arc::new(YtmClient::new(None).unwrap()),
            cache: Arc::new(Mutex::new(HashMap::new())),
            downloads: Arc::new(Mutex::new(HashMap::new())),
            cookie: Arc::new(Mutex::new(None)),
            lossless_url: Arc::new(Mutex::new(None)),
            prefer_lossless: Arc::new(Mutex::new(false)),
            jiosaavn_enabled: Arc::new(Mutex::new(false)),
            subsonic_cfg: Arc::new(Mutex::new(None)),
        };
        let cfg = SubsonicServerConfig {
            url: "https://one.example".into(), user: "user".into(), token: "token".into(),
            salt: "salt".into(), server_type: None,
        };
        *st.subsonic_cfg.lock().unwrap() = Some(cfg.clone());
        let first = resolve_for_proxy_mode(&st, "subsonic:123", None, None, false, false).await.unwrap();
        assert!(first.url.starts_with("https://one.example/"));
        st.put_cached("subsonic:123", first);
        assert!(st.cache.lock().unwrap().is_empty());
        *st.subsonic_cfg.lock().unwrap() = Some(SubsonicServerConfig { url: "https://two.example".into(), ..cfg });
        let second = resolve_for_proxy_mode(&st, "subsonic:123", None, None, false, false).await.unwrap();
        assert!(second.url.starts_with("https://two.example/"));
        *st.subsonic_cfg.lock().unwrap() = None;
        assert!(resolve_for_proxy_mode(&st, "subsonic:123", None, None, false, false).await.is_none());
    }

    #[tokio::test]
    #[ignore]
    async fn live_proxy_streams_audio_and_radio_with_cors_pna() {
        let ytm = Arc::new(YtmClient::new(None).unwrap());
        let st = StreamProxyState {
            ytm: ytm.clone(),
            cache: Arc::new(Mutex::new(HashMap::new())),
            downloads: Arc::new(Mutex::new(HashMap::new())),
            cookie: Arc::new(Mutex::new(None)),
            lossless_url: Arc::new(Mutex::new(Some(
                "https://sonora-lossless-addon.kuber-bassi.workers.dev".into(),
            ))),
            prefer_lossless: Arc::new(Mutex::new(false)),
            jiosaavn_enabled: Arc::new(Mutex::new(true)),
            subsonic_cfg: Arc::new(Mutex::new(None)),
        };
        let port = spawn_stream_proxy(st).unwrap();
        let url = format!(
            "http://127.0.0.1:{port}/stream/F2cugaURDHc?title=Tell%20Me&artist=Karan%20Aujla"
        );
        let resp = ytm
            .http_client()
            .get(&url)
            .header("Origin", "http://tauri.localhost")
            .header("Range", "bytes=0-4095")
            .send()
            .await
            .unwrap();
        assert_eq!(
            resp.headers()
                .get("access-control-allow-private-network")
                .and_then(|v| v.to_str().ok()),
            Some("true")
        );
        let bytes = resp.bytes().await.unwrap();
        assert!(bytes.len() >= 1024);

        // Verify Chromium-style open-ended Range: bytes=0- works via chunked 512 KB proxy without 403
        for vid in ["F2cugaURDHc", "34Na4j8AVgA"] {
            let full_url = format!("http://127.0.0.1:{port}/stream/{vid}");
            let mut resp0 = ytm
                .http_client()
                .get(&full_url)
                .header("Origin", "http://tauri.localhost")
                .header("Range", "bytes=0-")
                .send()
                .await
                .unwrap();
            let status = resp0.status();
            let ct = resp0
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            let mut total_read = 0usize;
            while total_read < 700 * 1024 {
                match resp0.chunk().await {
                    Ok(Some(c)) if !c.is_empty() => total_read += c.len(),
                    _ => break,
                }
            }
            println!("Chunked open-range {vid}: HTTP {status} ct={ct} multi_chunk_read={total_read}B");
            assert!(status.is_success() || status.as_u16() == 206);
            assert!(ct.starts_with("audio/"), "expected audio/* ct, got {ct}");
            assert!(total_read > 524_288, "expected multi-chunk read > 512KB, got {total_read}B");
        }

        let stations = ytm.fetch_radio_stations(None).await.unwrap();
        assert!(!stations.is_empty());
        let encoded_station: String =
            url::form_urlencoded::byte_serialize(stations[0].stream_url.as_bytes()).collect();
        let radio_url = format!("http://127.0.0.1:{port}/radio?url={encoded_station}");
        let rresp = ytm
            .http_client()
            .head(&radio_url)
            .send()
            .await
            .unwrap();
        println!("Radio proxy status: {} for {}", rresp.status(), stations[0].name);
        assert!(rresp.status().is_success() || rresp.status().as_u16() == 502);

        let lyr = ytm.fetch_lyrics("Blinding Lights", "The Weeknd", None, Some(200)).await.unwrap();
        assert!(lyr.is_some(), "expected lyrics for Blinding Lights");
        println!("Lyrics source: {:?}", lyr.map(|l| (l.source, l.synced_lines.len())));

        // Verify music video audio + /video/ MP4 stream proxy
        let vid_audio_url = format!("http://127.0.0.1:{port}/stream/7npe1UxdKgo");
        let va_resp = ytm
            .http_client()
            .get(&vid_audio_url)
            .header("Range", "bytes=0-131071")
            .send()
            .await
            .unwrap();
        assert!(va_resp.status().is_success() || va_resp.status().as_u16() == 206);
        let vid_video_url = format!("http://127.0.0.1:{port}/video/7npe1UxdKgo");
        let vv_resp = ytm
            .http_client()
            .get(&vid_video_url)
            .header("Range", "bytes=0-131071")
            .send()
            .await
            .unwrap();
        let vv_ct = vv_resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        println!("Video stream 7npe1UxdKgo: {} ct={vv_ct}", vv_resp.status());
        assert!(vv_resp.status().is_success() || vv_resp.status().as_u16() == 206);
        assert!(vv_ct.starts_with("video/"));
    }

    #[test]
    fn hls_fmp4_and_candidate_fallback_helpers_work() {
        let master = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"audio_hi.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=900000
video_hi.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=128000
video_lo.m3u8
";
        let cands = pick_hls_media_playlists("https://example.com/hls/master.m3u8", master);
        assert_eq!(
            cands,
            vec![
                "https://example.com/hls/audio_hi.m3u8",
                "https://example.com/hls/video_lo.m3u8",
                "https://example.com/hls/video_hi.m3u8",
            ]
        );
        let pl = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:2.0,\nseg1.m4s\n";
        assert_eq!(
            extract_hls_init_map("https://example.com/hls/audio.m3u8", pl).as_deref(),
            Some("https://example.com/hls/init.mp4")
        );
        assert!(looks_like_fmp4(&[0, 0, 0, 24, b'f', b't', b'y', b'p']));
        assert!(!looks_like_fmp4(&[0x47, 0x40, 0x00, 0x10, 0, 0, 0, 0]));
        assert!(looks_like_adts(&[0xFF, 0xF1, 0x50, 0x80, 0x00, 0x1F, 0xFC]));
        assert!(!looks_like_adts(&[0x47, 0x40, 0x00, 0x10, 0, 0, 0]));

        let mut st = TsDemuxState::default();
        assert!(demux_ts_to_adts_aac_stateful(&[0x47; 400], &mut st).is_empty());
    }
