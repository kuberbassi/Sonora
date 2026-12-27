    use super::*;

    #[test]
    fn parses_clients5_and_classic_google_translate_json() {
        let rm = serde_json::json!([[[null, null, null, "Sada bapu jimidaar, kithon laike deve car?"]]]);
        assert_eq!(
            parse_google_romanize_json(&rm).as_deref(),
            Some("Sada bapu jimidaar, kithon laike deve car?")
        );

        let clients5 = serde_json::json!([["hello world", "es"]]);
        assert_eq!(parse_google_translate_json(&clients5, true).as_deref(), Some("hello world"));

        let multi = serde_json::json!([["line one\n", "es"], ["line two", "es"]]);
        assert_eq!(parse_google_translate_json(&multi, true).as_deref(), Some("line one\nline two"));

        let dj = serde_json::json!({"sentences": [{"trans": "Hola "}, {"trans": "mundo"}]});
        assert_eq!(parse_google_translate_json(&dj, true).as_deref(), Some("Hola mundo"));

        let classic = serde_json::json!([[["Bonjour", "Hello", null, null, 1]]]);
        assert_eq!(parse_google_translate_json(&classic, true).as_deref(), Some("Bonjour"));
    }

    #[test]
    fn parses_lrc_ttml_and_qrc_karaoke_timings() {
        let sample = "[00:12.34] First line\n[00:15.500] Second line\n[01:02.0] Third";
        let lines = parse_lrc(sample);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].start_ms, 12_340);

        let ttml = r#"<tt><body><div><p begin="00:01.000" end="00:03.000"><span begin="00:01.000" end="00:01.800">Hello</span> <span begin="00:01.800" end="00:03.000">world</span></p></div></body></tt>"#;
        let t_lines = parse_ttml_lyrics(ttml);
        assert_eq!(t_lines.len(), 1);
        assert!(t_lines[0].word_synced);
        assert_eq!(t_lines[0].words.len(), 2);
        assert_eq!(t_lines[0].text, "Hello world");

        let qrc = "[1000,2000]Night(1000,800) sky(1800,1200)";
        let q_lines = parse_qrc_lyrics(qrc);
        assert_eq!(q_lines.len(), 1);
        assert!(q_lines[0].word_synced);
        assert_eq!(q_lines[0].words.len(), 2);
    }

    #[test]
    fn cleans_entities_cues_and_aligns_constant_offset() {
        assert_eq!(decode_xml_entities("I&#x27;m &rsquo;here&#33;"), "I'm 'here!");
        assert!(is_cue_or_placeholder("[Chorus]"));
        assert!(is_cue_or_placeholder("(Instrumental)"));
        assert!(!is_cue_or_placeholder("Take me home tonight"));

        let mut target = LyricsBundle {
            synced_lines: parse_lrc(
                "[00:10.00] First line here\n[00:14.00] Second line here\n[00:18.00] Third line here\n[00:22.00] Fourth line here\n[00:26.00] Fifth line here",
            ),
            plain_lyrics: None,
            source: "Better Lyrics".to_string(),
            instrumental: false,
        };
        let reference = LyricsBundle {
            synced_lines: parse_lrc(
                "[00:12.50] First line here\n[00:16.50] Second line here\n[00:20.50] Third line here\n[00:24.50] Fourth line here\n[00:28.50] Fifth line here",
            ),
            plain_lyrics: None,
            source: "SimpMusic".to_string(),
            instrumental: false,
        };
        assert!(align_constant_shift(&mut target, &reference));
        assert_eq!(target.synced_lines[0].start_ms, 12_500);
        assert_eq!(target.synced_lines[4].start_ms, 28_500);
    }

    #[test]
    fn canonical_lyrics_fixtures_cover_scripts_offsets_invalid_and_eof() {
        // 1-3. Hindi, Hinglish, and English script differentiation
        assert_eq!(detect_lyrics_script("आजा पिया तोहे प्यार दूँ"), "devanagari");
        assert_eq!(detect_lyrics_script("Aaja piya tohe pyaar doon"), "latin");
        assert_eq!(detect_lyrics_script("Blinding lights in the city"), "latin");
        assert_eq!(detect_lyrics_script("Hello दुनिया नमस्ते"), "mixed");

        // 4. Multi-line paragraphs / plain lyrics with stray timestamps & CRLF
        let plain = LyricsBundle {
            synced_lines: Vec::new(),
            plain_lyrics: Some("[00:10.00] Line one\r\n\r\n\r\nLine two   here\n[00:20.50]Line three".to_string()),
            source: "LRCLIB".to_string(),
            instrumental: false,
        };
        let cleaned_plain = clean_bundle(plain, Some(180)).unwrap();
        assert!(cleaned_plain.synced_lines.is_empty());
        assert_eq!(
            cleaned_plain.plain_lyrics.as_deref(),
            Some("Line one\n\nLine two here\nLine three")
        );

        // 5-6. Valid synced LRC with gap marker capping previous line; missing timestamps stay empty
        let synced = parse_lrc_with_duration("[00:05.00] First\n[00:08.00]\n[00:15.00] Last", Some(20_000));
        assert_eq!(synced.len(), 2);
        assert_eq!(synced[0].end_ms, 8_000);
        assert_eq!(synced[1].end_ms, 20_000);
        assert!(parse_lrc("Just plain words\nNo timestamps here").is_empty());

        // 7. Invalid timestamps (seconds >= 60, non-numeric, non-ASCII fraction) never panic or parse
        assert!(parse_lrc_timestamp("01:75.00").is_none());
        assert!(parse_lrc_timestamp("xx:12.00").is_none());
        assert!(parse_lrc_timestamp("00:10.२३").is_none());

        // 8. Multiple timestamps per line and duplicate collapse
        let multi = parse_lrc("[00:10.00][00:40.00] Chorus line\n[00:10.01] Chorus line");
        assert_eq!(multi.len(), 3);
        let dedup = clean_bundle(
            LyricsBundle {
                synced_lines: multi,
                plain_lyrics: None,
                source: "LRCLIB".to_string(),
                instrumental: false,
            },
            Some(90),
        )
        .unwrap();
        assert_eq!(dedup.synced_lines.len(), 2);
        assert_eq!(dedup.synced_lines[0].start_ms, 10_000);
        assert_eq!(dedup.synced_lines[1].start_ms, 40_000);

        // 9. [offset:+1500] and [offset:-1000]
        let pos_off = parse_lrc("[offset:+1500]\n[00:10.00] Later line");
        assert_eq!(pos_off[0].start_ms, 8_500);
        let neg_off = parse_lrc("[offset:-1000]\n[00:10.00] Earlier line");
        assert_eq!(neg_off[0].start_ms, 11_000);

        // 10. Empty / unavailable & fake all-zero synced demotion to plain
        assert!(clean_bundle(
            LyricsBundle {
                synced_lines: Vec::new(),
                plain_lyrics: Some("   \n  ".to_string()),
                source: "LRCLIB".to_string(),
                instrumental: false,
            },
            Some(120)
        )
        .is_none());
        let untimed = clean_bundle(
            LyricsBundle {
                synced_lines: parse_lrc("[00:00.00] Line A\n[00:00.00] Line B"),
                plain_lyrics: None,
                source: "LRCLIB".to_string(),
                instrumental: false,
            },
            Some(120),
        )
        .unwrap();
        assert!(untimed.synced_lines.is_empty());
        assert_eq!(untimed.plain_lyrics.as_deref(), Some("Line A\nLine B"));

        // Active line progression, seek, final line, and EOF clearing
        assert_eq!(active_lyric_index(&synced, 2_000, 0, Some(20_000)), None);
        assert_eq!(active_lyric_index(&synced, 5_000, 0, Some(20_000)), Some(0));
        assert_eq!(active_lyric_index(&synced, 16_000, 0, Some(20_000)), Some(1));
        assert_eq!(active_lyric_index(&synced, 20_000, 0, Some(20_000)), None);
        assert_eq!(active_lyric_index(&synced, 22_500, 0, None), None);
        // Deterministic source tie-breaking favors Better Lyrics over LyricsPlus on equal rank
        let bl = LyricsBundle {
            synced_lines: synced.clone(),
            plain_lyrics: None,
            source: "Better Lyrics".to_string(),
            instrumental: false,
        };
        let lp = LyricsBundle {
            synced_lines: synced,
            plain_lyrics: None,
            source: "LyricsPlus".to_string(),
            instrumental: false,
        };
        assert!(bundle_sort_key(&bl) > bundle_sort_key(&lp));
    }
