#!/usr/bin/env bash
# LEVELS in the real window, with real music: one side, then one player, is silenced and heard to be gone.
#   MUSIC=song.wav SCREEN=:98 tests/levels.sh target/release/sue-no-decks
# It needs the splitter's model, which the desk fetches the first time somebody takes a song apart.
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
  (cd "$work/My Song" && exec "$deck") 2>"$work/err" & pid=$!
  until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
}
start; xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
# How loud left, right, and below 150 Hz are in the next three seconds.
ears() { (timeout 3 parec -d $sink.monitor --format=float32le --rate=48000 --channels=2 2>/dev/null || true) | python3 -c 'import sys,array
v=array.array("f",sys.stdin.buffer.read()); a=b=0
l,r=(sum(x*x for x in v[c::2]) for c in (0,1))
print("%.3f %.3f"%(l,r))'; }
less() { python3 -c 'import sys; sys.exit(0 if float(sys.argv[1]) < float(sys.argv[2])*float(sys.argv[3]) else 1)' "$@"; }
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
field() { say deck_status | python3 -c 'import json,sys; v=json.load(sys.stdin)
for k in sys.argv[1].split("/"): v=v[k]
print(v)' "$1"; }
is() { [ "$(field "$1")" = "$2" ]; }
model=${XDG_REAL:-$HOME/.local/share}/sue-no-decks; mkdir -p "$work/data/sue-no-decks"; for f in "$model"/*.onnx "$model"/models; do [ ! -e "$f" ] || ln -s "$f" "$work/data/sue-no-decks/"; done
ffmpeg -loglevel error -y -ss 20 -t 16 -i "${MUSIC:?a song with drums}" -ar 48000 -ac 2 "$work/My Song/Song.wav"
say deck_audio '{"deck":"a","action":"next","path":"Song.wav","title":"Song"}' >/dev/null; until_ok is in_player Song || fail "no song"
page 841 821; until_ok is page levels || fail "LEVELS didn't open"; picture before
page 247 821; until_ok is playing True || fail "it doesn't play"; read -r l r <<<"$(ears)"; less 1 "$l" 1 && less 1 "$r" 1 || fail "nothing is heard: $l $r"
page 1542 234; sleep .3; read -r l r <<<"$(ears)"; less "$l" "$r" .001 || fail "the left side is still there: $l $r"
page 1542 234; page 800 370
for _ in $(seq 180); do [ "$(field levels_ready)" = True ] && break; sleep 1; done; is levels_ready True || { picture failed; fail "not taken apart: $(say deck_console | tail -4)"; }
is playing True || { page 333 821; page 247 821; }
page 1542 370; until_ok is levels/DRUMS 0.0 || fail "the drums weren't switched off"; sleep 1; picture after
page 799 735; until_ok find "$work/My Song/takes/Song, my levels.wav" || fail "nothing was saved"; sleep 1
[ -z "$keep" ] || cp "$work/My Song/Song.wav" "$work/My Song/takes/Song, my levels.wav" "$work/My Song/parts/Song/"*.wav "$keep/"
python3 - "$work/My Song/Song.wav" "$work/My Song/takes/Song, my levels.wav" "$work/My Song/parts/Song/drums.wav" <<'P' || fail "the drums are still in the saved song"
import sys,subprocess,array
def load(f): return array.array("f",subprocess.run(["ffmpeg","-v","error","-i",f,"-ar","48000","-f","f32le","-"],capture_output=True).stdout)
song,new,drums=map(load,sys.argv[1:]); off=sum((a-b-d)**2 for a,b,d in zip(song,new,drums)); all=sum(d*d for d in drums)
print("drums %.1f, left of them %.5f"%(all,off)); sys.exit(0 if all>1 and off<all*.001 else 1)
P
page 1290 735; until_ok is page start || [ "$(field page)" != levels ] || fail "BACK doesn't go back"
kill -0 $pid || fail "the desk is gone"
echo "levels: ok"
