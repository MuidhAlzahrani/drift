/* Popups drawn over the main view: toast, info, palette, menu, confirm and pickers. */

use super::*;

pub(super) fn draw_toast(f: &mut Frame, app: &App, body: Rect) {
    let Some(s) = app.visible_status() else {
        return;
    };
    if body.width < 16 || body.height < 5 {
        return;
    }
    let (icon, color) = match s.level {
        Level::Error => ("✖", Color::Red),
        Level::Info => ("●", Color::Green),
    };
    let max_text = (body.width as usize).saturating_sub(8).min(120);
    let mut text: String = s.text.lines().next().unwrap_or("").to_string();
    if text.chars().count() > max_text {
        text = text
            .chars()
            .take(max_text.saturating_sub(1))
            .collect::<String>()
            + "…";
    }
    let w = (text.chars().count() as u16 + 6).min(body.width);
    let rect = Rect::new(
        body.right().saturating_sub(w + 1).max(body.x),
        body.bottom().saturating_sub(4),
        w,
        3,
    );
    f.render_widget(Clear, rect);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!(" {icon} "), Style::new().fg(color).bold()),
            Span::styled(text, Style::new().fg(Color::White)),
        ]))
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(color)),
        ),
        rect,
    );
}

pub(super) fn draw_info(f: &mut Frame, app: &App, area: Rect) {
    let Some(t) = &app.info_track else {
        return;
    };
    let rows: Vec<(&str, String)> = vec![
        ("Title", t.title.clone()),
        ("Artist", t.artist.clone()),
        ("Album", t.album.clone().unwrap_or_else(|| "—".into())),
        (
            "Length",
            t.duration.map_or("—".into(), |d| fmt_time(d as f64)),
        ),
        ("ID", t.id.clone()),
    ];
    let label_w = 8usize;
    let widest = rows
        .iter()
        .map(|(_, v)| v.chars().count())
        .max()
        .unwrap_or(0);
    let w = ((label_w + widest + 6).max(40) as u16).min(area.width.min(80));
    let value_w = (w as usize).saturating_sub(label_w + 4).max(1);
    let mut lines: Vec<Line> = Vec::new();
    for (k, v) in &rows {
        let mut parts = wrap_words(v, value_w).into_iter();
        let first = parts.next().unwrap_or_default();
        lines.push(Line::from(vec![
            Span::styled(format!(" {k:<label_w$}"), header_style()),
            Span::styled(first, Style::new().fg(Color::White)),
        ]));
        for rest in parts {
            lines.push(Line::from(vec![
                Span::raw(" ".repeat(label_w + 1)),
                Span::styled(rest, Style::new().fg(Color::White)),
            ]));
        }
    }
    let popup = popup_rect(area, w, lines.len() as u16 + 2, false);
    if popup.width < 12 || popup.height < 3 {
        return;
    }
    f.render_widget(Clear, popup);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(app.accent))
                .title(Span::styled(
                    " ♪ Song info ",
                    Style::new().fg(app.accent).bold(),
                ))
                .title_bottom(Line::styled(" any key to close ", dim()).right_aligned()),
        ),
        popup,
    );
}

pub(super) fn popup_rect(area: Rect, want_w: u16, want_h: u16, top_third: bool) -> Rect {
    let w = want_w.min(area.width);
    let x = area.x + (area.width - w) / 2;
    let y = if top_third {
        area.y + area.height / 5
    } else {
        area.y + area.height.saturating_sub(want_h) / 2
    };
    let h = want_h.min(area.bottom().saturating_sub(y));
    Rect::new(x, y, w, h)
}

pub(super) const CMD_INFO: &[(&str, &str)] = &[
    ("search", "search YouTube Music"),
    ("play", "play / resume  ·  play N plays row N"),
    ("pause", "pause playback"),
    ("resume", "resume playback"),
    ("toggle", "toggle pause"),
    ("stop", "stop playback"),
    ("next", "skip to the next track"),
    ("prev", "go back to the previous track"),
    ("quit", "exit drift"),
    ("add", "queue the selected result  ·  add N"),
    ("addall", "queue all results"),
    ("playall", "play all results"),
    (
        "download",
        "save audio files  ·  download [current|selected|all]",
    ),
    ("remove", "remove from the queue  ·  remove N"),
    ("clear", "empty the queue"),
    ("results", "show the Results tab"),
    ("queue", "show the Queue tab"),
    ("playlists", "show the Playlists tab"),
    ("recent", "show recently played songs"),
    ("mostplayed", "show songs ordered by play count"),
    ("volume", "set volume  ·  50 | +5 | -5"),
    ("speed", "playback speed  ·  1.25 | +0.25 | reset"),
    ("sleep", "stop playback later  ·  30 | song | off"),
    ("seek", "seek  ·  90 | 1:30 | +10 | -10"),
    ("shuffle", "toggle shuffle"),
    ("repeat", "repeat  ·  off | all | one"),
    ("save", "save the queue as a playlist"),
    ("savealbum", "save album as a playlist  ·  savealbum [name]"),
    (
        "saveresults",
        "save results as a playlist  ·  saveresults [name]",
    ),
    ("load", "load a playlist into the queue"),
    ("append", "append a playlist to the queue"),
    ("delpl", "delete a playlist"),
    ("rename", "rename a playlist"),
    ("addto", "add the selected track to a playlist"),
    ("like", "add the selected song to Liked Songs"),
    ("unlike", "remove the selected song from Liked Songs"),
    ("import", "import a YouTube / YT Music playlist URL"),
    ("artist", "songs by the selected artist"),
    ("similar", "radio: songs similar to the selected one"),
    (
        "album",
        "open the selected song's album, or :album <query> to search",
    ),
    ("playlist", "search YouTube Music playlists"),
    ("lyrics", "show or hide the lyrics panel"),
    (
        "layout",
        "switch screen layout: layout 1, 2 or 3, or cycle",
    ),
    ("scan", "rescan your music folder for local songs"),
    ("help", "show key bindings"),
];

pub(super) fn cmd_info(name: &str) -> &'static str {
    CMD_INFO
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("", |(_, d)| *d)
}

pub(super) fn draw_palette(f: &mut Frame, app: &App, area: Rect) {
    const MAX_ROWS: usize = 8;
    let search = app.cmd_search;
    let matches = app.command_matches();
    let recent = if search && app.cmd_buf.is_empty() {
        app.recent_searches(4)
    } else {
        Vec::new()
    };
    let first_word = app.cmd_buf.split_whitespace().next().unwrap_or("");
    let typing_args = !search && app.cmd_buf.contains(' ');

    let list_rows = if search {
        2 + if recent.is_empty() {
            0
        } else {
            recent.len() + 1
        }
    } else if typing_args {
        1
    } else {
        matches.len().clamp(1, MAX_ROWS)
    };
    let want_h = 2 + 1 + 1 + list_rows as u16;
    let popup = popup_rect(area, 64, want_h, true);
    if popup.width < 12 || popup.height < 3 {
        return;
    }

    let (title, prompt) = if search {
        (
            format!(" Search YouTube Music · {} ", app.search_kind.label()),
            " / ".to_string(),
        )
    } else {
        (" Command ".to_string(), " : ".to_string())
    };
    let footer = if search {
        " ↑↓ type · Ctrl-↑↓ history · ⏎ search · Esc close "
    } else {
        " ⏎ run · Tab complete · Esc close "
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(app.accent))
        .title(Span::styled(title, Style::new().fg(app.accent).bold()))
        .title_bottom(Line::styled(footer, dim()).right_aligned());
    let inner = block.inner(popup);
    f.render_widget(Clear, popup);
    f.render_widget(block, popup);

    let [input, sep, list] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(inner);

    let prompt_w = prompt.chars().count();
    let avail = (input.width as usize).saturating_sub(prompt_w + 1);
    let chars: Vec<char> = app.cmd_buf.chars().collect();
    let shown: String = chars[chars.len().saturating_sub(avail)..].iter().collect();
    let shown_w = shown.chars().count();
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(prompt, Style::new().fg(Color::Black).bg(app.accent).bold()),
            Span::raw(" "),
            Span::styled(shown, Style::new().fg(Color::White)),
        ])),
        input,
    );
    if input.width as usize > prompt_w + 1 {
        f.set_cursor_position((input.x + (prompt_w + 1 + shown_w) as u16, input.y));
    }
    f.render_widget(
        Paragraph::new("─".repeat(sep.width as usize)).style(dim()),
        sep,
    );

    let mut lines: Vec<Line> = Vec::new();
    if search {
        let mut type_line = vec![Span::styled(" Search as ", dim())];
        for (i, kind) in SearchKind::ALL.into_iter().enumerate() {
            if i > 0 {
                type_line.push(Span::raw("  "));
            }
            let style = if kind == app.search_kind {
                Style::new().fg(Color::Black).bg(app.accent).bold()
            } else {
                Style::new().fg(Color::Gray)
            };
            type_line.push(Span::styled(format!(" {} ", kind.label()), style));
        }
        lines.push(Line::from(type_line));
        lines.push(Line::styled(
            " ↑↓ choose type · Enter search · Ctrl-↑↓ history",
            dim(),
        ));
        if !recent.is_empty() {
            lines.push(Line::styled(
                " Recent searches",
                Style::new().fg(app.accent).bold(),
            ));
            for r in recent {
                lines.push(Line::from(vec![
                    Span::styled("  ↺ ", Style::new().fg(app.accent)),
                    Span::styled(r.to_string(), Style::new().fg(Color::Gray)),
                ]));
            }
        }
    } else if typing_args {
        let d = cmd_info(first_word);
        lines.push(if d.is_empty() {
            Line::styled(" ⏎ run", dim())
        } else {
            Line::from(vec![
                Span::styled(
                    format!(" {first_word} "),
                    Style::new().fg(app.accent).bold(),
                ),
                Span::styled(d, dim()),
            ])
        });
    } else if matches.is_empty() {
        lines.push(Line::styled(
            " no matching command",
            Style::new().fg(Color::Red),
        ));
    } else {
        let sel = app.cycling().then_some(app.cmd_sel);
        let visible = MAX_ROWS.min(list.height as usize);
        let start = sel.map_or(0, |s| (s + 1).saturating_sub(visible));
        let width = list.width as usize;
        for (i, name) in matches.iter().enumerate().skip(start).take(visible) {
            let text = format!(" {name:<10}{}", cmd_info(name));
            let text: String = text.chars().take(width).collect();
            lines.push(if Some(i) == sel {
                let pad = width.saturating_sub(text.chars().count());
                Line::styled(
                    format!("{}{}", cursor_text(&text), " ".repeat(pad)),
                    selected_style(app.accent),
                )
            } else {
                Line::from(vec![
                    Span::styled(
                        text.chars().take(11).collect::<String>(),
                        Style::new().fg(app.accent),
                    ),
                    Span::styled(text.chars().skip(11).collect::<String>(), dim()),
                ])
            });
        }
    }
    f.render_widget(Paragraph::new(lines), list);
}

pub(super) fn draw_menu(f: &mut Frame, app: &App, area: Rect) {
    let items = &app.menu_items;
    if items.is_empty() {
        return;
    }
    let label_w = items
        .iter()
        .map(|i| i.label.chars().count())
        .max()
        .unwrap_or(0);
    let detail_w = items
        .iter()
        .map(|i| i.detail.chars().count())
        .max()
        .unwrap_or(0);
    let body_w = 5 + label_w + if detail_w > 0 { detail_w + 3 } else { 0 } + 2;
    let title_w = app.menu_title.chars().count() + 6;
    let w = body_w.max(title_w).clamp(34, 60) as u16;
    let popup = popup_rect(area, w, items.len() as u16 + 2, false);
    if popup.width < 12 || popup.height < 3 {
        return;
    }

    let max_title = (popup.width as usize).saturating_sub(8);
    let mut title: String = app.menu_title.chars().take(max_title).collect();
    if app.menu_title.chars().count() > max_title {
        title.push('…');
    }
    let title = if app.menu_sub {
        format!(" {title} ")
    } else {
        format!(" ♪ {title} ")
    };
    let footer = if app.menu_sub {
        " ⏎ add · Esc back "
    } else {
        " ⏎ select · Esc close "
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(app.accent))
        .title(Span::styled(title, Style::new().fg(app.accent).bold()))
        .title_bottom(Line::styled(footer, dim()).right_aligned());
    let inner = block.inner(popup);
    f.render_widget(Clear, popup);
    f.render_widget(block, popup);

    let width = inner.width as usize;
    let accent = app.accent;
    let visible = inner.height as usize;
    let start = (app.menu_sel + 1).saturating_sub(visible);
    let lines: Vec<Line> = items
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, it)| {
            let key = if it.key == NO_KEY { ' ' } else { it.key };
            let label = format!("{:<label_w$}", it.label);
            let selected = i == app.menu_sel;
            if selected {
                let mut text = format!(" {key}  {label}");
                if !it.detail.is_empty() {
                    text.push_str(&format!("   {}", it.detail));
                }
                let text: String = text.chars().take(width).collect();
                let pad = width.saturating_sub(text.chars().count());
                return Line::styled(
                    format!("{}{}", cursor_text(&text), " ".repeat(pad)),
                    selected_style(accent),
                );
            }
            let danger = matches!(
                it.action,
                MenuAction::Remove | MenuAction::DeletePlaylist | MenuAction::ClearQueue
            );
            let label_style = if danger {
                Style::new().fg(Color::Red)
            } else {
                Style::new().fg(Color::White)
            };
            let mut spans = vec![
                Span::raw(" "),
                Span::styled(key.to_string(), Style::new().fg(Color::Yellow).bold()),
                Span::raw("  "),
                Span::styled(label, label_style),
            ];
            if !it.detail.is_empty() {
                spans.push(Span::styled(format!("   {}", it.detail), dim()));
            }
            Line::from(spans)
        })
        .collect();
    f.render_widget(Paragraph::new(lines), inner);
}

pub(super) fn draw_confirm(f: &mut Frame, app: &App, area: Rect) {
    let name = app.pending_delete.as_deref().unwrap_or_default();
    let msg = format!(" Delete playlist \u{201c}{name}\u{201d}? ");
    let w = (msg.chars().count() as u16 + 4).max(34);
    let popup = popup_rect(area, w, 5, false);
    if popup.width < 12 || popup.height < 3 {
        return;
    }
    let lines = vec![
        Line::styled(msg, Style::new().fg(Color::White).bold()),
        Line::from(vec![
            Span::styled(" y ", Style::new().fg(Color::Black).bg(Color::Red).bold()),
            Span::styled(" delete   ", dim()),
            Span::styled(" any other key ", Style::new().fg(Color::Gray)),
            Span::styled(" cancel", dim()),
        ]),
    ];
    f.render_widget(Clear, popup);
    f.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .title(" Confirm ")
                .border_style(Style::new().fg(Color::Yellow)),
        ),
        popup,
    );
}

pub(super) fn draw_artist_picker(f: &mut Frame, app: &App, area: Rect) {
    let n = app.artist_opts.len() as u16;
    let widest = app
        .artist_opts
        .iter()
        .map(|a| a.chars().count())
        .max()
        .unwrap_or(0) as u16;
    let w = (widest + 10).max(34).min(area.width);
    let h = (n + 3).min(area.height);
    let popup = Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    };
    let visible = h.saturating_sub(3) as usize;
    let start = (app.artist_sel + 1).saturating_sub(visible);
    let mut lines: Vec<Line> = app
        .artist_opts
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, name)| {
            let text = format!(" {} {name}", i + 1);
            if i == app.artist_sel {
                Line::styled(cursor_text(&text), selected_style(app.accent))
            } else {
                Line::raw(text)
            }
        })
        .collect();
    lines.push(Line::styled(" Enter/1-9 select · Esc cancel", dim()));
    f.render_widget(Clear, popup);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(" Go to which artist? ")
                .border_style(Style::new().fg(Color::Yellow)),
        ),
        popup,
    );
}

pub(super) fn draw_collection_picker(f: &mut Frame, app: &App, area: Rect) {
    let n = app.picks.len();
    let w = area.width.min(78);
    let h = (n as u16).saturating_add(3).min(area.height);
    let visible = h.saturating_sub(3) as usize;
    let start = if app.pick_sel < visible {
        0
    } else {
        app.pick_sel + 1 - visible
    };
    let popup = Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    };
    let inner = w.saturating_sub(2) as usize;
    let mut lines: Vec<Line> = app
        .picks
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, c)| {
            let mut text = format!(" {:>2} {}", i + 1, c.title);
            if !c.subtitle.is_empty() {
                text.push_str(&format!("  ·  {}", c.subtitle));
            }
            let text: String = text.chars().take(inner).collect();
            if i == app.pick_sel {
                let pad = inner.saturating_sub(text.chars().count());
                Line::styled(
                    format!("{}{}", cursor_text(&text), " ".repeat(pad)),
                    selected_style(app.accent),
                )
            } else {
                Line::raw(text)
            }
        })
        .collect();
    lines.push(Line::styled(
        " Enter open · d download all · s save playlist · j k move · Esc cancel",
        dim(),
    ));
    f.render_widget(Clear, popup);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(format!(" {} ", app.pick_title))
                .border_style(Style::new().fg(Color::Yellow)),
        ),
        popup,
    );
}
