#!/usr/bin/env bash
# The parts of a song that is built, changed while it plays and heard at the other end: a count-in, then
# another time signature, speed and loudness for one part. The sound may not stop for it. The real window
# on a screen of its own (:105, or SCREEN), playing into a made-up sound card that is recorded.
#   tests/parts.sh target/debug/sue-no-decks [folder for the recording and pictures]
# Needs what tests/live.sh needs.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song"
sink=decks_parts_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
screen='' pid='' ear=''
trap 'kill $ear $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:105} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
mkdir -p "$work/config/sue-no-decks"; echo "more = true" > "$work/config/sue-no-decks/config.toml"   # with all the keys
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:105} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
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
(cd "$work/My Song" && exec "$deck") 2>"$work/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
go build; sleep 1; page 446 505                          # SURPRISE ME
until_ok has deck_build '{}' '"INTRO"' || fail "no song: $(say deck_console | tail -5)"
sleep 6; page 1524 582; until_ok has deck_build '{}' '"count_in":true' || until_ok has deck_build '{}' '"count_in": true' || fail "COUNT IN"
page 140 505; sleep 1; a=$(stat -c %s "$work/heard.raw"); page 152 544; sleep 7; picture playing   # FROM THE START: a bar of clicks, then the song
page 335 582; sleep .3; picture time                     # the part's TIME, while it plays
sleep 5; page 494 582; sleep 5; page 822 582; sleep 6; picture changed
say deck_build > "$work/now.json"; [ -z "$keep" ] || cp "$work/heard.raw" "$work/now.json" "$keep/"
kill $ear; ear=''
python3 - "$work/heard.raw" "$work/now.json" "$a" <<'P'
import array, json, sys
x = array.array("f"); b = open(sys.argv[1], "rb").read()[int(sys.argv[3]) // 4 * 4:]; x.frombytes(b[:len(b) // 4 * 4])
song = json.loads(open(sys.argv[2]).read()); part = song["parts"][0]
assert part["time"] == "3/4", part
step = 480; loud = [max(map(abs, x[i:i + step])) for i in range(0, len(x) - step, step)]
at = next(i for i, v in enumerate(loud) if v > .01)
beat = 6000 / song["bpm"]
clicks = [max(loud[max(0, int(at + n * beat) - 2):int(at + n * beat) + 6]) for n in range(4)]
between = [max(loud[int(at + (n + .5) * beat):int(at + (n + .9) * beat)]) for n in range(3)]
print("clicks", [round(c, 2) for c in clicks], "between them", [round(c, 3) for c in between])
assert min(clicks) > 3 * max(between), "no count-in"
rest = loud[int(at + 4 * beat):]; still = run = 0
for v in rest[:-50]:
    run = run + 1 if v < 1e-4 else 0; still = max(still, run)
print(f"{len(rest) / 100:.1f} s of song, longest silence {still * 10} ms")
assert still < 60, "the song stopped while it was changed"
P
echo "parts: ok"
