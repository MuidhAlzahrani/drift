use super::*;
use crate::app::App;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use std::sync::mpsc;

mod artwork;
mod layouts;
mod playlists;

use artwork::*;

fn text(term: &Terminal<TestBackend>) -> String {
    term.backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect()
}

#[test]
fn active_lyric_gets_fullscreen_spotlight() {
    let lyrics = Lyrics {
        lines: crate::media::lyrics::parse_lrc(
            "[00:00.00]first line\n[00:10.00]current line\n[00:20.00]third line",
        ),
        synced: true,
    };
    let (rows, focus) = lyric_rows(&lyrics, 11.0, 40, true, true, Color::Cyan);
    let focus = focus.unwrap();
    let active = &rows[focus];
    let active_text: String = active
        .spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect();
    assert!(active_text.contains("current"));
    assert_eq!(active.spans[0].style.bg, Some(LYRIC_HIGHLIGHT_BG));
    assert_eq!(rows[focus - 1].width(), 0);
    assert_eq!(rows[focus + 1].width(), 0);
    assert_eq!(rows[focus + 2].width(), 0);
    assert!(active.width() <= 40);

    let (panel, focus) = lyric_rows(&lyrics, 11.0, 40, false, false, Color::Cyan);
    assert!(panel[focus.unwrap()]
        .spans
        .iter()
        .all(|span| span.style.bg.is_none()));
}

fn panel_app() -> App {
    let (tx, _rx) = mpsc::channel();
    let mut app = App::new(tx);
    app.layout = 2;
    app.status = None;
    app.queue = vec![
        Track {
            id: "aaaaaaaaaaa".into(),
            title: "Cover Song".into(),
            artist: "First Artist".into(),
            artists: vec!["First Artist".into()],
            album: Some("Long Album".into()),
            duration: Some(90),
        },
        Track {
            id: "bbbbbbbbbbb".into(),
            title: "Second Song".into(),
            artist: "Other Artist".into(),
            artists: vec!["Other Artist".into()],
            album: None,
            duration: Some(150),
        },
    ];
    app.view = View::Queue;
    app.current = Some(0);
    app.play_state = PlayState::Playing;
    app.position = 27.0;
    app.duration = 90.0;
    app
}

fn screen(term: &Terminal<TestBackend>) -> Vec<String> {
    let buf = term.backend().buffer();
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect()
}
