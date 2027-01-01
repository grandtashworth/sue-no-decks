#!/usr/bin/env bash
# A pedal that is stepped on while a sound plays, heard at the other end: the real window on a screen
# of its own (:98, or SCREEN), playing into a made-up sound card that is recorded. Nothing comes out of your speakers.
#   tests/live.sh target/debug/sue-no-decks [folder for the recording]
# Needs what tests/window.sh needs, and a sound server with pactl and parec.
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
  cut) page 984 92; page 413 125;; change) page 984 92; page 952 125;; voice) page 777 92; page 353 125;; whole) page 1529 92;; claude) page 1403 92;; esac; }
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
ffmpeg -loglevel error -f lavfi -i 'sine=200:duration=30:sample_rate=48000' -af volume=0.8 "$work/My Song/tone.wav"
say deck_audio '{"deck":"a","action":"load","path":"tone.wav"}' >/dev/null
until_ok has deck_status '{}' 'tone.wav' || fail "the tone didn't load"
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
now() { stat -c %s "$work/heard.raw"; } # how far the recording is, at this moment
sleep .3
# It plays on CUT + REMIX first, and must go on without a gap when the page is turned.
say deck_audio '{"deck":"a","action":"play"}' >/dev/null; sleep 1
go pedals; sleep 1
a=$(now); page 1254 663; sleep 1.5        # VERMIN on
b=$(now); page 715 577; sleep 1.5        # its switch: off
c=$(now); page 715 577; sleep 1.5        # on again
d=$(now); go cut; sleep 1.5         # back to CUT + REMIX: bare again, and still playing
kill $ear; ear=
[ -z "$keep" ] || { mkdir -p "$keep"; cp "$work/heard.raw" "$keep/live.raw"; echo "$a $b $c $d" > "$keep/live.txt"; }
python3 - "$work/heard.raw" $a $b $c $d <<'P'
import array, math, sys
x = array.array("f", open(sys.argv[1], "rb").read()[: -(len(open(sys.argv[1], "rb").read()) % 4) or None])
press = [int(v) / 4 / 48000 for v in sys.argv[2:]]
n = 480
def bent(i):
    """How much of four whole waves is not the plain tone."""
    w = x[i:i + n * 2]; all_ = sum(v * v for v in w)
    s = sum(v * math.sin(math.tau * 200 * k / 48000) for k, v in enumerate(w)); c = sum(v * math.cos(math.tau * 200 * k / 48000) for k, v in enumerate(w))
    return 1 - 2 * (s * s + c * c) / len(w) / all_ if all_ > 1e-6 else -1
b = [bent(i) for i in range(0, len(x) - n * 2, n)]
first = next(i for i, v in enumerate(b) if v > -0.5) + 2
gaps = [i for i in range(first, len(b) - 3) if b[i] < -0.5]
on = [v > 0.02 for v in b]
turns = [i / 100 for i in range(first + 1, len(on) - 3) if on[i] != on[i - 1]]
print("pressed", [round(p, 2) for p in press], "heard", turns, "gaps", [i / 100 for i in gaps])
steady = [t for k, t in enumerate(turns) if k == 0 or t - turns[k - 1] > 0.1]
# A wave that goes on obeys x[n+1] + x[n-1] = 2 cos(w) x[n]. A crackle doesn't. Looked at where the sound is bare.
w = 2 * math.cos(math.tau * 200 / 48000)
bare = [(first * n, int(press[0] * 48000))] + ([(int(steady[1] * 48000) + 4800, int(press[2] * 48000)), (int(steady[3] * 48000) + 4800, len(x) - n * 4)] if len(steady) == 4 else [])
rough = [k / 48000 for p, q in bare for k in range(p + 1, q - 1) if abs(x[k + 1] + x[k - 1] - w * x[k]) > 2e-3]
print("crackles", len(rough), rough[:4])
assert not rough, "it crackles"
assert not gaps, "it stopped for a moment"
assert len(steady) == 4, "not every press was heard once"
assert all(-0.05 < t - p < 0.45 for t, p in zip(steady, press)), "too late"
P
echo "live: ok"
