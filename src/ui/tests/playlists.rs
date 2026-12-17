use super::*;

#[test]
fn liked_songs_show_hearts() {
    let dir = std::env::temp_dir().join(format!("drift-ui-likes-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("DRIFT_CONFIG_DIR", &dir);
    std::env::set_var("DRIFT_STATE_DIR", &dir);

    let (tx, _rx) = mpsc::channel();
    let mut app = App::new(tx);
    app.store.playlists.clear();
    let t = |id: &str, title: &str| Track {
        id: id.into(),
        title: title.into(),
        artist: "Someone".into(),
        artists: Vec::new(),
        album: None,
        duration: Some(90),
    };
    app.results = vec![
        t("aaaaaaaaaaa", "Loved Song"),
        t("bbbbbbbbbbb", "Plain Song"),
    ];
    app.store.set_liked(&app.results[0], true);
    app.store.playlists.insert("Ambient".into(), Vec::new());

    let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let s = text(&term);
    assert!(s.contains("Loved Song") && s.contains("Plain Song"));
    assert_eq!(s.matches(HEART).count(), 1);

    // the Playlists tab lists Liked Songs first, with a heart
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    term.draw(|f| draw(f, &mut app)).unwrap();
    let s = text(&term);
    let liked_row = s.find("Liked Songs").unwrap();
    assert!(liked_row < s.find("Ambient").unwrap());
    assert!(s.matches(HEART).count() >= 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_playlist_renders() {
    let dir = std::env::temp_dir().join(format!("drift-ui-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("DRIFT_CONFIG_DIR", &dir);
    std::env::set_var("DRIFT_STATE_DIR", &dir);

    let (tx, _rx) = mpsc::channel();
    let mut app = App::new(tx);
    app.store.playlists.clear(); // drop the scanned local-files playlist
    let t = |id: &str, title: &str| Track {
        id: id.into(),
        title: title.into(),
        artist: "Someone".into(),
        artists: Vec::new(),
        album: None,
        duration: Some(90),
    };
    app.store.playlists.insert("empty".into(), vec![]);
    app.store.playlists.insert(
        "mix".into(),
        vec![
            t("aaaaaaaaaaa", "First Song"),
            t("bbbbbbbbbbb", "Second Song"),
        ],
    );
    let key = |app: &mut App, c| app.on_key(KeyEvent::new(c, KeyModifiers::NONE));

    let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
    key(&mut app, KeyCode::Tab);
    key(&mut app, KeyCode::Tab);
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains("Playlists"));

    key(&mut app, KeyCode::Right);
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains("This playlist is empty"));
    key(&mut app, KeyCode::Left);

    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Right);
    term.draw(|f| draw(f, &mut app)).unwrap();
    let s = text(&term);
    assert!(s.contains("First Song") && s.contains("Second Song") && s.contains("mix"));
    assert!(!s.contains("Preview"));

    let mut tiny = Terminal::new(TestBackend::new(20, 6)).unwrap();
    tiny.draw(|f| draw(f, &mut app)).unwrap();

    key(&mut app, KeyCode::Char(':'));
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains("Command"));
    key(&mut app, KeyCode::Tab);
    term.draw(|f| draw(f, &mut app)).unwrap();
    tiny.draw(|f| draw(f, &mut app)).unwrap();
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Char('/'));
    for c in "sec".chars() {
        key(&mut app, KeyCode::Char(c));
    }
    term.draw(|f| draw(f, &mut app)).unwrap();
    let s = text(&term);
    assert!(s.contains("Second Song") && !s.contains("First Song"));
    tiny.draw(|f| draw(f, &mut app)).unwrap();
    key(&mut app, KeyCode::Esc);
    term.draw(|f| draw(f, &mut app)).unwrap();
    let s = text(&term);
    assert!(s.contains("Second Song") && s.contains("First Song"));

    key(&mut app, KeyCode::Char('G'));
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains("Play now"));
    tiny.draw(|f| draw(f, &mut app)).unwrap();
    key(&mut app, KeyCode::Char('l'));
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains("New playlist"));
    key(&mut app, KeyCode::Esc);
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains("Play now"));
    key(&mut app, KeyCode::Esc);
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(!text(&term).contains("Play now"));

    key(&mut app, KeyCode::Char('?'));
    term.draw(|f| draw(f, &mut app)).unwrap();
    let s = text(&term);
    assert!(s.contains("QUICK START") && !s.contains(":quit"));
    key(&mut app, KeyCode::Char('6'));
    term.draw(|f| draw(f, &mut app)).unwrap();
    let s = text(&term);
    assert!(s.contains(":search") && !s.contains(":quit"));
    key(&mut app, KeyCode::Char('G'));
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains(":quit"));
    tiny.draw(|f| draw(f, &mut app)).unwrap();
    let mut narrow = Terminal::new(TestBackend::new(12, 5)).unwrap();
    narrow.draw(|f| draw(f, &mut app)).unwrap();
    key(&mut app, KeyCode::Char('q'));

    check_artwork_layout(&mut app);

    app.mode = Mode::Menu;
    app.menu_items = (0..20)
        .map(|i| crate::app::MenuItem {
            key: NO_KEY,
            label: format!("Option {i}"),
            detail: String::new(),
            action: MenuAction::Info,
        })
        .collect();
    app.menu_sel = 19;
    let mut short = Terminal::new(TestBackend::new(60, 10)).unwrap();
    short.draw(|f| draw_menu(f, &app, f.area())).unwrap();
    assert!(text(&short).contains("Option 19"));
    app.artist_opts = (0..20).map(|i| format!("Artist {i}")).collect();
    app.artist_sel = 19;
    short
        .draw(|f| draw_artist_picker(f, &app, f.area()))
        .unwrap();
    assert!(text(&short).contains("Artist 19"));

    app.mode = Mode::Normal;
    app.on_key(KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    short.draw(|f| draw_palette(f, &app, f.area())).unwrap();
    assert!(text(&short).contains("help"));

    let _ = std::fs::remove_dir_all(&dir);
}
