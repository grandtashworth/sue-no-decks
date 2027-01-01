#!/usr/bin/env python3
"""Lays everything out as it will be on a Linux system, in two trees of the same shape.

    tools/package.py                    says what it would do
    tools/package.py --execute          does it
    tools/package.py --execute --deb    and makes the packages

  <out>/sue-no-decks/usr/...            may be given to anybody: every licence in it is known
  <out>/sue-no-decks-private/usr/...    only for the person's own computers

The program finds what is beside it (usr/bin -> usr/lib/sue-no-decks, usr/share/sue-no-decks), so a
tree runs where it stands. Files are linked, not copied, where that is possible, so it takes no room.
"""
import argparse, json, os, shutil, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
DATA = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share") / "sue-no-decks"
p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("--execute", action="store_true")
p.add_argument("--deb", action="store_true")
p.add_argument("--out", type=Path, default=HERE.parent / "sue-no-decks-package")
p.add_argument("--extra", type=Path, help="more for the private tree: a folder with lib/ and share/")
a = p.parse_args()
OPEN = ("CC0", "CC-BY", "Public domain", "MIT", "GPL")
public, private = a.out / "sue-no-decks", a.out / "sue-no-decks-private"
plan, wrong = [], []


def put(src, dst, mode=None):
    if src.is_file():
        plan.append((src, dst, mode))
    elif src.is_dir():
        plan.extend((f, dst / f.relative_to(src), mode) for f in sorted(src.rglob("*")) if f.is_file())
    else:
        wrong.append(f"{src} isn't there")


share, lib = Path("usr/share/sue-no-decks"), Path("usr/lib/sue-no-decks")
for b in ("sue-no-decks", "sue-no-decks-ear", "sue-no-decks-plug"):
    put(HERE / "target/release" / b, public / "usr/bin" / b, 0o755)
put(HERE / "packaging/sue-no-decks.desktop", public / "usr/share/applications/sue-no-decks.desktop")
put(HERE / "packaging/sue-no-decks.png", public / "usr/share/icons/hicolor/256x256/apps/sue-no-decks.png")
doc = public / "usr/share/doc/sue-no-decks"
put(HERE / "LICENSE", doc / "copyright")
put(HERE / "README.md", doc / "README.md")
put(HERE / "CHANGELOG.md", doc / "changelog.md")
for f in [*(HERE / "assets/fonts").glob("OFL-*.txt"), HERE / "assets/fonts/LICENSE-dejavu.txt", *(HERE / "assets/models").glob("LICENSE*")]:
    put(f, doc / f.name)
put(DATA / "models", public / share / "models")
# The studio, for A RECORDING on MAKE A SONG: acestep.cpp and the ACE-Step models, all MIT.
studio = DATA / "studio"
if (studio / "bin").is_dir():
    for f in sorted((studio / "bin").iterdir()):
        put(f, public / lib / "studio" / f.name, 0o755)
    put(studio / "models", public / share / "studio")
    put(studio / "LICENSE", doc / "LICENSE-acestep.cpp")
put(HERE / "sounds/CREDITS.md", public / share / "sounds/CREDITS.md")
put(HERE / "sounds/MOODS.json", public / share / "sounds/MOODS.json")
for pack in sorted((HERE / "sounds/free").iterdir()):
    about = json.loads((pack / "PACK.json").read_text())
    known = str(about.get("licence", "")).startswith(OPEN)
    if not known:
        wrong.append(f"{pack.name}: its licence isn't one that may be passed on, so it goes to the private tree")
    put(pack, (public if known else private) / share / "sounds/free" / pack.name)
put(HERE / "sounds/world", private / share / "sounds/world")
put(HERE / "sounds/private", private / share / "sounds/private")
put(DATA / "plugins", private / lib / "plugins")
if a.extra:
    for kind, to in (("lib", lib), ("share", share)):
        if (a.extra / kind).is_dir():
            put(a.extra / kind, private / to)

size = lambda tree: sum(s.stat().st_size for s, d, _ in plan if tree in d.parents) / 1e6
log = [f"{'Made' if a.execute else 'Would make'} {t.name}: {sum(t in d.parents for _, d, _ in plan)} files, {size(t):.0f} MB" for t in (public, private)]
log += [f"NOTE {w}" for w in wrong]
print("\n".join(log))
if not a.execute:
    sys.exit(print("Nothing was changed. Do it with --execute"))
done = 0
for s, d, mode in plan:
    s = s.resolve()
    if d.exists():
        if d.stat().st_ino == s.stat().st_ino or (d.stat().st_size, int(d.stat().st_mtime)) == (s.stat().st_size, int(s.stat().st_mtime)):
            continue
        d.unlink()
    d.parent.mkdir(parents=True, exist_ok=True)
    try:
        # A program is copied: its file is written anew by the next build.
        if mode:
            raise OSError
        os.link(s, d)
    except OSError:
        shutil.copy2(s, d)
    if mode:
        d.chmod(mode)
    done += 1
# What is no longer wanted is only named, never deleted.
wanted = {d for _, d, _ in plan}
for t in (public, private):
    log += [f"LEFT OVER {f}" for f in t.rglob("*") if f.is_file() and f not in wanted and "DEBIAN" not in f.parts]
version = next(l.split('"')[1] for l in (HERE / "Cargo.toml").read_text().splitlines() if l.startswith("version"))
for t, text, needs in (
    (public, "A one-window audio desk", "libc6, ffmpeg, libasound2t64, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0"),
    (private, "Sounds, plugins and notes for one person's own computers. Not to be passed on", f"sue-no-decks (>= {version})"),
):
    c = t / "DEBIAN/control"
    c.parent.mkdir(parents=True, exist_ok=True)
    c.write_text(f"Package: {t.name}\nVersion: {version}\nSection: sound\nPriority: optional\nArchitecture: amd64\nMaintainer: Sue-No-Decks <noreply@localhost>\n"
                 f"Installed-Size: {int(size(t) * 1000)}\nDepends: {needs}\nDescription: {text}\n")
    if a.deb:
        subprocess.run(["dpkg-deb", "--root-owner-group", "-Zzstd", "-z3", "--build", str(t), str(a.out / f"{t.name}_{version}_amd64.deb")], check=True)
log.append(f"{done} files new or changed")
(a.out / f"changes-{time.strftime('%Y-%m-%d-%H%M%S')}.log").write_text("\n".join(log + [f"{s} -> {d}" for s, d, _ in plan]) + "\n")
print("\n".join(log[len(wrong) + 2:][-12:]))
