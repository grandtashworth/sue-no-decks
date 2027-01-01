#!/usr/bin/env bash
# The song on tracks, changed while it plays and heard at the other end: MUTE, SOLO, and forty clips put
# with it at once. The real window on a screen of its own (:103, or SCREEN), playing into a made-up sound
# card that is recorded. Nothing comes out of your speakers.
#   tests/tracks.sh target/debug/sue-no-decks [folder for the recording and pictures]
# Needs what tests/live.sh needs.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song"
sink=decks_tracks_$$; module=$(pactl load-module module-null-sink sink_name=$sink rate=48000)
screen='' pid='' ear=''
trap 'kill $ear $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $module; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:103} PULSE_SINK=$sink XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
mkdir -p "$work/config/sue-no-decks"; echo "more = true" > "$work/config/sue-no-decks/config.toml"   # with all the keys
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:103} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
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
# A song that was taken apart: a low tone for the bass, a higher one for the guitar, thirty seconds long.
song=$XDG_DATA_HOME/sue-no-decks/sounds/mine/Harbour; mkdir -p "$song/patterns" "$work/My Song/samples"
tone() { ffmpeg -loglevel error -f lavfi -i "sine=$1:duration=$2:sample_rate=48000" -af volume=$3 -ac 2 "$4"; }
tone 200 30 1 "$song/bass.wav"; tone 330 30 1 "$song/guitar.wav"
tone 1000 4 .06 "$work/My Song/samples/clip 01.wav"
for i in $(seq -w 2 40); do cp "$work/My Song/samples/clip 01.wav" "$work/My Song/samples/clip $i.wav"; done
python3 - "$song" <<'P'
import json, sys
d = sys.argv[1]
note = [{"start": 1.0, "end": 2.0, "pitch": 40, "loud": 0.8}]
part = lambda n, k: {"name": n, "kind": k, "notes": note}
json.dump({"song": {"title": "Harbour", "artist": "", "beats": [i * 0.5 for i in range(60)], "parts": [part("Bass", "bass"), part("Guitar", "guitar")]},
           "tracks": {"Bass": d + "/bass.wav", "Guitar": d + "/guitar.wav"}}, open(d + "/SOURCE.json", "w"))
P
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"$work/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
now() { stat -c %s "$work/heard.raw"; } # how far the recording is, at this moment
go apart; sleep 1; page 245 258; sleep 1
go tracks; sleep 1; page 258 234; sleep .5; picture opened
page 409 233; sleep 2                    # PLAY
a=$(now); page 506 392; sleep 1.2        # the first track, the bass: MUTE
b=$(now); page 506 392; sleep 1.2        # and back
c=$(now); page 559 446; sleep 1.2        # the second, the guitar: SOLO
d=$(now); page 559 446; sleep 1.2        # and back
page 255 643; sleep .5                   # PICK ALL
e=$(now); page 166 681; sleep 3          # EACH ON ITS OWN TRACK, at the line
picture forty
kill $ear; ear=
[ -z "$keep" ] || cp "$work/heard.raw" "$keep/tracks.raw"
file="$work/My Song/tracks/Harbour.json"
until_ok test -f "$file" || fail "the tracks weren't kept"
python3 - "$work/heard.raw" "$file" $a $b $c $d $e <<'P'
import array, json, math, sys
raw = open(sys.argv[1], "rb").read()
x = array.array("f", raw[: len(raw) // 4 * 4])
press = [int(v) / 4 / 48000 for v in sys.argv[3:]]
n = 2400 # whole waves of 200, 330 (nearly) and 1000
def tone(f, i):
    w = x[i:i + n]
    return 2 / n * math.hypot(sum(v * math.sin(math.tau * f * k / 48000) for k, v in enumerate(w)), sum(v * math.cos(math.tau * f * k / 48000) for k, v in enumerate(w)))
at = range(int((press[0] - 1) * 48000), len(x) - n, 1200)
low, high, clips = ([tone(f, i) for i in at] for f in (200, 330, 1000))
when = lambda k: at[k] / 48000
full = lambda l: sorted(l[:30])[15]
turns = lambda l, half: [round(when(k) + n / 96000, 2) for k in range(1, len(l)) if (l[k] > half) != (l[k - 1] > half)]
bass, guitar, added = turns(low, full(low) / 2), turns(high, full(high) / 2), turns(clips, 0.03)
print("pressed", [round(p, 2) for p in press], "\nbass", bass, "\nguitar", guitar, "\nclips", added, "as loud as", round(max(clips), 2))
assert len(bass) == 4 and len(guitar) == 0, "MUTE and SOLO aren't what was heard"
late = [t - p for t, p in zip(bass, press)]
assert all(-0.05 < t < 0.4 for t in late), f"too late: {late}"
assert added and 0 < added[0] - press[4] < 2, "the clips weren't heard while the song played"
quiet = [when(k) for k in range(len(low)) if low[k] + high[k] < full(high) / 3]
assert not quiet, f"the song stopped at {quiet[:3]}"
t = json.load(open(sys.argv[2]))
assert len(t["pieces"]) == 40 and len(t["tracks"]) == 42, (len(t["pieces"]), len(t["tracks"]))
P
echo "tracks: ok"
