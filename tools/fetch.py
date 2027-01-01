#!/usr/bin/env python3
"""Download free packs of sounds, and keep the originals and the credits.

  tools/fetch.py add github OWNER/REPO --name NAME --credit WHO     note a pack from GitHub
  tools/fetch.py add archive ITEM --name NAME [--credit WHO]        note one from archive.org
  tools/fetch.py get [NAME ...]                                     download what isn't here yet
  tools/fetch.py check [NAME ...]                                   hold GitHub's archives against its checksums
  tools/fetch.py credits                                            write CREDITS.md again

`add` asks the site for the licence, and refuses a pack without one that allows songs to be sold.
`get` only says what it would do until you add --execute. Originals go in sounds/raw as they came,
and stay on this computer. GitHub's archives can differ from what is in the repository: one with
`* text eol=crlf` in .gitattributes gets a byte more for every byte 0A, which turns a recording to
noise. So the recordings are checked, and wrong ones are fetched one by one. The archive as it came
is kept beside the good one, with `.damaged` behind its name.
"""
import argparse, base64, hashlib, io, json, pathlib, re, subprocess, sys, tarfile, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor

HOME = pathlib.Path(__file__).resolve().parent.parent / "sounds"
LIST = HOME / "sources.json"
# No NC (no selling) and no ND (no changing): a sound in a song is both.
FINE = {"CC0-1.0": "CC0 1.0", "CC-BY-4.0": "CC-BY 4.0", "CC-BY-SA-4.0": "CC-BY-SA 4.0", "Unlicense": "Unlicense"}
KEEP = re.compile(r"\.(wav|flac|aiff?|zip|7z|rar|sf2|txt|md)$", re.I)


def ask(url):
    r = urllib.request.Request(url, headers={"User-Agent": "sound-fetch"})
    with urllib.request.urlopen(r, timeout=60) as f:
        return json.load(f)


def gh(path):
    r = subprocess.run(["gh", "api", path], capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"GitHub: {r.stderr.strip()}")
    return json.loads(r.stdout)


def licence_url(u):
    """CC0 1.0, CC-BY 3.0 and so on, from the address of a licence. None if it isn't one we take."""
    if re.search(r"publicdomain/(zero|mark)/1\.0", u or ""):
        return "CC0 1.0" if "zero" in u else "Public domain"
    m = re.search(r"licenses/(by|by-sa)/(\d\.\d)", u or "")
    return f"CC-{m[1].upper()} {m[2]}" if m else None


def from_text(repo):
    """Some repositories have a licence GitHub doesn't recognise. Read what it says."""
    r = subprocess.run(["gh", "api", f"repos/{repo}/license", "--jq", ".content"], capture_output=True, text=True)
    t = base64.b64decode(r.stdout or b"").decode(errors="replace")[:1500]
    if re.search(r"non-?commercial|no-?deriv", t, re.I):
        return None
    m = re.search(r"Attribution(-Share ?Alike)? (\d\.\d)", t, re.I) or re.search(r"samples: CC BY(-SA)?()\b", t)
    return m and f"CC-BY{'-SA' if m[1] else ''} {m[2]}".strip()


def add(a, packs):
    if any(p["name"] == a.name for p in packs):
        sys.exit(f"{a.name} is in the list already")
    if a.kind == "github":
        r = gh(f"repos/{a.id}")
        spdx = (r["license"] or {}).get("spdx_id")
        lic = FINE.get(spdx) or from_text(a.id)
        if not lic:
            sys.exit(f"{a.id}: licence {spdx}. Not taken")
        sha = gh(f"repos/{a.id}/commits/{r['default_branch']}")["sha"]
        p = {"licence": lic, "page": f"https://github.com/{a.id}", "files": [
            {"url": f"https://codeload.github.com/{a.id}/tar.gz/{sha}", "as": f"{a.id.split('/')[1]}-{sha[:10]}.tar.gz"}]}
    else:
        d = ask(f"https://archive.org/metadata/{a.id}")
        lic = licence_url(d["metadata"].get("licenseurl"))
        if not lic:
            sys.exit(f"{a.id}: licence {d['metadata'].get('licenseurl')}. Not taken")
        who = d["metadata"].get("creator", "")
        a.credit = a.credit or (", ".join(who) if isinstance(who, list) else who)
        files = [f for f in d["files"] if f["source"] == "original" and KEEP.search(f["name"])]
        p = {"licence": lic, "page": f"https://archive.org/details/{a.id}", "files": [
            {"url": f"https://archive.org/download/{a.id}/{urllib.parse.quote(f['name'])}", "as": f["name"], "bytes": int(f.get("size", 0))} for f in files]}
        if not files:
            sys.exit(f"{a.id}: no sounds in it")
    if not a.credit:
        sys.exit("Say who made it, with --credit")
    packs.append({"name": a.name, "credit": a.credit, **p})
    print(f"{a.name}: {p['licence']}, {len(p['files'])} files")


def one(p, go):
    """Download one pack. A half download is thrown away, never kept under its real name."""
    said = []

    def fetch(f):
        dst = (HOME / "raw" / p["name"] / f["as"]).resolve()
        if not dst.is_relative_to(HOME / "raw" / p["name"]):
            return f"{p['name']}: {f['as']} would go outside its folder"
        if dst.exists():
            if not f.get("sha256"):
                with open(dst, "rb") as h:
                    f["sha256"], f["bytes"] = hashlib.file_digest(h, "sha256").hexdigest(), dst.stat().st_size
            return None
        if not go:
            said.append(f["as"])
            return None
        dst.parent.mkdir(parents=True, exist_ok=True)
        part = dst.with_name(dst.name + ".part")
        r = subprocess.run(["curl", "-fsSL", "--retry", "4", "--retry-delay", "5", "-A", "sound-fetch", "-o", part, f["url"]], capture_output=True, text=True)
        if r.returncode:
            part.unlink(missing_ok=True)
            return f"{p['name']}: FAILED {f['as']}: {r.stderr.strip()[-150:]}"
        with open(part, "rb") as h:
            f["sha256"], f["bytes"] = hashlib.file_digest(h, "sha256").hexdigest(), part.stat().st_size
        part.rename(dst)
        said.append(f"{f['as']} ({f['bytes'] >> 20} MB)")
        return None

    # A few at a time: archive.org takes seconds to answer for each.
    with ThreadPoolExecutor(4) as pool:
        wrong = [w for w in pool.map(fetch, p["files"]) if w]
    if wrong:
        return wrong[0]
    return f"{p['name']}: " + (f"{len(said)} files, {', '.join(said[:3])}" if said else "here already")


SOUND = re.compile(r"\.(wav|flac|aiff?|ogg|mp3|sf2)$", re.I)


def blob(b):
    return hashlib.sha1(b"blob %d\0" % len(b) + b).hexdigest()


def whole(p, go):
    """Make sure the recordings in a pack from GitHub are the ones its maker put there."""
    said = []
    for f in p["files"]:
        m = re.match(r"https://codeload\.github\.com/([^/]+/[^/]+)/tar\.gz/([0-9a-f]{40})$", f["url"])
        src = HOME / "raw" / p["name"] / f["as"]
        if not m or not src.exists():
            continue
        tree = gh(f"repos/{m[1]}/git/trees/{m[2]}?recursive=1")
        want = {x["path"]: x["sha"] for x in tree["tree"] if x["type"] == "blob" and SOUND.search(x["path"])}
        wrong, seen = [], 0
        with tarfile.open(src) as t:
            for e in t:
                path = e.name.partition("/")[2]
                if e.isfile() and path in want:
                    seen += 1
                    if blob(t.extractfile(e).read()) != want[path]:
                        wrong.append(path)
        if not wrong:
            said.append(f"{seen} recordings right" + (", the list was cut short" if tree["truncated"] else ""))
            continue
        said.append(f"{len(wrong)} of {seen} recordings DAMAGED in the archive")
        if not go:
            continue

        def fetch(path):
            url = f"https://raw.githubusercontent.com/{m[1]}/{m[2]}/{urllib.parse.quote(path)}"
            r = subprocess.run(["curl", "-fsSL", "--retry", "4", "--retry-delay", "5", "-A", "sound-fetch", url], capture_output=True)
            return path, r.stdout if r.returncode == 0 and blob(r.stdout) == want[path] else None

        part = src.with_name(src.name + ".part")
        # A few at a time, so a big pack never has to fit in memory.
        good, bad = {}, []
        with ThreadPoolExecutor(6) as pool, tarfile.open(src) as old, tarfile.open(part, "w:gz", compresslevel=1) as new:
            todo = set(wrong)
            names = [e for e in old if e.isfile()]
            for i in range(0, len(names), 60):
                few = names[i:i + 60]
                good = dict(pool.map(fetch, [q for e in few if (q := e.name.partition("/")[2]) in todo]))
                for e in few:
                    path = e.name.partition("/")[2]
                    data = good[path] if path in good else old.extractfile(e).read()
                    if data is None:
                        bad.append(path)
                        continue
                    e.size = len(data)
                    new.addfile(e, io.BytesIO(data))
        if bad:
            part.unlink()
            said.append(f"FAILED to fetch {len(bad)} of them, such as {bad[0]}")
            continue
        src.rename(src.with_name(src.name + ".damaged"))
        part.rename(src)
        with open(src, "rb") as h:
            f["sha256"], f["bytes"] = hashlib.file_digest(h, "sha256").hexdigest(), src.stat().st_size
        said.append("fetched again one by one, all right now")
    return f"{p['name']}: {', '.join(said)}" if said else None


def credits(packs):
    # Those that tools/real.py made have the same facts in a list of their own.
    real = HOME / "real.json"
    packs = packs + [p for p in (json.loads(real.read_text()) if real.exists() else []) if p["name"] not in {q["name"] for q in packs}]
    text = ["# Credits\n\nThe sounds these people recorded and gave away. The desk doesn't come with them: `tools/fetch.py get --execute`\ndownloads them from their makers.\n\n",
            "CC-BY and CC-BY-SA ask for the maker's name wherever the sounds are used, so put it with a song you publish.\n\n| Pack | By | Licence |\n|---|---|---|\n"]
    text += [f"| [{p['name']}]({p.get('page') or p['from']}) | {p['credit']} | {p['licence']} |\n" for p in sorted(packs, key=lambda p: p["name"].lower())]
    (HOME / "CREDITS.md").write_text("".join(text))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="do", required=True)
    n = sub.add_parser("add")
    n.add_argument("kind", choices=["github", "archive"])
    n.add_argument("id")
    n.add_argument("--name", required=True)
    n.add_argument("--credit")
    g = sub.add_parser("get")
    g.add_argument("names", nargs="*")
    g.add_argument("--execute", action="store_true")
    c = sub.add_parser("check")
    c.add_argument("names", nargs="*")
    c.add_argument("--execute", action="store_true")
    sub.add_parser("credits")
    a = ap.parse_args()
    packs = json.loads(LIST.read_text()) if LIST.exists() else []
    bad = False
    if a.do == "add":
        add(a, packs)
    elif a.do == "get":
        with ThreadPoolExecutor(3) as pool:
            for line in pool.map(lambda p: one(p, a.execute), [p for p in packs if not a.names or p["name"] in a.names]):
                print(line, flush=True)
                bad |= "FAILED" in line or "outside" in line
        if a.execute:
            for p in packs:
                if (not a.names or p["name"] in a.names) and any("codeload" in f["url"] for f in p["files"]) and not p.get("checked"):
                    line = whole(p, True) or ""
                    print(line, flush=True)
                    p["checked"] = "FAILED" not in line
                    bad |= "FAILED" in line
        if not a.execute:
            print("Nothing was downloaded. Add --execute to do it")
            return
    elif a.do == "check":
        with ThreadPoolExecutor(3) as pool:
            for line in pool.map(lambda p: whole(p, a.execute), [p for p in packs if not a.names or p["name"] in a.names]):
                if line:
                    print(line, flush=True)
                    bad |= "FAILED" in line or ("DAMAGED" in line and not a.execute)
        if not a.execute:
            sys.exit(bad)
    LIST.write_text(json.dumps(packs, indent=1, ensure_ascii=False) + "\n")
    credits(packs)
    sys.exit(bad)


if __name__ == "__main__":
    main()
