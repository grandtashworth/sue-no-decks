#!/usr/bin/env bash
# PREV and NEXT of the player, in the real window: back to what was heard, though something new is on top now.
#   SCREEN=:98 tests/player.sh target/debug/sue-no-decks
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
  (cd "$work/My Song" && exec "$deck") 2>"$work/err" & pid=$!
  until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
}
start; xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
make() { ffmpeg -loglevel error -y -f lavfi -i "sine=$2:duration=$3:sample_rate=48000" "$work/My Song/$1.wav"; }
new() { say deck_audio "{\"deck\":\"a\",\"action\":\"next\",\"path\":\"$1.wav\",\"title\":\"$1\"}" >/dev/null; }
plays() { until_ok has deck_status '{}' "\"in_player\": \"$1\"" || until_ok has deck_status '{}' "\"in_player\":\"$1\"" || fail "$2: $(say deck_status | grep -o '"in_player[^,]*')"; }
make Oldest 200 60; make Middle 300 4; make Newest 400 60
new Oldest; plays Oldest "the first"; new Middle; plays Middle "the second"; page 247 821   # PLAY: Middle, four seconds of it
sleep 1; new Newest; plays Newest "it didn't roll to the new one"
page 157 821; plays Middle "PREV after rolling on"
page 416 821; plays Newest "NEXT goes back the way it came"
page 157 821; plays Middle "PREV again"; page 157 821; plays Newest "above the first one heard"
kill -0 $pid || fail "the desk is gone"
# Closed and opened again: it is all still there, and silent.
page 157 821; sleep 6; kill $pid; wait $pid 2>/dev/null || true; start
plays Newest "the player is empty after a restart"
until_ok has deck_status '{}' '"playing": false' || until_ok has deck_status '{}' '"playing":false' || fail "it plays by itself"
sleep 1; page 416 821; plays Middle "NEXT after a restart"
# From the notepad to the list, the third song with one press, and back.
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep .3; xdotool key F3; sleep .6; on() { until_ok has deck_status '{}' "\"page\": \"$1\"" || until_ok has deck_status '{}' "\"page\":\"$1\"" || fail "not on $1"; }
on notepad; page 497 821; on songs; sleep .3; page 400 307; plays Oldest "chosen in the list"
until_ok has deck_status '{}' '"playing": true' || until_ok has deck_status '{}' '"playing":true' || fail "what was chosen doesn't play"
[ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/list.png"; }
page 497 821; on notepad
# On BUILD A SONG the same key plays what is built there, though a song is in the player and playing.
names() { until_ok has deck_status '{}' "\"play_key\": \"$1\"" || until_ok has deck_status '{}' "\"play_key\":\"$1\"" || fail "$2: $(say deck_status | grep -o '"play_key[^,]*')"; }
sounds() { until_ok has deck_status '{}' "\"playing\": $1" || until_ok has deck_status '{}' "\"playing\":$1" || fail "$2"; }
picture() { [ -z "$keep" ] || ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }
page 333 821; sounds false "STOP"; go build; names Oldest "nothing is built yet, so it is the songs"
page 446 508; sounds true "SURPRISE ME plays"; names "The song you are building" "SURPRISE ME"
page 247 821; sounds false "PAUSE at the bottom"; names "The song you are building" "paused"
page 247 821; sounds true "PLAY at the bottom"; picture built
page 62 832; names Oldest "MY SONGS"; sounds true "MY SONGS goes on with a song"
page 62 810; names "The song you are building" "THIS PAGE"; sounds true "and back"
xdotool key space; sounds false "the space bar"
page 664 508; until_ok find "$work/My Song/takes/My song.wav" || fail "KEEP IT: $(say deck_console | tail -5)"
until_ok has deck_status '{}' '"in_player": "My' || until_ok has deck_status '{}' '"in_player":"My' || fail "KEEP IT isn't in the player"
names "The song you are building" "KEEP IT leaves this page as it is"; picture kept
# Claude loads a file while no deck is in sight: PLAY at the bottom is for it, on a page with its own music too.
make Loop 500 30
has deck_audio '{"deck":"b","action":"load","path":"Loop.wav"}' "player at the bottom" || fail "load doesn't say where it is"
names Loop "loaded out of sight"; plays Loop "loaded out of sight"; page 247 821; sounds true "PLAY plays what was loaded"; picture loaded
# A sound on one side only is heard on both, a stereo version of it is a new file, and uneven speakers are put right.
ears() { (timeout 3 parec -d $sink.monitor --format=float32le --rate=48000 --channels=2 2>/dev/null || true) | python3 -c 'import sys,array; v=array.array("f",sys.stdin.buffer.read()); l,r=(sum(x*x for x in v[c::2]) for c in (0,1)); print("left %.1f right %.1f"%(l,r)); sys.exit(0 if l>1 and r>1 and .5<l/r<2 else 1)'; }
ffmpeg -loglevel error -y -f lavfi -i "sine=440:duration=40:sample_rate=48000" -af "pan=stereo|c0=c0|c1=0*c0" "$work/My Song/Onesided.wav"
page 247 821; sounds false "before the one-sided sound"; new Onesided; plays Onesided "one-sided"; page 247 821; sounds true "one-sided"; heard=$(ears) || fail "one speaker is silent: $heard"
say deck_audio '{"deck":"a","action":"stereo"}' >/dev/null; until_ok find "$work/My Song/takes/Onesided, stereo.wav" || fail "no stereo version: $(say deck_console | tail -4)"
pactl set-sink-volume $sink 20% 90%; until_ok has deck_status '{}' '"wrong": true' || until_ok has deck_status '{}' '"wrong":true' || fail "uneven speakers aren't noticed"
sleep .5; picture speakers; page 748 821; sleep 1; pactl get-sink-volume $sink | grep -qE 'left: [0-9]+ / +65%.*right: [0-9]+ / +65%' || fail "FIX SPEAKERS: $(pactl get-sink-volume $sink | head -1)"
echo "player: ok"
