#!/usr/bin/env bash
# A song of the songbook, in the real window on a screen of its own (:109, or SCREEN): how long it takes from
# PLAY until something is heard, whether the sound ever stops while the band still learns the rest, and
# pictures of the line that goes along with it.
#   tests/book.sh target/debug/sue-no-decks SONG.gp4 [folder for pictures]
# SONG is any tab or chart. Needs what tests/live.sh needs, and the sounds of tools/sounds.py.
set -euo pipefail
deck=$(realpath "$1"); song=$(realpath "$2"); keep=${3:-}
work=$(mktemp -d); mkdir -p "$work/My Song/takes" "$work/data/sue-no-decks"; [ -z "$keep" ] || mkdir -p "$keep"
ln -s "$(realpath ~/.local/share/sue-no-decks/sounds)" "$work/data/sue-no-decks/sounds"
sink=decks_book_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
screen='' pid='' rec=''
trap 'kill $pid $rec $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:109} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:109} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; }
picture() { [ -z "$keep" ] || ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }
: >"$work/My Song/.sue-no-decks.toml"; cp "$song" "$work/My Song/"
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1.5
page ${BOOK:-482 91}; sleep .4; [ -z "${BOOK2-x}" ] || page ${BOOK2:-815 124}; sleep 1.5; page ${ROW:-150 323}; sleep .6; picture picked
timeout 24 parec --raw --format=float32le --rate=48000 --channels=2 -d $sink.monitor >"$work/heard" & rec=$!
sleep 1; before=$(stat -c %s "$work/heard"); xdotool key space
for i in 1 2 3 4; do sleep 4; picture "playing$i"; done; wait $rec || true; rec=''
python3 - "$work/heard" "$before" <<'P'
import array, sys
x = array.array("f", open(sys.argv[1], "rb").read()); at = int(sys.argv[2]) // 4
loud = [max(map(abs, x[i:i + 9600])) for i in range(at, len(x) - 9600, 9600)]
on = next((i for i, v in enumerate(loud) if v > .003), None)
assert on is not None, "nothing is heard"
quiet = run = 0
for v in loud[on:]:
    run = run + 1 if v < 1e-4 else 0; quiet = max(quiet, run)
print(f"heard {on * .1:.1f} s after PLAY, longest silence {quiet * .1:.1f} s")
assert on * .1 < 8, "that takes too long"
P
echo "book: ok"
