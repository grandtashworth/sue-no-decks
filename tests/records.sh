#!/usr/bin/env bash
# MY RECORDS in the real window, against a Brennan that is played by a small program here: its list, what it
# plays, its keys, a song that is fetched and heard, and a band that is learned from its records.
#   SCREEN=:98 tests/records.sh target/release/sue-no-decks [folder for pictures]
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
  (cd "$work/My Song" && if [ -n "${ASK:-}" ]; then exec "$deck"; else exec "$deck"; fi) 2>"$work/err" & pid=$!
  until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
}
mkdir -p "$work/data/sue-no-decks"; ln -s "$(realpath "${SOUNDS:-sounds}")" "$work/data/sue-no-decks/sounds"   # the library, not a copy
MODEL=${MODEL:-$HOME/.local/share/sue-no-decks/models/htdemucs-6s.onnx}; mkdir -p "$work/data/sue-no-decks/models"; ln -s "$MODEL" "$work/data/sue-no-decks/models/"
B="$work/brennan/media/hdd1/music/Rock/The Dull Ones/1971 Slip & Way"; mkdir -p "$B"
for n in 1 2 3 4; do ffmpeg -loglevel error -f lavfi -i "aevalsrc='.25*sin(2*PI*$((80+n))*t)+.12*tanh(3*sin(2*PI*330*t))*exp(-2*mod(t,.5))+.3*(random(0)-.5)*exp(-18*mod(t,.5))':d=8" -ac 2 -ar 44100 "$B/10$n - Tune #$n.mp3"; done
port=$((20000 + $$ % 20000)); python3 -I - "$work/brennan" $port "$work/asked" <<'P' & brennan=$!
import http.server, json, sys, urllib.parse as u
root, port, log = sys.argv[1], int(sys.argv[2]), sys.argv[3]
st = {"state": "paused", "volume": 60, "output": "toslink", "current": {"title": "Old Song", "artist": "Somebody", "album": "An Album", "path": "/media/hdd1/music/Rock/x.mp3"}}
tracks = [{"file": f"10{n} - Tune #{n}.mp3", "title": f"Tune {n}", "artist": "The Dull Ones", "genre": "Rock", "duration": 200} for n in range(1, 5)]
index = {"root": "/media/hdd1/music", "artists": [{"name": "The Dull Ones", "albums": [{"title": "Slip & Way", "year": "1971", "folder": "Rock/The Dull Ones/1971 Slip & Way", "tracks": tracks}]}]}
class H(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a): super().__init__(*a, directory=root)
    def log_message(self, *a): pass
    def say(self, v):
        b = json.dumps(v).encode(); self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do(self, body=b""):
        p = u.urlparse(self.path); a = dict(u.parse_qsl(p.query)).get("action")
        if p.path == "/local-scan.py": return self.say(index)
        if p.path != "/local-player.bin": return super().do_GET()
        if a != "status": open(log, "a").write(f"{a} {p.query} {body.decode()}\n")
        if a == "play": q = json.loads(body); st.update(state="playing", current={"title": q["queue"][0].split("/")[-1], "artist": "The Dull Ones", "album": "", "path": q["queue"][0]})
        if a in ("pause", "resume"): st["state"] = {"pause": "paused", "resume": "playing"}[a]
        self.say(st)
    do_GET = do
    def do_POST(self): self.do(self.rfile.read(int(self.headers["Content-Length"])))
http.server.ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
P
trap 'kill $brennan $ear $pid $screen 2>/dev/null || true; wait 2>/dev/null; pactl unload-module $module; rm -rf "$work"' EXIT
mkdir -p "$work/config/sue-no-decks"; printf '[music]\nindex = "http://127.0.0.1:%s/local-scan.py?action=index"\nfolder = "/nowhere"\n' $port > "$work/config/sue-no-decks/config.toml"
start; xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1
page 585 357; until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
picture() { [ -z "$keep" ] || { mkdir -p "$keep"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i "$DISPLAY" -frames:v 1 "$keep/$1.png"; }; }
is() { say deck_status | tr -d ' \n' | grep -qF -- "$1"; }
parec --raw --format=float32le --rate=48000 --channels=1 --latency-msec=20 --device=$sink.monitor > "$work/heard.raw" & ear=$!
loud() { tail -c $((48000 * 4 * 2 / 2)) "$work/heard.raw" | python3 -c 'import array,sys; b=sys.stdin.buffer.read(); a=array.array("f"); a.frombytes(b[:len(b)//4*4]); sys.exit(not max(map(abs,a),default=0) > .01)'; }
title() { say deck_status | python3 -c 'import json,sys; print(json.load(sys.stdin)["song_maker"]["title"])'; }
asked() { grep -qF -- "$1" "$work/asked"; }
page 363 92; sleep .2; page 1045 125; until_ok is '"page":"records"' || { picture nopage; fail "MY RECORDS"; }
sleep 2; picture empty; page 289 759; sleep 2; picture list
page 289 262; sleep .5; page 1078 254; sleep .3; picture songs
page 753 601; until_ok loud || { picture silent; fail "a song isn't heard here: $(say deck_console | tail -4)"; }; picture here
page 1083 601; until_ok asked 'Tune #2.mp3' || { picture there; fail "the Brennan isn't asked to play"; }
asked '"output":"toslink"' || fail "it changes where the Brennan plays"
sleep 2; page 839 751; until_ok asked 'pause' || { picture pause; fail "PAUSE"; }; page 1003 751; until_ok asked 'next' || fail "NEXT"
page 1499 751; until_ok asked 'level=65' || fail "louder"
page 1417 601; for _ in $(seq 300); do [ -s "$work/data/sue-no-decks/band-sounds/The Dull Ones.json" -o -s "$work/data/sue-no-decks/band-sounds/THE DULL ONES.json" ] && break; sleep 1; done
ls "$work/data/sue-no-decks/band-sounds/"*.json >/dev/null 2>&1 || { picture learn; fail "the band isn't learned: $(say deck_console | tail -5)"; }
[ -z "$(ls -A "$work/data/sue-no-decks/records/learn" 2>/dev/null)" ] || fail "copies of the records are left behind"
sleep .5; picture learned; echo "records: ok"
