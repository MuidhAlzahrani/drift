# Layouts, lyrics and cover art

## Layouts

Drift has three screen layouts. Switch with `:layout 1`, `:layout 2`, `:layout 3` or `Ctrl-L` (which cycles through them), or pick the one you start with using `layout = 3` under `[ui]` in `config.toml`. A switch made while running lasts until you quit.

**Layout 1** is the classic one: tabs on top, a list in the middle and the player bar at the bottom.

**Layout 2** is a grid of thin-bordered panels that fills the window:

- a player panel on top with the play state and elapsed time on the left, the song and artist in the middle and the volume slider on the right. Its bottom border is the progress bar
- the tabs, centered under it
- the list as an `Artist | Title | Album | Time` table on the left (about 70% of the width)
- synced lyrics and the cover art stacked on the right (about 30%)
- a spectrum visualizer under the list
- a status bar with the mode, a small indicator (busy spinner, pending keys or play state), status messages, and the song count and total length of the list you are looking at

> [!NOTE]
> This layout is highly inspired by [`rmpc`](https://github.com/mierak/rmpc).

The right column needs a window at least 90 columns wide and the visualizer at least 18 rows tall; narrower or shorter windows drop them. By default the visualizer is an animation that follows the play state, not an analysis of the audio. To show real audio levels, install [cava](https://github.com/karlstav/cava) and set `enabled = true` under `[visualizer]` in `config.toml`. Drift starts cava with a generated config at `cava.conf` in its config directory, and cava listens to your system audio, so the bars also react to other programs. If cava is missing or stops, Drift shows a message and goes back to the animation. The fullscreen lyrics views (`F`) look the same in every layout, and `Q` only applies to layout 1. `L` opens a lyrics panel next to the list in every layout (layout 2 already shows lyrics in its right column when the window is 90 columns wide, so there `L` only matters in narrower windows).

### Layout 3: the dock

Layout 3 gives the whole screen to the list and docks a wide now-playing band along the bottom:

- the tab bar and the list of the open tab, full width
- a band with the cover art on the left, then the title, artist, progress bar and a controls line (play state, shuffle, repeat, sleep timer, volume), and the visualizer on the right
- the same status bar as layout 2

The band needs a window at least 60 columns wide and 22 rows tall, and the visualizer 90 columns. Smaller windows get the layout 2 player bar above the list. `L` opens a lyrics panel on the right of the list (needs 70 columns), and `F` opens fullscreen lyrics.

### Tuning the layouts

Under `[ui]` in `config.toml`: `border` (`plain`, `rounded`, `double` or `thick`) styles the panels in layouts 2 and 3; `list_width` (40 to 85, default 70) sets how much of the width the layout 2 list takes, the rest going to the lyrics and cover column; `lyrics_width` (20 to 60, default 40) sets the width of the `L` panel; and `side_panel`, `visualizer` and `status_bar` can each be set to `false` to hide that part. Out-of-range numbers fall back to the default with a warning.

## Lyrics and cover art

Press `L` for a side panel (needs a terminal at least 70 columns wide). Press `F` to cycle through the fullscreen views and back to the player. `Esc`, `q` or `L` also closes any fullscreen view.

| View | What you get |
| --- | --- |
| Lyrics panel (`L`) | lyrics in a side panel next to the song list |
| Fullscreen lyrics | lyrics only |
| Cover art and lyrics | square artwork, title, artist, album and a progress bar with elapsed and remaining time on the left, lyrics on the right |
| Stage view | a centered "now playing poster": the cover on top, then the title (with its heart), artist, album and progress bar, and a small window of lyrics underneath. On short windows the cover is dropped first, then the lyric window shrinks |
| Card view | the wide version: the cover on the left and, next to it, the playback state (playing, paused or loading), the title (with its heart on the right), artist, album, a small window of lyrics and the progress bar. It falls back to the stage view when the window is too small (roughly under 65 columns or 15 rows) |

All the fullscreen views hide the bottom player bar to give the artwork and lyrics more room.

The current line gets bold, white text on a dark neutral band with extra breathing room, while nearby lines fade with distance, and it fills in as it's sung. Songs without synced lyrics show plain text that you can scroll with `j`/`k`.

All the fullscreen views keep playback controls available: `Space` to pause or resume, `h`/`l` or the arrow keys to seek, `n`/`N` to skip tracks, `+`/`-` for volume, `s` for shuffle, `r` to cycle repeat and `f` to like the song.

Lyrics come from [LRCLIB](https://lrclib.net) and are only fetched while the panel or fullscreen view is open.

Artwork comes from YouTube thumbnails and is only fetched when a cover view is open. Drift trims black bars and crops and resizes the image to 1000 × 1000 pixels. Terminals that support the Kitty, iTerm2 or Sixel graphics protocols show the image directly; other terminals use colored half blocks for a rough preview. The cover is hidden in very short windows to leave room for track details.
