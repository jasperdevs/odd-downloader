---
title: Why a video download fails, and what to do
description: 403, 429, "sign in", or simply nothing: what the usual errors of video downloaders mean, and which of them you can fix.
date: 2026-12-24
order: 6
group: Guides
picture: failed
---
It worked yesterday, and today there's an error. That's normal for video downloaders, and it's usually not your fault. These are the reasons, the most common one first.

## The site has changed

Sites change how their pages work all the time. A downloader then doesn't find the video anymore, until somebody fixes it. With yt-dlp, which most free downloaders use, that often takes only days.

**What to do:** update. [OddDownloader](/downloads/) looks for a newer yt-dlp by itself when a site stops working. With yt-dlp by itself, run `yt-dlp -U`.

## 403: the site refused the download

The site knows the video, but doesn't give it to you. Often the address of the video was only good for a short time.

**What to do:** try again. If it keeps happening, update as above.

## 429: too many requests

You, or somebody with the same internet connection, asked for too much.

**What to do:** wait an hour, and then download fewer at the same time. Trying again right away makes the wait longer.

## You have to sign in

The video is private, for members, or for adults. Open the link in a private window of your browser. If you can't see the video there, a downloader can't either.

**What to do:** if you are allowed to see it, OddDownloader can use the sign-in of your browser. It's off until you turn it on. Some sites close accounts that download a lot, so use one you could do without.

## It's gone, or not for your country

**What to do:** nothing, sadly. Ask the person who made it.

## Copy protection

Films and series from streaming services are encrypted. OddDownloader doesn't get around that, and tells you so.

## How to see which one it is

Many downloaders show a long text in English and code. OddDownloader says it in one sentence, with what you can do. The original message is behind **Show details**, for when you want to report it.

![An error in OddDownloader, with the reason and the details](failed)

## Questions

### Does a VPN help?

Sometimes it makes things worse. Many sites trust the addresses of VPNs less, and answer them with an error sooner.

### Why does it work in the browser, but not in the downloader?

Your browser is signed in and runs the page's scripts. A downloader has to find the video without all of that.

## Sources

- [yt-dlp: common problems](https://github.com/yt-dlp/yt-dlp/wiki/FAQ)
- [MDN: 403](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Status/403) and [429](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Status/429)
