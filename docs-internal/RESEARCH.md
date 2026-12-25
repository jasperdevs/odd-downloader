# What the research decided

Read on 24 December 2026. Numbers are from GitHub, Flathub and the linked pages on that day. Reddit could not be read, so nothing here quotes it.

## Why OddSnap works

- One job, done in one step. The first screen is the job itself, and everything else is behind it.
- It looks like it belongs to the system it runs on: Windows 11, Apple's controls, or GNOME.
- It is small and quick (19 MB, about 0.1 s to start), asks for nothing it does not need, and says what it does in short sentences.
- Large parts are fetched when they are needed, and checked.
- It is open source, free, and updated often.

## Other downloaders

| | License | Size to download | What stands out | What people ask for or complain about |
| --- | --- | --- | --- | --- |
| [Parabolic](https://github.com/NickvisionApps/Parabolic) | MIT | 223 MB on Windows | The strongest open one | No release since May 2026 ([#2021](https://github.com/NickvisionApps/Parabolic/issues/2021)). A newer yt-dlp refused what the app passed to it ([#1907](https://github.com/NickvisionApps/Parabolic/issues/1907), [#1906](https://github.com/NickvisionApps/Parabolic/issues/1906)) |
| [Open Video Downloader](https://github.com/jely2002/youtube-dl-gui) | AGPL | 4 MB, the rest at the first start | Small, came back after years | Videos that can't be sent on WhatsApp ([#710](https://github.com/jely2002/youtube-dl-gui/issues/710), the most discussed) |
| [ytDownloader](https://github.com/aandrew-me/ytDownloader) | GPL-3.0 | 122 MB | Well kept, in every store | Slow or frozen downloads ([#115](https://github.com/aandrew-me/ytDownloader/issues/115)) |
| [Media Downloader](https://github.com/mhogomchungu/media-downloader) | GPL-2.0 | 36 MB | Many engines | Made for people who know the options of yt-dlp |
| [Video Downloader](https://github.com/Unrud/video-downloader) | GPL-3.0 | 56 MB, Linux only | The simplest, and the most installed on Flathub (1.9 million) | A queue ([#106](https://github.com/Unrud/video-downloader/issues/106)), a folder of one's choice ([#143](https://github.com/Unrud/video-downloader/issues/143)) |
| [Stacher7](https://stacher.io/) | Closed | about 118 MB (second hand) | Good looking | Not open source |
| [Downie](https://software.charliemonroe.net/downie/) | $19.99 | | "It just works" | Mac only |

Websites such as [cobalt](https://github.com/imputnet/cobalt/issues/1356) can't fetch from YouTube, because it blocks their servers. An app on your own connection does not have that problem.

## What they get wrong together

1. They all break on the day a site changes, and show the raw error. On 18 August 2026 a change at YouTube gave 403 errors in yt-dlp ([#17456](https://github.com/yt-dlp/yt-dlp/issues/17456)), and the same text landed in every one of them.
2. The best quality is often a format that phones, TVs and messengers refuse.
3. They are either too bare (no list of downloads) or too raw (the options of yt-dlp in a window).
4. They are large, or stop being kept up.

## What follows for the first version

- **Works the week a site changes.** yt-dlp, FFmpeg and Deno are updated apart from the app. When a download fails in a way that a newer yt-dlp may solve, OddDownloader fetches it and tries once more by itself, with the daily build when the usual one is not enough. A new one that does not start, or fails where the last one worked, is put back.
- **Plays everywhere unless you say otherwise.** H.264 and AAC in an MP4 come first at each height. When a better one exists that older devices can't play, the app says so in one line.
- **Paste, choose, done.** One box, one card, one button. The list with pause and resume is on the same page.
- **Says what went wrong**, in a sentence, with what helps. The raw text is one click away.
- **Small.** The app itself stays at a few MB, and the helpers come from their makers when they are first needed.
- **Left out for now:** keeping a playlist up to date by itself, patterns for file names, live streams while they run, choosing between several sound tracks. The first two are the first to come after this version.

## yt-dlp, in short

- Stable releases come about every two or three weeks, daily ones every day, both signed with the same key. The signature of the list of checksums is checked, then the checksum.
- YouTube needs a JavaScript runtime; Deno is the one yt-dlp recommends. It runs without access to files.
- The single-file builds of yt-dlp unpack themselves at each start, which is slow and is what antivirus programs dislike most. The folder builds do not, so those are used.
- On Windows, only Firefox lets another program read its sign-ins. Chrome and Edge lock them ([yt-dlp FAQ](https://github.com/yt-dlp/yt-dlp/wiki/FAQ)).
- FFmpeg comes from [yt-dlp's own builds](https://github.com/yt-dlp/FFmpeg-Builds) on Windows and from [ffmpeg.martin-riedl.de](https://ffmpeg.martin-riedl.de) on Linux and macOS.
