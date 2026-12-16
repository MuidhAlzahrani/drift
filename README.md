<div align="center">

<h1>Drift</h1>

<p align="center">
  <a href="#installation">Installation</a>
  ·
  <a href="CHANGELOG.md">Changelog</a>
  ·
  <a href="https://drift-hq.github.io/drift-book/user-guide/">User Guide</a>
  ·
  <a href="https://drift-hq.github.io/drift-book/user-guide/troubleshooting.html">Troubleshooting</a>
</p>

[![Release](https://img.shields.io/github/v/release/socatlolmeow/drift?style=flat-square)](https://github.com/socatlolmeow/drift/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/socatlolmeow/drift/rust.yml?branch=main&style=flat-square&label=build)](https://github.com/socatlolmeow/drift/actions/workflows/rust.yml)
[![License](https://img.shields.io/github/license/socatlolmeow/drift?style=flat-square&label=license&cacheSeconds=3600)](LICENSE)
[![AUR](https://img.shields.io/aur/version/driftmusic-git?style=flat-square&label=AUR&color=1793d1)](https://aur.archlinux.org/packages/driftmusic-git)

### A YouTube Music player for your terminal

Search, queue and play music with Vim keybinds. No account, no login, no browser.

</div>

<div align="center">
  <img src="https://github.com/socatlolmeow/drift/blob/main/examples/showcase.gif?raw=true" alt="Drift showcase" />
</div>

> [!NOTE]
> Development will slow down because of mental health and other personal concerns. Thanks for understanding :3c

## Try it

```sh
drift "daft punk"
```

`Enter` plays, `a` queues, `f` likes a song, `/` searches and `?` shows every keybind.

## Features

- **Vim-style control.** `j`/`k`, `gg`/`ge`, counts like `5j`, and a `:` command line with Tab completion.
- **No account.** Search songs, albums and playlists on YouTube Music and play them immediately.
- **Fast.** Stream URLs are cached, and the next queued song is resolved while the current one plays.
- **A real library.** Queue, saved playlists, Liked Songs, listening history and play counts. Your queue comes back when you restart.
- **Synced lyrics and cover art** in four fullscreen layouts. Kitty, iTerm2 and Sixel terminals show the real image.
- **Offline.** Download songs in their original format with no ffmpeg, and play your local music folder.
- **Integrations.** MPRIS, macOS Now Playing and Windows media controls, Discord rich presence, Last.fm and ListenBrainz scrobbling, and event hooks that run any program.
- **One TOML file** for settings, with every main-view key rebindable, plus a first-run setup that writes it for you.

## Installation

Drift needs [mpv](https://mpv.io/) for playback and [yt-dlp](https://github.com/yt-dlp/yt-dlp) for audio streams. Run `drift --check` to see if either is missing. For every option in detail, see [Installing Drift](https://drift-hq.github.io/drift-book/user-guide/install.html) in the User Guide.

### Linux

#### Arch

Install from the AUR with your AUR helper of choice. mpv and yt-dlp come with it:

```sh
yay -S driftmusic-git
```

#### Install script

Installs mpv, yt-dlp and the build dependencies, then builds Drift with cargo. It supports Arch, Debian/Ubuntu, Fedora, openSUSE, Void, Alpine and Gentoo.

```sh
git clone https://github.com/socatlolmeow/drift.git
cd drift
./install.sh
```

#### Prebuilt binary

Download the archive for your architecture (x86_64 or ARM) from the [latest release](https://github.com/socatlolmeow/drift/releases/latest), then:

```sh
tar xzf drift-*.tar.gz
sudo mv drift-*/drift /usr/local/bin/
```

Install mpv and yt-dlp separately:

| Distribution | Command |
| --- | --- |
| Debian / Ubuntu | `sudo apt install mpv` and `pipx install yt-dlp` |
| Arch | `sudo pacman -S mpv yt-dlp` |

### Nix

```sh
nix run github:socatlolmeow/drift
```

The flake puts mpv and yt-dlp on Drift's `PATH`, so there is nothing else to install.

### macOS

Download the archive for your Mac (Intel or Apple Silicon) from the [latest release](https://github.com/socatlolmeow/drift/releases/latest):

```sh
tar xzf drift-*.tar.gz
sudo mv drift-*/drift /usr/local/bin/
```

Each archive has a `.sha256` file next to it for verifying the download. Then install the dependencies with [Brew](https://brew.sh/):

```sh
brew install mpv yt-dlp
```

### Windows

There is no prebuilt binary yet, so [build from source](#from-source). Install the dependencies with [WinGet](https://github.com/microsoft/winget-cli):

```powershell
winget install mpv.net yt-dlp.yt-dlp
```

Or with Scoop:

```powershell
scoop install mpv yt-dlp
```

### From source

Works on every platform. You need [Rust](https://rustup.rs/) 1.88 or newer.

```sh
git clone https://github.com/socatlolmeow/drift.git
cd drift
cargo install --path .
```

This puts `drift` in `~/.cargo/bin/`, which is on your `$PATH` if you installed Rust with rustup.

## Documentation

Everything about using Drift is in **[The Drift User Guide](https://drift-hq.github.io/drift-book/user-guide/)**. New to Drift? Start with [Your First Five Minutes](https://drift-hq.github.io/drift-book/user-guide/first-five-minutes.html).

| I want to... | Read |
| --- | --- |
| Install Drift | [Installing Drift](https://drift-hq.github.io/drift-book/user-guide/install.html) |
| Find how to do a specific task | [How Do I…?](https://drift-hq.github.io/drift-book/user-guide/how-do-i.html) |
| Learn the keys | [Cheat Sheet](https://drift-hq.github.io/drift-book/user-guide/cheat-sheet.html) |
| Change layouts, lyrics or cover art | [Layouts and Colors](https://drift-hq.github.io/drift-book/user-guide/layouts.html) |
| Edit `config.toml` | [The Settings File](https://drift-hq.github.io/drift-book/user-guide/config.html) |
| Rebind keys | [Changing Keys](https://drift-hq.github.io/drift-book/user-guide/custom-keys.html) |
| Set up media keys or Waybar | [Media Keys, Waybar and System Controls](https://drift-hq.github.io/drift-book/user-guide/media-keys.html) |
| Connect Discord, Last.fm or ListenBrainz | [Discord](https://drift-hq.github.io/drift-book/user-guide/discord.html), [Last.fm](https://drift-hq.github.io/drift-book/user-guide/lastfm.html), [ListenBrainz](https://drift-hq.github.io/drift-book/user-guide/listenbrainz.html) |
| Run a program on song change | [Running Programs with Hooks](https://drift-hq.github.io/drift-book/user-guide/hooks.html) |
| Fix something that doesn't work | [Troubleshooting](https://drift-hq.github.io/drift-book/user-guide/troubleshooting.html) |

Working on Drift's code? Read [The Drift Developer Guide](https://drift-hq.github.io/drift-book/developer-guide/).

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [LLM policy](LLM_POLICY.md) first. The [Developer Guide](https://drift-hq.github.io/drift-book/developer-guide/) explains how Drift works inside and walks through common changes. Then:

```sh
cargo build
cargo test
```

Changes are listed in [CHANGELOG.md](CHANGELOG.md), and everyone who helped is in [CONTRIBUTORS.md](CONTRIBUTORS.md).

## Star History

<a href="https://www.star-history.com/?repos=socatlolmeow%2Fdrift&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=socatlolmeow/drift&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=socatlolmeow/drift&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=socatlolmeow/drift&type=date&legend=top-left" />
 </picture>
</a>

## Credits

Drift is built on some great open-source projects:

- [mpv](https://mpv.io/) plays the audio.
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) resolves the YouTube streams.

## License

Copyright (C) 2026 Drift Contributors.

Drift is free software, released under the [GNU General Public License version 3 or later](LICENSE).

Drift is an unofficial client and is not affiliated with YouTube, YouTube Music or Google.
