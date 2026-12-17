use super::*;

#[test]
fn quadrant_cell_picks_glyph_for_each_corner() {
    let black = Color::Rgb(0, 0, 0);
    let white = Color::Rgb(255, 255, 255);
    // one white corner, the rest black: that corner is the glyph
    for (corner, glyph) in [(0, "▘"), (1, "▝"), (2, "▖"), (3, "▗")] {
        let mut px = [black; 4];
        px[corner] = white;
        let (got, fg, bg) = quadrant_cell(px);
        assert_eq!(got, glyph, "corner {corner}");
        assert_eq!(fg, white);
        assert_eq!(bg, Some(black));
    }
    // three white corners: the black corner is cut out
    for (corner, glyph) in [(0, "▟"), (1, "▙"), (2, "▜"), (3, "▛")] {
        let mut px = [white; 4];
        px[corner] = black;
        let (got, fg, bg) = quadrant_cell(px);
        assert_eq!(got, glyph, "corner {corner}");
        assert_eq!(fg, white);
        assert_eq!(bg, Some(black));
    }
    // checkerboard and halves
    assert_eq!(quadrant_cell([white, black, black, white]).0, "▚");
    assert_eq!(quadrant_cell([black, white, white, black]).0, "▞");
    assert_eq!(quadrant_cell([white, white, black, black]).0, "▀");
    assert_eq!(quadrant_cell([black, black, white, white]).0, "▄");
    assert_eq!(quadrant_cell([white, black, white, black]).0, "▌");
    assert_eq!(quadrant_cell([black, white, black, white]).0, "▐");
    // a solid cell is one full block with no background color
    let (glyph, fg, bg) = quadrant_cell([black; 4]);
    assert_eq!(glyph, "█");
    assert_eq!(fg, black);
    assert_eq!(bg, None);
}

#[test]
fn draw_cover_blocks_uses_quadrants() {
    // 4x2 cells give an 8x4 pixel grid. White covers the left 3 of 8
    // columns, so the edge falls in the middle of cell 1.
    let img = image::RgbImage::from_fn(8, 8, |x, _| {
        if x < 3 {
            image::Rgb([255, 255, 255])
        } else {
            image::Rgb([0, 0, 0])
        }
    });
    let mut term = Terminal::new(TestBackend::new(4, 2)).unwrap();
    term.draw(|f| draw_cover_blocks(f, &img, Rect::new(0, 0, 4, 2)))
        .unwrap();
    let buf = term.backend().buffer();
    assert_eq!(buf[(0, 0)].symbol(), "█");
    assert_eq!(buf[(1, 0)].symbol(), "▌");
    assert_eq!(buf[(1, 0)].fg, Color::Rgb(255, 255, 255));
    assert_eq!(buf[(1, 0)].bg, Color::Rgb(0, 0, 0));
    assert_eq!(buf[(2, 0)].symbol(), "█");
}

#[test]
fn truncate_cells_counts_display_width() {
    assert_eq!(truncate_cells("abcdef", 4), "abc…");
    assert_eq!(truncate_cells("abc", 3), "abc");
    assert_eq!(truncate_cells("abc", 0), "");
    // each CJK character is two cells wide
    let t = truncate_cells("日本語のタイトル", 7);
    assert_eq!(t, "日本語…");
    assert!(cell_width(&t) <= 7);
    assert!(cell_width(&truncate_cells("日本語", 2)) <= 2);
}

pub(super) fn check_artwork_layout(app: &mut App) {
    app.status = None;
    app.queue = vec![Track {
        id: "aaaaaaaaaaa".into(),
        title: "Cover Song".into(),
        artist: "First Artist & Second Artist".into(),
        artists: vec!["First Artist".into(), "Second Artist".into()],
        album: None,
        duration: Some(90),
    }];
    app.current = Some(0);
    app.play_state = PlayState::Playing;
    app.position = 27.0;
    app.duration = 90.0;
    app.lyrics_id = Some("aaaaaaaaaaa".into());
    app.lyrics = LyricsState::Ready(Lyrics {
        lines: crate::media::lyrics::parse_lrc("[00:00.00]First lyric\n[00:10.00]Second lyric"),
        synced: true,
    });
    app.cover_id = Some("aaaaaaaaaaa".into());
    let press = |app: &mut App, key| app.on_key(KeyEvent::new(key, KeyModifiers::NONE));
    press(app, KeyCode::Char('F'));
    assert!(app.mode == Mode::Lyrics);
    press(app, KeyCode::Char('F'));
    assert!(app.mode == Mode::LyricsArtwork);

    let mut term = Terminal::new(TestBackend::new(120, 32)).unwrap();
    term.draw(|f| draw(f, app)).unwrap();
    assert!(text(&term).contains("Cover art unavailable"));
    assert!(!text(&term).contains("Now Playing"));

    // Without an image protocol the cover is drawn with quadrant blocks.
    app.cover_thumb = Some(image::RgbImage::from_pixel(8, 8, image::Rgb([255, 0, 0])));
    term.draw(|f| draw(f, app)).unwrap();
    assert!(text(&term).contains('█'));
    assert!(!text(&term).contains("Cover art unavailable"));
    app.cover_thumb = None;

    let mut picker = ratatui_image::picker::Picker::halfblocks();
    picker.set_protocol_type(ratatui_image::picker::ProtocolType::Kitty);
    app.set_image_picker(picker);
    app.on_event(crate::app::AppEvent::Cover {
        id: "aaaaaaaaaaa".into(),
        image: Some(image::RgbImage::from_pixel(16, 16, image::Rgb([255, 0, 0]))),
    });
    assert!(matches!(
        app.cover.as_ref().unwrap().protocol_type(),
        ratatui_image::protocol::StatefulProtocolType::Kitty(_)
    ));
    term.draw(|f| draw(f, app)).unwrap();
    assert!(text(&term).contains("\x1b_G"));
    let buffer = term.backend().buffer();
    let find = |needle: &str| {
        (1..32)
            .find_map(|y| {
                let row: String = (0..120).map(|x| buffer[(x, y)].symbol()).collect();
                row.find(needle).map(|x| (x, y))
            })
            .unwrap_or_else(|| panic!("{needle:?} not found in: {}", text(&term)))
    };
    let (title_x, title_y) = find("Cover Song");
    let (artist_x, artist_y) = find("First Artist, Second Artist");
    let (lyric_x, _) = find("First lyric");
    let (time_x, time_y) = find("0:27");
    assert!(title_x < lyric_x && artist_x < lyric_x && artist_y > title_y);
    assert!(time_x < lyric_x && time_y > artist_y);
    assert!(text(&term).contains("0:27") && text(&term).contains("-1:03"));
    // the glyph next to the title is an empty heart until the song is liked
    assert!(text(&term).contains("♡"));
    let playing = app.now_track().cloned().unwrap();
    app.store.set_liked(&playing, true);
    term.draw(|f| draw(f, app)).unwrap();
    assert!(text(&term).contains(HEART) && !text(&term).contains("♡"));
    app.store.set_liked(&playing, false);
    app.store.playlists.remove(LIKED_SONGS);
    term.draw(|f| draw(f, app)).unwrap();
    assert!(!text(&term).contains("Now Playing"));
    assert!(!text(&term).contains("🔈") && !text(&term).contains("⏸"));

    // Stale artwork is hidden immediately when playback changes tracks.
    app.cover_id = Some("bbbbbbbbbbb".into());
    term.draw(|f| draw(f, app)).unwrap();
    assert!(text(&term).contains("Loading cover"));
    app.cover_id = app.lyrics_id.clone();
    app.cover = None;
    term.draw(|f| draw(f, app)).unwrap();
    assert!(text(&term).contains("Cover art unavailable"));

    app.lyrics = LyricsState::Ready(Lyrics {
        lines: (0..30)
            .map(|i| crate::media::lyrics::Line {
                at: 0.0,
                text: format!("Verse {i}"),
            })
            .collect(),
        synced: false,
    });
    press(app, KeyCode::Char('j'));
    term.draw(|f| draw(f, app)).unwrap();
    assert_eq!(app.lyrics_scroll, 1);
    for (width, height) in [(80, 24), (50, 20)] {
        let mut small = Terminal::new(TestBackend::new(width, height)).unwrap();
        small.draw(|f| draw(f, app)).unwrap();
    }

    // The third `F` opens the stage view: centered cover, details and a
    // small lyric window, with no bottom player bar.
    press(app, KeyCode::Char('F'));
    assert!(app.mode == Mode::LyricsStage);
    let mut stage = Terminal::new(TestBackend::new(120, 32)).unwrap();
    stage.draw(|f| draw(f, app)).unwrap();
    assert!(text(&stage).contains("Cover Song"));
    assert!(text(&stage).contains("First Artist, Second Artist"));
    assert!(text(&stage).contains("0:27") && text(&stage).contains("-1:03"));
    assert!(text(&stage).contains("Verse"));
    assert!(text(&stage).contains("Cover art unavailable"));
    assert!(!text(&stage).contains("Now Playing"));
    assert!(!text(&stage).contains("·  Stage"));
    for (width, height) in [(80, 24), (50, 20), (40, 10)] {
        let mut small = Terminal::new(TestBackend::new(width, height)).unwrap();
        small.draw(|f| draw(f, app)).unwrap();
    }

    // The fourth `F` opens the card view: cover on the left, playback
    // state, details and a small lyric window on the right.
    press(app, KeyCode::Char('F'));
    assert!(app.mode == Mode::LyricsCard);
    let mut card = Terminal::new(TestBackend::new(120, 32)).unwrap();
    card.draw(|f| draw(f, app)).unwrap();
    assert!(text(&card).contains("PLAYING") || text(&card).contains("PAUSED"));
    assert!(text(&card).contains("Cover Song"));
    assert!(text(&card).contains("First Artist, Second Artist"));
    assert!(text(&card).contains("0:27") && text(&card).contains("-1:03"));
    assert!(text(&card).contains("Verse"));
    assert!(text(&card).contains("Cover art unavailable"));
    assert!(!text(&card).contains("·  Card"));
    // too small for the card, so it falls back to the stage view
    for (width, height) in [(80, 24), (50, 20), (40, 10)] {
        let mut small = Terminal::new(TestBackend::new(width, height)).unwrap();
        small.draw(|f| draw(f, app)).unwrap();
    }

    press(app, KeyCode::Char('F'));
    assert!(app.mode == Mode::Normal);
    press(app, KeyCode::Char('F'));
    press(app, KeyCode::Esc);
    assert!(app.mode == Mode::Normal);

    app.lyrics = LyricsState::Ready(Lyrics {
        lines: vec![crate::media::lyrics::Line {
            at: 0.0,
            text: "Original layout".into(),
        }],
        synced: false,
    });
    press(app, KeyCode::Char('F'));
    let mut original = Terminal::new(TestBackend::new(120, 32)).unwrap();
    original.draw(|f| draw(f, app)).unwrap();
    let row = (0..120)
        .map(|x| original.backend().buffer()[(x, 1)].symbol())
        .collect::<String>();
    assert!((52..=53).contains(&row.find("Original layout").unwrap()));
    press(app, KeyCode::Char('F'));
    press(app, KeyCode::Esc);
    assert!(app.mode == Mode::Normal);
}
