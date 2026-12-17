/* The help pages. */

use super::*;

pub(super) type HelpEntries = &'static [(&'static str, &'static str)];

pub(super) const HELP_START: HelpEntries = &[
    ("QUICK START", "#"),
    ("/", "search songs, or filter the Queue and playlists"),
    ("Enter", "play the selected row"),
    ("Space", "pause / resume"),
    ("a", "add the selected song to the queue"),
    ("G", "open the song menu"),
    (":", "command palette (see the Commands page)"),
    ("?", "open this help"),
    ("q", "quit"),
    ("HELP PAGES", "#"),
    ("→ l Tab  / ← h S-Tab", "next / previous page"),
    ("1 - 6", "jump straight to a page"),
    ("j k  PgUp PgDn", "scroll a long page"),
    ("g  G", "top / bottom of the page"),
    ("q  Esc  ?  Enter", "close help"),
];

pub(super) const HELP_NAV: HelpEntries = &[
    ("NAVIGATION", "#"),
    ("j k / ↓ ↑", "move (counts work: 5j)"),
    ("gg  ge  Home  End", "top / bottom (5gg or 5ge → row 5)"),
    ("Ctrl-d  Ctrl-u", "half page down / up"),
    ("Tab  S-Tab", "cycle Results / Queue / Playlists / History"),
    ("Q", "show or hide the queue sidebar"),
    (
        "gr  gq  gp  gh  gm",
        "jump to Results / Queue / Playlists / Recent / Most Played",
    ),
];

pub(super) const HELP_PLAY: HelpEntries = &[
    ("PLAYBACK", "#"),
    (
        "Enter",
        "play selected (on a playlist: load it; inside one: play from there)",
    ),
    ("Space", "pause / resume"),
    ("n  N  (or > <)", "next / previous track"),
    ("h l  / ← →", "seek -5s / +5s (counts: 6l)"),
    ("+  -", "volume up / down"),
    ("s  r", "toggle shuffle / cycle repeat"),
    (
        "L  F",
        "lyrics panel / cycle fullscreen lyrics, cover, stage and card views (Esc closes)",
    ),
    (
        "Ctrl+L  or  :layout",
        "cycle layouts 1 (list), 2 (panels) and 3 (dock); :layout 3 picks one",
    ),
    (
        "ga  or  :artist",
        "songs by the artist of the selected song; a popup asks which one when there are several",
    ),
    (
        "gb  or  :album",
        "open the album of the selected song; :album <query> searches albums",
    ),
    (
        ":playlist <query>",
        "search YouTube Music playlists (pick one, then ⏎)",
    ),
    (
        "gs  or  :similar",
        "radio: load songs similar to the selected one and start playing them",
    ),
];

pub(super) const HELP_LIBRARY: HelpEntries = &[
    ("QUEUE", "#"),
    ("a  A  P", "add selected / add all / play all results"),
    (
        "dd  x",
        "remove from queue / delete playlist / delete track in a playlist",
    ),
    ("J K", "move queue or playlist item down / up"),
    ("LIKED SONGS", "#"),
    (
        "f  or  :like",
        "like the highlighted (or playing) song; f again unlikes it. Liked songs get a ♥ and live in the Liked Songs playlist",
    ),
    (":unlike", "remove the highlighted (or playing) song from Liked Songs"),
    ("PLAYLISTS", "#"),
    ("→ or l", "open the highlighted playlist"),
    ("← h Esc Backspace", "back to the playlist list"),
    ("DOWNLOADS", "#"),
    ("D", "download the current song to audio.download_dir"),
    ("gd", "download the highlighted song"),
    (
        "gD",
        "download the album, playlist, queue or all loaded results",
    ),
    (
        ":download [target]",
        "target: current (default), selected or all; alias :dl",
    ),
    (
        "d in album picker",
        "download the whole album or playlist; Enter opens it to choose one song",
    ),
];

pub(super) const HELP_MENU: HelpEntries = &[
    ("SONG MENU  ( G )", "#"),
    ("G", "menu for the highlighted song or playlist"),
    ("j k  ⏎", "move / choose (the yellow letter is a shortcut)"),
    (
        "p n a g s b l",
        "play · next · queue · artist · similar · album · playlist",
    ),
    ("f x i", "like · remove · song info"),
    ("Esc  q  G", "close (Esc goes back from a sub-menu)"),
];

pub(super) const HELP_CMDS: HelpEntries = &[
    ("COMMANDS  ( : or / )", "#"),
    (
        ":search \"q\"",
        "search songs; / then ↑↓ switches Songs / Albums / Playlists",
    ),
    (":play [N]", "play or resume; N plays row N"),
    (":pause :resume :stop", "playback state"),
    (":next  :prev", "skip"),
    (":seek 90 | 1:30 | +10", "absolute or relative seek"),
    (":vol 50 | +5", "set or change the volume"),
    (":speed 1.25 | +0.25 | reset", "playback speed, 0.25 to 4"),
    (
        ":sleep 30 | song | off",
        "stop after 30 minutes or after this song; off cancels",
    ),
    (":shuffle  :repeat [m]", "modes: off, all or one"),
    (":add [N]  :addall", "queue a result / all results"),
    (
        ":playall  :remove [N]",
        "play all results / remove from queue",
    ),
    (":clear", "empty the queue"),
    (":recent  :mostplayed", "show recently or most played songs"),
    (
        ":save n  :load n",
        "save the queue as a playlist / load one (:save! n replaces an existing one)",
    ),
    (
        ":savealbum [n]",
        "save album or current album results as a playlist",
    ),
    (":saveresults [n]", "save current results as a playlist"),
    (
        ":append n  :delpl n",
        "append a playlist to the queue / delete it",
    ),
    (":addto n", "add the selected track to playlist n"),
    (
        ":like  :unlike",
        "add / remove the selected song in Liked Songs",
    ),
    (":import URL", "load a YouTube / YT Music playlist"),
    (":artist", "same as ga"),
    (":similar", "same as gs (also :radio)"),
    (":album [q]", "same as gb, or search albums"),
    (":lyrics", "same as L"),
    (":quit  (or q, Ctrl-c)", ""),
];

pub(super) const HELP_PAGES: &[(&str, HelpEntries)] = &[
    ("Start", HELP_START),
    ("Navigate", HELP_NAV),
    ("Playback", HELP_PLAY),
    ("Library", HELP_LIBRARY),
    ("Menus", HELP_MENU),
    ("Commands", HELP_CMDS),
];

pub fn help_page_count() -> usize {
    HELP_PAGES.len()
}

pub(super) const HELP_KEY_W: usize = 24;

pub(super) fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cur_len = cur.chars().count();
        if !cur.is_empty() && cur_len + 1 + word.chars().count() > width {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub(super) fn help_lines(entries: HelpEntries, inner_w: usize, accent: Color) -> Vec<Line<'static>> {
    let key_w = HELP_KEY_W.min(inner_w / 2).max(1);
    let desc_w = inner_w.saturating_sub(key_w);
    let key_style = Style::new().fg(accent).add_modifier(Modifier::BOLD);
    let mut lines: Vec<Line<'static>> = Vec::new();

    for (k, d) in entries {
        if *d == "#" {
            if !lines.is_empty() {
                lines.push(Line::raw(""));
            }
            lines.push(Line::from(vec![
                Span::styled("▎ ", Style::new().fg(accent)),
                Span::styled(k.to_string(), header_style()),
            ]));
            continue;
        }
        let mut desc = wrap_words(d, desc_w).into_iter();
        if k.chars().count() < key_w {
            let first = desc.next().unwrap_or_default();
            lines.push(Line::from(vec![
                Span::styled(format!("{k:<key_w$}"), key_style),
                Span::raw(first),
            ]));
        } else {
            for part in wrap_words(k, inner_w) {
                lines.push(Line::styled(part, key_style));
            }
        }
        for rest in desc {
            lines.push(Line::from(vec![
                Span::raw(" ".repeat(key_w)),
                Span::raw(rest),
            ]));
        }
    }
    lines
}

pub(super) fn help_tab_bar(page: usize, width: usize, accent: Color) -> Line<'static> {
    let label = |i: usize, title: &str| format!(" {} {title} ", i + 1);
    let full: usize = HELP_PAGES
        .iter()
        .enumerate()
        .map(|(i, (title, _))| label(i, title).chars().count() + 1)
        .sum();
    let compact = full > width;

    let mut spans = Vec::new();
    for (i, (title, _)) in HELP_PAGES.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" "));
        }
        spans.push(if i == page {
            Span::styled(
                label(i, title),
                Style::new().fg(Color::Black).bg(accent).bold(),
            )
        } else if compact {
            Span::styled(format!(" {} ", i + 1), dim())
        } else {
            Span::styled(label(i, title), dim())
        });
    }
    Line::from(spans)
}

pub(super) fn draw_help(f: &mut Frame, app: &mut App, area: Rect) {
    let w = area.width.min(84);
    let h = area.height.min(26);
    let popup = Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    };

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(" Help ")
        .border_style(Style::new().fg(Color::Yellow));
    let inner = block.inner(popup);
    f.render_widget(Clear, popup);
    f.render_widget(block, popup);
    if inner.height < 4 || inner.width < 10 {
        return;
    }

    let [tabs, rule, content, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let pad = Margin::new(1, 0);
    let (tabs, content, footer) = (tabs.inner(pad), content.inner(pad), footer.inner(pad));

    let page = app.help_page;
    let lines = help_lines(HELP_PAGES[page].1, content.width as usize, app.accent);
    let visible = content.height as usize;
    let max_scroll = lines.len().saturating_sub(visible);
    app.help_scroll = app.help_scroll.min(max_scroll);
    let scroll = app.help_scroll;

    let up = if scroll > 0 { "▲" } else { " " };
    let down = if scroll < max_scroll { "▼" } else { " " };
    let [left, right] =
        Layout::horizontal([Constraint::Min(1), Constraint::Length(2)]).areas(footer);

    f.render_widget(
        Paragraph::new(help_tab_bar(page, tabs.width as usize, app.accent)),
        tabs,
    );
    f.render_widget(
        Paragraph::new(Line::styled("─".repeat(rule.width as usize), dim())),
        rule,
    );
    f.render_widget(
        Paragraph::new(
            lines
                .into_iter()
                .skip(scroll)
                .take(visible)
                .collect::<Vec<_>>(),
        ),
        content,
    );
    f.render_widget(
        Paragraph::new(Line::styled(
            format!("←/→ page {}/{} · q close", page + 1, HELP_PAGES.len()),
            dim(),
        )),
        left,
    );
    f.render_widget(
        Paragraph::new(Line::styled(format!("{up}{down}"), dim())),
        right,
    );
}
