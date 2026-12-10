# Changelog

All notable changes to Mote (formerly Jelly) are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Mote uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- A Flatpak, from Mote's own repository: `flatpak install --user
  https://joaotroxo.github.io/mote/mote.flatpakref`, or the `.flatpak` file
  on each release.

## [0.8.1] - 2026-12-10

### Added

- Packaging for Flathub, WinGet (`JoaoTRoxo.Mote`) and the AUR
  (`mote-player`, `mote-player-bin`). The Flatpak leaves updates to
  Flatpak, so it doesn't say when there's a new release.

### Changed

- Appearance shows the stylesheet's path from your home folder
  (`~/.config/mote/style.css`).

### Removed

- Moving Jelly's settings and sign-in into Mote's folders, which 0.8.0 did
  once. Coming straight from Jelly 0.7.1, sign in again.

## [0.8.0] - 2026-12-09

### Added

- **Appearance & custom themes** (Home menu → Appearance…, or `Ctrl+,`):
  - Switch between Dark, Light, and System color schemes and 6 built-in themes
    (**Mote**, **System**, **Gold**, **Cobalt**, **Ember**, **Sage**) with
    live preview.
  - Optional user stylesheet at `~/.config/mote/style.css` (Windows:
    `%LOCALAPPDATA%\mote\style.css`), with Edit (generates a starter template)
    and live Reload buttons right in Appearance.

### Changed

- **Renamed the app from Jelly to Mote**, with a new application icon and
  matching monochrome obsidian-and-porcelain theme palette.
  - Binary, App ID, and release packages are now `mote` and
    `io.github.joaotroxo.Mote`.
  - Config and cache directories moved from `~/.config/jelly` /
    `~/.cache/jelly` to `~/.config/mote` / `~/.cache/mote` (on Windows,
    `%LOCALAPPDATA%\mote` and `%LOCALAPPDATA%\Microsoft\Windows\INetCache\mote`,
    with the setup installed in `%LOCALAPPDATA%\io.github.joaotroxo.Mote`).
    Existing `jelly` config and cache folders are moved automatically on first
    launch so you stay signed in.
  - Environment variables renamed from `JELLY_*` to `MOTE_*`
    (`MOTE_MPV_LOG`, `MOTE_MPV_OPTIONS`, `MOTE_UPDATE_FEED`).
  - **Upgrading from Jelly 0.7.1:** because the package ID and release filenames
    changed, automatic in-place updates from `0.7.1` won't apply—install Mote
    `0.8.0` directly (`install.sh` on Linux or `mote-windows-setup.exe` on
    Windows) and remove the old Jelly install. Automatic updates resume from
    `0.8.0` onward.

## [0.7.1] - 2026-12-08

### Added

- Discover, a tab next to Home (Alt+1 and Alt+2 switch between them; in a
  narrow window the tabs are at the bottom), for movies and shows that
  aren't in the library yet, from Seerr: a carousel of what's trending,
  Top Picks for You and "Because You Watched …" shelves from what you've
  watched lately, then Trending, Popular Movies, Popular Shows and Coming
  Soon. An All / Movies / Shows filter narrows it down, and Movies and Shows
  have genres to browse, each with a page that loads more as you scroll.
  It's kept for half an hour, so switching tabs is instant and keeps your
  place; F5 or Refresh fetches it again. It shows empty shelves while it
  loads, and asks to sign in to Seerr when you aren't (or the sign-in ended).
- A ＋ on the cards of what can be requested (in Discover, the search,
  genre pages and More Like This), widening to "＋ Request" on hover: it
  requests the title where it is, and turns into a gold "Requested" badge
  without reloading or scrolling the page. Whatever you request shows as
  requested everywhere straight away.
- A title's Seerr page, opened from Top Picks or Because You Watched, says
  why it was recommended.
- Card menus open from the keyboard too, with the Menu key or Shift+F10.

### Changed

- Home shows what's in your library and On the Way; the recommendations
  from Seerr moved to Discover.
- Signing in to Seerr and out of it moved to Home's menu, from the search
  page.
- When signing in to Jellyfin finds Seerr but can't sign in to it too,
  Jelly keeps Seerr's address, so Discover offers to sign in.

### Fixed

- Home says "Nothing here yet" when the server has no libraries for the
  account, instead of staying blank.

## [0.7.0] - 2026-12-08

### Added

- Discover recommendations on Home (from Seerr) for movies and shows not in
  the library yet: Recommended for You (based on recent watch history),
  Trending, Popular Movies, and Popular Shows, plus More Like This on Seerr
  title pages. Click any title to view and request it, or right-click a card
  to request it straight away.

### Fixed

- Signing out and switching to a different Jellyfin server now signs out of
  the previous server's Seerr and clears its saved Seerr address, so the new
  server no longer signs back into the old Seerr or shows its "On the Way"
  requests. Signing out of Seerr on the search page now clears the saved
  address and updates Home as well.

## [0.6.4] - 2026-11-26

### Fixed

- Reduced flicker when entering and leaving fullscreen on Windows by
  syncing with DWM, preserving window pixels across the resize, and
  skipping GTK4's intermediate unmaximized resize when maximized.

## [0.6.3] - 2026-11-26

### Fixed

- Pressing Space (or other player keys) while watching a show started from
  Home no longer activates hidden buttons on the Home page (such as Search
  or the menu) after the player controls hide.

## [0.6.2] - 2026-11-26

### Fixed

- On Windows, exiting player fullscreen from a maximized window now stays
  maximized reliably without flashing the unmaximized window size.

## [0.6.1] - 2026-11-25

### Changed

- Going back from the player after starting a show or movie from Home (or
  a right-click menu) now opens its page instead of returning straight to
  Home.

### Fixed

- Dragging over selected subtitle text no longer starts a text drag whose
  floating preview could stay stuck on screen on Windows.
- Exiting player fullscreen (or leaving the player while fullscreen) now
  restores a maximized window instead of shrinking it back to windowed size,
  and leaves an already-fullscreen window as it was.

## [0.6.0] - 2026-11-24

### Added

- Hovering over text subtitles (first or second) lets you select and copy
  them as text with Ctrl+C or the right-click menu.

### Changed

- Continue Watching and Next Up on Home are merged into a single Continue
  Watching shelf, ordered by when each title or show was last watched.
- What's New is short: a line for each change, under New and Adjustments,
  in place of these notes in full. The lines are each release's notes in
  the AppStream metadata, which software centres show too.

### Fixed

- The player window can now be moved when not fullscreen (dragging its top
  bar or the video itself), and shows window controls in the top bar.

## [0.5.0] - 2026-11-11

### Added

- Second subtitles, smaller and just above the first ones at the bottom of
  the video, to read two languages at once (Japanese and English, say): pick
  them under Second Subtitles in the subtitle menu. They follow the first
  ones' size and place, whatever their style, and over black borders. They
  can be any text subtitles, not pictures (PGS, DVD's), which mpv draws
  where the first ones are. Like the others, they're picked again in the
  show's other episodes, and kept in `settings.json`. While they're on, the
  subtitles no longer change with the audio's language: the two were
  picked to go together.
- Request Subtitles… at the bottom of the player's subtitle menu: pick a
  language, and whether it's for the whole show, the season or the episode,
  and it goes to the server as a subtitle issue in Seerr on that show or
  movie. The menu now opens for videos without subtitles too. Accounts need
  Seerr's Report Issues permission for this, which Seerr doesn't give by
  default.
- What's New: the first time Jelly opens after an update, a window shows
  what the new version adds and what it adjusts (these notes). Not on the
  first start, and only once.

### Changed

- The player's controls no longer cover the subtitles. While they're shown,
  as they are all the time the video is paused, the subtitles move up above
  the seek bar and buttons, second subtitles with them (or, at the top of
  the video, down below the title), and they go back once the controls
  hide. ASS signs stay where they are, and subtitles drawn in the video's
  picture (ASS, PGS) move only as far as its black borders don't already
  keep them clear.
- The player uses far less memory: about 450 MB while playing a 1080p
  video, where it used 650 to 750 MB. It keeps a minute of the video ahead
  (at most 150 MiB) and 32 MiB behind, where it kept up to 300 MiB and
  100 MiB. A `demuxer-max-bytes` or `cache-secs` in `mpv.conf` still asks
  for more.
- The player's controls hide after 1.5 s without the pointer moving, where
  they waited 3 s.

### Fixed

- The arrow keys in the audio and subtitle menus only move, and Enter or
  Space picks: they picked each track they went past. After a pick, the
  menu stays on it.
- On Linux, Jelly no longer grows by hundreds of MB with each video played
  (it passed 1.5 GB after five), and it gives the memory back when the
  player closes.

## [0.4.1] - 2026-10-26

### Changed

- The player no longer has buttons to go back 10 s and forward 30 s, which
  cluttered its controls: J and L still go back and forward 10 s, and the
  arrows 5 s.

### Fixed

- A and S work with a menu open, as meant: A closes the audio menu, and
  opens it in place of the subtitle menu (S likewise). An open menu kept the
  keys to itself.
- The audio button is white like the others with icon themes that have no
  monochrome music note, such as KDE's Breeze, which drew it in a fixed
  blue-grey. Jelly now brings its own.

## [0.4.0] - 2026-10-25

### Added

- A button to go back to the previous episode, next to the next episode's
  (or P).
- The audio and subtitles picked in an episode are picked again in the
  show's other episodes: the same language, and the same track among
  several in it ("Dialogue" rather than "Signs/Songs"). They're kept per
  show in `settings.json`.
- Switching the audio to another language turns on the subtitles for all
  the dialogue in the language you were listening to (from an English dub
  to Japanese: the English "Dialogue" ones), and switching back to the
  episode's own audio puts its own subtitles back.
- On Linux, Jelly installed with `install.sh` updates itself: the notice of
  a new release has an Update button, which installs it in the same place,
  then Restart Now.

### Changed

- A simpler seek bar: a line filled up to where the video is, with a dot
  there only while the pointer is on it, in place of the large knob.
- A and S open the audio and subtitle menus, on the track playing (the
  arrows and Enter pick one), instead of switching to the next track.
- The credits get a Skip Outro button, like Skip Intro. Once they're over
  (or at the end of the video, when the server doesn't know where they
  are), a screen shows the next episode and counts down 10 s to it, with
  Play Now and Cancel. Clicking into the credits on the seek bar no longer
  plays the next episode straight away.

### Fixed

- The time shown over the seek bar follows the pointer, and leaves out
  chapters that are only numbered ("Chapter 01"): a chapter shows only
  when it has a name.
- Blu-ray and DVD subtitles no longer go missing after a seek with
  hardware decoding: going back a few seconds often left the line on
  screen out until the next one.
- The Skip Intro button's text is dark, not white on white, and
  the audio button is no longer greyed out when there's a single track.
- The player's keys work as soon as it opens. Until an arrow key moved the
  focus onto one of its buttons, no other key did anything (and again after
  picking a track in a menu).

## [0.3.0] - 2026-10-23

### Added

- A Windows setup, `jelly-windows-setup.exe`, that installs Jelly for the
  user alone, with shortcuts, and keeps it up to date: a new release
  downloads in the background and starts the next time Jelly does (or right
  away, from the notice).
- Everywhere else (Linux, the Windows zip), Jelly says when there's a new
  release, with a link to it.

## [0.2.0] - 2026-10-23

### Added

- Tab completion in bash, zsh and fish, for the commands and for the movies
  and shows on your server in `play` and `open`. `install.sh` and the Linux
  tarball include it, and `jelly completions SHELL` prints it.
- Signing in with a password signs in to Seerr too, with the same account,
  when Jelly finds Seerr next to the Jellyfin server.

### Changed

- The Windows folder no longer shows a few hundred DLLs: the app and its
  libraries moved into `runtime`, and the `jelly.exe` next to it starts the
  app, with the same command line.

### Fixed

- The Windows release no longer includes Mesa's `opengl32.dll`, which Windows
  used in place of the graphics card's own OpenGL driver (rendering through
  Direct3D 12 instead), and the 175 MB of Mesa and LLVM it brought along.

## [0.1.0] - 2026-10-23

The first release.

### Added

- Home: a carousel of new titles, Continue Watching and Next Up (click to
  resume straight away), the libraries, and what's new in each.
- Libraries, search (Ctrl+F), and pages for movies and shows: what they play
  in (4K, Dolby Vision, Atmos…), seasons and episodes, cast, and similar
  titles. Right-click a card to play from the beginning, go to its show, or
  mark it watched or unwatched.
- Playback with mpv: every file plays as it is, with hardware decoding, so
  the server never transcodes. It resumes where you left off on any device,
  picks audio and subtitles by your Jellyfin language settings, reports
  progress back, offers to skip intros and recaps, counts down to the next
  episode over the credits, marks chapters on the seek bar, and shows when
  it will end.
- Requests through Seerr (Jellyseerr or Overseerr): what search finds that
  isn't in the library, a page for each with its request and downloads, and
  On the Way on Home and in the library it'll land in.
- Sign-in with a password or Quick Connect.
- A command line: `continue`, `play`, `open`, `search`, `list` (with
  `--json`) and `version`.
- Releases for Linux (a tarball that uses the system's GTK, libadwaita and
  libmpv) and Windows (a folder that runs without installing anything).

[Unreleased]: https://github.com/JoaoTRoxo/mote/compare/v0.8.1...HEAD
[0.8.1]: https://github.com/JoaoTRoxo/mote/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/JoaoTRoxo/mote/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/JoaoTRoxo/jelly/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/JoaoTRoxo/jelly/compare/v0.6.4...v0.7.0
[0.6.4]: https://github.com/JoaoTRoxo/jelly/compare/v0.6.3...v0.6.4
[0.6.3]: https://github.com/JoaoTRoxo/jelly/compare/v0.6.2...v0.6.3
[0.6.2]: https://github.com/JoaoTRoxo/jelly/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/JoaoTRoxo/jelly/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/JoaoTRoxo/jelly/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/JoaoTRoxo/jelly/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/JoaoTRoxo/jelly/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/JoaoTRoxo/jelly/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/JoaoTRoxo/jelly/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/JoaoTRoxo/jelly/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JoaoTRoxo/jelly/releases/tag/v0.1.0
