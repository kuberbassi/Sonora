    use super::*;

    fn track(id: &str, title: &str) -> CTrack {
        CTrack {
            id: id.into(),
            title: title.into(),
            artist: "Artist".into(),
            thumb: None,
            length: Some("3:10".into()),
            album: None,
        }
    }

    #[test]
    fn wire_format_matches_android_json_discriminator_and_camel_case() {
        let msg = ConnectMsg::State {
            from: "phone1".into(),
            seq: 100,
            at: 200,
            track: Some(track("dQw4w9WgXcQ", "Song")),
            private: false,
            playing: true,
            pos: 15_000,
            queue: vec![track("aaaaaaaaaaa", "Next")],
            volume: 0.8,
            shuffle: true,
            smart: true,
            can_smart: true,
            repeat: "all".into(),
            autoplay: Some(true),
            since: Some(150),
            quality: Some("Lossless".into()),
            wants: Some(true),
        };
        let encoded = msg.encode().unwrap();
        let val: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(val["type"], "state");
        assert_eq!(val["canSmart"], true);
        let decoded = ConnectMsg::decode(&encoded).unwrap();
        assert_eq!(decoded, msg);
    }

    #[test]
    fn fit_sealed_trims_queue_while_preserving_transfer_start_track() {
        let cipher =
            GroupCipher::from_encoded_secret("AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE")
                .unwrap();
        let queue: Vec<CTrack> = (0..120)
            .map(|i| track(&format!("vid{i:08}"), "Long Title With Padding"))
            .collect();
        let msg = ConnectMsg::Transfer {
            from: "a".into(),
            seq: 1,
            at: 10,
            to: "b".into(),
            id: "req1".into(),
            queue,
            index: 5,
            pos: 4000,
            playing: true,
        };
        let sealed = fit_sealed(&msg, &cipher, 2_000).unwrap();
        assert!(sealed.len() <= 2_000);
        let opened = ConnectMsg::decode(&cipher.open(&sealed).unwrap()).unwrap();
        match opened {
            ConnectMsg::Transfer { queue, index, .. } => {
                assert_eq!(index, 0);
                assert_eq!(queue[0].id, "vid00000005");
            }
            _ => panic!("expected transfer"),
        }
    }

    #[test]
    fn replay_guard_drops_duplicates_out_of_order_and_pre_leave_messages() {
        let mut g = ConnectReplayGuard::default();
        let p1 = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 10,
            at: 10,
            name: "Phone".into(),
            form: "phone".into(),
            active: false,
        };
        let p_old = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 9,
            at: 9,
            name: "Old".into(),
            form: "phone".into(),
            active: false,
        };
        let leave = ConnectMsg::Leave {
            from: "phone".into(),
            seq: 20,
            at: 20,
            next: None,
        };
        let p_pre_leave = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 15,
            at: 15,
            name: "Pre".into(),
            form: "phone".into(),
            active: false,
        };
        assert_eq!(g.accept("desk", &p1), GuardDecision::Accept);
        assert_eq!(g.accept("desk", &p1), GuardDecision::Drop);
        assert_eq!(g.accept("desk", &p_old), GuardDecision::Drop);
        assert_eq!(g.accept("desk", &leave), GuardDecision::Accept);
        assert_eq!(g.accept("desk", &p_pre_leave), GuardDecision::Drop);
    }

    #[test]
    fn stale_leave_triggers_reannounce_instead_of_dropping_device() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 100);
        let p = ConnectMsg::Presence {
            from: "phone".into(),
            seq: 200,
            at: 200,
            name: "Phone".into(),
            form: "phone".into(),
            active: false,
        };
        let _ = core.handle_incoming(p, 200);
        let stale_leave = ConnectMsg::Leave {
            from: "phone".into(),
            seq: 150,
            at: 150,
            next: Some("newsecret".into()),
        };
        let out = core.handle_incoming(stale_leave, 210);
        assert!(out.left_next.is_none());
        assert!(core.view().devices.iter().any(|d| d.id == "phone"));
        assert!(
            out.outgoing
                .iter()
                .any(|m| matches!(m, ConnectMsg::Presence { .. }))
        );
    }

    #[test]
    fn clock_offset_prefers_lowest_rtt_and_adjusts_transfer_pos() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 1_000);
        let _ = core.handle_incoming(
            ConnectMsg::Pong {
                from: "phone".into(),
                seq: 1,
                at: 5_000,
                to: "desk".into(),
                c: 1_000,
                h: 5_200,
            },
            1_400,
        );
        // Phone clock is ~4,000 ms ahead of desk clock (offset = 5200 - 1200 = 4000).
        let transfer = ConnectMsg::Transfer {
            from: "phone".into(),
            seq: 2,
            at: 6_000,
            to: "desk".into(),
            id: "tr1".into(),
            queue: vec![track("dQw4w9WgXcQ", "Song")],
            index: 0,
            pos: 10_000,
            playing: true,
        };
        let outcome = core.handle_incoming(transfer, 2_500);
        let (_, adjusted) = outcome.execute_transfer.expect("transfer accepted");
        // transit = 2500 - (6000 - 4000) = 500 ms -> adjusted = 10500 ms.
        assert_eq!(adjusted, 10_500);
    }

    #[test]
    fn active_device_and_yield_follow_latest_meant_takeover() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 1_000);
        let _ = core.set_local_snapshot(
            Some(LocalSnapshot {
                track: Some(track("aaaaaaaaaaa", "Local")),
                private: false,
                playing: true,
                pos: 0,
                queue: vec![],
                volume: 1.0,
                shuffle: false,
                smart: false,
                can_smart: false,
                repeat: "off".into(),
                autoplay: Some(true),
                quality: None,
                wants: Some(true),
            }),
            1_000,
        );
        assert_eq!(core.active_device_id().as_deref(), Some("desk"));
        let st = ConnectMsg::State {
            from: "phone".into(),
            seq: 5,
            at: 5_000,
            track: Some(track("bbbbbbbbbbb", "Remote")),
            private: false,
            playing: true,
            pos: 0,
            queue: vec![],
            volume: 1.0,
            shuffle: false,
            smart: false,
            can_smart: false,
            repeat: "off".into(),
            autoplay: Some(true),
            since: Some(5_000),
            quality: None,
            wants: Some(true),
        };
        let outcome = core.handle_incoming(st, 5_000);
        assert!(outcome.yield_pause);
        assert_eq!(core.active_device_id().as_deref(), Some("phone"));
    }

    #[test]
    fn tick_prunes_gone_devices_only_when_relays_connected() {
        let mut core = ConnectSessionCore::new("desk".into(), "Desktop".into(), "desktop".into(), 0);
        let _ = core.handle_incoming(
            ConnectMsg::Presence {
                from: "phone".into(),
                seq: 1,
                at: 1_000,
                name: "Phone".into(),
                form: "phone".into(),
                active: false,
            },
            1_000,
        );
        // No relays connected: device stays alive even past GONE_MS.
        let (_, changed_offline) = core.tick(100_000);
        assert!(!changed_offline);
        assert_eq!(core.view().devices.len(), 1);
        // Relays connected: now stale device is pruned after GONE_MS.
        let _ = core.set_relays_connected(1, 100_000);
        let (_, changed_online) = core.tick(200_000);
        assert!(changed_online);
        assert!(core.view().devices.is_empty());
    }
