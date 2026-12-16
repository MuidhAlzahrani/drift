use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{
    Activity, ActivityType, Assets, Button, StatusDisplayType, Timestamps,
};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

use crate::app::PlayState;
use crate::config;
use crate::data::model::Track;

const RETRY: Duration = Duration::from_secs(5);
/// Quiet period before sending, so seeking or skipping doesn't flood Discord
const SETTLE: Duration = Duration::from_millis(750);
const DRIFT_TOLERANCE_MS: u64 = 2500;

/// Discord rejects activity text outside this range (in characters)
const FIELD_MIN_LEN: usize = 2;
const FIELD_MAX_LEN: usize = 128;
/// Discord limits button labels to 32 characters
const BUTTON_MAX_LEN: usize = 32;

enum Msg {
    Show(Presence),
    Clear,
}

struct Presence {
    details: Option<String>,
    state: Option<String>,
    large_text: Option<String>,
    cover: Option<String>,
    button: Option<(String, String)>,
    status_display: StatusDisplayType,
    start: i64,
    end: Option<i64>,
    progress: bool,
}

struct Shown {
    track_id: String,
    start: i64,
}

pub struct Discord {
    cfg: config::Discord,
    tx: Sender<Msg>,
    shown: Option<Shown>,
}

impl Discord {
    pub fn new(cfg: &config::Discord) -> Option<Discord> {
        let id = cfg.client_id.trim();
        if id.is_empty() {
            return None;
        }
        let id = id.to_string();
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("discord".into())
            .spawn(move || run(&id, rx))
            .ok()?;
        Some(Discord {
            cfg: cfg.clone(),
            tx,
            shown: None,
        })
    }

    /// Shows the track while it plays and clears the presence when playback
    /// is paused or stopped
    pub fn update(&mut self, track: Option<&Track>, state: PlayState, position: f64) {
        let playing = !matches!(state, PlayState::Stopped | PlayState::Paused);
        // local files have no cover or page to link to
        let track = track.filter(|t| !crate::media::local::is_local_id(&t.id));
        let Some(track) = track.filter(|_| playing) else {
            if self.shown.take().is_some() {
                let _ = self.tx.send(Msg::Clear);
            }
            return;
        };

        let position = if position.is_finite() {
            position.max(0.0)
        } else {
            0.0
        };
        let start = now_ms() - (position * 1000.0) as i64;

        if let Some(shown) = &self.shown {
            let on_time = start.abs_diff(shown.start) < DRIFT_TOLERANCE_MS;
            if shown.track_id == track.id && on_time {
                return;
            }
        }

        self.shown = Some(Shown {
            track_id: track.id.clone(),
            start,
        });
        let end = track.duration.map(|d| start + i64::from(d) * 1000);
        let _ = self
            .tx
            .send(Msg::Show(build_presence(&self.cfg, track, start, end)));
    }
}

fn build_presence(cfg: &config::Discord, track: &Track, start: i64, end: Option<i64>) -> Presence {
    let text = |template: &str| {
        let out = render(template, track);
        let out = out.trim();
        (!out.is_empty()).then(|| out.to_string())
    };
    let button = text(&cfg.button_label)
        .zip(text(&cfg.button_url))
        .map(|(label, url)| (label.chars().take(BUTTON_MAX_LEN).collect(), url));
    let status_display = match cfg.status_display.trim().to_ascii_lowercase().as_str() {
        "name" => StatusDisplayType::Name,
        "state" => StatusDisplayType::State,
        _ => StatusDisplayType::Details,
    };
    Presence {
        details: text(&cfg.details),
        state: text(&cfg.state),
        large_text: text(&cfg.large_text),
        cover: cfg.show_cover.then(|| cover_url(&track.id)),
        button,
        status_display,
        start,
        end,
        progress: cfg.show_progress,
    }
}

/// Fills {title}, {artist}, {artists}, {album}, {duration}, {id} and {url}.
/// Unknown placeholders are kept as written.
fn render(template: &str, track: &Track) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let value = after.find('}').and_then(|close| {
            let v = match &after[..close] {
                "title" => track.title.clone(),
                "artist" => track.artist.clone(),
                "artists" => track.artist_names().join(", "),
                "album" => track.album.clone().unwrap_or_default(),
                "duration" => track.duration.map(format_duration).unwrap_or_default(),
                "id" => track.id.clone(),
                "url" => track.url(),
                _ => return None,
            };
            Some((v, close))
        });
        match value {
            Some((v, close)) => {
                out.push_str(&v);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn format_duration(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn cover_url(video_id: &str) -> String {
    format!("https://i.ytimg.com/vi/{video_id}/mqdefault.jpg")
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn run(client_id: &str, rx: mpsc::Receiver<Msg>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut pending: Option<Msg> = None;
    loop {
        match rx.recv_timeout(RETRY) {
            Ok(msg) => {
                pending = Some(msg);
                while let Ok(msg) = rx.recv_timeout(SETTLE) {
                    pending = Some(msg);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let Some(msg) = pending.take() else { continue };

        if client.is_none() {
            if matches!(msg, Msg::Clear) {
                continue;
            }
            let mut c = DiscordIpcClient::new(client_id);
            if c.connect().is_ok() {
                client = Some(c);
            }
        }
        let sent = client.as_mut().is_some_and(|c| send(c, &msg));
        if !sent {
            client = None;
            if matches!(msg, Msg::Show(_)) {
                pending = Some(msg);
            }
        }
    }
    if let Some(mut c) = client {
        let _ = c.clear_activity();
        let _ = c.close();
    }
}

fn send(client: &mut DiscordIpcClient, msg: &Msg) -> bool {
    let p = match msg {
        Msg::Clear => return client.clear_activity().is_ok(),
        Msg::Show(p) => p,
    };

    let mut assets = Assets::new();
    if let Some(cover) = &p.cover {
        assets = assets.large_image(cover);
    }
    let large_text = p.large_text.as_deref().map(fit_field);
    if let Some(text) = &large_text {
        assets = assets.large_text(text);
    }

    let details = p.details.as_deref().map(fit_field);
    let state = p.state.as_deref().map(fit_field);

    let mut activity = Activity::new()
        .activity_type(ActivityType::Listening)
        .status_display_type(p.status_display.clone())
        .assets(assets);
    if let Some(d) = &details {
        activity = activity.details(d);
    }
    if let Some(s) = &state {
        activity = activity.state(s);
    }
    if p.progress {
        let mut timestamps = Timestamps::new().start(p.start);
        if let Some(end) = p.end {
            timestamps = timestamps.end(end);
        }
        activity = activity.timestamps(timestamps);
    }
    if let Some((label, url)) = &p.button {
        activity = activity.buttons(vec![Button::new(label, url)]);
    }
    client.set_activity(activity).is_ok()
}

fn fit_field(text: &str) -> String {
    let len = text.chars().count();
    if len > FIELD_MAX_LEN {
        let mut fitted: String = text.chars().take(FIELD_MAX_LEN - 1).collect();
        fitted.push('…');
        return fitted;
    }
    let mut fitted = text.to_string();
    fitted.extend(std::iter::repeat_n(
        '\u{2800}',
        FIELD_MIN_LEN.saturating_sub(len),
    ));
    fitted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_padded_to_minimum() {
        assert_eq!(fit_field("A").chars().count(), FIELD_MIN_LEN);
        assert_eq!(fit_field("").chars().count(), FIELD_MIN_LEN);
    }

    #[test]
    fn normal_text_is_unchanged() {
        assert_eq!(fit_field("Intro"), "Intro");
    }

    #[test]
    fn long_text_is_truncated_with_ellipsis() {
        let fitted = fit_field(&"x".repeat(300));
        assert_eq!(fitted.chars().count(), FIELD_MAX_LEN);
        assert!(fitted.ends_with('…'));
    }

    #[test]
    fn truncation_respects_multibyte_characters() {
        let fitted = fit_field(&"é".repeat(200));
        assert_eq!(fitted.chars().count(), FIELD_MAX_LEN);
    }

    fn track() -> Track {
        Track {
            id: "abc".into(),
            title: "Song".into(),
            artist: "A & B".into(),
            artists: vec!["A".into(), "B".into()],
            album: None,
            duration: Some(185),
        }
    }

    #[test]
    fn placeholders_are_filled() {
        assert_eq!(
            render("{title} by {artists} [{duration}]", &track()),
            "Song by A, B [3:05]"
        );
    }

    #[test]
    fn unknown_and_unclosed_placeholders_stay() {
        assert_eq!(render("{nope} {title", &track()), "{nope} {title");
    }

    #[test]
    fn missing_album_renders_empty() {
        assert_eq!(render("{album}", &track()), "");
    }
}
