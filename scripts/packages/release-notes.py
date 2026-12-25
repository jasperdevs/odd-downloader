"""Prints the text of a release on GitHub: the downloads, and what changed. The app reads what is under "What's new"
(src/OddDownloader/Services/Updates.cs)."""
import pathlib
import re

root = pathlib.Path(__file__).resolve().parents[2]
version = re.search(r"<Version>(.*)</Version>", (root / "Directory.Build.props").read_text(encoding="utf-8"))[1]
files = f"https://github.com/jasperdevs/odd-downloader/releases/download/v{version}"
changes = (root / "docs-internal/CHANGELOG.md").read_text(encoding="utf-8").strip()
print(f"""| Your computer | Download |
| --- | --- |
| Windows, most PCs | [Installer]({files}/OddDownloader-Setup-x64.exe) or [portable]({files}/OddDownloader-Portable-x64.zip) |
| Windows on ARM | [Installer]({files}/OddDownloader-Setup-arm64.exe) or [portable]({files}/OddDownloader-Portable-arm64.zip) |
| Mac with Apple silicon | [Disk image]({files}/OddDownloader-Mac-arm64.dmg) |
| Mac with Intel | [Disk image]({files}/OddDownloader-Mac-x64.dmg) |
| Linux, most computers | [AppImage]({files}/OddDownloader-Linux-x64.AppImage) |
| Linux on ARM | [AppImage]({files}/OddDownloader-Linux-arm64.AppImage) |

OddDownloader is not signed yet, so Windows and macOS ask before they open it the first time. [How to open it](https://jasperdevs.github.io/odd-downloader/downloads#open)

Already installed? Open **About** and select **Check now**.

## What's new

{changes}

Found a bug? [Report it here](https://github.com/jasperdevs/odd-downloader/issues/new/choose).""")
