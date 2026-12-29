#!/usr/bin/env bash
# Takes the OddDownloader that people have now, gives it settings and a list, updates it to the new one, and looks whether
# everything is still there. For the Actions, on a machine without anybody's files, after try.sh.
#
#   scripts/try/upgrade.sh <folder with the newer release> x64|arm64
set -euo pipefail

[ -n "${GITHUB_ACTIONS:-}" ] || { echo "This writes over the settings of OddDownloader. Only for the Actions." >&2; exit 1; }
releases=$(realpath "$1")
new=$(sed -n 's:.*<Version>\(.*\)</Version>.*:\1:p' "$(dirname "$0")/../../Directory.Build.props" | head -1)
public=$(curl --retry 6 --retry-delay 10 --retry-all-errors -fsSI https://github.com/jasperdevs/odd-downloader/releases/latest | tr -d '\r' | sed -n 's:^[Ll]ocation\: .*/v::p')
[ "$public" != "$new" ] || { echo "Version $new is out already. There is nothing to update."; exit 0; }
from=https://github.com/jasperdevs/odd-downloader/releases/latest/download
command=$HOME/.local/bin/odddownloader
folder=$(mktemp -d)
pkill -x OddDownloader || true
if [ "$(uname)" = Darwin ]; then
    data="$HOME/Library/Application Support/OddDownloader"
    program=/Applications/OddDownloader.app/Contents/MacOS/OddDownloader
    curl --retry 6 --retry-delay 10 --retry-all-errors -fsSL -o "$folder/before.dmg" "$from/OddDownloader-Mac-$2.dmg"
    # What try.sh has left.
    [ ! -e /Applications/OddDownloader.app ] || mv /Applications/OddDownloader.app "$folder/tried.app"
    hdiutil attach "$folder/before.dmg" -nobrowse -quiet -mountpoint "$folder/image"
    ditto "$folder/image/OddDownloader.app" /Applications/OddDownloader.app
    hdiutil detach "$folder/image" -quiet
else
    data=${XDG_DATA_HOME:-$HOME/.local/share}/OddDownloader
    program=$folder/OddDownloader.AppImage
    curl --retry 6 --retry-delay 10 --retry-all-errors -fsSL -o "$program" "$from/OddDownloader-Linux-$2.AppImage"
    chmod +x "$program"
fi
[ ! -e "$data" ] || mv "$data" "$folder/tried-data"
[ ! -e "$command" ] || mv "$command" "$folder/tried-command"
# Updates that were fetched lie there, and the next start of any version puts in the newest of them.
for fetched in "$HOME/Library/Caches/velopack" "${TMPDIR:-/tmp}/velopack" /tmp/velopack /var/tmp/velopack; do
    [ ! -e "$fetched" ] || mv "$fetched" "$(mktemp -d)/"
done
mkdir -p "$data"
echo '{"isSetUp":true,"checkForUpdates":false}' > "$data/settings.json"
# The first window puts the command where terminals find it. That script stays through the update.
"$program" > "$folder/app.log" 2>&1 &
sleep 10; pkill -x OddDownloader || true; sleep 2
[ -x "$command" ] || { echo "The old version did not add the command." >&2; cat "$folder/app.log" >&2; exit 1; }
old=$("$command" --version)
echo "Before: $old"
case $old in *"$public"*) ;; *) echo "This is not $public, the version that people have." >&2; exit 1 ;; esac

"$command" settings at-once 5
"$command" settings quality 720
"$command" add https://media.w3.org/2010/05/sintel/trailer.mp4 --audio mp3
"$command" queue --json | grep '^{' > "$folder/list.txt"
grep sintel "$folder/list.txt"

export ODDDOWNLOADER_UPDATES=$releases
"$command" update
sleep 12; pkill -x OddDownloader || true; sleep 1
now=$("$command" --version)
echo "After: $now"
case $now in *"$new"*) ;; *) echo "It is still $now." >&2; exit 1 ;; esac
"$command" queue --json | grep '^{' | diff "$folder/list.txt" -
"$command" settings at-once | grep 5
"$command" settings quality | grep 720
"$program" --check-start
echo "The settings and the list are as before."
