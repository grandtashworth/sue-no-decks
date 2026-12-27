#!/usr/bin/env python3
"""Check song sheets (docs/song-sheet.md), and say which of the desk's sounds come nearest.

  tools/sheet.py SHEET.json ... [--match]
"""
import csv, json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
MUSIC = re.findall(r'^\s+name: "([A-Z ]+)"', (ROOT / "crates/core/src/recipe.rs").read_text(), re.M)
MOODS = re.findall(r'name: "([A-Z-]+)"', (ROOT / "crates/core/src/mood.rs").read_text())
KINDS = "kick snare clap hat open-hat crash ride tom percussion hits loops guitar bass keys organ pads synth strings wind voices effects".split()
ROLES = "drums bass chords lead texture voice".split()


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
    return bad


# Words in a description, and what the packs call the same thing.
SAME = [(r"distort|overdriv|fuzz|dirty|high.gain|heavy", r"distort|/dist"), (r"\bclean\b", r"clean|jazz"), (r"muted|choked|chug|staccato|short", r"/stac|mute"),
        (r"acoustic", r"acoustic|emily"), (r"nylon|spanish|classical", r"spanish"), (r"pick(ed)?\b|plectrum", r"pick"), (r"upright|double bass", r"double bass|meatbass"),
        (r"\bbow(ed)?\b", r"arco|bowed"), (r"slap", r"slap"), (r"choir|voices", r"choir"), (r"electric piano|rhodes|wurli", r"rhodes|e-pianos"), (r"grand|piano", r"piano"),
        (r"brush", r"brush"), (r"808", r"808"), (r"rim|side.?stick", r"rim|stick"), (r"organ", r"organ"), (r"trumpet|brass|horn", r"brass")]
TUNED = ("bass", "guitar", "keys", "pads", "synth", "strings", "wind")


def match(s):
    """The three nearest free sounds for each instrument, by place among the others of its kind and by
    what is said about it. Instruments with notes are judged whole, and drums come from three packs."""
    with open(ROOT / "sounds/CATALOGUE.csv", newline="") as f:
        rows = [r for r in csv.DictReader(f) if r["half"] == "free" and r.get("bright")]
    for i in s["instruments"]:
        g = [r for r in rows if r["kind"] == i["kind"]]
        place = {}
        for k in ("bright", "rings", "rough"):
            for at, r in enumerate(sorted(g, key=lambda r: float(r[k]))):
                place.setdefault(r["path"], []).append(at / max(1, len(g) - 1))
        if i["kind"] in TUNED:
            sets = {}
            for path, v in place.items():
                sets.setdefault(path.rsplit("/", 1)[0] + "/", []).append(v)
            # Three notes aren't an instrument.
            place = {k: [sum(c) / len(v) for c in zip(*v)] for k, v in sets.items() if len(v) >= 8} or place
        want = [(i["sound"][k] - 1) / 4 for k in ("bright", "rings", "rough")]
        said = f"{i['name']} {i['describe']}".lower()
        words = [theirs for ours, theirs in SAME if re.search(ours, said)]
        off = lambda p: sum((a - b) ** 2 for a, b in zip(place[p], want)) - .25 * sum(bool(re.search(w, p.lower())) for w in words) + .5 * ("ghost" in p and "ghost" not in said)
        near, packs = [], set()
        for p in sorted(place, key=off):
            pack = p.split("/")[1]
            if pack not in packs:
                near.append(p)
                packs.add(pack)
        print(f"  {i['name']}: {'; '.join(near[:3]) or 'nothing of that kind yet'}")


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
        match(s)
sys.exit(bad)
