use super::*;

fn track(id: &str, artist: &str) -> Track {
    Track {
        id: id.into(),
        title: format!("Title {id}"),
        artist: artist.into(),
        artist_id: None,
        album_name: Some("Album".into()),
        album_id: None,
        duration_ms: Some(180_000),
        duration_text: Some("3:00".into()),
        thumbnail_url: None,
        is_explicit: false,
        queue_source: None,
        is_video: false,
    }
}

#[test]
fn shuffle_preserves_anchor_and_user_slots_and_restores_exact_order() {
    let mut q = PlaybackQueueEngine::default();
    let list = vec![
        track("a", "Artist A"),
        track("b", "Artist B"),
        track("a", "Artist A"), // duplicate track id handled accurately
        track("c", "Artist C"),
        track("d", "Artist D"),
    ];
    q.replace_with_list(list, 0, Some("PL1".into()), true);
    q.enqueue_next(vec![track("u1", "Manual User")]);

    assert_eq!(q.items().len(), 6);
    assert_eq!(q.items()[1].track.id, "u1");

    let mode = q.toggle_shuffle(42, None);
    assert_eq!(mode, ShuffleMode::On);
    // Active anchor & manual user item stay pinned at indices 0 and 1
    assert_eq!(q.items()[0].track.id, "a");
    assert_eq!(q.items()[1].track.id, "u1");
    assert_eq!(q.items()[1].tier, QueueTier::User);

    // Turn shuffle to Smart then Off -> restores pre-shuffle order cleanly
    assert_eq!(q.toggle_shuffle(42, None), ShuffleMode::Smart);
    assert_eq!(q.toggle_shuffle(42, None), ShuffleMode::Off);
    let ids: Vec<&str> = q.items().iter().map(|i| i.track.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "u1", "b", "a", "c", "d"]);
}

#[test]
fn smart_shuffle_interleaves_every_four_and_strips_unkept_on_off() {
    let mut q = PlaybackQueueEngine::default();
    let list: Vec<Track> = (0..9).map(|i| track(&format!("c{i}"), &format!("Art{i}"))).collect();
    q.replace_with_list(list, 0, Some("PL_OWN".into()), true);
    q.set_shuffle_mode(ShuffleMode::Smart, 99, None);

    let recs = vec![
        track("c3", "Art3"), // already in queue -> skipped
        track("hidden_song", "Hidden"),
        track("s1", "Rec 1"),
        track("s2", "Rec 2"),
        track("s3", "Rec 3"),
    ];
    let hidden_ids = HashSet::from(["hidden_song".to_string()]);
    let hidden_artists = HashSet::new();
    let inserted = q.apply_smart_recommendations(recs, &hidden_ids, &hidden_artists);
    assert_eq!(inserted, 2); // 8 upcoming context songs -> positions after 4 and 8

    let smart_ids: Vec<&str> = q
        .items()
        .iter()
        .filter(|i| i.smart_shuffle)
        .map(|i| i.track.id.as_str())
        .collect();
    assert_eq!(smart_ids, vec!["s1", "s2"]);

    // Keep "s1" permanently before turning Smart Shuffle off
    q.keep_smart_track("s1");
    q.set_shuffle_mode(ShuffleMode::Off, 99, None);
    let remaining_ids: Vec<&str> = q.items().iter().map(|i| i.track.id.as_str()).collect();
    assert!(remaining_ids.contains(&"s1"));
    assert!(!remaining_ids.contains(&"s2"));
}

#[test]
fn play_next_preserves_fifo_and_duplicate_occurrences() {
    let mut q = PlaybackQueueEngine::default();
    q.replace_with_list(vec![track("a", "A"), track("b", "B")], 0, None, false);
    q.enqueue_last(vec![track("z", "Z")]);
    q.enqueue_next(vec![track("x", "X")]);
    q.enqueue_next(vec![track("x", "X"), track("y", "Y")]);
    let snapshot = q.snapshot();
    assert_eq!(snapshot.items.iter().map(|item| item.track.id.as_str()).collect::<Vec<_>>(), vec!["a", "x", "x", "y", "b", "z"]);
    assert_ne!(snapshot.items[1].queue_item_id, snapshot.items[2].queue_item_id);
    q.remove_at(2);
    assert_eq!(q.snapshot().items[1].queue_item_id, snapshot.items[1].queue_item_id);
    assert_eq!(q.clear_upcoming(), 4);
    assert_eq!(q.current_track().unwrap().id, "a");
}

#[test]
fn repeat_and_previous_follow_exact_boundaries() {
    let mut q = PlaybackQueueEngine::default();
    q.replace_with_list(vec![track("1", "A"), track("2", "B")], 0, None, false);

    q.set_repeat(RepeatMode::One);
    assert_eq!(q.step_next(true).unwrap().id, "1");
    assert_eq!(q.step_next(false).unwrap().id, "2");

    // > 3000ms restarts track 2
    assert_eq!(
        q.step_previous(4_500),
        StepPreviousOutcome::RestartCurrent(track("2", "B"))
    );
    // <= 3000ms switches back to index 0
    assert_eq!(
        q.step_previous(1_200),
        StepPreviousOutcome::Switched(0, track("1", "A"))
    );

    q.set_repeat(RepeatMode::All);
    assert_eq!(
        q.step_previous(0),
        StepPreviousOutcome::RestartCurrent(track("1", "A"))
    );
    assert_eq!(q.step_next(false).unwrap().id, "2");
    assert_eq!(q.step_next(false).unwrap().id, "1");
}

#[test]
fn move_and_remove_keep_current_index_consistent() {
    let mut q = PlaybackQueueEngine::default();
    q.replace_with_list(
        vec![track("0", "A"), track("1", "B"), track("2", "C")],
        1,
        None,
        false,
    );
    assert!(q.move_item(0, 2));
    assert_eq!(q.current_index(), Some(0));
    assert_eq!(q.current_track().unwrap().id, "1");

    // Removing active track transitions cleanly to the next available song
    let changed = q.remove_at(0);
    assert!(matches!(changed, Some(Some(ref t)) if t.id == "2"));
    assert_eq!(q.current_index(), Some(0));
}

#[test]
fn autoplay_skip_streak_promotes_last_played_through_seed() {
    let mut q = PlaybackQueueEngine::default();
    q.replace_with_list(vec![track("cur", "Karan Aujla")], 0, None, false);
    let mut sess = SessionContext::default();
    sess.autoplay_skip_streak = 2;
    sess.played_through_tracks.push(track("good", "Diljit Dosanjh"));

    let seeds = q.autoplay_seeds(&sess);
    assert_eq!(seeds[0].id, "good");
    assert_eq!(seeds[1].id, "cur");
}

#[test]
fn trait_smoother_eases_jarring_transition_without_artist_clash() {
    let mut traits = HashMap::new();
    // t0 (calm 90bpm) -> t1 (intense 175bpm) is jarring; t2 (calm 94bpm) flows after t0.
    traits.insert("t0".to_string(), SongTraits::new(Some(90.0), Some(8), Some(false), 0.25, 1));
    traits.insert("t1".to_string(), SongTraits::new(Some(175.0), Some(2), Some(true), 0.95, 1));
    traits.insert("t2".to_string(), SongTraits::new(Some(94.0), Some(9), Some(false), 0.30, 1));
    traits.insert("t3".to_string(), SongTraits::new(Some(168.0), Some(3), Some(true), 0.85, 1));

    let smoothed = PlaybackQueueEngine::smooth_tracks_by_traits(
        vec![
            track("t0", "Artist Zero"),
            track("t1", "Artist One"),
            track("t2", "Artist Two"),
            track("t3", "Artist Three"),
        ],
        None,
        &traits,
    );
    assert_eq!(smoothed[1].id, "t2");
    assert_eq!(smoothed[2].id, "t1");
}

#[test]
fn preserve_shuffle_keeps_selected_track_and_shuffles_rest() {
    let mut q = PlaybackQueueEngine::default();
    let list: Vec<Track> = (0..6)
        .map(|i| track(&format!("p{i}"), &format!("Artist {i}")))
        .collect();
    q.replace_with_list(list.clone(), 0, Some("PL".into()), false);
    assert_eq!(q.toggle_shuffle(7, None), ShuffleMode::On);

    let active = q.replace_with_list_options(
        list,
        3,
        Some("PL".into()),
        false,
        true,
        false,
        99,
        None,
        None,
    );
    assert_eq!(active.unwrap().id, "p3");
    assert_eq!(q.current_index(), Some(0));
    assert_eq!(q.shuffle_mode(), ShuffleMode::On);
    assert_eq!(q.items().len(), 6);

    // Turning shuffle off restores the remaining rotated order cleanly.
    assert_eq!(q.toggle_shuffle(99, None), ShuffleMode::Off);
    let ids: Vec<&str> = q.items().iter().map(|i| i.track.id.as_str()).collect();
    assert_eq!(ids, vec!["p3", "p4", "p5", "p0", "p1", "p2"]);
}

#[test]
fn start_shuffled_revision_replace_upcoming_patch_and_persist_round_trip() {
    let mut q = PlaybackQueueEngine::default();
    let list: Vec<Track> = (0..5)
        .map(|i| track(&format!("s{i}"), &format!("Artist {i}")))
        .collect();
    let first = q.replace_with_list_options(list, 0, None, false, false, true, 42, None, None);
    assert!(first.is_some());
    assert_eq!(q.shuffle_mode(), ShuffleMode::On);
    let r_start = q.revision();
    assert!(r_start >= 1);

    q.enqueue_next(vec![track("u1", "User 1")]);
    let r_enq = q.revision();
    assert!(r_enq > r_start);

    let epoch_before_patch = q.epoch();
    let mut patches = HashMap::new();
    patches.insert("u1".to_string(), (Some(245_000), Some("4:05".to_string())));
    let mut blank = track("blank", "Blank");
    blank.duration_ms = None;
    blank.duration_text = None;
    q.enqueue_last(vec![blank]);
    patches.insert("blank".to_string(), (Some(123_000), Some("2:03".to_string())));
    assert!(q.patch_tracks(&patches));
    assert_eq!(q.epoch(), epoch_before_patch);
    assert!(q.revision() > r_enq);
    let patched = q.items().iter().find(|i| i.track.id == "blank").unwrap();
    assert_eq!(patched.track.duration_ms, Some(123_000));
    assert_eq!(patched.track.duration_text.as_deref(), Some("2:03"));

    let persisted = q.export_persisted(54_321);
    let raw = serde_json::to_string(&persisted).expect("serialize persisted queue");
    let parsed: PersistedQueueState = serde_json::from_str(&raw).expect("deserialize");
    let mut restored = PlaybackQueueEngine::default();
    restored.restore_persisted(parsed);
    assert_eq!(restored.snapshot().items, q.snapshot().items);
    assert_eq!(restored.current_index(), q.current_index());
    assert_eq!(restored.shuffle_mode(), ShuffleMode::On);
    assert_eq!(restored.revision(), q.revision());

    // Replace upcoming keeps active track & epoch unchanged while bumping revision.
    let r_before = restored.revision();
    let e_before = restored.epoch();
    assert_eq!(restored.replace_upcoming(vec![track("r1", "Room 1")]), 1);
    assert_eq!(restored.epoch(), e_before);
    assert!(restored.revision() > r_before);
    assert_eq!(restored.items().len(), 2);
    assert_eq!(restored.items()[1].track.id, "r1");
}
