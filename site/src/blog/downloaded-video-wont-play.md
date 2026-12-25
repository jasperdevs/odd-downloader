---
title: Why a downloaded video won't play, and how to fix it
description: No picture, no sound, or an error: the video is probably in a format your player does not know. How to tell, and what to do.
date: 2026-12-24
order: 3
group: Guides
picture: sites
---
You have the file, but your TV says it can't play it. Or you hear the sound and see nothing. The file is most likely fine. It's in a format your player doesn't know.

## A file has two formats

MP4 is only the box. Inside are a picture and a sound, each in a format of its own. Two MP4 files can look the same in a folder, and only one of them plays.

| Picture | Plays on |
|---|---|
| H.264 | Nearly everything of the last fifteen years |
| VP9 | Browsers, newer TVs, most Android phones |
| HEVC (H.265) | Newer phones, TVs, and Macs. Windows may need an extension |
| AV1 | Recent phones, TVs, and graphics cards |

| Sound | Plays on |
|---|---|
| AAC | Nearly everything |
| MP3 | Everything |
| Opus | Browsers, Android, and newer players. Many car radios and TVs don't |

So why isn't everything H.264? Because the newer formats need less data for the same picture. That's why many sites only have 1440p and 4K in VP9 or AV1.

## Fix 1: use another player

[VLC](https://www.videolan.org/vlc/) and [mpv](https://mpv.io/) are free and bring all of these formats with them. If the video only has to play on your computer, you're done.

## Fix 2: get it in a format that plays

This is better for a TV, a phone, or a video editor. When you paste a link into [OddDownloader](/downloads/), it picks H.264 with AAC if the site has that. If you choose a size that only exists in a newer format, you see a note before you download.

If you already have the file, download the video again in 1080p or less.

## Fix 3: convert it

[HandBrake](https://handbrake.fr/) turns nearly any video into H.264. That takes a while and loses a little quality, so try the other two first.

## Questions

### Why does the video have no sound?

Some sites keep picture and sound apart, and a downloader has to join them. If it can't, you get one without the other. OddDownloader does this for you with FFmpeg.

### Why does it stutter?

Then the format is known, but your device has no chip for it and has to work hard. That's common with AV1 on older computers. A smaller size or H.264 helps.

## Sources

- [MDN: video formats on the web](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Video_codecs)
- [MDN: audio formats on the web](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Audio_codecs)
