# Integrations

## Media keys and system controls

Drift shows up in your system's media controls, so the current song appears there and your media keys work:

- **Linux:** Drift registers as an [MPRIS](https://specifications.freedesktop.org/mpris-spec/latest/) player. Waybar, your desktop's media widgets, `playerctl` and anything else that speaks MPRIS can see and control it.
- **macOS:** Drift appears in the Now Playing center.
- **Windows:** Drift uses the System Media Transport Controls.

Nothing needs to be enabled in `config.toml`. On Linux, a step-by-step guide covers setup for Waybar and other status bars, media key bindings and troubleshooting.

[![Read the MPRIS guide](https://img.shields.io/badge/Read%20the%20guide-MPRIS%20%26%20Waybar-blue?style=for-the-badge&logo=readthedocs&logoColor=white)](mpris.md)

## Discord rich presence

This is off by default.

1. Create an application at https://discord.com/developers/applications. Its name is what Discord shows after "Listening to".
2. Copy the Application ID into `client_id` under `[discord]` in `config.toml`.
3. Restart Drift.

Your status then shows the current song with cover art, album, a progress bar and a "Listen Along" button. If Discord isn't running, Drift keeps retrying quietly in the background.

### Customizing the status

Everything under `[discord]` besides `client_id` is optional. The defaults give the look above.

```toml
[discord]
client_id = "123..."
details = "{title}"            # first line, and the text after "Listening to" by default
state = "{artist}"             # second line
large_text = "{album}"         # hover text on the cover
status_display = "details"     # which line follows "Listening to": "name", "details" or "state"
show_cover = true
show_progress = true           # progress bar and elapsed time
button_label = "Listen Along"  # empty label or url hides the button
button_url = "{url}"
```

Placeholders: `{title}`, `{artist}`, `{artists}` (credited artists joined with commas), `{album}`, `{duration}` (`m:ss`), `{id}` (YouTube id) and `{url}`. Unknown placeholders are left as written. A line that renders empty is left out, and Discord's limits apply (text is cut to 128 characters, button labels to 32). Restart Drift after editing.

## Last.fm scrobbling

This is off by default. Last.fm gives every application its own API key, so you create one for Drift:

1. Create an API account at https://www.last.fm/api/account/create (any name works, the callback URL can stay empty).
2. Copy its API key and shared secret into `api_key` and `api_secret` under `[lastfm]` in `config.toml`.
3. Run `drift --lastfm-login`, open the link it prints, allow access and press Enter. Your password is never seen by Drift.
4. Start Drift. `drift --lastfm-logout` signs out again.

Drift follows Last.fm's rules: the current song is sent as "now playing" when it starts, and a play is scrobbled once the song is longer than 30 seconds and you have listened to half of it or four minutes, whichever comes first. Seeking, pausing and playback speed are accounted for, and repeat-one scrobbles every round. The primary artist of a song is submitted, not the joined credit.

Requests run in the background and never slow the player down. Scrobbles that cannot be delivered (offline, Last.fm down) are kept in `lastfm_queue.json` in the state directory and retried with backoff, also after a restart, for up to 14 days, which is as far back as Last.fm accepts. The session key is stored in `lastfm.json` next to `config.toml`, readable only by you; the shared secret lives in `config.toml`, so keep that file private. If Last.fm rejects your credentials, Drift shows a message and stops scrobbling until you log in again.

## ListenBrainz scrobbling

This is off by default, and it can run next to Last.fm. ListenBrainz has no application keys and no sign-in step, you only need your user token:

1. Sign in at https://listenbrainz.org and copy your user token from https://listenbrainz.org/settings/.
2. Paste it into `token` under `[listenbrainz]` in `config.toml`.
3. Start Drift.

Plays are judged by the same rules as for Last.fm (see above) and the current song is sent as "now playing" when it starts. The song's duration is included when it is known.

Requests run in the background. Scrobbles that cannot be delivered are kept in `listenbrainz_queue.json` in the state directory and retried with backoff, also after a restart. ListenBrainz accepts listens of any age, so they are kept until delivered. The token gives access to your listens, so keep `config.toml` private. If ListenBrainz rejects the token, Drift shows a message and stops sending until you restart it with a working token.

## Event hooks

Drift can run a program whenever something happens, such as a desktop notification when a new song starts. Add one `[[hooks]]` block to `config.toml` for each program:

```toml
[[hooks]]
event = "song_start"
command = "notify-send"
args = ["{title}", "{artist}"]
```

[![Read the hooks guide](https://img.shields.io/badge/Read%20the%20guide-Event%20hooks-blue?style=for-the-badge&logo=readthedocs&logoColor=white)](hooks.md)
