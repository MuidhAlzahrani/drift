/* Window chrome: the layout 2 and 3 panels, the layout 3 dock and the tab bar. */

use super::*;

pub(super) fn draw_panels(f: &mut Frame, app: &mut App, area: Rect) {
    let foot_h = u16::from(app.ui.status_bar);
    let [top, tabs, body, foot] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(foot_h),
    ])
    .areas(area);
    draw_panel_player(f, app, top);
    draw_panel_tabs(f, app, tabs);

    let (main, side) = if body.width >= 90 && app.ui.side_panel {
        let list = u16::from(app.ui.list_width);
        let [main, side] = Layout::horizontal([
            Constraint::Percentage(list),
            Constraint::Percentage(100 - list),
        ])
        .areas(body);
        (main, Some(side))
    } else {
        (split_lyrics_panel(f, app, body), None)
    };
    let vis_height = if body.height >= 18 && app.ui.visualizer {
        (body.height / 4).clamp(5, 9)
    } else {
        0
    };
    let [list, vis] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(vis_height)]).areas(main);
    match app.view {
        View::Results => draw_tracks(f, app, list, View::Results),
        View::Queue => draw_tracks(f, app, list, View::Queue),
        View::Playlists => draw_playlists(f, app, list),
        View::RecentlyPlayed => draw_history(f, app, list, false),
        View::MostPlayed => draw_history(f, app, list, true),
    }
    if vis_height > 0 {
        draw_visualizer(f, app, vis);
    }
    if let Some(side) = side {
        draw_panel_side(f, app, side);
    }
    if foot_h > 0 {
        draw_panel_footer(f, app, foot);
    }
}

/* Layouts 2 and 3: the `L` lyrics panel. Takes its share off the right of
`area` and returns what is left for the list. Does nothing when the panel is
off or `area` is too narrow. */
pub(super) fn split_lyrics_panel(f: &mut Frame, app: &mut App, area: Rect) -> Rect {
    if !app.lyrics_panel || area.width < 70 {
        return area;
    }
    let [list, side] = Layout::horizontal([
        Constraint::Min(40),
        Constraint::Percentage(u16::from(app.ui.lyrics_width)),
    ])
    .areas(area);
    let block = panel_block(app);
    let inner = block.inner(side).inner(Margin::new(1, 0));
    f.render_widget(block, side);
    draw_lyrics(f, app, inner, LyricsLayout::Side);
    list
}

/* Layout 3, the dock. The list takes the whole screen and a wide
now-playing band sits along the bottom: cover on the left, title, progress
and controls in the middle, visualizer on the right. Small windows get the
layout 2 player bar on top instead. */
pub(super) fn draw_dock(f: &mut Frame, app: &mut App, area: Rect) {
    const BAND: u16 = 9;
    let band_h = if area.height >= 22 && area.width >= 60 {
        BAND
    } else {
        0
    };
    let foot_h = u16::from(app.ui.status_bar);
    let [tabs, list, band, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(band_h),
        Constraint::Length(foot_h),
    ])
    .areas(area);
    draw_panel_tabs(f, app, tabs);

    if band_h > 0 {
        let list = split_lyrics_panel(f, app, list);
        draw_view(f, app, list);
        draw_dock_band(f, app, band);
    } else {
        let bar = if list.height >= 8 { 3 } else { 0 };
        let [player, list] =
            Layout::vertical([Constraint::Length(bar), Constraint::Min(3)]).areas(list);
        if bar > 0 {
            draw_panel_player(f, app, player);
        }
        let list = split_lyrics_panel(f, app, list);
        draw_view(f, app, list);
    }
    if foot_h > 0 {
        draw_panel_footer(f, app, foot);
    }
}

pub(super) fn draw_dock_band(f: &mut Frame, app: &mut App, area: Rect) {
    // the visualizer gets its own box on the right when there is room
    let (area, vis) = if area.width >= 90 && app.ui.visualizer {
        let [band, vis] =
            Layout::horizontal([Constraint::Min(40), Constraint::Length(area.width / 4)])
                .areas(area);
        (band, Some(vis))
    } else {
        (area, None)
    };
    if let Some(vis) = vis {
        draw_visualizer(f, app, vis);
    }
    let block = panel_block(app);
    let inner = block.inner(area).inner(Margin::new(1, 0));
    f.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    // cells are about twice as tall as wide, so a square cover is 2x columns
    let cover_w = (inner.height * 2).min(inner.width / 3);
    let [cover, _, info] = Layout::horizontal([
        Constraint::Length(cover_w),
        Constraint::Length(2),
        Constraint::Min(10),
    ])
    .areas(inner);

    let Some(track) = app
        .now_track()
        .filter(|_| app.play_state != PlayState::Stopped)
        .cloned()
    else {
        let [_, middle, _] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(inner);
        f.render_widget(
            Paragraph::new(Line::styled("Nothing playing", dim())).alignment(Alignment::Center),
            middle,
        );
        return;
    };
    draw_cover_art(f, app, &track.id, cover, cover);

    // title, artist, gap, progress bar, times, gap, controls: centered
    let [_, title, artist, _, bar, times, _, controls, _] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(info);
    let liked = app.store.is_liked(&track.id);
    draw_track_text(f, &track, liked, title, artist);
    draw_progress(f, app, &track, bar, times);
    f.render_widget(Paragraph::new(dock_controls(app)), controls);
}

/* Play state, shuffle, repeat, sleep timer and volume on one line. */
pub(super) fn dock_controls(app: &App) -> Line<'static> {
    let (glyph, glyph_style) = match app.play_state {
        PlayState::Playing => ("▶", Style::new().fg(app.accent)),
        PlayState::Paused => ("⏸", Style::new().fg(Color::Yellow)),
        PlayState::Loading => (
            SPINNER[app.tick % SPINNER.len()],
            Style::new().fg(Color::Yellow),
        ),
        _ => ("■", dim()),
    };
    let on = Style::new().fg(app.accent).bold();
    let repeat = crate::data::model::RepeatMode::Off;
    let mut spans = vec![
        Span::styled(glyph, glyph_style),
        Span::raw("   "),
        Span::styled("⇄", if app.shuffle { on } else { dim() }),
        Span::raw("  "),
        Span::styled(
            match app.repeat {
                m if m == repeat => "↻".to_string(),
                m => format!("↻ {}", m.label()),
            },
            if app.repeat == repeat { dim() } else { on },
        ),
    ];
    if let Some(label) = app.sleep_label() {
        spans.push(Span::styled(format!("  sleep {label}"), on));
    }
    spans.push(Span::raw("   "));
    spans.extend(volume_bar(app.volume, 10, app.accent));
    Line::from(spans)
}

pub(super) fn draw_panel_player(f: &mut Frame, app: &App, area: Rect) {
    let block = panel_block(app);
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width < 4 || inner.height == 0 {
        return;
    }

    let track = app.now_track();
    let active = app.play_state != PlayState::Stopped;
    let duration = track.map_or(0.0, |t| track_duration(app, t));

    let (glyph, glyph_style) = match app.play_state {
        PlayState::Playing => ("▶", Style::new().fg(app.accent)),
        PlayState::Paused => ("⏸", Style::new().fg(Color::Yellow)),
        PlayState::Loading => (
            SPINNER[app.tick % SPINNER.len()],
            Style::new().fg(Color::Yellow),
        ),
        _ => ("■", dim()),
    };
    let mut left = vec![
        Span::raw(" "),
        Span::styled(glyph, glyph_style),
        Span::raw(" "),
    ];
    if active {
        left.push(Span::styled(
            fmt_time(app.position),
            Style::new().fg(Color::Gray),
        ));
        left.push(Span::styled(" / ", dim()));
        left.push(Span::styled(
            if duration > 0.0 {
                fmt_time(duration)
            } else {
                "--:--".to_string()
            },
            dim(),
        ));
    } else {
        left.push(Span::styled("--:--", dim()));
    }

    let on = Style::new().fg(app.accent).bold();
    let mut right = vec![
        Span::styled("⇄", if app.shuffle { on } else { dim() }),
        Span::raw(" "),
        Span::styled(
            match app.repeat {
                crate::data::model::RepeatMode::Off => "↻".to_string(),
                m => format!("↻ {}", m.label()),
            },
            if app.repeat == crate::data::model::RepeatMode::Off {
                dim()
            } else {
                on
            },
        ),
    ];
    if let Some(label) = app.sleep_label() {
        right.push(Span::styled(format!("  sleep {label}"), on));
    }
    right.push(Span::raw("  "));
    right.extend(volume_bar(app.volume, 10, app.accent));
    right.push(Span::raw(" "));

    let width_of = |spans: &[Span]| spans.iter().map(|s| cell_width(&s.content)).sum::<usize>();
    let side = width_of(&left)
        .max(width_of(&right))
        .min((inner.width as usize).saturating_sub(12) / 2) as u16;
    let [left_area, center_area, right_area] = Layout::horizontal([
        Constraint::Length(side),
        Constraint::Min(1),
        Constraint::Length(side),
    ])
    .areas(inner);
    f.render_widget(Paragraph::new(Line::from(left)), left_area);
    f.render_widget(
        Paragraph::new(Line::from(right)).alignment(Alignment::Right),
        right_area,
    );

    let room = center_area.width as usize;
    let center = match track.filter(|_| active) {
        Some(t) => {
            let artist = truncate_cells(&t.artist, room / 3);
            let heart = if app.store.is_liked(&t.id) { 2 } else { 0 };
            let title_room = room.saturating_sub(cell_width(&artist) + 3 + heart);
            let mut spans = vec![
                Span::styled(
                    truncate_cells(&t.title, title_room),
                    Style::new().fg(Color::White).bold(),
                ),
                Span::styled(" · ", dim()),
                Span::styled(artist, Style::new().fg(app.accent)),
            ];
            if heart > 0 {
                spans.push(Span::styled(format!(" {HEART}"), liked_style()));
            }
            Line::from(spans)
        }
        None => Line::styled(truncate_cells("Nothing playing", room), dim()),
    };
    f.render_widget(
        Paragraph::new(center).alignment(Alignment::Center),
        center_area,
    );

    let bar = Rect::new(area.x + 1, area.bottom() - 1, area.width - 2, 1);
    let line = if active && duration > 0.0 {
        thin_bar(bar.width as usize, app.position / duration, app.accent)
    } else {
        Line::styled("─".repeat(bar.width as usize), dim())
    };
    f.render_widget(Paragraph::new(line), bar);
}

pub(super) fn draw_panel_tabs(f: &mut Frame, app: &App, area: Rect) {
    let titles = [
        ("Results", app.results.len()),
        ("Queue", app.queue.len()),
        ("Playlists", app.store.playlists.len()),
        ("Recent", app.history_data.entries.len()),
        ("Top", app.history_data.entries.len()),
    ];
    let active = Style::new()
        .fg(app.accent)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    let mut spans = Vec::new();
    for (i, (title, count)) in titles.into_iter().enumerate() {
        spans.push(Span::raw("  "));
        if i == app.view.idx() {
            spans.push(Span::styled(format!("{title} {count}"), active));
        } else {
            spans.push(Span::styled(title, Style::new().fg(Color::Gray)));
            spans.push(Span::styled(format!(" {count}"), dim()));
        }
        spans.push(Span::raw("  "));
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).alignment(Alignment::Center),
        area,
    );
}

pub(super) fn draw_panel_side(f: &mut Frame, app: &mut App, area: Rect) {
    let cover_rows = (area.width.saturating_sub(2) / 2 + 2).min(area.height * 11 / 20);
    let cover_rows = if cover_rows >= 6 { cover_rows } else { 0 };
    let [lyrics, cover] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(cover_rows)]).areas(area);

    let block = panel_block(app);
    let inner = block.inner(lyrics).inner(Margin::new(1, 0));
    f.render_widget(block, lyrics);
    draw_lyrics(f, app, inner, LyricsLayout::Side);

    if cover_rows == 0 {
        return;
    }
    let block = panel_block(app);
    let inner = block.inner(cover);
    f.render_widget(block, cover);
    let id = app
        .now_track()
        .filter(|_| app.play_state != PlayState::Stopped)
        .map(|t| t.id.clone());
    match id {
        Some(id) => draw_cover_art(f, app, &id, inner, inner),
        None => f.render_widget(
            Paragraph::new(Line::styled("No cover", dim())).alignment(Alignment::Center),
            Rect::new(
                inner.x,
                inner.y + inner.height / 2,
                inner.width,
                1.min(inner.height),
            ),
        ),
    }
}

pub(super) fn draw_visualizer(f: &mut Frame, app: &App, area: Rect) {
    let block = panel_block(app);
    let inner = block.inner(area).inner(Margin::new(1, 0));
    f.render_widget(block, area);
    if inner.width < 3 || inner.height == 0 {
        return;
    }
    let playing = app.play_state == PlayState::Playing;
    let style = Style::new().fg(if playing { app.accent } else { Color::DarkGray });
    let bars = (usize::from(inner.width) + 1) / 3;
    let rows = usize::from(inner.height);
    let used = (bars * 3).saturating_sub(1) as u16;
    let area = Rect::new(
        inner.x + (inner.width - used) / 2,
        inner.y,
        used,
        inner.height,
    );

    let live = app.cava_levels();
    let eighths: Vec<usize> = (0..bars)
        .map(|i| {
            if let Some(levels) = &live {
                let level = f64::from(levels[i * levels.len() / bars]);
                return ((level * (rows * 8) as f64).round() as usize).max(1);
            }
            if !playing {
                return 1;
            }
            let tilt = 1.0 - 0.45 * (i as f64 / bars as f64);
            let level = ((wave(app.tick, i) * tilt - 0.1) / 0.8).clamp(0.0, 1.0);
            ((level * (rows * 8) as f64).round() as usize).max(1)
        })
        .collect();
    let lines: Vec<Line> = (0..rows)
        .map(|row| {
            let from_bottom = rows - 1 - row;
            let mut spans = Vec::with_capacity(bars * 2);
            for (i, &height) in eighths.iter().enumerate() {
                if i > 0 {
                    spans.push(Span::raw(" "));
                }
                let fill = height.saturating_sub(from_bottom * 8).min(8);
                let glyph = match fill {
                    0 => " ",
                    8 => "█",
                    n => BARS[n - 1],
                };
                spans.push(Span::styled(glyph.repeat(2), style));
            }
            Line::from(spans)
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

pub(super) fn draw_panel_footer(f: &mut Frame, app: &App, area: Rect) {
    let mut pending = String::new();
    if let Some(c) = app.count {
        pending.push_str(&c.to_string());
    }
    for key in &app.pending {
        pending.push_str(&key.to_string());
    }
    let activity = match (&app.busy, &app.download_status) {
        (Some(busy), Some(download)) => Some(format!("{busy} · {download}")),
        (busy, download) => busy.as_ref().or(download.as_ref()).cloned(),
    };
    // only shown while something is happening: a spinner, or half-typed keys
    let indicator = if activity.is_some() {
        Some(Span::styled(
            SPINNER[app.tick % SPINNER.len()],
            Style::new().fg(Color::Yellow),
        ))
    } else if !pending.is_empty() {
        Some(Span::styled(pending, Style::new().fg(Color::Yellow).bold()))
    } else {
        None
    };

    let lead = indicator.as_ref().map_or(0, |i| cell_width(&i.content) + 2);
    let [left, middle] =
        Layout::horizontal([Constraint::Length(lead as u16), Constraint::Min(0)]).areas(area);
    if let Some(indicator) = indicator {
        f.render_widget(
            Paragraph::new(Line::from(vec![Span::raw(" "), indicator, Span::raw(" ")])),
            left,
        );
    }

    let message = match (app.visible_status(), activity) {
        (Some(s), _) => {
            let (icon, color) = match s.level {
                Level::Error => ("✖", Color::Red),
                Level::Info => ("●", Color::Green),
            };
            let text = s.text.lines().next().unwrap_or("");
            Some(Line::from(vec![
                Span::styled(format!("{icon} "), Style::new().fg(color)),
                Span::styled(
                    truncate_cells(text, (middle.width as usize).saturating_sub(2)),
                    Style::new().fg(Color::Gray),
                ),
            ]))
        }
        (None, Some(busy)) => Some(Line::styled(
            truncate_cells(&format!("{busy}…"), middle.width as usize),
            Style::new().fg(Color::Yellow),
        )),
        (None, None) => None,
    };
    if let Some(line) = message {
        f.render_widget(Paragraph::new(line), middle);
    }
}

pub(super) fn hints(items: &[(&str, &str)], width: u16) -> Option<Line<'static>> {
    let mut spans: Vec<Span<'static>> = vec![Span::raw(" ")];
    let mut len = 2usize;
    for (i, (key, label)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", dim()));
            len += 2;
        }
        spans.push(Span::styled(
            key.to_string(),
            Style::new().fg(Color::Yellow),
        ));
        spans.push(Span::styled(format!(" {label}"), dim()));
        len += key.chars().count() + 1 + label.chars().count();
    }
    spans.push(Span::raw(" "));
    (len + 4 <= width as usize).then(|| Line::from(spans).right_aligned())
}

pub(super) fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
    let activity = match (&app.busy, &app.download_status) {
        (Some(busy), Some(download)) => Some(format!("{busy} · {download}")),
        (busy, download) => busy.as_ref().or(download.as_ref()).cloned(),
    };
    let [name, tabs, right] = Layout::horizontal([
        Constraint::Length(10),
        Constraint::Min(10),
        Constraint::Length(
            activity
                .as_ref()
                .map_or(0, |b| b.chars().count() as u16 + 5),
        ),
    ])
    .areas(area);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" ♪ ", Style::new().fg(app.accent)),
            Span::styled("Drift", Style::new().fg(app.accent).bold()),
        ])),
        name,
    );

    let titles = [
        ("Results", app.results.len()),
        ("Queue", app.queue.len()),
        ("Playlists", app.store.playlists.len()),
        ("Recently Played", app.history_data.entries.len()),
        ("Most Played", app.history_data.entries.len()),
    ];
    let active = Style::new()
        .fg(app.accent)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    let mut spans: Vec<Span> = Vec::new();
    for (i, (title, count)) in titles.into_iter().enumerate() {
        spans.push(Span::raw("  "));
        if i == app.view.idx() {
            spans.push(Span::styled(format!("{title} {count}"), active));
        } else {
            spans.push(Span::styled(title, Style::new().fg(Color::Gray)));
            spans.push(Span::styled(format!(" {count}"), dim()));
        }
        spans.push(Span::raw("  "));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), tabs);

    if let Some(busy) = &activity {
        let spin = SPINNER[app.tick % SPINNER.len()];
        f.render_widget(
            Paragraph::new(format!("{spin} {busy}… "))
                .alignment(Alignment::Right)
                .style(Style::new().fg(Color::Yellow)),
            right,
        );
    }
}
