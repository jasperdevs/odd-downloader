---
title: MP3, M4A, or the original: which one to choose
description: What the three sound formats are good for, why a higher number does not bring back quality, and what to pick for a car or a phone.
date: 2026-12-24
order: 4
group: Guides
picture: sound
---
You want only the sound of a video, and there are three buttons. Here is what they mean, in short:

- **MP3** plays on everything, even on an old car radio.
- **M4A** is a little better at the same size, and plays on nearly everything.
- **Original** is exactly what the site has, without converting anything. It's the best there is.

## Why the original is the best

The sound on a site is already compressed, usually as AAC or Opus. Each time you turn it into another format, a little gets lost. You will rarely hear it, but it never gets better either.

That is also why "MP3 320" can't improve anything. A big file made from a small one has the quality of the small one.

## Which one for what

| You want to listen on | Take |
|---|---|
| A computer or an Android phone | Original |
| An iPhone, or a Mac's Music app | M4A |
| A car radio, an old player, or you don't know | MP3 |

If the site has AAC, M4A is the original in a box that players know, so nothing is converted.

## How to do it

1. Paste the link into [OddDownloader](/downloads/).
2. Choose **Audio**.
3. Pick a format and press **Download**.

![Choosing only the sound in OddDownloader](sound)

The title, the author, and the picture go into the file, so your music player shows them. Do you only want one song of a long concert? You can also [download only a part](/blog/download-part-of-a-video/).

With a command it is `odd-downloader LINK --audio mp3`, or `yt-dlp -x --audio-format mp3 LINK` with yt-dlp by itself.

Only download music you have the right to. Many musicians sell theirs, and that is the best quality of all.

## Sources

- [MDN: audio formats on the web](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Audio_codecs)
- [yt-dlp: options for sound](https://github.com/yt-dlp/yt-dlp#post-processing-options)
