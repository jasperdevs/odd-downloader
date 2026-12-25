#!/usr/bin/env bash
# Uses a packaged OddDownloader as somebody new would, updates it, and takes pictures of what it shows. For the Actions,
# on a machine without anybody's files.
#
#   scripts/try/try.sh <program> <folder with a newer release> <folder for pictures>
set -euo pipefail

program=$(realpath "$1"); releases=$(realpath "$2"); mkdir -p "$3"; out=$(realpath "$3")
video=https://media.w3.org/2010/05/sintel/trailer.mp4
if [ "$(uname)" = Darwin ]; then
    data="$HOME/Library/Application Support/OddDownloader"
    look() { sleep "$2"; screencapture -x "$out/$1.png"; }
else
    data=${XDG_DATA_HOME:-$HOME/.local/share}/OddDownloader
    look() { sleep "$2"; import -window root "$out/$1.png"; }
fi
[ ! -e "$data" ] || { echo "OddDownloader is already in use here: $data" >&2; exit 1; }
chmod +x "$program" 2>/dev/null || true
trap 'cp "$data/log.txt" "$out/log.txt" 2>/dev/null || true' EXIT
alive() { pgrep -x OddDownloader > /dev/null || { echo "OddDownloader closed: $1" >&2; cat "$out/app.log" >&2; exit 1; }; }
stop() { pkill -x OddDownloader || true; sleep 2; }

echo "== Starts"
for _ in 1 2 3; do "$program" --check-start | tee -a "$out/starts.txt"; done

echo "== First start"
"$program" >> "$out/app.log" 2>&1 &
look 1-first-start 8
alive "at the first start"
stop

echo "== In a new terminal"
# Nobody has turned it off, so the first window adds it. A second one that is started somewhere else hands over and ends.
echo '{"isSetUp":true,"checkForUpdates":false}' > "$data/settings.json"
"$program" >> "$out/app.log" 2>&1 &
sleep 8; alive "without a link"
python3 - "$program" "$video" <<'P'
import subprocess, sys
subprocess.run(sys.argv[1:], start_new_session=True, timeout=30, check=True)
P
export PATH="$HOME/.local/bin:$PATH"
[ -x "$HOME/.local/bin/odddownloader" ] && odddownloader --version
# The command line asks the window that is open.
odddownloader add "$video" --audio mp3 --again
odddownloader settings at-once 4
odddownloader queue --json | tee "$out/queue.txt"
grep -q '"title":"trailer"' "$out/queue.txt"
look 1-from-the-terminal 3
odddownloader pause
odddownloader remove 1 --yes
alive "when it was asked"
stop
grep -q '"atOnce": 4' "$data/settings.json"
rm -f "$data/queue.json"
command="$HOME/.local/bin/odddownloader"
if [ -n "${APPIMAGE_EXTRACT_AND_RUN:-}" ]; then
    # Without FUSE the AppImage unpacks itself at every start, and says so between what the command writes.
    unpacked=$(mktemp -d); (cd "$unpacked" && "$program" --appimage-extract > /dev/null 2>&1)
    command="$unpacked/odddownloader"
    printf '#!/bin/sh\nexec "%s" cli "$@"\n' "$unpacked/squashfs-root/AppRun" > "$command"; chmod +x "$command"
    "$command" --version
fi
bash "$(dirname "$0")/commands.sh" "$command" "$(mktemp -d)"

echo "== Downloads"
files=$(mktemp -d)
odddownloader "$video" --quiet -o "$files"
odddownloader "$video" --audio mp3 --from 0:05 --to 0:12 --quiet -o "$files"
ls -l "$files"
[ "$(find "$files" -name '*.mp4' -size +1000k | wc -l)" -eq 1 ] && [ "$(find "$files" -name '*.mp3' -size +50k | wc -l)" -eq 1 ]
probe=$(find "$data/tools/ffmpeg" -name ffprobe | head -1)
length=$("$probe" -v error -show_entries format=duration -of csv=p=0 "$files"/*.mp3)
echo "The part is $length s long"
awk -v l="$length" 'BEGIN { exit !(l > 6.5 && l < 7.6) }'

if [ "$(uname)" = Linux ]; then
    echo "== A full disk"
    full=$(mktemp -d); sudo mount -t tmpfs -o size=1m,mode=777 tmpfs "$full"
    ! timeout 60 odddownloader "$video" --again -o "$full" > "$out/full.txt" 2>&1
    cat "$out/full.txt"
    grep -qi "no room\|space\|full" "$out/full.txt"
fi

echo "== The window"
echo '{"isSetUp":true,"checkForUpdates":false}' > "$data/settings.json"
"$program" "$video" >> "$out/app.log" 2>&1 &
look 2-link 14
alive "with a link"
stop

echo "== A download in the window, that goes on from the list of last time"
echo '{"isSetUp":true,"checkForUpdates":false,"speedLimit":900000}' > "$data/settings.json"
echo '{"jobs":[{"id":"try","link":"https://media.w3.org/2010/05/sintel/trailer_hd.mp4","mediaId":"trailer_hd","site":"Generic","title":"Sintel trailer","choice":{"maxHeight":1080},"folder":"FOLDER","state":"waiting"}],"done":[]}' | sed "s|FOLDER|$files|" > "$data/queue.json"
"$program" >> "$out/app.log" 2>&1 &
look 3-downloading 9
alive "while it downloads"
for _ in $(seq 60); do [ -f "$files/Sintel trailer.mp4" ] && break; sleep 1; done
look 4-done 1
stop
ls -l "$files"
[ -f "$files/Sintel trailer.mp4" ]

echo "== Update"
export ODDDOWNLOADER_UPDATES="$releases"
odddownloader update --check | tee "$out/update.txt"
grep -q "OddDownloader *0.0.1, .* is there" "$out/update.txt"
began=$SECONDS
odddownloader update | tee "$out/update.txt"
echo "It took $((SECONDS - began)) s"; [ $((SECONDS - began)) -lt 50 ]
grep -q "OddDownloader .*, new, 0.0.1 before" "$out/update.txt"
sleep 12
ODDDOWNLOADER_UPDATES="$releases" "$program" --check-update | tee "$out/updated.txt"
grep -q "This is the newest" "$out/updated.txt"
"$program" --check-start
echo "All of it worked."
