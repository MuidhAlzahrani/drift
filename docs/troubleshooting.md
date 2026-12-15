# Troubleshooting

## Troubleshooting

**Drift says mpv or yt-dlp is missing.** Run `drift --check` to see which one, and install it with the table in [Installing mpv and yt-dlp manually](installation.md#installing-mpv-and-yt-dlp-manually).

**Playback fails with "Sign in to confirm you're not a bot".** YouTube wants a login. Set `cookies_from_browser` under `[audio]` to a browser you're logged into YouTube with (for example `"firefox"`), then restart Drift. Updating yt-dlp also helps, since YouTube changes things often.

**Songs are slow to start or fail to load.** Update yt-dlp first, since YouTube changes often. If it keeps happening, try setting `stream_client` under `[audio]` (for example `"android_vr"`) and restart Drift.

**The lyrics panel doesn't show up.** It needs a terminal at least 70 columns wide. Make the window wider or use `F` for fullscreen lyrics.

**Cover art looks blocky or is missing.** Press `F` twice from the player to open the cover view. A blocky preview means Drift couldn't detect Kitty, iTerm2 or Sixel graphics support in your terminal. If you see "Cover art unavailable", the YouTube thumbnail couldn't be fetched or decoded. In very short windows, make the terminal taller to show the cover.

**Plays don't show up on Last.fm.** Check that Drift didn't show a Last.fm message in the status line, that `api_key` and `api_secret` are both set, and that `drift --lastfm-login` succeeded. Songs shorter than 30 seconds are never scrobbled, and Last.fm can take a minute to show new plays.

**Plays don't show up on ListenBrainz.** Check that Drift didn't show a ListenBrainz message in the status line and that the `token` under `[listenbrainz]` is your current user token. Songs shorter than 30 seconds are never scrobbled, and new listens can take a minute to appear.

**Media keys or Waybar don't see Drift.** On Linux, check that a D-Bus session bus is running and follow the [MPRIS guide](mpris.md).

**`drift: command not found`.** Make sure `~/.cargo/bin` is in your `$PATH`.

**`gb` opens the wrong album.** Drift looks albums up by album and artist name, so it can guess wrong, and the song needs album info to begin with. `:album <query>` lets you search for it yourself.

**The first-run setup didn't open.** It only runs in an interactive terminal and only when there is no `config.toml`. Delete or move your config file to see it again.

You can run several Drift windows at once. Only the first one restores and saves the session, and playlists saved from different windows are merged instead of overwritten.
