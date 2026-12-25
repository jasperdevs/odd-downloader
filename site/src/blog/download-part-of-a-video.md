---
title: How to download only a part of a video
description: Two minutes out of a three-hour stream: get only the part you need, by time or by chapter, without downloading the rest.
date: 2026-12-24
order: 5
group: Guides
picture: part
---
The talk you need is 12 minutes long, and the recording of the day is seven hours. You don't have to download all of it and cut it afterwards.

## By time

1. Open [OddDownloader](/downloads/), turn off **Auto**, and paste the link.
2. Choose **Only a part**.
3. Type when it starts and when it ends, such as 1:20:00 and 1:32:30.
4. Press **Download**.

Leave out the start to begin at the beginning, or the end to go on until the end.

## By chapter

If the video has chapters, they are listed below the times. Tick the ones you want.

![Choosing chapters of a video in OddDownloader](part)

## Why the cut takes a moment

A video is made of a full picture every few seconds, and only the changes in between. To start in the middle of such a stretch, the frames around the cut have to be made again. That's why a part can take longer than you'd think for its size.

## With a command

- `odddownloader LINK --from 1:20:00 --to 1:32:30`
- `odddownloader LINK --chapter "Questions"`

With yt-dlp by itself it is `yt-dlp --download-sections "*1:20:00-1:32:30" LINK`. It needs FFmpeg for that.

## Questions

### Can I get only the sound of a part?

Yes. Choose **Audio** first, then **Only a part**.

### Does this work with a live stream?

Not while it's live. OddDownloader records a live stream from now on, until it is over or you press **Stop**. For a part of it, wait until the site has the whole recording.

## Sources

- [yt-dlp: download options](https://github.com/yt-dlp/yt-dlp#download-options)
