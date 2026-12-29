# OddDownloader in Rust

Everything OddDownloader does, except its windows. They stay native and ask this for everything.

| Crate | Was in C# | |
|---|---|---|
| `base` | `Engine/{Links,Files,Media}`, `Engine/YtDlp` without `ProcessRunner` | no network, starts nothing |
| `tools` | `Engine/Tools`, `ProcessRunner`, `AppFolders`, `SafeFile` | programs, the web, the helpers |
| `settings` | `Preferences`, `Preset`, `SettingNames`, `Clock`, `Log`, `TerminalCommand`, `AsCommand` | what the person has chosen |
| `queue` | `Engine/Queue`, `Converter`, `Helpers`, `WindowLine` | looking up, downloading, the list |
| `commands` | `Odd.Commands` | how commands read and look |
| `command` | `OddDownloader.Cli` | `odddownloader` |
| `engine` | | what the window calls, over `border` |
| `border` | | the way between C# and Rust, from OddSuite. Never changed here |

## Rules

- **Same behavior.** Same texts, same files (`settings.json`, `queue.json`, and the others are read and written by both), same arguments for yt-dlp, same exit codes. What is odd in C# stays odd until the switch. A real mistake is written down under "Found" below.
- Names are those of C# in the way of Rust: `LinkReader.TryClean` is `links::try_clean`.
- Threads and channels, no async runtime. What can be stopped takes a `&Stop` (`odd_tools::Stop`).
- Every C# test has its twin here, with the same name.
- No `unsafe` outside `border` and the thin parts for one system, and no `unwrap` on anything that comes from outside.
- Few libraries. Each one is under a license that `deny.toml` allows.
- Comments are short and say why.

## Found

The same in Rust, so that both stay alike until the switch:

- A connection that breaks in the middle of a helper's download is not tried again (`ToolStore.SaveCheckedAsync`).
- On Linux without `~/.local/share` the data folder ends up in the current folder (`AppFolders`).
- A time whose rest is .9995 or more is written wrong for yt-dlp: 1.9996 s becomes `0:00:011` (`YtDlpArgs.Clock`).
- `Times.Read("-Infinity")` is a time.
- `C:*.txt` looks in the current folder, and then for `C:\name` (`Run.Files`).
- `"sounds": "Chime,Pop"` is read as `Off` (`Preferences`).
- The command line changes the list without the window's lock (`TheList.AskAsync`), other than ARCHITECTURE.md says. A window that starts at that moment can write over the change.
- Converting to "Original" sound gives a file without an extension.
- An earlier start time does not shorten a wait that is already set: up to a minute late.
- Without `OddDownloader.exe` in the folder above, `open` and `update` start the command itself, so `open LINK` downloads unseen (`TheApp`).
- "Copy as command" does not quote a word that ends in a line break.
- `--files-from -` keeps a byte order mark in front of the first name.

Better in Rust:

- A title with half an emoji no longer loses the finished file (`OutputReader.TryFile`).
- Ctrl+C ends an open question, `ü` can be typed into `-`, and `-o NUL` says a sentence.
- Settings no longer start again when another program has `settings.json` for a moment (`Preferences.Load`). It waits up to a second.
- New videos of a followed list are noted as seen only after they are in the queue (`Following.look_and`). Before, a stop in between lost them.
- `queue.json`, `links.json`, and `following.json` are not written over when another program has them for a moment.
- Ctrl+C during `update` also ends the app that was asked. `follow --now` loses no new videos when it is stopped.
