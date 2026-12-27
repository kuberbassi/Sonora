    use super::*;

    fn source(title: &str, artist: &str, album: &str, seconds: u64) -> TrackIdentity {
        build_track_identity(&SpotifyTrackItem {
            title: title.into(),
            artist: artist.into(),
            album: Some(album.into()),
            duration_ms: seconds * 1000,
            uri: "spotify:track:fixture".into(),
            isrc: None,
            is_explicit: false,
        })
    }

    fn song(title: &str, artist: &str, album: &str, seconds: u64) -> MatchCandidate {
        MatchCandidate {
            video_id: format!("fixture-{seconds}"),
            result_type: "song".into(),
            title: title.into(),
            artist: Some(artist.into()),
            artists: split_artists(artist)
                .into_iter()
                .map(str::to_owned)
                .collect(),
            uploader: Some(artist.into()),
            album: Some(album.into()),
            duration: Some(seconds),
            explicit: None,
            isrc: None,
            verified: true,
            odesli_linked: false,
        }
    }

    #[test]
    fn track_edition_overrides_conflicting_compilation_title() {
        let expected = source(
            "Astronomia - Minecraft Noteblock - Slowed + Reverb",
            "Abtmelody",
            "Astronomia - Minecraft Noteblock (Slowed + Reverb)",
            232,
        );
        let correct = song(
            "Astronomia - Minecraft Noteblock (Slowed + Reverb)",
            "Abtmelody",
            "Astronomia - Minecraft Noteblock (Sped Up)",
            232,
        );
        let wrong = song(
            "Astronomia - Minecraft Noteblock (Sped Up)",
            "Abtmelody",
            "Astronomia - Minecraft Noteblock (Slowed + Reverb)",
            232,
        );
        assert!(confident_match(&expected, &[correct], false).is_some());
        assert!(!evaluate_candidate(&expected, &wrong, false).accepted);
    }

    #[test]
    fn anniversary_mix_can_be_identified_by_release_metadata() {
        let expected = source(
            "Nerves - Anniversary Mix",
            "atsuover, Rageminer",
            "Friday Night Funkin': HAZY RIVER",
            115,
        );
        let correct = song(
            "Nerves",
            "atsuover, Rageminer",
            "HAZY RIVER (Anniversary Mix)",
            115,
        );
        let original = song("Nerves", "atsuover, Rageminer", "HAZY RIVER", 115);
        assert!(confident_match(&expected, &[correct], false).is_some());
        assert!(!evaluate_candidate(&expected, &original, false).accepted);
    }

    #[test]
    fn exact_single_title_and_duration_do_not_override_wrong_artist() {
        let expected = source("Rendezvous", "Kanaria", "Rendezvous", 132);
        let wrong = song("Rendezvous", "Shakurso", "Rendezvous", 134);
        assert!(confident_match(&expected, &[wrong.clone()], false).is_none());
        assert!(corroborated_match(&expected, &[wrong], false).is_none());
    }

    #[test]
    fn exact_title_does_not_override_incompatible_recording_length() {
        let expected = source(
            "Anthem of a Quirky Hipster",
            "Rex Banner",
            "Anthem of a Quirky Hipster",
            90,
        );
        let shorter = song(
            "Anthem of a Quirky Hipster",
            "Rex Banner",
            "Millennial Uplifting Bangers",
            62,
        );
        assert!(!evaluate_candidate(&expected, &shorter, false).accepted);
        let expected = source(
            "Stereo Love",
            "Edward Maya, Vika Jigulina",
            "Stereo Love",
            249,
        );
        let long = song(
            "Stereo Love",
            "Edward Maya, Vika Jigulina",
            "The Stereo Love Show",
            321,
        );
        assert!(!evaluate_candidate(&expected, &long, false).accepted);
    }

    #[test]
    fn shortened_soundtrack_part_is_not_substituted() {
        let expected = source(
            "The Saga of Tanya the Evil Main Theme I",
            "Composer",
            "Original Soundtrack",
            107,
        );
        let wrong = song(
            "The Saga of Tanya the Evil Main Theme",
            "Composer",
            "Original Soundtrack",
            107,
        );
        assert!(!evaluate_candidate(&expected, &wrong, false).accepted);
    }

    #[test]
    fn punctuation_and_edition_title_normalization() {
        assert_eq!(text_similarity("Bhaag D.K. Bose", "Bhaag DK Bose"), 1.0);
        assert_eq!(clean_search_title("|BONKERS|"), "BONKERS");
        let expected = source(
            "Bhaag D.K. Bose, Aandhi Aayi",
            "Ram Sampath",
            "Delhi Belly",
            241,
        );
        let correct = song(
            "Bhaag DK Bose Aandhi Aayi",
            "Ram Sampath",
            "Delhi Belly",
            241,
        );
        let wrong = song(
            "Bhaag DK Bose (Cover)",
            "Another Performer",
            "Delhi Belly",
            241,
        );
        assert!(confident_match(&expected, &[correct, wrong], false).is_some());
    }

    #[test]
    fn acoustic_credit_can_omit_cover_but_never_use_original_performer() {
        let expected = source(
            "Song (Acoustic Cover)",
            "Cover Artist",
            "Acoustic Covers",
            130,
        );
        let correct = song("Song (Acoustic)", "Cover Artist", "Acoustic Covers", 130);
        let wrong = song("Song (Acoustic)", "Original Singer", "Acoustic Covers", 130);
        assert!(confident_match(&expected, &[correct], false).is_some());
        assert!(!evaluate_candidate(&expected, &wrong, false).accepted);
    }

    #[test]
    fn exact_soundtrack_context_recovers_original_upload_but_rejects_gameplay() {
        let expected = source(
            "Headache - Anniversary Mix",
            "atsuover, Rageminer",
            "Friday Night Funkin': HAZY RIVER",
            108,
        );
        let mut upload = song(
            "Headache (New/Anniversary Mix) - Hazy River OST",
            "Yummer",
            "",
            110,
        );
        upload.result_type = "generic-video".into();
        upload.album = None;
        assert!(corroborated_match(&expected, &[upload.clone()], false).is_some());
        upload.title = "Headache (Anniversary Mix) Hazy River FC".into();
        assert!(corroborated_match(&expected, &[upload], false).is_none());
        let expected = source(
            "Hazy River (Title Music)",
            "atsuover",
            "Friday Night Funkin': HAZY RIVER",
            57,
        );
        let mut upload = song(
            "Friday night funkin hazy river OST - title music",
            "Charisma Entertainer",
            "",
            58,
        );
        upload.result_type = "generic-video".into();
        upload.album = None;
        assert!(corroborated_match(&expected, &[upload], false).is_some());
    }

    #[test]
    fn audio_effect_artist_does_not_match_standard_recording() {
        let expected = source("Stereo Love", "8D Tunes", "Stereo Love", 249);
        let standard = song(
            "Stereo Love",
            "Edward Maya, Vika Jigulina",
            "Stereo Love",
            249,
        );
        assert!(!evaluate_candidate(&expected, &standard, false).accepted);
        let tagged = song("Stereo Love (8D Audio)", "8D Tunes", "Stereo Love", 249);
        assert!(confident_match(&expected, &[tagged], false).is_some());
    }
