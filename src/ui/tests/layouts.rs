use super::*;

#[test]
fn panel_layout_shows_every_section() {
    let mut app = panel_app();
    let mut term = Terminal::new(TestBackend::new(120, 32)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let rows = screen(&term);
    let all = rows.join("\n");

    assert!(rows[1].contains("0:27 / 1:30"), "{}", rows[1]);
    assert!(rows[1].contains("Cover Song"));
    assert!(rows[1].contains("80%"));
    assert!(
        rows[2].contains('━'),
        "progress runs along the bottom border"
    );
    assert!(rows[3].contains("Queue 2"));
    assert!(rows[5].contains("Artist") && rows[5].contains("Title"));
    assert!(rows[5].contains("Album") && rows[5].contains("Time"));
    assert!(rows[6].contains("First Artist") && rows[6].contains("1:30"));
    assert!(rows[6].contains('▶'));
    if std::env::var_os("DRIFT_DUMP").is_some() {
        println!("{all}");
    }
    assert!(all.contains("No lyrics") || all.contains("Searching lyrics"));
    assert!(all.contains("Cover art unavailable") || all.contains("Loading cover"));
    assert!(all.contains('█') || all.contains('▁'));
    let footer = rows.last().unwrap();
    assert!(
        footer.trim().is_empty(),
        "footer is blank when idle: {footer}"
    );
    assert!(!all.contains("Now Playing"));
}

#[test]
fn panel_layout_fits_wide_text_and_long_times() {
    let mut app = panel_app();
    app.queue[0].title = "日本語のとても長いタイトルです日本語のとても長いタイトル".into();
    app.queue[0].artist = "宇多田ヒカル".into();
    app.queue[0].duration = Some(3723);
    app.duration = 3723.0;
    let mut term = Terminal::new(TestBackend::new(100, 20)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let rows = screen(&term);
    assert!(rows[6].contains("1:02:03"), "{}", rows[6]);
    assert!(
        rows[1].contains('…'),
        "long title is truncated: {}",
        rows[1]
    );
    assert!(rows[1].contains('·'), "artist stays visible: {}", rows[1]);
}

#[test]
fn panel_layout_survives_any_size() {
    for (w, h) in [
        (120, 32),
        (90, 18),
        (89, 24),
        (60, 10),
        (30, 6),
        (10, 3),
        (1, 1),
        (200, 60),
    ] {
        for view in [
            View::Results,
            View::Queue,
            View::Playlists,
            View::RecentlyPlayed,
            View::MostPlayed,
        ] {
            let mut app = panel_app();
            app.view = view;
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw(f, &mut app)).unwrap();
        }
    }
}

#[test]
fn dock_layout_shows_list_and_band() {
    let mut app = panel_app();
    app.layout = 3;
    let mut term = Terminal::new(TestBackend::new(120, 32)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let rows = screen(&term);
    let all = rows.join("\n");
    if std::env::var_os("DRIFT_DUMP").is_some() {
        println!("{all}");
    }

    assert!(rows[0].contains("Queue 2"), "{}", rows[0]);
    assert!(rows[2].contains("Artist") && rows[2].contains("Title"));
    assert!(all.contains("Cover Song"));
    assert!(all.contains("First Artist"));
    assert!(all.contains("0:27"));
    assert!(all.contains("-1:03"), "time left shows in the band");
    assert!(all.contains("80%"));
    assert!(all.contains('▶'));
    assert!(all.contains("Second Song"));
    assert!(all.contains('█') || all.contains('▁'), "visualizer drawn");
    assert!(!all.contains("Now Playing"));
}

#[test]
fn ui_options_shape_panel_layouts() {
    let draw = |app: &mut App| {
        let mut term = Terminal::new(TestBackend::new(120, 32)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        screen(&term)
    };
    for layout in [2, 3] {
        let mut app = panel_app();
        app.layout = layout;
        let base = draw(&mut app);
        assert!(base.iter().any(|l| l.contains('┌')), "plain corners");

        app.ui.border = crate::config::Border::Rounded;
        let rounded = draw(&mut app);
        assert!(rounded.iter().any(|l| l.contains('╭')), "layout {layout}");
        assert!(!rounded.iter().any(|l| l.contains('┌')), "layout {layout}");

        app.ui.border = crate::config::Border::Double;
        assert!(draw(&mut app).iter().any(|l| l.contains('╔')));

        app.ui.border = crate::config::Border::Plain;
        app.ui.status_bar = false;
        let no_bar = draw(&mut app);
        assert_ne!(base.last(), no_bar.last(), "layout {layout}: status bar");

        app.ui.visualizer = false;
        let all = draw(&mut app).join("\n");
        assert!(!all.contains('█') && !all.contains('▁'), "layout {layout}");
    }

    let mut app = panel_app();
    let wide = draw(&mut app);
    app.ui.side_panel = false;
    assert_ne!(wide, draw(&mut app), "side panel hidden");
    app.ui.side_panel = true;
    app.ui.list_width = 50;
    assert_ne!(wide, draw(&mut app), "list width");
}

#[test]
fn dock_layout_survives_any_size() {
    for (w, h) in [
        (120, 32),
        (80, 24),
        (79, 24),
        (59, 30),
        (89, 20),
        (60, 10),
        (30, 6),
        (10, 3),
        (1, 1),
        (200, 60),
    ] {
        for view in [
            View::Results,
            View::Queue,
            View::Playlists,
            View::RecentlyPlayed,
            View::MostPlayed,
        ] {
            let mut app = panel_app();
            app.layout = 3;
            app.view = view;
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw(f, &mut app)).unwrap();
        }
    }
}

#[test]
fn dock_layout_falls_back_to_player_bar_when_small() {
    let mut app = panel_app();
    app.layout = 3;
    let mut term = Terminal::new(TestBackend::new(50, 24)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let rows = screen(&term);
    assert!(rows[2].contains("0:27 / 1:30"), "{}", rows[2]);
}

#[test]
fn l_opens_lyrics_panel_in_every_layout() {
    for (layout, width) in [(2, 80), (3, 120)] {
        let mut app = panel_app();
        app.layout = layout;
        app.lyrics_panel = false;
        let mut term = Terminal::new(TestBackend::new(width, 32)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let before = text(&term);
        assert!(!before.contains("lyrics"), "layout {layout}");

        app.on_key(KeyEvent::new(KeyCode::Char('L'), KeyModifiers::SHIFT));
        assert!(app.lyrics_panel, "layout {layout}: L toggles the panel");
        term.draw(|f| draw(f, &mut app)).unwrap();
        let after = text(&term);
        assert!(
            after.contains("No lyrics") || after.contains("Searching lyrics"),
            "layout {layout}"
        );
    }
}

#[test]
fn panel_layout_is_off_in_fullscreen_lyrics_and_layout_one() {
    let mut app = panel_app();
    app.layout = 1;
    assert!(!app.panel_layout());
    let mut term = Terminal::new(TestBackend::new(120, 32)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(text(&term).contains("Now Playing"));

    app.layout = 2;
    app.mode = Mode::Lyrics;
    assert!(!app.panel_layout());
}

#[test]
fn layout_command_and_key_switch_layouts() {
    let mut app = panel_app();
    app.layout = 1;
    let press = |app: &mut App, key| app.on_key(KeyEvent::new(key, KeyModifiers::CONTROL));
    press(&mut app, KeyCode::Char('l'));
    assert_eq!(app.layout, 2);
    press(&mut app, KeyCode::Char('l'));
    assert_eq!(app.layout, 3);
    press(&mut app, KeyCode::Char('l'));
    assert_eq!(app.layout, 1);

    app.run_command("layout 3");
    assert_eq!(app.layout, 3);
    app.run_command("layout 2");
    assert_eq!(app.layout, 2);
    app.run_command("layout 1");
    assert_eq!(app.layout, 1);
}

#[test]
fn panel_footer_shows_status_but_no_mode_or_totals() {
    let mut app = panel_app();
    app.mode = Mode::Filter;
    let mut term = Terminal::new(TestBackend::new(120, 32)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let footer = screen(&term).last().unwrap().clone();
    assert!(
        !footer.contains("FILTER") && !footer.contains("songs"),
        "{footer}"
    );

    app.info("hello there");
    term.draw(|f| draw(f, &mut app)).unwrap();
    assert!(screen(&term).last().unwrap().contains("hello there"));
}
