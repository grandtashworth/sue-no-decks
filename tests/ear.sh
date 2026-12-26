#!/usr/bin/env bash
# How well does it hear? Plays a song whose notes are known, listens to it, and counts.
#   tests/ear.sh target/release/sue-no-decks-ear model.onnx [folder to keep]
# Needs fluidsynth, a General MIDI sound font, python3 and the separation model.
set -euo pipefail
ear=$(realpath "$1"); model=$(realpath "$2"); w=${3:-$(mktemp -d)}; mkdir -p "$w"
python3 - > "$w/truth.json" <<'P'
import json, random
random.seed(4); g = 60 / 104; at = lambda b: 0.8 + b * g
def n(b, l, p, v=.8): return dict(start=at(b), end=at(b + l), pitch=p, loud=v)
roots = [45, 41, 48, 43]; scale = [57, 60, 62, 64, 67, 69]; gtr, bass, drums, lead = [], [], [], []
for bar in range(12):
    b, r = bar * 4, roots[bar % 4]
    for o, l in ((0, 1.4), (1.5, .4), (2, .9), (3, .4), (3.5, .4)): gtr += [n(b + o, l, p) for p in (r, r + 7, r + 12)]
    bass += [n(b + i / 2, .45, r - 12) for i in range(8)]
    drums += [n(b + i / 2, .1, 42, .5) for i in range(8)] + [n(b, .1, 36), n(b + 2.5, .1, 36), n(b + 1, .1, 38), n(b + 3, .1, 38)]
    lead += [n(b + o, .9, random.choice(scale) + 12) for o in (0, 1, 2, 3)]
print(json.dumps(dict(title="Known", artist="", beats=[at(i) for i in range(49)], parts=[dict(name=a, kind=k, notes=x) for a, k, x in
    (("Guitar", "guitar", gtr), ("Bass", "bass", bass), ("Piano", "keys", lead), ("Drums", "drums", drums))])))
P
(cd "$(dirname "$0")/.." && cargo run -q -p decks-score --example files -- "$w" < "$w/truth.json")
fluidsynth -q -ni -g 0.6 -F "$w/known.wav" "${SOUNDFONT:-/usr/share/sounds/sf2/FluidR3_GM.sf2}" "$w/song.mid" >/dev/null 2>&1
"$ear" "$w/known.wav" "$w/heard" --model "$model" ${AGAIN:+--again} | tail -1
python3 - "$w" <<'P'
import json, sys
t, h = (json.load(open(f"{sys.argv[1]}/{f}")) for f in ("truth.json", "heard/notes.json"))
b = h["beats"]; tempo = 60 * 20 / (b[30] - b[10]); off = min(abs(x - .8) for x in b[::4]); bad = []
print(f"tempo {tempo:.1f} (104), first beat of a bar {off * 1000:.0f} ms off")
if abs(tempo - 104) > 1 or off > .06: bad.append("the beat")
# All pitched notes together: which part a note was put in is judged below.
def score(a, b):
    left, hit = list(b), 0
    for n in a:
        m = next((m for m in left if m["pitch"] == n["pitch"] and abs(m["start"] - n["start"]) < .06), None)
        if m: left.remove(m); hit += 1
    return hit / max(len(a), 1), hit / max(len(b), 1)
get = lambda s, k: [n for p in s["parts"] if p["kind"] in k for n in p["notes"]]
for name, kinds, need in (("all pitched", ("guitar", "bass", "keys", "other", "voice"), .7), ("bass", ("bass",), .8), ("guitar", ("guitar",), 0), ("piano", ("keys",), 0), ("drums", ("drums",), .7)):
    found, right = score(get(t, kinds), get(h, kinds)); f = 2 * found * right / max(found + right, 1e-9)
    print(f"{name}: found {found:.0%} of the notes, {right:.0%} of what was written is right")
    if f < need: bad.append(name)
sys.exit("not good enough: " + ", ".join(bad) if bad else 0)
P
