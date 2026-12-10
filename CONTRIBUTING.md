# Contributing to Mote

Thanks for helping. Bug reports and ideas go in
[GitHub Issues](https://github.com/JoaoTRoxo/mote/issues); for anything
bigger than a fix, open an issue first so we can agree on the approach before
you spend time on it. Security problems go through [SECURITY.md](SECURITY.md)
instead, privately.

## Building

You need Rust (the version in `rust-toolchain.toml`, which rustup installs by
itself), and GTK 4.16+, libadwaita 1.6+ and libmpv with their development
files:

```sh
sudo pacman -S rust gtk4 libadwaita mpv                            # Arch
sudo apt install cargo libgtk-4-dev libadwaita-1-dev libmpv-dev    # Debian, Ubuntu
```

`./install.sh` builds Mote and installs it for you (`PREFIX=DIR` elsewhere),
like a release's tarball does. To work on it:

```sh
cargo run                      # the app
cargo run -- --play FILE       # play a local file, without a server
cargo test
```

`MOTE_MPV_LOG=all=v` prints mpv's log, and `MOTE_MPV_OPTIONS="sid=1,hwdec=no"`
passes mpv options of your own.

`tools/screenshot.sh NAME [ARGS]` saves `target/screenshots/NAME.png` from a
private GTK Broadway display, without touching your desktop (its options are
in `src/shot.rs`, which only the `screenshot` feature builds). Broadway has
no OpenGL, so it can't show video.

On Windows, build in an [MSYS2](https://www.msys2.org) UCRT64 shell:

```sh
pacman -S zip mingw-w64-ucrt-x86_64-{rust,gtk4,libadwaita,mpv,pkgconf,ntldd,librsvg,webp-pixbuf-loader}
cargo build --release
tools/windows-bundle.sh        # target/windows/Mote, which runs outside MSYS2
```

The setup is made from `target/windows/setup` with Velopack's `vpk pack`, as
in the [Windows package workflow](.github/workflows/windows-package.yml),
which also installs it and updates it. An installed Mote takes its updates
from GitHub's releases, or from `MOTE_UPDATE_FEED` (a folder or address
with a `releases.win.json`) for testing.

## The code

- `src/api.rs`: the Jellyfin API client (blocking; the UI calls it off the
  main thread through `ui::run`)
- `src/seerr.rs`: the Seerr client
- `src/mpv.rs`: the libmpv bindings, its client API and its OpenGL render API
- `src/update.rs`: updating the Windows setup's Mote (through Velopack),
  and saying there's a new release anywhere else
- `src/cli.rs`: the command line, and `src/completion.rs` its completion in
  bash, zsh and fish (the scripts, in `data/completions/`, ask
  `mote __complete` what comes next)
- `src/bin/mote-launcher.rs`: the Windows release's `mote.exe`, which
  starts the app in its `runtime` folder
- `src/session.rs`: the saved sign-ins and settings
- `src/images.rs`: posters, fetched off the main thread and cached
- `src/ui/`: the window and its pages; `src/ui/player/` is the player and
  `src/ui/request/` the Seerr pages

Keep files under about 1,000 lines and functions under about 100: split them
by what they do when they grow. Follow what the code around a change already
does, in naming, comments and how it's put together.

## Checks

CI runs these on every pull request, and they need to pass:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
```

It also builds with the oldest supported Rust (`rust-version` in
`Cargo.toml`), validates the desktop entry and AppStream metadata, and builds
and starts the Linux and Windows packages. For a change you can see, also run
the app and try it; say in the pull request what you tried, and on what
(distribution or Windows version, desktop, GPU).

## Commits and pull requests

- One topic per pull request, on its own branch.
- Commit messages and pull request titles follow
  [Conventional Commits](https://www.conventionalcommits.org): `feat(player):
  …`, `fix(windows): …`, `refactor(request): …`, `docs: …`, `build: …`,
  `ci: …`, `chore(deps): …`. The summary says what changes, in the present
  tense; the body says why, when it isn't obvious.
- Reference the issue: `Closes #N` when the pull request finishes it,
  `Refs #N` otherwise.
- Add what users would notice to `CHANGELOG.md`, under Unreleased.

## Releases

1. In a pull request, move CHANGELOG.md's Unreleased entries under a new
   `## [X.Y.Z] - YYYY-MM-DD` heading (and update the links at its end), set
   `version` in `Cargo.toml` (then `cargo build`, for `Cargo.lock`), and add
   the release to `data/io.github.joaotroxo.Mote.metainfo.xml`. Its
   description is what Mote's What's New shows after the update: a short
   line for each change, saying only what was done ("Memory usage
   improved"), in a `<ul>` under `<p>New</p>` and under `<p>Adjustments</p>`.
   `tools/release-check.sh vX.Y.Z` checks they agree. If `Cargo.lock`
   changed since the last release, also run `tools/flatpak.sh sources` (see
   Packages below); the check fails otherwise.
2. After it's merged, tag that commit on `main` with an annotated tag, and
   push it:

   ```sh
   git tag -a vX.Y.Z -m "Mote X.Y.Z"
   git push origin vX.Y.Z
   ```

3. The [Release workflow](.github/workflows/release.yml) checks the version
   again, runs the checks, builds the Linux tarball, the Windows zip and the
   Windows setup with its update packages, starts them, and publishes them
   with their SHA-256 checksums and the changelog's notes. Installed copies
   of Mote then update to it. Running the workflow by hand builds the packages
   without publishing.

## Packages

What else packages Mote lives in `packaging`, with a script in `tools` for
each:

- **Flatpak** (`packaging/flatpak`): `tools/flatpak.sh` builds it from the
  checkout in Flathub's builder image (with Docker) and runs Flathub's
  linter. The build is offline, from the crates listed in
  `cargo-sources.json`: `tools/flatpak.sh sources` regenerates it from
  `Cargo.lock` (it needs `uv`). After each release, the
  [Flatpak workflow](.github/workflows/flatpak.yml) builds it, signs it with
  the `FLATPAK_GPG_KEY` secret (key `B3BF0979DBA0F989A83ED15B4F9D8DF39F7468FB`),
  puts the bundle on the release and publishes Mote's Flatpak repository on
  GitHub Pages, which installed copies update from. Running it by hand
  publishes a release that's out already. Mote isn't on Flathub: its rules
  don't take AI-written manifests.
- **The AUR** (`packaging/aur`): `mote-player`, built from the source, and
  `mote-player-bin`, from the release's tarball. (The AUR's `mote` is
  another program.) `tools/aur.sh vX.Y.Z` makes them for a release in
  `target/aur`, where `makepkg` tries them; the Release workflow publishes
  them with `tools/aur.sh vX.Y.Z publish` once the repository has an
  `AUR_SSH_KEY` secret.
- **WinGet** (`JoaoTRoxo.Mote`, the Windows setup): `tools/winget.sh vX.Y.Z`
  writes a release's manifests in winget-pkgs' layout. The Release workflow
  sends each release to winget-pkgs with wingetcreate once the repository
  has a `WINGET_TOKEN` secret.

## License

By contributing, you agree that your contributions are licensed under the
[GNU General Public License](LICENSE), version 3 or later, like the rest of
Mote.
