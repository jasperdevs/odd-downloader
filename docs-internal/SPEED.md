# Speed

<!-- speed -->
| Opening the app on Windows | Time |
|---|---|
| OddDownloader 0.1.0 | 491 ms |
| Parabolic 2026.5.0 | 487 ms |
| Open Video Downloader 3.2.1 | 1025 ms |
| ytDownloader 4.3.0 | 253 ms |

Measured on December 24, 2026, on a computer of GitHub Actions with an AMD EPYC 9V45, 4 threads, and Windows Server 2025. The middle of 7 runs, from starting the app until its window is drawn.
<!-- /speed -->

ytDownloader is the quickest of the four, and Parabolic and OddDownloader take the same. Before that, all of them were opened once: the first start after unpacking took OddDownloader 2.9 seconds, Parabolic 0.7, Open Video Downloader 5.4, and ytDownloader 4.0.

Media Downloader 5.6.9 was measured too, and is not in the table. Its window is there after 119 ms, and then it checks its helpers and fills the window with what it finds until 1.9 seconds. So there is no one moment to compare.

All runs in milliseconds:

| | Drawn |
|---|---|
| OddDownloader | 491, 491, 466, 431, 497, 522, 476 |
| Parabolic | 503, 480, 444, 487, 451, 518, 492 |
| Open Video Downloader | 1575, 889, 1239, 961, 1025, 749, 1094 |
| ytDownloader | 253, 250, 261, 232, 283, 246, 315 |

## How to repeat it

Run the workflow [Speed](../.github/workflows/speed.yml), or `scripts/try/speed.ps1` on a clean computer. It takes the newest portable version of each app from its makers and leaves the settings as they come. Only the legal message of Parabolic is turned off, which otherwise covers its window at every start. The apps take turns. The clock stops when nine tenths of the window look as they do 4 seconds later.

## The goals

| Goal | Now | |
|---|---|---|
| Opens in 0.5 seconds | 491 ms | Met |
| The first start after installing takes 1.5 seconds | 2.9 seconds | Not met |
| A click answers within 100 ms | 20 ms at most | Met |
| No work while nothing downloads | 0 % of the processor, 51 MB with a window and 37 MB without | Met |
| The main job takes no longer than with yt-dlp by itself | 0.3 instead of 1.0 seconds, see below | Met |

The first start has to load .NET and the app from the disk. Later starts find both in memory. An app that is all native code would do better, but the windows of Windows (WPF) can't be built that way.

The clicks were measured on a PC with an Intel Core Ultra 7 265K that other programs kept busy. From choosing a page until it is laid out and drawn in memory, 3 runs with 30 clicks each. Most took under 10 ms, and the slowest took 20 ms. Before December 24, 2026, the first visit to a page took up to 125 ms. Now the app prepares its pages while nobody clicks or types.

To repeat it, run the test `AClickAnswersAtOnce` of `src/OddDownloader.Windows.Tests` with `ODDDOWNLOADER_TEST_PICTURES` set to a folder. The numbers are in `clicks.txt`.

## The main job

yt-dlp does the download, also in the other apps. So the question is what an app adds to it, or saves.

| A video of 4.4 MB from a server on the same PC | OddDownloader's window | yt-dlp by itself |
|---|---|---|
| Paste a link until the choices are there | 588 ms | 1049 ms |
| Download until the file is there | 273 ms | 1019 ms |
| Download as MP3 until the file is there | 938 ms | 1472 ms |

Measured on December 24, 2026, on a PC with an Intel Core Ultra 7 265K and Windows 11, with yt-dlp 2026.12.12. The middle of 7 runs that take turns. From a real site, its own answers take most of the time, and those are the same for everybody.

Two things save the time. One yt-dlp is started ahead, because starting it takes half a second. And a download reuses what the site said a moment before. ARCHITECTURE.md has more about both. The started one takes 60 MB, for a minute at most.

On the command line there is less to gain, because it starts for one link and ends. A download there took 1340 ms.

To repeat it, start `python scripts/try/server.py`. Then set `ODDDOWNLOADER_SPEED` to the data folder of an OddDownloader, a bar, and a link, and run `cargo test -p odd-queue beside_yt_dlp_by_itself` in `core`.

The main job of the other apps wasn't measured. They have no way to start it without a person at the screen.

## Rust instead of C#

Since December 29, 2026, the engine and the command line are Rust. Measured that day on a busy PC with an Intel Core Ultra 7 265K, with versions that took turns:

| | C# | Rust |
|---|---|---|
| Start with 2,000 downloads in the list, until everything is there (middle of 9) | 3.44 s | 3.44 s |
| Read the settings and that list, the first time | 119 to 259 ms | 49 to 100 ms |
| Paste a link until the choices are there (middle of 7) | 666 ms | 584 ms |
| Download the same video of 4.4 MB | 353 ms | 335 ms |
| `odddownloader help`, from start to end (middle of 21) | 45 ms | 42 ms |
| Memory of the command line at most | 16 to 20 MB | 11 to 13 MB |
| Size of the command line | 10.7 MB | 4.1 MB |

The differences in the middle are smaller than those between two runs. The language was not what people waited for. This was: the page made all of its rows, up to 180, before the window was shown. Now it makes those that can be seen, and the rest in small batches.

| 2,000 downloads in the list, middle of 5 | All rows first | What can be seen first |
|---|---|---|
| The window can be seen | 1.92 s | 0.80 s |
| All of its rows are there | 1.98 s | 1.76 s |

With an empty list the window can be seen after 0.8 s too. That is spread evenly over .NET, the styles, the page, and the first drawing.

What follows was measured on December 24, when only one part was tried.

The idea was to move the engine's own heavy work to Rust, wherever that makes it faster or smaller. The heaviest part is reading what yt-dlp says about a link. It was written in Rust, gave the same results on 4,000 odd answers and all recorded ones, and was measured as the apps are built.

| The best of 201 runs, in 3 rounds | C# | Rust |
|---|---|---|
| A video, 646 KB, in the app | 2.4 to 3.2 ms | 2.0 to 2.2 ms |
| A list of 5,000 videos, 2.1 MB, in the app | 8.2 to 9.5 ms | 10.8 to 11.5 ms |
| A video, on the command line | 3.0 to 3.3 ms | 2.1 to 2.5 ms |
| A list of 5,000 videos, on the command line | 8.6 to 11.0 ms | 12.0 to 13.1 ms |
| Added to each package before compression | 0 | 490 KB |

So Rust saves a millisecond with a video, and loses 2 to 3 with a long list. The reading is quicker in Rust, but the results have to be carried over to C# text by text. For a person who waits 600 ms for a site, neither matters.

The other parts were measured alone, without the way between the two languages:

| | C# | Rust |
|---|---|---|
| Check a helper of 23 MB with SHA-256 | 21.9 ms | 18.9 ms |
| Unpack a helper | 297 ms | 275 ms |
| Find 500 links in a text | 0.3 ms | Not tried |
| Read 4,000 lines of progress | 1.6 ms | Not tried |

Checking and unpacking happen once, when a helper is installed. They'd save 25 ms then.

The code and the way to repeat this are in the branch [rust-reader](https://github.com/jasperdevs/odd-downloader/tree/rust-reader), in `core/measure`. When something heavy is added to the engine, such as work on pictures or sound of its own, it starts in Rust.
