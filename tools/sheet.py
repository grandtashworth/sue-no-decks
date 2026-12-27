#!/usr/bin/env python3
"""Check song sheets (docs/song-sheet.md), and say which of the desk's sounds come nearest.

  tools/sheet.py SHEET.json ... [--match]
"""
import json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
MUSIC = re.findall(r'^\s+name: "([A-Z ]+)"', (ROOT / "crates/core/src/recipe.rs").read_text(), re.M)
MOODS = re.findall(r'name: "([A-Z-]+)"', (ROOT / "crates/core/src/mood.rs").read_text())
KINDS = "kick snare clap hat open-hat crash ride tom percussion hits loops guitar bass keys organ pads synth strings wind voices effects".split()
ROLES = "drums bass chords lead texture voice".split()


def lines(file):
    """The names of the lines in a MIDI file, in small letters."""
    try:
        b = pathlib.Path(file).read_bytes()
    except (OSError, TypeError):
        return set()
    out, at = set(), 14
    while b[at:at + 4] == b"MTrk":
        end = at + 8 + int.from_bytes(b[at + 4:at + 8], "big")
        # The name comes first, or after the speed and the time: look among the opening events.
        m = re.search(rb"\xff\x03([\x00-\x7f])", b[at + 8:min(end, at + 72)])
        if m:
            start = at + 8 + m.end()
            out.add(b[start:start + m[1][0]].decode("utf-8", "replace").lower())
        at = end
    return out


def check(s):
    bad = [f"{k} is missing" for k in ("title", "artist", "audio", "origin", "bpm", "key", "music", "mood", "instruments") if not s.get(k)]
    for k in [s.get("audio"), s.get("score"), *(s.get("stems") or {}).values()]:
        if k and not pathlib.Path(k).is_file():
            bad.append(f"no such file: {k}")
    if s.get("music") and s["music"] not in MUSIC:
        bad.append(f"music {s['music']}: not one of {', '.join(MUSIC)}")
    if s.get("mood") and s["mood"] not in MOODS:
        bad.append(f"mood {s['mood']}: not one of {', '.join(MOODS)}")
    parts = [p.get("name") for p in s.get("parts") or []]
    bad += [f"{p.get('name')}: bpm {p['bpm']} isn't a speed" for p in s.get("parts") or [] if "bpm" in p and not (isinstance(p["bpm"], (int, float)) and 30 <= p["bpm"] <= 300)]
    known = {k.lower() for k in s.get("stems") or {}} | lines(s.get("score")) | {"piano"}
    for i in s.get("instruments") or []:
        n = i.get("name", "an instrument without a name")
        if i.get("kind") not in KINDS:
            bad.append(f"{n}: kind {i.get('kind')} isn't one the desk knows")
        if i.get("role") not in ROLES:
            bad.append(f"{n}: role {i.get('role')} isn't one the desk knows")
        if any(not 1 <= (i.get("sound") or {}).get(k, 0) <= 5 for k in ("bright", "rings", "rough")):
            bad.append(f"{n}: sound needs bright, rings and rough, 1 to 5")
        if len(i.get("describe", "")) < 20:
            bad.append(f"{n}: describe it in a sentence or two")
        bad += [f"{n}: there is no part {p}" for p in i.get("parts") or [] if p not in parts]
        bad += [f"{n}: track {t} is neither a stem nor a line of the score" for t in i.get("tracks") or [] if len(known) > 1 and str(t).lower() not in known]
    for k in s.get("keep") or []:
        if str(k.get("track", "")).lower() not in {x.lower() for x in s.get("stems") or {}}:
            bad.append(f"keep: there is no stem {k.get('track')}")
        if not (isinstance(k.get("from"), (int, float)) and isinstance(k.get("to"), (int, float)) and 0 <= k["from"] < k["to"]):
            bad.append(f"keep: {k.get('track')} needs from and to in seconds")
    return bad


def match(file):
    """The nearest free sounds. The desk does the choosing, so this says what it would really use."""
    new = [ROOT / "target/release/sue-no-decks", ROOT / "target/debug/sue-no-decks"]
    program = max((p for p in new if p.exists()), key=lambda p: p.stat().st_mtime, default="sue-no-decks")
    subprocess.run([program, "replay", file])


bad = False
for a in [a for a in sys.argv[1:] if a[0] != "-"] or sys.exit(__doc__):
    try:
        s = json.loads(pathlib.Path(a).read_text())
        wrong = check(s)
    except (OSError, ValueError, AttributeError, TypeError) as e:
        s, wrong = {}, [f"can't be read: {e}"]
    print(f"{a}: {'fine' if not wrong else ''}" + "".join(f"\n  {w}" for w in wrong))
    bad |= bool(wrong)
    if "--match" in sys.argv and not wrong:
        match(a)
sys.exit(bad)
