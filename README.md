<div align="center">

<img src="data/io.github.joaotroxo.Mote.svg" width="96" alt="">

# Mote

A native [Jellyfin](https://jellyfin.org) client for Linux and Windows that
plays everything as it is, with [mpv](https://mpv.io).

[![CI](https://github.com/JoaoTRoxo/mote/actions/workflows/ci.yml/badge.svg)](https://github.com/JoaoTRoxo/mote/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/JoaoTRoxo/mote)](https://github.com/JoaoTRoxo/mote/releases/latest)

</div>

![Mote's Home](docs/screenshots/home.png)

- **No transcoding**: MKV, 10-bit HEVC, AV1, Opus, FLAC, styled ASS and PGS
  subtitles all play directly, with hardware decoding. Slow servers are
  fine, and the picture and sound stay exactly as they are.
- **Picks up where you left off** on any device, skips intros and credits,
  and counts down to the next episode.
- **Your languages**: audio and subtitles by your Jellyfin settings, and two
  subtitles at once.
- **Discover and request** what isn't in your library through Seerr, and
  follow its download.
- **Themes**, keyboard shortcuts and a command line (`mote continue`).

<p>
  <img src="docs/screenshots/discover.png" alt="Discover" width="49%">
  <img src="docs/screenshots/movie.png" alt="A movie's page" width="49%">
</p>

## Install

**Windows**: download and run
[`mote-windows-setup.exe`](https://github.com/JoaoTRoxo/mote/releases/latest/download/mote-windows-setup.exe).
It installs for you alone and keeps Mote up to date. Windows warns the first
time, as Mote isn't signed: choose More info, then Run anyway.

**Linux**: install the Flatpak, which works on any distribution and
updates with your other Flatpaks:

```sh
flatpak install --user https://joaotroxo.github.io/mote/mote.flatpakref
```

Or download `mote-*-linux-x86_64.tar.gz` from the
[latest release](https://github.com/JoaoTRoxo/mote/releases/latest), then:

```sh
tar -xzf mote-*-linux-x86_64.tar.gz
mote-*-linux-x86_64/install.sh
```

The tarball needs GTK 4.16+, libadwaita 1.6+ and libmpv (`gtk4 libadwaita mpv` on
Arch, `libgtk-4-1 libadwaita-1-0 libmpv2` on Debian 13 and Ubuntu 25.04+),
and offers to update itself when there's a new release.

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md#building).

## Using it

Sign in with your server's address and your Jellyfin account, or with
Quick Connect. The [guide](docs/guide.md) has the keyboard shortcuts,
requests, the command line, where Mote keeps its files, and what to do when
something doesn't play.

## Contributing

Bug reports, ideas and pull requests are welcome: see
[CONTRIBUTING.md](CONTRIBUTING.md), and [SECURITY.md](SECURITY.md) to report
a vulnerability privately.

Mote is free software under the [GNU GPL](LICENSE), version 3 or later.
