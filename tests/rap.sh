#!/usr/bin/env bash
# Rapping over a beat, in the real window on a screen of its own (:105, or SCREEN). The beat is a click
# twice a second. It plays into a made-up sound card, and what comes out of that is the made-up microphone,
# so a take has to have its clicks exactly where the beat has them. Then something is typed that should be
# behind it, and all of it is kept.
#   tests/rap.sh target/debug/sue-no-decks [folder for pictures and takes]
# Needs what tests/live.sh needs.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song/takes"; [ -z "$keep" ] || mkdir -p "$keep"
sink=decks_rap_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
mic=$(pactl load-module module-remap-source master=$sink.monitor source_name=${sink}_mic source_properties=device.description=Made-up_microphone)
screen='' pid=''
trap 'kill $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $mic; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:105} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:105} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; }
say() {
  printf '%s\n' "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":${2:-{\}}}}" |
    CLAUDE_PROJECT_DIR="$work/My Song" "$deck" mcp | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["content"][0]["text"])'
}
has() { say "$1" "$2" | grep -qF -- "$3"; }
beat="$work/My Song/takes/Clicks.wav"
ffmpeg -loglevel error -f lavfi -i "aevalsrc='0.6*sin(2*PI*2000*t)*lt(mod(t,0.5),0.01)':s=48000:d=20" -ac 2 "$beat"
echo "mic = \"${sink}_mic\"" >"$work/My Song/.sue-no-decks.toml"
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
xdotool key F3; sleep .5; xdotool type --delay 12 'I wind the clock at midnight'; xdotool key Return; xdotool type --delay 12 'money on the table and the city going quiet'; xdotool key Return; xdotool type --delay 12 'cold harbour'
page 704 91; page 124 124; sleep 1; page 178 483           # RAP BOOTH, and the beat in the list
file="$work/My Song/tracks/booth.json"
until_ok grep -q Clicks "$file" || { picture none; fail "the beat wasn't taken: $(say deck_console | tail -5)"; }
picture beat; page 200 747; sleep 7; picture rapping; page 200 747   # RECORD, after four clicks, and STOP REC
until_ok grep -q '"TAKE 1"' "$file" || { picture none; fail "no take was kept: $(say deck_console | tail -5)"; }
sleep 1; picture rapped
grep -q '"on": true,' "$file" || fail "the words don't open for whoever raps"
python3 - "$file" <<'P'
import array, json, subprocess, sys
b = json.load(open(sys.argv[1]))
_, file, at, on = b["takes"][0]
x = array.array("f", subprocess.run(["ffmpeg", "-v", "error", "-i", file, "-ac", "1", "-f", "f32le", "-"], capture_output=True).stdout)
hit = [i for i in range(480, len(x)) if abs(x[i]) > .1 and max(map(abs, x[i - 480:i])) < .1]
off = [((at + i / 48000 + .25) % .5 - .25) * 1000 for i in hit]
print(f"beat of {60 / b['beat'][1]:.2f} BPM, take at {at:.3f} s, {len(x) / 48000:.1f} s long, clicks off by", [round(o, 1) for o in off], "ms")
assert on and len(off) >= 3, "the beat isn't in the take, so it didn't play while it was recorded"
assert max(map(abs, off)) < 15, "the take isn't where it was rapped"
P
page 1244 490; xdotool type --delay 20 'rain, sirens far away'; xdotool key Return
until_ok grep -q 'sirens far away' "$file" || { picture thought; fail "what was typed isn't behind it"; }
page 1490 277; sleep 2; picture playing; page 1490 277; page 1490 363   # PLAY, PAUSE, KEEP IT
until_ok ls "$work/My Song/takes/Clicks (with my voice).wav" || { picture kept; fail "KEEP IT: $(say deck_console | tail -5)"; }
picture kept
# TAP IT, three words with the space bar, and DONE.
page 1302 230; sleep 2; for _ in 1 2 3; do xdotool key space; sleep .4; done; picture tapped; page 1302 230
until_ok python3 -c 'import json,sys; t=json.load(open(sys.argv[1]))["flow"]["taps"]; assert len(t)==3 and all(.2<b-a<.8 for a,b in zip(t,t[1:]))' "$file" || fail "what was tapped isn't kept"
echo "rap: ok"
