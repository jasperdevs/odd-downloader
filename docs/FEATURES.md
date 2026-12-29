# Everything in the window, and its command

Whatever the window can do, a script can do too. A test reads the source of the window and fails when something in it is missing here. The commands are described in [COMMANDS.md](COMMANDS.md).

## Getting videos and sound

| In the window | In the terminal |
|---|---|
| "Paste a link", or drop one | `odddownloader LINK`, or `odddownloader -` for links from a pipe |
| "Many links" | `odddownloader LINK...`, `odddownloader --files-from links.txt`, `odddownloader settings many-links on` |
| "Auto": download at once, or see the video first | `odddownloader settings auto off`. A command always downloads at once |
| See the sizes, chapters, and subtitles before you choose | `odddownloader info LINK` |
| Search by words, "Search on", "Download {0}" | `odddownloader search WORDS`, `odddownloader search WORDS --on soundcloud`, `odddownloader settings search-site soundcloud` |
| "Download", "Download all", "Download {0} links" | `odddownloader LINK...` |
| "Video" or "Audio" | `odddownloader LINK --audio mp3`, `odddownloader settings kind audio` |
| "Quality" | `odddownloader LINK --quality 720`, `odddownloader LINK --audio mp3 --audio-quality 192`, `odddownloader settings quality 720`, `odddownloader settings audio-quality 192` |
| "Format" | `odddownloader LINK --format mkv`, `odddownloader LINK --audio flac`, `odddownloader settings format mkv`, `odddownloader settings audio-format flac` |
| "Preset": use one, "Save the choices and the folder as a preset", "Save", "Delete this preset" | `odddownloader LINK --preset Podcast`, `odddownloader presets Podcast --save`, `odddownloader presets Podcast --remove` |
| "Start" at a time | `odddownloader LINK --at 23:30`, `odddownloader add LINK --at 23:30` |
| Only a part, from one time to another | `odddownloader LINK --from 1:20 --to 2:05` |
| Whole chapters | `odddownloader LINK --chapter "Credits"` |
| Pick from a playlist: "All", "None", numbers, "Show {0} more" | `odddownloader LINK --items 1-5,8` |
| "Show the whole list" of a video that is in one | `odddownloader LINK --playlist` |
| "Only subtitles", "Only the subtitles", "Get the subtitles" | `odddownloader LINK --only-subtitles`, `odddownloader settings format subtitles` |
| "Record" a stream that is live, and "Stop" to end and keep it | `odddownloader LINK`, and Ctrl+C to end and keep it. In the list, `odddownloader pause 2` |
| Follow a playlist or a channel | `odddownloader follow LINK` |
| "Download again" | `odddownloader LINK --again` |
| "Another quality, or only a part" of a video you have | `odddownloader LINK --quality 720`, `odddownloader LINK --from 1:30 --to 2:00` |
| "Show details" and "Copy details" of a problem, "Copy these links" | Every error says them, and with `--json` they are in `detail` |
| "Copy as command, for a terminal" | This is the command itself |

## The list

| In the window | In the terminal |
|---|---|
| "Downloading", "Did not work", and "Finished", "Find a download", "Show everything" | `odddownloader queue` |
| Add something to the list | `odddownloader add LINK...` |
| "Pause", "Pause all" | `odddownloader pause 2`, `odddownloader pause` |
| "Resume", "Resume all", "Try again", "Try all again" | `odddownloader resume 2`, `odddownloader resume` |
| "Download this one next", "Start now", "Start all now" | `odddownloader first 4`, `odddownloader first 1 2 3` |
| "Cancel", "Remove", "Throw the recording away" | `odddownloader remove 3` |
| "Clear the list", "Clear" what did not work, "Close all that did not work" | `odddownloader clear`, `odddownloader clear --failed` |
| "Convert to" | `odddownloader convert film.mkv --to mp4` |
| "Open", "Show in folder", "Move the file to the Recycle Bin", "Open the page", "Copy the link" | Not needed: the command writes the whole path of every file, and `odddownloader queue --json` the link |

## Settings

| In the window | In the terminal |
|---|---|
| "UI scale" | `odddownloader settings scale 110` |
| "Disable animations" | `odddownloader settings animations off` |
| "Folder", with "Change" | `odddownloader settings folder ~/Videos`, or `-o` for one download |
| "Notice copied links" | `odddownloader settings notice-links on` |
| "Downloads at the same time" | `odddownloader settings at-once 3`, or `--at-once` for one time |
| "Speed limit" | `odddownloader settings speed-limit 2MB`, or `--speed` for one time |
| "Keep going when the window is closed" | `odddownloader settings keep-going off` |
| "Tell me when a download is done" | `odddownloader settings tell-when-done off` |
| "Sounds" | `odddownloader settings sounds chime`, or `off` |
| "Downloaded before", with "Forget all" | `odddownloader forget` |
| "Use in the terminal" | `odddownloader settings terminal off` |
| "File names" | `odddownloader settings file-names "{author} - {title}"`, or `--names` for one time |
| "Details" | `odddownloader settings details off`, or `--plain` for one time |
| "Cover" | `odddownloader settings cover off` |
| "Chapters" | `odddownloader settings chapters off` |
| "Language of the sound" | `odddownloader settings sound-language es`, or `--audio-language es` for one time |
| "Sponsor parts" | `odddownloader settings sponsor-parts remove`, or `--sponsors remove` for one time |
| "Subtitles" | `odddownloader settings subtitles on`, or `--subtitles en,de` for one time |
| "Languages" | `odddownloader settings subtitle-languages en,de` |
| "Save them beside the video" | `odddownloader settings subtitle-files on` |
| "Also automatic ones" | `odddownloader settings automatic-subtitles on` |
| "A folder for each playlist" | `odddownloader settings playlist-folders off` |
| "Playlists and channels you follow", with "Look now" and "Stop following. The files stay." | `odddownloader follow`, `odddownloader follow --now`, `odddownloader unfollow 2` |
| "Options for yt-dlp" | `odddownloader settings yt-dlp-options "-N 8"`, or `odddownloader LINK -- -N 8` for one time |
| "Use the sign-in of my browser", also through "Open the settings for sites" | `odddownloader settings sign-in firefox`, or `--sign-in firefox` for one time |
| "Use the daily yt-dlp when needed" | `odddownloader settings daily-yt-dlp off` |
| "Look for updates when it starts" | `odddownloader settings look-for-updates off` |
| "Show what's new after an update", "Don't show again" | `odddownloader settings show-news off` |

## Updates, helpers, and help

| In the window | In the terminal |
|---|---|
| "OddDownloader": "Check now" and update | `odddownloader update --check`, `odddownloader update` |
| "Look for newer ones", with "Update now", and "Download" beside "Helpers" at the first start | `odddownloader update` |
| The versions of yt-dlp, FFmpeg, and Deno | `odddownloader helpers` |
| "Go back" to the version before | `odddownloader go-back ffmpeg` |
| "Log", with "Show" | `odddownloader log` |
| The window itself | `odddownloader open` |

## Only in the window

| In the window | Why |
|---|---|
| "Website", "Report a problem" with "Open GitHub", "More Odd apps", "Support the work" with "Donate" | They open a page in your browser. The addresses are in the [README](../README.md) |
| "Close" | It closes a window |
| "More", "Presets, and when to start" | They open a menu |

## Only in the terminal

| | |
|---|---|
| Write the file into a pipe | `odddownloader LINK --audio mp3 -o - > song.mp3` |
| Name the file yourself | `odddownloader LINK -o part.mp4`, or `--name "Part 1"` |
| See first what it would do | `odddownloader LINK --dry-run` |
| Results for a program | `odddownloader LINK --json` |
| Pass options on to yt-dlp | `odddownloader LINK -- --sponsorblock-remove intro` |
