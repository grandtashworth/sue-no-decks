#!/usr/bin/env python3
"""Sort packs of sounds into sounds/, and keep a catalogue of what is there.

  tools/sounds.py add <folder, .zip, .rar or .7z> [--name NAME] [--licence "CC0" --credit WHO --from WHERE --text FILE]
  tools/sounds.py inbox        everything in sounds/inbox
  tools/sounds.py catalogue    write CATALOGUE.csv and CATALOGUE.md again

It only says what it would do. Add --execute to do it. Originals are copied, never moved or changed.
A pack with a licence goes in free/, any other in private/. In a folder in the inbox, a PACK.json
with "licence", "credit" and "from" says the same as the options.
"""
import argparse, collections, csv, datetime, hashlib, json, pathlib, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

HOME = pathlib.Path(__file__).resolve().parent.parent / "sounds"
AUDIO = {".wav", ".flac", ".aif", ".aiff", ".ogg", ".mp3"}
TEXT = re.compile(r"licen[cs]e|copying|copyright|readme|credits", re.I)
# The folders of a pack, in the order they are listed.
KINDS = ["kick", "snare", "clap", "hat", "open-hat", "crash", "ride", "tom", "percussion", "hits", "loops",
         "chords", "bass", "pads", "synth", "strings", "wind", "voices", "effects", "instruments", "midi", "other"]


def listed(src):
    """What a Hydrogen kit says each of its files is."""
    out = {}
    for x in src.glob("drumkit.xml"):
        for part in re.findall(r"(?s)<instrument>.*?</instrument>", x.read_text(errors="replace")):
            name = re.search(r"<name>([^<]*)", part)
            for f in re.findall(r"<filename>([^<]*)", part):
                out[f.replace("&amp;", "&")] = name[1] if name else ""
    return out


def kind(rel, said=""):
    """What a sound is: what its kit says, or its name, or else the folders it is in."""
    p = pathlib.PurePath(rel)
    if p.suffix.lower() == ".sf2":
        return "instruments"
    if p.suffix.lower() in {".mid", ".midi"}:
        return "midi"
    low = str(rel).lower()
    if re.match(r"[a-g](sharp|flat)? ?(major|min)", p.stem.lower()):
        return "chords"
    if "shapes/" in low:
        return "other"
    if not said and "+" in p.stem or not said and re.search(r"loop|groove|bongolp|blast|\bbpm\b|_fill|melody", low):
        return "loops"

    def of(text):
        # HiHatClosed is three words, and so is hi-hat_closed.
        text = re.sub(r"(?<=[a-z])(?=[A-Z])", " ", text)
        text = re.sub(r"\bhi[ -]?hat|\bhhat|\bchi hat", "hihat", text.lower())
        words = re.findall(r"[a-z]+", text)
        joined = " ".join(words)
        has = lambda *w: any(x in words for x in w)
        if has("hat", "hats", "hh", "hihat", "hihats", "chh", "ohh", "hhclosed", "hhopen", "pedalhihat", "hho", "hhc", "tthh", "tthho", "chihat", "ohihat"):
            return "open-hat" if has("ohh", "hhopen", "hho", "o", "tthho", "ohihat") or "open" in joined else "hat"
        for k, pat in [("kick", r"\b(kicks?|bd|bassdrum|kik|kic|kck)\b|bass drum|kick"), ("snare", r"\b(sd|snr|sn|rimshot|rim|lrimoff|lrimon)\b|snare"),
                       ("clap", r"\b(claps?|clp)\b|clap"), ("crash", r"\b(crashes|crsh|crs|splash|china)\b|crash|splash"), ("ride", r"\b(rid|rd)\b|ride"),
                       ("tom", r"\btoms?\b|\btom|\btm\b"), ("percussion", r"shak|bongo|conga|tamb|cow ?bell|\bcb\b|stick|sangban|dunun|dundun|kenkeni|slap|snap|agogo|cajon|glass|perc|clave|triangle|djembe|woodblock|timbale|cabasa|maraca|guiro|whistle"),
                       ("bass", r"\bbas"), ("pads", r"\bpads?\b|atmos|ambien"), ("strings", r"string|\bstr\b|violin|cell|orchestr"),
                       ("wind", r"brass|flute|sax|horn|trumpet"), ("voices", r"voc|vox|choir|speak|voice"),
                       ("hits", r"\bstabs?|splat|\bhits?\b"), ("effects", r"\bfx\b|effect|noise|sweep|\bsfx\b"),
                       ("chords", r"guitar|strum|chord"), ("synth", r"synth|lead|liquid|sytrus"), ("crash", r"cymbal|\bcym"),
                       ("loops", r"\bdrums?/|beat")]:
            if re.search(pat, joined):
                return k
    return (said and of(said)) or of(p.stem) or next((k for part in reversed(p.parts[:-1]) if (k := of(part))), None) or "other"


def digest(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def meta(folder):
    f = folder / "PACK.json"
    return json.loads(f.read_text()) if f.exists() else {}


def packs():
    for half in ("free", "private"):
        for d in sorted((HOME / half).iterdir()):
            if d.is_dir():
                yield half, d


def files(root):
    # Links inside a pack are followed, so what they point at is copied and not the link.
    for d, dirs, names in __import__("os").walk(root, followlinks=True):
        dirs.sort()
        yield from (pathlib.Path(d) / n for n in sorted(names))


def book():
    """The catalogue as it was last written."""
    f = HOME / "CATALOGUE.csv"
    if not f.exists():
        return {}
    with open(f, newline="") as f:
        return {(r["path"], r["bytes"]): r for r in csv.DictReader(f)}


def known():
    out, old = {}, book()
    for _, d in packs():
        for f in files(d):
            if f.suffix.lower() in AUDIO | {".sf2", ".mid", ".midi"}:
                was = old.get((str(f.relative_to(HOME)), str(f.stat().st_size)), {})
                out[was.get("sha256") or digest(f)] = f
    return out


def add(src, name, info, texts, have, go, log):
    half = "free" if info.get("licence") else "private"
    to = HOME / half / name
    left, twice, count, says = collections.Counter(), 0, collections.Counter(), listed(src)
    for f in files(src):
        ext = f.suffix.lower()
        rel = f.relative_to(src)
        if ext not in AUDIO | {".sf2", ".mid", ".midi"}:
            if TEXT.search(f.name) and ext in {"", ".txt", ".md", ".html"}:
                texts.append(f)
            else:
                left[ext or "none"] += 1
            continue
        h = digest(f)
        # A free copy is worth having even if there is one that nobody knows the owner of.
        if h in have and (half == "private" or "free" in have[h].relative_to(HOME).parts[:1]):
            twice += 1
            log.append(f"SKIP  {f}  is the same as {have[h]}")
            continue
        k = kind(rel, says.get(str(rel), ""))
        dst = to / k / rel
        if dst.exists():
            sys.exit(f"{dst} is there already and is another sound. Give the pack another --name")
        have[h] = dst
        count[k] += 1
        log.append(f"COPY  {f}  ->  {dst.relative_to(HOME)}")
        if go:
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(f, dst)
            if digest(dst) != h:
                sys.exit(f"{dst} didn't arrive whole. Nothing after it was copied")
    if go and count:
        info = {"name": name, "licence": "unknown", "credit": "", "from": str(src), "added": str(datetime.date.today()), **info}
        (to / "PACK.json").write_text(json.dumps(info, indent=2, ensure_ascii=False) + "\n")
        for t in texts:
            dst = to / "LICENCE" / t.name
            dst.parent.mkdir(exist_ok=True)
            shutil.copyfile(t, dst)
    said = ", ".join(f"{count[k]} {k}" for k in KINDS if count[k]) or "nothing new"
    print(f"{half}/{name}: {said}" + (f". {twice} it has already" if twice else "") + (f". Left out: {dict(left)}" if left else ""))


def opened(src, work):
    if src.is_dir():
        return src
    out = pathlib.Path(tempfile.mkdtemp(dir=work))
    tool = {".zip": ["unzip", "-qn", src, "-d", out], ".rar": ["unrar", "x", "-idq", src, f"{out}/"], ".7z": ["7z", "x", "-bd", "-bso0", src, f"-o{out}"]}.get(src.suffix.lower())
    if not tool:
        sys.exit(f"{src} isn't a folder or an archive this can open")
    # unzip answers 1 when it only had something to remark.
    if subprocess.run(tool).returncode > 1:
        sys.exit(f"{src} can't be opened")
    return out


def look(f):
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=sample_rate,channels:format=duration", "-of", "json", f], capture_output=True, text=True)
    try:
        d = json.loads(r.stdout)
        s = d["streams"][0]
        return round(float(d["format"]["duration"]), 2), s["sample_rate"], s["channels"]
    except (KeyError, IndexError, ValueError):
        return "", "", ""


def catalogue():
    old = {k: r for k, r in book().items() if r.get("sha256")}
    rows, table = [], []
    for half, d in packs():
        info, n = meta(d), collections.Counter()
        for f in files(d):
            rel = f.relative_to(HOME)
            if len(rel.parts) < 4 or rel.parts[2] not in KINDS:
                continue
            n[rel.parts[2]] += 1
            bpm = re.search(r"(\d{2,3})\+? ?bpm", str(rel), re.I) or re.search(r"(?:^|/)(\d{2,3})_", str(rel))
            rows.append({"path": str(rel), "bytes": str(f.stat().st_size), "half": half, "pack": d.name, "kind": rel.parts[2],
                         "bpm": bpm[1] if bpm and rel.parts[2] == "loops" else "", "licence": info.get("licence", "unknown")})
        table.append((half, d.name, info, n))
    new = [r for r in rows if (r["path"], r["bytes"]) not in old]
    with ThreadPoolExecutor(4) as pool:
        sounds = [r for r in new if r["kind"] not in ("instruments", "midi")]
        for r, (s, rate, ch) in zip(sounds, pool.map(lambda r: look(HOME / r["path"]), sounds)):
            r.update(seconds=s, rate=rate, channels=ch)
        for r, h in zip(new, pool.map(lambda r: digest(HOME / r["path"]), new)):
            r["sha256"] = h
    for r in rows:
        was = old.get((r["path"], r["bytes"]))
        if was:
            r.update({k: was[k] for k in ("seconds", "rate", "channels", "sha256")})
    with open(HOME / "CATALOGUE.csv", "w", newline="") as f:
        w = csv.DictWriter(f, ["path", "half", "pack", "kind", "seconds", "bpm", "rate", "channels", "bytes", "licence", "sha256"])
        w.writeheader()
        w.writerows(rows)
    all_ = sum((n for *_, n in table), collections.Counter())
    text = [f"# What is in here\n\n{len(rows)} sounds, written {datetime.date.today()} by `tools/sounds.py catalogue`. Every file is in `CATALOGUE.csv`.\n"]
    for half, title in (("free", "Free: the licence is known"), ("private", "Private: nobody knows whose these are, so don't publish songs made with them")):
        text.append(f"\n## {title}\n\n| Pack | Sounds | What | Licence | By |\n|---|---|---|---|---|\n")
        for h, name, info, n in table:
            if h == half:
                what = ", ".join(f"{n[k]} {k}" for k in KINDS if n[k])
                text.append(f"| {name} | {sum(n.values())} | {what} | {info.get('licence', 'unknown')} | {info.get('credit', '')} |\n")
    text.append("\n## By kind\n\n| Kind | Sounds |\n|---|---|\n" + "".join(f"| {k} | {all_[k]} |\n" for k in KINDS if all_[k]))
    (HOME / "CATALOGUE.md").write_text("".join(text))
    print(f"{len(rows)} sounds in the catalogue, {len(new)} of them new")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("do", choices=["add", "inbox", "catalogue"])
    a.add_argument("src", nargs="?", type=pathlib.Path)
    for o in ("name", "licence", "credit", "from", "text"):
        a.add_argument(f"--{o}", dest=o)
    a.add_argument("--execute", action="store_true")
    a = a.parse_args()
    if a.do == "catalogue":
        return catalogue()
    if a.do == "add" and not (a.src and a.src.exists()):
        sys.exit("add needs a folder or an archive that is there")
    todo = [a.src] if a.do == "add" else [p for p in sorted((HOME / "inbox").iterdir()) if p.name[0] != "."]
    log, have = [], known()
    with tempfile.TemporaryDirectory(dir=HOME, prefix=".opening-") as work:
        for src in todo:
            root = opened(src, work)
            info = {k: v for k, v in {"licence": a.licence, "credit": a.credit, "from": getattr(a, "from")}.items() if v}
            name = (a.name if a.do == "add" else None) or (src.name if src.is_dir() else src.stem)
            add(root, name.replace("/", "-"), {**({} if root == src else {"from": str(src)}), **meta(root), **info}, [pathlib.Path(a.text)] if a.text else [], have, a.execute, log)
    if log:
        (HOME / "logs").mkdir(exist_ok=True)
        f = HOME / "logs" / f"changes-{datetime.datetime.now():%Y-%m-%d-%H%M%S}.log"
        f.write_text(("DONE\n" if a.execute else "DRY RUN, nothing was changed\n") + "\n".join(log) + "\n")
        print(f"Every file: {f}")
    if a.execute:
        catalogue()
    else:
        print("Nothing was changed. Add --execute to do it")


if __name__ == "__main__":
    main()
