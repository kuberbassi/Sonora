    use super::*;

    #[test]
    fn c_abi_roundtrips_snapshot_play_shuffle_and_handles_nulls() {
        assert!(sonora_core_init(std::ptr::null()).is_null());

        let dir = std::env::temp_dir().join(format!("sonora_ffi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dir_c = CString::new(dir.to_string_lossy().as_ref()).unwrap();

        let handle = sonora_core_init(dir_c.as_ptr());
        assert!(!handle.is_null());

        let act_play = CString::new("play_tracks").unwrap();
        let payload = CString::new(
            r#"{
              "tracks":[
                {"id":"a","title":"One","artist":"Artist 1","artist_id":null,"album_name":null,"album_id":null,"duration_ms":120000,"duration_text":"2:00","thumbnail_url":null,"is_explicit":false,"queue_source":null},
                {"id":"b","title":"Two","artist":"Artist 2","artist_id":null,"album_name":null,"album_id":null,"duration_ms":150000,"duration_text":"2:30","thumbnail_url":null,"is_explicit":false,"queue_source":null}
              ],
              "start_index": 0,
              "smart_available": true
            }"#,
        )
        .unwrap();

        let resp_ptr = sonora_core_dispatch_json(handle, act_play.as_ptr(), payload.as_ptr());
        let resp_str = unsafe { CStr::from_ptr(resp_ptr) }.to_str().unwrap().to_owned();
        sonora_core_string_free(resp_ptr);

        let parsed: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["data"]["active"]["id"], "a");
        assert_eq!(parsed["data"]["queue"]["items"].as_array().unwrap().len(), 2);

        let snap_ptr = sonora_core_snapshot_json(handle);
        let snap_str = unsafe { CStr::from_ptr(snap_ptr) }.to_str().unwrap().to_owned();
        sonora_core_string_free(snap_ptr);
        let snap: Value = serde_json::from_str(&snap_str).unwrap();
        assert_eq!(snap["ok"], true);
        assert_eq!(snap["data"]["player"]["status"], "Buffering");

        let call = |action: &str, body: &str| -> Value {
            let a = CString::new(action).unwrap();
            let b = CString::new(body).unwrap();
            let ptr = sonora_core_dispatch_json(handle, a.as_ptr(), b.as_ptr());
            let s = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_owned();
            sonora_core_string_free(ptr);
            serde_json::from_str(&s).unwrap()
        };

        let session = call("set_ytm_session_cookie", r#"{"cookie":"session-only"}"#);
        assert_eq!(session["ok"], true);
        let bad_session = call("set_ytm_session_cookie", "{}");
        assert_eq!(bad_session["ok"], false);
        let snap_ptr = sonora_core_snapshot_json(handle);
        let snapshot: Value = serde_json::from_str(unsafe { CStr::from_ptr(snap_ptr) }.to_str().unwrap()).unwrap();
        sonora_core_string_free(snap_ptr);
        assert_eq!(snapshot["data"]["ytm_signed_in"], true);
        let signed_out = call("set_ytm_session_cookie", r#"{"cookie":null}"#);
        assert_eq!(signed_out["ok"], true);

        let traits_saved = call(
            "record_song_traits",
            r#"{"video_id":"a","traits":{"bpm":124.0,"camelot":8,"minor":true,"energy":0.7,"reads":1}}"#,
        );
        assert_eq!(traits_saved["ok"], true);

        let traits_read = call("get_song_traits", r#"{"video_id":"a"}"#);
        assert_eq!(traits_read["data"]["camelot"], 8);

        let preload = call("evaluate_queue_preload", r#"{"unmetered":true,"boost":false}"#);
        assert_eq!(preload["ok"], true);
        assert_eq!(preload["data"]["high_bitrate_indices"], json!([0]));

        let mix = call("plan_automix", r#"{"duration_ms":180000}"#);
        assert_eq!(mix["ok"], true);
        assert_eq!(mix["data"]["out_end_ms"], 180000);

        let rec = call(
            "record_play",
            r#"{"track":{"id":"a","title":"One","artist":"Artist 1","artist_id":null,"album_name":null,"album_id":null,"duration_ms":120000,"duration_text":"2:00","thumbnail_url":null,"is_explicit":false,"queue_source":null},"played_at_ms":1700000000000,"heard_ms":95000}"#,
        );
        assert_eq!(rec["ok"], true);

        let replay = call("replay_stats", r#"{"since_ms":0}"#);
        assert_eq!(replay["ok"], true);
        assert_eq!(replay["data"]["total_plays"], 1);

        let migration = r#"[{"track":{"id":"legacy","title":"Legacy","artist":"Artist","is_explicit":false},"played_at_ms":1700000010000,"heard_ms":45000}]"#;
        assert_eq!(call("migrate_android_history", migration)["data"]["imported"], true);
        assert_eq!(call("migrate_android_history", migration)["data"]["imported"], false);
        assert_eq!(call("replay_stats", r#"{"since_ms":0}"#)["data"]["total_plays"], 2);
        let projection = json!({"likes": [{"track": {"id":"liked-test","title":"Liked","artist":"Artist","is_explicit":false},"liked_at_ms":20}], "playlists": [{"id":"android-list","name":"Android list","tracks":[{"id":"track-test","title":"Track","artist":"Artist","is_explicit":false}]}]});
        assert_eq!(call("project_android_library", &projection.to_string())["data"]["projected"], true);
        assert_eq!(call("list_playlists", "{}")["data"][0]["id"], "android-list");
        assert_eq!(
            call("parse_music_link", r#"{"url":"https://www.deezer.com/track/3135556"}"#)["data"]["kind"],
            "deezer_track"
        );
        assert_eq!(
            call("external_link_in_text", r#"{"text":"Listen: https://music.apple.com/us/album/hello/1"}"#)["data"]["url"],
            "https://music.apple.com/us/album/hello/1"
        );
        assert_eq!(
            call("parse_unitune_found", r#"{"body":"{\"entityUniqueId\":\"K\",\"entitiesByUniqueId\":{\"K\":{\"title\":\"Hello\",\"artistName\":\"Adele\"}}}"}"#)["data"]["title"],
            "Hello"
        );
        assert_eq!(
            call("parse_unitune_platforms", r#"{"body":"{\"linksByPlatform\":{\"spotify\":{\"url\":\"https://open.spotify.com/track/1\"}}}"}"#)["data"]["spotify"],
            "https://open.spotify.com/track/1"
        );
        assert_eq!(
            call("addon_validate_manifest", r#"{"id":"monochrome","name":"Monochrome","version":"1.0","allowDownloads":0,"checkValidLossless":"1"}"#)["data"]["allow_downloads"],
            false
        );
        assert_eq!(call("tg_valid_id", r#"{"text":" 12345 "}"#)["data"]["id"], 12345);
        assert_eq!(
            call("tg_valid_hash", r#"{"text":"0123456789ABCDEF0123456789ABCDEF"}"#)["data"]["hash"],
            "0123456789abcdef0123456789abcdef"
        );
        assert_eq!(
            call("smart_download_allowed", r#"{"enabled":true,"wifi":true,"charging":false,"battery":50,"minimum":30,"free_bytes":600000000}"#)["data"]["allowed"],
            true
        );
        assert_eq!(
            call("smart_download_allowed", r#"{"enabled":true,"wifi":true,"charging":false,"battery":20,"minimum":30,"free_bytes":600000000}"#)["data"]["allowed"],
            false
        );
        assert_eq!(call("trait_key_steps", r#"{"a":8,"a_minor":true,"b":8,"b_minor":false}"#)["data"]["steps"], 0);
        assert!(call("trait_tempo_gap", r#"{"a":70.0,"b":140.0}"#)["data"]["gap"].as_f64().unwrap() < 0.01);
        assert!(call("trait_roughness", r#"{"from":{"bpm":120.0,"camelot":8,"minor":true,"energy":0.5,"reads":1},"to":{"bpm":120.0,"camelot":8,"minor":true,"energy":0.5,"reads":1}}"#)["data"]["roughness"].as_f64().unwrap() < 0.01);
        assert_eq!(
            call("releases_diff", r#"{"known_ids":["MPRE1"],"current_ids":["MPRE2","MPRE1"]}"#)["data"]["fresh_ids"],
            json!(["MPRE2"])
        );
        assert_eq!(call("tg_parse_id", r#"{"id":"tg:-100123:99"}"#)["data"]["valid"], true);
        let cache_name = call("tg_cache_filename", r#"{"file_unique_id":"../abc","ext":"flac"}"#);
        assert!(cache_name["data"]["filename"].as_str().unwrap().ends_with(".flac"));
        assert!(!cache_name["data"]["filename"].as_str().unwrap().contains(".."));
        assert_eq!(call("together_valid_code", r#"{"code":"K7QXM2PA9DTE"}"#)["data"]["valid"], true);
        assert_eq!(call("together_valid_code", r#"{"code":"AB12CD"}"#)["data"]["valid"], false);
        assert_eq!(call("together_parse_code", r#"{"text":"https://sonora.kuberbassi.com/together/#code=k7qx-m2pa-9dte"}"#)["data"]["code"], "K7QXM2PA9DTE");
        assert_eq!(call("eq_presets", "{}")["data"]["Bass Boost"][0], 6.0);
        assert_eq!(call("should_report_youtube_play", r#"{"video_id":"dQw4w9WgXcQ","heard_ms":30000,"duration_ms":212000}"#)["data"]["report"], true);
        assert_eq!(call("should_report_youtube_play", r#"{"video_id":"local_12345","heard_ms":60000,"duration_ms":120000}"#)["data"]["report"], false);
        assert_eq!(call("album_bare_title", r#"{"title":"Song (From \"Film\")"}"#)["data"]["title"], "Song");
        assert_eq!(call("album_same_title", r#"{"a":"Song (Official Video)","b":"Song"}"#)["data"]["same"], true);
        assert_eq!(call("album_from_title", r#"{"title":"Song [From the film \"Jeeva\"]"}"#)["data"]["from"], "Jeeva");
        assert_eq!(call("album_shares_artist", r#"{"theirs":"Asha Bhosle & R. D. Burman","ours":"Rahul Dev Burman"}"#)["data"]["shares"], true);
        let packed = call("together_pack_voice", r#"{"frames":[[1,2,3],[4,5]]}"#);
        let unpacked = call("together_unpack_voice", &json!({"data": packed["data"]["packed"]}).to_string());
        assert_eq!(unpacked["data"]["frames"], json!([[1,2,3],[4,5]]));
        let plan = call(
            "android_negotiate_output",
            r#"{"source_rate_hz":96000,"source_bits":24,"prefer_exclusive":true,"prefer_usb_direct":true,"caps":{"shared_sample_rate_hz":48000,"exclusive_supported":true,"usb_dac_attached":true,"supported_rates_hz":[44100,48000,96000],"supported_bit_depths":[16,24]}}"#,
        );
        assert_eq!(plan["data"]["mode"], "UsbDirectUac");
        let created_folders = call("create_playlist_folder", r#"{"name":"Favorites"}"#);
        assert_eq!(created_folders["ok"], true);
        let folder_id = created_folders["data"][0]["id"].as_str().unwrap().to_string();
        assert_eq!(call("list_playlist_folders", "{}")["data"][0]["name"], "Favorites");
        assert_eq!(
            call("rename_playlist_folder", &json!({"id": folder_id, "name": "Top Picks"}).to_string())["data"][0]["name"],
            "Top Picks"
        );
        let moved = call("move_playlist_to_folder", &json!({"playlist_id": "android-list", "folder_id": folder_id}).to_string());
        assert_eq!(moved["data"][0]["folder_id"], folder_id);
        let pinned = call("set_playlist_pinned", r#"{"playlist_id":"android-list","pinned":true}"#);
        assert_eq!(pinned["data"][0]["pinned"], true);
        let updated = call(
            "update_playlist_details",
            r#"{"playlist_id":"android-list","description":"Updated desc"}"#,
        );
        assert_eq!(updated["data"][0]["description"], "Updated desc");
        let dup = call("duplicate_playlist", r#"{"playlist_id":"android-list","new_name":"Android list Copy"}"#);
        assert_eq!(dup["data"].as_array().unwrap().len(), 2);
        let bulk_add = call(
            "add_tracks_to_playlist",
            r#"{"playlist_id":"android-list","tracks":[{"id":"track-test","title":"Track","artist":"Artist","is_explicit":false},{"id":"track-2","title":"Track 2","artist":"Artist","is_explicit":false}],"skip_duplicates":true}"#,
        );
        assert_eq!(bulk_add["data"]["added"], 1);
        let reordered_t = call("reorder_playlist_tracks", r#"{"playlist_id":"android-list","from_index":1,"to_index":0}"#);
        assert_eq!(reordered_t["data"][0]["id"], "track-2");
        let removed_t = call("remove_tracks_from_playlist", r#"{"playlist_id":"android-list","positions":[1]}"#);
        assert_eq!(removed_t["data"]["removed"], 1);
        let deleted_folder = call("delete_playlist_folder", &json!({"id": folder_id}).to_string());
        assert_eq!(deleted_folder["data"]["folders"].as_array().unwrap().len(), 0);
        assert_eq!(deleted_folder["data"]["playlists"][0]["folder_id"].is_null(), true);
        assert_eq!(call("playlist_unique_append", r#"{"existing":["a"],"incoming":["a","b","b","c"]}"#)["data"], json!([1,3]));
        let history = json!({"existing": [], "sections": [{"title":"Today","tracks":[{"id":"history-track","title":"Track","artist":"Artist","is_explicit":false,"duration_ms":120000}]}], "now": 1800043200000i64, "today":1800000000000i64});
        let planned = call("plan_account_listens", &history.to_string());
        assert_eq!(planned["data"][0]["track"]["id"], "history-track");
        assert_eq!(planned["data"][0]["heard_ms"], 120000);
        let control: Value = serde_json::from_str(include_str!("../../../../web/app/src/connect/vectors.json")).unwrap();
        let group = call("connect_group_tag", &json!({"secret": control["secret"]}).to_string());
        assert_eq!(group["data"], control["tag"]);
        let opened_control = call("connect_group_open", &json!({"secret": control["secret"], "text": control["sealed"]}).to_string());
        assert_eq!(opened_control["data"], control["plain"]);
        let signed_control = call("connect_event_sign", &json!({"key": control["secret"], "kind": 21421, "tags": [["t", control["tag"]]], "content": control["sealed"], "created_at": 1800000000}).to_string());
        assert_eq!(signed_control["ok"], true);
        assert_eq!(call("connect_event_verify", &signed_control["data"].to_string())["data"], true);
        assert_eq!(call("connect_guard_reset", "{}")["data"]["reset"], true);
        let p_msg = r#"{"type":"presence","from":"phone1","seq":10,"at":10,"name":"Phone","form":"phone","active":false}"#;
        assert_eq!(
            call("connect_guard_accept", &json!({"my_id": "desk1", "msg_json": p_msg}).to_string())["data"]["decision"],
            "accept"
        );
        assert_eq!(
            call("connect_guard_accept", &json!({"my_id": "desk1", "msg_json": p_msg}).to_string())["data"]["decision"],
            "drop"
        );
        let fit_res = call("connect_fit_msg", &json!({"secret": control["secret"], "msg_json": p_msg}).to_string());
        assert_eq!(fit_res["ok"], true);
        let active_res = call(
            "connect_active_device",
            &json!({"my_id": "desk1", "mine": null, "mine_at": 0, "others": []}).to_string(),
        );
        assert!(active_res["data"]["active_id"].is_null());
        let vector: Value = serde_json::from_str(include_str!("../../../../web/app/src/connect/playsVectors.json")).unwrap();
        let args = json!({"secret": vector["secret"], "event": vector["event"]});
        let opened = call("connect_play_mail_open", &args.to_string());
        assert_eq!(opened["ok"], true);
        let sealed = call("connect_play_mail_seal", &json!({"secret": vector["secret"], "box_data": opened["data"], "created_at": 1800000000}).to_string());
        assert_eq!(sealed["ok"], true);
        assert_eq!(call("connect_play_mail_open", &json!({"secret": vector["secret"], "event": sealed["data"]}).to_string())["data"], opened["data"]);

        let sub_session = call("sync_subsonic_session_config", r#"{"config":{"url":"https://music.example","user":"test","token":"sample","salt":"sample","server_type":null}}"#);
        assert_eq!(sub_session["data"]["connected"], true);
        let bad_sub_session = call("sync_subsonic_session_config", "{}");
        assert_eq!(bad_sub_session["ok"], false);
        assert_eq!(call("subsonic_status", "{}")["data"]["connected"], true);
        assert_eq!(call("sync_subsonic_session_config", r#"{"config":null}"#)["data"]["connected"], false);

        let sub_status = call("subsonic_status", "{}");
        assert_eq!(sub_status["ok"], true);
        assert_eq!(sub_status["data"]["connected"], false);

        let followed = call(
            "follow_artist",
            r#"{"browse_id":"UCartist1","name":"Test Artist","known_release_ids":["MPREb_1"]}"#,
        );
        assert_eq!(followed["ok"], true);
        assert_eq!(followed["data"].as_array().unwrap().len(), 1);

        let unfollowed = call("unfollow_artist", r#"{"browse_id":"UCartist1"}"#);
        assert_eq!(unfollowed["ok"], true);
        assert!(unfollowed["data"].as_array().unwrap().is_empty());

        let invalid = call("migrate_android_followed_artists", r#"{"artists":[{"browse_id":"","name":"Bad","followed_at_ms":1}]}"#);
        assert_eq!(invalid["ok"], false);
        let migration = call("migrate_android_followed_artists", r#"{"artists":[{"browse_id":"UClegacy","name":"Legacy","thumbnail_url":null,"known_release_ids":["release"],"followed_at_ms":42}]}"#);
        assert_eq!(migration["data"]["imported"], true);
        let imported = call("list_followed_artists", "{}");
        assert_eq!(imported["data"][0]["known_release_ids"], json!(["release"]));
        assert_eq!(imported["data"][0]["followed_at_ms"], 42);
        assert_eq!(call("migrate_android_followed_artists", r#"{"artists":[]}"#)["data"]["imported"], false);
        let known = call("update_followed_known", r#"{"browse_id":"UClegacy","known_release_ids":["next"]}"#);
        assert_eq!(known["ok"], true);
        assert_eq!(call("list_followed_artists", "{}")["data"][0]["known_release_ids"], json!(["next"]));
        assert_eq!(call("unfollow_artist", r#"{"browse_id":"UClegacy"}"#)["ok"], true);
        assert_eq!(call("update_followed_known", r#"{"browse_id":"UClegacy","known_release_ids":["late"]}"#)["ok"], true);
        assert!(call("list_followed_artists", "{}")["data"].as_array().unwrap().is_empty());

        let sb_prefix = call("sponsorblock_hash_prefix", r#"{"video_id":"dQw4w9WgXcQ"}"#);
        assert_eq!(sb_prefix["data"]["prefix"].as_str().unwrap().len(), 4);
        assert_eq!(sb_prefix["data"]["prefix"], "5f6b");
        let sb_parsed = call(
            "sponsorblock_parse_prefix",
            &json!({
                "video_id": "wantedVideo",
                "body": r#"[{"videoID":"other","segments":[{"segment":[1,2],"category":"sponsor","actionType":"skip"}]},{"videoID":"wantedVideo","segments":[{"segment":[200.5,231.0],"category":"music_offtopic","actionType":"skip","UUID":"b","videoDuration":240.2},{"segment":[0,12.25],"category":"intro","actionType":"skip","UUID":"a","videoDuration":240.2},{"segment":[50,60],"category":"sponsor","actionType":"mute"},{"segment":[70,65],"category":"sponsor","actionType":"skip"}]}]"#
            }).to_string(),
        );
        assert_eq!(sb_parsed["data"].as_array().unwrap().len(), 2);
        assert_eq!(sb_parsed["data"][0]["start_ms"], 0);
        assert_eq!(sb_parsed["data"][0]["end_ms"], 12250);
        assert_eq!(sb_parsed["data"][0]["uuid"], "a");
        assert_eq!(sb_parsed["data"][0]["video_duration_ms"], 240200);
        assert_eq!(sb_parsed["data"][1]["start_ms"], 200500);
        assert_eq!(sb_parsed["data"][1]["uuid"], "b");

        let chapter_url = call(
            "audiobook_chapter_url",
            r#"{"chapter_id":"book:pride_prejudice/ch01.mp3"}"#,
        );
        assert_eq!(
            chapter_url["data"]["url"],
            "https://archive.org/download/pride_prejudice/ch01.mp3"
        );

        let contract = call("contract_info", r#"{"_epoch":7}"#);
        assert_eq!(contract["v"], 1);
        assert_eq!(contract["ok"], true);
        assert_eq!(contract["epoch"], 7);
        assert_eq!(contract["data"]["version"], 1);
        assert_eq!(contract["data"]["supports_epoch"], true);
        assert_eq!(contract["data"]["supports_cancel"], true);

        let unknown_act = CString::new("nope").unwrap();
        let err_ptr = sonora_core_dispatch_json(handle, unknown_act.as_ptr(), std::ptr::null());
        let err_str = unsafe { CStr::from_ptr(err_ptr) }.to_str().unwrap().to_owned();
        sonora_core_string_free(err_ptr);
        let err_val: Value = serde_json::from_str(&err_str).unwrap();
        assert_eq!(err_val["v"], 1);
        assert_eq!(err_val["ok"], false);
        assert_eq!(err_val["error_info"]["code"], "invalid_input");
        assert_eq!(err_val["error_info"]["retryable"], false);

        sonora_core_free(handle);
        let _ = std::fs::remove_dir_all(&dir);
    }
