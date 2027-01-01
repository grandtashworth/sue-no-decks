#!/usr/bin/env bash
# BAND SOUND in the real window, with the network cut off: a song is loaded, taken apart, and heard with the sound
# of a band and as it was, then kept. The band is learned here from a sound made for this, not from a record.
#   SCREEN=:98 LIKENESS=target/gp/release/examples/likeness tests/like.sh target/debug/sue-no-decks [folder for pictures]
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
MODEL=${MODEL:-$HOME/.local/share/sue-no-decks/models/htdemucs-6s.onnx}; mkdir -p "$work/data/sue-no-decks/models"; ln -s "$MODEL" "$work/data/sue-no-decks/models/"
# A dull band: eight seconds of noise that beats, a bass, and a rough tone, each as a part.
mkdir -p "$work/parts" "$work/data/sue-no-decks/band-sounds"
tone() { ffmpeg -loglevel error -f lavfi -i "$2" -ac 2 -ar 48000 -t 12 "$work/parts/$1.wav"; }
tone drums "anoisesrc=d=12:c=brown:a=.4,tremolo=f=2:d=.9"; tone bass "sine=f=55:d=12,volume=.4"; tone guitar "aevalsrc='.2*tanh(8*sin(2*PI*110*t))':d=12,lowpass=f=900"
for p in piano vocals other; do tone $p "anullsrc"; done
"${LIKENESS:-target/gp/release/examples/likeness}" learn "THE DULL ONES" "$work/data/sue-no-decks/band-sounds/dull.json" "$work/parts" >/dev/null
ffmpeg -loglevel error -f lavfi -i "aevalsrc='.25*sin(2*PI*82*t)+.12*tanh(3*sin(2*PI*330*t))*exp(-2*mod(t,.5))+.3*(random(0)-.5)*exp(-18*mod(t,.5))':d=12" -ac 2 -ar 48000 "$work/song.wav"
start; xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
is() { say deck_status | tr -d ' \n' | grep -qF -- "$1"; }
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
loud() { tail -c $((48000 * 4 * 2 / 2)) "$work/heard.raw" | python3 -c 'import array,sys; b=sys.stdin.buffer.read(); a=array.array("f"); a.frombytes(b[:len(b)//4*4]); sys.exit(not max(map(abs,a),default=0) > .01)'; }
title() { say deck_status | python3 -c 'import json,sys; print(json.load(sys.stdin)["song_maker"]["title"])'; }
say deck_audio "{\"deck\":\"a\",\"action\":\"next\",\"path\":\"$work/song.wav\",\"title\":\"My tune\"}" >/dev/null
page 984 92; sleep .2; page 1222 125; until_ok is '"page":"like"' || { picture nopage; fail "BAND SOUND"; }
sleep .5; picture before
a=$(date +%s); page 717 750
for _ in $(seq 60); do loud && break; sleep 1; done; loud || { picture silent; fail "it isn't heard: $(say deck_console | tail -5)"; }
echo "heard after $(( $(date +%s) - a )) s, taken apart here"; picture theirs
page 963 750; sleep .6; loud || fail "as it was isn't heard"; picture bare; page 1211 750; sleep .3
page 1458 750; for _ in $(seq 20); do [ -n "$(find "$work/My Song/takes" -name '*like the dull*' 2>/dev/null)" ] && break; sleep .5; done
kept=$(find "$work/My Song/takes" -name '*like the dull*'); [ -s "$kept" ] || fail "KEEP IT: $(say deck_console | tail -4)"
[ "$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$kept" | cut -d. -f1)" -ge 11 ] || fail "what was kept is too short"
echo "like: ok"
