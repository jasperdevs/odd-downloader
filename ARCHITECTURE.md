# How OddDownloader is built

```
src/OddDownloader.Engine         links, yt-dlp, helpers, list of downloads. No window, no platform code.
src/OddDownloader.Cli            the command line
src/OddDownloader                the window, and the app for Windows (WPF)
src/OddDownloader.Desktop        the same window for Linux and macOS, on OddSnap's toolkit
src/OddDownloader.Toolkit        OddSnap's toolkit, compiled from the submodule
src/OddDownloader.Tests          engine and command line, against recorded yt-dlp output
src/OddDownloader.Desktop.Tests  every window in the look of both systems, in memory
src/OddDownloader.Windows.Tests  every window of the Windows version, in memory
external/odd-snap                OddSnap, pinned. See docs-internal/SHARED-CODE.md
```

The version number is in `Directory.Build.props`, and nowhere else.

## A download

1. `LinkReader` finds links in whatever was pasted. Only `http` and `https` get through.
2. `Fetcher.LookUpAsync` runs `yt-dlp --dump-single-json`, and `MediaInfo` reads the answer.
3. `ChoiceMaker` turns the formats into the few choices a person sees, with sizes. At each height it prefers H.264 and AAC.
4. `DownloadQueue` runs a few at once. Each job works in its own folder under the data folder, and the finished file is moved to where it belongs. A name that is taken gets a number. Nothing is ever overwritten.
5. When it fails, `FailureReader` turns the output into one of about twenty reasons, each with a sentence and a remedy.

### Without waiting twice

Starting yt-dlp takes about half a second, and asking a large site several more. So:

- One yt-dlp is started ahead when somebody comes to the window, and another one while a link is looked up. It waits where it reads its options (`--config-locations -`), and gets them as text (`ProgramRunner`). After a minute without work it ends, because it takes 60 MB. It also ends when the app does, however that happens.
- A download gets what yt-dlp said about the link a moment before (`--load-info-json`, `Answers`), so the site is not asked again. That is only in memory for five minutes, never with a sign-in, and only a moment in the work folder. When it does not work, the download asks the site as usual.

## The first page

`ChoicesCard` writes what is chosen into the settings, and `Preferences.ToChoice` makes the `DownloadChoice` of every new link from them. So the page, a preset, a followed list, and the command line all choose the same way.

With Auto, a `LinkCard` keeps the choices from the moment the link came in, goes away as soon as it knows the video, and the download is in the list. `OpenLinks` writes down every link until then, so closing the window loses none. A playlist always asks which videos. `ManyCard` looks at many links, two at a time, and `FoundCard` shows what a search found.

`Following` keeps the playlists and channels somebody follows. While the app is open it looks at them every 6 hours, and new videos go into the list. `Converter` makes other kinds of files with FFmpeg, also into a temporary file first. `NamePattern` fills in a pattern for names after the download, so nothing of it reaches yt-dlp.

## Safety

- Programs are started directly, never through a shell. Links come after `--`, so none can be read as an option. Titles never go through yt-dlp's file name templates: it writes to a fixed name, and OddDownloader names the file.
- yt-dlp runs with `--ignore-config`, without plugins and without `--exec`.
- Sign-ins of a browser are used only when someone has turned that on, through yt-dlp's own option. They are not copied, kept or logged.
- The log has no links and no titles. Of a problem it keeps the kind and the place in the program, not the message, which can hold a path.

## Helpers

yt-dlp, FFmpeg, and Deno are in `tools/` in the data folder, one folder for each version. In the window nothing is fetched before somebody presses "Download", in the first start (`StartWindow`) or beside the downloads (`HelperRow`). Until then, links wait (`Services/Helpers.cs`). The command line fetches them when they are first needed. `ToolStore` gets them over HTTPS from their makers, and checks the SHA-256 before anything is unpacked. For yt-dlp it also checks the signature of the list of checksums, with the key in `Tools/Keys`. A new version is started once before it is used, the last good one is kept, and OddDownloader goes back to it when the new one fails.

## Data

| System | Folder |
| --- | --- |
| Windows | `%LocalAppData%\OddDownloaderData` |
| macOS | `~/Library/Application Support/OddDownloader` |
| Linux | `~/.local/share/OddDownloader` |

`settings.json`, `queue.json` (the list), `links.json` (links that were not looked at yet when the window closed), `tools/`, `work/` (half-done downloads), `pictures/` (small pictures of videos), `log.txt`, `command-line/` (the lists of the command line). Uninstalling on Windows removes the helpers, the pictures and what was half done. `ODDDOWNLOADER_DATA` moves all of it.

A stream that is live is recorded by FFmpeg, started by yt-dlp. It writes MPEG-TS, which can be cut off anywhere. "Stop", a lost connection, and a computer that went off all end the same way: `Fetcher.KeepAsync` makes the file of what is in `work/`.

## Packages

Velopack makes them, and updates the app from the releases on GitHub. `scripts/packages/pack.ps1` is for Windows, `pack.sh` for Linux and macOS. The Windows version uses the .NET that is installed, and setup gets it when it is missing. The others bring their own. `.github/workflows/build.yml` installs, uses, updates and removes every package on a clean machine (`scripts/try`). `release.yml` publishes when a tag is pushed.

The packages for Linux and macOS are built for .NET 10, because .NET 9 gets no more security fixes and they bring their own. On Windows the app runs on the .NET 10 that setup installs, and is built for 9, because OddSnap's files do not build for 10 there.

## Command line

The command is `odddownloader`, and it can do what the window can. [docs/FEATURES.md](docs/FEATURES.md) has both side by side, and [docs/COMMANDS.md](docs/COMMANDS.md) is made from the commands. Tests keep both true. How commands look and end comes from OddSuite, in `src/Odd.Commands`.

On Windows it is a program of its own, `command/odddownloader.exe`: Windows takes `odddownloader.exe` and `OddDownloader.exe` for the same file, so it can't be next to the app. It is compiled to native code and answers in about 40 ms, where the same program on .NET took about 150. Setup adds its folder to the PATH of the person, and removing the app takes it out again. On Linux and macOS it is the app itself, with `cli` as the first word, behind a small script in `~/.local/bin`. On a Mac that folder is not searched, so the app asks before it adds a line to `~/.zprofile`. The switch in the settings (`TerminalCommand`) turns all of it off.

It has the same engine and helpers as the window, and uses its folder. A download with `get` has a list of its own: `command-line/1` for the first one that runs, `command-line/2` for one next to it, each locked while it runs. `queue`, `add`, `pause`, and the others are about the list of the window. When it is open they ask it through a pipe only this person can use (`WindowLine`), and otherwise they change its file under the same lock the window takes (`QueueControl`).

What stands behind `--` goes on to yt-dlp, but only options from a list (`PassedOn`): none that start other programs, read other settings, take passwords, or hide who is downloading.

## Measured

On a clean Windows computer of GitHub Actions, both apps with `scripts/try/measure.ps1`, 45 seconds after they started, twice:

| | OddDownloader 0.1.0 | OddSnap |
| --- | --- | --- |
| Installer for most PCs | 14.4 MB | 18.0 MB |
| Memory of its own, idle | 51 and 37 MB | 45 and 45 MB |
| Processor, idle | 0.0 % | 0.0 % |

How long it takes to open is in [docs-internal/SPEED.md](docs-internal/SPEED.md), next to other apps. Two things keep that short: the settings, the list, and the texts are read while the styles are made, and .NET notes in the folder `start` what a start needs, so that another processor has it ready the next time. The helpers are not in the installer: they are up to 170 MB to download, and about 330 MB on the disk.

The engine is C#, although the engines of the Odd apps are meant to be in Rust. Nearly all of the work is done by yt-dlp and FFmpeg. The heaviest part of our own takes a few milliseconds. It was written in Rust, compared, and was no faster in the finished app. The numbers are in [docs-internal/SPEED.md](docs-internal/SPEED.md#rust-instead-of-c).
