# Everything in the window, and its command

Whatever the window can do, a script can do too. A test reads the source of the window and fails when something in it is missing here. The commands are described in [COMMANDS.md](COMMANDS.md).

## Getting videos and sound

| In the window | In the terminal |
|---|---|
| "Paste" one link, or many | `odddownloader LINK...`, `odddownloader --files-from links.txt`, or `odddownloader -` for links from a pipe |
| See the sizes, chapters, and subtitles before you choose | `odddownloader info LINK` |
| "Download", "Download all", "Download {0} links" | `odddownloader LINK...` |
| The video in the size you want | `odddownloader LINK --quality 720` |
| "Start with": a video, or only the sound | `odddownloader LINK --audio mp3` |
| Only a part, from one time to another | `odddownloader LINK --from 1:20 --to 2:05` |
| Whole chapters | `odddownloader LINK --chapter "Credits"` |
| Pick from a playlist: "All", "None", numbers, "Show {0} more" | `odddownloader LINK --items 1-5,8` |
| "Show the whole list" of a video that is in one | `odddownloader LINK --playlist` |
| Download again what you have | `odddownloader LINK --again` |
| "Show details" and "Copy details" of a problem | Every error says them, and with `--json` they are in `detail` |
| "Copy as command, for a terminal" | This is the command itself |

## The list

| In the window | In the terminal |
|---|---|
| "Downloading" and "Finished" | `odddownloader queue` |
| Add something to the list | `odddownloader add LINK...` |
| "Pause", "Pause all" | `odddownloader pause 2`, `odddownloader pause` |
| "Resume", "Resume all", "Try again" | `odddownloader resume 2`, `odddownloader resume` |
| "Download this one next" | `odddownloader first 4` |
| "Cancel", "Remove" | `odddownloader remove 3` |
| "Clear the list" | `odddownloader clear` |
| "Open" and "Show in folder", also in the message when a download is done | Not needed: the command writes the whole path of every file |

## Settings

| In the window | In the terminal |
|---|---|
| "UI scale" | `odddownloader settings scale 110` |
| "Disable animations" | `odddownloader settings animations off` |
| "Folder" and "Save to", with "Change" | `odddownloader settings folder ~/Videos`, or `-o` for one download |
| "Downloads at the same time" | `odddownloader settings at-once 3`, or `--at-once` for one time |
| "Speed limit" | `odddownloader settings speed-limit 2MB`, or `--speed` for one time |
| "Keep going when the window is closed" | `odddownloader settings keep-going off` |
| "Tell me when a download is done" | `odddownloader settings tell-when-done off` |
| "Downloaded before", with "Forget all" | `odddownloader forget` |
| "Use in the terminal" | `odddownloader settings terminal off` |
| "Details" | `odddownloader settings details off`, or `--plain` for one time |
| "Cover" | `odddownloader settings cover off` |
| "Chapters" | `odddownloader settings chapters off` |
| "Subtitles" | `odddownloader settings subtitles on`, or `--subtitles en,de` for one time |
| "Languages" | `odddownloader settings subtitle-languages en,de` |
| "A folder for each playlist" | `odddownloader settings playlist-folders off` |
| "Use the sign-in of my browser", also through "Open the settings for sites" | `odddownloader settings sign-in firefox`, or `--sign-in firefox` for one time |
| "Use the daily yt-dlp when needed" | `odddownloader settings daily-yt-dlp off` |
| "Look for updates when it starts" | `odddownloader settings look-for-updates off` |
| "Show what's new after an update", "Don't show again" | `odddownloader settings show-news off` |

## Updates, helpers, and help

| In the window | In the terminal |
|---|---|
| "OddDownloader": "Check now" and update | `odddownloader update --check`, `odddownloader update` |
| "Look for newer ones", with "Update now", and "Get them" at the first start | `odddownloader update` |
| The versions of yt-dlp, FFmpeg, and Deno | `odddownloader helpers` |
| "Go back" to the version before | `odddownloader go-back ffmpeg` |
| "Log", with "Show" | `odddownloader log` |
| The window itself | `odddownloader open` |

## Only in the window

| In the window | Why |
|---|---|
| "Website", "Report a problem" with "Open GitHub", "Discord" with "Join the Discord", "More Odd apps", "Support the work" with "Donate" | They open a page in your browser. The addresses are in the [README](../README.md) |
| "Later", "Close" | They close a window |

## Only in the terminal

| | |
|---|---|
| Write the file into a pipe | `odddownloader LINK --audio mp3 -o - > song.mp3` |
| Name the file yourself | `odddownloader LINK -o part.mp4`, or `--name "Part 1"` |
| See first what it would do | `odddownloader LINK --dry-run` |
| Results for a program | `odddownloader LINK --json` |
| Pass options on to yt-dlp | `odddownloader LINK -- --sponsorblock-remove sponsor` |
