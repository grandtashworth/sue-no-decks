#!/usr/bin/env python3
"""Make sounds the desk can play out of the originals in sounds/raw.

  tools/mix.py [NAME ...]        what it would make
  tools/mix.py [NAME ...] --execute

A big drum kit has every hit once for each microphone, and a hundred hits of each drum. This puts the
close and the overhead microphones together, and keeps the louder half of the layers, two of each.
The originals stay as they are. A pack that was made before is left alone: remove its folder in
sounds/free to make it again.
"""
import collections, json, pathlib, re, shutil, subprocess, sys, tarfile, tempfile, zipfile
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import sounds as S

HOME = S.HOME
LOUD = {"pp": 1, "p": 2, "mp": 3, "mf": 4, "f": 5, "ff": 6, "fff": 7}
# How much of each microphone, where there is more than one. Not named here: not used.
MICS = {"": 1, "kick": 1, "in": 1, "top": 1, "cl": 1, "beater": 1, "front": 1, "snare": 1, "out": .5, "btm": .4, "reso": .5, "rear": .5, "oh": .6, "ohl": .6, "ohr": .6}


def num(p, w):
    m = re.search(rf"_{w}(\d+)", p)
    return int(m[1]) if m else 1


def first(text, rules):
    return next((k for pat, k in rules if re.search(pat, text)), None)


def karo(p, rules, mic=""):
    """A Karoryfer kit: vl3 is how hard, rr2 which of the same."""
    k = first(p, rules)
    name = re.sub(r"_(vl|rr)\d+|_(beater|reso|front|rear|top|btm)$", "", pathlib.PurePath(p).stem)
    return k and (k, name, num(p, "vl"), num(p, "rr"), mic)


def rusty(p):
    m = re.match(r"Samples/(\w+)/(\w+)/(\w+)/", p)
    if not m or re.search(r"choke|release|return|phit|stir|flutter|preturn", m[2]):
        return None
    k = first(m[1] + "/" + m[2], [(r"^kick\w*/kick", "kick"), (r"^kick", "percussion"), (r"^snare\w*/t?sidestick", "percussion"), (r"^snare", "snare"), (r"^tom", "tom"),
                                  (r"^hihat\w*/(open|ho|qo)", "open-hat"), (r"^hihat", "hat"), (r"^ride", "ride"), (r"^(crash|china|stack)", "crash")])
    return k and (k, f"{m[1]}_{m[2]}", num(p, "vl"), num(p, "rr"), m[3])


def swirly(p):
    if re.search(r"wet|mech|stir|flutter|release", p):
        return None
    m = re.search(r"_(beater|reso|front|rear|top|btm)\.", p)
    return karo(p, [(r"marching_kick|kick_buzz|cajon_kick", "kick"), (r"snare", "snare"), (r"hat_(open|half|quarter|sizz)", "open-hat"), (r"hat_", "hat"), (r"ride", "ride"),
                    (r"crash|china|splash", "crash"), (r"tom_", "tom"), (r"bongo|cowbell|darbouka|djembe", "percussion")], m[1] if m else "")


def unruly(p):
    m = re.match(r"Samples/\w+/(\w+)/rr\d+/", p)
    if not m or re.search(r"/ns/|choke|return|flutter|stir", p):
        return None
    k = first(p, [(r"kick_(clean|dirt)", "kick"), (r"kick_", "percussion"), (r"_tom_", "tom"), (r"sstick", "percussion"), (r"/s\d+/", "snare"), (r"hh_(open|half|loose|quarter)", "open-hat"),
                  (r"hh_", "hat"), (r"ride_", "ride"), (r"cr_", "crash")])
    return k and (k, re.sub(r"_(vl|rr)\d+", "", pathlib.PurePath(p).stem), num(p, "vl"), num(p, "rr"), m[1])


def franken(p):
    m = re.match(r"Samples/(\w+)/(top|btm|oh)/(\w\w)_", p)
    if m and m[3] in ("sn", "ss", "sb", "sr", "sm"):
        return "percussion" if m[3] == "ss" else "snare", f"{m[1]}_{m[3]}", num(p, "vl"), num(p, "rr"), m[2]
    return ("clap", "clap_stack", 1, num(p, "rr"), "") if "clap" in p else None


def virtuosity(p):
    m = re.match(r"Samples/(\w+)/(\w+)/\1_\2_(\w+?)(?:_vl\d+)?(?:_rr\d+)?\.", p)
    if m:
        mic = {"oh": "oh", "kickmic": "kick" if m[2] == "kick" else None, "snaremic": "snare" if m[2].startswith("snare") else None}.get(m[1])
        if not mic or m[3] in ("roll", "buzz", "flam"):
            return None
        k = first(m[2] + "_" + m[3], [(r"crossstick", "percussion"), (r"^kick", "kick"), (r"^snare", "snare"), (r"tom", "tom"), (r"hh_(open|half|splash)", "open-hat"), (r"^hh", "hat"),
                                      (r"ride_crash|^crash", "crash"), (r"ride", "ride")])
        return k and (k, f"{m[2]}_{m[3]}", num(p, "vl"), num(p, "rr"), mic)
    m = re.match(r"Samples/perc/oh/\w+/(.+)_Overhead\.", p)
    return m and ("percussion", re.sub(r"_(v|rr)\d+", "", m[1]), num(p, "v"), num(p, "rr"), "")


def drskit(p):
    m = re.search(r"/(\d+)-(\w+)-(\w+)\.flac$", p)
    if not m or re.search(r"rest|circle", m[2]):
        return None
    k = first(m[2], [(r"^Kdrum", "kick"), (r"^Snare", "snare"), (r"^Tom", "tom"), (r"open", "open-hat"), (r"^Hihat", "hat"), (r"^Ride", "ride"), (r"^Crash", "crash")])
    near = {"kick": "Kdrum_front", "snare": "Snare_top", "tom": m[2][:4], "hat": "Hihat", "open-hat": "Hihat", "ride": "Ride"}.get(k)
    mic = {"OHL": "ohl", "OHR": "ohr", near: "cl", "Snare_bottom": "btm" if k == "snare" else None}.get(m[3])
    return mic and (k, m[2], int(m[1]), 1, mic)


def muldjord(p):
    m = re.search(r"samples/(\w+)/(\d+)-", p)
    if not m or "Rest" in m[1]:
        return None
    k = first(m[1], [(r"^Kdrum", "kick"), (r"^Snare", "snare"), (r"^Tom", "tom"), (r"Open", "open-hat"), (r"^Hihat", "hat"), (r"^Ride", "ride"), (r"^(Crash|China)", "crash")])
    return k and (k, m[1], int(m[2]), 1, "")


def phat(p):
    if re.search(r"_down\.|mech|clutch", p):
        return None
    return karo(p, [(r"/(open|loose|sizz|splash)", "open-hat"), (r".", "hat")])


def phu(p):
    m = re.match(r"Samples/(\w+)_mic/(\w+?)_vl", p)
    names = {"ks": "kick", "sc": "snare", "se": "snare", "ss": "percussion", "th": "tom", "tm": "tom", "tl": "tom", "hc": "hat", "ht": "hat", "hf": "hat", "hh": "open-hat", "hl": "open-hat", "ho": "open-hat"}
    k = m and names.get(m[2])
    if not k:
        return None
    mic = {"oh": "oh", "kick": "kick" if k == "kick" else None, "snare": "snare" if k == "snare" else None, "side": "front" if "hat" in k else None}.get(m[1])
    return mic and (k, m[2], num(p, "vl"), num(p, "rr"), mic)


def bass(p):
    """A bass: every note by its name, so the desk can play a tune on it."""
    if re.search(r"release|_rel_|noise|scrape|perc\d|extra|looped|kicks|/fake|_btb|harm", p, re.I):
        return None
    stem = pathlib.PurePath(p).stem
    m = re.search(r"(?:^|_)([a-g])([b#]?)_?(-?\d)(?=_|$)", stem, re.I)
    if not m:
        return None
    how = re.search(r"(?:^|_)(fff|ff|mf|mp|pp|f|p)(?=_|$)", stem)
    v = LOUD[how[1]] if how else num(stem, "vl")
    n = re.search(r"_rr(\d+)|_(\d+)(?=_|$)", stem[m.end():])
    style = re.search(r"arco|mute|ghost|staccato|pizz|finger|pluck|pick|slap|linguine|fetuccine|tagliatelle|spaghetti|darkblack|babyblue", p.split("/", 1)[-1] + stem, re.I)
    how_ = style[0].lower() if style else "notes"
    if "ghost" in p:
        how_ += "-ghost" if how_ != "ghost" else ""
    return "bass", f"{how_}/{m[1].lower()}{m[2].lower()}{m[3]}", v, int(n[1] or n[2]) if n else 1, ""


def tuned(kind, skip="", style=""):
    """Any other instrument that has a recording for each note."""
    def rule(p):
        if re.search(r"release|/rel/|_rel_|noise|perc_|single_cycle|_soft_|/small/|hammer|" + (skip or "release"), p, re.I):
            return None
        stem = re.sub(r"[ -]+", "_", pathlib.PurePath(p).stem)
        stem = re.sub(r"_(main|mid|sum|far|close|room|mainspirit|var\d|\d+_100|k\d+)(?=_|$)", "", stem, flags=re.I)
        stem = re.sub(r"_(fff|ff|mf|mp|pp|f|p)(\d)$", r"_\1_\2", stem)
        if stem.isdigit() and 12 <= int(stem) <= 120:  # named by its number in MIDI
            stem = "c c# d d# e f f# g g# a a# b".split()[int(stem) % 12] + str(int(stem) // 12 - 1)
        if re.search(r"\dR$", stem):  # left and right in files of their own: one is enough
            return None
        stem = re.sub(r"(?<=\d)L$", "", stem)
        stem = re.sub(r"(?<=\d)v([LH])$", lambda h: "_p" if h[1] == "L" else "_f", stem)
        m = re.search(r"(?:^|_|(?<=[a-z]))([A-Ga-g])([b#]?)(-?\d)(?=_|$|v\d)", stem)
        if not m:
            return None
        how = re.search(r"(?:^|_)(fff|ff|mf|mp|pp|f|p)(?=_|$)", stem)
        vel = re.search(r"v(?:l)?(\d+)", stem[m.end() - 1:])
        n = re.search(r"_(?:rr)?(\d+)$", stem[m.end():])
        kinds = re.search(style, p) if style else None
        return kind, f"{kinds[0].lower().strip('/') if kinds else 'notes'}/{m[1].lower()}{m[2]}{m[3]}", LOUD[how[1]] if how else int(vel[1]) if vel else 1, int(n[1]) if n else 1, ""
    return rule


def yr(p):
    """Its notes have no octave: they run up from the low E."""
    m = re.match(r"samples/(finger|pick)/([A-G]#?)(2?)\.", p)
    return m and ("bass", f"{m[1]}/{m[2].lower()}{1 if m[2][0] in 'EFGAB' and not m[3] else 2}", 1, 1, "")


def slap(p):
    """The thumb, the thumb stopped at once, and the finger that pulls the string: an octave higher, as it is played."""
    m = re.match(r"([A-Ga-g]b?)(pop)?_(long|short)\.flac$", p)
    if not m or m[2] and m[3] == "short":
        return None
    n = m[1].lower()
    return "bass", f"{'pop' if m[2] else 'stac' if m[3] == 'short' else 'slap'}/{n}{(1 if n in ('a', 'bb', 'b') else 2) + bool(m[2])}", 1, 1, ""


# Recordings that are out of tune by themselves, measured: how many cents too high.
CENTS = {"A_long.flac": -18, "A_short.flac": -24, "B_long.flac": -6, "B_short.flac": -8, "Bb_long.flac": -7, "Bb_short.flac": -9, "C_long.flac": 7, "D_short.flac": 13,
         "apop_long.flac": 29, "bbpop_long.flac": 12, "bpop_long.flac": 26, "cpop_long.flac": 14, "dpop_long.flac": 15, "ebpop_long.flac": 20}


NOTES = {"c": 0, "c#": 1, "db": 1, "d": 2, "d#": 3, "eb": 3, "e": 4, "f": 5, "f#": 6, "gb": 6, "g": 7, "g#": 8, "ab": 8, "a": 9, "a#": 10, "bb": 10, "b": 11}


def key(name):
    """a1 is 33, counting as MIDI does."""
    m = re.fullmatch(r"([a-g][b#]?)(-?\d)", name.rsplit("/", 1)[-1])
    return m and NOTES[m[1]] + 12 * (int(m[2]) + 1)


def pitch(path):
    """What note a recording really is, or None. By how well the sound fits on itself a moment later."""
    import numpy as np
    r = subprocess.run(["ffmpeg", "-v", "error", "-ss", "0.12", "-i", str(path), "-t", "0.5", "-ac", "1", "-ar", "24000", "-f", "f32le", "-"], capture_output=True)
    x = np.frombuffer(r.stdout, np.float32)
    if len(x) < 6000 or np.abs(x).max() < 1e-3:
        return None
    n = 3600
    lags = np.arange(24000 // 3000, 24000 // 24)
    d = np.array([np.mean((x[:n] - x[k:k + n]) ** 2) for k in lags])
    d = d * np.arange(1, len(d) + 1) / np.maximum(np.cumsum(d), 1e-12)
    low = np.where(d < max(0.15, d.min() * 1.2))[0]
    if not len(low) or d.min() > 0.4:
        return None
    i = low[0]
    while i + 1 < len(d) and d[i + 1] < d[i]:
        i += 1
    return 69 + 12 * np.log2(24000 / lags[i] / 440)


def tune(items):
    """Libraries don't agree on what octave a note is in. The recordings settle it: the shift for each
    way of playing, and how many of the notes that were measured agree with it."""
    by = collections.defaultdict(list)
    for i in items:
        if i[0] in TUNED and "/" in i[1] and key(i[1]) is not None:
            by[i[0], i[1].rsplit("/", 1)[0]].append(i)
    out = {}
    for style, l in by.items():
        loud = sorted(l, key=lambda i: (key(i[1]), -i[2]))
        some = loud[:: max(1, len(loud) // 24)]
        with ThreadPoolExecutor(3) as pool:
            off = [g - key(i[1]) for i, g in zip(some, pool.map(lambda i: pitch(i[5]), some)) if g is not None]
        if off:
            best, n = collections.Counter(round(o / 12) * 12 for o in off if abs(o - round(o / 12) * 12) < 1.2).most_common(1)[0] if any(abs(o - round(o / 12) * 12) < 1.2 for o in off) else (0, 0)
            out[style] = (best, n, len(off))
    return out


def cosmo(p):
    m = re.match(r"Samples/(\w+?)_([a-g]b?\d)\.wav", p)
    return m and ("bass" if m[1].startswith("bass") else "synth", f"{m[1]}/{m[2]}", 1, 1, "")


def other(p):
    # Machines whose sounds were recordings that belong to their makers.
    if re.search(r"/(DR5|RX5)/|^(DR5|RX5)/|TR8/.*_(7\d7_|909_.*(Hat|Cymbal))|CasioSA|PSS-470|__MACOSX|/\._", p):
        return None
    k = S.kind(re.sub(r"^samples/", "", p, flags=re.I))
    return k, re.sub(r"^samples/", "", str(pathlib.PurePath(p).with_suffix("")), flags=re.I), 1, 1, ""


# The orchestra: where an instrument is kept, what kind it is, what to call it, and the ways of playing it.
STAGE = [(r"Pipe Organ/|Keys/Organ/", "organ", "pipe organ", r"loud pedal|quiet pedal|loud|quiet"), (r"Renaissance Organ", "organ", "renaissance organ", r"4'|8'|full"),
         (r"Harmonica", "organ", "harmonica", r"special20-c|special20-f|super64"), (r"Trumpet/", "wind", "trumpet", r"/stac|susvib|harmonm|straightm|/sus"),
         (r"F Horn", "wind", "horn", r"/stac|mute|/sus"), (r"OldTrombone", "wind", "old trombone", r"short|sustain|vibrato|buzz"), (r"Tenor Trombone", "wind", "trombone", r"/stac|/sus|/vib"),
         (r"Tuba/", "wind", "tuba", r"/stac|/sus"), (r"Tenor Saxophone|Saxello", "wind", "", r"tenor saxophone/(non-vibrato|staccato|vibrato)|saxello/(non-vibrato|staccato|vibrato)"),
         (r"Bassoon|Clarinet|Oboe|Piccolo|Flute", "wind", "", r"(bassoon|clarinet|oboe|piccolo|flute)/\w+"), (r"Recorder", "wind", "", r"(alto|bass|soprano|tenor) recorder/\w+"),
         (r"Ocarina", "wind", "ocarina", r"small|typical"), (r"Contrabass/", "bass", "contrabass", r"pizz|spic|susnv|susvib"),
         (r"^Strings/(Cello|Viola|Violin|Solo Violin)", "strings", "", r"(cello section|viola section|violin section|solo violin)/[\w ]+"),
         (r"Harp/|Folk Harp|KSHarp|^Strings/Harp", "strings", "harp", r"folk|concert"), (r"Dan Tranh|Psaltery|Strumstick", "guitar", "", r"dan tranh|psaltery|strumstick"),
         (r"Harpsichord", "keys", "", r"harpsichord, \w+"), (r"Kawai/|Steinway", "keys", "", r"kawai|steinway b"), (r"Knight|Yamaha", "keys", "", r"knight|yamaha"), (r"Upright Nr1", "keys", "upright", ""),
         (r"TX81Z", "synth", "", r"clavisynth|fm piano|piano 1"), (r"Glockenspiel|Percussion/Glock", "keys", "", r"tubular glockenspiel|glock"), (r"Marimba|Xylo|Vibraphone|Balafon|Kalimba|Mbira|Nyunga", "keys", "", r"marimba|xylo|vibraphone|balafon|kalimba|mbira|nyunga"),
         (r"Tubular Bells|Hand Chimes|Wine Glasses", "keys", "", r"tubular bells \d|hand chimes|wine glasses")]


def orchestra(p):
    if re.search(r"legacy/|- legacy|/rel/|releases|miscellania|/temp/|blower|/trem/|phrase|NoSus/", p, re.I):
        return None
    if re.search(r"drums/bass/|/Bass Drum", p):
        kind = "hits" if re.search(r"roll|cresc|rub|special|scrape|bow", p, re.I) else "kick"
        return kind, "bass drum/" + pathlib.PurePath(p).stem, 1, 1, ""
    for where, kind, name, ways in STAGE:
        if re.search(where, p):
            # The number in "Tuba3" or "MBira4" is which one it is, not a note.
            got = tuned(kind)(re.sub(r"(tuba|mbira)\d_", r"\1_", p, flags=re.I))
            if not got:
                return None
            way = re.search(ways, p.lower()) if ways else None
            style = " ".join(x for x in (name, way and re.sub(r"[/,']+", " ", way[0]).strip()) if x) or kind
            return (kind, f"{style}/{got[1].rsplit('/', 1)[1]}", *got[2:])
    return other(p)


GUITARS = {"Black And Green Guitars": tuned("guitar", "tremolo|btb", r"(black|green)/\w+"), "Emilyguitar": tuned("guitar"), "Shinyguitar": tuned("guitar", "", r"acoustic|electric"), "Ganjo": tuned("guitar"),
           "Cithara Barbarica": tuned("guitar", "", r"nail|finger"), "Spanish Guitar": tuned("guitar"), "Ukulele": tuned("guitar"),
           **{f"Electric Guitar {n}": tuned("guitar") for n in ("Clean", "Jazz", "Distorted 1", "Distorted 2")}}
SYNTHS = {"FM Piano 1": tuned("keys"), "FM Piano 2": tuned("keys"), "Old Piano": tuned("keys"), "Upright Piano": tuned("keys"), "Salamander Piano": tuned("keys"), "Rhodes": tuned("keys"),
          "E-Pianos": tuned("keys", "", r"CP80|Pianet|Wurl\w*|EP200"), "Cowsynth": tuned("synth", "fake", r"natural|tuned"), "String Cyborgs": tuned("synth", "", r"blackheart|ironface|zinc"),
          **{n: tuned("strings") for n in ("Synth Strings 1", "Synth Strings 2")}, **{n: tuned("wind") for n in ("Synth Brass 1", "Synth Brass 2")},
          **{n: tuned("pads") for n in ("Pad Choir", "Pad Bowed", "Sweep Pad", "New Age", "Soundtrack", "Fifths")},
          **{n: tuned("synth") for n in ("Square", "Calliope", "Crystal", "Goblins", "Sci-Fi")}}
RULES = {**GUITARS, **SYNTHS, "Chamber Orchestra": orchestra, "Versilian Community Library": orchestra, "Big Rusty Drums": rusty, "Swirly Drums": swirly, "Unruly Drums": unruly, "Frankensnare": franken, "Virtuosity Drums": virtuosity, "DRSKit": drskit, "MuldjordKit": muldjord,
         "The Hat With The Phat": phat, "Gogodze Phu 2": phu, "Caveman Cosmonaut": cosmo, "Electric Bass YR": yr, "BMC Slap Bass": slap,
         **{n: bass for n in ("Growlybass", "Black And Blue Basses", "Big Little Bass", "Fashionbass", "Pastabass", "Swagbass", "Meatbass", "Ergo", "Sneakybass", "Double Bass", 
                              "Lately Bass", "Synth Bass 1", "Synth Bass 2", "Synth Bass and Lead")}}
# Kept as they came. Its sounds are numbered by key and by hand, and need a table of their own.
TUNED = {"organ", "bass", "synth", "guitar", "keys", "pads", "strings", "wind"}
LATER = {"Naked Drums", "SP Sonor Drums"}


def unpack(src, out):
    """Sounds and licences only. Names that would land outside the folder are refused."""
    ok = lambda n: pathlib.PurePath(n).suffix.lower() in S.AUDIO | {".sf2"} or S.TEXT.search(pathlib.PurePath(n).name)
    if src.name.endswith(".tar.gz"):
        with tarfile.open(src) as t:
            t.extractall(out, [m for m in t if m.isfile() and ok(m.name)], filter="data")
    elif src.suffix.lower() == ".zip":
        with zipfile.ZipFile(src) as z:
            for n in z.namelist():
                if not n.endswith("/") and ok(n):
                    z.extract(n, out)
    elif src.suffix.lower() in (".7z", ".rar"):
        subprocess.run(["7z", "x", "-bd", "-bso0", src, f"-o{out}"], check=True)


def choose(items):
    """The louder half of the layers, three at most and spread, and two of each."""
    kept = {}
    by = collections.defaultdict(lambda: collections.defaultdict(lambda: collections.defaultdict(list)))
    for k, name, v, r, mic, path in items:
        if all(m != mic for m, _ in by[k, name][v][r]):
            by[k, name][v][r].append((mic, path))
    for (k, name), vs in by.items():
        up = sorted(vs)[len(vs) // 2:]
        up = up if len(up) < 4 else [up[0], up[len(up) // 2], up[-1]]
        for v in up:
            for r in sorted(vs[v])[:2]:
                kept[k, name, v, r] = vs[v][r]
    return kept


def make(mics, dst):
    dst.parent.mkdir(parents=True, exist_ok=True)
    cmd, parts = ["ffmpeg", "-v", "error", "-y"], []
    for i, (mic, path) in enumerate(mics):
        cmd += ["-i", str(path)]
        g = MICS[mic] if len(mics) > 1 else 1
        pan = {"ohl": "pan=stereo|c0=c0|c1=0*c0,", "ohr": "pan=stereo|c0=0*c0|c1=c0,"}.get(mic if len(mics) > 1 else "", "")
        off = CENTS.get(path.name)
        pan += f"aresample=48000,asetrate={48000 / 2 ** (off / 1200):.2f},aresample=48000," if off else ""
        parts.append(f"[{i}:a]{pan}aformat=channel_layouts=stereo,volume={g}[m{i}]")
    ins = "".join(f"[m{i}]" for i in range(len(mics)))
    # Mixed in full numbers first, so nothing clips, and made as loud as it goes by the desk.
    graph = ";".join(parts) + f";{ins}amix={len(mics)}:normalize=0,volume=0.6[o]"
    r = subprocess.run(cmd + ["-filter_complex", graph, "-map", "[o]", "-ar", "48000", "-t", "10", "-sample_fmt", "s16", str(dst)], capture_output=True, text=True)
    return None if r.returncode == 0 else f"{dst.name}: {r.stderr.strip()[-120:]}"


# Too high for `tune` to tell. Measured by hand: how many keys the names are too low.
LOW = {("Versilian Community Library", "glock"): 12, ("Versilian Community Library", "tubular glockenspiel"): 72}


def pack(p, go):
    name, raw, to = p["name"], HOME / "raw" / p["name"], HOME / "free" / p["name"]
    if name in LATER:
        return f"{name}: kept, not mixed yet"
    if to.exists():
        return f"{name}: made already"
    if not raw.exists() or not all((raw / f["as"]).exists() for f in p["files"]):
        return f"{name}: not downloaded yet"
    work = pathlib.Path(tempfile.gettempdir()) / "sue-no-decks-mix"
    work = work if work.parent.exists() else HOME
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work) as d:
        root = pathlib.Path(d)
        for f in p["files"]:
            src = raw / f["as"]
            if src.suffix.lower() in S.AUDIO or S.TEXT.search(src.name):
                (root / f["as"]).parent.mkdir(parents=True, exist_ok=True)
                (root / f["as"]).symlink_to(src.resolve())
            else:
                unpack(src, root)
        inside = [x for x in root.iterdir()]
        base = inside[0] if len(inside) == 1 and inside[0].is_dir() else root
        rule, items, no = RULES.get(name, other), [], 0
        for f in S.files(base):
            if f.suffix.lower() not in S.AUDIO:
                continue
            got = rule(str(f.relative_to(base)))
            if got and got[4] in MICS:
                items.append((*got, f))
            else:
                no += 1
        shift = tune(items)
        for (k, style), (by, n, of) in shift.items():
            if n * 2 < of:
                print(f"  {name}, {style}: only {n} of {of} notes could be told. Named as they were")
                shift[k, style] = (0, n, of)
        shift.update({(k, style): (LOW[name, style], 1, 1) for k, style in shift if (name, style) in LOW})
        # In a bass or a synth every note starts with its number, 033 for a low A.
        def named(k, nm):
            head, _, last = nm.rpartition("/")
            by = shift.get((k, head), (0,))[0]
            return f"{head}/{key(nm) + by:03}" if key(nm) is not None and head else nm
        items = [(k, named(k, nm) if k in TUNED else nm, *rest) for k, nm, *rest in items]
        kept = choose(items)
        n = collections.Counter(k for k, *_ in kept)
        told = "; ".join(f"{s} {by:+d} ({n}/{of})" for (_, s), (by, n, of) in shift.items())
        said = f"{name}: {len(kept)} sounds from {len(items) + no} recordings: " + ", ".join(f"{n[k]} {k}" for k in S.KINDS if n[k]) + (f" | octaves: {told}" if told else "")
        if not go or not kept:
            return said
        part = to.with_name("." + name)
        shutil.rmtree(part, ignore_errors=True)
        jobs = [(m, part / k / (nm if v == r == 1 else f"{nm}_v{v}_r{r}")) for (k, nm, v, r), m in kept.items()]
        with ThreadPoolExecutor(3) as pool:
            bad = [b for b in pool.map(lambda j: make(j[0], j[1].with_name(j[1].name + ".flac")), jobs) if b]
        (part / "PACK.json").write_text(json.dumps({"name": name, "licence": p["licence"], "credit": p["credit"], "from": p["page"], "made": "mixed by tools/mix.py from sounds/raw"}, indent=2, ensure_ascii=False) + "\n")
        for t in [f for f in S.files(base) if S.TEXT.search(f.name) and f.suffix.lower() in ("", ".txt", ".md")][:6]:
            (part / "LICENCE").mkdir(exist_ok=True)
            shutil.copyfile(t, part / "LICENCE" / t.name)
        part.rename(to)
        return said + (f". {len(bad)} FAILED, first: {bad[0]}" if bad else "")


def main():
    go, names = "--execute" in sys.argv, [a for a in sys.argv[1:] if a[0] != "-"]
    for p in json.loads((HOME / "sources.json").read_text()):
        if not names or p["name"] in names:
            print(pack(p, go), flush=True)
    if go:
        S.catalogue()
    else:
        print("Nothing was made. Add --execute to do it")


if __name__ == "__main__":
    main()
