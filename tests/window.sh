#!/usr/bin/env bash
# The real window, driven by a real mouse and keyboard, on a screen of its own (:97) with
# throwaway settings. Never touches your display, your sign-in or your projects.
#   tests/window.sh target/debug/sue-no-decks [folder for pictures]
# Needs Xvfb (or XVFB=/path/to/Xvfb), xdotool, ffmpeg, ImageMagick and python3.
set -euo pipefail
deck=$(realpath "$1"); shots=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song" "$work/run"; chmod 700 "$work/run"
export DISPLAY=:97 XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data XDG_RUNTIME_DIR=$work/run
mkdir -p "$work/config/sue-no-decks"; echo "more = true" > "$work/config/sue-no-decks/config.toml"   # with all the keys
export PULSE_SERVER=unix:/nonexistent PIPEWIRE_REMOTE=nothing # never through your speakers
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" :97 -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
pid=
trap 'kill $pid $screen 2>/dev/null || true; wait 2>/dev/null; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
# Wait for something to become true, for up to ten seconds.
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
shot() { [ -z "$shots" ] || { mkdir -p "$shots"; ffmpeg -loglevel error -y -f x11grab -video_size 1920x1080 -i :97 -frames:v 1 "$shots/$1.png"; }; }
# Click at a place given in desk units. The window is 1440 wide and starts at 240,135. A page is
# 1600 units wide, the whole desk 2320.
page() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) click 1; sleep .15; }
# A page is two keys away: its stage of the work, then the page.
go() { case $1 in
  songs) page 363 92; page 123 125;; guide) page 363 92; page 353 125;; make) page 363 92; page 583 125;; build) page 363 92; page 813 125;;
  apart) page 570 92; page 123 125;; tracks) page 570 92; page 353 125;; notes) page 570 92; page 583 125;; players) page 777 92; page 583 125;; pedals) page 777 92; page 813 125;;
  cut) page 984 92; page 413 125;; change) page 984 92; page 952 125;; voice) page 777 92; page 353 125;; whole) page 1529 92;; claude) page 1403 92;; esac; }
click() { xdotool mousemove $(( 240 + $1 * 18 / 29 )) $(( 135 + $2 * 18 / 29 )) click 1; sleep .15; }
twice() { xdotool mousemove $(( 240 + $1 * 18 / 29 )) $(( 135 + $2 * 18 / 29 )) click --repeat 2 --delay 40 1; }
say() { # a tool for Claude, then its arguments
  printf '%s\n' "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":${2:-{\}}}}" |
    CLAUDE_PROJECT_DIR="$work/My Song" "$deck" mcp | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["content"][0]["text"])'
}
# Whether the file list shows a folder, by the end of its path.
shows() { say deck_status | python3 -c 'import json,sys; sys.exit(not json.load(sys.stdin)["files"]["folder"].endswith(sys.argv[1]))' "$1"; }
has() { say "$1" "$2" | grep -qF -- "$3"; }

apart="$work/data/sue-no-decks/sounds/mine/Old Song/patterns"; mkdir -p "$apart"
printf 'name: BEAT 1\nkind: drums\nbpm: 120\nsnare |....X.......X...|\nkick |X...X...X...X...|\n' > "$apart/BEAT 1.txt"
mkdir -p "$work/data/sue-no-decks/songs"
echo '[{"id":"s-2","title":"Far Song","created_at":"2026-01-02","duration":2},{"id":"s-1","title":"Kept Song","created_at":"2026-01-01","duration":2,"unlocked":true}]' > "$work/data/sue-no-decks/library.json"
ffmpeg -loglevel error -f lavfi -i 'sine=330:duration=2' "$work/data/sue-no-decks/songs/s-1.mp3"

until_ok xdotool getdisplaygeometry || fail "no screen"
# A stand-in for the save window, which answers with a name.
mkdir -p "$work/bin"; printf '#!/bin/sh\necho "%s"\n' "$work/My Song/my mix.mp3" > "$work/bin/zenity"; chmod +x "$work/bin/zenity"
(cd "$work/My Song" && HEARD="$work/heard" CLAUDECODE=1 CLAUDE_CODE_SESSION_ID=x PATH="$work/bin:$PATH" exec "$deck") 2>"$work/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')" # no window manager here to do it
sleep 1; shot 1-asks
[ ! -e "$work/My Song/.sue-no-decks.toml" ] || fail "it made a dotfile without asking"
xdotool search --name '^Sue-No-Decks$' getwindowgeometry | grep -q 1440x810 || fail "not three quarters of the screen"
# Snapped to half the screen and back before the desk has caught up, as when a window is dragged along an edge.
win=$(xdotool search --name '^Sue-No-Decks$'); import -window "$win" "$work/before.png"
for d in .02 .06 .14 .3; do
  for size in "960 1000" "1440 810" "960 1000" "1440 810"; do xdotool windowsize "$win" $size; sleep $d; done; sleep .8
  kill -0 $pid || fail "it crashed when the window was snapped: $(cat "$work/err")"
  import -window "$win" "$work/after.png"
  off=$(compare -metric AE -fuzz 4% "$work/before.png" "$work/after.png" null: 2>&1 | cut -d' ' -f1 || true)
  python3 -c "import sys; sys.exit(float('$off') > 5000)" || fail "the picture is broken after the window was snapped: $off pixels"
done
page 585 357
until_ok test -e "$work/My Song/.sue-no-decks.toml" || fail "YES did nothing"
until_ok has deck_status '{}' '"project"' || fail "Claude can't reach the desk"
until_ok grep -q 'screen_width = 1920' "$work/config/sue-no-decks/config.toml" || fail "the size was not written down"

# Someone who has never seen it: the first page, a job, and a line that always says what is next.
until_ok has deck_status '{}' '"page": "start"' || fail "it doesn't begin at the start"
until_ok has deck_status '{}' 'Something in your head' || fail "the first page doesn't ask"
sleep .3; shot 0-start
page 205 584; until_ok has deck_status '{}' '"page": "make"' || fail "the MAKE A SONG card did nothing"
until_ok has deck_status '{}' 'Press some words for the sound' || fail "it doesn't say what to do first"
page 1335 204; until_ok has deck_status '{}' 'Say what the song should sound like' || fail "SUNO can't be picked"
page 300 280; xdotool type --delay 5 'slow blues'; until_ok has deck_status '{}' '"style": "slow blues"' || fail "typing the sound did nothing"
until_ok has deck_status '{}' 'Sign in to Suno' || fail "it doesn't go on to signing in"
page 991 284; until_ok has deck_status '{}' 'Write the words' || fail "I WRITE THEM doesn't ask for words"
# One question at a time: a word, what goes in front of it, one of your own, a shape and a direction.
go guide; until_ok has deck_status '{}' '"page": "guide"' || fail "STEP BY STEP did nothing"
page 116 387; until_ok has deck_status '{}' '"blues"' || fail "the BLUES key did nothing"
page 100 560; until_ok has deck_status '{}' '"slow blues"' || fail "SLOW didn't go in front of blues"
sleep .3; shot 7-steps
xdotool key Return Return; until_ok has deck_status '{}' 'What do you want to hear playing?' || fail "ENTER didn't go on to the next question"
# Three instruments, one press each, and a fourth from the next page.
page 100 347; page 260 347; page 420 347; until_ok has deck_status '{}' 'acoustic guitar, electric guitar, slide guitar' || fail "a second and third instrument aren't added"
page 555 753; page 100 347; until_ok has deck_status '{}' 'slide guitar, electric piano' || fail "MORE INSTRUMENTS doesn't add to the others"
shot 7b-instruments
page 400 669; xdotool type --delay 5 'hurdy-gurdy'; xdotool key Return
until_ok has deck_status '{}' '"hurdy-gurdy"' || fail "a word of one's own did nothing"
page 945 200; page 260 381; until_ok has deck_status '{}' '[Verse 1]\n' || fail "SIMPLE SONG put in no parts"
page 1088 200; page 100 437; until_ok has deck_status '{}' '[Intro: whispered]' || fail "WHISPERED didn't go with the intro"
sleep .3; shot 8-directions
page 1147 759; until_ok has deck_status '{}' '"script": ""' || fail "START BLANK cleared nothing"
go cut; until_ok has deck_status '{}' '"page": "cut"' || fail "CUT + REMIX did nothing"
until_ok has deck_status '{}' 'Double-click a sound' || fail "an empty cutting page doesn't say how to begin"
# A place this project doesn't have yet is still gone to, and the desk says in large letters why it is empty.
go notes; until_ok has deck_status '{}' '"page": "notes"' || fail "GET THE NOTES did nothing"
for k in "341 parts" "251 samples" "429 takes"; do
  page ${k% *} 256; until_ok shows "/${k#* }" || fail "${k#* } did nothing: $(say deck_status | grep folder)"
done
shot 11-nothing; until_ok has deck_console '{}' 'No takes in this project yet' || fail "it doesn't say why TAKES is empty"
page 160 256
# Building a song: a pad dragged onto a line, moved, copied, made longer and taken back.
drag() { xdotool mousemove $(( 240 + $1 * 9 / 10 )) $(( 135 + $2 * 9 / 10 )) mousedown 1; sleep .1
  xdotool mousemove $(( 240 + ($1 + $3) * 9 / 20 )) $(( 135 + ($2 + $4) * 9 / 20 )); sleep .1
  xdotool mousemove $(( 240 + $3 * 9 / 10 )) $(( 135 + $4 * 9 / 10 )); sleep .1; xdotool mouseup 1; sleep .15; }
song() { say deck_build | python3 -c 'import json,sys; s=json.load(sys.stdin); b=[(x["pad"],x["lane"],x["at"],x["beats"]) for x in s["blocks"]]; sys.exit(not eval(sys.argv[1]))' "$1"; }
go build; until_ok has deck_status '{}' '"page": "build"' || fail "BUILD A SONG did nothing"
until_ok song 'not s["getting_ready"] and len(s["pads"]) == 8' || fail "the pads never got their sounds: $(say deck_build)"
sleep .3; shot 5-pads
drag 102 246 330 641; until_ok song 'b == [(0, "DRUMS", 8, 16)]' || fail "a pad dragged onto a line: $(say deck_build)"
drag 420 641 420 713; until_ok song 'b == [(0, "LEAD", 8, 16)]' || fail "a block dragged to another line: $(say deck_build)"
xdotool key ctrl+d; until_ok song 'len(b) == 2 and b[1] == (0, "LEAD", 24, 16)' || fail "CTRL+D: $(say deck_build)"
drag 1029 713 1390 713; until_ok song 'b[1] == (0, "LEAD", 24, 32)' || fail "a block's edge dragged to the right: $(say deck_build)"
xdotool key Delete; until_ok song 'len(b) == 1' || fail "DELETE: $(say deck_build)"
xdotool key ctrl+z; until_ok song 'len(b) == 2' || fail "CTRL+Z: $(say deck_build)"
page 1559 230; until_ok song 's["music"] == "ROCK" and s["bpm"] == 120' || fail "KIND OF MUSIC: $(say deck_build)"
page 1559 272; until_ok song 's["mood"] == "HOPEFUL"' || fail "MOOD: $(say deck_build)"
page 1360 272; until_ok song 's["mood"] == "" and s["bpm"] == 120' || fail "MOOD back: $(say deck_build)"
page 1559 296; until_ok song 's["style"] == "ROCK"' || fail "PLAYED LIKE: $(say deck_build)"
page 1360 296; until_ok song 's["style"] == ""' || fail "PLAYED LIKE back: $(say deck_build)"
page 1559 320; until_ok song 's["effects"] == "DRY"' || fail "EFFECTS: $(say deck_build)"
page 1360 320; until_ok song 's["effects"] == ""' || fail "EFFECTS back: $(say deck_build)"
page 1559 344; until_ok song 's["struck_with"] == "FINGERS"' || fail "STRUCK WITH: $(say deck_build)"
page 1360 344; until_ok song 's["struck_with"] == ""' || fail "STRUCK WITH back: $(say deck_build)"
page 1559 368; until_ok song 's["weird"] == 1' || fail "HOW WEIRD: $(say deck_build)"
page 1520 425; until_ok song 's["own_samples"] is True' || fail "MY SAMPLES: $(say deck_build)"
page 1520 425; until_ok song 's["private_sounds"] is True and s["own_samples"] is False' || fail "ALL SOUNDS: $(say deck_build)"
page 1520 425; until_ok song 's["private_sounds"] is False' || fail "FREE SOUNDS: $(say deck_build)"
page 446 505; until_ok song 's["beats"] >= 112 and len(b) > 8' || fail "SURPRISE ME: $(say deck_build)"
page 335 582; until_ok song 's["parts"][0]["time"] == "3/4" and len(s["parts"]) > 3' || fail "TIME: $(say deck_build)"
page 822 582; until_ok song 's["parts"][0]["loud"] != "SOFT"' || fail "LOUDNESS: $(say deck_build)"
xdotool key ctrl+z; xdotool key ctrl+z; until_ok song 's["parts"][0]["time"] == "4/4"' || fail "CTRL+Z of a part: $(say deck_build)"
sleep .3; shot 6-song
xdotool key ctrl+s; until_ok ffprobe -v error "$work/My Song/my mix.mp3" || fail "saving the song: $(say deck_console | tail -4)"
long=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$work/My Song/my mix.mp3"); rm "$work/My Song/my mix.mp3"
python3 -c "import sys; sys.exit(not 45 < $long < 130)" || fail "the saved song is $long s long"
# Taking apart: a pattern of a song from before, one square pressed, saved beside the first one.
go apart; until_ok has deck_status '{}' '"page": "apart"' || fail "TAKE APART did nothing"
page 200 257; until_ok has deck_status '{}' 'see what everybody plays' || fail "a song on the shelf didn't open: $(say deck_status | grep next)"
page 1404 230; until_ok has deck_status '{}' 'PLAY it' || fail "ONE LOOP: $(say deck_status | grep next)"
page 1052 462; page 1142 587
until_ok grep -q 'kick .*|X\.x\.X' "$apart/BEAT 1 MINE 1.txt" || fail "the changed pattern: $(cat "$apart"/*.txt; say deck_console | tail -4)"
[ -s "$apart/BEAT 1 MINE 1.gp5" ] && [ -s "$apart/BEAT 1 MINE 1.mid" ] || fail "no tab or MIDI of the pattern"
! grep -q 'x' "$apart/BEAT 1.txt" || fail "the first pattern was changed"
sleep .3; shot 9-apart
rigs() { say deck_status | python3 -c 'import json,sys; s=json.load(sys.stdin)["players"]; sys.exit(not eval(sys.argv[1]))' "$1"; }
# Pedals: one for the bass from the shelf, its first dial turned up, off and on, and the player sent back.
go pedals; until_ok has deck_status '{}' '"page": "pedals"' || fail "PEDALS did nothing"
page 425 233; page 1254 663; until_ok rigs 's["BASS"]["pedals"] == "VERMIN 6 4 > THE FRIDGE 6 4"' || fail "a pedal from the shelf: $(say deck_status)"
drag 662 471 662 438; until_ok rigs 's["BASS"]["pedals"] == "VERMIN 8 4 > THE FRIDGE 6 4"' || fail "a dial: $(say deck_status)"
page 715 577; until_ok rigs 's["BASS"]["pedals"] == "(VERMIN 8 4) > THE FRIDGE 6 4"' || fail "its switch: $(say deck_status)"
xdotool key ctrl+z; until_ok rigs 's["BASS"]["pedals"] == "VERMIN 8 4 > THE FRIDGE 6 4"' || fail "CTRL+Z on PEDALS: $(say deck_status)"
drag 1402 280 1354 256; until_ok rigs 's["BASS"]["back"] > 6 and s["BASS"]["side"] < -1' || fail "the stage: $(say deck_status)"
sleep .3; shot 10-pedals
# The players: a new version is heard, sent back with a reason, and the next one approved. Then it stays.
approved() { say deck_status | python3 -c 'import json,sys; s=json.load(sys.stdin)["approvals"]; sys.exit(not eval(sys.argv[1]))' "$1"; }
mkdir "$work/horn"; ffmpeg -loglevel error -f lavfi -i 'sine=440:duration=2' "$work/horn/1 slow tune.wav"
"$deck" player trumpet "$work/horn" --what 'breath' >/dev/null || fail "no version can be handed in"
go players; until_ok has deck_status '{}' 'Press VERSION 1 and listen' || fail "PLAYERS doesn't say there is something new"
page 1242 296; page 1242 748; until_ok approved 's[0]["state"] == "again" and s[0]["said"][0]["why"] == ["TOO STIFF"]' || fail "NOT YET: $(say deck_status)"
"$deck" player trumpet "$work/horn" --what 'softer' >/dev/null; until_ok has deck_status '{}' 'Press VERSION 2 and listen' || fail "the next version didn't show up by itself"
sleep .3; shot 12-players
page 1468 748; until_ok approved 's[0]["state"] == "approved" and s[1]["state"] == "waiting"' || fail "APPROVED: $(say deck_status)"
! "$deck" player trumpet "$work/horn" >/dev/null 2>&1 || fail "somebody who is approved was changed"
# Claude in the desk, played by a small script: it hears keys, F2 goes away and back, and its end is seen.
cat > "$work/bin/claude" <<'EOF'
#!/bin/bash
printf 'in %s with %s for %s\n' "$PWD" "$*" "$SUE_NO_DECKS_DESK" > "$HEARD"; env | grep -c ^CLAUDE_CODE_ >> "$HEARD"; printf '\e[1mhello\e[0m\r\n'
while read -r line; do printf '%s\n' "$line" >> "$HEARD"; printf 'you said %s\r\n' "$line"; [ "$line" != bye ] || exit 0; done
EOF
chmod +x "$work/bin/claude"
go claude; until_ok has deck_status '{}' '"page": "claude"' || fail "CLAUDE did nothing"
sleep .3; shot 12-claude-asks
page 695 330; until_ok grep -q 'My Song with  for .*My Song' "$work/heard" || fail "NEW TALK started nothing: $(cat "$work/heard")"
grep -qx 0 "$work/heard" || fail "Claude in the desk got the marks of another Claude"
xdotool type --delay 8 'is it on'; xdotool key Return; until_ok grep -qx 'is it on' "$work/heard" || fail "Claude doesn't hear the keys: $(cat "$work/heard")"
xdotool key F2; until_ok has deck_status '{}' '"page": "players"' || fail "F2 didn't go back to the page before"
xdotool key F2; until_ok has deck_status '{}' '"page": "claude"' || fail "F2 didn't come back to Claude"
sleep .4; shot 13-claude
xdotool type --delay 8 'bye'; xdotool key Return; until_ok has deck_console '{}' 'Claude Code has finished' || fail "the desk didn't see Claude leave"
page 262 330; until_ok grep -q 'with --continue' "$work/heard" || fail "GO ON doesn't go on"
go whole; until_ok has deck_status '{}' '"page": "whole"' || fail "WHOLE DESK did nothing"

click 207 1045; xdotool type --delay 5 'Hold the line'; click 328 1208 # then the CHORUS key
until_ok has deck_status '{}' 'Hold the line\n\n[Chorus]' || fail "typing didn't reach the script"
click 551 931; until_ok has deck_status '{}' '"industrial"' || fail "a style key did nothing"
ffmpeg -loglevel error -f lavfi -i 'sine=220:duration=3' -af volume=0.5 "$work/My Song/tone.mp3"
say deck_audio '{"deck":"a","action":"load","path":"tone.mp3"}' >/dev/null
until_ok has deck_status '{}' 'tone.mp3' || fail "the MP3 didn't load"
say deck_audio '{"deck":"a","action":"trim","from":1,"to":2}' | grep -q '"seconds": 1.0' || fail "trim"
say deck_audio '{"deck":"b","action":"splice"}' | grep -q '"seconds": 1.0' || fail "splice"
# The tape: mark a cut on the graph, keep it, find it in the list, and put it back on a deck.
say deck_audio '{"deck":"a","action":"load","path":"tone.mp3"}' >/dev/null
until_ok has deck_status '{}' '"seconds": 3.' || fail "the MP3 didn't load again"
click 202 288; xdotool key i; click 557 288; xdotool key o k # a quarter and three quarters along
kept() { ls "$work/My Song/samples/"*.wav; } # a function, so the * is looked up again on every try
until_ok kept || fail "KEEP CUT kept nothing: $(say deck_status | grep -A3 '"a"') $(say deck_console | tail -6)"
until_ok ffprobe -v error "$work/My Song/samples/"*.wav || fail "the sample can't be read"
long=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$work/My Song/samples/"*.wav)
python3 -c "import sys; sys.exit(not 1.2 < $long < 1.8)" || fail "the cut is $long s, not about half of 3"
has deck_status '{}' '"seconds": 3.' || fail "keeping a cut changed the sound on the deck"
xdotool key ctrl+s; until_ok ffprobe -v error "$work/My Song/my mix.mp3" || fail "saving under a name didn't work: $(say deck_console | tail -4)"
[ -z "$(ls -A "$work/My Song" | grep '^\.sue-no-decks-')" ] || fail "saving left something behind"
# The slider: a quarter along is half as fast, twice in one place is its own speed again.
speed() { say deck_status | python3 -c 'import json,sys; d=json.load(sys.stdin); d=d.get("decks",d); d=d["a"] if "a" in d else d[0]; sys.exit(not eval(sys.argv[1]))' "$1"; }
click 357 318; until_ok speed '45 < d["speed"] < 55 and d["seconds"] > 5.4' || fail "the speed slider: $(say deck_status)"
xdotool key k; sleep .3; ls "$work/My Song/samples/" | grep -q 'speed' || fail "a cut wasn't kept at the speed of the deck: $(ls "$work/My Song/samples")"
rm "$work/My Song/samples/"*speed*
sleep .5; twice 500 318; until_ok speed 'd["speed"] == 100 and d["seconds"] < 3.2' || fail "back to its own speed: $(say deck_status)"
# A folder that is double-clicked opens once: the sound beside the inner folder is then the second row.
mkdir -p "$work/My Song/AA/inner"; cp "$work/My Song/tone.mp3" "$work/My Song/AA/second.mp3"
click 968 244; until_ok shows '/My Song' || fail "PROJECT did nothing"
sleep 2.5 # it looks for new files every so often
twice 1072 275; until_ok shows '/AA' || fail "a double-clicked folder went to $(say deck_status | grep '"folder"')"
click 1072 299; until_ok has deck_status '{}' '"picked": "second.mp3"' || fail "the second row wasn't picked"
click 934 626
until_ok has deck_status '{}' 'second.mp3' || fail "a double-clicked folder didn't open just once"
click 1037 244; until_ok shows '/samples' || fail "SAMPLES did nothing"
twice 1072 275 # SAMPLES, then the first file twice
until_ok has deck_status '{}' 'tone at 0m0' || fail "the sample didn't go from the list to the deck"
say deck_audio '{"deck":"b","action":"lay","from":0.5}' | grep -q '"seconds": \(1.9\|2.[0-3]\)' || fail "overlay"
has deck_library '{"search":"kept"}' '"hear": "HERE"' || fail "the library doesn't know what is on this computer"
say deck_library '{"pick":"s-1","action":"deck_b"}' >/dev/null
until_ok has deck_status '{}' 's-1.mp3' || fail "a library song didn't reach the deck"
say deck_audio '{"deck":"b","action":"reverse"}' >/dev/null # left unsaved, for the end
click 1801 243 # the first song in the list
until_ok has deck_status '{}' 'Far Song' || fail "clicking a song didn't pick it"
has deck_fire '{}' '[DECK]' || fail "it fired with nothing patched"
has deck_tools '{}' 'Not signed in' || fail "it claims to have tools without a sign-in"
sleep .3; shot 2-desk

w=$(xdotool search --name '^Sue-No-Decks$')
# Minimised and brought back, or covered and uncovered, X forgets the picture and wants all of it.
picture() { ffmpeg -loglevel error -f x11grab -draw_mouse 0 -video_size 1440x810 -i :97+240,135 -frames:v 1 -f md5 -; }
same() { [ "$(picture)" = "$before" ]; }
# Take it once two in a row are the same, so nothing is still being drawn.
settled() { before=$(picture); sleep .3; same; }
until_ok settled || fail "the window never comes to rest"
xdotool windowunmap --sync "$w"; sleep .3; ! same || fail "the window didn't hide, so this proves nothing"
xdotool windowmap --sync "$w"; until_ok same || { shot 4-back; fail "it wasn't drawn again after being minimised"; }
xdotool windowfocus "$w"

for s in "1300 740" "1100 700" "900 600"; do xdotool windowsize "$w" $s; sleep .03; done
until_ok grep -q 'width = 900' "$work/config/sue-no-decks/config.toml" || fail "the new size was not remembered"
sleep .5; shot 3-small

quiet() { local a; a=$(awk '{print $14+$15}' /proc/$pid/stat); sleep 1; [ "$(awk '{print $14+$15}' /proc/$pid/stat)" = "$a" ]; }
until_ok quiet || true # let the last resize finish first
a=$(awk '{print $14+$15}' /proc/$pid/stat); sleep 5; b=$(awk '{print $14+$15}' /proc/$pid/stat)
echo "at rest: $((b - a)) hundredths of a second of processor in 5 s, $(awk '/VmRSS/{print int($2/1024)}' /proc/$pid/status) MB"
[ $((b - a)) -le 5 ] || fail "it is busy while nothing happens"
! grep -qE 'libGL|libEGL|libvulkan|/dev/dri|nvidia' /proc/$pid/maps || fail "something opened the graphics card"

# There is no window manager here to press the close button, so ask the way one would.
python3 - "$w" <<'P'
import ctypes, sys
x = ctypes.CDLL("libX11.so.6"); x.XOpenDisplay.restype = ctypes.c_void_p; x.XInternAtom.restype = ctypes.c_ulong
d = ctypes.c_void_p(x.XOpenDisplay(None)); atom = lambda n: x.XInternAtom(d, n, 0)
class C(ctypes.Structure):
    _fields_ = [("type", ctypes.c_int), ("serial", ctypes.c_ulong), ("send", ctypes.c_int), ("display", ctypes.c_void_p),
                ("window", ctypes.c_ulong), ("kind", ctypes.c_ulong), ("format", ctypes.c_int), ("data", ctypes.c_long * 5), ("pad", ctypes.c_long * 24)]
w = int(sys.argv[1]); e = C(33, 0, 1, d, w, atom(b"WM_PROTOCOLS"), 32)
e.data[0] = atom(b"WM_DELETE_WINDOW")
assert x.XSendEvent(d, ctypes.c_ulong(w), 0, 0, ctypes.byref(e)); x.XSync(d, 0) # it has arrived before we leave
P
until_ok bash -c "! kill -0 $pid" || {
    # Say what it was doing: waiting for the disk, or never asked?
    for t in /proc/$pid/task/*; do echo "$(cat "$t/comm") $(awk '{print $3}' "$t/stat") $(cat "$t/wchan")"; done
    ls -la --time-style=full-iso "$work/My Song" "$work/run"; cat /proc/pressure/io; date
    fail "it didn't close"
}
[ "$(ls "$work/My Song/takes" | wc -l)" -ge 1 ] || fail "unsaved edits were lost on closing"
grep -q 'MAIN AGAIN' "$work/My Song/.sue-no-decks.toml" || fail "the song on the pads was lost on closing"
grep -q 'Hold the line' "$work/My Song/.sue-no-decks.toml" || fail "the script was lost on closing"
! ls "$work/run" | grep -q sock || fail "it left its socket behind: $(ls "$work/run")"
echo "window: ok"
