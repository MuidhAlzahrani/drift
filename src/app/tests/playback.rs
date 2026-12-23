use std::time::Duration;

use super::*;
use crate::media::ytdlp;

pub(super) fn check_pending_playback_events(app: &mut App) {
    app.queue = vec![track("aaaaaaaaaaa", "A"), track("bbbbbbbbbbb", "B")];
    app.current = Some(0);
    app.on_radio = false;
    app.want = Some("aaaaaaaaaaa".into());
    app.play_state = PlayState::Loading;
    app.position = 0.0;
    app.duration = 100.0;
    app.fail_streak = 0;
    let recorded = app.history_data.entries.len();
    app.on_player(PlayerEvent::EndOfFile);
    app.on_player(PlayerEvent::Position(Some(90.0)));
    app.on_player(PlayerEvent::Duration(Some(500.0)));
    app.on_player(PlayerEvent::FileLoaded);
    app.on_player(PlayerEvent::LoadError("previous track failed".into()));
    assert_eq!(app.current, Some(0));
    assert!(app.play_state == PlayState::Loading);
    assert_eq!(
        (app.position, app.duration, app.fail_streak),
        (0.0, 100.0, 0)
    );
    assert_eq!(app.history_data.entries.len(), recorded);

    app.on_player(PlayerEvent::Died);
    assert!(app.play_state == PlayState::Loading);
    app.resume = Some(("aaaaaaaaaaa".into(), 25.0));
    app.stop_playback();
    app.on_player(PlayerEvent::FileLoaded);
    app.on_player(PlayerEvent::EndOfFile);
    assert!(app.play_state == PlayState::Stopped);
    assert!(app.want.is_none() && app.resume.is_none());
    assert_eq!(app.history_data.entries.len(), recorded);
}

pub(super) fn check_sleep_timer(app: &mut App) {
    app.queue = vec![track("aaaaaaaaaaa", "A"), track("bbbbbbbbbbb", "B")];
    app.current = Some(0);
    app.on_radio = false;
    app.want = None;
    app.play_state = PlayState::Playing;

    app.run_command("sleep 30");
    assert!(matches!(app.sleep, Some(Sleep::At(_))));
    assert!(app.sleep_label().is_some_and(|l| l.ends_with('m')));
    app.run_command("sleep off");
    assert!(app.sleep.is_none());

    app.sleep = Some(Sleep::At(Instant::now()));
    app.check_sleep();
    assert!(app.play_state == PlayState::Stopped);
    assert!(app.sleep.is_none());

    app.run_command("sleep song");
    assert!(app.sleep.is_none());

    app.play_state = PlayState::Playing;
    app.run_command("sleep song");
    assert_eq!(app.sleep, Some(Sleep::AfterSong));
    app.on_player(PlayerEvent::EndOfFile);
    assert!(app.play_state == PlayState::Stopped);
    assert!(app.sleep.is_none());
}

pub(super) fn check_playlist_playback(app: &mut App) {
    app.queue.clear();
    app.current = None;
    app.played.clear();
    app.store.playlists.insert(
        "run".into(),
        vec![
            track("rrrrrrrrrr1", "R1"),
            track("rrrrrrrrrr2", "R2"),
            track("rrrrrrrrrr3", "R3"),
        ],
    );

    app.set_view(View::Playlists);
    app.open = Some("run".into());
    app.pl_state.select(Some(0));
    press(app, KeyCode::Enter);
    assert!(app.queue.is_empty());
    assert_eq!(now_title(app), Some("R1"));

    app.enqueue(track("qqqqqqqqqq1", "Q1"));
    app.advance(true);
    assert_eq!(now_title(app), Some("Q1"));
    app.advance(true);
    assert_eq!(now_title(app), Some("R2"));
    app.advance(true);
    assert_eq!(now_title(app), Some("R3"));
    assert_eq!(app.queue.len(), 1);

    app.repeat = RepeatMode::All;
    app.advance(true);
    assert_eq!(now_title(app), Some("R1"));
    app.repeat = RepeatMode::Off;

    app.open = None;
    let i = app.store.playlists.keys().position(|k| k == "run").unwrap();
    app.activate_at(View::Playlists, i);
    assert_eq!(now_title(app), Some("R1"));
    assert_eq!(app.queue.len(), 1);

    app.shuffle = true;
    app.advance(true);
    let first = app.result_cursor.unwrap();
    app.advance(true);
    let second = app.result_cursor.unwrap();
    assert!(first != 0 && second != 0 && first != second);
    app.advance(true);
    assert_eq!(app.result_cursor, Some(second));
    app.shuffle = false;
}

pub(super) fn check_fail_streak_reset(app: &mut App) {
    app.fail_streak = 3;
    app.stop_playback();
    assert_eq!(app.fail_streak, 0);
}

pub(super) fn check_stream_retry(app: &mut App) {
    let id = "retrytest01";
    app.queue = vec![track(id, "Last")];
    app.current = Some(0);
    app.on_radio = false;
    app.resume_radio = false;
    app.stream_retries = 0;
    app.play_state = PlayState::Playing;
    let fail = |app: &mut App| {
        let stream = ytdlp::Stream {
            url: "http://x".into(),
            user_agent: None,
        };
        ytdlp::cache_put(id, stream, Duration::from_secs(60));
        app.want = None;
        app.on_player(PlayerEvent::LoadError("HTTP error 403".into()));
    };

    for n in 1..=3 {
        fail(app);
        assert_eq!((app.stream_retries, app.fail_streak), (n, 0));
        assert!(app.play_state == PlayState::Loading);
        assert_eq!(app.want.as_deref(), Some(id));
    }
    fail(app);
    assert!(app.play_state == PlayState::Stopped);
    let status = app.status.as_ref().unwrap();
    assert!(status.level == Level::Error && status.text.contains("HTTP error 403"));
}

pub(super) fn check_volume_nan(app: &mut App) {
    app.volume = 40;
    app.status = None;
    app.set_volume(Amount::Abs(f64::NAN));
    assert_eq!(app.volume, 40);
    assert!(app
        .status
        .as_ref()
        .is_some_and(|status| status.level == Level::Error));
}
