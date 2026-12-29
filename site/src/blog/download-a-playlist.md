---
title: How to download a whole playlist
description: Save a whole playlist or channel, or only the videos you want, in order and nothing twice.
date: 2026-12-24
order: 2
group: Guides
picture: list
---
A playlist with 80 videos is 80 times copy, paste, and wait. It also works with one link.

As always, only download what you have the right to. Your own channel, for example, or a course with a free license.

## With OddDownloader

1. Copy the link of the playlist, not of one video in it.
2. Paste it into [OddDownloader](/downloads/). After a moment you see everything in it.
3. Untick what you don't want. For long lists it's faster to type the numbers, such as 1-5, 8.
4. Choose a size, or only the sound, and press the button.

![Picking videos from a playlist in OddDownloader](list)

The videos go into a folder with the name of the playlist, numbered in their order. If you'd rather have them all in one place, turn that off in settings under **Downloading**.

If you copied the link of a video that is part of a playlist, you get that video. Choose **Show the whole list** to see the rest.

### Later, when there are new videos

Paste the same link again. What you already have is not ticked, so you only get the new ones.

Or let OddDownloader do that. Tick **From now on, also get new videos of this list** before you download. While it is open, it looks every 6 hours.

![OddDownloader leaves out a video that is already there](again)

## With a command

yt-dlp does the same in a terminal. The first line takes the whole list, the second one only some of it:

- `yt-dlp "LINK"`
- `yt-dlp -I 1-5,8 "LINK"`

Add `--download-archive have.txt` and it writes down what it has, and skips that next time.

## Go easy on the site

Hundreds of videos in a row look like a robot, and some sites answer by refusing everything for a while. Two at the same time is a good number. If a site says it got too many requests, wait an hour. More at once makes it worse.

## Questions

### How much space do I need?

As a rough guide, an hour in 1080p is often between 1 and 2 GB. An hour of sound is around 60 MB. OddDownloader shows the size of a single video before you download it.

### What happens when one video in the list is private?

It is marked with the reason, and the others go on.

## Sources

- [yt-dlp: choosing videos of a list](https://github.com/yt-dlp/yt-dlp#video-selection)
