/* Cover art, track text and progress bar, shared by the fullscreen views. */

use super::*;

/* Average color of one cell in a gw x gh grid laid over the image. */
pub(super) fn sample_color(img: &image::RgbImage, gx: u32, gy: u32, gw: u32, gh: u32) -> Color {
    let (w, h) = img.dimensions();
    let x0 = (gx * w / gw).min(w - 1);
    let x1 = ((gx + 1) * w / gw).clamp(x0 + 1, w);
    let y0 = (gy * h / gh).min(h - 1);
    let y1 = ((gy + 1) * h / gh).clamp(y0 + 1, h);
    let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let [pr, pg, pb] = img.get_pixel(x, y).0;
            r += u32::from(pr);
            g += u32::from(pg);
            b += u32::from(pb);
            n += 1;
        }
    }
    let n = n.max(1);
    Color::Rgb((r / n) as u8, (g / n) as u8, (b / n) as u8)
}

pub(super) fn rgb_distance(a: Color, b: Color) -> i32 {
    let (Color::Rgb(ar, ag, ab), Color::Rgb(br, bg, bb)) = (a, b) else {
        return 0;
    };
    let (dr, dg, db) = (
        i32::from(ar) - i32::from(br),
        i32::from(ag) - i32::from(bg),
        i32::from(ab) - i32::from(bb),
    );
    dr * dr + dg * dg + db * db
}

/// Glyph for a 2x2 cell, indexed by which quadrants show the foreground
/// color: bit 0 top-left, bit 1 top-right, bit 2 bottom-left, bit 3 bottom-right.
pub(super) const QUADRANTS: [&str; 16] = [
    " ", "▘", "▝", "▀", "▖", "▌", "▞", "▛", "▗", "▚", "▐", "▜", "▄", "▙", "▟", "█",
];

/* Turns the four pixels of one cell (top-left, top-right, bottom-left,
bottom-right) into a quadrant block glyph. The two most different pixels
become the foreground and background colors, and each quadrant shows
whichever of the two it is closer to. */
pub(super) fn quadrant_cell(px: [Color; 4]) -> (&'static str, Color, Option<Color>) {
    let (mut fg, mut bg, mut best) = (0usize, 1usize, -1);
    for a in 0..4 {
        for b in a + 1..4 {
            let d = rgb_distance(px[a], px[b]);
            if d > best {
                best = d;
                fg = a;
                bg = b;
            }
        }
    }
    if best == 0 {
        // all four pixels are the same color
        return ("█", px[0], None);
    }
    // the lighter of the two is always the foreground, so the glyph does not
    // depend on which pixel of the pair came first
    let brightness = |c: Color| match c {
        Color::Rgb(r, g, b) => u32::from(r) + u32::from(g) + u32::from(b),
        _ => 0,
    };
    if brightness(px[bg]) > brightness(px[fg]) {
        std::mem::swap(&mut fg, &mut bg);
    }
    let mut mask = 0u8;
    for (i, &p) in px.iter().enumerate() {
        if rgb_distance(p, px[fg]) <= rgb_distance(p, px[bg]) {
            mask |= 1 << i;
        }
    }
    (QUADRANTS[usize::from(mask)], px[fg], Some(px[bg]))
}

/* Fallback for terminals with no image protocol. Every cell shows a 2x2
grid of pixels using Unicode quadrant blocks: twice the resolution of
half blocks in both directions, so the cover looks much sharper. */
pub(super) fn draw_cover_blocks(f: &mut Frame, img: &image::RgbImage, area: Rect) {
    if area.is_empty() || img.width() == 0 || img.height() == 0 {
        return;
    }
    // cells are about twice as tall as wide, so square = 2 columns per row
    let cols = area.width.min(area.height.saturating_mul(2));
    let rows = cols / 2;
    if rows == 0 {
        return;
    }
    let x0 = area.x + (area.width - cols) / 2;
    let y0 = area.y + (area.height - rows) / 2;
    // two pixels per cell on each axis
    let (gw, gh) = (u32::from(cols) * 2, u32::from(rows) * 2);
    let buf = f.buffer_mut();
    for cy in 0..rows {
        for cx in 0..cols {
            let bx = u32::from(cx) * 2;
            let by = u32::from(cy) * 2;
            let px = [
                sample_color(img, bx, by, gw, gh),
                sample_color(img, bx + 1, by, gw, gh),
                sample_color(img, bx, by + 1, gw, gh),
                sample_color(img, bx + 1, by + 1, gw, gh),
            ];
            let (glyph, fg, bg) = quadrant_cell(px);
            let cell = &mut buf[(x0 + cx, y0 + cy)];
            cell.set_symbol(glyph).set_fg(fg);
            cell.set_bg(bg.unwrap_or(Color::Reset));
        }
    }
}

/* On-screen width of `text` in terminal cells (CJK and emoji take two). */
pub(super) fn cell_width(text: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(text)
}

/* Cut text down to `max` cells and add an ellipsis if anything got lost. */
pub(super) fn truncate_cells(text: &str, max: usize) -> String {
    if cell_width(text) <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    // leave one cell for the ellipsis
    let budget = max - 1;
    let mut used = 0;
    let mut out = String::new();
    for c in text.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > budget {
            break;
        }
        used += w;
        out.push(c);
    }
    out.push('…');
    out
}

/* Thin progress bar with a little knob at the current spot. */
pub(super) fn thin_bar(width: usize, ratio: f64, accent: Color) -> Line<'static> {
    let width = width.max(1);
    let ratio = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let head = ((ratio * width as f64) as usize).min(width - 1);
    let spans: Vec<Span<'static>> = (0..width)
        .map(|i| {
            if i < head {
                Span::styled("━", Style::new().fg(accent))
            } else if i == head {
                Span::styled("●", Style::new().fg(Color::White).bold())
            } else {
                Span::styled("─", dim())
            }
        })
        .collect();
    Line::from(spans)
}

pub(super) fn detach_sixel(f: &mut Frame, area: Rect) -> Option<SixelImage> {
    let buf = f.buffer_mut();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            if cell.symbol().contains('\x1b') {
                let data = cell.symbol().to_owned();
                cell.set_symbol(" ");
                cell.set_diff_option(ratatui::buffer::CellDiffOption::Skip);
                return Some(SixelImage { x, y, data });
            }
        }
    }
    None
}

/* Draws the cover into `art`. If there's nothing to show yet, prints a short
message across the whole `column` instead, so it doesn't wrap in the
narrow art box. */
pub(super) fn draw_cover_art(f: &mut Frame, app: &mut App, track_id: &str, art: Rect, column: Rect) {
    // a cover only counts if it belongs to the song playing right now
    let fresh = app.cover_id.as_deref() == Some(track_id);
    if let Some(cover) = app.cover.as_mut().filter(|_| fresh) {
        if art.is_empty() {
            return;
        }
        let fit = cover.size_for(Resize::Fit(None), art.into());
        // the fitted image can be smaller than the box, so center it
        let image_area = Rect::new(
            art.x + art.width.saturating_sub(fit.width) / 2,
            art.y + art.height.saturating_sub(fit.height) / 2,
            fit.width.min(art.width),
            fit.height.min(art.height),
        );
        f.render_stateful_widget(StatefulImage::default(), image_area, cover);
        let is_sixel = app
            .image_picker
            .as_ref()
            .is_some_and(|picker| picker.protocol_type() == ProtocolType::Sixel);
        if is_sixel {
            app.sixel = detach_sixel(f, image_area);
        }
        return;
    }
    if let Some(thumb) = app.cover_thumb.as_ref().filter(|_| fresh) {
        draw_cover_blocks(f, thumb, art);
        return;
    }
    if art.is_empty() {
        return;
    }
    let message = if app.cover_loading || !fresh {
        "Loading cover…"
    } else {
        "Cover art unavailable"
    };
    f.render_widget(
        Paragraph::new(message)
            .style(dim())
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        Rect::new(column.x, art.y, column.width, art.height),
    );
}

/* Title (with the heart and menu glyphs on the right) and "artist — album". */
pub(super) fn draw_track_text(f: &mut Frame, track: &Track, liked: bool, title_row: Rect, artist_row: Rect) {
    // skip the glyphs when there's barely any room
    let side = if title_row.width >= 16 { 6 } else { 0 };
    let [title_area, side_area] =
        Layout::horizontal([Constraint::Min(1), Constraint::Length(side)]).areas(title_row);
    f.render_widget(
        Paragraph::new(Line::styled(
            truncate_cells(&track.title, title_area.width as usize),
            Style::new().fg(Color::White).bold(),
        )),
        title_area,
    );
    if side > 0 {
        let heart = if liked {
            Span::styled(HEART, liked_style())
        } else {
            Span::styled("♡", Style::new().fg(Color::Gray))
        };
        f.render_widget(
            Paragraph::new(Line::from(vec![
                heart,
                Span::styled("  ···", Style::new().fg(Color::Gray)),
            ]))
            .alignment(Alignment::Right),
            side_area,
        );
    }

    let mut by_line = track.artist_names().join(", ");
    if let Some(album) = track.album.as_deref().filter(|a| !a.is_empty()) {
        by_line.push_str(" — ");
        by_line.push_str(album);
    }
    f.render_widget(
        Paragraph::new(Line::styled(
            truncate_cells(&by_line, artist_row.width as usize),
            dim(),
        )),
        artist_row,
    );
}

pub(super) fn track_duration(app: &App, track: &Track) -> f64 {
    if app.duration.is_finite() && app.duration > 0.0 {
        app.duration
    } else {
        track.duration.map_or(0.0, f64::from)
    }
}

/* Progress bar, with elapsed time on the left and time left on the right. */
pub(super) fn draw_progress(f: &mut Frame, app: &App, track: &Track, bar_row: Rect, time_row: Rect) {
    // the player doesn't always know the length yet, fall back to the track's
    let duration = track_duration(app, track);
    let position = app.position.max(0.0);
    let ratio = if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    f.render_widget(
        Paragraph::new(thin_bar(bar_row.width as usize, ratio, app.accent)),
        bar_row,
    );

    let remaining = if duration > 0.0 {
        format!("-{}", fmt_time((duration - position).max(0.0)))
    } else {
        "--:--".to_string()
    };
    let [elapsed_area, _, remaining_area] = Layout::horizontal([
        Constraint::Length(8),
        Constraint::Min(0),
        Constraint::Length(8),
    ])
    .areas(time_row);
    f.render_widget(
        Paragraph::new(fmt_time(position)).style(dim()),
        elapsed_area,
    );
    f.render_widget(
        Paragraph::new(remaining)
            .style(dim())
            .alignment(Alignment::Right),
        remaining_area,
    );
}

/* Left column of the cover view. Everything is stacked and centered
vertically: cover, gap, title, artist, progress bar, times. */
pub(super) fn draw_cover_track(f: &mut Frame, app: &mut App, area: Rect) {
    if area.is_empty() {
        return;
    }
    let Some(track) = app
        .now_track()
        .filter(|_| app.play_state != PlayState::Stopped)
        .cloned()
    else {
        f.render_widget(Paragraph::new("Nothing playing").style(dim()), area);
        return;
    };

    // gap under the cover + title + artist + progress + times
    const INFO_ROWS: u16 = 5;
    // Cells are about twice as tall as wide, so a square cover can't be
    // taller than width / 2. Take 3/4 of that so it doesn't hog the column,
    // and drop the cover completely when the terminal is really short.
    let max_art = area.height.saturating_sub(INFO_ROWS).min(area.width / 2);
    let art_h = if max_art >= 4 { max_art * 3 / 4 } else { 0 };
    let used = if art_h > 0 {
        art_h + INFO_ROWS
    } else {
        INFO_ROWS - 1
    };
    let total = used.min(area.height);
    // the text below lines up with the cover's edges
    let stack_w = if art_h > 0 {
        (art_h * 2).min(area.width)
    } else {
        area.width
    };
    let stack = Rect::new(
        area.x + (area.width - stack_w) / 2,
        area.y + (area.height - total) / 2,
        stack_w,
        total,
    );
    let gap = u16::from(art_h > 0);
    let [art, _, title_row, artist_row, bar_row, time_row] = Layout::vertical([
        Constraint::Length(art_h),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(stack);

    let liked = app.store.is_liked(&track.id);
    draw_cover_art(f, app, &track.id, art, area);
    draw_track_text(f, &track, liked, title_row, artist_row);
    draw_progress(f, app, &track, bar_row, time_row);
}
