#!/usr/bin/env python3
"""What real people played, for THE BAND: every note with the moment it falls and how hard it was.

  tools/performances.py --execute

Reads two collections that were opened below --from and writes sounds/band/players.json:
  guitarset  six guitarists, each the chords and a solo over the same thirty tunes (Xi, Bittner, Pauwels, Ye and
             Bello, ISMIR 2018; CC BY 4.0)
  groove     drummers on an electronic kit, to a click (Gillick, Roberts, Engel, Eck and Bamman, 2019; CC BY 4.0)
Only the notes are taken, no sound. The file isn't in the repository: name the makers where it goes along."""
import argparse, csv, json, math, re, struct, sys, wave
from array import array
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
NOTES = {n: i for i, n in enumerate(["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"])} | {"C#": 1, "D#": 3, "F#": 6, "G#": 8, "A#": 10}
# An electronic kit has numbers of its own for the edge of a hat or the rim of a drum.
KIT = {22: 42, 26: 46, 58: 43, 40: 38, 47: 45, 50: 48, 55: 49, 52: 49, 57: 49, 59: 51}


def loudness(wav, times):
    """How strong the sound is just after each moment, in dB."""
    with wave.open(str(wav)) as w:
        rate, ch = w.getframerate(), w.getnchannels()
        a = array("h", w.readframes(w.getnframes()))
    if sys.byteorder == "big":
        a.byteswap()
    out = []
    for t in times:
        s = a[int(t * rate) * ch:int((t + 0.07) * rate) * ch:3]
        out.append(20 * math.log10(max((abs(x) for x in s), default=1) + 1))
    return out


def take(f):
    f = Path(f)
    who, tune, what = re.match(r"(\d+)_(.+)_(comp|solo)", f.stem).groups()
    kind, bpm, key = tune.split("-")
    j = json.loads(f.read_text())
    beat = 60 / float(bpm)
    notes = sorted((n["time"], n["duration"], round(n["value"])) for a in j["annotations"] if a["namespace"] == "note_midi" for n in a["data"])
    db = loudness(f.with_name(f.stem + "_mic.wav"), [n[0] for n in notes])
    mid = sorted(db)[len(db) // 2] if db else 0
    # From a touch to all there is, the usual stroke in the middle.
    out = [[round(t / beat, 3), round(d / beat, 3), p, round(min(1, max(0.2, 0.62 + (v - mid) / 40)), 2)] for (t, d, p), v in zip(notes, db)]
    chords = next(a["data"] for a in j["annotations"] if a["namespace"] == "chord")
    song = [[round(c["time"] / beat, 2), NOTES[c["value"].split(":")[0]], c["value"].split(":")[1]] for c in chords if ":" in c["value"]]
    return {"tune": tune, "kind": re.sub(r"\d", "", kind), "n": int(re.search(r"\d", kind)[0]), "bpm": int(bpm), "key": NOTES[key], "long": round(j["file_metadata"]["duration"] / beat),
            "chords": song, "who": int(who), "what": what, "notes": out}


def drums(root):
    out = []
    for r in csv.DictReader(open(root / "info.csv")):
        if r["beat_type"] != "beat" or r["time_signature"] != "4-4" or float(r["duration"]) * float(r["bpm"]) / 240 < 8:
            continue
        b = (root / r["midi_filename"]).read_bytes()
        div = struct.unpack(">H", b[12:14])[0]
        notes, i = [], 14
        while i < len(b):
            n = struct.unpack(">I", b[i + 4:i + 8])[0]
            p, end, t, run = i + 8, i + 8 + n, 0, 0

            def number(p):
                v = 0
                while True:
                    v = v << 7 | b[p] & 127
                    p += 1
                    if b[p - 1] < 128:
                        return v, p
            while p < end:
                d, p = number(p)
                t += d
                if b[p] >= 128:
                    run = b[p]
                    p += 1
                if run == 255:
                    n, p = number(p + 1)
                    p += n
                elif run in (240, 247):
                    n, p = number(p)
                    p += n
                elif run >> 4 in (12, 13):
                    p += 1
                else:
                    if run >> 4 == 9 and b[p + 1]:
                        notes.append([round(t / div, 3), KIT.get(b[p], b[p]), round(b[p + 1] / 127, 2)])
                    p += 2
            i = end
        notes = [n for n in notes if n[1] != 44 or n[2] > 0.3]
        # Whole groups of four bars, and no more than anybody needs.
        bars = min(48, int((notes[-1][0] + 0.5) // 16 * 4)) if notes else 0
        if bars >= 8:
            out.append({"style": r["style"].split("/")[0], "sort": r["style"].partition("/")[2], "bpm": int(r["bpm"]), "who": r["drummer"], "bars": bars, "notes": [n for n in notes if n[0] < bars * 4 - 0.1]})
    return out


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--from", dest="src", type=Path, required=True, help="the folder with guitarset/ and groove/ in it")
    a.add_argument("--execute", action="store_true", help="write the file; without it only say what would be in it")
    a = a.parse_args()
    files = sorted(map(str, (a.src / "guitarset/open").glob("*.jams")))
    with ProcessPoolExecutor(4) as pool:
        takes = list(pool.map(take, files, chunksize=8))
    tunes = {}
    for t in takes:
        x = tunes.setdefault(t["tune"], {k: t[k] for k in ("tune", "kind", "n", "bpm", "key", "long", "chords")} | {"comp": [], "solo": []})
        x[t["what"]].append(t["notes"])
    beats = drums(a.src / "groove/open/groove")
    text = json.dumps({"by": ["GuitarSet: Xi, Bittner, Pauwels, Ye and Bello (CC BY 4.0)", "Groove MIDI Dataset: Gillick, Roberts, Engel, Eck and Bamman, Google (CC BY 4.0)"], "tunes": list(tunes.values()), "drums": beats}, separators=(",", ":"))
    print(f"{len(tunes)} tunes, {len(takes)} takes with {sum(len(t['notes']) for t in takes)} notes, {len(beats)} drummers' takes with {sum(len(d['notes']) for d in beats)} strokes, {len(text) / 1e6:.1f} MB")
    print(sorted({c[2] for t in tunes.values() for c in t["chords"]}))
    for t in tunes.values():
        print(t["tune"], t["long"], len(t["chords"]), [len(x) for x in t["comp"]], [len(x) for x in t["solo"]])
    if a.execute:
        to = HERE / "sounds/band/players.json"
        to.parent.mkdir(exist_ok=True)
        to.write_text(text)
        print("written:", to)


if __name__ == "__main__":
    main()
