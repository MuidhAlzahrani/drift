pub mod keys;
pub mod setup;
mod template;
#[cfg(test)]
mod tests;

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
