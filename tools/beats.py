#!/usr/bin/env python3
"""Fills the drawer BEATS: finished beats of every kind in a family, made by the desk itself from sounds
that ask for nothing, not even a name. As FLAC, which is half as big and just as good.

    tools/beats.py "HIP HOP" [--many 4]             says what it would do
    tools/beats.py "HIP HOP" [--many 4] --execute   does it

Beats that are there already are only replaced with --again.
"""
import argparse, os, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("family"); p.add_argument("--many", type=int, default=4)
p.add_argument("--execute", action="store_true"); p.add_argument("--again", action="store_true")
p.add_argument("--desk", type=Path, default=HERE / "target/release/sue-no-decks")
a = p.parse_args()
to = HERE / "sounds/beats" / a.family
have = sorted(to.glob("*.flac"))
print(f"{a.many} beats of every kind of {a.family} go to {to}. There are {len(have)} files now.")
if have and not a.again:
    sys.exit("They stay as they are. --again makes them new.")
if not a.execute:
    sys.exit("Nothing done. Add --execute.")
to.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(dir=to.parent, prefix=".new-") as t:
    subprocess.run(["nice", "-n", "5", a.desk, "beats", a.family, t, str(a.many)], check=True)
    made = Path(t) / a.family
    def pack(w):
        subprocess.run(["/usr/bin/ffmpeg", "-v", "error", "-i", w, "-sample_fmt", "s32", "-bits_per_raw_sample", "24", w.with_suffix(".flac")], check=True)
        w.unlink()
    with ThreadPoolExecutor(4) as x:
        list(x.map(pack, sorted(made.glob("*.wav"))))
    # The old ones go only once all of the new ones are there.
    if to.exists():
        shutil.rmtree(to)
    os.replace(made, to)
print(f"{len(list(to.glob('*.flac')))} files, {sum(f.stat().st_size for f in to.glob('*')) >> 20} MB")
