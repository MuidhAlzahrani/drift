use super::*;

const MAX_AGE: u64 = 14 * 24 * 60 * 60;

fn track(artist: &str, title: &str) -> Track {
    Track {
        id: "dQw4w9WgXcQ".into(),
        title: title.into(),
        artist: artist.into(),
        artists: Vec::new(),
        album: None,
        duration: Some(200),
    }
}

fn scrobble(duration: Option<u32>) -> Scrobble {
    Scrobble {
        artist: "A".into(),
        track: "T".into(),
        album: None,
        duration,
        timestamp: 1_700_000_000,
    }
}

fn listen(tracker: &mut Tracker, from: f64, seconds: f64) -> usize {
    let mut due = 0;
    let steps = (seconds * 10.0) as usize;
    for i in 1..=steps {
        let position = from + i as f64 / 10.0;
        if tracker.tick(PlayState::Playing, position, 0.0).is_some() {
            due += 1;
        }
    }
    due
}

#[test]
fn scrobble_uses_primary_artist_and_trims() {
    let mut t = track("Daft Punk & Pharrell", "  Get Lucky ");
    t.album = Some("  ".into());
    let s = Scrobble::from_track(&t, 5).unwrap();
    assert_eq!(
        (s.artist.as_str(), s.track.as_str()),
        ("Daft Punk", "Get Lucky")
    );
    assert_eq!(s.album, None);
    assert_eq!(s.timestamp, 5);

    t.artists = vec!["Hall & Oates".into(), "X".into()];
    t.album = Some("Album".into());
    let s = Scrobble::from_track(&t, 5).unwrap();
    assert_eq!(s.artist, "Hall & Oates");
    assert_eq!(s.album.as_deref(), Some("Album"));

    assert!(Scrobble::from_track(&track("", "Song"), 5).is_none());
    assert!(Scrobble::from_track(&track("Artist", "  "), 5).is_none());
}

#[test]
fn listening_threshold() {
    assert!(!qualifies(Some(30.0), 30.0), "30s tracks do not count");
    assert!(!qualifies(Some(20.0), 20.0));
    assert!(!qualifies(Some(100.0), 49.9));
    assert!(qualifies(Some(100.0), 50.0));
    assert!(!qualifies(Some(1200.0), 239.0));
    assert!(qualifies(Some(1200.0), 240.0));
    assert!(!qualifies(None, 239.0));
    assert!(qualifies(None, 240.0));
}

#[test]
fn scrobbles_once_at_half_the_track() {
    let mut tracker = Tracker::default();
    tracker.start(scrobble(Some(100)));
    assert_eq!(listen(&mut tracker, 0.0, 49.0), 0);
    assert_eq!(listen(&mut tracker, 49.0, 60.0), 1);
}

#[test]
fn seeking_is_not_listening() {
    let mut tracker = Tracker::default();
    tracker.start(scrobble(Some(100)));
    assert_eq!(listen(&mut tracker, 0.0, 20.0), 0);
    assert_eq!(listen(&mut tracker, 80.0, 20.0), 0);
    assert_eq!(listen(&mut tracker, 10.0, 15.0), 1);
}

#[test]
fn pause_and_loading_are_not_counted() {
    let mut tracker = Tracker::default();
    tracker.start(scrobble(Some(100)));
    assert_eq!(listen(&mut tracker, 0.0, 40.0), 0);
    for _ in 0..100 {
        assert!(tracker.tick(PlayState::Paused, 40.0, 0.0).is_none());
        assert!(tracker.tick(PlayState::Loading, 40.0, 0.0).is_none());
    }
    assert_eq!(listen(&mut tracker, 40.0, 9.0), 0);
    assert_eq!(listen(&mut tracker, 49.0, 2.0), 1);
}

#[test]
fn restart_allows_another_scrobble() {
    let mut tracker = Tracker::default();
    let first = scrobble(Some(60));
    tracker.start(first.clone());
    assert_eq!(listen(&mut tracker, 0.0, 40.0), 1);
    tracker.start(first);
    assert_eq!(listen(&mut tracker, 0.0, 40.0), 1);
}

#[test]
fn short_tracks_never_scrobble() {
    let mut tracker = Tracker::default();
    tracker.start(scrobble(Some(25)));
    assert_eq!(listen(&mut tracker, 0.0, 25.0), 0);
}

#[test]
fn falls_back_to_player_duration() {
    let mut tracker = Tracker::default();
    tracker.start(scrobble(None));
    let mut due = 0;
    for i in 1..=700 {
        if tracker
            .tick(PlayState::Playing, f64::from(i) / 10.0, 100.0)
            .is_some()
        {
            due += 1;
        }
    }
    assert_eq!(due, 1);
}

#[test]
fn idle_tracker_does_nothing() {
    let mut tracker = Tracker::default();
    assert_eq!(listen(&mut tracker, 0.0, 300.0), 0);
    tracker.start(scrobble(Some(100)));
    tracker.clear();
    assert_eq!(listen(&mut tracker, 0.0, 300.0), 0);
}

#[test]
fn queue_limits_and_staleness() {
    let mut queue = Queue {
        items: VecDeque::new(),
        path: None,
        dirty: false,
    };
    for i in 0..(MAX_QUEUE as u64 + 5) {
        let mut s = scrobble(Some(100));
        s.timestamp = 1_000_000 + i;
        queue.push(s);
    }
    assert_eq!(queue.items.len(), MAX_QUEUE);
    assert_eq!(queue.items[0].timestamp, 1_000_005);

    let newest = queue.items.back().unwrap().timestamp;
    queue.drop_stale(newest + MAX_AGE - 100, Some(MAX_AGE));
    assert_eq!(queue.items.len(), 101);
    assert_eq!(queue.front(3).len(), 3);
    queue.remove_front(1000);
    assert!(queue.is_empty());
}

#[test]
fn queue_without_a_max_age_keeps_everything() {
    let mut queue = Queue {
        items: VecDeque::new(),
        path: None,
        dirty: false,
    };
    queue.push(scrobble(Some(100)));
    queue.drop_stale(u64::MAX, None);
    assert_eq!(queue.items.len(), 1);
}

#[test]
fn queue_survives_a_restart() {
    let dir = std::env::temp_dir().join(format!("drift-scrobble-test-{}", std::process::id()));
    let path = dir.join("queue.json");
    let mut queue = Queue::load(Some(path.clone()));
    assert!(queue.is_empty());
    queue.push(scrobble(Some(100)));
    queue.persist().unwrap();

    let reloaded = Queue::load(Some(path.clone()));
    assert_eq!(reloaded.items, queue.items);

    fs::write(&path, "not json").unwrap();
    assert!(Queue::load(Some(path)).is_empty());
    let _ = fs::remove_dir_all(dir);
}
