#!/usr/bin/env python3
"""The sounds of the world: people, animals, weather, streets, machines, rare instruments.

  tools/world.py [NAME ...] --raw FOLDER             what it would make
  tools/world.py [NAME ...] --raw FOLDER --execute   makes it, and writes the catalogue again

Instruments that were recorded note by note go in free/ (or private/, where nobody said what may be done
with them), beside those of tools/real.py. Whole sounds go in world/PACK/KIND/, and world/PACK/BOOK.csv
says who recorded each and what may be done with it. Only recordings: what was designed on a computer is
left out by its name. The originals are not changed, and running it again only adds what is new.
"""
import argparse, collections, csv, json, os, pathlib, re, subprocess, sys, zipfile
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import sounds as S
import real as R

HOME, CC0, BY = S.HOME, "CC0 1.0", "CC-BY 4.0"
GIT = "https://github.com/"
ORCHESTRA = "Free in your music, not to be passed on as sounds"
LOUD = {"pp": 1, "p": 2, "mp": 3, "mf": 4, "f": 5, "ff": 6, "pianissimo": 1, "piano": 2, "mezzo-piano": 3, "mezzo-forte": 4, "forte": 5, "fortissimo": 6}


def note(stem):
    """The key in a file's name: C#4, Ds3, Gb2, D+5, or a number like 076."""
    m = re.search(r"(?<![A-Za-z])([A-Ga-g])(#|♯|s|b|\+)?(-?\d)(?!\d)", stem)
    if m:
        return R.key(m[1] + {"♯": "#", "+": "#"}.get(m[2], m[2] or "") + m[3])
    m = re.search(r"(?<!\d)(\d{2,3})(?!\d)", stem)
    return int(m[1]) if m and 21 <= int(m[1]) <= 108 else None


def samples(f, rate=22050, long=6):
    import numpy as np
    raw = subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-i", f, "-t", str(long), "-ac", "1", "-ar", str(rate), "-f", "f32le", "-"], capture_output=True).stdout
    return np.frombuffer(raw, np.float32)


def pitch(f):
    """Which key it really is, with its cents, or nothing if it has none."""
    import numpy as np
    x = samples(f)
    if len(x) < 6000 or np.abs(x).max() < 1e-3:
        return None
    e = np.convolve(x * x, np.ones(1024), "same")
    at = int(e.argmax()) + 1500
    y = x[max(0, at - 1500):][:8192]
    if len(y) < 4096:
        y = x[-8192:]
    y = (y - y.mean()) * np.hanning(len(y))
    n = 2 * len(y)
    c = np.fft.irfft(np.abs(np.fft.rfft(y, n)) ** 2)[:len(y) // 2]
    c = c / (c[0] + 1e-12) / np.linspace(1, .6, len(c))
    lo = 5
    start = lo + int(np.argmax(c[lo:] < .4))
    if start == lo and c[lo] >= .4:
        return None
    top = c[start:].max(initial=0)
    if top < .55:
        return None
    k = start + int(np.argmax(c[start:] > top * .93))
    while k + 1 < len(c) and c[k + 1] > c[k]:
        k += 1
    a, b, d = c[k - 1], c[k], c[min(k + 1, len(c) - 1)]
    k += (a - d) / (2 * (a - 2 * b + d) - 1e-12)
    return 69 + 12 * float(np.log2(22050 / k / 440))


def right(items):
    """Names lie about the octave, and old instruments about the rest: what most of the recordings are
    off by is put right for all of them."""
    by = collections.defaultdict(list)
    for i in items:
        by[i[1]].append(i)
    out = []
    for where, l in by.items():
        some = l[::max(1, len(l) // 14)]
        off = sorted(p - i[2] for i, p in zip(some, map(lambda i: pitch(i[0]), some)) if p)
        move = 0
        if len(off) >= 3 or (off and len(l) < 6):
            mid = off[len(off) // 2]
            move = 12 * round(mid / 12)
            agree = sum(abs(o - mid) < 1.5 for o in off)
            if move and agree * 2 <= len(off):
                print(f"   {where}: its pitches don't agree ({', '.join(f'{o:+.0f}' for o in off)}), left as named")
                move = 0
            elif move:
                print(f"   {where}: named {-move:+} off, put right")
        l = [(f, w, k + move, *more) for f, w, k, *more in l]
        # Nobody tuned an old guitar for us. What is a little off is put right, note by note, and what is
        # further off than that was meant so, or wasn't heard right.
        if len(l) <= 120:
            with ThreadPoolExecutor(4) as pool:
                for i, p in enumerate(pool.map(lambda i: pitch(i[0]), l)):
                    if p is None:
                        continue
                    off = (p - l[i][2]) * 100
                    off -= 1200 * round(off / 1200)
                    if 6 < abs(off) < 80:
                        l[i] = (*l[i][:5], -round(off))
        out += l
    return out


def audio(base):
    return sorted(f for f in S.files(base) if f.suffix.lower() in S.AUDIO and ".git" not in f.parts and "__MACOSX" not in f.parts)


def notes(base, where, only=".", never="$^", loud=lambda s: 4):
    """Every file whose name has a note in it. `where` is a folder, or what makes one out of a path."""
    out, seen = [], collections.Counter()
    for f in audio(base):
        rel = str(f.relative_to(base))
        if not re.search(only, rel, re.I) or re.search(never, rel, re.I):
            continue
        k = note(f.stem)
        w = where(rel) if callable(where) else where
        if k is None or not w:
            continue
        v = loud(f.stem)
        seen[w, k, v] += 1
        out.append((f, w, k, v, seen[w, k, v], 0))
    return right(out)


def font(base):
    """What is inside the SoundFonts of a folder, as files: they are recordings with a number for the key."""
    import struct, wave
    out = []
    for f in sorted(base.glob("*.sf2")):
        b = f.read_bytes()
        part = lambda k: (i := b.find(k)) and b[i + 8:i + 8 + struct.unpack("<I", b[i + 4:i + 8])[0]]
        smpl = part(b"smpl")
        head = b.rfind(b"shdr")
        head = b[head + 8:head + 8 + struct.unpack("<I", b[head + 4:head + 8])[0]]
        to = base / "taken-out" / re.sub(r"[ _]*\(?raw\)?", "", f.stem, flags=re.I).strip(" -")
        to.mkdir(parents=True, exist_ok=True)
        for i in range(0, len(head) - 46, 46):
            name, a, z, _, _, rate, key, cents, _, kind = struct.unpack("<20sIIIIIBbHH", head[i:i + 46])
            name = name.split(b"\0")[0].decode("latin1").strip().replace("/", "-")
            # The right half of a pair would only be a second take that sits to one side.
            if z - a < 2000 or kind & 0x8000 or kind == 2:
                continue
            w = to / f"{i // 46:03} {name}.wav"
            if not w.exists():
                with wave.open(str(w), "wb") as o:
                    o.setparams((1, 2, rate, 0, "NONE", ""))
                    o.writeframes(smpl[2 * a:2 * z])
            out.append((w, to.name, name, key, cents))
    return out


def fonts(base, what):
    out, seen = [], collections.Counter()
    for w, set_, name, key, cents in font(base):
        where = what.get(set_, what.get("*"))
        if not where:
            continue
        k = note(name) or (key if 12 <= key <= 120 else None)
        if k is None:
            continue
        seen[where, k] += 1
        out.append((w, where, k, 4, seen[where, k], cents))
    return right(out)


def zones(base, sets):
    """Packs whose own list says the exact pitch of each recording."""
    out = []
    for f, ids in sets.items():
        d = base / f
        for i in json.loads((d / "pack.json").read_text())["instruments"]:
            where = ids.get(i["id"])
            seen = collections.Counter()
            for z in i.get("zones", []) if where else []:
                if "root" not in z:
                    continue
                k = round(z["root"])
                seen[k] += 1
                out.append((d / z["file"], where, k, 4, seen[k], round((k - z["root"]) * 100)))
    return out


def iowa(base):
    WHAT = [("Bass Trombone", "wind/bass trombone"), ("Tenor Trombone", "wind/trombone"), ("Trumpet", "wind/trumpet"), ("Horn", "wind/horn"), ("Tuba", "wind/tuba"), ("AltoSax", "wind/alto saxophone"), ("SopSax|SopranoSax", "wind/soprano saxophone"),
            ("AltoFlute", "wind/alto flute"), ("BassFlute", "wind/bass flute"), ("Flute", "wind/flute"), ("Oboe", "wind/oboe"), ("EbClar", "wind/clarinet e flat"), ("BassClarinet", "wind/bass clarinet"), ("Clar", "wind/clarinet"), ("Bassoon", "wind/bassoon"),
            ("Violin", "strings/violin"), ("Viola", "strings/viola"), ("Cello", "strings/cello"), ("Bass\\b|DoubleBass|Double Bass", "strings/double bass"), ("Guitar", "guitar/classical guitar"), ("Piano", "keys/piano"),
            ("Bells", "keys/orchestra bells"), ("Crotale", "keys/crotales"), ("Marimba", "keys/marimba"), ("Vibraphone", "keys/vibraphone"), ("Xylophone", "keys/xylophone")]

    def where(rel):
        # Some names are of two things: a flute is also in AltoFlute.
        flat = rel.replace(" ", "")
        w = next((w for p, w in WHAT if re.search(p.replace(" ", ""), flat, re.I)), None)
        if w and (m := re.search(r"\.(pizz|arco|vib|novib|nonvib|roll|bow|yarn|rubber|cord|dampen|sustain|brass|plastic|hardrubber|rosewood|birch|deadstroke)\b", rel, re.I)):
            w += "" if m[1].lower() in ("arco", "novib", "nonvib") else " " + m[1].lower()
        return w

    return notes(base, where, never=r"scale|chrom|cymbal|gong|tam-?tam|hand perc", loud=lambda s: next((LOUD[w] for w in s.lower().split(".") if w in LOUD), 4))


KINDS = {"banjo": "guitar", "guitar": "guitar", "mandolin": "guitar", "cello": "strings", "double bass": "strings", "viola": "strings", "violin": "strings"}


def philharmonia(base):
    out, seen = [], collections.Counter()
    for f in audio(base / "audio"):
        p = f.stem.split("_")
        if len(p) < 5 or "percussion" in f.parts or p[2] in ("025", "05", "phrase"):
            continue
        k, how = note(p[1]), p[4].replace("arco-", "")
        if k is None or how not in ("normal", "pizz-normal", "staccato", "tremolo", "con-sord", "vibrato", "harmonics", "fluttertonguing", "major-trill"):
            continue
        name = f.parent.name + {"normal": "", "pizz-normal": " pizz"}.get(how, " " + how)
        where = f"{KINDS.get(f.parent.name, 'wind')}/{name}"
        v = LOUD.get(p[3], 4)
        seen[where, k, v] += 1
        if seen[where, k, v] <= 2:
            out.append((f, where, k, v, seen[where, k, v], 0))
    return right(out)


def tinysol(base):
    f = next(base.glob("*.csv"))
    root = next((d for d in base.rglob("Brass") if d.is_dir()), base).parent
    kind = {"Accordion": "organ/accordion", "Contrabass": "strings/contrabass", "Violin": "strings/violin", "Viola": "strings/viola", "Cello": "strings/cello", "Violoncello": "strings/cello"}
    out, seen = [], collections.Counter()
    for r in csv.DictReader(open(f)):
        n = r["Instrument (in full)"]
        w, v, k = kind.get(n, "wind/" + n.lower()), LOUD.get(r["Dynamics"], 4), int(r["Pitch ID"])
        if (root / r["Path"]).exists():
            seen[w, k, v] += 1
            out.append((root / r["Path"], w, k, v, seen[w, k, v], 0))
    return out


def things(raw):
    """What General MIDI has behind its instruments: the sea, birds, a telephone. One good recording of each."""
    fsd = lambda half, n: raw / "fsd50k" / f"FSD50K.{half}_audio" / f"{n}.wav"
    mine = lambda pack, like: next(iter(sorted((HOME / "free" / pack / "percussion").rglob(like))), pathlib.Path("-"))
    v, c, e = "Versilian Community Library", "Chamber Orchestra", raw / "SimonePiervergili-SoundEffects"
    back = raw / "backwards.wav"
    cymbal = mine(c, "susCymb1-hitstick_f_rr1.flac")
    if cymbal.exists() and not back.exists():
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-i", cymbal, "-t", "2.4", "-af", "areverse", back], check=True)
    what = {"agogo": mine(v, "Agogo_High_v1_rr1_Mid.flac"), "wood block": mine(v, "wood_click3_vl1.flac"), "taiko": mine(v, "BDrumNew*_v5_rr1*") if mine(v, "BDrumNew*_v5_rr1*").exists() else mine(c, "BDrumNew*_v5_rr1*"), "tom": HOME / "free/Rock Kit/tom", "cymbal backwards": back,
            "fret noise": e / "Guitar/Guitar Fret 1.wav", "breath": fsd("dev", 202271), "sea": e / "Nature/Seashore.wav", "birds": fsd("eval", 391277), "telephone": fsd("dev", 79440),
            "helicopter": e / "Plane/Helicopter.wav", "applause": fsd("dev", 418897), "gun": fsd("dev", 388054)}
    what["tom"] = next(iter(sorted(what["tom"].rglob("*.flac"))[-1:]), pathlib.Path("-"))
    if missing := [k for k, f in what.items() if not f.exists()]:
        raise FileNotFoundError(", ".join(missing))
    return [(f, f"percussion/{k}", 60, 4, 1, 0) for k, f in what.items()]


ME = "Simone Piervergili"
NEO = "NeoSoundFonts/"


def plain(repo, where, who=ME, licence=CC0, folder="", **k):
    base = repo.split("/")[1]
    return (lambda raw: notes(raw / base / folder, where, **k)), licence, who, GIT + repo


OHM = {"world-more": {"qanun": "guitar/qanun", "oud": "guitar/oud", "sitar": "guitar/sitar", "ney": "wind/ney", "gayageum": "guitar/gayageum", "baglama": "guitar/baglama", "handpan": "keys/handpan", "angklung": "keys/angklung",
                      "talempong": "keys/talempong", "glass-harp": "keys/glass harp", "glass": "keys/glass harp", "singing-bowl": "keys/singing bowl", "bowl": "keys/singing bowl"},
       "world": {"guzheng": "guitar/guzheng", "bansuri": "wind/bansuri", "banjo": "guitar/banjo", "kora": "guitar/kora"},
       "keys": {"harmonium": "organ/harmonium"}}
GAMELAN = {"gamelan": {k: f"keys/{k}" for k in ("gender", "bonang", "gambang", "saron", "slenthem", "peking", "demung", "kempul", "kenong", "kethuk", "gong")}}

# Pack: (what finds its notes, licence, who, where from)
NOTES = {
    "World Strings and Winds": (lambda raw: zones(raw / "ohmpacks/sounds", OHM), "CC-BY 4.0", "barisbozkurt, Parking Sun and others on Freesound, each named in sounds/world/ohmpacks.md", "https://freesound.org"),
    "Javanese Gamelan": (lambda raw: zones(raw / "ohmpacks/sounds", GAMELAN), "Artistic 2.0", "Casa da Música, Porto", GIT + "Digitopia/CDM-GAMELAN-SAMPLE-LIBRARY"),
    "Kora": plain(NEO + "SP-Kora", "guitar/kora"),
    "Bamboo Flute": plain(NEO + "SP-Bamboo-Flute", "wind/bamboo flute", never="backup|trill|R\\.wav$"),
    "Old Ukulele": plain(NEO + "SimonePiervergili-Ukulele", "guitar/ukulele"),
    "Blues Harp Hohner": plain(NEO + "SimonePiervergili-HohnerMSBluesHarp", "organ/blues harp hohner"),
    "Blues Harp Lee Oskar": plain(NEO + "SimonePiervergili-LeeOskar", "organ/blues harp lee oskar"),
    "Blues Harp Silver Star": plain(NEO + "SimonePiervergili-HohnerSilverstar", "organ/blues harp silver star"),
    "Blues Harp Bluesband": plain(NEO + "SimonePiervergili-UnknownHarmonica", "organ/blues harp bluesband"),
    "Blues Deluxe Guitar": plain(NEO + "SimonePiervergili-FenderBluesDeluxe", "guitar/blues deluxe", never="ClickSound"),
    "Old Steel Guitar": plain(NEO + "SimonePiervergili-OldSteelGuitar", "guitar/old steel"),
    "Tenor Recorder": plain(NEO + "SimonePiervergili-Recorder", "wind/recorder"),
    "Whistling": plain(NEO + "SP-whistle", "wind/whistle"),
    "Voice Oohs": plain(NEO + "SimonePiervergili-VoiceOohs", "voices/voice oohs"),
    "Thumb Piano": plain(NEO + "SimonePiervergili-Kalimba", "keys/thumb piano"),
    "Schulmann Upright": plain(NEO + "SimonePiervergili-SchulmannUpright", "keys/schulmann upright"),
    "Schulze Pollmann Grand": plain(NEO + "SP-Schulze-Pollmann-Grand", "keys/schulze pollmann grand", loud=lambda s: next((LOUD[w] for w in re.findall(r"[a-z]+", s.lower()) if w in LOUD), 4)),
    "Musical Glasses": plain("freepats/glass", "keys/musical glasses", who="FreePats project"),
    "Daegeum": plain("jonijonii/Daegeum-Sanjo-Sampler", "wind/daegeum", who="jonijonii", licence="MIT"),
    "Guzheng": plain("sparklecatta-lang/XSXB-Band-Samples", "guitar/guzheng", who="Pufermufin on Freesound", folder="samples/guzheng"),
    "Slide Guitar": (lambda raw: fonts(raw / "SP-Electric-Steel-Guitar", {"*": "guitar/electric steel"}), CC0, ME, GIT + NEO + "SP-Electric-Steel-Guitar"),
    "Giannini Classical Guitar": (lambda raw: fonts(raw / "SP-GT-Classical-Guitar", {"*": "guitar/giannini classical"}), CC0, ME, GIT + NEO + "SP-GT-Classical-Guitar"),
    "Eastern Winds": (lambda raw: fonts(raw / "pattingthestar-instruments", {"Pan Flute": "wind/pan flute", "Qudi": "wind/qudi", "Accordion": "organ/small accordion", "Kouxian": "guitar/kouxian jaw harp", "Kouxian Wao": "guitar/kouxian jaw harp wao",
                                                                                "Bansuri": "wind/bansuri", "Beixiao": "wind/beixiao", "Khim": "keys/khim dulcimer", "Taisho Koto": "guitar/taisho koto"}), CC0, "pattingthestar", GIT + "pattingthestar/instruments"),
    "University of Iowa": (lambda raw: iowa(raw / "iowa"), "Free for anything", "University of Iowa, Electronic Music Studios", "https://theremin.music.uiowa.edu/MIS.html"),
    "Philharmonia": (lambda raw: philharmonia(raw / "philharmonia"), ORCHESTRA, "Philharmonia Orchestra, London", "https://philharmonia.co.uk/resources/sound-samples/"),
    "Ircam Orchestra": (lambda raw: tinysol(raw / "tinysol"), BY, "Ircam, Carmine Emanuele Cella and others", "https://zenodo.org/records/3685367"),
    "Things": (things, CC0, "Versilian Studios, Simone Piervergili, and people on Freesound", "https://freesound.org"),
    # Nobody said what may be done with these.
    "Mandolin": plain("sfzinstruments/Terkelsen.Mandolin", "guitar/mandolin", who="Lars Terkelsen", licence=""),
    "Krumhorn": plain("sfzinstruments/Krumhorn", "wind/krumhorn", who="Worra", licence=""),
    "Village Church Organ": plain("sfzinstruments/OrgueEglise", lambda r: "organ/church " + re.search(r"Eglise(\w+?) ", r)[1].lower(), who="unknown", licence=""),
    "Funky Guitar": plain("sfzinstruments/DamiensFunkyGuitar", "guitar/funky", who="Ben Garden", licence=""),
    "Lap Harp": plain("sfzinstruments/PickedLapharp", "guitar/lap harp", who="Ken Theriot", licence=""),
    "Kudu Shofar": plain("sfzinstruments/Starbirth.KuduShofar", "wind/shofar", who="Martin Schiff", licence=""),
}

# What was made on a computer, whatever it is called. Only real sounds are wanted.
MADE = re.compile(r"sci.?fi|synth|design|futuris|\balien|robot|\bUI\b|interface|whoosh|swoosh|\briser|\bdrone|cyber|\blaser|spaceship|magic|spell|hologra|glitch|trailer|cinematic|transition|arp ?2600|modular|droid|anime|8.?bit|arcade|chiptune|android|\bmecha?\b|granular|"
                  r"vocoder|processed|electronic music|techno|dubstep|sub.?bass|plasma|portal|teleport|\bzombie|monster|creature|demon|ghost|fantasy|sinister|textures? pack|morph|electromagn|geodrone|quantum|qantum|sound logo|stinger|braam|sfxr|bfxr|text.?to.?speech|\btts\b|"
                  r"theremin|oscillat|\bvst\b|ringtone|video ?game|gameboy|\bbeep|sine ?wave|white noise|pink noise|\bmoog|\bkorg|\broland|drum ?machine|\b808|\b909|fruity|ableton|reaktor|\bfm8|absynth|haunted|horror|retrofutur|steampunk", re.I)
# The first letters that people who sell sounds put in front: Universal Category System.
UCS = {"people": "VOX CRWD FEET HMN GORE CRWDREAC", "animals": "ANML BIRD INSC INSCT ANI", "nature": "WATR RAIN WIND WEAT THUN FIRE ICE SNOW ROCK DIRT LAVA NATU ERTH", "traffic": "VEH BOAT AERO TRN RAIL WHEL BIKE HORN",
       "machines": "MACH MECH MOTR ELEC TOOL COM HYDR PNEU ELEV INDU SWTC SRVO ALRM CMPTR", "house": "DOOR OBJ PAPR GLAS WOOD METL PLAS CLOT FOLY CERM FOOD CHAIN CLOCK LETH LTHR DRWR WNDW RUBR LIQD GAME TOY BELL MOVE CNTR FABR ZIP SWSH SPRT VEGE",
       "bangs": "EXPL GUN WEAP FGHT ARCH BLLT DEST FRWK CNNN", "places": "AMB", "": "DSGN UI SCIF MAGC LASR CREA ROBT", "bites": "MUSC"}
WORDS = [("animals", r"\b(dogs?|cats?|kitten|puppy|birds?|crows?|owls?|gulls?|seagulls?|ducks?|goose|geese|hens?|chickens?|rooster|cows?|cattle|pigs?|sheep|goats?|horses?|donkey|lions?|tigers?|bears?|wolf|wolves|coyote|elk|bison|frogs?|toads?|insects?|bees?|fly|flies|crickets?|cicadas?|mosquito\w*|snakes?|rattlesnake|whales?|dolphins?|monkeys?|elephants?|animals?|bark(ing)?|meow|purr\w*|woof|chirp\w*|tweet|wings|moo|livestock|fowl|squeal|roar|howl\w*|growl\w*|loon|magpie|robin|eagle|raven|woodpecker|killdeer|bluebird|sandhill cranes?|squirrel|cuckoo|turkey|pigeons?|dove|bleat|oink|hiss)\b"),
         ("nature", r"\b(rain\w*|thunder\w*|storm|wind(?! ?chimes?)|breeze|sea|ocean|waves?|surf|river|stream|creek|waterfall|water|drip\w*|splash\w*|bubbl\w*|geyser|hot ?spring|fire|flames?|campfire|crackl\w*|leaves|snow|ice|hail|lava|avalanche|rocks?|stones?|fumarole|paint ?pots?|spring)\b"),
         ("bangs", r"\b(explo\w+|gun\w*|shots?|rifles?|pistols?|shotgun|revolver|machine ?gun|cannon|artillery|fireworks?|firecracker|bombs?|grenade|sword|blade|knife|arrow|punch\w*|fight|bullet|ricochet|demolition|boom|weapons?|combat|whip|firing|magnum \d+|desert eagle|dan wesson|ak-?\d+|m\d{1,2} rifle|glock|colt|winchester|mosin|caliber|kanon)\b"),
         ("traffic", r"\b(cars?|trucks?|bus|motor ?(bike|cycle)|traffic|trains?|subway|tram|railroad|aircraft|airplane|plane|jet|helicopter|boats?|ships?|bicycle|bike|engine|vehicle|siren|horn|skid\w*|tyres?|tires?|harbou?r|harley|corvette|scooter|race|motorway|steam whistle|audi|bmw|porsche|ford|renault|suzuki|citroen|fiat|toyota|honda|ferrari|mustang|chevrolet|volvo|mercedes|cessna|beechcraft|wrc|rally|on ?board|atv|tractor|driv\w+)\b"),
         ("people", r"\b(laugh\w*|cry\w*|scream\w*|shout\w*|yell\w*|speech|speak\w*|voices?|talk\w*|whisper\w*|crowds?|applause|clap\w*|cheer\w*|child\w*|bab(y|ies)|man|woman|female|male|breath\w*|cough\w*|sneez\w*|snor\w*|sigh\w*|kiss\w*|foot ?steps?|walk\w*|run\w*|burp\w*|fart\w*|hiccup|chew\w*|gulp|sing\w*|chatter|chant\w*|choir|walla|gasp\w*|groan\w*|moan\w*|heart ?beat|finger snap\w*|human|yawn\w*|whistling|booing|vocals?)\b"),
         ("places", r"\b(ambien\w*|atmos\w*|city|street|market|station|airport|restaurant|caf[eé]|bar|office|school|church|forest|park|beach|night|room ?tone|room|town|village|field ?record\w*|soundscape|playground|stadium|mall|factory|hospital|museum|circus|jungle|swamp|desert)\b"),
         ("machines", r"\b(machin\w*|motor|drill\w*|saw|hammer\w*|tools?|electric\w*|fan|generator|pump|vacuum|washing|printer|typewriter|computer|keyboard|camera|phone|telephone|radio|alarm|clock|tick\w*|hum|buzz\w*|switch|lever|gears?|elevator|lawn ?mower|fridge|refrigerator|microwave|hydraulic|pneumatic|static|power|engine|winch|cash ?register|dial|modem|servo|mechanis\w*)\b")]
# Notes that were played badly on purpose for a study, and measurements.
NOT_THESE = re.compile(r"\bbad[- ]|overall quality|\bout of tune|\bnoise test|\btest (tone|signal)|\bsine\b|\bsynth|\b8.?bit|chiptune|\bglitch|sfxr|\bmidi\b", re.I)
MUSICAL = re.compile(r"\b(guitar|piano|drum\w*|bass|violin|cello|flute|trumpet|sax\w*|clarinet|harp|organ|accordion|harmonica|banjo|mandolin|sitar|ukulele|cymbal|hi-hat|snare|gong|marimba|glockenspiel|xylophone|tabla|orchestra|music|musical|melody|chord|bells?|chimes?|tambourine|cowbell|trombone|brass|strings?|percussion|rattle|singing bowl|didgeridoo|fiddle|mallet)\b", re.I)


def sort(name, more=""):
    """Which drawer a whole sound belongs in, or nothing if somebody made it on a computer."""
    m = re.match(r"([A-Z]{2,5})([A-Z][a-z0-9]+|[a-z][A-Za-z0-9]*)?[-_ ]", name)
    if m and any(m[1].startswith(c) for c in UCS[""].split()):
        return None
    if MADE.search(name.replace("_", " ")) or MADE.search(more.replace("_", " ")):
        return None
    if m:
        for k, codes in UCS.items():
            if any(m[1].startswith(c) for c in codes.split()):
                return k
    text = re.sub(r"(?<=[a-z])(?=[A-Z0-9])|_", " ", name + " " + more).lower()
    if re.search(MUSICAL, text):
        return "bites"
    return next((k for k, p in WORDS if re.search(p, text)), "house")


def called(stem, library=""):
    """What a person would call it. The code in front goes, and so does the shop's name behind."""
    m = re.match(r"[A-Z]{2,5}[A-Za-z0-9-]*_(.+)", stem)
    s = m[1] if m else stem
    s = re.sub(r"\.(wav|aiff?|mp3|flac|ogg|m4a)\b", "", s, flags=re.I)
    if m and "_" in s:
        parts = [p for p in s.split("_") if p.strip()]
        # A number that says which take it is stands on its own behind the shop.
        s = parts[0] + "".join(" " + p.strip() for p in parts[1:] if re.fullmatch(r"\s*\d{1,3}", p))
    s = re.sub(r"^(bluezone|bz)[_ ]?(bc\d+)?|\bBC\d{4}\b", " ", s, flags=re.I)
    s = re.sub(r"(?<=[a-z])(?=[A-Z])|(?<=[a-z])(?=\d)|(?<=\d)(?=[A-Z][a-z])", " ", s.replace("_", " "))
    s = re.sub(r"\b(zoom|h4n|h5|h6|sm57|mkh\d*|xy|ortf|m-?s|ab|stereo|mono|quad|24 ?bit|96 ?k(hz)?|48 ?k(hz)?|44\.?1?k?(hz)?|192 ?k(hz)?|sample|sfx|freesound|raw|edit(ed)?|final|copy|normali[sz]ed|loop(able)?)\b", " ", s, flags=re.I)
    s = re.sub(r"[\[\](){}]|--+", " ", s)
    s = re.sub(r"\s*,\s*(,\s*)*", ", ", s)
    s = re.sub(r"\s+", " ", s).strip(" -,.;&")
    return (s[:1].upper() + s[1:])[:90].strip()


def flac(job):
    src, dst, most = job
    if dst.exists():
        return True
    dst.parent.mkdir(parents=True, exist_ok=True)
    part = dst.with_name("." + dst.name)
    # As it was recorded, but nothing here has to be longer than a few minutes.
    r = subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-i", src, "-map", "0:a:0", "-map_metadata", "-1", "-t", str(most), "-ar", "48000", "-sample_fmt", "s16", part], capture_output=True)
    if r.returncode or part.stat().st_size < 1500:
        part.unlink(missing_ok=True)
        return False
    part.rename(dst)
    return True


def flacs(jobs):
    """Many at once. Starting ffmpeg takes longer than what it does to a short sound."""
    todo = [j for j in jobs if not j[1].exists()]
    if not todo:
        return
    call = ["ffmpeg", "-nostdin", "-v", "error", "-y", "-threads", "1", "-filter_threads", "1", "-filter_complex_threads", "1"]
    for src, _, _ in todo:
        call += ["-i", src]
    parts = []
    for i, (_, dst, most) in enumerate(todo):
        dst.parent.mkdir(parents=True, exist_ok=True)
        parts.append(dst.with_name("." + dst.name))
        call += ["-map", f"{i}:a:0", "-map_metadata", "-1", "-t", str(most), "-ar", "48000", "-sample_fmt", "s16", parts[-1]]
    ok = subprocess.run(call, capture_output=True).returncode == 0
    for (_, dst, _), part in zip(todo, parts):
        if ok and part.exists() and part.stat().st_size >= 1500:
            part.rename(dst)
        else:
            part.unlink(missing_ok=True)  # one by one then, to see which of them is broken


def lengths(f):
    if h := S.head(f):
        return str(h[0])
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", f], capture_output=True, text=True).stdout.strip()
    return r if re.fullmatch(r"[\d.]+", r) else ""


def whole(pack, items, go, link=False):
    """Puts whole sounds in world/. Items: file, kind, name, who, licence, from."""
    to = HOME / "world" / pack
    book, old, taken, rows, jobs = to / "BOOK.csv", {}, set(), [], []
    if book.exists():
        with open(book, newline="") as f:
            old = {r["was"]: r for r in csv.DictReader(f)}
        taken = {r["path"].lower() for r in old.values()}
    for src, kind, name, who, licence, page in items:
        was = str(src)
        if was in old:
            continue
        n, base = 1, re.sub(r'[/\\:*?"<>|\x00-\x1f]', " ", name).strip(" .") or kind.capitalize()
        while (p := f"{kind}/{base}{f' {n}' if n > 1 else ''}.flac").lower() in taken:
            n += 1
        taken.add(p.lower())
        rows.append({"path": p, "kind": kind, "by": who, "licence": licence, "from": page, "was": was})
        jobs.append((src, to / p, 180))
    count = collections.Counter(r["kind"] for r in rows)
    say = f"{pack}: " + (", ".join(f"{c} {k}" for k, c in count.most_common()) or "nothing new") + (f", {len(old)} are there already" if old else "")
    if not go or not rows:
        return say

    def one(job):
        src, dst, _ = job
        if link:
            dst.parent.mkdir(parents=True, exist_ok=True)
            try:
                if not dst.exists():
                    os.link(src, dst)
            except FileNotFoundError:
                return None  # it is just being downloaded: next time
        elif not flac(job):
            return None
        return lengths(dst)

    with ThreadPoolExecutor(5) as pool:
        if not link:
            list(pool.map(flacs, [jobs[i : i + 40] for i in range(0, len(jobs), 40)]))
        for r, s in zip(rows, pool.map(one, jobs)):
            r["seconds"] = s
    good = [r for r in rows if r["seconds"]]
    with open(book.with_suffix(".new"), "w", newline="") as f:
        w = csv.DictWriter(f, ["path", "kind", "by", "licence", "from", "seconds", "was"])
        w.writeheader()
        w.writerows([*old.values(), *good])
    book.with_suffix(".new").rename(book)
    return say + (f". {len(rows) - len(good)} can't be read" if len(good) < len(rows) else "")


def sonniss(raw):
    lic = "Free in your music and videos, not to be passed on as sounds"
    for f in audio(raw / "sonniss"):
        lib = f.parent.name
        k = sort(f.stem, lib)
        # A gun is a gun and a car a car, whatever else is said about where the microphone was.
        if k and not re.match(r"[A-Z]{3,5}[A-Z]?[a-z0-9]*_", f.stem) and (whose := sort(lib)) in ("traffic", "bangs", "animals"):
            k = whose
        if k and "designed" not in f.stem.lower():
            name = called(f.stem)
            yield f, k, name if len(name) > 3 and not re.fullmatch(r"[\d\s-]+", name) else f"{called(lib.split(' - ')[-1])} {name}", lib, lic, "https://sonniss.com/gameaudiogdc"


def fsd50k(raw):
    """Freesound, listened to and sorted by people. Only what may be used for anything, or with a name."""
    base = raw / "fsd50k"
    for half in ("dev", "eval"):
        info = next(base.rglob(f"{half}_clips_info_FSD50K.json"), None)
        truth = next(base.rglob(f"{half}.csv"), None)
        if not info or not truth:
            continue
        about = json.loads(info.read_text())
        for r in csv.DictReader(open(truth)):
            f = base / f"FSD50K.{half}_audio" / f"{r['fname']}.wav"
            i, labels = about.get(r["fname"], {}), r["labels"].replace("_", " ").replace(",", ", ")
            lic = i.get("license", "")
            lic = CC0 if "publicdomain" in lic or "zero" in lic else "CC-BY" if re.search(r"/licenses/by/", lic) else None
            if not lic or not f.exists():
                continue
            title = called(i.get("title", ""))
            made = " ".join([i.get("title", ""), " ".join(i.get("tags", [])), labels])
            if MADE.search(made.replace("_", " ")) or NOT_THESE.search(title):
                continue
            kind = "bites" if re.search(r"\bMusic\b|Musical instrument|Singing", labels) and not re.search(r"Speech|Laughter", labels) else sort(labels)
            first = labels.split(", ")[0]
            # A name such as 0012 says nothing, and what is heard in it does.
            if len(re.findall(r"[A-Za-z]{3,}", title)) < 1 or len(title) < 4:
                title = first
            elif first.lower().split()[0] not in title.lower():
                title = f"{title}, {first.lower()}"
            yield f, kind or "house", title, f"{i.get('uploader', '?')} on Freesound", lic, f"https://freesound.org/s/{r['fname']}/"


def commons(raw):
    base = raw / "commons"
    book = json.loads((base / "BOOK.json").read_text())
    for k, i in book.items():
        if k == "_done" or not (base / k).exists() or MADE.search(k.split("/")[1]):
            continue
        inst, file = k.split("/", 1)
        lic = i["licence"].replace("CC BY", "CC-BY").replace("Public domain", "Public domain")
        name = called(pathlib.Path(file).stem)
        word = inst.replace(" instrument", "")
        yield base / k, "bites", name if word.split()[0].lower() in name.lower() else f"{word.capitalize()}: {name}", f"{i['by'] or 'unknown'} on Wikimedia Commons", lic, i["from"]


def yellowstone(raw):
    seen = set()
    for f in audio(raw / "yellowstone"):
        h = S.digest(f)
        if h in seen or f.stat().st_size < 9000:
            continue
        seen.add(h)
        # yell 030106GeyserHillAnemoneGeyserDrainingSonyM100101 is Geyser Hill Anemone Geyser Draining.
        n = re.sub(r"^yell +", "", f.stem, flags=re.I)
        n = re.sub(r"^YELL|^\d{6,}|^MJ\d{2}(\d{6})?|^MM8K\d+", "", n)
        n = re.sub(r"(Binaural|MKH|Sony|M10\d|SM3|Android|Mix\d|excerpt|_?T\d\d|SACR|20[01]\d{3}|1[45]\d{4}|D\d{3}).*$", "", n)
        n = {"AMRO": "American robin", "BAEA": "Bald eagle", "COYE": "Common yellowthroat", "MOBL": "Mountain bluebird", "SORAVIRAWISN": "Sora, rail and snipe", "Borealfrog": "Boreal frog", "FLBC": "Sandhill cranes", "SGYredsquirrel": "Red squirrel", "WolfvCar": "Wolf and car"}.get(n, n)
        n = called(re.sub(r" 1$", "", n)) or "Yellowstone"
        k = sort(n)
        if re.search(r"snipe|sora|solitaire|vireo|lark|dipper|sparrow|bluebird|yellowthroat|fox|rut|grouse|chorus|bugle|grizzly|wol[fv]|coyote|blackbird|squirrel|frog|crane|elk|bison|raven", n, re.I):
            k = "animals"
        yield f, k if k in ("animals", "people", "traffic", "places") else "nature", n, "National Park Service, Yellowstone", "Public domain", "https://www.nps.gov/yell/learn/photosmultimedia/soundlibrary.htm"


def orchestra(raw):
    """What the orchestra has that isn't a note: its percussion, and phrases."""
    for f in audio(raw / "philharmonia/audio"):
        p = f.stem.split("_")
        phrase = p[2] == "phrase" if len(p) > 2 else False
        if "percussion" in f.parts or phrase:
            how = " ".join(x.replace("-", " ") for x in p[2:] if x not in ("", "025", "05", "1", "15", "long", "phrase", "normal"))
            yield f, "bites" if phrase else "percussion", f"{f.parent.name.capitalize()} {p[1].replace('s', '#') + ' phrase ' if phrase else ''}{how}", "Philharmonia Orchestra", ORCHESTRA, "https://philharmonia.co.uk/resources/sound-samples/"


def small(raw):
    """Smaller collections, each with one owner."""
    box = [("SimonePiervergili-SoundEffects", ME, CC0, "Whoosh"), ("SimonePiervergili-MarchingSnares", ME, CC0, "$^"), ("SimonePiervergili-MiscSamples", ME, CC0, "Piano|Guitar|Harp")]
    for d, who, lic, never in box:
        for f in audio(raw / d):
            rel = str(f.relative_to(raw / d))
            if re.search(never, rel):
                continue
            k = "people" if "Vocals" in rel or "Human" in rel else "percussion" if "Drum" in rel or "Snares" in rel or "Kicks" in rel else sort(f.stem, rel.split("/")[0])
            yield f, k or "house", called(f.stem), who, lic, GIT + NEO + d
    x = raw / "XSXB-Band-Samples/samples"
    for d, k, who in (("xsxb-voice-beatbox", "voices", "sparklecatta-lang"), ("crate-speech", "people", "NASA, JFK Library, Freesound"), ("crate-vocals", "voices", "Freesound"), ("crate-classical", "bites", "Wikimedia Commons")):
        for f in audio(x / d):
            yield f, k, called(re.sub("^bb-", "Beatbox ", f.stem).replace("ksnare", "kick snare").replace("-", " ") if "beatbox" in d else f.stem), who, "CC0 1.0 / public domain", GIT + "sparklecatta-lang/XSXB-Band-Samples"
    for f in audio(raw / "jingju-percussion"):
        n = f.stem.split("__")[-1]
        what = {"bangu": "Beijing opera clapper drum", "daluo": "Beijing opera big gong", "naobo": "Beijing opera cymbals", "xiaoluo": "Beijing opera small gong"}.get(n.split("-")[0])
        if what:
            yield f, "percussion", f"{what} {n.split('-')[1]}", "Mi Tian, Ajay Srinivasamurthy and others", BY, "https://zenodo.org/records/1285212"
    for f in audio(raw / "tabla"):
        yield f, "percussion", f"Tabla {f.stem.split('_')[0]} {int(re.search(r'[0-9]+$', f.stem)[0])}", "Zenodo 4327350", BY, "https://zenodo.org/records/4327350"
    for f in audio(raw / "CDM-GAMELAN-SAMPLE-LIBRARY"):
        if "DRUMS" in f.parts:
            yield f, "percussion", f"Gamelan {f.parent.name.split('_')[0].lower()} {f.stem.lower()}", "Casa da Música, Porto", "Artistic 2.0", GIT + "Digitopia/CDM-GAMELAN-SAMPLE-LIBRARY"
    for f in audio(raw / "iowa"):
        if re.search(r"cymbal|gong|tam-?tam|hand perc", str(f), re.I):
            yield f, "percussion", called(f.stem.replace(".stereo", "").replace(".", " ")), "University of Iowa", "Free for anything", "https://theremin.music.uiowa.edu/MIS.html"
    g = raw / "GTownChurchSamplingProject"
    for f in audio(g):
        yield f, "percussion", called(f.stem), "Tobias Marberger", "CC Sampling Plus 1.0", GIT + "sfzinstruments/GTownChurchSamplingProject"


def people(raw):
    """Players and singers who recorded something for a study: phrases, takes and beats, whole."""
    zen = "https://zenodo.org/records/"
    kind = {"BN": "Bossa nova", "Funk": "Funk", "Jazz": "Jazz", "Rock": "Rock", "SS": "Songwriter"}
    for f in audio(raw / "guitarset/open"):
        if m := re.match(r"(\d\d)_([A-Za-z]+)(\d)-(\d+)-([A-G][b#]?)_(comp|solo)", f.stem):
            who, k, n, bpm, key, what = m.groups()
            yield f, "bites", f"{kind[k]} guitar {'solo' if what == 'solo' else 'chords'} in {key} {bpm} BPM, tune {n}, player {int(who) + 1}", "Qingyang Xi, Rachel Bittner and others, GuitarSet", BY, zen + "3371780"
    how = {"lip_trill": "lip trill", "vocal_fry": "creaky", "messa": "swelling", "pp": "very soft", "trillo": "trillo", "vibrado": "vibrato", "slow_piano": "slow and soft", "slow_forte": "slow and loud", "forte": "loud", "straight": "without vibrato", "belt": "belted"}
    tune = {"caro": "Caro mio ben", "row": "Row your boat", "dona": "Dona nobis pacem"}
    for f in audio(raw / "vocalset/open"):
        singer, what, style = f.parts[-4:-1] if len(f.parts) > 4 else ("", "", "")
        m = re.match(r"(female|male)(\d+)", singer)
        if not m or style.startswith("fast"):
            continue
        t = f.stem.split("_")
        s = how.get(style, style.replace("_", " "))
        which = next((v for k, v in tune.items() if k in t), "") if what == "excerpts" else {"arpeggios": "arpeggio", "scales": "scale", "long_tones": "long note"}.get(what, what)
        vowel = f" {t[-1]}" if t[-1] in "aeiou" else ""
        yield f, "voices", f"{'Woman' if m[1] == 'female' else 'Man'} {m[2]} sings {which} {s}{vowel}", "Julia Wilkins, Prem Seetharaman, Alison Wahl, Bryan Pardo, VocalSet", BY, zen + "1442513"
    for f in audio(raw / "erhu-techniques/open"):
        if "11 classes" in f.parts and re.fullmatch(r"[ -~]+", f.stem) and not f.stem.startswith("L0"):
            yield f, "bites", called("Erhu " + f.stem.replace("_", " ")), "Zehao Wang, Jingru Li", BY, zen + "4320991"
    for i, f in enumerate(audio(raw / "tabla4/open")):
        yield f, "bites", f"Tabla {'with a singer' if 'test' in f.parts else 'solo'} {i + 1}", "M. A. Rohit, Amitrajit Bhattacharjee, Preeti Rao", BY, zen + "24908253"
    for f in audio(raw / "knocking/open"):
        mood = {"anger": "angry", "fear": "frightened", "happiness": "happy", "neutral": "calm", "sadness": "sad"}.get(f.parent.name)
        if mood:
            yield f, "house", f"Knock on a door {mood} {int(f.stem.split('_')[1]) + 1}", "Ulf Olausson, Adrián Barahona-Ríos, Sandra Pauletto", BY, zen + "3668503"
    for f in audio(raw / "beatbox/open"):
        if m := re.match(r"P(\d+)_(Improvisation|Kick|Snare|HHclosed|HHopened)_(Fixed|Personal)", f.stem):
            what = {"Improvisation": "beat", "Kick": "kicks", "Snare": "snares", "HHclosed": "closed hats", "HHopened": "open hats"}[m[2]]
            yield f, "voices", f"Mouth drums {what}, person {m[1]}{'' if m[3] == 'Fixed' else ' own way'}", "Alejandro Delgado, Amateur Vocal Percussion", BY, zen + "5036529"


WHOLE = {"Players and Singers": (people, False), "Yellowstone": (yellowstone, False), "Sonniss": (sonniss, True), "Freesound": (fsd50k, False), "Rare Instruments": (commons, False), "Orchestra": (orchestra, False), "Small Collections": (small, False)}


def unpack(raw):
    """Opens what came as an archive, once."""
    for z in [*raw.glob("jingju-percussion/*.zip"), *raw.glob("fsd50k/*metadata.zip"), *raw.glob("fsd50k/*ground_truth.zip"), *raw.glob("iowa/**/*.zip")]:
        done = z.with_suffix(".opened")
        if not done.exists() and zipfile.is_zipfile(z):
            subprocess.run(["unzip", "-qn", z, "-d", z.parent], check=False)
            done.touch()
    for d in ("guitarset", "vocalset", "erhu-techniques", "tabla4", "knocking", "beatbox"):
        for z in (raw / d).glob("*.zip"):
            if z.with_name(z.name + ".ok").exists() and not (raw / d / "open").exists():
                subprocess.run(["unzip", "-qn", z, "-d", raw / d / "part", "-x", "__MACOSX/*"], check=False)
        if (raw / d / "part").exists():
            (raw / d / "part").rename(raw / d / "open")
    for z in raw.glob("tinysol/*.tar.gz"):
        done = z.with_suffix(".opened")
        if z.with_name(z.name + ".ok").exists() and not done.exists():
            subprocess.run(["tar", "xzf", z, "-C", z.parent], check=True)
            done.touch()
    # This one comes in parts, and only a whole set of them opens.
    for half, parts in (("dev", 6), ("eval", 2)):
        d = raw / "fsd50k"
        z, done = d / f"FSD50K.{half}_audio.zip", d / f"{half}.opened"
        if not done.exists() and len(list(d.glob(f"FSD50K.{half}_audio.z*.ok"))) == parts:
            subprocess.run(["7z", "x", "-bd", "-bso0", "-y", z, f"-o{d}"], check=True)
            done.touch()


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("names", nargs="*")
    a.add_argument("--raw", type=pathlib.Path, required=True)
    a.add_argument("--execute", action="store_true")
    a = a.parse_args()
    unpack(a.raw)
    for name, (find, licence, who, page) in NOTES.items():
        if a.names and name not in a.names:
            continue
        half = "free" if licence else "private"
        if (HOME / half / name).exists():
            print(f"{name}: made already")
            continue
        try:
            items = find(a.raw)
        except (FileNotFoundError, StopIteration) as e:
            print(f"{name}: not here yet ({e})")
            continue
        info = {"licence": licence or "unknown", "credit": who, "from": page}
        print(R.pack(name, items, info, a.execute, half).replace("real.py", "world.py"), flush=True)
    for name, (find, link) in WHOLE.items():
        if a.names and name not in a.names:
            continue
        try:
            print(whole(name, list(find(a.raw)), a.execute, link), flush=True)
        except FileNotFoundError as e:
            print(f"{name}: not here yet ({e})")
    if a.execute:
        S.catalogue()
    else:
        print("Nothing was changed. Add --execute to do it")


if __name__ == "__main__":
    main()
