#!/usr/bin/env bash
# The notepad, in the real window on a screen of its own (:108, or SCREEN). Something is typed, the desk is
# killed without a warning and opened again, and every word has to be there, also of a tab that was closed.
#   tests/notes.sh target/debug/sue-no-decks [folder for pictures]
# Needs what tests/live.sh needs.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song/takes"; [ -z "$keep" ] || mkdir -p "$keep"
sink=decks_notes_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
mic=$(pactl load-module module-remap-source master=$sink.monitor source_name=${sink}_mic source_properties=device.description=Made-up_microphone)
screen='' pid=''
trap 'kill $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $mic; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:108} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:108} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; }
say() {
  printf '%s\n' "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":${2:-{\}}}}" |
    CLAUDE_PROJECT_DIR="$work/My Song" "$deck" mcp | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["content"][0]["text"])'
}
has() { say "$1" "$2" | grep -qF -- "$3"; }
echo "mic = \"${sink}_mic\"" >"$work/My Song/.sue-no-decks.toml"
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
file="$work/data/sue-no-decks/notepad.json"
page 800 450; xdotool key F3; sleep .5; xdotool type --delay 15 'cold harbour, warm light'     # from whatever page it is
xdotool key ctrl+t; xdotool type --delay 15 'I wind the clock'; xdotool key Return; xdotool type --delay 15 'second line'
until_ok grep -qF 'second line' "$file" || { picture none; fail "it isn't saved while it is typed"; }
picture notes
kill -9 $pid; wait $pid 2>/dev/null || true
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
xdotool key F3; sleep .5; xdotool type --delay 15 'third'; xdotool key ctrl+w; sleep 2; picture closed
python3 - "$file" <<'P'
import json, sys
k = json.load(open(sys.argv[1]))
assert [n["text"] for n in k["open"]] == ["cold harbour, warm light"], k
assert [n["text"] for n in k["closed"]] == ["I wind the clock\nsecond linethird"], k
P
echo "notes: ok"
