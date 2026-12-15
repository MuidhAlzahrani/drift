<div align="center">

# Drift

**A YouTube Music player for your terminal, with Vim keybinds.**

Search, queue and play music. No account, no login, no browser.

[![Release](https://img.shields.io/github/v/release/socatlolmeow/drift?style=flat-square&labelColor=191724&color=ebbcba)](https://github.com/socatlolmeow/drift/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/socatlolmeow/drift/rust.yml?branch=main&style=flat-square&label=build&labelColor=191724)](https://github.com/socatlolmeow/drift/actions/workflows/rust.yml)
[![License](https://img.shields.io/github/license/socatlolmeow/drift?style=flat-square&labelColor=191724&color=f6c177)](LICENSE)
[![AUR](https://img.shields.io/aur/version/driftmusic-git?style=flat-square&label=AUR&labelColor=191724&color=1793d1)](https://aur.archlinux.org/packages/driftmusic-git)

<img src="https://github.com/socatlolmeow/drift/blob/main/examples/showcase.gif?raw=true" alt="Drift showcase" />

</div>

> [!NOTE]
> Development will slow down because of mental health and other personal concerns. Thanks for understanding :3c

## Try it

```bash
drift "daft punk"
```

`Enter` plays, `a` queues, `f` likes a song, `/` searches and `?` shows every keybind.

## Install

**Quickest on Linux:** the install script installs mpv, yt-dlp and the build dependencies, then builds Drift with cargo. It supports Arch, Debian/Ubuntu, Fedora, openSUSE, Void, Alpine and Gentoo.

```bash
git clone https://github.com/socatlolmeow/drift.git && cd drift && ./install.sh
```

Prefer another way? Pick one below. Drift needs [mpv](https://mpv.io/) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) at runtime, and `drift --check` tells you if either is missing.

### Arch Linux

```bash
yay -S driftmusic-git
```

Any AUR helper works. mpv and yt-dlp are installed with it.

### Nix

```bash
nix run github:socatlolmeow/drift
```

The flake puts mpv and yt-dlp on Drift's `PATH`, so there is nothing else to install.

### Prebuilt binary (Linux and macOS)

Download the archive for your system from the [latest release](https://github.com/socatlolmeow/drift/releases/latest), then:

```bash
tar xzf drift-*.tar.gz
sudo mv drift-*/drift /usr/local/bin/
```

Each archive has a `.sha256` file next to it for verifying the download.

### From source (any platform, including Windows)

You need [Rust](https://rustup.rs/) 1.88 or newer.

```bash
git clone https://github.com/socatlolmeow/drift.git
cd drift
cargo install --path .
```

This puts `drift` in `~/.cargo/bin/`, which is on your `$PATH` if you installed Rust with rustup.

### Installing mpv and yt-dlp

| Platform | Command |
| --- | --- |
| Debian / Ubuntu | `sudo apt install mpv` and `pipx install yt-dlp` |
| Arch | `sudo pacman -S mpv yt-dlp` |
| macOS | `brew install mpv yt-dlp` |
| Windows | `winget install mpv.net yt-dlp.yt-dlp` or `scoop install mpv yt-dlp` |

More detail is in [docs/installation.md](docs/installation.md).

## What you get

- **Vim-style control.** `j`/`k`, `gg`/`ge`, counts like `5j`, and a `:` command line with Tab completion.
- **No account.** Search songs, albums and playlists on YouTube Music and play them immediately.
- **Fast.** Stream URLs are cached, and the next queued song is resolved while the current one plays.
- **A real library.** Queue, saved playlists, Liked Songs, listening history and play counts. Your queue comes back when you restart.
- **Synced lyrics and cover art** in four fullscreen layouts. Kitty, iTerm2 and Sixel terminals show the real image.
- **Offline.** Download songs in their original format with no ffmpeg, and play your local music folder.
- **Integrations.** MPRIS, macOS Now Playing and Windows media controls, Discord rich presence, Last.fm and ListenBrainz scrobbling, and event hooks that run any program.
- **One TOML file** for settings, with every main-view key rebindable, plus a first-run setup that writes it for you.

## Documentation

| I want to... | Read |
| --- | --- |
| Install Drift | [Installation](docs/installation.md) |
| Learn the keys, commands and views | [Using Drift](docs/usage.md) |
| Change layouts, lyrics or cover art | [Layouts, lyrics and cover art](docs/display.md) |
| Edit `config.toml`, rebind keys, set downloads | [Configuration](docs/configuration.md) |
| Set up media keys, Waybar, Discord, Last.fm or ListenBrainz | [Integrations](docs/integrations.md) |
| Run a program on song change | [Event hooks](docs/hooks.md) |
| Fix something that doesn't work | [Troubleshooting](docs/troubleshooting.md) |

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [LLM policy](LLM_POLICY.md) first. Then:

```bash
cargo build
cargo test
```

Changes are listed in [CHANGELOG.md](CHANGELOG.md), and everyone who helped is in [CONTRIBUTORS.md](CONTRIBUTORS.md).

## License

[GNU GPL version 3 or later](https://www.gnu.org/licenses/gpl-3.0.html). Drift is not affiliated with YouTube, YouTube Music or Google.
