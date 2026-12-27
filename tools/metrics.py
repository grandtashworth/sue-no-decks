#!/usr/bin/env python3
"""What this project can say about itself, as JSON, or with --say for a person. It only reads.

The desk itself reports nothing about anybody: these numbers are GitHub's own counts for the
repository (through `gh`, as its owner) and what is on this computer.
"""
import csv, json, pathlib, re, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent


def gh(path):
    try:
        r = subprocess.run(["gh", "api", f"repos/{{owner}}/{{repo}}/{path}".rstrip("/")], capture_output=True, text=True, timeout=20, cwd=ROOT)
        return json.loads(r.stdout) if r.returncode == 0 else None
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return None


def rows():
    def row(part, message, metrics, status="ok"):
        return {"part": part, "status": status, "message": message, "metrics": metrics, "why": {"group": "Program", "project": "sue-no-decks"}}

    views, repo, releases, runs = gh("traffic/views"), gh(""), gh("releases"), gh("actions/runs?per_page=20&branch=main&status=completed")
    if views is not None:
        yield row("visits", f"{views['uniques']} people looked at the GitHub page in 14 days", {"visits": views["count"], "people": views["uniques"]})
    if releases is not None and repo is not None:
        got = [sum(a["download_count"] for a in r["assets"]) for r in releases]
        yield row("use", f"{sum(got)} downloads, ours included, {got[0] if got else 0} of the newest version, {repo['stargazers_count']} stars",
                  {"downloads": sum(got), "newest": got[0] if got else 0, "stars": repo["stargazers_count"]})
        # GitHub counts pull requests as issues.
        n = repo["open_issues_count"]
        yield row("errors", f"{n} open problems on GitHub", {"open": n}, "warn" if n else "ok")
    if runs is not None:
        done = [r["conclusion"] == "success" for r in runs["workflow_runs"]]
        good = not done or done[0]
        yield row("checks", f"{sum(done)} of the last {len(done)} builds passed, the newest {'too' if good else 'did not'}", {"fine": sum(done), "of": len(done)}, "ok" if good else "crit")
    if None in (views, repo, releases, runs):
        yield row("github", "GitHub didn't answer everything, so some numbers are missing", {}, "warn")
    book = ROOT / "sounds" / "CATALOGUE.csv"
    if book.exists():
        with open(book, newline="") as f:
            half = [r["half"] for r in csv.DictReader(f)]
        yield row("sounds", f"{len(half)} sounds here, {half.count('free')} with a known licence", {"all": len(half), "free": half.count("free")})
    want = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
    # Every Claude session keeps one with "mcp" behind it, and those have no window.
    up = subprocess.run(["pgrep", "-ax", "sue-no-decks"], capture_output=True, text=True).stdout.splitlines()
    up = sum(" mcp" not in u for u in up)
    yield row("running", f"{up} copies of the desk open here. The source is at {want}", {"open": up})


out = {"t": int(time.time()), "rows": list(rows())}
print("\n".join(f"{r['part']:8} {r['message']}" for r in out["rows"]) if "--say" in sys.argv else json.dumps(out))
