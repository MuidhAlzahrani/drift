/* The commented config.toml text that the setup wizard and the legacy migration write. */

use ratatui::style::Color;

use super::{Artist, Audio, Config, Discord, Lastfm, Listenbrainz, Playback, Ui};

impl Config {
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
}
