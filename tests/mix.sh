#!/usr/bin/env bash
# The mixer, in the real window on a screen of its own (:107, or SCREEN). Three beats of 100, 125 and 88 a
# minute are put on tracks of their own and on one beat, one of them fades in, and in what KEEP IT saves
# every hit has to be where the others are.
#   tests/mix.sh target/debug/sue-no-decks [folder for pictures and the mix]
# Needs what tests/live.sh needs.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song/takes"; [ -z "$keep" ] || mkdir -p "$keep"
sink=decks_mix_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
mic=$(pactl load-module module-remap-source master=$sink.monitor source_name=${sink}_mic source_properties=device.description=Made-up_microphone)
screen='' pid=''
trap 'kill $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $mic; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:107} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
mkdir -p "$work/config/sue-no-decks"; echo "more = true" > "$work/config/sue-no-decks/config.toml"   # with all the keys
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:107} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; }
say() {
  printf '%s\n' "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":${2:-{\}}}}" |
    CLAUDE_PROJECT_DIR="$work/My Song" "$deck" mcp | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["content"][0]["text"])'
}
has() { say "$1" "$2" | grep -qF -- "$3"; }
drum() { # name, beats a minute, how high
  python3 - "$work/My Song/takes/$1.wav" "$2" "$3" <<'P'
import math, struct, sys, wave
file, bpm, high = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
x = [0.0] * (48000 * 16)
for k in range(int(15.5 * bpm / 60)):
    at, hz = round((.2 + k * 60 / bpm) * 48000), 70 if k % 4 == 0 else high
    for i in range(1900):
        x[at + i] += .6 * math.sin(2 * math.pi * hz * i / 48000) * math.exp(-i / 420)
w = wave.open(file, "wb"); w.setparams((1, 2, 48000, 0, "NONE", ""))
w.writeframes(b"".join(struct.pack("<h", int(v * 32000)) for v in x))
P
}
drum "A hundred" 100 1800; drum "B fast" 125 2600; drum "C slow" 88 1300
echo "mic = \"${sink}_mic\"" >"$work/My Song/.sue-no-decks.toml"
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
table() { cat "$work/My Song/tracks/"*.json 2>/dev/null; }
tracks() { [ "$(table | grep -c '"tempo"')" -ge "$1" ]; }
page 984 91; page 143 125; sleep 1; page 205 231; sleep 1; picture list     # MIXER, MY PROJECT
page 100 266; page 100 290; page 100 315; page 142 681                       # all three, each on its own track
until_ok tracks 3 || { picture none; fail "no beat was found: $(say deck_console | tail -5)"; }
picture loose; page 554 669                                                  # ALL OF THEM
until_ok grep -rqF 'on the beat' "$work/My Song/tracks" --include='*.json' || { picture loose; fail "nothing was put on the beat: $(say deck_console | tail -5)"; }
sleep 1; picture beat
page 365 350; page 936 700; page 354 232; sleep 4; picture playing; page 354 232   # the second track, FADE IN, PLAY, PAUSE
page 1515 232                                                                # KEEP IT
mix="$work/My Song/takes/My mix.wav"
until_ok ls "$mix" || { picture kept; fail "KEEP IT: $(say deck_console | tail -5)"; }
sleep 1; picture kept; table >"${keep:-$work}/table.json"; [ -z "$keep" ] || cp "$mix" "$keep/"
python3 - "$mix" "${keep:-$work}/table.json" <<'P'
import array, json, subprocess, sys
t = json.load(open(sys.argv[2]))
assert len(t["tracks"]) == 3 and any("FADE IN" in k.get("moves", {}).get("on", []) for k in t["tracks"]), "tracks or fade missing"
gap, first = t["beats"][1] - t["beats"][0], t["beats"][0]
worst = 0
for p in t["pieces"]:
    x = array.array("f", subprocess.run(["ffmpeg", "-v", "error", "-i", p["file"], "-ac", "1", "-f", "f32le", "-"], capture_output=True).stdout)
    a, n = round(p["from"] * 48000), round(p["long"] * 48000)
    hit = [i for i in range(a, min(a + n, len(x))) if abs(x[i]) > .08 and max(map(abs, x[max(0, i - 4000):i] or [0])) < .08]
    off = [((p["at"] + i / 48000 - p["from"] - first + gap / 4) % (gap / 2) - gap / 4) * 1000 for i in hit]
    print(f"{p['name']}: at {60 / p['tempo']['gap']:.2f} a minute, {len(hit)} hits, off by {min(off):.1f} to {max(off):.1f} ms")
    assert len(hit) > 15
    worst = max(worst, max(map(abs, off)))
print(f"the song goes at {60 / gap:.2f}")
assert abs(60 / gap - 100) < .2, "the first one doesn't set the speed"
assert worst < 6, "they aren't on one beat"
P
echo "mix: ok"
