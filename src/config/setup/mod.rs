use std::fs;
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{anyhow, Result};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding, Paragraph};
use ratatui::{DefaultTerminal, Frame};

use crate::config::{Artist, Audio, Config, Discord, Lastfm, Listenbrainz, Playback, Ui};
use crate::integrations::lastfm::{self, LoginTicket};
use crate::data::store::{write_atomic, Store};
use crate::sys;

mod view;
mod wizard;
#[cfg(test)]
mod tests;


const DEFAULT_VOLUME: u8 = 80;
const DEFAULT_DIR: &str = "~/Music/drift";
const CARD_WIDTH: u16 = 72;
const TALL_TERM: u16 = 26;
const LASTFM_SIGNUP: &str = "https://www.last.fm/api/account/create";
const LISTENBRAINZ_SETTINGS: &str = "https://listenbrainz.org/settings/";
const DISCORD_APPLICATIONS_DEV: &str = "https://discord.com/developers/applications";

const DRIFT_ASCII: [&str; 5] = [
    r"     _      _  __ _   ",
    r"  __| |_ __(_)/ _| |_ ",
    r" / _` | '__| | |_| __|",
    r"| (_| | |  | |  _| |_ ",
    r" \__,_|_|  |_|_|  \__|",
];

const ACCENTS: [(&str, Color); 8] = [
    ("Cyan", Color::Cyan),
    ("Light blue", Color::LightBlue),
    ("Magenta", Color::Magenta),
    ("Light magenta", Color::LightMagenta),
    ("Red", Color::Red),
    ("Yellow", Color::Yellow),
    ("Green", Color::Green),
    ("White", Color::White),
];

const BROWSERS: [(&str, &str); 6] = [
    ("No, not needed", ""),
    ("Firefox", "firefox"),
    ("Chrome", "chrome"),
    ("Chromium", "chromium"),
    ("Brave", "brave"),
    ("Edge", "edge"),
];

const SECTIONS: [&str; 8] = [
    "Welcome",
    "Requirements",
    "Appearance",
    "Playback",
    "Audio",
    "Scrobbling",
    "Discord",
    "Review",
];

pub enum Outcome {
    Done,
    Skipped,
    Quit,
}

fn config_path() -> Option<PathBuf> {
    Store::dir().ok().map(|dir| dir.join("config.toml"))
}

fn forced() -> bool {
    cfg!(debug_assertions) && std::env::var("FIRST_RUN").is_ok_and(|v| v == "1")
}

pub fn needed() -> bool {
    if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return false;
    }
    if forced() {
        return true;
    }
    config_path().is_some_and(|path| !path.exists())
}

pub fn run(tools: &[(&'static str, Option<String>)]) -> Result<Outcome> {
    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(e) => {
            // try_init may have enabled raw mode before failing.
            ratatui::restore();
            return Err(e.into());
        }
    };
    let result = event_loop(&mut terminal, &mut Wizard::new(tools));
    ratatui::restore();
    // Skip means "use the defaults": write them so the wizard doesn't return every launch.
    if matches!(result, Ok(Outcome::Skipped)) && config_path().is_some_and(|p| !p.exists()) {
        save(&Answers::default())?;
    }
    result
}

fn event_loop(terminal: &mut DefaultTerminal, wizard: &mut Wizard) -> Result<Outcome> {
    loop {
        terminal.draw(|f| wizard.draw(f))?;
        if let Some(task) = wizard.pending.take() {
            wizard.run_task(task);
            while event::poll(Duration::ZERO)? {
                event::read()?;
            }
            continue;
        }
        if let Event::Key(key) = event::read()? {
            if let Some(outcome) = wizard.on_key(key) {
                return Ok(outcome);
            }
        }
    }
}

fn save(answers: &Answers) -> Result<PathBuf> {
    let path = config_path().ok_or_else(|| anyhow!("Cannot demertine config directory"))?;
    if path.exists() {
        let _ = fs::copy(&path, path.with_extension("toml.bak"));
    }
    write_atomic(&path, &answers.render())?;
    Ok(path)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Requirements,
    Accent,
    Volume,
    Session,
    AudioMode,
    DownloadDir,
    Cookies,
    Scrobbler,
    LastfmKey,
    LastfmSecret,
    LastfmLogin,
    LastfmAuth,
    ListenbrainzToken,
    Discord,
    DiscordId,
    Review,
}

impl Step {
    fn section(self) -> usize {
        match self {
            Step::Welcome => 0,
            Step::Requirements => 1,
            Step::Accent => 2,
            Step::Volume | Step::Session => 3,
            Step::AudioMode | Step::DownloadDir | Step::Cookies => 4,
            Step::Scrobbler
            | Step::LastfmKey
            | Step::LastfmSecret
            | Step::LastfmLogin
            | Step::LastfmAuth
            | Step::ListenbrainzToken => 5,
            Step::Discord | Step::DiscordId => 6,
            Step::Review => 7,
        }
    }

    fn is_text(self) -> bool {
        matches!(
            self,
            Step::Volume
                | Step::DownloadDir
                | Step::LastfmKey
                | Step::LastfmSecret
                | Step::ListenbrainzToken
                | Step::DiscordId
        )
    }
}

struct Choice {
    label: &'static str,
    hint: &'static str,
    color: Option<Color>,
}

fn choice(label: &'static str, hint: &'static str) -> Choice {
    Choice {
        label,
        hint,
        color: None,
    }
}

fn choices(step: Step) -> Vec<Choice> {
    match step {
        Step::Welcome => vec![
            choice("Start setup", "about a minute"),
            choice("Skip", "use the defaults, edit config.toml later"),
        ],
        Step::Accent => ACCENTS
            .iter()
            .map(|&(label, color)| Choice {
                label,
                hint: "",
                color: Some(color),
            })
            .collect(),
        Step::Session => vec![
            choice("Yes", "bring back your queue and position"),
            choice("No", "start empty every time"),
        ],
        Step::AudioMode => vec![
            choice("Stream", "starts instantly, even for hour-long tracks"),
            choice("Download first", "cache each song, prefetch the next"),
        ],
        Step::Cookies => BROWSERS
            .iter()
            .enumerate()
            .map(|(i, &(label, _))| Choice {
                label,
                hint: if i == 0 {
                    "only if YouTube blocks playback"
                } else {
                    ""
                },
                color: None,
            })
            .collect(),
        Step::Scrobbler => vec![
            choice("None", "you can turn it on later in config.toml"),
            choice("Last.fm", "needs a paid API key"),
            choice("ListenBrainz", "needs a user token"),
            choice("Both", "scrobble to Last.fm and ListenBrainz"),
        ],
        Step::LastfmLogin => vec![
            choice("Sign in now", "opens Last.fm in your browser"),
            choice("Later", "run drift --lastfm-login when ready"),
        ],
        Step::Discord => vec![
            choice("Yes", "show what you're playing in your status"),
            choice("No", "you can turn it on later in config.toml"),
        ],
        _ => Vec::new(),
    }
}

fn copy(step: Step) -> (&'static str, String) {
    match step {
        Step::Welcome => ("", String::new()),
        Step::Requirements => (
            "Requirements",
            "drift plays audio with mpv and fetches streams with yt-dlp.".into(),
        ),
        Step::Accent => (
            "Pick an accent color",
            "Used for borders, the cursor and highlights. Move the cursor to preview it right here."
                .into(),
        ),
        Step::Volume => (
            "Starting volume",
            "A number from 0 to 100. Press enter to keep the default.".into(),
        ),
        Step::Session => (
            "Restore your session?",
            "Pick up your queue and position the next time you start drift.".into(),
        ),
        Step::AudioMode => (
            "How should songs play?",
            "Streaming is the default and works well for almost everyone.".into(),
        ),
        Step::DownloadDir => (
            "Where should downloads go?",
            "Songs you save with D, gd and gD land here. ~ is your home folder. Press enter to keep the default."
                .into(),
        ),
        Step::Cookies => (
            "Use your browser's cookies?",
            "If YouTube ever says \"Sign in to confirm you're not a bot\", drift can borrow your browser's login. Skip this unless that happens."
                .into(),
        ),
        Step::Scrobbler => (
            "Scrobble your plays?",
            "Send what you play to Last.fm, ListenBrainz or both.".into(),
        ),
        Step::LastfmKey => (
            "Last.fm API key",
            format!("Create an API account at {LASTFM_SIGNUP} (any name works, leave the callback URL empty), then paste its API key here."),
        ),
        Step::LastfmSecret => (
            "Last.fm shared secret",
            "Paste the shared secret from the same page. It is stored in config.toml, so keep that file private."
                .into(),
        ),
        Step::LastfmLogin => (
            "Sign in to Last.fm",
            "drift needs your permission once. Your password is never seen by drift.".into(),
        ),
        Step::LastfmAuth => ("", String::new()),
        Step::ListenbrainzToken => (
            "ListenBrainz user token",
            format!("Copy your user token from {LISTENBRAINZ_SETTINGS} and paste it here. It is stored in config.toml, so keep that file private."),
        ),
        Step::Discord => (
            "Discord rich presence?",
            "Show the song you're playing, with cover art and a progress bar, in your Discord status."
                .into(),
        ),
        Step::DiscordId => (
            "Discord Application ID",
            format!("Create an application at {DISCORD_APPLICATIONS_DEV}. Its name is shown after \"Listening to\". Copy its Application ID and paste it here."),
        ),
        Step::Review => (
            "Ready to go",
            "This is what'll be saved. Everything can be changed later in config.toml!".into(),
        ),
    }
}

fn placeholder(step: Step) -> &'static str {
    match step {
        Step::Volume => "80",
        Step::DownloadDir => DEFAULT_DIR,
        Step::LastfmKey => "paste your API key",
        Step::LastfmSecret => "paste your shared secret",
        Step::ListenbrainzToken => "paste your user token",
        Step::DiscordId => "paste your Application ID",
        _ => "",
    }
}

fn install_hint(tool: &str) -> &'static str {
    match (tool, cfg!(target_os = "macos"), cfg!(windows)) {
        ("mpv", true, _) => "brew install mpv",
        ("mpv", _, true) => "winget install mpv.net  (or: scoop install mpv)",
        ("mpv", _, _) => "your package manager, e.g. sudo apt install mpv",
        (_, true, _) => "brew install yt-dlp",
        (_, _, true) => "winget install yt-dlp.yt-dlp  (or: scoop install yt-dlp)",
        _ => "pipx install yt-dlp  (or your package manager)",
    }
}

struct Answers {
    accent: usize,
    volume: u8,
    restore: bool,
    download: bool,
    download_dir: String,
    cookies: usize,
    lastfm: bool,
    api_key: String,
    api_secret: String,
    lastfm_user: Option<String>,
    listenbrainz: bool,
    lb_token: String,
    discord: bool,
    client_id: String,
}

impl Default for Answers {
    fn default() -> Self {
        Answers {
            accent: 0,
            volume: DEFAULT_VOLUME,
            restore: true,
            download: false,
            download_dir: String::new(),
            cookies: 0,
            lastfm: false,
            api_key: String::new(),
            api_secret: String::new(),
            lastfm_user: None,
            listenbrainz: false,
            lb_token: String::new(),
            discord: false,
            client_id: String::new(),
        }
    }
}

impl Answers {
    fn dir(&self) -> String {
        if self.download_dir.is_empty() {
            DEFAULT_DIR.to_string()
        } else {
            self.download_dir.clone()
        }
    }

    fn lastfm_config(&self) -> Lastfm {
        Lastfm {
            api_key: self.api_key.trim().to_string(),
            api_secret: self.api_secret.trim().to_string(),
        }
    }

    fn listenbrainz_config(&self) -> Listenbrainz {
        Listenbrainz {
            token: self.lb_token.trim().to_string(),
        }
    }

    fn render(&self) -> String {
        let playback = Playback {
            volume: self.volume,
            restore_session: self.restore,
            ..Playback::default()
        };
        let ui = Ui {
            accent: ACCENTS[self.accent].1,
            ..Ui::default()
        };
        let discord = Discord {
            client_id: if self.discord {
                self.client_id.trim().to_string()
            } else {
                String::new()
            },
            ..Discord::default()
        };
        let lastfm = if self.lastfm {
            self.lastfm_config()
        } else {
            Lastfm::default()
        };
        let listenbrainz = if self.listenbrainz {
            self.listenbrainz_config()
        } else {
            Listenbrainz::default()
        };
        let audio = Audio {
            download: self.download,
            download_dir: self.dir(),
            cookies_from_browser: BROWSERS[self.cookies].1.to_string(),
            ..Audio::default()
        };
        Config::render(
            &playback,
            &Artist::default(),
            &ui,
            &discord,
            &lastfm,
            &listenbrainz,
            &audio,
        )
    }
}

#[derive(Default)]
struct Input {
    chars: Vec<char>,
    cursor: usize,
}

impl Input {
    fn new(text: &str) -> Input {
        let chars: Vec<char> = text.chars().collect();
        let cursor = chars.len();
        Input { chars, cursor }
    }

    fn value(&self) -> String {
        self.chars.iter().collect()
    }

    fn insert(&mut self, c: char) {
        self.chars.insert(self.cursor, c);
        self.cursor += 1;
    }

    fn backspace(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.chars.remove(self.cursor);
        }
    }

    fn delete(&mut self) {
        if self.cursor < self.chars.len() {
            self.chars.remove(self.cursor);
        }
    }

    fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.chars.len());
    }

    fn home(&mut self) {
        self.cursor = 0;
    }

    fn end(&mut self) {
        self.cursor = self.chars.len();
    }

    fn clear(&mut self) {
        self.chars.clear();
        self.cursor = 0;
    }
}

enum Auth {
    Idle,
    Waiting {
        ticket: LoginTicket,
        note: Option<String>,
    },
    Failed(String),
}

#[derive(Clone, Copy)]
enum Task {
    Begin,
    Finish,
}

struct Wizard {
    step: Step,
    history: Vec<Step>,
    cursor: usize,
    input: Input,
    error: Option<String>,
    answers: Answers,
    tools: Vec<(&'static str, Option<String>)>,
    auth: Auth,
    busy: Option<&'static str>,
    pending: Option<Task>,
}
