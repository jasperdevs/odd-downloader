# Commands

Made from the commands themselves. Don't edit it by hand.

`odddownloader` downloads videos and sound from the web.

| Command | |
|---|---|
| [`get`](#get) | Downloads videos, playlists, or only their sound. |
| [`info`](#info) | Shows what a link leads to: sizes, chapters, and subtitles. |
| [`queue`](#queue) | Shows the list of the window. |
| [`add`](#add) | Puts videos into the list of the window, which gets them when it is open. |
| [`pause`](#pause) | Pauses these downloads in the list of the window, or all of them. |
| [`resume`](#resume) | Goes on with them. With a number it also tries again what did not work. |
| [`first`](#first) | Puts a download at the front of the list. |
| [`remove`](#remove) | Takes downloads off the list. Finished files stay. |
| [`clear`](#clear) | Takes everything that is over off the list. The files stay. |
| [`forget`](#forget) | Forgets what was downloaded before. The files stay. |
| [`settings`](#settings) | Shows all settings, shows one, or changes one. |
| [`open`](#open) | Opens the window, with these links in it. |
| [`update`](#update) | Gets the newest OddDownloader and the newest helpers. |
| [`helpers`](#helpers) | Shows the helpers and their versions. |
| [`go-back`](#go-back) | Goes back to the version before this one: yt-dlp, ffmpeg, or deno. |
| [`log`](#log) | Shows what went wrong lately, without links and titles. |
| [`completions`](#completions) | Writes completions for powershell, bash, zsh, or fish. |

Ends with 0 when it is done, 1 when something did not work, 2 when the command is wrong, 3 when nobody said yes, and 130 when it was stopped.

## get

Downloads videos, playlists, or only their sound.

```
odddownloader get LINK...
```

| Option | |
|---|---|
| `--audio mp3\|m4a\|original` | only the sound |
| `--quality HEIGHT` | at most this size, such as 720. best is the largest there is |
| `-o, --output PATH` | where the result goes. - writes to a pipe |
| `--name TEXT` | name the file yourself, when it is a single video |
| `--items NUMBERS` | which videos of a playlist, such as 1-5,8 |
| `--playlist` | all of the playlist, when the link is one video in it |
| `--from TIME` | start here, such as 1:20 |
| `--to TIME` | end here, such as 2:05 |
| `--chapter NAME...` | only this chapter. It can be given more than once |
| `--subtitles LANGUAGES` | put these in, such as en,de |
| `--speed SIZE` | at most so much each second, such as 2MB |
| `--at-once NUMBER` | how many downloads at the same time, 1 to 10 |
| `--sign-in BROWSER` | show the site your sign-ins from this browser, such as firefox |
| `--plain` | leave out the details, the chapters, and the cover |
| `--again` | also what you have already |
| `--files-from FILE` | take the links from this file. - reads a pipe |
| `--dry-run` | show what would happen, and change nothing |
| `--yes` | don't ask, the answer is yes |
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader https://media.w3.org/2010/05/sintel/trailer.mp4
odddownloader https://media.w3.org/2010/05/sintel/trailer.mp4 --audio mp3
odddownloader https://media.w3.org/2010/05/sintel/trailer.mp4 --from 0:40
odddownloader get --files-from links.txt -o Videos --quiet
cat links.txt | odddownloader - --json
```

## info

Shows what a link leads to: sizes, chapters, and subtitles.

```
odddownloader info LINK...
```

| Option | |
|---|---|
| `--playlist` | all of the playlist, when the link is one video in it |
| `--sign-in BROWSER` | show the site your sign-ins from this browser, such as firefox |
| `--files-from FILE` | take the links from this file. - reads a pipe |
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader info https://media.w3.org/2010/05/sintel/trailer.mp4
odddownloader info https://media.w3.org/2010/05/sintel/trailer.mp4 --json
```

## queue

Shows the list of the window.

```
odddownloader queue
```

| Option | |
|---|---|
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader queue
odddownloader queue --json
```

## add

Puts videos into the list of the window, which gets them when it is open.

```
odddownloader add LINK...
```

| Option | |
|---|---|
| `--audio mp3\|m4a\|original` | only the sound |
| `--quality HEIGHT` | at most this size, such as 720. best is the largest there is |
| `--items NUMBERS` | which videos of a playlist, such as 1-5,8 |
| `--playlist` | all of the playlist, when the link is one video in it |
| `--from TIME` | start here, such as 1:20 |
| `--to TIME` | end here, such as 2:05 |
| `--chapter NAME...` | only this chapter. It can be given more than once |
| `--again` | also what you have already |
| `--sign-in BROWSER` | show the site your sign-ins from this browser, such as firefox |
| `--files-from FILE` | take the links from this file. - reads a pipe |
| `-o, --output PATH` | where the result goes. - writes to a pipe |
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader add https://media.w3.org/2010/05/sintel/trailer.mp4 --audio mp3
```

## pause

Pauses these downloads in the list of the window, or all of them.

```
odddownloader pause [NUMBER...]
```

| Option | |
|---|---|
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader pause
odddownloader pause 2
```

## resume

Goes on with them. With a number it also tries again what did not work.

```
odddownloader resume [NUMBER...]
```

| Option | |
|---|---|
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader resume
odddownloader resume 2
```

## first

Puts a download at the front of the list.

```
odddownloader first NUMBER...
```

| Option | |
|---|---|
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader first 4
```

## remove

Takes downloads off the list. Finished files stay.

```
odddownloader remove NUMBER...
```

| Option | |
|---|---|
| `--yes` | don't ask, the answer is yes |
| `--dry-run` | show what would happen, and change nothing |
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader remove 3
odddownloader remove 3 4 --yes
```

## clear

Takes everything that is over off the list. The files stay.

```
odddownloader clear
```

| Option | |
|---|---|
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader clear
```

## forget

Forgets what was downloaded before. The files stay.

```
odddownloader forget
```

| Option | |
|---|---|
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader forget
```

## settings

Shows all settings, shows one, or changes one.

```
odddownloader settings [NAME] [VALUE]
```

| Option | |
|---|---|
| `--yes` | don't ask, the answer is yes |
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader settings
odddownloader settings at-once 3
odddownloader settings folder default
```

## open

Opens the window, with these links in it.

```
odddownloader open [LINK...]
```

| Option | |
|---|---|
| `-h, --help` | show how it works |

```
odddownloader open
odddownloader open https://media.w3.org/2010/05/sintel/trailer.mp4
```

## update

Gets the newest OddDownloader and the newest helpers.

```
odddownloader update
```

| Option | |
|---|---|
| `--check` | only say whether there is something newer |
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader update
odddownloader update --check
```

## helpers

Shows the helpers and their versions.

```
odddownloader helpers
```

| Option | |
|---|---|
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader helpers
```

## go-back

Goes back to the version before this one: yt-dlp, ffmpeg, or deno.

```
odddownloader go-back [HELPER]
```

| Option | |
|---|---|
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
odddownloader go-back
odddownloader go-back ffmpeg
```

## log

Shows what went wrong lately, without links and titles.

```
odddownloader log
```

| Option | |
|---|---|
| `-h, --help` | show how it works |

```
odddownloader log
```

## completions

Writes completions for powershell, bash, zsh, or fish.

```
odddownloader completions SHELL
```

| Option | |
|---|---|
| `-h, --help` | show how it works |

```
odddownloader completions powershell >> $PROFILE
odddownloader completions bash > ~/.local/share/bash-completion/completions/odddownloader
odddownloader completions zsh > ~/.zfunc/_odddownloader
odddownloader completions fish > ~/.config/fish/completions/odddownloader.fish
```

## Settings

| Name | In the window | It can be |
|---|---|---|
| `folder` | Folder | a folder, or default |
| `at-once` | Downloads at the same time | a number from 1 to 10 |
| `speed-limit` | Speed limit | a size for each second such as 2MB, or off |
| `details` | Details | on or off |
| `cover` | Cover | on or off |
| `chapters` | Chapters | on or off |
| `subtitles` | Subtitles | on or off |
| `subtitle-languages` | Languages | short codes such as en,de |
| `playlist-folders` | A folder for each playlist | on or off |
| `sign-in` | Use the sign-in of my browser | off, brave, chrome, chromium, edge, firefox, opera, safari, vivaldi, whale |
| `daily-yt-dlp` | Use the daily yt-dlp when needed | on or off |
| `keep-going` | Keep going when the window is closed | on or off |
| `tell-when-done` | Tell me when a download is done | on or off |
| `scale` | UI scale | a number from 80 to 140 |
| `animations` | Disable animations | on or off |
| `look-for-updates` | Look for updates when it starts | on or off |
| `show-news` | Show what's new after an update | on or off |
| `terminal` | Use in the terminal | on or off |

## Options for yt-dlp

Everything behind `--` goes on to yt-dlp, and wins over what OddDownloader would do:

```
odddownloader LINK -- --sponsorblock-remove sponsor
```

These can be passed on: `--abort-on-unavailable-fragments`, `--audio-multistreams`, `--audio-quality`, `--buffer-size`, `--check-formats`, `--concurrent-fragments`, `--convert-subs`, `--convert-thumbnails`, `--embed-info-json`, `--embed-subs`, `--extractor-args`, `--extractor-retries`, `--force-ipv4`, `--force-ipv6`, `--force-keyframes-at-cuts`, `--format`, `--format-sort`, `--fragment-retries`, `--http-chunk-size`, `--max-filesize`, `--max-sleep-interval`, `--merge-output-format`, `--min-filesize`, `--parse-metadata`, `--postprocessor-args`, `--prefer-free-formats`, `--recode-video`, `--referer`, `--remove-chapters`, `--remux-video`, `--replace-in-metadata`, `--retries`, `--retry-sleep`, `--sleep-interval`, `--sleep-requests`, `--sleep-subtitles`, `--socket-timeout`, `--sponsorblock-mark`, `--sponsorblock-remove`, `--sub-format`, `--sub-langs`, `--throttled-rate`, `--video-multistreams`, `--write-auto-subs`, `--write-subs`.

Others are left out: OddDownloader names and moves the files itself, never starts other programs for a link, takes no passwords, and does not hide who is downloading.

## JSON

With `--json` every result is one object on a line of its own. These names stay as they are. New ones may come. What is not known is left out.

### `get`: one line for each file, and one for each link that did not work

| Field | |
|---|---|
| `link` | The page it came from |
| `title` | Its title |
| `output` | The whole path of the file |
| `bytes` | Its size |
| `seconds` | How long the video is |
| `alreadyThere` | `true` when you had it, and nothing was downloaded |
| `error` | A short word, only when it did not work |
| `message` | The same as a sentence. It can change |
| `detail` | What yt-dlp said |

### `get --dry-run`: one line for each video

| Field | |
|---|---|
| `link` | The page |
| `title` | Its title |
| `folder` | Where it would go |
| `quality` | What would be downloaded |
| `bytes` | About how large it is, when the site says so |
| `seconds` | How long the video is |
| `alreadyThere` | `true` when you have it |

### `info`: one line for each link

| Field | |
|---|---|
| `link` | The page |
| `title` | The title of the video or the playlist |
| `site` | The site |
| `by` | Who made it |
| `seconds` | How long it is |
| `live` | `no`, `live-now`, `not-started`, or `just-ended` |
| `videos` | For a playlist: `number`, `title`, `link`, `seconds` |
| `qualities` | `height`, `framesPerSecond`, `codec`, `bytes`, `playsEverywhere` |
| `chapters` | `title`, `start`, `end` |
| `subtitles` | Codes of the languages |
| `error` | A short word, only when it did not work |
| `message` | The same as a sentence |
| `detail` | What yt-dlp said |

### `queue`, `add`, `pause`, `resume`, `first`, `remove`, `clear`: one line for each download

| Field | |
|---|---|
| `number` | Its place in the list |
| `id` | Its name, which stays the same when others go. Every command takes it instead of the number |
| `state` | `waiting`, `running`, `paused`, `done`, or `problem` |
| `title` | The title |
| `link` | The page |
| `folder` | Where it goes |
| `progress` | From 0 to 1, while it runs |
| `bytesPerSecond` | How fast it is |
| `secondsLeft` | How long it still takes |
| `files` | The whole paths, when it is done |
| `error` | A short word |
| `message` | The same as a sentence |

### `settings`: one line for each setting

| Field | |
|---|---|
| `name` | What you type |
| `value` | What it is now |
| `title` | What the window calls it |
| `values` | What it can be |

### `update`, `helpers`, `go-back`: one line for the app and each helper

| Field | |
|---|---|
| `name` | `OddDownloader`, `yt-dlp`, `FFmpeg`, or `Deno` |
| `version` | The one that is here |
| `before` | The one before it |
| `newest` | The newest there is |
| `isNew` | `true` when it was just updated |

### The words in `error`

| Word | |
|---|---|
| `unknown` | This did not work |
| `private` | This video is private |
| `removed` | This video is gone |
| `needs-sign-in` | The site wants you to sign in |
| `not-in-country` | Not available in your country |
| `protected` | This video is copy-protected |
| `not-supported` | No video found on this page |
| `nothing-there` | There is no video here |
| `site-changed` | The site has changed |
| `too-many-requests` | The site wants a break |
| `refused` | The site refused the download |
| `no-network` | No connection to the site |
| `disk-full` | Not enough space |
| `cannot-write` | The file could not be saved |
| `helper-missing` | A part could not be downloaded |
| `helper-broken` | The file could not be finished |
| `live-now` | This is still live |
| `not-started` | This has not started yet |
| `format-gone` | This quality is gone |
| `browser-locked` | Your browser keeps its sign-in locked |
| `bad-link` | This is not a link to a page |
| `no-such-item` | The playlist has no video with this number |
| `no-such-chapter` | The video has no chapter with this name |
