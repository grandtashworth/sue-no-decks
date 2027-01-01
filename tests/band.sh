#!/usr/bin/env bash
# A whole built song on PEDALS: everybody plays on without a gap while one walks from player to player
# and puts pedals on them. Recorded from a made-up sound card, as in live.sh.
#   SCREEN=:102 tests/band.sh target/debug/sue-no-decks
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
say deck_build '{"action":"surprise"}' >/dev/null; sleep .5
until_ok has deck_build '{}' '"getting_ready": false' || fail "the song never got its sounds"
go pedals; sleep 1; page 425 233; page 260 301; sleep 1   # BASS, then EVERYBODY
page 1254 663; sleep 1.5; page 865 233; sleep 1              # VERMIN for the bass, then LEAD
page 215 760; sleep 1.5; page 200 233; sleep 1               # DELAY REPAY for the lead, then DRUMS
end=$(now); page 490 301; sleep 1.5; page 260 301; sleep 2   # only the drums, then everybody again
back=$(now); sleep 1
rigs=$(say deck_status | python3 -c 'import json,sys; print(sorted(k for k, v in json.load(sys.stdin)["players"].items() if v["pedals"]))')
[ "$rigs" = "['BASS', 'LEAD']" ] || { echo "FAIL: pedals on $rigs"; exit 1; }
kill $ear; ear=
python3 - "$work/heard.raw" $end $back <<'P'
import array, sys
d = open(sys.argv[1], "rb").read(); x = array.array("f", d[: len(d) // 4 * 4]); end, back = (int(v) // 4 for v in sys.argv[2:])
loud = [max(map(abs, x[i:i + 480])) for i in range(0, len(x) - 480, 480)]
first = next(i for i, v in enumerate(loud) if v > 1e-3)
gaps = [i / 100 for i in range(first, end // 480) if loud[i] < 1e-5]
print("heard from", first / 100, "to", end / 48000, "gaps", gaps)
assert first / 100 < 5 and not gaps, "it stopped for a moment"
assert max(loud[back // 480 - 50:]) > 1e-2, "everybody didn't come back"
P
echo "band: ok"
