<div align="center">

<h1>Drift</h1>

<p align="center">
  <a href="https://drift-hq.github.io/drift-book/user-guide/install.html">Installation</a>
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

## Get started

Installation, usage and configuration are covered in [the Drift User Guide](https://drift-hq.github.io/drift-book/user-guide/). Good places to start:

* [Installing Drift](https://drift-hq.github.io/drift-book/user-guide/install.html)
* [Your First Five Minutes](https://drift-hq.github.io/drift-book/user-guide/first-five-minutes.html)
* [How Do I…?](https://drift-hq.github.io/drift-book/user-guide/how-do-i.html)
* [Troubleshooting](https://drift-hq.github.io/drift-book/user-guide/troubleshooting.html)

## Main Features

- Vim-style control: `j`/`k`, `gg`/`ge`, counts like `5j`, and a `:` command line with Tab completion
- No account needed. Search songs, albums and playlists on YouTube Music and play them immediately
- Fast. Stream URLs are cached, and the next queued song is resolved while the current one plays
- A real library
  - Queue, saved playlists and Liked Songs
  - Listening history and play counts
  - Your queue comes back when you restart
- Synced lyrics and cover art in four fullscreen layouts, with real images on Kitty, iTerm2 and Sixel terminals
- Offline listening: download songs in their original format with no ffmpeg, and play your local music folder
- Integrations
  - MPRIS, macOS Now Playing and Windows media controls
  - Discord rich presence, with the text, button and cover set by templates like `{title}` and `{artist}` in `config.toml`
  - Last.fm and ListenBrainz scrobbling
  - Event hooks that run any program
- One TOML file for settings, every main-view key rebindable, and a first-run setup that writes it for you

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [LLM policy](LLM_POLICY.md) first. [The Drift Developer Guide](https://drift-hq.github.io/drift-book/developer-guide/) explains how Drift works inside and walks through common changes.

* Report bugs and request features in the [issue tracker](https://github.com/socatlolmeow/drift/issues)
* Changes are listed in [CHANGELOG.md](CHANGELOG.md), and everyone who helped is in [CONTRIBUTORS.md](CONTRIBUTORS.md)

## Star History

<a href="https://www.star-history.com/?repos=socatlolmeow%2Fdrift&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=socatlolmeow/drift&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=socatlolmeow/drift&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=socatlolmeow/drift&type=date&legend=top-left" />
 </picture>
</a>

## License

Copyright (C) 2026 Drift Contributors. Drift is free software, released under the [GNU General Public License version 3 or later](LICENSE).

Drift is an unofficial client and is not affiliated with YouTube, YouTube Music or Google.

