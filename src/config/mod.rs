pub mod keys;
pub mod setup;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::Result;
use ratatui::style::Color;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};

use crate::config::keys::{Keymap, Keys};
use crate::data::model::{RepeatMode, Track};
use crate::data::session::Session;
use crate::data::store::{write_atomic, Store};
use crate::media::fade::FadeCurve;

fn deserialize_color<'de, D>(deserializer: D) -> Result<Color, D::Error>
where
    D: Deserializer<'de>,
{
    struct ColorVisitor;
    impl<'de> Visitor<'de> for ColorVisitor {
        type Value = Color;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(
                f,
                "a color name (e.g. \"cyan\") or hex value (e.g. \"#FF8800\")"
            )
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<Color, E> {
            Color::from_str(v).map_err(de::Error::custom)
        }
    }
    deserializer.deserialize_str(ColorVisitor)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Playback {
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub autoplay: bool,
    pub restore_session: bool,
    pub seek_step: f64,
    pub volume_step: f64,
}

impl Default for Playback {
    fn default() -> Self {
        Playback {
            volume: 80,
            shuffle: false,
            repeat: RepeatMode::Off,
            autoplay: false,
            restore_session: true,
            seek_step: 5.0,
            volume_step: 5.0,
        }
    }
}

impl Playback {
    fn sanitize(&mut self) {
        self.volume = self.volume.min(100);
        let ok = |v: f64| v.is_finite() && v > 0.0;
        if !ok(self.seek_step) {
            self.seek_step = 5.0;
        }
        if !ok(self.volume_step) {
            self.volume_step = 5.0;
        }
        self.volume_step = self.volume_step.min(100.0);
    }
}

/// Overlap the end of one song with the start of the next.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Crossfade {
    pub enabled: bool,
    /// Seconds of overlap when a song ends by itself.
    pub duration: f64,
    /// Seconds of overlap when you skip or pick another song (0 = hard cut).
    pub skip_duration: f64,
    /// Seconds to fade in when playback starts from a stop (0 = off).
    pub start_fade: f64,
    /// Curve for both sides, unless `fade_in_curve` / `fade_out_curve` is set.
    pub curve: FadeCurve,
    pub fade_in_curve: Option<FadeCurve>,
    pub fade_out_curve: Option<FadeCurve>,
    /// Songs shorter than this many seconds are not crossfaded.
    pub min_track: f64,
    /// Play songs that follow each other on one album gaplessly.
    pub gapless_albums: bool,
}

impl Default for Crossfade {
    fn default() -> Self {
        Crossfade {
            enabled: false,
            duration: 6.0,
            skip_duration: 2.0,
            start_fade: 0.0,
            curve: FadeCurve::EqualPower,
            fade_in_curve: None,
            fade_out_curve: None,
            min_track: 30.0,
            gapless_albums: true,
        }
    }
}

impl Crossfade {
    pub const MAX_SECS: f64 = 30.0;
    pub const MAX_MIN_TRACK: f64 = 3600.0;

    pub fn in_curve(&self) -> FadeCurve {
        self.fade_in_curve.unwrap_or(self.curve)
    }

    pub fn out_curve(&self) -> FadeCurve {
        self.fade_out_curve.unwrap_or(self.curve)
    }

    fn sanitize(&mut self) -> Option<String> {
        fn fix(name: &str, value: &mut f64, max: f64, fallback: f64, problems: &mut Vec<String>) {
            if !value.is_finite() || *value < 0.0 || *value > max {
                problems.push(format!(
                    "{name} must be 0 to {max}, got {value}; using {fallback}"
                ));
                *value = fallback;
            }
        }
        let default = Crossfade::default();
        let mut problems = Vec::new();
        let max = Self::MAX_SECS;
        fix("duration", &mut self.duration, max, default.duration, &mut problems);
        fix(
            "skip_duration",
            &mut self.skip_duration,
            max,
            default.skip_duration,
            &mut problems,
        );
        fix(
            "start_fade",
            &mut self.start_fade,
            max,
            default.start_fade,
            &mut problems,
        );
        fix(
            "min_track",
            &mut self.min_track,
            Self::MAX_MIN_TRACK,
            default.min_track,
            &mut problems,
        );
        (!problems.is_empty()).then(|| format!("config.toml [crossfade]: {}", problems.join("; ")))
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct Artist {
    pub popular_first: bool,
}

/// Text fields accept {title}, {artist}, {artists}, {album}, {duration}, {id}
/// and {url}. A field that renders empty is left out of the presence.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Discord {
    pub client_id: String,
    pub details: String,
    pub state: String,
    pub large_text: String,
    /// "name", "state" or "details": which field follows "Listening to"
    pub status_display: String,
    pub show_cover: bool,
    pub show_progress: bool,
    /// Empty label or url removes the button
    pub button_label: String,
    pub button_url: String,
}

impl Default for Discord {
    fn default() -> Self {
        Discord {
            client_id: String::new(),
            details: "{title}".into(),
            state: "{artist}".into(),
            large_text: "{album}".into(),
            status_display: "details".into(),
            show_cover: true,
            show_progress: true,
            button_label: "Listen Along".into(),
            button_url: "{url}".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Lastfm {
    pub api_key: String,
    pub api_secret: String,
}

impl Lastfm {
    /// The API key and shared secret, if both are filled
    pub fn credentials(&self) -> Option<(&str, &str)> {
        let key = self.api_key.trim();
        let secret = self.api_secret.trim();
        (!key.is_empty() && !secret.is_empty()).then_some((key, secret))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Listenbrainz {
    pub token: String,
}

impl Listenbrainz {
    /// The user token, if filled
    pub fn token(&self) -> Option<&str> {
        let token = self.token.trim();
        (!token.is_empty()).then_some(token)
    }
}

const DEFAULT_HOOK_TIMEOUT_SECS: u64 = 30;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Hook {
    pub event: String,
    pub command: String,
    pub args: Vec<String>,
    pub timeout: u64,
}

impl Default for Hook {
    fn default() -> Self {
        Hook {
            event: String::new(),
            command: String::new(),
            args: Vec::new(),
            timeout: DEFAULT_HOOK_TIMEOUT_SECS,
        }
    }
}

/// Expand `~` and make a configured directory absolute. `key` names the
/// setting in error messages.
fn resolve_dir(dir: &str, key: &str) -> Result<PathBuf, String> {
    if dir.trim().is_empty() {
        return Err(format!("{key} must not be empty"));
    }
    let path = if dir == "~" {
        dirs::home_dir().ok_or("cannot determine home directory")?
    } else if let Some(rest) = dir.strip_prefix("~/") {
        dirs::home_dir()
            .ok_or("cannot determine home directory")?
            .join(rest.trim_start_matches('/'))
    } else if dir.starts_with('~') {
        return Err(format!("{key} supports only ~ or ~/ for home expansion"));
    } else {
        PathBuf::from(dir)
    };
    if path.is_absolute() {
        Ok(path)
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .map_err(|e| format!("cannot resolve {key}: {e}"))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Audio {
    pub download: bool,
    pub download_max_minutes: u32,
    pub download_dir: String,
    pub cookies_from_browser: String,
    pub stream_client: String,
}

impl Default for Audio {
    fn default() -> Self {
        Audio {
            download: false,
            download_max_minutes: 15,
            download_dir: "~/Music/drift".into(),
            cookies_from_browser: String::new(),
            stream_client: String::new(),
        }
    }
}

impl Audio {
    pub fn download_directory(&self) -> Result<PathBuf, String> {
        resolve_dir(&self.download_dir, "audio.download_dir")
    }

    /// Browser name for yt-dlp's --cookies-from-browser, if one is set.
    pub fn cookies(&self) -> Option<&str> {
        let c = self.cookies_from_browser.trim();
        (!c.is_empty()).then_some(c)
    }

    /// YouTube player client for yt-dlp when streaming, if one is set.
    pub fn stream_client(&self) -> Option<&str> {
        let c = self.stream_client.trim();
        (!c.is_empty()).then_some(c)
    }

    /// Whether a track should be downloaded to the cache before playing,
    /// as opposed to streamed. Unknown lengths are streamed when a limit is set.
    pub fn should_download(&self, duration: Option<u32>) -> bool {
        if !self.download {
            return false;
        }
        match (self.download_max_minutes, duration) {
            (0, _) => true,
            (max, Some(d)) => d <= max.saturating_mul(60),
            (_, None) => false,
        }
    }
}

/// Playing songs that are already on disk, see `local.rs`.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Local {
    /// Scan the music folder and show it as a playlist.
    pub enabled: bool,
    /// The music folder. Empty means `audio.download_dir`.
    pub dir: String,
    /// Name of the playlist that lists the folder.
    pub playlist: String,
    /// Also look inside subfolders.
    pub recursive: bool,
    /// Play a song from disk when it is there, even if it came from a search.
    pub prefer_local: bool,
    /// File extensions that count as music (case-insensitive).
    pub extensions: Vec<String>,
}

impl Default for Local {
    fn default() -> Self {
        Local {
            enabled: true,
            dir: String::new(),
            playlist: "Local Files".into(),
            recursive: true,
            prefer_local: true,
            extensions: [
                "opus", "webm", "m4a", "mp3", "flac", "ogg", "wav", "aac", "mka",
            ]
            .map(String::from)
            .into(),
        }
    }
}

impl Local {
    /// The folder to scan: `dir`, or the download directory when `dir` is empty.
    pub fn directory(&self, audio: &Audio) -> Result<PathBuf, String> {
        if self.dir.trim().is_empty() {
            audio.download_directory()
        } else {
            resolve_dir(&self.dir, "local.dir")
        }
    }

    pub fn playlist_name(&self) -> &str {
        let name = self.playlist.trim();
        if name.is_empty() {
            "Local Files"
        } else {
            name
        }
    }

    pub fn extension_set(&self) -> std::collections::HashSet<String> {
        self.extensions
            .iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect()
    }
}

fn default_accent() -> Color {
    Color::Cyan
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Ui {
    #[serde(deserialize_with = "deserialize_color")]
    pub accent: Color,
    pub layout: u8,
    /// Border style of the panels in layouts 2 and 3.
    pub border: Border,
    /// Layout 2: share of the width the list takes, in percent.
    pub list_width: u8,
    /// All layouts: share of the width the `L` lyrics panel takes, in percent.
    pub lyrics_width: u8,
    /// Layout 2: the lyrics and cover column on the right.
    pub side_panel: bool,
    /// Layouts 2 and 3: the visualizer.
    pub visualizer: bool,
    /// Layouts 2 and 3: the status bar at the bottom.
    pub status_bar: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Border {
    #[default]
    Plain,
    Rounded,
    Double,
    Thick,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            accent: default_accent(),
            layout: 1,
            border: Border::Plain,
            list_width: 70,
            lyrics_width: 40,
            side_panel: true,
            visualizer: true,
            status_bar: true,
        }
    }
}

impl Ui {
    pub const LAYOUTS: [u8; 3] = [1, 2, 3];
    pub const LIST_WIDTH: std::ops::RangeInclusive<u8> = 40..=85;
    pub const LYRICS_WIDTH: std::ops::RangeInclusive<u8> = 20..=60;

    fn sanitize(&mut self) -> Option<String> {
        let default = Ui::default();
        let mut problems = Vec::new();
        if !Self::LAYOUTS.contains(&self.layout) {
            problems.push(format!(
                "layout must be 1, 2 or 3, got {}; using layout 1",
                self.layout
            ));
            self.layout = default.layout;
        }
        if !Self::LIST_WIDTH.contains(&self.list_width) {
            problems.push(format!(
                "list_width must be 40 to 85, got {}; using {}",
                self.list_width, default.list_width
            ));
            self.list_width = default.list_width;
        }
        if !Self::LYRICS_WIDTH.contains(&self.lyrics_width) {
            problems.push(format!(
                "lyrics_width must be 20 to 60, got {}; using {}",
                self.lyrics_width, default.lyrics_width
            ));
            self.lyrics_width = default.lyrics_width;
        }
        (!problems.is_empty()).then(|| format!("config.toml [ui]: {}", problems.join("; ")))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Visualizer {
    pub enabled: bool,
    pub command: String,
    pub bars: usize,
}

impl Default for Visualizer {
    fn default() -> Self {
        Visualizer {
            enabled: false,
            command: "cava".into(),
            bars: 32,
        }
    }
}

impl Visualizer {
    pub const MAX_BARS: usize = 256;

    fn sanitize(&mut self) -> Option<String> {
        let mut problems = Vec::new();
        if self.command.trim().is_empty() {
            self.command = Visualizer::default().command;
            problems.push("command must not be empty; using cava".to_string());
        }
        if !(1..=Self::MAX_BARS).contains(&self.bars) {
            let bad = self.bars;
            self.bars = Visualizer::default().bars;
            problems.push(format!(
                "bars must be 1 to {}, got {bad}; using {}",
                Self::MAX_BARS,
                self.bars
            ));
        }
        (!problems.is_empty())
            .then(|| format!("config.toml [visualizer]: {}", problems.join("; ")))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub playback: Playback,
    pub crossfade: Crossfade,
    pub artist: Artist,
    pub ui: Ui,
    pub visualizer: Visualizer,
    pub discord: Discord,
    pub lastfm: Lastfm,
    pub listenbrainz: Listenbrainz,
    pub audio: Audio,
    pub local: Local,
    pub hooks: Vec<Hook>,
    pub keys: HashMap<String, Keys>,
    #[serde(skip)]
    pub keymap: Keymap,
}

impl Config {
    fn path() -> Result<PathBuf> {
        Ok(Store::dir()?.join("config.toml"))
    }

    pub fn render(p: &Playback, a: &Artist, u: &Ui, d: &Discord, l: &Lastfm, lb: &Listenbrainz, au: &Audio) -> String {
        let accent = match u.accent {
            Color::Reset => "reset",
            Color::Black => "black",
            Color::Red => "red",
            Color::Green => "green",
            Color::Yellow => "yellow",
            Color::Blue => "blue",
            Color::Magenta => "magenta",
            Color::Cyan => "cyan",
            Color::Gray => "gray",
            Color::DarkGray => "dark-gray",
            Color::LightRed => "light-red",
            Color::LightGreen => "light-green",
            Color::LightYellow => "light-yellow",
            Color::LightBlue => "light-blue",
            Color::LightMagenta => "light-magenta",
            Color::LightCyan => "light-cyan",
            Color::White => "white",
            _ => "cyan",
        };
        format!(
            "\
# Drift settings. Drift only reads this file and never rewrites it, so your
# comments are safe. Restart drift after editing.

[playback]
volume = {volume}
shuffle = {shuffle}
repeat = \"{repeat}\"
autoplay = {autoplay}
restore_session = {restore}
seek_step = {seek:?}
volume_step = {vstep:?}

[crossfade]
# Overlap the end of a song with the start of the next. While two songs overlap,
# Drift runs a second mpv. Off by default.
enabled = false
# Seconds of overlap when a song ends by itself (0 to 30). It never takes more
# than half of the song.
duration = 6.0
# Seconds of overlap when you skip or pick another song while one is playing.
# 0 cuts straight to the new song.
skip_duration = 2.0
# Seconds to fade in when playback starts from a stop. 0 means off.
start_fade = 0.0
# Shape of the fade: linear, equal-power, s-curve, quadratic or sqrt.
# equal-power keeps the loudness steady, linear suits tracks that are mixed to
# fit together.
curve = \"equal-power\"
# Set these to give the incoming and outgoing song different curves.
# fade_in_curve = \"s-curve\"
# fade_out_curve = \"linear\"
# Songs shorter than this many seconds are never crossfaded.
min_track = 30.0
# Songs that follow each other on the same album play gaplessly instead.
gapless_albums = true

[artist]
# :artist and ga list the artist's most popular songs first, then more of their songs below
popular_first = {popular}

[ui]
# Accent color used throughout the UI.
# Named colors: black, red, green, yellow, blue, magenta, cyan, gray, dark-gray,
#               light-red, light-green, light-yellow, light-blue, light-magenta,
#               light-cyan, white
# Or use a hex value: \"#FF8800\"
accent = \"{accent}\"
# Screen layout. 1 is the classic list with a player bar at the bottom.
# 2 is a panel grid: player on top, queue table, lyrics and cover on the right,
# visualizer and status bar below. 3 is the dock: the list fills the screen with a wide now-playing band
# along the bottom (cover, progress, controls and visualizer).
# Switch while running with :layout 1, :layout 2 or :layout 3 (Ctrl+L cycles).
layout = {layout}

[discord]
# Show the current song in your Discord status. Create an application at
# https://discord.com/developers/applications (its name is shown after
# \"Listening to\") and paste its Application ID here. Empty means off.
client_id = \"{client_id}\"
# What the status shows. Placeholders: {{title}} {{artist}} {{artists}} {{album}}
# {{duration}} {{id}} {{url}}. A line that ends up empty is left out.
details = {d_details}
state = {d_state}
# Hover text on the cover art.
large_text = {d_large_text}
# Which line follows \"Listening to\": \"name\", \"details\" or \"state\".
status_display = {d_status}
show_cover = {d_cover}
# Progress bar and elapsed time.
show_progress = {d_progress}
# Leave the label or the url empty to hide the button.
button_label = {d_btn_label}
button_url = {d_btn_url}

[lastfm]
# Scrobble what you play to Last.fm. Create an API account at
# https://www.last.fm/api/account/create, paste its API key and shared secret
# here, then run `drift --lastfm-login` once. Empty means its off.
api_key = {lastfm_key}
api_secret = {lastfm_secret}

[listenbrainz]
# Scrobble what you play to ListenBrainz. Copy your user token from
# https://listenbrainz.org/settings/ and paste it here. Empty means it's off.
token = {lb_token}

[audio]
# false: stream songs straight from YouTube (starts playing right away).
# true:  download songs to the cache first, then play (and prefetch the next one).
download = {download}
# With download = true, songs longer than this many minutes are still streamed
# instead of downloaded. 0 means download everything, however long.
download_max_minutes = {dl_max}
download_dir = {download_dir}
# Use your browser's cookies with yt-dlp when YouTube refuses to play something
# (\"Sign in to confirm you're not a bot\", age-restricted songs, ...).
# Examples: \"firefox\", \"chrome\", \"chromium\", \"brave\", \"edge\",
# \"firefox:my-profile\". Empty means off. Close the browser if reading fails.
cookies_from_browser = \"{cookies}\"
# The streaming client yt-dlp uses to fetch audio URLS.
stream_client = \"{stream_client}\"

[local]
# Play songs that are already on disk, without touching the network, and list
# them in an extra playlist (right after Liked Songs). Drift scans the folder
# at startup and after downloads; `:scan` scans it again.
enabled = true
# The music folder. Empty means the audio download_dir above.
dir = \"\"
# Name of the playlist that lists the folder.
playlist = \"Local Files\"
# Also look inside subfolders.
recursive = true
# true:  songs found in the folder play from disk even when they come from a
#        search, the queue or a playlist (offline, instant).
# false: only the local playlist plays from disk; everything else streams.
prefer_local = true
# File extensions that count as music (case-insensitive).
extensions = [\"opus\", \"webm\", \"m4a\", \"mp3\", \"flac\", \"ogg\", \"wav\", \"aac\", \"mka\"]

[visualizer]
# Drive the layout 2 visualizer with cava (https://github.com/karlstav/cava)
# instead of the built-in animation. cava listens to your system audio, so it
# also reacts to other programs. Falls back to the animation if cava stops.
enabled = false
# The cava executable.
command = \"cava\"
# How many bars cava computes (1 to 256). The panel scales them to fit.
bars = 32

# Run a program when something happens, for example a desktop notification when
# a new song starts. Add one [[hooks]] block per program. {{name}} in args is
# replaced by that value and is also passed to the program as DRIFT_NAME.
# Events and values are listed in docs/hooks.md.
# [[hooks]]
# event = \"song_start\"
# command = \"notify-send\"
# args = [\"{{title}}\", \"{{artist}}\"]

[keys]
# Remap keys here. Each line sets an action to one key or a list of keys and
# replaces that action's default keys. Everything you leave out keeps its vim
# default. See README for the list of actions.
# Write keys as a character (\"x\", \"G\"), a name (space, enter, esc, tab, backtab,
# backspace, delete, home, end, pageup, pagedown, up, down, left, right, f1-f12),
# ctrl+key (\"ctrl+d\") or a sequence (\"gg\", \"ctrl+x g\"). An empty list unbinds.
# quit = \"Q\"
# toggle_queue_sidebar = \"Q\"
# move_down = [\"j\", \"down\"]
# go_top = [\"gg\", \"home\"]
",
            volume = p.volume,
            shuffle = p.shuffle,
            repeat = p.repeat.label(),
            autoplay = p.autoplay,
            restore = p.restore_session,
            seek = p.seek_step,
            vstep = p.volume_step,
            popular = a.popular_first,
            accent = accent,
            layout = u.layout,
            client_id = d.client_id,
            d_details = toml::Value::String(d.details.clone()),
            d_state = toml::Value::String(d.state.clone()),
            d_large_text = toml::Value::String(d.large_text.clone()),
            d_status = toml::Value::String(d.status_display.clone()),
            d_cover = d.show_cover,
            d_progress = d.show_progress,
            d_btn_label = toml::Value::String(d.button_label.clone()),
            d_btn_url = toml::Value::String(d.button_url.clone()),
            lastfm_key = toml::Value::String(l.api_key.clone()),
            lastfm_secret = toml::Value::String(l.api_secret.clone()),
            lb_token = toml::Value::String(lb.token.clone()),
            download = au.download,
            dl_max = au.download_max_minutes,
            download_dir = toml::Value::String(au.download_dir.clone()),
            cookies = au.cookies_from_browser.replace(['\\', '"'], ""),
            stream_client = au.stream_client.replace(['\\', '"'], ""),
        )
    }

    fn write(text: &str) -> Result<()> {
        write_atomic(&Self::path()?, text)
    }

    pub fn load() -> (Config, Option<String>) {
        match Self::path() {
            Ok(path) => Self::load_from(&path),
            Err(_) => (Config::default(), None),
        }
    }

    fn load_from(path: &Path) -> (Config, Option<String>) {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            // Doesn't create a config at first, runs the setup :3
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (Config::default(), None);
            }
            Err(e) => {
                return (
                    Config::default(),
                    Some(format!("cannot read {}: {e}", path.display())),
                )
            }
        };
        match toml::from_str::<Config>(&text) {
            Ok(mut c) => {
                c.playback.sanitize();
                let layout_warning = [
                    c.ui.sanitize(),
                    c.visualizer.sanitize(),
                    c.crossfade.sanitize(),
                ];
                let keys_warning = match Keymap::build(&c.keys) {
                    Ok(keymap) => {
                        c.keymap = keymap;
                        None
                    }
                    Err(e) => Some(format!("config.toml [keys]: {e}; using default keys")),
                };
                let warnings: Vec<String> = std::iter::once(keys_warning)
                    .chain(layout_warning)
                    .flatten()
                    .collect();
                let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
                (c, warning)
            }
            Err(e) => {
                // Keep the user's file in place (moving it would re-trigger the
                // setup wizard and lose their secrets); just back it up.
                let bak = path.with_extension("toml.bak");
                let _ = fs::copy(path, &bak);
                (
                    Config::default(),
                    Some(format!(
                        "config.toml is invalid ({}); using defaults, backup at {}",
                        e.message(),
                        bak.display()
                    )),
                )
            }
        }
    }
}

pub fn migrate_legacy() {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Legacy {
        volume: Option<u8>,
        shuffle: Option<bool>,
        repeat: Option<RepeatMode>,
        autoplay: Option<bool>,
        current: Option<usize>,
        position: f64,
        queue: Vec<Track>,
    }

    let Ok(path) = Config::path() else { return };
    let Ok(text) = fs::read_to_string(&path) else {
        return;
    };
    let Ok(table) = text.parse::<toml::Table>() else {
        return;
    };
    if table.contains_key("playback")
        || !(table.contains_key("queue") || table.contains_key("position"))
    {
        return;
    }
    let Ok(old) = toml::from_str::<Legacy>(&text) else {
        return;
    };

    let d = Playback::default();
    let mut p = Playback {
        volume: old.volume.unwrap_or(d.volume),
        shuffle: old.shuffle.unwrap_or(d.shuffle),
        repeat: old.repeat.unwrap_or(d.repeat),
        autoplay: old.autoplay.unwrap_or(d.autoplay),
        ..d
    };
    p.sanitize();
    let session = Session {
        queue: old.queue,
        current: old.current,
        position: old.position,
    };
    if let Ok(s) = session.render() {
        if !Session::exists() {
            let _ = Session::write(&s);
        }
    }
    let _ = Config::write(&Config::render(
        &p,
        &Artist::default(),
        &Ui::default(),
        &Discord::default(),
        &Lastfm::default(),
                &Listenbrainz::default(),
        &Audio::default(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_parses_back() {
        let text = Config::render(
            &Playback::default(),
            &Artist::default(),
            &Ui::default(),
            &Discord::default(),
            &Lastfm::default(),
                &Listenbrainz::default(),
            &Audio::default(),
        );
        let c: Config = toml::from_str(&text).unwrap();
        let d = Playback::default();
        assert_eq!(c.playback.volume, d.volume);
        assert_eq!(c.playback.repeat, d.repeat);
        assert_eq!(c.playback.seek_step, 5.0);
        assert!(c.playback.restore_session);
        assert!(!c.artist.popular_first);
    }

    #[test]
    fn default_file_has_the_crossfade_defaults() {
        let text = Config::render(
            &Playback::default(),
            &Artist::default(),
            &Ui::default(),
            &Discord::default(),
            &Lastfm::default(),
            &Listenbrainz::default(),
            &Audio::default(),
        );
        let c: Config = toml::from_str(&text).unwrap();
        let d = Crossfade::default();
        assert_eq!(
            (
                c.crossfade.enabled,
                c.crossfade.duration,
                c.crossfade.skip_duration,
                c.crossfade.start_fade,
                c.crossfade.min_track,
                c.crossfade.gapless_albums,
                c.crossfade.curve,
            ),
            (
                d.enabled,
                d.duration,
                d.skip_duration,
                d.start_fade,
                d.min_track,
                d.gapless_albums,
                d.curve,
            )
        );
        assert_eq!((c.crossfade.fade_in_curve, c.crossfade.fade_out_curve), (None, None));
    }

    #[test]
    fn crossfade_section() {
        let c: Config = toml::from_str("").unwrap();
        assert!(!c.crossfade.enabled);
        assert_eq!(c.crossfade.in_curve(), FadeCurve::EqualPower);
        let c: Config = toml::from_str(
            "[crossfade]\nenabled = true\nduration = 8\ncurve = \"linear\"\nfade_out_curve = \"s-curve\"",
        )
        .unwrap();
        assert!(c.crossfade.enabled);
        assert_eq!(c.crossfade.duration, 8.0);
        assert_eq!(c.crossfade.in_curve(), FadeCurve::Linear);
        assert_eq!(c.crossfade.out_curve(), FadeCurve::SCurve);
        assert!(toml::from_str::<Config>("[crossfade]\ncurve = \"bouncy\"").is_err());
    }

    #[test]
    fn crossfade_sanitize() {
        assert!(Crossfade::default().sanitize().is_none());
        let mut c = Crossfade {
            duration: -1.0,
            skip_duration: f64::NAN,
            start_fade: 99.0,
            min_track: 5.0,
            ..Crossfade::default()
        };
        let warning = c.sanitize().expect("bad values are reported");
        assert_eq!(
            (c.duration, c.skip_duration, c.start_fade, c.min_track),
            (6.0, 2.0, 0.0, 5.0)
        );
        assert!(warning.starts_with("config.toml [crossfade]: "));
        assert!(warning.contains("duration") && warning.contains("start_fade"));
    }

    #[test]
    fn loading_a_missing_file_does_not_create_it() {
        let dir = std::env::temp_dir().join(format!("drift-config-missing-{}", std::process::id()));
        let path = dir.join("config.toml");
        let _ = fs::remove_dir_all(&dir);

        let (_, warning) = Config::load_from(&path);

        assert!(warning.is_none());
        assert!(
            !path.exists(),
            "first-run setup relies on the file being absent"
        );
    }

    #[test]
    fn artist_section() {
        let c: Config = toml::from_str("[artist]\npopular_first = true").unwrap();
        assert!(c.artist.popular_first);
        let c: Config = toml::from_str("[playback]\nvolume = 10").unwrap();
        assert!(!c.artist.popular_first);
    }

    #[test]
    fn partial_and_empty_files() {
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.playback.volume, 80);
        let c: Config =
            toml::from_str("[playback]\nvolume = 10\nrepeat = \"one\"\nseek_step = 10").unwrap();
        assert_eq!(
            (c.playback.volume, c.playback.repeat),
            (10, RepeatMode::One)
        );
        assert_eq!(c.playback.seek_step, 10.0);
        assert!(toml::from_str::<Config>("[playback]\nrepeat = \"sometimes\"").is_err());
    }

    #[test]
    fn sanitize_bad_values() {
        let mut p = Playback {
            volume: 250,
            seek_step: -3.0,
            volume_step: 900.0,
            ..Playback::default()
        };
        p.sanitize();
        assert_eq!((p.volume, p.seek_step, p.volume_step), (100, 5.0, 100.0));
    }

    #[test]
    fn accent_color_parsing() {
        // Default is cyan
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.ui.accent, Color::Cyan);

        // Named colors
        let c: Config = toml::from_str("[ui]\naccent = \"red\"").unwrap();
        assert_eq!(c.ui.accent, Color::Red);
        let c: Config = toml::from_str("[ui]\naccent = \"green\"").unwrap();
        assert_eq!(c.ui.accent, Color::Green);
        let c: Config = toml::from_str("[ui]\naccent = \"magenta\"").unwrap();
        assert_eq!(c.ui.accent, Color::Magenta);

        // Hex value
        let c: Config = toml::from_str("[ui]\naccent = \"#FF8800\"").unwrap();
        assert_eq!(c.ui.accent, Color::Rgb(255, 136, 0));

        // Invalid color is an error
        assert!(toml::from_str::<Config>("[ui]\naccent = \"notacolor\"").is_err());

        // Roundtrip: render then parse
        let u = Ui {
            accent: Color::Blue,
            ..Ui::default()
        };
        let text = Config::render(
            &Playback::default(),
            &Artist::default(),
            &u,
            &Discord::default(),
            &Lastfm::default(),
                &Listenbrainz::default(),
            &Audio::default(),
        );
        let c: Config = toml::from_str(&text).unwrap();
        assert_eq!(c.ui.accent, Color::Blue);
    }

    #[test]
    fn layout_setting() {
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.ui.layout, 1);
        let c: Config = toml::from_str("[ui]\nlayout = 3").unwrap();
        assert_eq!(c.ui.layout, 3);
        let c: Config = toml::from_str("[ui]\nlayout = 2").unwrap();
        assert_eq!(c.ui.layout, 2);

        let c: Config = toml::from_str(
            "[ui]\nborder = \"rounded\"\nlist_width = 60\nlyrics_width = 30\nside_panel = false\nvisualizer = false\nstatus_bar = false",
        )
        .unwrap();
        assert_eq!(c.ui.border, Border::Rounded);
        assert_eq!((c.ui.list_width, c.ui.lyrics_width), (60, 30));
        assert!(!c.ui.side_panel && !c.ui.visualizer && !c.ui.status_bar);
        assert!(toml::from_str::<Config>("[ui]\nborder = \"wavy\"").is_err());

        let mut ui = Ui {
            list_width: 10,
            lyrics_width: 90,
            ..Ui::default()
        };
        let warning = ui.sanitize().unwrap();
        assert!(warning.contains("list_width") && warning.contains("lyrics_width"));
        assert_eq!((ui.list_width, ui.lyrics_width), (70, 40));

        let mut ui = Ui {
            layout: 7,
            ..Ui::default()
        };
        assert!(ui.sanitize().is_some());
        assert_eq!(ui.layout, 1);
        assert!(ui.sanitize().is_none());

        let ui = Ui {
            layout: 2,
            ..Ui::default()
        };
        let text = Config::render(
            &Playback::default(),
            &Artist::default(),
            &ui,
            &Discord::default(),
            &Lastfm::default(),
                &Listenbrainz::default(),
            &Audio::default(),
        );
        let c: Config = toml::from_str(&text).unwrap();
        assert_eq!(c.ui.layout, 2);
    }

    #[test]
    fn keys_section() {
        let c: Config = toml::from_str("").unwrap();
        assert!(c.keys.is_empty());
        let c: Config =
            toml::from_str("[keys]\nquit = \"Q\"\nmove_down = [\"e\", \"down\"]").unwrap();
        assert!(Keymap::build(&c.keys).is_ok());
        assert_eq!(c.keys.len(), 2);

        let c: Config = toml::from_str("[keys]\ntoggle_queue_sidebar = \"ctrl+q\"").unwrap();
        assert!(Keymap::build(&c.keys).is_ok());
        assert!(c.keys.contains_key("toggle_queue_sidebar"));
    }

    #[test]
    fn lastfm_section() {
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.lastfm.credentials(), None);
        let c: Config = toml::from_str("[lastfm]\napi_key = \"key\"").unwrap();
        assert_eq!(c.lastfm.credentials(), None, "the secret is required too");
        let c: Config =
            toml::from_str("[lastfm]\napi_key = \" key \"\napi_secret = \" secret \"").unwrap();
        assert_eq!(c.lastfm.credentials(), Some(("key", "secret")));
    }

    #[test]
    fn listenbrainz_section() {
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.listenbrainz.token(), None);
        let c: Config = toml::from_str("[listenbrainz]\ntoken = \"  \"").unwrap();
        assert_eq!(c.listenbrainz.token(), None, "a blank token means off");
        let c: Config = toml::from_str("[listenbrainz]\ntoken = \" abc \"").unwrap();
        assert_eq!(c.listenbrainz.token(), Some("abc"));
    }

    #[test]
    fn lastfm_roundtrip() {
        let l = Lastfm {
            api_key: "abc123".into(),
            api_secret: "se\"cr\\et".into(),
        };
        let text = Config::render(
            &Playback::default(),
            &Artist::default(),
            &Ui::default(),
            &Discord::default(),
            &l,
            &Listenbrainz::default(),
            &Audio::default(),
        );
        let c: Config = toml::from_str(&text).unwrap();
        assert_eq!(c.lastfm.api_key, "abc123");
        assert_eq!(c.lastfm.api_secret, "se\"cr\\et");
    }

    #[test]
    fn audio_section() {
        let c: Config = toml::from_str("").unwrap();
        assert!(!c.audio.download);
        assert_eq!(c.audio.cookies(), None);
        assert_eq!(c.audio.stream_client(), None);
        let c: Config = toml::from_str(
            "[audio]\ndownload = true\ndownload_max_minutes = 10\ncookies_from_browser = \" firefox \"\nstream_client = \" android_vr \"",
        )
        .unwrap();
        assert_eq!(c.audio.cookies(), Some("firefox"));
        assert_eq!(c.audio.stream_client(), Some("android_vr"));
        assert!(c.audio.should_download(Some(600)));
        assert!(!c.audio.should_download(Some(601)));
        assert!(!c.audio.should_download(None));
        let mut a = c.audio.clone();
        a.download_max_minutes = 0;
        assert!(a.should_download(Some(10_000)));
        a.download = false;
        assert!(!a.should_download(Some(1)));
    }

    #[test]
    fn download_directory_paths() {
        let mut audio = Audio::default();
        assert_eq!(audio.download_dir, "~/Music/drift");
        let home = dirs::home_dir().unwrap();
        assert_eq!(
            audio.download_directory().unwrap(),
            home.join("Music/drift")
        );
        audio.download_dir = "~".into();
        assert_eq!(audio.download_directory().unwrap(), home);
        audio.download_dir = "~//Music/drift".into();
        assert_eq!(
            audio.download_directory().unwrap(),
            home.join("Music/drift")
        );
        audio.download_dir = "music/downloads".into();
        assert_eq!(
            audio.download_directory().unwrap(),
            std::env::current_dir().unwrap().join("music/downloads")
        );
        let absolute = std::env::temp_dir().join("drift music");
        audio.download_dir = absolute.to_str().unwrap().into();
        assert_eq!(audio.download_directory().unwrap(), absolute);
        for invalid in ["", " \t\n", "~user", "~user/music"] {
            audio.download_dir = invalid.into();
            assert!(audio.download_directory().is_err(), "{invalid:?}");
        }
        let c: Config = toml::from_str("[audio]\ndownload = true").unwrap();
        assert_eq!(c.audio.download_dir, "~/Music/drift");
    }

    #[test]
    fn download_directory_roundtrip() {
        for dir in [
            "~/Music/drift",
            "relative music/日本語",
            "C:\\Users\\Music\\drift",
            "music/\"quoted\"/back\\slash\twith\nnewline\rand\0null",
            "'''triple single quotes''' and \"\"\"double quotes\"\"\"",
        ] {
            let audio = Audio {
                download_dir: dir.into(),
                ..Audio::default()
            };
            let text = Config::render(
                &Playback::default(),
                &Artist::default(),
                &Ui::default(),
                &Discord::default(),
                &Lastfm::default(),
                &Listenbrainz::default(),
                &audio,
            );
            let c: Config = toml::from_str(&text).unwrap();
            assert_eq!(c.audio.download_dir, dir);
        }
    }

    #[test]
    fn audio_roundtrip() {
        let a = Audio {
            download: true,
            download_max_minutes: 30,
            cookies_from_browser: "chrome".into(),
            stream_client: "android_vr".into(),
            ..Audio::default()
        };
        let text = Config::render(
            &Playback::default(),
            &Artist::default(),
            &Ui::default(),
            &Discord::default(),
            &Lastfm::default(),
                &Listenbrainz::default(),
            &a,
        );
        let c: Config = toml::from_str(&text).unwrap();
        assert!(c.audio.download);
        assert_eq!(c.audio.download_max_minutes, 30);
        assert_eq!(c.audio.cookies(), Some("chrome"));
        assert_eq!(c.audio.stream_client(), Some("android_vr"));
    }
}
