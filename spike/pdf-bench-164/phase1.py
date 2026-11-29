"""Phase 1, step 2: the seven engines on the 108 files of #104, to measure how often two engines
disagree. That share sets the size of the corpus of phase 2.
Usage: scripts/in-cgroup.sh .bench/venv/bin/python -I phase1.py OLD_BENCH_DIR FIXTURES OUT"""
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # -I leaves our own folder out
import jail  # noqa: E402
from relaxed import RELAXED  # noqa: E402

old, fixtures, out = map(Path, sys.argv[1:4])
FIXTURE_EXPECTED = {"two-pages": "text", "owner-password": "text", "user-password": "reject",
                    "scan-no-text": "notext", "broken": "damaged", "report": "damaged"}
files = []
for tier in ("generated", "public", "mutated"):
    for p in sorted((old / "corpus" / tier).glob("*.pdf")):
        files.append(dict(tier=tier, file=p.name, path=str(p),
                          expected={"mutated": "damaged"}.get(tier, "text")))
for p in sorted(fixtures.glob("*.pdf")):
    files.append(dict(tier="fixtures", file=p.name, path=str(p), expected=FIXTURE_EXPECTED[p.stem]))

engines = jail.engines(RELAXED)
jobs = [(e, f) for f in files for e in engines.values()]
out.mkdir(parents=True, exist_ok=True)


def one(job):
    e, f = job
    r = jail.run(e, f["path"])
    d = out / "text" / e.name
    d.mkdir(parents=True, exist_ok=True)
    (d / (f["tier"] + "__" + f["file"] + ".txt")).write_bytes(r.pop("out"))
    return dict(engine=e.name, **{k: f[k] for k in ("tier", "file", "expected")}, **r)


with ThreadPoolExecutor(8) as pool, open(out / "runs.jsonl", "w") as log:
    for i, row in enumerate(pool.map(one, jobs), 1):
        log.write(json.dumps(row) + "\n")
        if i % 100 == 0:
            print(f"{i}/{len(jobs)}", flush=True)
print("done", len(jobs))
