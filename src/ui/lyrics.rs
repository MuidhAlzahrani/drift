/* Lyrics header, artwork and the lyric lines for every lyrics layout. */

use super::*;

pub(super) fn draw_lyrics_header(f: &mut Frame, app: &App, area: Rect) {
    let unsynced = matches!(&app.lyrics, LyricsState::Ready(l) if !l.synced);
    // the stage and card views stay clean, so they skip the "Drift · ..." title
    let show_title = !matches!(app.mode, Mode::LyricsStage | Mode::LyricsCard);
    let mut title = Vec::new();
    if show_title {
        title.push(Span::styled(" Drift", Style::new().fg(app.accent).bold()));
        title.push(Span::styled(
            match app.mode {
                Mode::LyricsArtwork => "  ·  Lyrics / cover",
                _ => "  ·  Lyrics",
            },
            dim(),
        ));
    }
    if unsynced {
        // still worth knowing about, even without the title
        let note = if show_title {
            "  ·  not synced"
        } else {
            " not synced"
        };
        title.push(Span::styled(note, dim()));
    }
    f.render_widget(Paragraph::new(Line::from(title)), area);

    let mut keys = vec![
        ("space", "pause"),
        ("h l", "seek"),
        ("n N", "skip"),
        ("+ -", "volume"),
        ("s r", "shuffle/repeat"),
    ];
    if unsynced {
        keys.insert(0, ("j k", "scroll"));
    }
    keys.push((
        "F",
        match app.mode {
            Mode::Lyrics => "cover view",
            Mode::LyricsArtwork => "stage view",
            Mode::LyricsStage => "card view",
            _ => "close",
        },
    ));
    keys.push(("Esc", "close"));
    if let Some(h) = hints(&keys, area.width.saturating_sub(30)) {
        f.render_widget(Paragraph::new(h), area);
    }
}

pub(super) fn draw_lyrics_artwork(f: &mut Frame, app: &mut App, area: Rect) {
    let [track, lyrics] =
        Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)])
            .horizontal_margin(3)
            .spacing(4)
            .areas(area);
    draw_cover_track(f, app, track);
    draw_lyrics(f, app, lyrics, LyricsLayout::Cover);
}

pub(super) fn spotlight_style(color: Color, bg: Option<Color>) -> Style {
    let style = Style::new().fg(color).bold();
    bg.map_or(style, |bg| style.bg(bg))
}

pub(super) fn lyric_rows(
    lyrics: &Lyrics,
    position: f64,
    width: usize,
    roomy: bool,
    fade: bool,
    accent: Color,
) -> (Vec<Line<'static>>, Option<usize>) {
    let active = lyrics.active(position);
    let mut rows: Vec<Line<'static>> = Vec::new();
    let mut focus = None;
    for (i, line) in lyrics.lines.iter().enumerate() {
        let is_active = active == Some(i);
        let bg = (is_active && roomy).then_some(LYRIC_HIGHLIGHT_BG);
        let wrap_width = if bg.is_some() {
            width.saturating_sub(4).max(1)
        } else {
            width
        };
        let parts = wrap_words(&line.text, wrap_width);
        if is_active {
            if roomy {
                rows.push(Line::raw(""));
            }
            focus = Some(rows.len() + parts.len().max(1) / 2);
        }
        if parts.is_empty() {
            if is_active {
                let mut spans = Vec::new();
                if let Some(bg) = bg {
                    spans.push(Span::styled("  ", Style::new().bg(bg)));
                }
                spans.push(Span::styled("♪", spotlight_style(accent, bg)));
                if let Some(bg) = bg {
                    spans.push(Span::styled("  ", Style::new().bg(bg)));
                }
                rows.push(Line::from(spans));
            } else {
                rows.push(Line::raw(""));
            }
            if roomy {
                rows.push(Line::raw(""));
                if is_active {
                    rows.push(Line::raw(""));
                }
            }
            continue;
        }
        if is_active {
            let total: usize = parts.iter().map(|p| p.chars().count()).sum();
            let mut fill = (lyrics.progress(i, position) * total as f64).round() as usize;
            for part in parts {
                let done = fill.min(part.chars().count());
                fill -= done;
                let sung: String = part.chars().take(done).collect();
                let rest: String = part.chars().skip(done).collect();
                let mut spans = Vec::new();
                if let Some(bg) = bg {
                    spans.push(Span::styled("  ", Style::new().bg(bg)));
                }
                spans.push(Span::styled(sung, spotlight_style(accent, bg)));
                spans.push(Span::styled(rest, spotlight_style(Color::White, bg)));
                if let Some(bg) = bg {
                    spans.push(Span::styled("  ", Style::new().bg(bg)));
                }
                rows.push(Line::from(spans));
            }
        } else {
            let ahead = active.map_or(i as isize + 1, |a| i as isize - a as isize);
            let style = if fade && lyrics.synced && active.is_some() {
                // closest lines stay readable, the rest fade out with distance
                match ahead.unsigned_abs() {
                    0..=1 => Style::new().fg(Color::Gray),
                    2 => Style::new().fg(Color::DarkGray),
                    _ => Style::new().fg(Color::DarkGray).add_modifier(Modifier::DIM),
                }
            } else {
                let color = match (lyrics.synced, ahead) {
                    (false, _) | (_, 1..=2) => Color::Gray,
                    _ => Color::DarkGray,
                };
                Style::new().fg(color)
            };
            rows.extend(parts.into_iter().map(|p| Line::styled(p, style)));
        }
        if roomy {
            rows.push(Line::raw(""));
            if is_active {
                rows.push(Line::raw(""));
            }
        }
    }
    (rows, focus)
}

pub(super) fn draw_lyrics(f: &mut Frame, app: &mut App, area: Rect, layout: LyricsLayout) {
    let full = layout != LyricsLayout::Panel;
    let inner = if matches!(
        layout,
        LyricsLayout::Cover | LyricsLayout::Stage | LyricsLayout::Card | LyricsLayout::Side
    ) {
        area
    } else if full {
        let w = area.width.saturating_sub(4).min(76);
        Rect {
            x: area.x + (area.width - w) / 2,
            width: w,
            ..area
        }
    } else {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(dim())
            .title(Span::styled(
                " ♪ Lyrics ",
                Style::new().fg(app.accent).bold(),
            ));
        let inner = block.inner(area);
        f.render_widget(block, area);
        inner.inner(Margin::new(1, 0))
    };
    if inner.width < 4 || inner.height == 0 {
        return;
    }

    let now = app.now_track().map(|t| t.id.clone());
    let playing = now.is_some() && app.play_state != PlayState::Stopped;
    let fresh = playing && app.lyrics_id == now;
    let notice: Option<Vec<Line>> = match &app.lyrics {
        _ if !playing => Some(vec![Line::styled("Nothing playing", dim())]),
        LyricsState::Ready(_) if fresh => None,
        LyricsState::Missing if fresh => Some(vec![
            Line::styled("No lyrics found", Style::new().fg(Color::Gray)),
            Line::styled("not every song has them", dim()),
        ]),
        LyricsState::Failed(e) if fresh => Some(vec![
            Line::styled("Couldn't load lyrics", Style::new().fg(Color::Red)),
            Line::styled(e.clone(), dim()),
        ]),
        _ => Some(vec![Line::styled(
            format!("{} Searching lyrics…", SPINNER[app.tick % SPINNER.len()]),
            Style::new().fg(Color::Yellow),
        )]),
    };
    if let Some(lines) = notice {
        let h = (lines.len() as u16 + 1).min(inner.height);
        let rect = Rect {
            y: inner.y + (inner.height - h) / 2,
            height: h,
            ..inner
        };
        f.render_widget(
            Paragraph::new(lines)
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            rect,
        );
        return;
    }

    let LyricsState::Ready(lyrics) = &app.lyrics else {
        return;
    };
    let (rows, focus) = lyric_rows(
        lyrics,
        app.position,
        inner.width as usize,
        matches!(layout, LyricsLayout::Full | LyricsLayout::Cover),
        matches!(
            layout,
            LyricsLayout::Cover | LyricsLayout::Stage | LyricsLayout::Card | LyricsLayout::Side
        ),
        app.accent,
    );
    let height = inner.height as usize;
    let max_start = rows.len().saturating_sub(height);
    let start = if lyrics.synced {
        focus.map_or(0, |r| r.saturating_sub(height / 2))
    } else {
        app.lyrics_scroll
    }
    .min(max_start);
    app.lyrics_scroll = start;
    let visible: Vec<Line> = rows.into_iter().skip(start).take(height).collect();
    let align = if matches!(layout, LyricsLayout::Full | LyricsLayout::Stage) {
        Alignment::Center
    } else {
        Alignment::Left
    };
    f.render_widget(Paragraph::new(visible).alignment(align), inner);
}
