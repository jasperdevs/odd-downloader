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

How long a download takes is not here. All of these apps let yt-dlp do that, and it depends on the site.
