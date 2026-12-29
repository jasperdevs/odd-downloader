# OddDownloader in Rust

Everything OddDownloader does, except its windows. They stay native and ask this for everything.

| Crate | Was in C# | |
|---|---|---|
| `base` | `Engine/{Links,Files,Media}`, `Engine/YtDlp` without `ProcessRunner` | no network, starts nothing |
| `tools` | `Engine/Tools`, `ProcessRunner`, `AppFolders`, `SafeFile` | programs, the web, the helpers |
| `queue` | `Engine/Queue`, `Converter`, and the services that both the window and the command line use | the list, the settings |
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
