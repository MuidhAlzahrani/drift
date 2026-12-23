use std::collections::HashSet;
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{App, AppEvent, Level, MenuAction, Mode, PlayState, Sleep, View};
use crate::app::command::{Amount, DownloadTarget};
use crate::config::Audio;
use crate::media::download;
use crate::config::keys::Keymap;
use crate::data::model::{RepeatMode, Track};
use crate::media::player::PlayerEvent;
use crate::data::store::LIKED_SONGS;
use crate::media::ytmusic::Page;

use crate::config::keys::Keys;
use std::sync::mpsc;

mod crossfade;
mod downloads;
mod library;
mod playback;

use crossfade::*;
use downloads::*;
use library::*;
use playback::*;

fn track(id: &str, title: &str) -> Track {
    Track {
        id: id.into(),
        title: title.into(),
        artist: "Artist".into(),
        artists: Vec::new(),
        album: None,
        duration: Some(100),
    }
}

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn now_title(app: &App) -> Option<&str> {
    app.now_track().map(|t| t.title.as_str())
}

fn check_custom_keys(app: &mut App) {
    let custom = [
        ("move_down", Keys::Many(vec!["e".into()])),
        ("go_top", Keys::One("zz".into())),
        ("quit", Keys::One("Q".into())),
    ];
    let custom = custom.into_iter().map(|(k, v)| (k.into(), v)).collect();
    app.keymap = Keymap::build(&custom).unwrap();

    app.results = (0..5).map(|i| track(&format!("{i:011}"), "T")).collect();
    app.view = View::Results;
    app.states[View::Results.idx()].select(Some(0));

    press(app, KeyCode::Char('j'));
    assert_eq!(app.selected(), 0);
    press(app, KeyCode::Char('e'));
    assert_eq!(app.selected(), 1);
    press(app, KeyCode::Char('2'));
    press(app, KeyCode::Char('e'));
    assert_eq!(app.selected(), 3);
    press(app, KeyCode::Char('z'));
    assert!(app.count.is_none() && !app.pending.is_empty());
    press(app, KeyCode::Char('z'));
    assert_eq!(app.selected(), 0);
    assert!(app.pending.is_empty());

    press(app, KeyCode::Char('q'));
    assert!(!app.should_quit);
    press(app, KeyCode::Char('Q'));
    assert!(app.should_quit);
    app.should_quit = false;
    app.keymap = Keymap::default();
}

#[test]
fn playlist_drill_in() {
    let dir = std::env::temp_dir().join(format!("drift-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("DRIFT_CONFIG_DIR", &dir);
    std::env::set_var("DRIFT_STATE_DIR", &dir);

    let (tx, _rx) = mpsc::channel();
    let mut app = App::new(tx);
    app.store.playlists.clear(); // drop the scanned local-files playlist
    app.store.playlists.insert(
        "mix".into(),
        vec![
            track("aaaaaaaaaaa", "A"),
            track("bbbbbbbbbbb", "B"),
            track("ccccccccccc", "C"),
        ],
    );
    app.store
        .playlists
        .insert("other".into(), vec![track("ddddddddddd", "D")]);

    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.view, View::Playlists);
    assert!(!app.in_playlist());

    press(&mut app, KeyCode::Right);
    assert!(app.in_playlist());
    assert_eq!(app.open.as_deref(), Some("mix"));
    assert_eq!(app.selected(), 0);

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.selected(), 2);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.selected(), 2);

    press(&mut app, KeyCode::Char('K'));
    let ids: Vec<&str> = app.store.playlists["mix"]
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ids, ["aaaaaaaaaaa", "ccccccccccc", "bbbbbbbbbbb"]);
    assert_eq!(app.selected(), 1);

    press(&mut app, KeyCode::Char('x'));
    let ids: Vec<&str> = app.store.playlists["mix"]
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ids, ["aaaaaaaaaaa", "bbbbbbbbbbb"]);
    assert_eq!(app.selected(), 1);

    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.store.playlists["mix"].len(), 1);
    assert_eq!(app.selected(), 0);

    assert_eq!(app.store.playlists.len(), 2);
    let saved = std::fs::read_to_string(dir.join("drift").join("playlists.json")).unwrap();
    assert!(saved.contains("aaaaaaaaaaa") && !saved.contains("bbbbbbbbbbb"));

    press(&mut app, KeyCode::Char('a'));
    assert_eq!(app.queue.len(), 1);
    press(&mut app, KeyCode::Left);
    assert!(!app.in_playlist());
    assert_eq!(app.open, None);
    assert_eq!(app.store.playlists.len(), 2);

    press(&mut app, KeyCode::Right);
    assert!(app.in_playlist());
    press(&mut app, KeyCode::Esc);
    assert!(!app.in_playlist());

    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.open, None);

    app.set_view(View::Playlists);
    press(&mut app, KeyCode::Char('x'));
    assert!(app.mode == Mode::ConfirmDelete);
    press(&mut app, KeyCode::Char('n'));
    assert!(app.mode == Mode::Normal);
    assert_eq!(app.store.playlists.len(), 2);
    press(&mut app, KeyCode::Char('x'));
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(app.store.playlists.len(), 1);

    check_artist_popup(&mut app);
    check_paging(&mut app);
    check_custom_keys(&mut app);

    app.run_command("remove");
    assert_eq!(app.queue.len(), 1);

    check_pending_playback_events(&mut app);
    check_sleep_timer(&mut app);
    check_crossfade(&mut app);
    check_playlist_playback(&mut app);

    // Test savealbum and saveresults
    let mut t1 = track("song1111111", "Dreams");
    t1.album = Some("Rumours".into());
    let mut t2 = track("song2222222", "Go Your Own Way");
    t2.album = Some("Rumours".into());
    app.results = vec![t1.clone(), t2.clone()];
    app.results_title = "Album: Rumours".into();
    app.view = View::Results;

    // :savealbum with no args uses album name from results_title
    app.run_command("savealbum");
    assert_eq!(app.store.playlists.get("Rumours").map(Vec::len), Some(2));

    // :savealbum with custom name
    app.run_command(r#"savealbum "Fleetwood Mac - Rumours""#);
    assert_eq!(
        app.store
            .playlists
            .get("Fleetwood Mac - Rumours")
            .map(Vec::len),
        Some(2)
    );

    // :saveresults with custom name
    app.run_command(r#"saveresults "Classic Hits""#);
    assert_eq!(
        app.store.playlists.get("Classic Hits").map(Vec::len),
        Some(2)
    );

    // Test AppEvent::SavePlaylist background event
    app.on_event(AppEvent::SavePlaylist {
        name: "Background Album".into(),
        result: Ok(vec![track("bg111111111", "BG Track")]),
    });
    assert_eq!(
        app.store.playlists.get("Background Album").map(Vec::len),
        Some(1)
    );

    check_downloads(&mut app);

    app.view = View::Queue;
    app.open = None;
    app.on_radio = false;
    app.play_state = PlayState::Stopped;
    app.queue = vec![
        track("aaaaaaaaaaa", "A"),
        track("bbbbbbbbbbb", "B"),
        track("ccccccccccc", "C"),
    ];
    app.current = Some(1);
    app.played = HashSet::from([0, 1]);
    app.set_selected(1);
    app.move_queue_item(1);
    assert_eq!(app.current, Some(2));
    assert_eq!(app.played, HashSet::from([0, 2]));
    app.remove_from_queue(0);
    assert_eq!(app.current, Some(1));
    assert_eq!(app.played, HashSet::from([1]));

    app.play_state = PlayState::Playing;
    app.position = f64::MAX;
    app.seek(Amount::Delta(f64::MAX));
    assert_eq!(app.position, f64::MAX);
    assert_eq!(
        app.status.as_ref().unwrap().text,
        "Seek position is out of range"
    );
    app.play_state = PlayState::Stopped;

    check_likes(&mut app);
    
    check_fail_streak_reset(&mut app);

    check_stream_retry(&mut app);

    check_volume_nan(&mut app);
    
    let _ = std::fs::remove_dir_all(&dir);
}
