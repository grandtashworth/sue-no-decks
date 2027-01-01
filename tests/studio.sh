#!/usr/bin/env bash
# MAKE A SONG, A RECORDING, in the real window and with the network cut off: this computer writes a song,
# plays it as a whole recording, keeps it in the project and lets it be heard. It takes a minute or two and
# needs the studio: ace-lm, ace-synth and their models.
#   SCREEN=:98 STUDIO=~/.local/share/sue-no-decks/studio tests/studio.sh target/release/sue-no-decks [folder for pictures]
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
ln -s "$(realpath "${STUDIO:-$HOME/.local/share/sue-no-decks/studio}")" "$work/data/sue-no-decks/studio"
mkdir -p "$work/config/sue-no-decks"; echo "song_long = ${LONG:-20}" > "$work/config/sue-no-decks/config.toml"
start; xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
is() { say deck_status | tr -d ' \n' | grep -qF -- "$1"; }
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
loud() { tail -c $((48000 * 4 * 2 / 2)) "$work/heard.raw" | python3 -c 'import array,sys; b=sys.stdin.buffer.read(); a=array.array("f"); a.frombytes(b[:len(b)//4*4]); sys.exit(not max(map(abs,a),default=0) > .01)'; }
title() { say deck_status | python3 -c 'import json,sys; print(json.load(sys.stdin)["song_maker"]["title"])'; }
unshare -rn curl -s --max-time 3 https://example.com >/dev/null && fail "there is a network after all"
go make; until_ok is '"page":"make"' || fail "MAKE A SONG"
page 150 280; xdotool type --delay 5 'slow blues, electric guitar'; until_ok is '"style":"slowblues,electricguitar"' || fail "typing the sound"
a=$(date +%s); page 1389 516; sleep 3; picture asked
for _ in $(seq 170); do [ -n "$(find "$work/My Song/takes" -name 'Slow blues*.wav' 2>/dev/null)" ] && break; sleep 1; done
made=$(find "$work/My Song/takes" -name "Slow blues*.wav" 2>/dev/null || true); [ -s "$made" ] || { picture none; fail "no recording: $(say deck_console | tail -4)"; }
echo "a recording of $(ffprobe -v error -show_entries format=duration -of csv=p=0 "$made" | cut -d. -f1) s after $(( $(date +%s) - a )) s, without a network"
until_ok loud || { picture silent; fail "it isn't heard"; }; picture made
page 1389 516; sleep 4; pgrep -f "$work/state.*song.json" >/dev/null || fail "ANOTHER doesn't start"
page 1389 516; sleep 1.5; pgrep -f "$work/state.*song.json" >/dev/null && fail "STOP doesn't stop it"
page 1389 516; sleep 4; kill $pid; sleep 1; pgrep -f "$work/state.*song.json" >/dev/null && fail "it goes on after the desk is gone"
echo "studio: ok"
[ -n "${LIKE:-}" ] || exit 0
# And with a band's sound: LIKE is one of the person's own band sounds. It turns to BAND SOUND and plays there.
mkdir -p "$work/data/sue-no-decks/band-sounds" "$work/data/sue-no-decks/models"; cp "$HOME/.local/share/sue-no-decks/band-sounds/"*.json "$work/data/sue-no-decks/band-sounds/"
ln -s "$HOME/.local/share/sue-no-decks/models/htdemucs-6s.onnx" "$work/data/sue-no-decks/models/"
sed -i "1i song_like = \"$LIKE\"" "$work/config/sue-no-decks/config.toml"   # on top, before any [table]
start; sleep 1.5; page 585 357; go make; until_ok is '"page":"make"' || fail "MAKE A SONG, again"; sleep .5; picture like
page 1389 516; for _ in $(seq 170); do is '"page":"like"' && break; sleep 1; done
is '"page":"like"' || { picture nolike; fail "it doesn't go on to the band's sound: $(say deck_console | tail -4)"; }
: > "$work/heard.raw"; for _ in $(seq 100); do loud && break; sleep 1; done; loud || { picture silentlike; fail "the band's sound isn't heard"; }
sleep 1; picture liked; echo "studio with a band's sound: ok"
