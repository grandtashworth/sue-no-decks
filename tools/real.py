#!/usr/bin/env python3
"""Real instruments, recorded note by note, with every strength they were played at.

  tools/real.py [NAME ...] [--raw FOLDER]            what it would make
  tools/real.py [NAME ...] [--raw FOLDER] --execute  makes it, and writes the catalogue again
  tools/real.py --get [--raw FOLDER]                 downloads the originals first (about 6 GB)

`tools/mix.py` keeps the louder half of a pack. That is enough for a beat, but somebody who plays with
feeling plays softly too, so here all of it stays. The originals are not changed. Every pack says who
made it and what may be done with it. A pack that was made before is left alone.
"""
import argparse, collections, json, pathlib, re, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import sounds as S

HOME = S.HOME
CC0 = "CC0 1.0"
KARO, VERS, FREE, META = "Karoryfer Samples (D. Smolken)", "Versilian Studios", "FreePats project", "Meta Open Sound"
GIT = "https://github.com/"
STUDIO = "atscglobal-ie/maistro-sounds"
# How many strengths of a drum are kept, and how many of the same. More than this nobody hears.
DEEP, SAME = 8, 4
NOTE = {"c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11}
DRUMS = [("kick", {35, 36}), ("snare", {38, 40}), ("clap", {39}), ("hat", {42, 44}), ("open-hat", {46}), ("tom", {41, 43, 45, 47, 48, 50}), ("crash", {49, 52, 55, 57}), ("ride", {51, 53, 59})]
WAY = {"sustain": "sustain", "sustain-nv": "susnv", "vibrato": "vibrato", "expressive": "expvib", "staccato": "staccato", "spiccato": "spiccato", "pizz": "pizz", "ghost": "ghost", "mute": "mute"}

# Pack: (where it comes from, folder in the big collection, kind, instrument, who made it)
BIG = {
    "Alto Saxophone": ("sfzinstruments/karoryfer.weresax", "sax-alto", "wind", "alto saxophone", KARO),
    "Baritone Saxophone": ("sfzinstruments/karoryfer.bear-sax", "sax-bari", "wind", "baritone saxophone", KARO),
    "Tenor Saxophone": ("sgossner/VCSL", "sax-tenor", "wind", "tenor saxophone", VERS),
    "Solo Cello": ("sfzinstruments/karoryfer-bigcat.cello", "cello", "strings", "solo cello", KARO + " and bigcat"),
    "Solo Violin": ("sgossner/VSCO-2-CE", "violin", "strings", "solo violin", VERS),
    "Violins": ("sgossner/VSCO-2-CE", "strings-violins", "strings", "violin section", VERS),
    "Violas": ("sgossner/VSCO-2-CE", "strings-violas", "strings", "viola section", VERS),
    "Cellos": ("sgossner/VSCO-2-CE", "strings-cellos", "strings", "cello section", VERS),
    "Contrabass": ("sgossner/VSCO-2-CE", "strings-basses", "strings", "contrabass", VERS),
    "Trumpet": ("sgossner/VSCO-2-CE", "trumpet", "wind", "trumpet", VERS),
    "Trombone": ("sgossner/VSCO-2-CE", "trombone", "wind", "trombone", VERS),
    "French Horn": ("sgossner/VSCO-2-CE", "horn", "wind", "horn", VERS),
    "Tuba": ("sgossner/VSCO-2-CE", "tuba", "wind", "tuba", VERS),
    "Flute": ("sgossner/VSCO-2-CE", "flute", "wind", "flute", VERS),
    "Clarinet": ("sgossner/VSCO-2-CE", "clarinet", "wind", "clarinet", VERS),
    "Oboe": ("sgossner/VSCO-2-CE", "oboe", "wind", "oboe", VERS),
    "Bassoon": ("sgossner/VSCO-2-CE", "bassoon", "wind", "bassoon", VERS),
    "Timpani": ("sgossner/VSCO-2-CE", "timpani", "keys", "timpani", VERS),
    "Harmonica": ("sgossner/VCSL", "harmonica", "organ", "harmonica", VERS),
    "Chromatic Harmonica": ("sgossner/VCSL", "harmonica-chromatic", "organ", "harmonica chromatic", VERS),
    "Concert Harp": ("sgossner/VCSL", "harp", "strings", "harp", VERS),
    "Vibraphone": ("sgossner/VCSL", "vibraphone", "keys", "vibraphone", VERS),
    "Xylophone": ("sgossner/VCSL", "xylophone", "keys", "xylophone", VERS),
    "Steel Drum": ("jlearman/jSteelDrum1", "steel-drum", "keys", "steel drum", "J. Learman"),
    "Accordion": ("freepats/button-accordion-HN", "accordion", "organ", "accordion", FREE),
    "Drawbar Organ (emulated)": ("freepats", "organ-drawbar", "organ", "drawbar organ", FREE),
    "Rock Organ (emulated)": ("freepats", "organ-rock", "organ", "rock organ", FREE),
    "Percussive Organ (emulated)": ("freepats", "organ-percussive", "organ", "percussive organ", FREE),
    "Upright Bass": ("sfzinstruments/karoryfer.sneakybass", "bass-upright", "bass", "upright", KARO),
    "Fingered Bass": ("sfzinstruments/karoryfer.black-and-blue-basses", "bass-finger", "bass", "fingered", KARO),
    "Picked Bass": ("sfzinstruments/karoryfer.black-and-blue-basses", "bass-pick", "bass", "picked", KARO),
    "Archtop Guitar": ("sfzinstruments/karoryfer.shinyguitar", "guitar-electric", "guitar", "archtop", KARO),
    "Archtop Guitar (by the microphone)": ("sfzinstruments/karoryfer.shinyguitar", "guitar-electric-mic", "guitar", "archtop air", KARO),
    "Electric Guitar (straight in)": ("freepats/electric-guitar-FSBS-direct", "guitar-di", "guitar", "direct", FREE),
    "Rock Kit": ("sfzinstruments/karoryfer.big-rusty-drums", "drums-rock", "", "rock", KARO),
    "Jazz Kit": ("sfzinstruments/virtuosity_drums", "drums-jazz", "", "jazz", VERS + " and " + KARO),
    "Garage Kit": ("sfzinstruments/karoryfer.unruly-drums", "drums-garage", "", "garage", KARO),
    "Vintage Kit": ("sfzinstruments/karoryfer.gogodze-phu-vol-ii", "drums-vintage", "", "vintage", KARO),
    "Hand Percussion": ("sfzinstruments/karoryfer.swirly-drums", "percussion", "", "hands", KARO),
}
# These are read from the names of their files.
OWN = {
    "Steel Guitar": ("facebookincubator/Meta-open-sound", "meta-steel-guitar", META, CC0),
    "Nylon Guitar": ("facebookincubator/Meta-open-sound", "meta-nylon-guitar", META, CC0),
    "Jazz Bass": ("facebookincubator/Meta-open-sound", "meta-electric-bass", META, CC0),
    "Studio Piano": ("facebookincubator/Meta-open-sound", "meta-piano", META, CC0),
    "Solo Saxophones": ("sfzinstruments/MTG.SoloSax", "MTG.SoloSax", "MTG, kinwie", "CC-BY 4.0"),
    "Bagpipe": ("freepats/bagpipe", "bagpipe", FREE, CC0),
    "Erhu": ("sfzinstruments/aliexpress-erhu", "aliexpress-erhu", KARO, CC0),
    "Hungarian Zither": ("sfzinstruments/hungarian_zither", "hungarian_zither", KARO, CC0),
    "Hang": ("freepats/hang-D-minor", "hang-D-minor", FREE, CC0),
    "Singer": ("sfzinstruments/legato_vocal_tutorial", "legato_vocal_tutorial", KARO, CC0),
    "War Tuba": ("sfzinstruments/karoryfer.war-tuba", "karoryfer.war-tuba", KARO, CC0),
    "Choir": ("thepok/epic-choir", "epic-choir", "thepok, from VocalSet by Wilkins, Seetharaman, Wahl and Pardo", "CC-BY 4.0"),
    "Body Percussion": ("sfzinstruments/body_percussion", "body_percussion", KARO, CC0),
    "Lyre": ("sfzinstruments/cithara-barbarica", "cithara-barbarica", KARO, CC0),
    "Squidpipes": ("sfzinstruments/karoryfer.squidpipes", "karoryfer.squidpipes", KARO, CC0),
}
OPEN = {"LowE": 40, "E": 40, "A": 45, "D": 50, "G": 55, "B": 59, "HighE": 64}


def key(name):
    """A4 is 69. `s` and # are half a note up, and so is b half a note down, but only after a note."""
    m = re.fullmatch(r"([a-g])(#|s|b)?(-?\d)", name.lower())
    return m and 12 * (int(m[3]) + 1) + NOTE[m[1]] + {"#": 1, "s": 1, "b": -1, None: 0}[m[2]]


def spread(all_, n):
    """At most so many of them, from the first to the last."""
    all_ = sorted(all_)
    return all_ if len(all_) <= n else [all_[round(i * (len(all_) - 1) / (n - 1))] for i in range(n)]


def big(raw, folder, kind, name):
    """What the big collection's own list says: which key, how hard, which of the same."""
    base = raw / "maistro" / "v2" / folder
    m = json.loads((base / "manifest.json").read_text())
    by = collections.defaultdict(lambda: collections.defaultdict(dict))
    for r in m["regions"]:
        way = r.get("articulation")
        if r["trigger"] != "attack" or way in ("brush", "brush-20", "brush-14", "bridge", "choke"):
            continue
        at = r["keycenter"]
        if at is None:
            if r["lokey"] != r["hikey"] or r["lokey"] < 27:
                continue
            at = r["lokey"]
        by[way, at][r["lovel"], r["hivel"]].setdefault(r["file"], r)
    out = []
    for (way, at), vel in by.items():
        drum = not kind
        if drum:
            k = next((k for k, s in DRUMS if at in s), "percussion")
            where = f"{k}/{name}"
        else:
            style = WAY.get(way, way)
            where = f"{kind}/{name}" + (f" {style}" if style and style != "single" else " sustain" if folder in ("sax-alto",) else "")
        # The same recording can serve several strengths, and is needed once.
        seen, layers = set(), []
        for v in sorted(vel):
            few = [r for f, r in sorted(vel[v].items()) if f not in seen]
            seen |= {r["file"] for r in few}
            if few:
                layers.append(few)
        many = spread(range(len(layers)), DEEP)
        single = drum and len(layers) > 12 and all(len(l) == 1 for l in layers)
        if single:
            # Recorded as one long row from soft to hard: neighbours are the same strength.
            n = max(1, len(layers) // DEEP)
            layers = [sum(layers[i:i + n], []) for i in range(0, len(layers), n)]
            many = range(len(layers))
        for v, i in enumerate(many, 1):
            for r, x in enumerate(layers[i][:SAME], 1):
                out.append((base / x["file"], where, at, v, r, x.get("tuneCents") or 0))
    return out


def own(raw, folder):
    base = raw / folder
    out = []
    files = sorted(f for f in S.files(base) if f.suffix.lower() in S.AUDIO)
    if folder in ("meta-steel-guitar", "meta-nylon-guitar", "meta-electric-bass"):
        by = collections.defaultdict(list)
        for f in files:
            m = re.search(r"_String(\w+?)_(\w+?)_([A-G]s?\d)_\d+$", f.stem)
            if not m:
                continue
            at, bass = key(m[3]), folder.endswith("bass")
            string = {"E": 28, "A": 33, "D": 38, "G": 43}.get(m[1]) if bass else OPEN.get(m[1])
            if string is None:
                sys.exit(f"{f.name}: which string is that?")
            v = 1 if bass else int(re.search(r"\d+", m[2])[0])
            by[m[2].lower() if bass else "", at, v].append((at - string if at >= string else 99, f))
        what = {"meta-steel-guitar": "guitar/steel acoustic", "meta-nylon-guitar": "guitar/nylon spanish", "meta-electric-bass": "bass/jazz bass"}[folder]
        for (way, at, v), l in by.items():
            # The same note is on several strings. A hand mostly stays low on the neck.
            low = min(x[0] for x in l)
            for r, (_, f) in enumerate(sorted(x for x in l if x[0] <= max(low, 5))[:2], 1):
                out.append((f, f"{what}{' ' + way if way else ''}", at, v, r, 0))
    elif folder == "meta-piano":
        for f in files:
            m = re.search(r"_Vel(\d+)_([A-G]s?\d)_", f.stem)
            out += [(f, "keys/studio piano", key(m[2]), int(m[1]), 1, 0)] if m else []
    elif folder == "MTG.SoloSax":
        who = {"sop": "soprano", "alt": "alto", "ten": "tenor", "bar": "baritone"}
        for d in sorted((base / "MTG Solo Saxophones" / "Data").glob("*_rr1.txt")):
            m = re.match(r"(\w+)_([pmf])_rr1", d.stem)
            text = d.read_text(errors="replace")
            for line in text.split("<region>")[1:]:
                said = dict(re.findall(r"(\w+)=(\S+)", line))
                src = next((x for x in files if x.stem == said["sample"].split(".")[0]), None)
                if src and "key" in said:
                    out.append((src, f"wind/{who[m[1]]} saxophone sustain", int(said["key"]), "pmf".index(m[2]) + 1, 1, int(said.get("tune", 0))))
    elif folder == "bagpipe":
        for f in files:
            m = re.fullmatch(r"([A-G]#?\d)_3(\d)", f.stem)
            out += [(f, "wind/bagpipe", key(m[1]), 1, int(m[2]), 0)] if m and f.parent.name == "samples" else []
    elif folder == "aliexpress-erhu":
        for f in files:
            m = re.fullmatch(r"erhu_([a-g]b?\d)_(sus|stac)_rr(\d)", f.stem)
            out += [(f, f"strings/erhu {m[2]}", key(m[1]), 1, int(m[3]), 0)] if m else []
    elif folder == "hungarian_zither":
        keys = {}
        for p in (base / "Programs" / "mappings").glob("*.sfz"):
            keys.update(re.findall(r"sample=\S*/(\S+?)\.flac\s[^<]*?pitch_keycenter=(\d+)", p.read_text()))
        for f in files:
            m = re.search(r"_([a-g]b?\d)_(mel|down)_rr(\d)$", f.stem)
            out += [(f, "guitar/zither " + ("melody" if m[2] == "mel" else "strum"), int(keys.get(f.stem, key(m[1]))), 1, int(m[3]), 0)] if m else []
    elif folder == "hang-D-minor":
        for f in files:
            m = re.fullmatch(r"([A-G][#b]?\d)_(\d+)", f.stem)
            out += [(f, "keys/hang", key(m[1]), 1, int(m[2]), 0)] if m else []
    elif folder == "legato_vocal_tutorial":
        for f in files:
            m = re.fullmatch(r"vowel_a_([a-g]b?\d)(_short_rr(\d))?", f.stem)
            out += [(f, "voices/singer " + ("staccato" if m[2] else "sustain"), key(m[1]), 1, int(m[3] or 1), 0)] if m else []
    elif folder == "karoryfer.war-tuba":
        for f in files:
            m = re.fullmatch(r"([a-g]b?\d)_(s|ss)_vl(\d)_rr(\d)_cnd", f.stem)
            out += [(f, "wind/war tuba " + ("sustain" if m[2] == "s" else "staccato"), key(m[1]), int(m[3]), int(m[4]), 0)] if m else []
    elif folder == "epic-choir":
        # Women are sopranos above and altos below, men are tenors and basses.
        for f in files:
            m = re.fullmatch(r"([SATB])_(\w\w)_(p|mf|f)_([A-G]s?\d)", f.stem)
            if m and (m[1] in "ST") == (key(m[4]) > (65 if m[1] in "SA" else 52)):
                out.append((f, f"voices/choir {'women' if m[1] in 'SA' else 'men'} {m[2]}", key(m[4]), ["p", "mf", "f"].index(m[3]) + 1, 1, 0))
    elif folder == "body_percussion":
        nth = {}
        for f in files:
            m = re.fullmatch(r"(.+?)(?:_vl(\d+))?_rr(\d+)", f.stem)
            if m:
                out.append((f, "percussion/body", 36 + nth.setdefault(m[1], len(nth)), int(m[2] or 1), int(m[3]), 0))
    elif folder in ("cithara-barbarica", "karoryfer.squidpipes"):
        what = "guitar/lyre" if folder.startswith("c") else "wind/squidpipes"
        for f in files:
            m = re.fullmatch(r"(?:cithara_)?([a-g]b?\d)_([a-z_]+?)(?:_rr(\d))?", f.stem)
            out += [(f, f"{what} {m[2].replace('_', ' ')}", key(m[1]), 1, int(m[3] or 1), 0)] if m else []
    # Named by their makers an octave or two from where they sound. Measured, not guessed.
    off = {"aliexpress-erhu": -12, "legato_vocal_tutorial": -12, "hungarian_zither": 24, "karoryfer.war-tuba": 12, "karoryfer.squidpipes": -12}.get(folder, 0)
    return [(f, what, at + off, *rest) for f, what, at, *rest in out]


def make(job):
    src, dst, cents = job
    dst.parent.mkdir(parents=True, exist_ok=True)
    tune = f"aresample=48000,asetrate={48000 * 2 ** (cents / 1200):.2f},aresample=48000" if abs(cents) > 3 else "aresample=48000"
    # Silence at the end is only weight. What rings on softly stays.
    cut = "areverse,silenceremove=start_periods=1:start_threshold=-78dB,areverse"
    r = subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-i", src, "-map", "0:a", "-t", "14", "-af", f"{tune},{cut}", "-ar", "48000", "-sample_fmt", "s32", "-bits_per_raw_sample", "24", dst], capture_output=True, text=True)
    return None if r.returncode == 0 and dst.stat().st_size > 2000 else f"{dst.name}: {r.stderr.strip()[-120:]}"


def pack(name, items, info, go, half="free"):
    to = HOME / half / name
    if to.exists():
        return f"{name}: made already"
    if not items:
        return f"{name}: nothing found. Is it downloaded?"
    n = collections.Counter(w for _, w, *_ in items)
    say = f"{name}: " + ", ".join(f"{c} {w}" for w, c in n.items() if w) + (f" ({len(items)} recordings)" if len(n) > 1 else "")
    if not go:
        return say
    part = to.with_name("." + name)
    shutil.rmtree(part, ignore_errors=True)
    jobs = {}
    for src, where, at, v, r, cents in items:
        jobs.setdefault(part / where / f"{at:03}_v{v}_r{r}.flac", (src, cents))
    with ThreadPoolExecutor(5) as pool:
        bad = [b for b in pool.map(make, [(s, d, c) for d, (s, c) in jobs.items()]) if b]
    (part / "PACK.json").write_text(json.dumps({"name": name, **info, "made": "sorted by tools/real.py"}, indent=2, ensure_ascii=False) + "\n")
    part.rename(to)
    return say + (f". {len(bad)} FAILED, first: {bad[0]}" if bad else "")


def get(raw):
    raw.mkdir(parents=True, exist_ok=True)
    run = lambda *a, **k: subprocess.run(a, check=True, **k)
    if not (raw / "maistro").exists():
        run("git", "clone", "-q", "--depth", "1", "--filter=blob:none", "--sparse", GIT + STUDIO, raw / "maistro")
        run("git", "-C", raw / "maistro", "sparse-checkout", "set", "--no-cone", "/v2/*")
    for repo, folder, *_ in OWN.values():
        if (raw / folder).exists():
            continue
        if folder.startswith("meta-"):
            v = "1.0.0" if folder.endswith("bass") else "1.0.1"
            z = raw / f"{folder}.zip"
            run("curl", "-fsSL", "-A", "sound-fetch", "-o", z, f"{GIT}{repo}/releases/download/{folder}-v{v}/meta-open-sound-{folder}-wav.zip")
            shutil.unpack_archive(z, raw / folder)
            z.unlink()
        else:
            run("git", "clone", "-q", "--depth", "1", GIT + repo, raw / folder)


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("names", nargs="*")
    a.add_argument("--raw", type=pathlib.Path, default=HOME / "raw" / "real")
    a.add_argument("--get", action="store_true")
    a.add_argument("--execute", action="store_true")
    a = a.parse_args()
    if a.get:
        get(a.raw)
    told = []
    for name, (page, folder, kind, inst, who) in BIG.items():
        info = {"licence": CC0, "credit": who, "from": GIT + page}
        told.append({"name": name, **info})
        if not a.names or name in a.names:
            print(pack(name, big(a.raw, folder, kind, inst), info, a.execute), flush=True)
    for name, (page, folder, who, licence) in OWN.items():
        info = {"licence": licence, "credit": who, "from": GIT + page}
        told.append({"name": name, **info})
        if not a.names or name in a.names:
            print(pack(name, own(a.raw, folder), info, a.execute), flush=True)
    if a.execute:
        (HOME / "real.json").write_text(json.dumps(told, indent=1, ensure_ascii=False) + "\n")
        S.catalogue()
    else:
        print("Nothing was made. Add --execute to do it")


if __name__ == "__main__":
    main()
