# Installation

## Platform support

| Platform | How to get Drift | Media keys and system controls |
| --- | --- | --- |
| Linux (x86_64, ARM) | prebuilt binary, AUR, install script, Nix or source | MPRIS |
| macOS (Intel, Apple Silicon) | prebuilt binary or source | Now Playing |
| Windows | build from source (no prebuilt binary) | System Media Transport Controls |

Drift needs [mpv](https://mpv.io/) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) on every platform.

## Installation

Drift needs [mpv](https://mpv.io/) for playback and [yt-dlp](https://github.com/yt-dlp/yt-dlp) to get the audio streams. Run `drift --check` at any time to see if both are installed.

### Prebuilt binaries

Download the archive for your system (Linux or macOS, x86_64 or ARM) from the [latest release](https://github.com/socatlolmeow/drift/releases/latest), then extract it and put `drift` somewhere on your `$PATH`:

```bash
tar xzf drift-*.tar.gz
sudo mv drift-*/drift /usr/local/bin/
```

You still need `mpv` and `yt-dlp`, see below. Each archive has a `.sha256` file next to it if you want to verify the download.

### Arch Linux (AUR)

```bash
yay -S driftmusic-git
```

Any AUR helper works. You can also build it by hand:

```bash
git clone https://aur.archlinux.org/driftmusic-git.git
cd driftmusic-git
makepkg -si
```

`mpv` and `yt-dlp` are pulled in automatically.

### Install script

Works on Arch, Debian/Ubuntu, Fedora, openSUSE, Void, Alpine and Gentoo. It installs the dependencies and builds Drift with cargo.

```bash
git clone https://github.com/socatlolmeow/drift.git
cd drift
./install.sh
```

### From source

Install the dependencies and [Rust](https://rustup.rs/) 1.88 or newer, then:

```bash
git clone https://github.com/socatlolmeow/drift.git
cd drift
cargo install --path .
```

This puts `drift` in `~/.cargo/bin/`, which is on your `$PATH` if you installed Rust with rustup. This is also the way to get Drift on Windows.

### Nix

The repo has a flake that puts `mpv` and `yt-dlp` on Drift's `PATH` for you:

```bash
nix run github:socatlolmeow/drift
```

### Installing mpv and yt-dlp manually

| Platform | Command |
| --- | --- |
| Debian / Ubuntu | `sudo apt install mpv` and `pipx install yt-dlp` |
| macOS | `brew install mpv yt-dlp` |
| Arch | `sudo pacman -S mpv yt-dlp` |
| Windows | `winget install mpv.net yt-dlp.yt-dlp` or `scoop install mpv yt-dlp` |
