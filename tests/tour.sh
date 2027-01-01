#!/usr/bin/env bash
# SHOW ME, in the real window on a screen of its own (:110, or SCREEN): F1 begins it, Page Down goes through
# the pages, and Esc ends it on the page where somebody was, with nothing of theirs changed.
#   tests/tour.sh target/debug/sue-no-decks [folder for pictures]
# Needs what tests/live.sh needs.
set -euo pipefail
deck=$(realpath "$1"); keep=${2:-}
work=$(mktemp -d); mkdir -p "$work/My Song/takes"; [ -z "$keep" ] || mkdir -p "$keep"
screen='' pid=''
trap 'kill $pid $screen 2>/dev/null || true; wait 2>/dev/null; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }
until_ok() { for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return 0; sleep .1; done; return 1; }
export DISPLAY=${SCREEN:-:110} XDG_CONFIG_HOME=$work/config XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
unset WAYLAND_DISPLAY WAYLAND_SOCKET SUE_NO_DECKS_DESK   # never the desk this may have been started from
"${XVFB:-Xvfb}" ${SCREEN:-:110} -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & screen=$!
shot() { ffmpeg -loglevel error -y -f x11grab -video_size 1440x810 -i "$DISPLAY+240,135" -frames:v 1 "$1"; }
: >"$work/My Song/.sue-no-decks.toml"
until_ok xdotool getdisplaygeometry || fail "no screen"
(cd "$work/My Song" && exec "$deck") 2>"${keep:-$work}/err" & pid=$!
until_ok xdotool search --name '^Sue-No-Decks$' || fail "no window: $(cat "$work/err")"
xdotool windowfocus "$(xdotool search --name '^Sue-No-Decks$')"; sleep 1.5
sum() { (cd "$work/My Song" && find . -type f | sort | xargs -d'\n' md5sum | md5sum); }
sleep 2; was=$(sum); shot "$work/before.png"
xdotool key F1; sleep 1; shot "$work/1.png"
cmp -s "$work/before.png" "$work/1.png" && fail "F1 shows nothing"
for i in $(seq 2 20); do xdotool key Next; sleep .5; shot "$work/$i.png"; done
[ "$(md5sum "$work"/[0-9]*.png | cut -d' ' -f1 | sort -u | wc -l)" -ge 18 ] || fail "it doesn't go through the pages"
[ -z "$keep" ] || cp "$work"/[0-9]*.png "$keep/"
xdotool key Escape; sleep 3; kill -0 $pid || fail "the desk is gone"
[ "$(sum)" = "$was" ] || fail "something in the project is different"
echo "tour: ok"
