use super::*;

pub(super) fn check_crossfade(app: &mut App) {
    use crate::app::crossfade::Next;
    use crate::config::Crossfade;

    let long = |id: &str, title: &str, album: Option<&str>| {
        let mut t = track(id, title);
        t.duration = Some(200);
        t.album = album.map(str::to_string);
        t
    };
    let reset = |app: &mut App| {
        app.queue = vec![
            long("aaaaaaaaaaa", "A", None),
            long("bbbbbbbbbbb", "B", None),
            long("ccccccccccc", "C", None),
        ];
        app.current = Some(0);
        app.on_radio = false;
        app.shuffle = false;
        app.repeat = RepeatMode::Off;
        app.sleep = None;
        app.speed = 1.0;
        app.want = None;
        app.resume = None;
        app.play_state = PlayState::Playing;
        app.duration = 200.0;
        app.position = 50.0;
        app.fade_plan = None;
        app.xf_state = Next::Idle;
        app.xf_auto = false;
        app.track_ended = false;
        app.crossfade = Crossfade {
            enabled: true,
            ..Crossfade::default()
        };
    };

    // Off: nothing is planned.
    reset(app);
    app.crossfade.enabled = false;
    app.plan_fade();
    assert!(app.fade_plan.is_none());

    // Skipping uses skip_duration and knows how much of the song is left.
    reset(app);
    app.plan_fade();
    let plan = app.fade_plan.expect("skip plan");
    assert_eq!(plan.len, 2.0);
    assert!(plan.fade_out);
    assert!((plan.remaining - 150.0).abs() < 1e-9);
    app.crossfade.skip_duration = 0.0;
    app.plan_fade();
    assert!(app.fade_plan.is_none(), "skip_duration 0 is a hard cut");

    // A song that ends by itself uses duration, at most half the song.
    reset(app);
    app.xf_auto = true;
    app.plan_fade();
    assert_eq!(app.fade_plan.expect("auto plan").len, 6.0);
    reset(app);
    app.xf_auto = true;
    app.duration = 8.0;
    app.position = 0.0;
    app.plan_fade();
    assert_eq!(app.fade_plan.expect("short plan").len, 4.0);

    // A song that has ended, or a pause, leaves nothing to fade out.
    reset(app);
    app.track_ended = true;
    app.plan_fade();
    assert!(app.fade_plan.is_none());
    assert!(!app.track_ended);
    reset(app);
    app.play_state = PlayState::Paused;
    app.plan_fade();
    assert!(app.fade_plan.is_none());

    // Starting from a stop only fades in, and only when start_fade is set.
    reset(app);
    app.play_state = PlayState::Stopped;
    app.plan_fade();
    assert!(app.fade_plan.is_none());
    app.crossfade.start_fade = 3.0;
    app.plan_fade();
    let plan = app.fade_plan.expect("fade-in plan");
    assert_eq!((plan.len, plan.fade_out), (3.0, false));

    // A second skip while the first still loads keeps the first plan.
    reset(app);
    app.plan_fade();
    app.play_state = PlayState::Loading;
    app.plan_fade();
    assert!(app.fade_plan.is_some());

    // Too early: nothing is picked. Inside the preload window: the next song is
    // picked but the current one keeps playing.
    reset(app);
    app.position = 100.0;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Idle));
    app.position = 174.0;
    app.check_crossfade();
    assert!(matches!(
        app.xf_state,
        Next::Picked(crate::app::navigation::Pick::Queue(1))
    ));
    assert_eq!(app.current, Some(0));

    // At the start of the overlap the next song starts, planned as a crossfade.
    app.position = 192.0;
    app.check_crossfade();
    assert_eq!(app.current, Some(1));
    assert_eq!(app.want.as_deref(), Some("bbbbbbbbbbb"));
    let plan = app.fade_plan.expect("crossfade plan");
    assert_eq!(plan.len, 6.0);
    assert!((plan.remaining - 8.0).abs() < 1e-9);
    assert!(!app.xf_auto);

    // Songs on the same album are left to gapless playback.
    reset(app);
    app.queue[0].album = Some("Rumours".into());
    app.queue[1].album = Some("Rumours".into());
    app.position = 174.0;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Skip));
    app.crossfade.gapless_albums = false;
    app.xf_state = Next::Idle;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Picked(_)));

    // Repeat one, the sleep timer, short songs and unknown lengths never crossfade.
    reset(app);
    app.repeat = RepeatMode::One;
    app.position = 174.0;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Skip));
    reset(app);
    app.sleep = Some(Sleep::AfterSong);
    app.position = 174.0;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Skip));
    reset(app);
    app.duration = 20.0;
    app.position = 15.0;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Idle));
    reset(app);
    app.duration = 0.0;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Idle));
    reset(app);
    app.current = Some(2);
    app.position = 174.0;
    app.check_crossfade();
    assert!(matches!(app.xf_state, Next::Skip), "no next song");

    // mpv's volume reports are not the user's while a fade runs.
    reset(app);
    app.volume = 40;
    app.volume_guard = Some(Instant::now() + std::time::Duration::from_secs(30));
    app.on_player(PlayerEvent::Volume(3.0));
    assert_eq!(app.volume, 40);
    app.volume_guard = None;
    app.on_player(PlayerEvent::Volume(55.0));
    assert_eq!(app.volume, 55);

    reset(app);
    app.crossfade = Crossfade::default();
    app.play_state = PlayState::Stopped;
    app.want = None;
    app.fade_plan = None;
}

/// Plays two real 12 s songs through mpv with a 3 s crossfade and checks the
/// second starts during the first. Needs mpv: `cargo test -- --ignored crossfade_overlaps`.
#[test]
#[ignore]
fn crossfade_overlaps_two_real_songs() {
    use crate::config::Crossfade;
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("drift-test-{}", std::process::id()));
    let audio = dir.join("cache").join("drift").join("audio");
    std::fs::create_dir_all(&audio).unwrap();
    std::env::set_var("DRIFT_CONFIG_DIR", &dir);
    std::env::set_var("DRIFT_STATE_DIR", &dir);
    std::env::set_var("XDG_CACHE_HOME", dir.join("cache"));
    std::env::set_var("DRIFT_MPV_ARGS", "--ao=null");

    let samples: Vec<u8> = (0..8_000u32 * 12)
        .map(|i| if (i / 20) % 2 == 0 { 140 } else { 116 })
        .collect();
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    for field in [16u32.to_le_bytes(), [1, 0, 1, 0], 8000u32.to_le_bytes(), 8000u32.to_le_bytes()] {
        wav.extend_from_slice(&field);
    }
    wav.extend_from_slice(&[1, 0, 8, 0]);
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    wav.extend_from_slice(&samples);
    for id in ["aaaaaaaaaaa", "bbbbbbbbbbb"] {
        std::fs::write(audio.join(format!("{id}.wav")), &wav).unwrap();
    }

    let (tx, rx) = mpsc::channel();
    let mut app = App::new(tx);
    app.crossfade = Crossfade {
        enabled: true,
        duration: 3.0,
        min_track: 5.0,
        ..Crossfade::default()
    };
    let mut a = track("aaaaaaaaaaa", "A");
    a.duration = Some(12);
    let mut b = track("bbbbbbbbbbb", "B");
    b.duration = Some(12);
    app.queue = vec![a, b];
    app.shuffle = false;
    app.play_index(0);

    let start = Instant::now();
    let (mut switched, mut faded, mut done) = (None, None, None);
    while start.elapsed() < Duration::from_secs(30) && done.is_none() {
        if let Ok(ev) = rx.recv_timeout(Duration::from_millis(50)) {
            app.on_event(ev);
        }
        let now = start.elapsed().as_secs_f64();
        if switched.is_none() && app.current == Some(1) {
            switched = Some(now);
        }
        if faded.is_none() && app.xfade.is_some() {
            faded = Some(now);
        }
        if faded.is_some() && app.xfade.is_none() {
            done = Some(now);
        }
    }
    let (switched, faded, done) = (
        switched.expect("the second song started"),
        faded.expect("a fade began"),
        done.expect("the fade finished"),
    );
    // 12 s song, 3 s fade, 2.5 s load lead: the switch is around 6.5 s, long
    // before the first song would end at 12 s, and the fade lasts about 3 s.
    assert!((4.0..9.0).contains(&switched), "switched at {switched}");
    assert!(faded <= switched + 1.0, "fade created at {faded}");
    assert!(done < 12.0, "fade done at {done}");
    assert!(done - switched > 2.0, "fade took {}", done - switched);
    assert!(app.play_state == PlayState::Playing);
    assert_eq!(app.current, Some(1));
    assert_eq!(app.volume, 80);
    assert_eq!(app.history_data.entries.len(), 2);
    app.shutdown();
}
