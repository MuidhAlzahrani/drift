# Using Drift

## First run

The first time you start Drift in a terminal without a `config.toml`, a short full-screen setup opens. It checks that `mpv` and `yt-dlp` are installed and then asks for:

- the accent color and the starting volume
- whether to restore your queue and position between sessions
- streaming or downloading, and the download folder
- browser cookies for yt-dlp, in case YouTube asks you to sign in
- Last.fm, including the sign-in
- Discord rich presence

Every question has a default, and a review screen comes last. The setup writes `config.toml` and starts the player. Press `Esc` on the first screen to skip it. Drift then runs with the defaults and doesn't create a config file. Skipped parts, like ListenBrainz, can always be added by hand later, see [Configuration](configuration.md#configuration).

## Usage

```bash
drift                    # start the player
drift "daft punk"        # start with a search
drift --check            # check that mpv and yt-dlp are installed
drift --completions zsh  # print a shell completion script
drift --lastfm-login     # sign in to Last.fm
drift --lastfm-logout    # sign out of Last.fm
drift --help
drift --version
```

Press `/` to search, `Enter` to play, `a` to add a song to the queue and `?` for the full list of keybinds. Inside the player, `:help` lists the commands.

### Shell completions

`drift --completions <shell>` prints a completion script for `bash`, `zsh`, `fish`, `elvish` or `powershell`. For example:

```bash
drift --completions bash > ~/.local/share/bash-completion/completions/drift
drift --completions zsh > ~/.zfunc/_drift
drift --completions fish > ~/.config/fish/completions/drift.fish
```

For zsh, `~/.zfunc` must be in your `fpath` before `compinit` runs. Restart your shell afterwards.

## Views and searching

Drift has five views. `Tab` and `Shift-Tab` cycle through them, or jump straight to one:

| View | Jump | What it shows |
| --- | --- | --- |
| Results | `gr` / `:results` | search results, or the songs of an artist, album or playlist you opened |
| Queue | `gq` / `:queue` | what plays next. `Q` toggles a queue sidebar next to the other views |
| Playlists | `gp` / `:playlists` | Liked Songs, Local Files and your saved playlists |
| Recently Played | `gh` / `:recent` | songs you played lately |
| Most Played | `gm` / `:mostplayed` | your songs ranked by play count |

**Searching.** `/` opens the search box. Press `↑` / `↓` in it to switch between searching **songs**, **albums** and **playlists**. The box lists your recent searches, and `Ctrl-↑` / `Ctrl-↓` step through them. Picking an album or playlist opens its songs.

**The command line.** `:` opens it. `Tab` and `Shift-Tab` (or `Ctrl-n` / `Ctrl-p`) complete commands, `↑` / `↓` browse earlier commands, `Ctrl-u` clears the line and `Ctrl-w` deletes the last word.

**Help.** `?` opens a tabbed help screen with six pages: Start, Navigate, Playback, Library, Menus and Commands. Switch pages with `←` / `→`, `h` / `l`, `Tab` or `1` to `6`, and scroll with `j` / `k`.

## Keybinds

These are the defaults. You can change them, see [Custom keys](configuration.md#custom-keys).

**Moving around**

| Key | Action |
| --- | --- |
| `j` `k` / `↓` `↑` | move (counts work: `5j`) |
| `Ctrl-d` `Ctrl-u` | half page down / up |
| `Ctrl-f` `Ctrl-b` / `PgDn` `PgUp` | page down / up |
| `gg` `ge` / `Home` `End` | jump to top / bottom (`5gg` goes to row 5) |
| `Tab` `Shift-Tab` | cycle through the views |
| `gr` `gq` `gp` `gh` `gm` | jump to Results / Queue / Playlists / Recently Played / Most Played |
| `Q` | toggle the queue sidebar |
| `/` `:` | search (filter on Queue and Playlists) / command line |
| `?` | help |
| `q` | quit |

**Playback**

| Key | Action |
| --- | --- |
| `Enter` | play the selected song |
| `Space` | pause / resume |
| `n` `N` | next / previous track |
| `h` `l` / `←` `→` | seek back / forward (counts: `6l`) |
| `+` `-` | volume up / down |
| `s` `r` | toggle shuffle / cycle repeat |

**Queue and playlists**

| Key | Action |
| --- | --- |
| `a` `A` `P` | queue the song / queue all results / play all results |
| `dd` `x` | remove from queue or playlist |
| `J` `K` | move a queue or playlist item down / up |
| `f` | like / unlike the highlighted song (or the playing one) |
| `G` | song menu |

**Discovery**

| Key | Action |
| --- | --- |
| `ga` | go to the artist |
| `gs` | see similar songs |
| `gb` | go to the album |
| `gB` | save the album as a playlist |

**Downloads**

| Key | Action |
| --- | --- |
| `D` | download the current song |
| `gd` | download the highlighted song |
| `gD` | download the whole album, playlist, queue or loaded results |

**Lyrics and fullscreen**

| Key | Action |
| --- | --- |
| `L` | toggle the lyrics panel |
| `F` | cycle fullscreen lyrics → cover art and lyrics → stage view → card view → player |

## Commands

Press `:` to open the command line. Most commands have short aliases (`:vol`, `:sa`, `:ar` and so on).

| Command | Action |
| --- | --- |
| `:search "query"` | search YouTube Music |
| `:play [N]` | play or resume, or play row `N` |
| `:pause` `:resume` `:toggle` `:stop` | control playback |
| `:next` `:prev` | next / previous track |
| `:seek 90` `1:30` `+10` | absolute or relative seek |
| `:vol 50` `+5` | set or change the volume |
| `:speed 1.25` `+0.25` `reset` | playback speed from 0.25x to 4x (alias `:spd`) |
| `:sleep 30` `song` `off` | stop playback after 30 minutes or after the current song; `off` cancels |
| `:shuffle` `:repeat [off\|all\|one]` | playback modes |
| `:add [N]` `:addall` `:playall` | queue results |
| `:remove [N]` `:clear` | remove from the queue / clear it |
| `:save name` `:load name` `:append name` | work with playlists |
| `:save! name` | save and overwrite an existing playlist |
| `:savealbum [name]` `:saveresults [name]` | save an album or the results directly as a playlist |
| `:addto name` `:delpl name` | add a song to / delete a playlist |
| `:rename "old" "new"` | rename a playlist |
| `:like` `:unlike` | add the selected song to / remove it from Liked Songs |
| `:import URL` | import a YouTube / YouTube Music playlist |
| `:album [query]` | open the selected song's album, or search albums |
| `:playlist query` | search YouTube Music playlists |
| `:similar` | songs similar to the selected one (also `:radio`) |
| `:artist` | songs by the selected song's artist |
| `:download [current\|selected\|all]` | download audio files (defaults to the current song; alias `:dl`) |
| `:scan` | rescan the music folder for local songs |
| `:results` `:queue` `:playlists` `:recent` `:mostplayed` | switch view |
| `:lyrics` | toggle the lyrics panel |
| `:layout [1\|2\|3]` | switch the screen layout, or cycle without an argument (also `Ctrl-L`) |
| `:help` | open the help |
| `:quit` | quit |

`:save` refuses to overwrite an existing playlist. Use `:save!` to replace it or `:append` to add to the end of it.

## Sleep timer

`:sleep 30` stops playback after 30 minutes (1 to 1440). `:sleep song` stops it when the current song ends, even with repeat-one on. `:sleep off` cancels the timer, and `:sleep` on its own shows what is set.

The time left shows in the player bar. Stopping playback by hand also ends the timer, and the timer isn't saved between sessions. It stops playback the same way `:stop` does, so your queue stays as it was.

## Liked songs

Press `f` on a song to like it. Press `f` again to unlike it. You can also use `:like` and `:unlike`, or pick Like / Unlike in the song menu (`G`).

- **Which song:** the highlighted one, or the playing song when nothing is highlighted (for example on the playlist list). In fullscreen lyrics and the cover view, `f` always acts on the playing song.
- **The heart:** liked songs show a red ♥ in the Results, Queue, playlist and history lists, next to the artist in the player bar, and in the cover view (♡ when the song isn't liked).
- **The playlist:** liked songs are saved in a playlist called Liked Songs, which is always first in the Playlists tab. It works like any other playlist: open it, play it with `:load Liked Songs`, download it with `gD`, reorder it with `J`/`K`. New likes go to the end, and removing a song from it unlikes it.
- **Commands are not toggles:** `:like` on a liked song and `:unlike` on a song that isn't liked do nothing, so they are safe in scripts and key sequences.

Likes are stored with your other playlists, in `playlists.json`. Deleting the Liked Songs playlist removes all your likes. If you already have a playlist named exactly `Liked Songs`, Drift uses it as your likes list.
