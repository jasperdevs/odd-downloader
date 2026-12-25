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

## Safety

- Programs are started directly, never through a shell. Links come after `--`, so none can be read as an option. Titles never go through yt-dlp's file name templates: it writes to a fixed name, and OddDownloader names the file.
- yt-dlp runs with `--ignore-config`, without plugins and without `--exec`.
- Sign-ins of a browser are used only when someone has turned that on, through yt-dlp's own option. They are not copied, kept or logged.
- The log has no links and no titles.

## Helpers

yt-dlp, FFmpeg and Deno are in `tools/` in the data folder, one folder for each version. `ToolStore` fetches them over HTTPS from their makers when they are first needed, and checks the SHA-256 before anything is unpacked. For yt-dlp it also checks the signature of the list of checksums, with the key in `Tools/Keys`. A new version is started once before it is used, the last good one is kept, and OddDownloader goes back to it when the new one fails.

## Data

| System | Folder |
| --- | --- |
| Windows | `%LocalAppData%\OddDownloaderData` |
| macOS | `~/Library/Application Support/OddDownloader` |
| Linux | `~/.local/share/OddDownloader` |

`settings.json`, `queue.json` (the list), `tools/`, `work/` (half-done downloads), `pictures/` (small pictures of videos), `log.txt`. Uninstalling on Windows removes the helpers, the pictures and what was half done. `ODDDOWNLOADER_DATA` moves all of it.

## Packages

Velopack makes them, and updates the app from the releases on GitHub. `scripts/packages/pack.ps1` is for Windows, `pack.sh` for Linux and macOS. The Windows version uses the .NET that is installed, and setup gets it when it is missing. The others bring their own. `.github/workflows/build.yml` installs, uses, updates and removes every package on a clean machine (`scripts/try`). `release.yml` publishes when a tag is pushed.

On Windows the command line is `odd-downloader.exe`, next to the app. On Linux and macOS it is the app itself, with `cli` as the first word.

## Measured

On a clean Windows computer of GitHub Actions, both apps with `scripts/try/measure.ps1`, 45 seconds after they started, twice:

| | OddDownloader 0.1.0 | OddSnap |
| --- | --- | --- |
| Installer for most PCs | 14.4 MB | 18.0 MB |
| Memory of its own, idle | 51 and 37 MB | 45 and 45 MB |
| Processor, idle | 0.0 % | 0.0 % |

From start to a window that can be used takes about 0.6 seconds there, and 2.7 the first time (`OddDownloader.exe --check-start`). The helpers are not in the installer: they are up to 170 MB to download, and about 330 MB on the disk.
