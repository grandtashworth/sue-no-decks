#!/usr/bin/env bash
# The box of sounds, in the real window on a screen of its own (:112, or SCREEN): F4 opens it, a letter turns
# to a card and it is heard at once, * keeps it, the arrow plays the next, and it is found again.
#   tests/sounds.sh target/debug/sue-no-decks [folder for pictures]
# Needs what tests/live.sh needs, and the sounds of tools/sounds.py. OPEN=10 waits longer for the drawers, on a slow disk.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song/takes" "$work/data/sue-no-decks"; [ -z "$keep" ] || mkdir -p "$keep"
ln -s "$(realpath ~/.local/share/sue-no-decks/sounds)" "$work/data/sue-no-decks/sounds"
sink=decks_sounds_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
screen='' pid='' rec=''
trap 'kill $pid $rec $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:112} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:112} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; }
picture() { [ -z "$keep" ] || ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }
: >"$work/My Song/.sue-no-decks.toml"
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1.5
marks=$work/data/sue-no-decks/favourites.json
timeout $((12 + ${OPEN:-2})) parec --latency-msec=20 --raw --format=float32le --rate=48000 --channels=2 -d $sink.monitor >"$work/heard" & rec=$!
sleep .5; xdotool key F4; sleep "${OPEN:-2}"; picture opened; page 115 370; sleep .4   # KICKS
now() { stat -c %s "$work/heard"; }
one=$(now); xdotool key m; sleep 1.5; two=$(now); xdotool key asterisk; sleep .6; picture letter
xdotool key Down; sleep 1.5; three=$(now)
until_ok grep -q kick "$marks" || fail "the star isn't kept"
page 115 265; sleep .6; picture favourites
page 778 229; xdotool type --delay 20 'thunder'; sleep .5; xdotool key Return; sleep 1.5; picture found
kill $rec 2>/dev/null || true; wait $rec 2>/dev/null || true; rec=''
python3 - "$work/heard" $one $two $three <<'P'
import array, sys
b = open(sys.argv[1], "rb").read(); x = array.array("f", b[:len(b) // 4 * 4]); one, two, three = (int(v) // 4 for v in sys.argv[2:])
top = lambda a, b: max(map(abs, x[a:b]), default=0)
def first(a, b): return next((i - a for i in range(a, b) if abs(x[i]) > .003), None)
assert top(0, one) < 1e-3, "something plays by itself"
f = first(one, two); assert f is not None, "a letter plays nothing"
g = first(two, three); assert g is not None, "the arrow plays nothing"
assert top(three, len(x)) > .003, "what was searched isn't heard"
print(f"heard {f / 96000:.2f} s after the letter")
P
page 1378 661; sleep 1.5; picture used
grep -qi "thunder" <(tr -d "\n" <"$marks" | sed 's/.*"used"//') || fail "what was used isn't remembered"
xdotool key F4; sleep .8; picture back; kill -0 $pid || fail "the desk is gone"
[ ! -s "${keep:-$work}/err" ] || { cat "${keep:-$work}/err"; }
grep -qi '"used".*made/' <(tr -d "\n" <"$marks") && fail "a made sound came up while REAL ONLY is lit"
echo "sounds: ok"
