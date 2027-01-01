#!/usr/bin/env bash
# THE BAND in the real window: a whole band and three more of the same are heard within seconds, go on
# playing while others join, play something else at one press, are kept, and stand on tracks of their own.
#   SCREEN=:98 tests/jam.sh target/debug/sue-no-decks [folder for the recording and pictures]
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
mkdir -p "$work/data/sue-no-decks"; ln -s "$(realpath "${SOUNDS:-sounds}")" "$work/data/sue-no-decks/sounds"   # the library, not a copy
start; xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
is() { say deck_status | tr -d ' \n' | grep -qF -- "$1"; }
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
loud() { tail -c $((48000 * 4 * 2 / 2)) "$work/heard.raw" | python3 -c 'import array,sys; b=sys.stdin.buffer.read(); a=array.array("f"); a.frombytes(b[:len(b)//4*4]); sys.exit(not max(map(abs,a),default=0) > .01)'; }
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep .3; xdotool key F6; until_ok is '"page":"band"' || fail "F6"
page 423 277; until_ok is '"HARP","NYLONGUITAR"' || page 262 321     # RIO is somewhere else than INNER PEACE
until_ok is '"HANDPAN"' || { picture who; fail "INNER PEACE: $(say deck_status | tr -d ' \n' | grep -o '"band[^]]*')"; }
a=$(date +%s%N); page 813 744; until_ok loud || { picture silent; fail "PLAY isn't heard: $(say deck_console | tail -5)"; }
echo "heard $(( ($(date +%s%N) - a) / 1000000 )) ms after PLAY"; sleep 2; picture playing
page 262 395; page 129 437; page 129 437; page 129 437; until_ok is '"UPRIGHTPIANO"' || until_ok is '3"' || { picture joined; fail "nobody joined"; }
sleep 4; loud || fail "it stopped when somebody joined"; picture joined
page 1069 744; sleep 3; until_ok loud || fail "SOMETHING NEW is silent"; picture new
page 1318 744; for _ in 1 2 3; do ls "$work/My Song/takes/"*.wav >/dev/null 2>&1 && break; until_ok false || true; done
ls "$work/My Song/takes/"*.wav || { picture kept; fail "KEEP IT: $(say deck_console | tail -5)"; }
loud || fail "KEEP IT stopped the band"
page 1476 744; until_ok is '"page":"tracks"' || fail "TO ALL TRACKS"
for _ in 1 2 3 4 5 6; do grep -q HANDPAN "$work/My Song/tracks/"*.json 2>/dev/null && break; until_ok false || true; done
grep -q HANDPAN "$work/My Song/tracks/"*.json || { picture tracks; fail "nobody is on the tracks: $(say deck_console | tail -5)"; }
sleep 1; picture tracks; page 409 233; sleep 2; loud || fail "the tracks are silent"
until_ok test -s "$work/data/sue-no-decks/band.json" || fail "the band isn't kept"
kill -0 $pid || fail "the desk is gone"
echo "jam: ok"
