use std::collections::HashSet;

use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Cell, Clear, Paragraph, Row, Table, TableState, Wrap};
use ratatui::Frame;

use crate::app::{
    App, Level, LyricsState, MenuAction, Mode, PlayState, SearchKind, SixelImage, View, NO_KEY,
};
use crate::media::lyrics::Lyrics;
use crate::data::model::{fmt_time, Track};
use crate::data::store::LIKED_SONGS;
use ratatui_image::picker::ProtocolType;
use ratatui_image::{Resize, StatefulImage};

mod cover;
mod help;
mod lists;
mod lyrics;
mod now_playing;
mod overlays;
mod panels;
#[cfg(test)]
mod tests;

pub use help::help_page_count;
use cover::*;
use help::*;
use lists::*;
use lyrics::*;
use now_playing::*;
use overlays::*;
use panels::*;

/* The five ways lyrics get drawn: the side panel, centered fullscreen, the
left-aligned column next to the cover art, the small centered window under
the cover in the stage view, and the small left-aligned window in the card. */
#[derive(Clone, Copy, PartialEq, Eq)]
enum LyricsLayout {
    Panel,
    Full,
    Cover,
    Stage,
    Card,
    Side,
}

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/* Cursor row: accent-colored bold text plus a bar, no filled background. */
const CURSOR: &str = "▎";
const HEART: &str = "♥";
const LYRIC_HIGHLIGHT_BG: Color = Color::Rgb(30, 30, 30);

fn selected_style(accent: Color) -> Style {
    Style::new().fg(accent).add_modifier(Modifier::BOLD)
}

/* Swap the leading space of a menu line for the cursor bar. */
fn cursor_text(text: &str) -> String {
    match text.strip_prefix(' ') {
        Some(rest) => format!("{CURSOR}{rest}"),
        None => text.to_string(),
    }
}

fn liked_style() -> Style {
    Style::new().fg(Color::Red)
}

fn header_style() -> Style {
    Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)
}

fn dim() -> Style {
    Style::new().fg(Color::DarkGray)
}

pub fn draw(f: &mut Frame, app: &mut App) {
    app.sixel = None;
    let area = f.area();
    if app.panel_layout() {
        if app.layout == 3 {
            draw_dock(f, app, area);
        } else {
            draw_panels(f, app, area);
        }
        draw_overlays(f, app, area);
        return;
    }
    let artwork_mode = app.mode.shows_cover();
    let [top, body, playing] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(4),
    ])
    .areas(area);

    if app.mode.is_lyrics() {
        draw_lyrics_header(f, app, top);
        if artwork_mode {
            let artwork = Rect::new(
                body.x,
                body.y,
                body.width,
                area.bottom().saturating_sub(body.y),
            );
            match app.mode {
                Mode::LyricsStage => draw_lyrics_stage(f, app, artwork),
                Mode::LyricsCard => draw_lyrics_card(f, app, artwork),
                _ => draw_lyrics_artwork(f, app, artwork),
            }
        } else {
            draw_lyrics(f, app, body, LyricsLayout::Full);
        }
    } else {
        draw_tabs(f, app, top);
        let list = if app.lyrics_panel && body.width >= 70 {
            let [list, side] = Layout::horizontal([
                Constraint::Min(40),
                Constraint::Percentage(u16::from(app.ui.lyrics_width)),
            ])
            .areas(body);
            draw_lyrics(f, app, side, LyricsLayout::Panel);
            list
        } else if body.width >= 100
            && app.queue_sidebar
            && matches!(
                app.view,
                View::Results | View::RecentlyPlayed | View::MostPlayed
            )
        {
            let [list, side] =
                Layout::horizontal([Constraint::Min(50), Constraint::Length(32)]).areas(body);
            draw_queue_sidebar(f, app, side);
            list
        } else {
            body
        };
        match app.view {
            View::Results => draw_tracks(f, app, list, View::Results),
            View::Queue => draw_tracks(f, app, list, View::Queue),
            View::Playlists => draw_playlists(f, app, list),
            View::RecentlyPlayed => draw_history(f, app, list, false),
            View::MostPlayed => draw_history(f, app, list, true),
        }
    }
    if !artwork_mode {
        draw_now_playing(f, app, playing);
    }
    draw_overlays(f, app, area);
    if !artwork_mode {
        draw_toast(f, app, body);
    }
}

fn draw_overlays(f: &mut Frame, app: &mut App, area: Rect) {
    if app.mode == Mode::Command {
        draw_palette(f, app, area);
    }
    if app.mode == Mode::ConfirmDelete {
        draw_confirm(f, app, area);
    }
    if app.mode == Mode::Menu {
        draw_menu(f, app, area);
    }
    if app.mode == Mode::Help {
        draw_help(f, app, area);
    }
    if app.mode == Mode::ArtistPick {
        draw_artist_picker(f, app, area);
    }
    if app.mode == Mode::CollectionPick {
        draw_collection_picker(f, app, area);
    }
    if app.mode == Mode::Info {
        draw_info(f, app, area);
    }
}

/* Border type for the list blocks: the `[ui] border` setting in layouts 2
and 3, plain in layout 1. */
fn list_border(app: &App) -> BorderType {
    if app.panel_layout() {
        border_type(app)
    } else {
        BorderType::Plain
    }
}

fn border_type(app: &App) -> BorderType {
    use crate::config::Border;
    match app.ui.border {
        Border::Plain => BorderType::Plain,
        Border::Rounded => BorderType::Rounded,
        Border::Double => BorderType::Double,
        Border::Thick => BorderType::Thick,
    }
}

fn panel_block(app: &App) -> Block<'static> {
    Block::bordered()
        .border_type(border_type(app))
        .border_style(dim())
}

/* The list for whichever tab is open. */
fn draw_view(f: &mut Frame, app: &mut App, area: Rect) {
    match app.view {
        View::Results => draw_tracks(f, app, area, View::Results),
        View::Queue => draw_tracks(f, app, area, View::Queue),
        View::Playlists => draw_playlists(f, app, area),
        View::RecentlyPlayed => draw_history(f, app, area, false),
        View::MostPlayed => draw_history(f, app, area, true),
    }
}
