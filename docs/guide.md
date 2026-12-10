# Using Mote

- [Signing in](#signing-in)
- [Keys](#keys)
- [Requests and Discover](#requests-and-discover)
- [Command line](#command-line)
- [Appearance](#appearance)
- [Files](#files)
- [Troubleshooting](#troubleshooting)

## Signing in

Sign in with your server's address (`jellyfin.example.com`, or
`192.168.1.5:8096` at home) and your Jellyfin account, or with Quick Connect
from a device that's signed in.

## Keys

| Key | |
| --- | --- |
| Ctrl+F | Search |
| Ctrl+, | Appearance (theme, dark/light, custom CSS) |
| F5 | Reload the page (on Home, the tab) |
| Alt+1 / Alt+2 | Home / Discover |
| Menu, Shift+F10 | A card's menu |
| Space, K, click | Pause |
| ← / → | Back / forward 5 s |
| J / L | Back / forward 10 s |
| ↑ / ↓ | Volume |
| F, F11, double-click | Fullscreen |
| S / A | Subtitle / audio menu |
| M | Mute |
| N / P | Next / previous episode |
| Esc | Leave fullscreen, then go back |

Right-click any card to play it from the beginning, go to its show, or mark
it watched.

Skipping intros, recaps and credits needs the server to know where they are,
from the [Intro Skipper](https://github.com/intro-skipper/intro-skipper)
plugin or Jellyfin's media segments. Without a credits segment, the next
episode's countdown starts at the end of the video.

## Requests and Discover

Mote requests what isn't in the library through
[Seerr](https://github.com/seerr-team/seerr) (Jellyseerr or Overseerr).
Signing in to Mote with your password signs in to Seerr too, if it's found;
otherwise sign in from Home's menu or the Discover tab with your Jellyfin
password, once. Mote keeps Seerr's session, not the password. It looks for
Seerr at `requests.`, `request.`, `seerr.`, `jellyseerr.` or `overseerr.` on
your server's domain, then on the Jellyfin machine at port 5055, and the
sign-in dialog can change that.

- **Search**: what the search finds through Seerr that isn't in the library
  shows under the library's results. A title's **＋** requests it (a movie
  after a yes, a show after picking its seasons) and turns into a
  **Requested** badge; the title itself opens its page.
- **Discover**, the tab next to Home (Alt+2), shows what isn't in the
  library yet: a carousel of what's trending, Top Picks for You and Because
  You Watched … from what you've watched lately, then Trending, Popular
  Movies, Popular Shows and Coming Soon. All, Movies and Shows narrow it
  down, and the last two add genres to browse. It's kept for half an hour;
  F5 fetches it again.
- **On the Way**, on Home and at the top of the library it'll land in
  (anime in a library named "Anime", if there is one), shows what's coming
  and how its download is going, which Seerr hears from Radarr and Sonarr
  every minute. Each has a page with its request's state, each episode's
  download and the cast, and Open in Library once it's there.
- **Subtitles**: missing ones can be requested from the player, with
  **Request Subtitles…** in its subtitle menu. It opens a subtitle issue in
  Seerr, and needs Seerr's Report Issues permission. The issue's message
  ends with the language's code for Bazarr in brackets (`Requesting
  subtitles in Portuguese [pt].`), for a script on the server to fulfil it.

## Command line

```sh
mote continue             # what you were watching: resume it, or the next
                          # episode of the show you finished one of
mote play frieren         # a movie or episode, or a show's next episode
mote open la la land      # a movie's or show's page
mote search frieren       # "description<TAB>ID" lines
mote list continue        # also next-up, latest; --json for scripts
mote list requests        # what's on its way through Seerr, and how far along
```

Tab completes the commands, and in `play` and `open` the movies and shows
on your server (`mote play fri` Tab → `mote play Frieren: Beyond Journey's
End`; with nothing typed, what you're watching). `install.sh` sets it up for
bash and fish; for zsh, add `fpath+=(~/.local/share/zsh/site-functions)` to
`~/.zshrc` before `compinit`. Or load it from the shell's startup file:
`source <(mote completions bash)` or `zsh`, or `mote completions fish |
source`.

`continue`, `play` and `open` use the window that's open, if there is one
(on Windows, they open a window of their own); `search` and `list` print. A
name can also be an ID from `search` or `list`. To put `continue` on a key,
give the shortcut the full path, such as `/home/you/.local/bin/mote continue`:

- **KDE Plasma**: System Settings → Keyboard → Shortcuts → Add New → Command
- **GNOME**: Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts
- **Sway, Hyprland and other compositors**: a `spawn` or `exec` binding
- **Windows**: a shortcut to `mote.exe continue`, with a Shortcut key in its
  Properties

## Appearance

Ctrl+, (or Home's menu → Appearance…) switches between Dark, Light and the
system's style, and between six themes. For more, Edit there makes
`~/.config/mote/style.css`, a stylesheet of your own that Mote loads on top
of its own, and the button next to it reloads it.

## Files

- `~/.config/mote/session.json`: the sign-in (readable only by you)
- `~/.config/mote/seerr.json`: the Seerr session (readable only by you)
- `~/.config/mote/settings.json`: the last server, the volume, Seerr's
  address, the theme
- `~/.config/mote/style.css`: custom CSS, if you make one
- `~/.config/mote/mpv/mpv.conf`: mpv settings of your own, if you make one
- `~/.cache/mote/images`: the poster cache

On Windows the first five are in `%LOCALAPPDATA%\mote`, and the poster cache
in `%LOCALAPPDATA%\Microsoft\Windows\INetCache\mote`. The setup installs
Mote itself in `%LOCALAPPDATA%\io.github.joaotroxo.Mote`.

When it starts, Mote asks GitHub for its latest release, to update or to say
there's a new one. The first time it opens after an update, it shows what's
new: a line for each change, from the releases' notes in its AppStream
metadata. It keeps the version in `settings.json` (`last_version`), so it
only does once.

## Troubleshooting

- **Playback stutters**: Mote streams the original file, so playing it needs
  as much bandwidth as the file's bitrate, from the server's upload to your
  connection. A 4K remux can need 60–100 Mbit/s.
- **Nothing plays, or the wrong tracks**: `MOTE_MPV_LOG=all=v mote` prints
  mpv's log, and `MOTE_MPV_OPTIONS="hwdec=no,sid=1"` passes it options of
  your own (or put them in `mpv.conf`). On Windows, started from its icon,
  Mote writes its messages and mpv's warnings to
  `%LOCALAPPDATA%\mote\mote.log` instead. Please include the log when you
  [report a problem](https://github.com/JoaoTRoxo/mote/issues).
- **Windows says it protected your PC**: Mote isn't signed. Choose More
  info, then Run anyway.
