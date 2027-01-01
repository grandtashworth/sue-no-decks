#!/usr/bin/env bash
# Singing over a song, and what goes in and out with it. The real window on a screen of its own (:104, or
# SCREEN). The song is a click every second. It plays into a made-up sound card, and what comes out of that
# is the made-up microphone, so a take has to have its clicks exactly where the song has them.
# Then: every track to a file of its own, and a song built from pads onto tracks.
#   tests/sing.sh target/debug/sue-no-decks [folder for pictures and takes]
# Needs what tests/live.sh needs.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song/samples"; [ -z "$keep" ] || mkdir -p "$keep"
sink=decks_sing_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
mic=$(pactl load-module module-remap-source master=$sink.monitor source_name=${sink}_mic source_properties=device.description=Made-up_microphone)
screen='' pid=''
trap 'kill $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $mic; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:104} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
mkdir -p "$work/config/sue-no-decks"; echo "more = true" > "$work/config/sue-no-decks/config.toml"   # with all the keys
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:104} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; }
say() {
  printf '%s\n' "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":${2:-{\}}}}" |
    CLAUDE_PROJECT_DIR="$work/My Song" "$deck" mcp | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["content"][0]["text"])'
}
has() { say "$1" "$2" | grep -qF -- "$3"; }
# A song that was taken apart, with a short high click on every second.
song=$XDG_DATA_HOME/sue-no-decks/sounds/mine/Harbour; mkdir -p "$song/patterns"
ffmpeg -loglevel error -f lavfi -i "aevalsrc='0.6*sin(2*PI*2000*t)*lt(mod(t,1),0.01)':s=48000:d=20" -ac 2 "$song/bass.wav"
python3 - "$song" "$work/My Song/.sue-no-decks.toml" "${sink}_mic" <<'P'
import json, sys
d = sys.argv[1]
part = {"name": "Bass", "kind": "bass", "notes": [{"start": 1.0, "end": 2.0, "pitch": 40, "loud": 0.8}]}
json.dump({"song": {"title": "Harbour", "artist": "", "beats": [i * 0.5 for i in range(40)], "parts": [part]}, "tracks": {"Bass": d + "/bass.wav"}}, open(d + "/SOURCE.json", "w"))
open(sys.argv[2], "w").write(f'mic = "{sys.argv[3]}"\n')
P
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
page 570 92; page 123 125; sleep 1; page 245 258; sleep 1   # TAKE APART, and the song
page 353 125; sleep 1; picture tracks                       # ALL TRACKS
page 460 310; sleep 1; picture ready; sleep 6; picture singing   # RECORD OVER IT, after a bar of clicks
page 460 310; sleep 1; picture sung                         # STOP REC
file="$work/My Song/tracks/Harbour.json"
until_ok grep -q '"TAKE 1"' "$file" || fail "no take was kept: $(say deck_console | tail -5)"
[ -z "$keep" ] || cp "$work/My Song/takes/"*.wav "$file" "$keep/"
python3 - "$file" <<'P'
import array, json, subprocess, sys
t = json.load(open(sys.argv[1]))
p = t["pieces"][0]
x = array.array("f", subprocess.run(["ffmpeg", "-v", "error", "-i", p["file"], "-ac", "1", "-f", "f32le", "-"], capture_output=True).stdout)
on = [i for i in range(480, len(x)) if abs(x[i]) > .1 and max(map(abs, x[i - 480:i])) < .1]
off = [((p["at"] + i / 48000 + .5) % 1 - .5) * 1000 for i in on]
print(f"take at {p['at']:.3f} s, {len(x) / 48000:.1f} s long, clicks off by", [round(o, 1) for o in off], "ms")
assert len(off) >= 3, "the song isn't in the take, so it didn't play while it was recorded"
assert max(map(abs, off)) < 15, "the take isn't where it was sung"
P
page 1500 310; until_ok ls "$work/My Song/for other programs/Harbour - every track/open in Reaper.rpp" || fail "SAVE EACH TRACK: $(say deck_console | tail -5)"
ls "$work/My Song/for other programs/Harbour - every track"
page 363 92; page 813 125; sleep .5; page 446 505           # BUILD A SONG: SURPRISE ME
until_ok has deck_build '{}' '"blocks"'; sleep 3; page 930 544; sleep 1
until_ok grep -q '"DRUMS"' "$work/My Song/tracks/no song.json" || { picture built; fail "TO ALL TRACKS: $(say deck_console | tail -5)"; }
picture built
echo "sing: ok"
