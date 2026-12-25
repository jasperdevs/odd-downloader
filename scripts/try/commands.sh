#!/usr/bin/env bash
# Uses every command as somebody would in a terminal, on all three systems, with the helpers that are really downloaded.
# For the Actions, on a machine without anybody's files. The window must be closed.
#
#   scripts/try/commands.sh <odddownloader> <folder for its files>
set -euo pipefail
trap 'echo "commands.sh stopped in line $LINENO" >&2; tail -n 20 "$files/out.txt" "$files/err.txt" >&2 || true' ERR
export LC_ALL=C.UTF-8 MSYS2_ARG_CONV_EXCL='*'
odd=$1; mkdir -p "$2"; files=$(cd "$2" && { pwd -W 2>/dev/null || pwd; })
video=https://media.w3.org/2010/05/sintel/trailer.mp4
other=https://media.w3.org/2010/05/bunny/trailer.mp4
has() { grep -q -- "$1" "$2" || { echo "\"$1\" is not in:" >&2; cat "$2" >&2; exit 1; }; }
# Ends with this code, and says it on the right side.
code() { local want=$1 got=0; shift; "$odd" "$@" > "$files/out.txt" 2> "$files/err.txt" < /dev/null || got=$?; [ "$got" = "$want" ] || { echo "$* ended with $got, not $want" >&2; cat "$files/out.txt" "$files/err.txt" >&2; exit 1; }; }

echo "== Help, version, completions"
code 0 --version; has '^odddownloader [0-9]' "$files/out.txt"
code 0 help; code 0 help get; has '--audio' "$files/out.txt"
code 2; code 2 --colour; code 2 "$video" --quality big
for shell in powershell bash zsh fish; do code 0 completions $shell; [ -s "$files/out.txt" ]; done

echo "== get"
code 0 "$video" -o "$files/a" --quiet; file=$(tr -d '\r' < "$files/out.txt"); [ -s "$file" ]; [ ! -s "$files/err.txt" ]
code 0 "$video" -o "$files/a"; has "Already there" "$files/err.txt"
code 0 "$video" -o "$files/part.mp3" --from 0:05 --to 0:12 --plain; [ -s "$files/part.mp3" ]
code 3 "$other" -o "$files/part.mp3"
code 0 "$other" -o "$files/part.mp3" --yes; [ -s "$files/part.mp3" ]
code 0 "$video" --dry-run --json; has '"alreadyThere":false' "$files/out.txt"
code 0 "$video" -o "$files/b" --quiet -- --remux-video mkv; has '\.mkv' "$files/out.txt"
code 2 "$video" -- --exec calc; code 2 "$video" -- --proxy x

echo "== Every kind of file"
for kind in mkv webm; do code 0 "$video" --format $kind --quality 360 -o "$files/kinds" --names "{site}/{title} $kind" --quiet; [ -s "$(tr -d '\r' < "$files/out.txt")" ]; has "\.$kind" "$files/out.txt"; done
for kind in m4a opus flac wav; do code 0 convert "$file" --to $kind -o "$files/kinds" --quiet; [ -s "$(tr -d '\r' < "$files/out.txt")" ]; done
code 1 "$video" --only-subtitles -o "$files/kinds"; code 2 "$video" --only-subtitles --audio mp3; code 2 convert "$file" --to exe

echo "== Pipes, two at once, with JSON"
(printf 'some text\n%s\nhttps://media.w3.org/nothing/there.mp4\n' "$video" | "$odd" - --json -o "$files/pipe" > "$files/pipe.txt" 2> "$files/pipe-err.txt" || echo $? > "$files/pipe-code.txt") & one=$!
"$odd" "$other" --audio mp3 -o - --quiet < /dev/null > "$files/piped.mp3"
wait $one; [ "$(cat "$files/pipe-code.txt")" = 1 ]
has '"output":' "$files/pipe.txt"; has '"error":"removed"' "$files/pipe.txt"; [ "$(wc -c < "$files/piped.mp3")" -gt 50000 ]

echo "== info and the list"
code 0 info "$video" --json; has '"playsEverywhere"' "$files/out.txt"
code 0 queue
code 0 add "$video" "$other" --quality 360 --again; code 0 queue --json; has '"state":"waiting"' "$files/out.txt"
code 0 pause 1; has paused "$files/out.txt"; code 0 resume 1; code 0 first 2; code 1 pause 9
code 3 remove 1; code 0 remove 1 --dry-run; code 0 remove 1 2 --yes; code 0 queue; [ ! -s "$files/out.txt" ]
code 0 add "$video" --at 23:30 --again; code 0 queue --json; has '"startsAt":' "$files/out.txt"; code 0 remove 1 --yes
code 0 clear; code 0 forget; code 0 presets; code 0 follow

echo "== Settings, helpers, log"
code 0 settings --json; has '"at-once"' "$files/out.txt"
code 0 settings at-once 3; code 0 settings at-once; has '^3' "$files/out.txt"; code 0 settings at-once 2; code 2 settings at-once many
code 0 helpers; has yt-dlp "$files/out.txt"; code 1 go-back; code 0 log

echo "== Ctrl+C leaves nothing half-made"
# With -m it gets a group of its own, as in a terminal. Without it a script starts it with Ctrl+C ignored, and .NET respects that.
[ "${OS:-}" = Windows_NT ] || set -m
"$odd" "$video" -o "$files/stopped" --speed 20KB > /dev/null 2>&1 < /dev/null & slow=$!
set +m
sleep 6; if [ "${OS:-}" = Windows_NT ]; then kill -INT $slow 2>/dev/null || true; else kill -INT -- -$slow; fi
if [ "${OS:-}" != Windows_NT ]; then got=0; wait $slow || got=$?; [ "$got" = 130 ] || { echo "It ended with $got" >&2; exit 1; }; [ -z "$(ls -A "$files/stopped" 2>/dev/null)" ]; else kill -9 $slow 2>/dev/null || true; wait $slow 2>/dev/null || true; fi
echo "== A stream that is live"
# Its pieces are 2 seconds of sound each. Ctrl+C ends and keeps a recording, also when the terminal sends it to yt-dlp and FFmpeg too.
if python=$(command -v python3 || command -v python); then
    code 0 "$video" -o "$files/piece.mp3" --from 0:10 --to 0:12 --plain
    "$python" "$(dirname "$0")/server.py" "$files/piece.mp3" 8791 > /dev/null 2>&1 & server=$!
    trap 'kill $server 2>/dev/null || true' EXIT
    for _ in $(seq 30); do curl -s -m 2 -o /dev/null http://127.0.0.1:8791/stream/short.m3u8 && break; sleep 1; done
    code 0 http://127.0.0.1:8791/stream/short.m3u8 --audio mp3 -o "$files/live"; has '\.mp3' "$files/out.txt"; has 'This is live' "$files/err.txt"
    [ "$(wc -c < "$(tr -d '\r' < "$files/out.txt")")" -gt 20000 ]
    if [ "${OS:-}" != Windows_NT ]; then
        set -m
        "$odd" http://127.0.0.1:8791/stream/on.m3u8 --audio mp3 -o "$files/kept" > "$files/out.txt" 2> "$files/err.txt" < /dev/null & recording=$!
        set +m
        sleep 15; kill -INT -- -$recording; got=0; wait $recording || got=$?
        [ "$got" = 130 ] || { echo "The recording ended with $got" >&2; exit 1; }
        [ "$(wc -c < "$(cat "$files/out.txt")")" -gt 20000 ]
    fi
else echo "There is no Python here, so no stream."; fi
echo "Every command works."
