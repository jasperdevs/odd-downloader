# What comes from OddSnap

OddDownloader looks like OddSnap because it uses OddSnap's own files. They are in the submodule `external/odd-snap`, pinned to one version, and are compiled from there. Nothing is changed in it. To move to a newer OddSnap, move the submodule, build, run the tests and look at the pictures.

| What | Where it is listed |
| --- | --- |
| Colors, sizes, motion, window parts, title bar, dialogs, languages | `src/Shared.props` |
| Their Windows side | `src/OddDownloader/OddDownloader.csproj` |
| Their Linux and macOS side, and the system parts there | `src/OddDownloader.Desktop/OddDownloader.Desktop.csproj` |
| The toolkit that stands in for WPF on Linux and macOS, with its icon font | `src/OddDownloader.Toolkit/OddDownloader.Toolkit.csproj` |
| The generator that turns `.xaml` into code there | `OddSnap.Generator`, as an analyzer |

Things to know:

- The class of the app is `OddSnap.App`, because it is the class behind OddSnap's `App.xaml`. Everything else is in `OddDownloader.*`.
- The projects of the app are C# 13. OddSnap's `WindowParts.cs` does not compile as a newer preview. The toolkit needs the preview.
- `Shared/Shims.cs` and `Shims.Desktop.cs` hold small stand-ins for parts of OddSnap that the shared files mention and OddDownloader does not have.

## From OddSuite

`src/Odd.Commands` is a copy of `cli/Odd.Commands` in OddSuite, from commit `5d32958`. Nothing is changed in it: what is missing is changed there, and copied again. Its `OnPath` is not used. `TerminalCommand` does the same, but a test can give it another place than the real one, and on Linux and macOS it writes a script instead of a link, because the command is the app with a first word.

## Own versions

| File | After | Why it is not the shared one |
| --- | --- | --- |
| `UI/MainWindow.xaml` | `UI/SettingsWindow.xaml` | The styles of the settings are inside OddSnap's window, together with all of its pages. Names and values are the same. |
| `UI/MainWindow.xaml.cs`, `MainWindow.Desktop.cs` | `SettingsWindow*.cs` | The same frame, menu and widths, without the parts for screenshots. |
| `UI/NewsWindow.cs` | `UI/WhatsNewWindow.cs` | Reads the releases of this repository. |
| `UI/DoneToast.cs` | `UI/ToastWindow.xaml` | The same look, times and ways out. OddSnap's own hangs on its captures, uploads and editor. |
| `SoundService.Windows.cs`, `Sound.Desktop.cs` | `SoundService.Windows.cs`, `Services/Sound.cs` | Only play. The sounds themselves are OddSnap's files. |
| `UI/TrayIcon*.cs` | `UI/TrayIcon*.cs` | Only there while downloads go on without the window. |
| `scripts/packages/*` | `scripts/desktop/*`, `build.yml` | Other names, and it also makes an older version to test updates with. |
