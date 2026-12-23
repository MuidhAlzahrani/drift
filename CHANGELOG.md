# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- A stream URL that YouTube refuses (HTTP error 403) is no longer reused for
  four hours. Drift gets a new one and retries the song up to three times.
- The error of a song that can't be played is no longer hidden right away by
  the next song or by "Finished playing".

## [1.8.0] - 2026-12-17

### Added

- Crossfade. Set `enabled = true` under the new `[crossfade]` section to overlap
  the end of a song with the start of the next, using a second mpv that exists
  only during the overlap. `duration` and `skip_duration` set the overlap for
  songs that end by themselves and for skips, `start_fade` fades in when
  playback starts from a stop, `curve` (`linear`, `equal-power`, `s-curve`,
  `quadratic`, `sqrt`) with `fade_in_curve` and `fade_out_curve` shapes the
  fades, `min_track` leaves short songs alone and `gapless_albums` keeps songs
  that follow each other on one album gapless. Works with shuffle and with lists
  played from search results or history. See `docs/configuration.md`.

- Layout options under `[ui]`: `border` (`plain`, `rounded`, `double`,
  `thick`), `list_width`, `lyrics_width`, and `side_panel`, `visualizer` and
  `status_bar` toggles for layouts 2 and 3.
- A third screen layout, the dock. `:layout 3` (or `layout = 3` under `[ui]`)
  keeps the list full screen with a wide now-playing band along the bottom
  (cover art, progress, controls, visualizer). `Ctrl-L` now cycles through all
  three layouts.
- Optional cava visualizer. Set `enabled = true` under the new `[visualizer]`
  section in `config.toml` to drive the layout 2 visualizer with
  [cava](https://github.com/karlstav/cava) instead of the built-in animation.
  `command` sets the cava executable and `bars` (1 to 256) how many bars it
  computes. Drift starts cava with a generated `cava.conf` in its config
  directory, and falls back to the animation with a status message if cava is
  missing or stops. cava listens to your system audio, so the bars also react to
  other programs.
- A second screen layout. `:layout 2` (or `Ctrl-L`, or `layout = 2` under
  `[ui]` in `config.toml`) switches to a grid of thin-bordered panels: player
  with the progress along its bottom border, centered tabs, an
  artist/title/album/time table, lyrics and cover art on the right, a
  visualizer, and a status bar with the mode and the song count and length of
  the list. `:layout 1` goes back to the classic layout. See the README.
- Event hooks. Add `[[hooks]]` blocks to `config.toml` to run a program when
  something happens: `start`, `quit`, `song_start`, `song_end`, `pause`,
  `resume`, `stop`, `like`, `unlike` or `download_finished`. Arguments can use
  placeholders such as `{title}` and `{artist}`, and the same values are passed
  as `DRIFT_*` environment variables. Hooks run without a shell on Linux, macOS
  and Windows, are stopped after `timeout` seconds, and report failures in the
  status line. See `docs/hooks.md`.
- Live list filter: `/` on the Queue or Playlists tab (and inside an open
  playlist) narrows the rows as you type. `Enter` keeps the filter, `Esc` clears
  it, and `↑`/`↓` move through the matches while typing
- Local files: Drift scans your music folder (`[local] dir`, which defaults to
  `audio.download_dir`) at startup and after downloads, lists it in an extra
  playlist right after Liked Songs, and plays those files straight from disk,
  with no network needed. Downloaded songs also play from disk when they show
  up in search results, the queue or other playlists (`prefer_local`). Audio
  files you added yourself work too. `:scan` rescans the folder.
- ListenBrainz scrobbling. Put your user token under the new `[listenbrainz]`
  section in `config.toml`. It follows the same rules as Last.fm scrobbling,
  can run next to it, and undelivered scrobbles are queued on disk and
  retried.
- Media keys and system media controls on Windows (System Media Transport
  Controls) and macOS (Now Playing), in addition to MPRIS on Linux.
- Sleep timer: `:sleep 30` stops playback after 30 minutes, `:sleep song`
  stops it when the current song ends, and `:sleep off` cancels. The time left
  is shown in the player bar.
- Shell completions: `drift --completions <shell>` prints a completion script
  for bash, zsh, fish, elvish or powershell.
- A fourth fullscreen layout, the card view: press `F` once more after the
  stage view to get a wide card with the cover on the left and the title,
  artist, album, a small lyric window and the progress bar on the right.
  `F` now cycles lyrics, cover, stage, card, then back to the player.
- A third fullscreen layout, the stage view: press `F` once more after the
  cover view to get a centered cover, title, artist and progress bar with a
  small fading window of lyrics underneath. `F` now cycles lyrics, cover,
  stage, then back to the player.
- Last.fm scrobbling. Set `api_key` and `api_secret` under the new `[lastfm]`
  section, then run `drift --lastfm-login` once (`--lastfm-logout` signs out).
  Plays are scrobbled by Last.fm's rules, the current song is sent as "now
  playing", and scrobbles that cannot be delivered are queued on disk and
  retried.
- First-run setup. When there is no `config.toml`, drift opens a short
  full-screen setup that asks for the accent color, volume, session restore,
  streaming or downloading, the download folder, browser cookies, Last.fm
  (including sign-in) and Discord presence. It then writes `config.toml` and
  starts the player. Every question has a default, and `Esc` on the first
  screen skips the setup.
- `:speed` (alias `:spd`) sets the playback speed: `:speed 1.25`, `:speed +0.25`,
  `:speed reset`. The range is 0.25x to 4x, pitch is kept, and the speed stays
  for the rest of the session.
- Liked Songs: press `f` (or use `:like` / `:unlike`) to like a song. Liked
  songs are marked with a ♥ in every list, in the player bar and in the cover
  view, and are kept in a Liked Songs playlist that is always listed first.
  `f` also works in fullscreen lyrics, and in the main view it can be rebound
  with the new `like` action.

### Changed

- Command-line arguments are now parsed with clap. The existing flags and
  `drift [QUERY...]` work as before, and `--help` output is generated.
- Without a structured artist list (older saves), a credit is only split on
  `feat.`, `ft.` and `×`. Names like "Hall & Oates" or "Blood, Sweat & Tears"
  are no longer broken into pieces, and the hardcoded list of exceptions is gone.
- Added timeouts for yt-dlp subprocesses.

### Fixed

- Saving an album from a song now uses the song's own artist list when it has one.
- The cover on the Discord Rich Presence now has no black bars like before.
- Launching drift on the first time doesn't automatically create a config but runs the setup.

## [1.7.0] - 2026-11-15

### Added

- Tabbed help menu with six pages (Start, Navigate, Playback, Library, Menus,
  Commands). Switch pages with `←`/`→`, `h`/`l`, `Tab` or `1`-`6`; `j`/`k` still scroll. (#19)
- MPRIS documentation and setup guide. (#22)
- Config options are now documented in the README.

### Changed

- Tracks start playing much faster. Resolving a song used to take around 4-6s. (#20)
  - Streams are resolved with yt-dlp's `visionos` client, which is faster at the same quality.
  - Resolved URLs are cached for 4 hours.
  - The next queued track is resolved while the current one plays.
  - `mpv` is spawned as soon as a track is requested, not after resolving finishes.
- Updated dependencies: ratatui 0.30.2 (#23), dirs 7.0.0, souvlaki 0.9.3.
