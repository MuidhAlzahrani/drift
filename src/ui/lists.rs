/* The track, history and playlist tables. */

use super::*;

pub(super) fn playing_marker(app: &App) -> Option<(String, &'static str)> {
    let id = app
        .now_track()
        .filter(|_| app.play_state != PlayState::Stopped)?
        .id
        .clone();
    let marker = match app.play_state {
        PlayState::Paused => "⏸",
        PlayState::Loading => "…",
        _ => "▶",
    };
    Some((id, marker))
}

pub(super) fn heart_cell(liked: &HashSet<&str>, id: &str) -> Cell<'static> {
    if liked.contains(id) {
        Cell::from(HEART).style(liked_style())
    } else {
        Cell::from("")
    }
}

pub(super) fn count_label(shown: usize, total: usize) -> String {
    if shown == total {
        total.to_string()
    } else {
        format!("{shown}/{total}")
    }
}

pub(super) fn filter_line(app: &App) -> Option<Line<'static>> {
    if !app.filter_active() && app.mode != Mode::Filter {
        return None;
    }
    let accent = Style::new().fg(app.accent);
    let tail = if app.mode == Mode::Filter {
        Span::styled("█ ", accent)
    } else {
        Span::styled("  Esc clears ", dim())
    };
    Some(Line::from(vec![
        Span::styled(" / ", accent),
        Span::raw(app.filter_buf.clone()),
        tail,
    ]))
}

pub(super) fn render_rows(f: &mut Frame, table: Table, area: Rect, state: &mut TableState, rows: &[usize]) {
    let selected = state.selected();
    state.select(selected.and_then(|row| rows.binary_search(&row).ok()));
    f.render_stateful_widget(table, area, state);
    state.select(selected);
}

pub(super) fn duration_text(track: &Track) -> String {
    track
        .duration
        .map_or(String::new(), |d| fmt_time(f64::from(d)))
}

pub(super) fn playing_row(row: Row<'_>, is_playing: bool) -> Row<'_> {
    if is_playing {
        row.style(Style::new().fg(Color::Green).add_modifier(Modifier::BOLD))
    } else {
        row
    }
}

pub(super) fn title_cell(marker: &str, title: &str, liked: bool) -> Cell<'static> {
    let mut spans = Vec::new();
    if !marker.is_empty() {
        spans.push(Span::raw(format!("{marker} ")));
    }
    spans.push(Span::raw(title.to_string()));
    if liked {
        spans.push(Span::styled(format!(" {HEART}"), liked_style()));
    }
    Cell::from(Line::from(spans))
}

pub(super) fn panel_header_style() -> Style {
    Style::new().fg(Color::Gray).add_modifier(Modifier::BOLD)
}

pub(super) fn track_rows<'a>(
    tracks: impl IntoIterator<Item = &'a Track>,
    playing: Option<(&str, &'a str)>,
    show_album: bool,
    liked: &HashSet<&str>,
    panel: bool,
) -> Vec<Row<'a>> {
    tracks
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            let is_playing = playing.is_some_and(|(id, _)| id == t.id);
            let marker = if is_playing {
                playing.map_or("", |p| p.1)
            } else {
                ""
            };
            if panel {
                let mut cells = vec![
                    Cell::from(t.artist.as_str()),
                    title_cell(marker, &t.title, liked.contains(t.id.as_str())),
                ];
                if show_album {
                    cells.push(Cell::from(t.album.as_deref().unwrap_or("")));
                }
                cells.push(Cell::from(duration_text(t)).style(dim()));
                return playing_row(Row::new(cells), is_playing);
            }
            let mut cells = vec![
                Cell::from(marker),
                heart_cell(liked, &t.id),
                Cell::from(format!("{:>3}", i + 1)).style(dim()),
                Cell::from(t.title.as_str()),
                Cell::from(t.artist.as_str()),
            ];
            if show_album {
                cells.push(Cell::from(t.album.as_deref().unwrap_or("")));
            }
            cells.push(
                Cell::from(t.duration.map_or(String::new(), |d| fmt_time(d as f64))).style(dim()),
            );
            let row = Row::new(cells);
            if is_playing {
                row.style(Style::new().fg(Color::Green).add_modifier(Modifier::BOLD))
            } else {
                row
            }
        })
        .collect()
}

pub(super) fn track_table<'a>(
    rows: Vec<Row<'a>>,
    show_album: bool,
    block: Block<'a>,
    accent: Color,
    panel: bool,
) -> Table<'a> {
    if panel {
        let mut header = vec!["Artist", "Title"];
        let mut widths = vec![Constraint::Fill(2), Constraint::Fill(3)];
        if show_album {
            header.push("Album");
            widths.push(Constraint::Fill(2));
        }
        header.push("Time");
        // wide enough for "1:02:03"
        widths.push(Constraint::Length(7));
        return Table::new(rows, widths)
            .header(Row::new(header).style(panel_header_style()))
            .block(block)
            .column_spacing(2)
            .row_highlight_style(selected_style(accent))
            .highlight_symbol(CURSOR);
    }
    let mut header = vec!["", "", "  #", "Title", "Artist"];
    let mut widths = vec![
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Length(4),
        Constraint::Fill(3),
        Constraint::Fill(2),
    ];
    if show_album {
        header.push("Album");
        widths.push(Constraint::Fill(2));
    }
    header.push("Time");
    widths.push(Constraint::Length(7));

    Table::new(rows, widths)
        .header(Row::new(header).style(header_style()))
        .block(block)
        .column_spacing(1)
        .row_highlight_style(selected_style(accent))
        .highlight_symbol(CURSOR)
}

pub(super) fn empty_hint(f: &mut Frame, block: Block, area: Rect, lines: &[&str]) {
    let text: Vec<Line> = lines.iter().map(|l| Line::from(*l).style(dim())).collect();
    f.render_widget(
        Paragraph::new(text)
            .alignment(Alignment::Center)
            .block(block),
        area,
    );
}

pub(super) fn draw_tracks(f: &mut Frame, app: &mut App, area: Rect, view: View) {
    let panel = app.panel_layout();
    let show_album = if panel {
        area.width >= 60
    } else {
        area.width >= 76 && view == View::Results
    };
    let now = playing_marker(app);
    let playing = now.as_ref().map(|(id, marker)| (id.as_str(), *marker));

    let (tracks, title) = match view {
        View::Queue => (&app.queue, " Queue ".to_string()),
        _ => (&app.results, format!(" {} ", app.results_title)),
    };
    let rows = app.visible_rows();
    let mut block = Block::bordered()
        .border_type(list_border(app))
        .title(format!(
            "{title}({}) ",
            count_label(rows.len(), tracks.len())
        ))
        .border_style(Style::new().fg(app.accent));
    if let Some(line) = filter_line(app) {
        block = block.title_bottom(line);
    } else if !tracks.is_empty() {
        let keys: &[(&str, &str)] = if view == View::Queue {
            &[
                ("⏎", "play"),
                ("x", "remove"),
                ("J/K", "move"),
                ("/", "filter"),
                ("G", "menu"),
                ("?", "help"),
            ]
        } else {
            &[
                ("⏎", "play"),
                ("a", "queue"),
                ("G", "menu"),
                ("/", "search"),
                ("?", "help"),
            ]
        };
        if let Some(h) = hints(keys, area.width) {
            block = block.title_bottom(h);
        }
    }

    if tracks.is_empty() {
        let hint: &[&str] = if view == View::Queue {
            &[
                "",
                "The queue is empty.",
                "Press `a` on a search result to queue it.",
            ]
        } else {
            &[
                "",
                "No results yet.",
                "Press / and type a query, or use  :search \"daft punk\"",
            ]
        };
        return empty_hint(f, block, area, hint);
    }
    if rows.is_empty() {
        return empty_hint(f, block, area, &["", "No matches."]);
    }
    let liked = app.store.liked_ids();
    let shown = rows.iter().map(|&row| &tracks[row]);
    let table_rows = track_rows(shown, playing, show_album, &liked, panel);
    let table = track_table(table_rows, show_album, block, app.accent, panel);
    render_rows(f, table, area, &mut app.states[view.idx()], &rows);
}

pub(super) fn clipped(text: &str, width: usize) -> String {
    truncate_cells(text, width)
}

pub(super) fn draw_queue_sidebar(f: &mut Frame, app: &App, area: Rect) {
    let mut block = Block::bordered()
        .border_type(list_border(app))
        .title(format!(" Queue ({}) ", app.queue.len()))
        .border_style(Style::new().fg(app.accent));
    if let Some(h) = hints(&[("gq", "full queue")], area.width) {
        block = block.title_bottom(h);
    }

    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let text_width = inner.width.saturating_sub(1) as usize;
    let mut lines = Vec::new();
    let current = app.now_track();
    if let Some(track) = current {
        let label = if app.play_state == PlayState::Stopped {
            " Selected"
        } else {
            " Now playing"
        };
        lines.push(Line::styled(label, Style::new().fg(app.accent).bold()));
        lines.push(Line::styled(
            format!("  {}", clipped(&track.title, text_width.saturating_sub(2))),
            Style::new().fg(Color::White).bold(),
        ));
        lines.push(Line::styled(
            format!("  {}", clipped(&track.artist, text_width.saturating_sub(2))),
            dim(),
        ));
    } else {
        lines.push(Line::styled(" Nothing playing", dim()));
    }

    lines.push(Line::raw(""));
    lines.push(Line::styled(" Up next", header_style()));

    let current_queue_index = app.current.filter(|&i| {
        app.queue
            .get(i)
            .zip(current)
            .is_some_and(|(queued, now)| queued.id == now.id)
    });
    let upcoming = app
        .queue
        .iter()
        .enumerate()
        .filter(|(i, _)| current_queue_index.is_none_or(|current| *i > current));

    let mut shown = 0usize;
    for (i, track) in upcoming {
        if lines.len() >= inner.height as usize {
            break;
        }
        shown += 1;
        lines.push(Line::from(vec![
            Span::styled(format!(" {:>2} ", i + 1), dim()),
            Span::styled(
                clipped(&track.title, text_width.saturating_sub(5)),
                Style::new().fg(Color::Gray),
            ),
        ]));
    }
    if shown == 0 {
        lines.push(Line::styled(" No queued tracks", dim()));
    }

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}

pub(super) fn draw_history(f: &mut Frame, app: &mut App, area: Rect, most_played: bool) {
    let entries = app.history_data.sorted(most_played);
    let title = if most_played {
        " Most Played "
    } else {
        " Recently Played "
    };
    let mut block = Block::bordered()
        .border_type(list_border(app))
        .title(format!("{title}({}) ", entries.len()))
        .border_style(Style::new().fg(app.accent));
    if !entries.is_empty() {
        if let Some(h) = hints(
            &[("⏎", "play"), ("a", "queue"), ("G", "menu"), ("?", "help")],
            area.width,
        ) {
            block = block.title_bottom(h);
        }
    }
    if entries.is_empty() {
        return empty_hint(
            f,
            block,
            area,
            &[
                "",
                "No listening history yet.",
                "Play a song to start building it.",
            ],
        );
    }

    let panel = app.panel_layout();
    let show_album = area.width >= if panel { 60 } else { 88 };
    let now = playing_marker(app);
    let playing = now.as_ref().map(|(id, marker)| (id.as_str(), *marker));
    let liked = app.store.liked_ids();
    let mut rows = Vec::with_capacity(entries.len());
    for (i, entry) in entries.iter().enumerate() {
        let track = &entry.track;
        let is_playing = playing.is_some_and(|(id, _)| id == track.id);
        let marker = if is_playing {
            playing.map_or("", |p| p.1)
        } else {
            ""
        };
        let mut cells = if panel {
            vec![
                Cell::from(track.artist.as_str()),
                title_cell(marker, &track.title, liked.contains(track.id.as_str())),
            ]
        } else {
            vec![
                Cell::from(marker),
                heart_cell(&liked, &track.id),
                Cell::from(format!("{:>3}", i + 1)).style(dim()),
                Cell::from(track.title.as_str()),
                Cell::from(track.artist.as_str()),
            ]
        };
        if show_album {
            cells.push(Cell::from(track.album.as_deref().unwrap_or("")));
        }
        cells.push(Cell::from(duration_text(track)).style(dim()));
        cells.push(Cell::from(format!("{}", entry.play_count)).style(dim()));
        let row = Row::new(cells);
        rows.push(if is_playing {
            row.style(Style::new().fg(Color::Green).add_modifier(Modifier::BOLD))
        } else {
            row
        });
    }
    let (mut header, mut widths) = if panel {
        (
            vec!["Artist", "Title"],
            vec![Constraint::Fill(2), Constraint::Fill(3)],
        )
    } else {
        (
            vec!["", "", "  #", "Title", "Artist"],
            vec![
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Length(4),
                Constraint::Fill(3),
                Constraint::Fill(2),
            ],
        )
    };
    if show_album {
        header.push("Album");
        widths.push(Constraint::Fill(2));
    }
    header.extend(["Time", "Plays"]);
    widths.extend([Constraint::Length(7), Constraint::Length(7)]);
    let table = Table::new(rows, widths)
        .header(Row::new(header).style(if panel {
            panel_header_style()
        } else {
            header_style()
        }))
        .block(block)
        .column_spacing(1)
        .row_highlight_style(selected_style(app.accent))
        .highlight_symbol(CURSOR);
    f.render_stateful_widget(
        table,
        area,
        &mut app.states[if most_played {
            View::MostPlayed.idx()
        } else {
            View::RecentlyPlayed.idx()
        }],
    );
}

pub(super) fn draw_open_playlist(f: &mut Frame, app: &mut App, area: Rect, name: &str) {
    let now = playing_marker(app);
    let playing = now.as_ref().map(|(id, marker)| (id.as_str(), *marker));

    let Some(tracks) = app.store.playlists.get(name) else {
        return;
    };
    let rows = app.visible_rows();
    let mut block = Block::bordered()
        .border_type(list_border(app))
        .title(format!(
            " {name} ({}) ",
            count_label(rows.len(), tracks.len())
        ))
        .border_style(Style::new().fg(app.accent));
    if let Some(line) = filter_line(app) {
        block = block.title_bottom(line);
    } else if !tracks.is_empty() {
        let keys = [
            ("⏎", "play"),
            ("a", "queue"),
            ("x", "remove"),
            ("/", "filter"),
            ("G", "menu"),
            ("←", "back"),
        ];
        if let Some(h) = hints(&keys, area.width) {
            block = block.title_bottom(h);
        }
    }
    if tracks.is_empty() {
        return empty_hint(
            f,
            block,
            area,
            &[
                "",
                "This playlist is empty.",
                "Add songs with  :addto \"name\"  from Results or Queue.",
            ],
        );
    }
    if rows.is_empty() {
        return empty_hint(f, block, area, &["", "No matches."]);
    }
    let panel = app.panel_layout();
    let show_album = area.width >= if panel { 60 } else { 76 };
    let liked = app.store.liked_ids();
    let shown = rows.iter().map(|&row| &tracks[row]);
    let table_rows = track_rows(shown, playing, show_album, &liked, panel);
    let table = track_table(table_rows, show_album, block, app.accent, panel);
    render_rows(f, table, area, &mut app.pl_state, &rows);
}

pub(super) fn draw_playlists(f: &mut Frame, app: &mut App, area: Rect) {
    if app.in_playlist() {
        if let Some(name) = app.open.clone() {
            return draw_open_playlist(f, app, area, &name);
        }
    }
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)]).areas(area);

    let rows = app.visible_rows();
    let mut block = Block::bordered()
        .border_type(list_border(app))
        .title(format!(
            " Playlists ({}) ",
            count_label(rows.len(), app.store.playlists.len())
        ))
        .border_style(Style::new().fg(app.accent));
    if let Some(line) = filter_line(app) {
        block = block.title_bottom(line);
    } else if !app.store.playlists.is_empty() {
        let keys = [("⏎", "load"), ("→", "open"), ("/", "filter"), ("G", "menu")];
        if let Some(h) = hints(&keys, left.width) {
            block = block.title_bottom(h);
        }
    }

    if rows.is_empty() {
        let hint: &[&str] = if app.store.playlists.is_empty() {
            &[
                "",
                "No playlists yet.",
                "Queue some songs, then",
                ":save \"name\"",
            ]
        } else {
            &["", "No matches."]
        };
        empty_hint(f, block, left, hint);
        let b = Block::bordered()
            .border_type(list_border(app))
            .title(" Preview ")
            .border_style(dim());
        f.render_widget(b, right);
        return;
    }

    let names = app.store.names();
    let table_rows: Vec<Row> = rows
        .iter()
        .enumerate()
        .map(|(position, &row)| {
            let name = names[row];
            let count = app.store.playlists.get(name).map_or(0, Vec::len);
            let name_cell = if name == LIKED_SONGS {
                Cell::from(Line::from(vec![
                    Span::styled(format!("{HEART} "), liked_style()),
                    Span::raw(name),
                ]))
            } else {
                Cell::from(name)
            };
            Row::new(vec![
                Cell::from(format!("{:>2}", position + 1)).style(dim()),
                name_cell,
                Cell::from(count.to_string()).style(dim()),
            ])
        })
        .collect();
    let table = Table::new(
        table_rows,
        [
            Constraint::Length(3),
            Constraint::Fill(1),
            Constraint::Length(5),
        ],
    )
    .header(Row::new(vec!["", "Name", "Songs"]).style(header_style()))
    .block(block)
    .row_highlight_style(selected_style(app.accent))
    .highlight_symbol(CURSOR);
    render_rows(
        f,
        table,
        left,
        &mut app.states[View::Playlists.idx()],
        &rows,
    );

    let sel = app.selected();
    let preview_block = Block::bordered()
        .border_type(list_border(app))
        .title(" Preview ")
        .border_style(dim());
    match app
        .playlist_name(sel)
        .and_then(|n| app.store.playlists.get(&n))
    {
        Some(tracks) if !tracks.is_empty() => {
            let show_album = right.width >= 70;
            let liked = app.store.liked_ids();
            let panel = app.panel_layout();
            let rows = track_rows(tracks, None, show_album, &liked, panel);
            f.render_widget(
                track_table(rows, show_album, preview_block, app.accent, panel),
                right,
            );
        }
        _ => f.render_widget(preview_block, right),
    }
}
