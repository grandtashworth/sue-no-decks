#!/usr/bin/env bash
# MAKE A SONG in the real window, with the network cut off: this computer makes a song that is heard within
# seconds, calmer or wilder, with people or with machines, and keeps it. Claude and Suno say why they can't.
# With ASK=yes there is a network, and Claude is asked for one song, which uses a little of the person's plan.
#   SCREEN=:98 tests/make.sh target/debug/sue-no-decks [folder for the recording and pictures]
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song"
sink=decks_live_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
screen='' pid='' ear=''
trap 'kill $ear $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:98} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:98} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; }
# A page is two keys away: its stage of the work, then the page.
go() { case $1 in
  songs) page 363 92; page 123 125;; guide) page 363 92; page 353 125;; make) page 363 92; page 583 125;; build) page 363 92; page 813 125;;
  apart) page 570 92; page 123 125;; tracks) page 570 92; page 353 125;; notes) page 570 92; page 583 125;; players) page 777 92; page 583 125;; pedals) page 777 92; page 813 125;;
  cut) page 984 92; page 413 125;; change) page 984 92; page 952 125;; voice) page 777 92; page 353 125;; whole) page 1529 92;; esac; }
say() {
  printf '%s\n' "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":${2:-{\}}}}" |
    CLAUDE_PROJECT_DIR="$work/My Song" "$deck" mcp | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["content"][0]["text"])'
}
has() { say "$1" "$2" | grep -qF -- "$3"; }
until_ok xdotool getdisplaygeometry || fail "no screen"
start() {
  (cd "$work/My Song" && if [ -n "${ASK:-}" ]; then exec "$deck"; else exec unshare -rn "$deck"; fi) 2>"$work/err" & pid=$!
  until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
}
mkdir -p "$work/data/sue-no-decks"; ln -s "$(realpath "${SOUNDS:-sounds}")" "$work/data/sue-no-decks/sounds"   # the library, not a copy
start; xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
is() { say deck_status | tr -d ' \n' | grep -qF -- "$1"; }
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
loud() { tail -c $((48000 * 4 * 2 / 2)) "$work/heard.raw" | python3 -c 'import array,sys; b=sys.stdin.buffer.read(); a=array.array("f"); a.frombytes(b[:len(b)//4*4]); sys.exit(not max(map(abs,a),default=0) > .01)'; }
title() { say deck_status | python3 -c 'import json,sys; print(json.load(sys.stdin)["song_maker"]["title"])'; }
is '"who":"THISCOMPUTER"' || fail "it doesn't begin with this computer"
if [ -n "${ASK:-}" ]; then
  go make; until_ok is '"page":"make"' || fail "MAKE A SONG"
  page 150 280; xdotool type --delay 5 'slow jazz, saxophone, about the last train home'; page 805 204; until_ok is '"who":"CLAUDE"' || fail "CLAUDE can't be picked"
  page 805 284; page 850 358; for i in 'the last train home, nobody on it but me' 'the driver hums along with his radio' 'I should have called her back' 'end it hopeful'; do xdotool type --delay 5 "$i"; xdotool key Return; sleep .1; done
  a=$(date +%s); page 1050 524; sleep 1; picture ideas
  for _ in $(seq 12); do say deck_status | grep -q '\[Chorus' && break; until_ok false || true; done
  say deck_status | grep -q '\[Chorus' || { picture words; fail "no words came: $(say deck_console | tail -4)"; }
  echo "words after $(( $(date +%s) - a )) s"; sleep .5; picture words; say deck_status | grep '"script"'
  a=$(date +%s); page 1389 516; sleep 1; picture asked
  for _ in $(seq 15); do [ -n "$(title)" ] && break; until_ok false || true; done
  [ -n "$(title)" ] || { picture asked; fail "no song came: $(say deck_console | tail -4)"; }
  echo "$(title), after $(( $(date +%s) - a )) s"; until_ok loud || fail "Claude's song is silent"; picture claude; echo "make: ok"; exit 0
fi
unshare -rn curl -s --max-time 3 https://example.com >/dev/null && fail "there is a network after all"
go make; until_ok is '"page":"make"' || fail "MAKE A SONG"
page 150 280; xdotool type --delay 5 'folk, violin'; until_ok is '"style":"folk,violin"' || fail "typing the sound"
a=$(date +%s%N); page 1389 516; until_ok loud || { picture silent; fail "the song isn't heard: $(say deck_console | tail -5)"; }
echo "heard $(( ($(date +%s%N) - a) / 1000000 )) ms after MAKE THE SONG, without a network"
one=$(title); [ -n "$one" ] || fail "it has no name"; is '"VIOLIN"' || fail "no violin"; sleep 1; picture made
page 1550 299; until_ok is '"wild":10' || is '"wild":9' || { picture wild; fail "the line didn't move: $(say deck_status | grep -o '"wild[^,]*')"; }
page 1389 516; sleep .5; two=$(title); [ "$two" != "$one" ] || fail "MAKE ANOTHER made the same"; sleep 2; until_ok loud || fail "the wild one is silent"; picture wild
page 1485 434; sleep .5; [ "$(title)" = "$one" ] || fail "THE ONE BEFORE: $(title) instead of $one"
page 1295 434; for _ in 1 2 3 4; do ls "$work/My Song/takes/"*.wav >/dev/null 2>&1 && break; until_ok false || true; done
ls "$work/My Song/takes/"*.wav || { picture kept; fail "KEEP IT: $(say deck_console | tail -5)"; }
page 150 280; xdotool key ctrl+a; xdotool type --delay 5 'techno'; until_ok is '"style":"techno"' || fail "typing another sound"
page 1389 516; sleep 3; until_ok loud || { picture techno; fail "techno is silent"; }; picture techno
page 805 204; until_ok is '"who":"CLAUDE"' || fail "CLAUDE can't be picked"
page 1389 516; a=$(date +%s); for _ in 1 2 3 4 5 6 7 8 9; do say deck_console | grep -q "without the internet" && break; until_ok false || true; done
say deck_console | grep "without the internet" | tail -1 || { picture claude; fail "Claude doesn't say that it can't: $(say deck_console | tail -3)"; }
echo "it said so after $(( $(date +%s) - a )) s"; picture claude
# The stack of ideas: typed one by one, one taken off again, and words that Claude can't write without a network.
page 805 284; page 850 358; for i in 'the last bus home' 'her red coat' 'rain on the glass'; do xdotool type --delay 5 "$i"; xdotool key Return; sleep .1; done
until_ok is '"ideas":["thelastbushome","herredcoat","rainontheglass"]' || { picture ideas; fail "ideas: $(say deck_status | grep -A5 '"ideas')"; }
picture ideas; page 1050 524; for _ in 1 2 3 4 5 6 7 8 9; do say deck_console | grep -q "I WRITE THEM works" && break; until_ok false || true; done
say deck_console | grep -q "I WRITE THEM works" || { picture ideas; fail "WRITE THE WORDS says nothing without a network"; }
kill -0 $pid || fail "the desk is gone"
echo "make: ok"
