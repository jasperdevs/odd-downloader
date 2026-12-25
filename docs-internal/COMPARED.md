# OddDownloader beside the three best

Read on 2026-12-25 from the pages, the sources, and the reports of [4K Video Downloader Plus](https://www.4kdownload.com/products/videodownloader-42) 26.3, [Parabolic](https://github.com/NickvisionApps/Parabolic) 2026.5, and [ytDownloader](https://github.com/aandrew-me/ytDownloader) 4.3. None of them was started. "Not found" means it was not on the pages read. How often people do something is a guess, from what these apps put in front and what their users ask for.

## What people do every week

| What | 4K | Parabolic | ytDownloader | OddDownloader |
|---|---|---|---|---|
| Paste a link, and it starts with the saved choices | Yes | Yes | Yes | Yes, "Auto", on from the start |
| Choices visible before the link | In a window | In a window | On its settings page | On the first page |
| Look first, then choose | Yes | Yes | Yes | Yes, "Auto" off |
| Many links at once | Yes | From a text file | Yes | Yes, also from a text file |
| Playlist, all or some | Yes | Yes, slow with long ones | Yes | Yes |
| New videos of a list by themselves | Yes, paid | No | No | Yes |
| Search in the app | A browser inside | Not found | YouTube | YouTube and SoundCloud |
| Take copied links by itself | Not found | Through a browser extension | A key for the whole system | Yes, a switch |
| Only the sound | 3 formats | 4 formats | 6 formats | 6 formats |
| Another language of the sound | Yes | Yes | Partly | Yes |
| Subtitles in the video, or beside it, also automatic ones | Yes | Yes | Yes | Yes |
| Only the subtitles | Not found | No | Yes | Yes |
| Only a part, by time or by chapter | Not found | By time | Yes | Yes |
| Record a stream while it is live | Not found | Not found | Yes, by [its issue 500](https://github.com/aandrew-me/ytDownloader/issues/500) | Yes. Ending it, a lost connection, or a restart keeps what is there |
| Leave out sponsor parts | Not found | Yes, one kind | Not found | Yes, two kinds, or as chapters |
| A file that plays on every device | By device | By codec | A switch | Yes, from the start |
| Convert a finished file | Not found | While downloading | Yes, also to a size | Yes |
| File names by a pattern | Partly | Asked for | Yes | Yes |
| Presets | One set | For FFmpeg | No | Yes, with their folder |
| Start later | Not found | Not found | Not found | Yes |
| Own options for yt-dlp | Not found | Yes | Yes | Yes |
| Find an old download, get its link, its page, or delete it | Yes | Partly | Partly | Yes |
| Pause, go on after a restart, try all again | Yes | Yes | Yes | Yes |
| Everything from the command line | Not found | Not found | Not found | Yes |
| In my language | 18 languages | Many | Many | English only |

## What is left out, and why

| What | Who has it | Why not |
|---|---|---|
| Make a file fit a size in MB | ytDownloader | OddConverter does it, with a preview |
| A button in the browser | Parabolic | "Notice copied links" does the same in every browser, with nothing to install and no right to read pages |
| A browser inside the app | 4K | It would ask people for passwords in our window. Search and the browser they have are enough |
| One folder for sound, another for video | Asked for in Parabolic | A preset keeps its folder |
| Video and sound of the same link in one go | Asked for in Parabolic | "Convert to" on the finished video makes the sound without a second download |
| Playlist backwards, or as an .m3u file | Parabolic, 4K | Players sort by the numbers in the names |
| The whole channel, starting from one video | 4K | Pasting the address of the channel does it |
| Log in to a site inside the app | 4K | We never see passwords. The sign-in of the browser can be used |
| A light or dark of its own | Parabolic, ytDownloader | It goes by the system, as everything in OddSuite does |
| Sort the list, or choose several rows | 4K | The newest is on top, "Find a download" finds the rest, and "Clear these" takes only what it found off the list |
| One speed limit for all downloads together | Asked for by a tester | yt-dlp can only hold back one download at a time. "Downloads at the same time" and the limit for each make the sum |
| UI scale above 140 % | Asked for by a tester | The scale of Windows, Mac, or Linux comes on top of it, and the window is tested up to 200 % there |
| A length for a recording, or its start from the past | yt-dlp, for YouTube only | It ends with the stream or with "Stop" |
| Rename a finished file in the list | Asked for by a tester | "File names" has a pattern for all of them, and "Show in folder" leads to the one |
| Other languages than English | All three | The texts are ready to be translated. A machine's words that nobody here can check would be worse than plain English |

## Where they are still better

- 4K and Parabolic speak many languages.
- 4K shows the pictures of a playlist larger, and it opens a site's own page to look around in.
- Parabolic is in the Linux stores, and OddDownloader is not. It is also not signed yet, so Windows and macOS ask before they open it.
