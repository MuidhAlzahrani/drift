use super::*;

pub(super) fn check_artist_popup(app: &mut App) {
    let mut t = track("zzzzzzzzzzz", "Duet");
    t.artist = "A & B".into();
    app.results = vec![t];
    app.states[View::Results.idx()].select(Some(0));
    app.view = View::Results;

    app.go_to_artist();
    assert!(app.mode == Mode::ArtistPick);
    assert_eq!(app.artist_opts, ["A", "B", "A & B"]);
    press(app, KeyCode::Down);
    assert_eq!(app.artist_sel, 1);
    press(app, KeyCode::Esc);
    assert!(app.mode == Mode::Normal);
    assert!(app.artist_opts.is_empty());
}

pub(super) fn check_paging(app: &mut App) {
    let tracks: Vec<Track> = (0..25)
        .map(|i| track(&format!("{i:011}"), &format!("Song {i}")))
        .collect();
    let page = Page {
        tracks,
        next: Some("token".into()),
    };
    app.search_id = 7;
    app.on_event(AppEvent::Results {
        id: 7,
        title: "Search: x".into(),
        result: Ok(page),
    });
    assert_eq!((app.results.len(), app.buffered.len()), (20, 5));

    app.on_tick();
    assert_eq!(app.results.len(), 20);
    app.states[View::Results.idx()].select(Some(18));
    app.load_more();
    assert_eq!((app.results.len(), app.buffered.len()), (25, 0));

    app.next_page = None;
    app.load_more();
    assert_eq!(app.results.len(), 25);

    app.on_event(AppEvent::More {
        generation: app.results_gen,
        result: Ok(Page {
            tracks: vec![
                app.results[24].clone(),
                track("99999999999", "New song"),
                track("99999999999", "Duplicate in same page"),
            ],
            next: None,
        }),
    });
    assert_eq!(app.results.len() + app.buffered.len(), 26);
    assert_eq!(app.results.last().unwrap().title, "New song");

    app.next_page = Some("repeat".into());
    app.on_event(AppEvent::More {
        generation: app.results_gen,
        result: Ok(Page {
            tracks: vec![app.results[0].clone()],
            next: Some("repeat".into()),
        }),
    });
    assert!(app.next_page.is_none());
}

pub(super) fn check_likes(app: &mut App) {
    app.keymap = Keymap::default();
    app.pending.clear();
    app.count = None;
    app.mode = Mode::Normal;
    app.on_radio = false;
    app.store.playlists.clear();
    app.results = vec![track("aaaaaaaaaaa", "A"), track("bbbbbbbbbbb", "B")];
    app.set_view(View::Results);
    app.set_selected(0);

    // `f` likes the highlighted song and pressing it again unlikes it
    press(app, KeyCode::Char('f'));
    assert!(app.store.is_liked("aaaaaaaaaaa"));
    assert!(!app.store.is_liked("bbbbbbbbbbb"));
    press(app, KeyCode::Char('f'));
    assert!(!app.store.is_liked("aaaaaaaaaaa"));

    // the commands are not toggles
    app.run_command("like");
    app.run_command("like");
    assert_eq!(app.store.playlists[LIKED_SONGS].len(), 1);
    app.run_command("unlike");
    app.run_command("unlike");
    assert!(app.store.playlists[LIKED_SONGS].is_empty());

    app.run_command("like");

    // the song menu offers the opposite of the current state
    app.set_selected(1);
    press(app, KeyCode::Char('G'));
    assert!(app
        .menu_items
        .iter()
        .any(|i| i.action == MenuAction::Like && i.label == "Like"));
    press(app, KeyCode::Char('f'));
    assert!(app.mode == Mode::Normal && app.store.is_liked("bbbbbbbbbbb"));
    press(app, KeyCode::Char('G'));
    assert!(app
        .menu_items
        .iter()
        .any(|i| i.action == MenuAction::Like && i.label == "Unlike"));
    press(app, KeyCode::Esc);

    // Liked Songs is listed first, and unliking inside it drops the row
    app.store.playlists.insert("Ambient".into(), Vec::new());
    assert_eq!(app.playlist_name(0).as_deref(), Some(LIKED_SONGS));
    app.set_view(View::Playlists);
    app.open = Some(LIKED_SONGS.into());
    app.pl_state.select(Some(1));
    press(app, KeyCode::Char('f'));
    assert_eq!(app.store.playlists[LIKED_SONGS].len(), 1);
    assert_eq!(app.pl_state.selected(), Some(0));
    press(app, KeyCode::Char('f'));
    assert!(app.store.playlists[LIKED_SONGS].is_empty());
    assert_eq!(app.pl_state.selected(), None);

    // on the playlist list nothing is highlighted, so the playing song is used,
    // and so it is in the fullscreen lyrics view
    app.open = None;
    app.queue = vec![track("ccccccccccc", "C")];
    app.current = Some(0);
    app.run_command("like");
    assert!(app.store.is_liked("ccccccccccc"));
    app.mode = Mode::Lyrics;
    press(app, KeyCode::Char('f'));
    assert!(!app.store.is_liked("ccccccccccc"));
    app.mode = Mode::Normal;

    // the first like creates Liked Songs at the top, and the cursor stays on its playlist
    app.store.playlists.clear();
    app.store.playlists.insert("Ambient".into(), Vec::new());
    let names = app.store.names();
    let ambient = names.iter().position(|n| *n == "Ambient").unwrap();
    app.set_selected(ambient);
    app.run_command("like");
    assert_eq!(app.playlist_name(0).as_deref(), Some(LIKED_SONGS));
    assert_eq!(
        app.playlist_name(app.selected()).as_deref(),
        Some("Ambient")
    );

    app.queue.clear();
    app.current = None;
    app.run_command("like");
    assert_eq!(app.status.as_ref().unwrap().text, "No song selected");
}
