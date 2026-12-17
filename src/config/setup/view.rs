/* The wizard screens: every step is drawn as styled lines inside one card. */

use super::*;

impl Wizard {
    pub(super) fn draw(&self, f: &mut Frame) {
        let accent = self.accent();
        let area = f.area();
        let width = CARD_WIDTH.min(area.width);
        let inner = usize::from(width.saturating_sub(4)).max(1);
        let lines = self.lines(accent, inner, area.height >= TALL_TERM);
        let height = u16::try_from(lines.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2)
            .min(area.height);
        let card = Rect::new(
            area.x + area.width.saturating_sub(width) / 2,
            area.y + area.height.saturating_sub(height) / 2,
            width,
            height,
        );
        let left = Line::from(vec![
            Span::styled(" ♪ ", tint(accent)),
            Span::styled("drift ", bold(accent)),
        ]);
        let right = Line::from(Span::styled(" setup ", dim())).right_aligned();
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(tint(accent))
            .title(left)
            .title(right)
            .padding(Padding::horizontal(1));
        f.render_widget(Paragraph::new(lines).block(block), card);
    }

    pub(super) fn lines(&self, accent: Color, w: usize, tall: bool) -> Vec<Line<'static>> {
        let mut out = vec![self.progress(accent), Line::from("")];
        match self.step {
            Step::Welcome => self.welcome(&mut out, accent, w, tall),
            Step::Requirements => self.requirements(&mut out, accent, w),
            Step::LastfmAuth => self.auth_lines(&mut out, accent, w),
            Step::Review => self.review(&mut out, accent, w),
            step => {
                let (title, text) = copy(step);
                heading(&mut out, title, &text, w);
                if step.is_text() {
                    out.extend(self.field(accent, w));
                } else {
                    out.extend(self.options(accent));
                }
            }
        }
        if let Some(message) = &self.error {
            out.push(Line::from(""));
            for row in wrap(message, w) {
                out.push(Line::styled(row, tint(Color::Red)));
            }
        }
        out.push(Line::from(""));
        out.push(self.footer());
        out
    }

    pub(super) fn progress(&self, accent: Color) -> Line<'static> {
        let at = self.step.section();
        let mut spans = Vec::new();
        for i in 0..SECTIONS.len() {
            let style = if i <= at { tint(accent) } else { dim() };
            spans.push(Span::styled("━━━", style));
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled(format!(" {}", SECTIONS[at]), plain()));
        Line::from(spans)
    }

    pub(super) fn welcome(&self, out: &mut Vec<Line<'static>>, accent: Color, w: usize, tall: bool) {
        if tall {
            for row in DRIFT_ASCII {
                out.push(Line::styled(row, bold(accent)).alignment(Alignment::Center));
            }
            out.push(Line::from(""));
        }
        out.push(
            Line::styled("A YouTube Music player for your terminal.", strong())
                .alignment(Alignment::Center),
        );
        out.push(
            Line::styled("No account. No login. No browser.", dim()).alignment(Alignment::Center),
        );
        out.push(Line::from(""));
        for row in wrap(
            "Let's get you set up. Every question is optional and every default is fine.",
            w,
        ) {
            out.push(Line::styled(row, plain()));
        }
        out.push(Line::from(""));
        out.extend(self.options(accent));
    }

    pub(super) fn requirements(&self, out: &mut Vec<Line<'static>>, accent: Color, w: usize) {
        let (title, text) = copy(Step::Requirements);
        heading(out, title, &text, w);
        for (name, version) in &self.tools {
            let mut spans = Vec::new();
            match version {
                Some(v) => {
                    spans.push(Span::styled("✓ ", tint(Color::Green)));
                    spans.push(Span::styled(format!("{name:<8}"), strong()));
                    let shown: String = v.chars().take(w.saturating_sub(12)).collect();
                    spans.push(Span::styled(shown, dim()));
                }
                None => {
                    spans.push(Span::styled("✗ ", tint(Color::Red)));
                    spans.push(Span::styled(format!("{name:<8}"), strong()));
                    spans.push(Span::styled("not found", tint(Color::Red)));
                }
            }
            out.push(Line::from(spans));
        }
        let missing: Vec<&&'static str> = self
            .tools
            .iter()
            .filter(|(_, version)| version.is_none())
            .map(|(name, _)| name)
            .collect();
        if missing.is_empty() {
            out.push(Line::from(""));
            out.push(Line::styled(
                "Everything drift needs is installed.",
                plain(),
            ));
        } else {
            out.push(Line::from(""));
            out.push(Line::styled(
                "Install what's missing, then start drift again:",
                plain(),
            ));
            for name in missing {
                out.push(Line::from(vec![
                    Span::styled(format!("  {name:<8}"), strong()),
                    Span::styled(install_hint(name), tint(accent)),
                ]));
            }
        }
    }

    pub(super) fn auth_lines(&self, out: &mut Vec<Line<'static>>, accent: Color, w: usize) {
        if let Some(message) = self.busy {
            heading(out, "Last.fm", "", w);
            out.push(Line::from(vec![
                Span::styled("⠋ ", tint(accent)),
                Span::styled(message, plain()),
            ]));
            return;
        }
        match &self.auth {
            Auth::Idle => {}
            Auth::Waiting { ticket, note } => {
                heading(
                    out,
                    "Allow drift on Last.fm",
                    "Open this link, sign in and press Allow. Then come back here and press enter.",
                    w,
                );
                for row in wrap(ticket.url(), w) {
                    out.push(Line::styled(
                        row,
                        tint(accent).add_modifier(Modifier::UNDERLINED),
                    ));
                }
                if let Some(note) = note {
                    out.push(Line::from(""));
                    for row in wrap(note, w) {
                        out.push(Line::styled(row, tint(Color::Red)));
                    }
                }
            }
            Auth::Failed(message) => {
                heading(
                    out,
                    "Couldn't start the sign-in",
                    "Check your API key, shared secret and connection.",
                    w,
                );
                for row in wrap(message, w) {
                    out.push(Line::styled(row, tint(Color::Red)));
                }
            }
        }
    }

    pub(super) fn review(&self, out: &mut Vec<Line<'static>>, accent: Color, w: usize) {
        let (title, text) = copy(Step::Review);
        heading(out, title, &text, w);
        for (label, value) in self.summary(accent) {
            let mut spans = vec![Span::styled(format!("{label:<14}"), dim())];
            spans.extend(value);
            out.push(Line::from(spans));
        }
        if let Some(path) = config_path() {
            out.push(Line::from(""));
            for row in wrap(&format!("Saving to {}", path.display()), w) {
                out.push(Line::styled(row, dim()));
            }
        }
    }

    pub(super) fn summary(&self, accent: Color) -> Vec<(&'static str, Vec<Span<'static>>)> {
        let a = &self.answers;
        let (accent_name, accent_color) = ACCENTS[a.accent];
        let lastfm = match (a.lastfm, &a.lastfm_user) {
            (false, _) => "off".to_string(),
            (true, Some(user)) => format!("on, signed in as {user}"),
            (true, None) => "on, run drift --lastfm-login to sign in".to_string(),
        };
        let listenbrainz = if a.listenbrainz { "on" } else { "off" };
        let discord = if a.discord {
            format!("on, application {}", a.client_id)
        } else {
            "off".to_string()
        };
        let cookies = match BROWSERS[a.cookies].1 {
            "" => "off".to_string(),
            name => name.to_string(),
        };
        vec![
            (
                "Accent",
                vec![
                    Span::styled("● ", tint(accent_color)),
                    Span::styled(accent_name, strong()),
                ],
            ),
            (
                "Volume",
                vec![Span::styled(format!("{}%", a.volume), strong())],
            ),
            (
                "Session",
                vec![Span::styled(
                    if a.restore {
                        "restore queue and position"
                    } else {
                        "start fresh every time"
                    },
                    strong(),
                )],
            ),
            (
                "Playback",
                vec![Span::styled(
                    if a.download {
                        "download first"
                    } else {
                        "stream"
                    },
                    strong(),
                )],
            ),
            ("Downloads", vec![Span::styled(a.dir(), strong())]),
            ("Cookies", vec![Span::styled(cookies, strong())]),
            (
                "Last.fm",
                vec![Span::styled(
                    lastfm,
                    if a.lastfm_user.is_some() {
                        tint(Color::Green)
                    } else {
                        strong()
                    },
                )],
            ),
            (
                "ListenBrainz",
                vec![Span::styled(listenbrainz, strong())],
            ),
            ("Discord", vec![Span::styled(discord, tint(accent))]),
        ]
    }

    pub(super) fn options(&self, accent: Color) -> Vec<Line<'static>> {
        choices(self.step)
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let on = i == self.cursor;
                let mut spans = vec![Span::styled(if on { "› " } else { "  " }, bold(accent))];
                if let Some(color) = c.color {
                    spans.push(Span::styled("● ", tint(color)));
                }
                spans.push(Span::styled(
                    c.label,
                    if on { bold(accent) } else { plain() },
                ));
                if !c.hint.is_empty() {
                    spans.push(Span::styled(format!("  {}", c.hint), dim()));
                }
                Line::from(spans)
            })
            .collect()
    }

    pub(super) fn field(&self, accent: Color, w: usize) -> Vec<Line<'static>> {
        let masked = matches!(self.step, Step::LastfmSecret | Step::ListenbrainzToken);
        let avail = w.saturating_sub(2).max(1);
        let mut shown: Vec<char> = self
            .input
            .chars
            .iter()
            .map(|&c| if masked { '•' } else { c })
            .collect();
        shown.push(' ');
        let cursor = self.input.cursor;
        let start = (cursor + 1).saturating_sub(avail);
        let end = (start + avail).min(shown.len());
        let slice = |from: usize, to: usize| -> String { shown[from..to].iter().collect() };

        let mut spans = vec![
            Span::styled("› ", bold(accent)),
            Span::styled(slice(start, cursor), strong()),
            Span::styled(
                slice(cursor, cursor + 1),
                Style::new().add_modifier(Modifier::REVERSED),
            ),
            Span::styled(slice(cursor + 1, end), strong()),
        ];
        if self.input.chars.is_empty() {
            let hint: String = placeholder(self.step)
                .chars()
                .take(avail.saturating_sub(1))
                .collect();
            spans.push(Span::styled(hint, dim()));
        }
        vec![Line::from(spans), Line::styled("─".repeat(w), tint(accent))]
    }

    pub(super) fn footer(&self) -> Line<'static> {
        let keys: &[(&str, &str)] = match self.step {
            Step::Welcome => &[("j/k", "move"), ("enter", "select"), ("esc", "skip")],
            Step::Requirements => &[("enter", "continue"), ("esc", "back")],
            Step::Review => &[("enter", "save and start"), ("esc", "back")],
            Step::LastfmAuth => match self.auth {
                _ if self.busy.is_some() => &[],
                Auth::Waiting { .. } => &[
                    ("o", "open browser"),
                    ("enter", "I've allowed it"),
                    ("esc", "back"),
                ],
                Auth::Failed(_) => &[("enter", "retry"), ("esc", "back")],
                Auth::Idle => &[],
            },
            step if step.is_text() => &[("enter", "confirm"), ("esc", "back")],
            _ => &[("j/k", "move"), ("enter", "select"), ("esc", "back")],
        };
        let mut spans = Vec::new();
        for (key, action) in keys.iter().chain(&[("ctrl+c", "quit")]) {
            if !spans.is_empty() {
                spans.push(Span::styled(" · ", dim()));
            }
            spans.push(Span::styled(*key, plain()));
            spans.push(Span::styled(format!(" {action}"), dim()));
        }
        Line::from(spans)
    }
}

pub(super) fn heading(out: &mut Vec<Line<'static>>, title: &str, text: &str, w: usize) {
    out.push(Line::styled(title.to_string(), strong()));
    if !text.is_empty() {
        out.push(Line::from(""));
        for row in wrap(text, w) {
            out.push(Line::styled(row, plain()));
        }
    }
    out.push(Line::from(""));
}

pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut rest = word;
        while rest.chars().count() > width {
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            let cut = rest
                .char_indices()
                .nth(width)
                .map_or(rest.len(), |(i, _)| i);
            out.push(rest[..cut].to_string());
            rest = &rest[cut..];
        }
        let need = rest.chars().count() + usize::from(!line.is_empty());
        if line.chars().count() + need > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(rest);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

pub(super) fn tint(color: Color) -> Style {
    Style::new().fg(color)
}

pub(super) fn bold(color: Color) -> Style {
    Style::new().fg(color).add_modifier(Modifier::BOLD)
}

pub(super) fn strong() -> Style {
    bold(Color::White)
}

pub(super) fn plain() -> Style {
    tint(Color::Gray)
}

pub(super) fn dim() -> Style {
    tint(Color::DarkGray)
}
