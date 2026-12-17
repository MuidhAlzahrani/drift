/* The fullscreen now-playing views: equalizer, poster and card. */

use super::*;

pub(super) const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

pub(super) fn gradient(_t: f64, accent: Color) -> Color {
    accent
}

pub(super) fn wave(tick: usize, i: usize) -> f64 {
    let (t, x) = (tick as f64, i as f64);
    (((t * 0.45 + x * 1.3).sin() + (t * 0.23 + x * 2.1).sin()) / 4.0 + 0.5).clamp(0.0, 1.0)
}

pub(super) fn volume_bar(volume: u8, cells: usize, accent: Color) -> Vec<Span<'static>> {
    let fill = ((usize::from(volume) * cells) + 50) / 100;
    let mut spans: Vec<Span<'static>> = (0..cells)
        .map(|i| {
            if i < fill.min(cells) {
                Span::styled(
                    "━",
                    Style::new().fg(gradient(i as f64 / cells as f64, accent)),
                )
            } else {
                Span::styled("─", dim())
            }
        })
        .collect();
    spans.push(Span::styled(
        format!(" {volume:>3}%"),
        Style::new().fg(Color::Gray),
    ));
    spans
}

pub(super) fn equalizer(app: &App, n: usize) -> Vec<Span<'static>> {
    (0..n)
        .map(|i| {
            let x = i as f64;
            let level = match app.play_state {
                PlayState::Playing => (wave(app.tick, i) * 7.0).round() as usize,
                _ => 0,
            };
            let color = if app.play_state == PlayState::Playing {
                gradient(x / n as f64, app.accent)
            } else {
                Color::DarkGray
            };
            Span::styled(BARS[level], Style::new().fg(color))
        })
        .collect()
}

pub(super) fn draw_now_playing(f: &mut Frame, app: &App, area: Rect) {
    let active = app.play_state != PlayState::Stopped;
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(if active { app.accent } else { Color::DarkGray }))
        .title(Line::from(vec![
            Span::styled(" ♪ ", Style::new().fg(app.accent).bold()),
            Span::styled("Now Playing ", Style::new().fg(app.accent).bold()),
        ]));

    let mut pending = String::new();
    if let Some(c) = app.count {
        pending.push_str(&c.to_string());
    }
    for key in &app.pending {
        pending.push_str(&key.to_string());
    }
    if !pending.is_empty() {
        block = block.title_bottom(
            Line::styled(
                format!(" {pending} "),
                Style::new().fg(Color::Yellow).bold(),
            )
            .right_aligned(),
        );
    }

    let inner = block.inner(area);
    f.render_widget(block, area);
    let [l1, l2] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(inner);

    let on = Style::new().fg(app.accent).bold();
    let mut flags = vec![
        Span::styled("⇄", if app.shuffle { on } else { dim() }),
        Span::raw("  "),
        Span::styled(
            match app.repeat {
                crate::data::model::RepeatMode::Off => "↻".to_string(),
                m => format!("↻ {}", m.label()),
            },
            if app.repeat != crate::data::model::RepeatMode::Off {
                on
            } else {
                dim()
            },
        ),
    ];
    if let Some(label) = app.sleep_label() {
        flags.push(Span::raw("   "));
        flags.push(Span::styled(format!("sleep {label}"), on));
    }
    flags.push(Span::raw("   "));
    flags.push(Span::styled("vol ", dim()));
    flags.extend(volume_bar(app.volume, 5, app.accent));
    flags.push(Span::raw(" "));
    let flags_w: usize = flags.iter().map(|s| s.content.chars().count()).sum();
    let [title_area, flags_area] =
        Layout::horizontal([Constraint::Min(1), Constraint::Length(flags_w as u16)]).areas(l1);
    f.render_widget(Paragraph::new(Line::from(flags)), flags_area);

    let mut spans: Vec<Span> = vec![Span::raw(" ")];
    match app.play_state {
        PlayState::Loading => spans.push(Span::styled(
            format!("{}      ", SPINNER[app.tick % SPINNER.len()]),
            Style::new().fg(Color::Yellow),
        )),
        PlayState::Playing => {
            spans.extend(equalizer(app, 6));
            spans.push(Span::raw(" "));
        }
        PlayState::Paused => {
            spans.push(Span::styled("⏸ ", Style::new().fg(Color::Yellow)));
            spans.push(Span::raw("     "));
        }
        _ => {}
    }
    spans.push(Span::raw(" "));
    match (app.now_track(), active) {
        (Some(t), true) => {
            spans.push(Span::styled(
                t.title.clone(),
                Style::new().fg(Color::White).bold(),
            ));
            spans.push(Span::styled("  ·  ", dim()));
            spans.push(Span::styled(t.artist.clone(), Style::new().fg(app.accent)));
            if app.store.is_liked(&t.id) {
                spans.push(Span::styled(format!("  {HEART}"), liked_style()));
            }
        }
        (Some(t), false) => spans.push(Span::styled(
            format!("Last played: {} — {}", t.title, t.artist),
            dim(),
        )),
        _ => spans.push(Span::styled("Nothing playing  ·  press / to search", dim())),
    }
    f.render_widget(Paragraph::new(Line::from(spans)), title_area);

    let left = format!(" {} ", fmt_time(app.position));
    let right = format!(
        " {} ",
        if app.duration > 0.0 {
            fmt_time(app.duration)
        } else {
            "--:--".into()
        }
    );
    let bar_w = (l2.width as usize).saturating_sub(left.chars().count() + right.chars().count());
    let ratio = if app.duration > 0.0 {
        (app.position / app.duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let head = ((ratio * bar_w as f64) as usize).min(bar_w.saturating_sub(1));
    let mut line = vec![Span::styled(left, Style::new().fg(Color::Gray))];
    for i in 0..bar_w {
        line.push(if !active || app.duration <= 0.0 {
            Span::styled("─", dim())
        } else if i < head {
            Span::styled(
                "━",
                Style::new().fg(gradient(i as f64 / bar_w.max(1) as f64, app.accent)),
            )
        } else if i == head {
            Span::styled("●", Style::new().fg(Color::White).bold())
        } else {
            Span::styled("─", dim())
        });
    }
    line.push(Span::styled(right, Style::new().fg(Color::Gray)));
    f.render_widget(Paragraph::new(Line::from(line)), l2);
}

/* Third fullscreen view: a centered "now playing poster". Cover on top, then
the title, artist and progress bar, and a small window of lyrics below it
with the current line in the middle. Whatever doesn't fit is dropped: the
cover goes first, then the lyric window shrinks. */
pub(super) fn draw_lyrics_stage(f: &mut Frame, app: &mut App, area: Rect) {
    if area.is_empty() {
        return;
    }
    let Some(track) = app
        .now_track()
        .filter(|_| app.play_state != PlayState::Stopped)
        .cloned()
    else {
        // draw_lyrics prints the "Nothing playing" notice
        draw_lyrics(f, app, area, LyricsLayout::Stage);
        return;
    };

    // title, artist, gap, bar, times, rule
    const TEXT_ROWS: u16 = 6;
    let col_w = area.width.saturating_sub(6).clamp(1, 60);
    let lyric_h = area.height.saturating_sub(TEXT_ROWS).min(5);
    // one more row for the gap under the cover; cells are twice as tall as
    // wide, so a square cover is at most col_w / 2 rows
    let room = area.height.saturating_sub(TEXT_ROWS + lyric_h + 1);
    let art_h = room.min(col_w / 2).min(16);
    let art_h = if art_h >= 4 { art_h } else { 0 };
    let gap = u16::from(art_h > 0);
    let total = (art_h + gap + TEXT_ROWS + lyric_h).min(area.height);
    let col = Rect::new(
        area.x + (area.width - col_w) / 2,
        area.y + (area.height - total) / 2,
        col_w,
        total,
    );
    let [art, _, title_row, artist_row, _, bar_row, time_row, rule_row, lyric_area] =
        Layout::vertical([
            Constraint::Length(art_h),
            Constraint::Length(gap),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(lyric_h),
        ])
        .areas(col);

    // the cover and the progress bar share a width, narrower than the lyrics
    let info_w = (art_h * 2).max(30).min(col_w);
    let info_x = col.x + (col_w - info_w) / 2;
    let narrow = |r: Rect| Rect::new(info_x, r.y, info_w, r.height);

    draw_cover_art(f, app, &track.id, narrow(art), col);

    // title, centered, with the heart just after it
    let title = truncate_cells(&track.title, (title_row.width as usize).saturating_sub(4));
    let title_w = title.chars().count() as u16;
    f.render_widget(
        Paragraph::new(Line::styled(title, Style::new().fg(Color::White).bold()))
            .alignment(Alignment::Center),
        title_row,
    );
    if title_row.width >= 16 {
        let heart_x = title_row.x + (title_row.width - title_w) / 2 + title_w + 2;
        if heart_x < title_row.right() {
            let heart = if app.store.is_liked(&track.id) {
                Span::styled(HEART, liked_style())
            } else {
                Span::styled("♡", Style::new().fg(Color::Gray))
            };
            f.render_widget(
                Paragraph::new(Line::from(heart)),
                Rect::new(heart_x, title_row.y, 1, 1),
            );
        }
    }

    // artist in the accent color, album dimmed
    let width = artist_row.width as usize;
    let artists = truncate_cells(&track.artist_names().join(", "), width);
    let left = width.saturating_sub(artists.chars().count());
    let mut by_line = vec![Span::styled(artists, Style::new().fg(app.accent))];
    if let Some(album) = track.album.as_deref().filter(|a| !a.is_empty()) {
        if left > 4 {
            by_line.push(Span::styled(
                truncate_cells(&format!(" · {album}"), left),
                dim(),
            ));
        }
    }
    f.render_widget(
        Paragraph::new(Line::from(by_line)).alignment(Alignment::Center),
        artist_row,
    );

    draw_progress(f, app, &track, narrow(bar_row), narrow(time_row));

    if lyric_h > 0 {
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("─── ", dim()),
                Span::styled("♪", Style::new().fg(app.accent)),
                Span::styled(" ───", dim()),
            ]))
            .alignment(Alignment::Center),
            rule_row,
        );
    }
    draw_lyrics(f, app, lyric_area, LyricsLayout::Stage);
}

/* Fourth fullscreen view: a wide "now playing card". The cover sits on the
left; on the right are the playback state, the title, artist, album, a
divider, a small window of lyrics and the progress bar. When the window is too small for that (or
nothing is playing) it falls back to the stage view. */
pub(super) fn draw_lyrics_card(f: &mut Frame, app: &mut App, area: Rect) {
    let avail_w = area.width.saturating_sub(4).min(110);
    // cells are twice as tall as wide, so a square cover is 2 * rows wide;
    // keep at least 32 columns for the text next to it
    let rows = area
        .height
        .saturating_sub(2)
        .min(18)
        .min(avail_w.saturating_sub(3 + 32) / 2);
    let track = app
        .now_track()
        .filter(|_| app.play_state != PlayState::Stopped)
        .cloned();
    let Some(track) = track.filter(|_| rows >= 12) else {
        draw_lyrics_stage(f, app, area);
        return;
    };

    let text_w = (avail_w - rows * 2 - 3).min(60);
    let card_w = rows * 2 + 3 + text_w;
    let card = Rect::new(
        area.x + (area.width - card_w) / 2,
        area.y + (area.height - rows) / 2,
        card_w,
        rows,
    );
    let [art, _, info] = Layout::horizontal([
        Constraint::Length(rows * 2),
        Constraint::Length(3),
        Constraint::Length(text_w),
    ])
    .areas(card);
    draw_cover_art(f, app, &track.id, art, art);

    let [state_row, _, title_row, artist_row, album_row, rule_row, lyrics, _, bar_row, time_row] =
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(info);

    // what the player is doing, with the same glyphs as the player bar
    let (marker, word, marker_style) = match app.play_state {
        PlayState::Paused => ("⏸", "PAUSED", Style::new().fg(Color::Yellow)),
        PlayState::Loading => ("…", "LOADING", dim()),
        _ => ("▶", "PLAYING", Style::new().fg(app.accent)),
    };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(marker, marker_style),
            Span::styled(format!("  {word}"), dim()),
        ])),
        state_row,
    );

    // title on the left, heart on the right edge
    let [title_area, heart_area] =
        Layout::horizontal([Constraint::Min(1), Constraint::Length(2)]).areas(title_row);
    f.render_widget(
        Paragraph::new(Line::styled(
            truncate_cells(&track.title, title_area.width as usize),
            Style::new().fg(Color::White).bold(),
        )),
        title_area,
    );
    let heart = if app.store.is_liked(&track.id) {
        Span::styled(HEART, liked_style())
    } else {
        Span::styled("♡", Style::new().fg(Color::Gray))
    };
    f.render_widget(
        Paragraph::new(Line::from(heart)).alignment(Alignment::Right),
        heart_area,
    );

    f.render_widget(
        Paragraph::new(Line::styled(
            truncate_cells(&track.artist_names().join(", "), artist_row.width as usize),
            Style::new().fg(Color::Gray),
        )),
        artist_row,
    );
    if let Some(album) = track.album.as_deref().filter(|a| !a.is_empty()) {
        f.render_widget(
            Paragraph::new(Line::styled(
                truncate_cells(album, album_row.width as usize),
                dim().italic(),
            )),
            album_row,
        );
    }

    // divider: a short accent stub on a dim line
    let stub = 6.min(rule_row.width as usize);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("━".repeat(stub), Style::new().fg(app.accent)),
            Span::styled(
                "─".repeat((rule_row.width as usize).saturating_sub(stub)),
                dim(),
            ),
        ])),
        rule_row,
    );

    draw_lyrics(f, app, lyrics, LyricsLayout::Card);
    draw_progress(f, app, &track, bar_row, time_row);
}
