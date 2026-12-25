---
title: yt-dlp for beginners: the ten commands you need
description: How to install yt-dlp, and the few commands for video, sound, playlists, parts, and subtitles that cover nearly everything.
date: 2026-12-24
order: 8
group: Guides
picture: commands
---
yt-dlp is the free program behind most video downloaders, ours included. It has no window. You type what you want, which looks harder than it is.

## Install it

- **Windows:** `winget install yt-dlp`
- **Mac:** `brew install yt-dlp`, if you use [Homebrew](https://brew.sh/)
- **Linux:** your software manager has it, but often an old one. The [page of yt-dlp](https://github.com/yt-dlp/yt-dlp/wiki/Installation) shows how to get the newest.

You also want FFmpeg, which joins picture and sound, and for some sites Deno. The ways above can bring them along.

## The commands

Put the link in quotes, because many links have a `&` in them that a terminal takes for something else.

| What you want | Command |
|---|---|
| The best video there is | `yt-dlp "LINK"` |
| An MP4 that plays everywhere | `yt-dlp -t mp4 "LINK"` |
| At most 720p | `yt-dlp -S res:720 "LINK"` |
| Only the sound, as MP3 | `yt-dlp -t mp3 "LINK"` |
| See which formats there are | `yt-dlp -F "LINK"` |
| Videos 1 to 5 of a playlist | `yt-dlp -I 1-5 "LINK"` |
| Skip what you already have | `yt-dlp --download-archive have.txt "LINK"` |
| Only a part | `yt-dlp --download-sections "*1:20-2:05" "LINK"` |
| With English subtitles | `yt-dlp --embed-subs --sub-langs en "LINK"` |
| Update yt-dlp | `yt-dlp -U` |

The file lands in the folder your terminal is in. `-P "~/Downloads"` puts it somewhere else. If you installed yt-dlp with winget or Homebrew, update it with them too.

## If something fails

Update first. Sites change all the time, and an old yt-dlp is the most common reason for an error. [The other reasons](/blog/why-video-downloads-fail/) have their own page.

## The same with a window

If you'd rather click, [OddDownloader](/downloads/) puts a window around yt-dlp. It gets yt-dlp, FFmpeg, and Deno for you, and keeps them up to date. It also has a command of its own that needs less typing:

![The command line of OddDownloader](commands)

There are other windows too. We [compared them](/blog/yt-dlp-with-a-window/).

## Sources

- [yt-dlp: all options](https://github.com/yt-dlp/yt-dlp#usage-and-options)
- [yt-dlp: installation](https://github.com/yt-dlp/yt-dlp/wiki/Installation)
