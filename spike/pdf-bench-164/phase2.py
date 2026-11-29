"""Phase 2 and 3: the seven engines on corpus v2, in nsjail.
Usage: scripts/in-cgroup.sh .bench/venv/bin/python -I phase2.py CORPUS OUT [--twins] [--serial N] [--jobs N]
  --twins     run the twins (the bases of the transforms), the controls of the truth check
  --serial N  one run at a time, on a fixed sample of N quality files: the time for `fast`"""
import json
import random
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # -I leaves our own folder out
import jail  # noqa: E402
from relaxed import RELAXED  # noqa: E402

corpus, out = Path(sys.argv[1]), Path(sys.argv[2])
twins = "--twins" in sys.argv
serial = int(sys.argv[sys.argv.index("--serial") + 1]) if "--serial" in sys.argv else 0
jobs = 1 if serial else int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 8

rows = [json.loads(p.read_text()) for p in sorted((corpus / "files").glob("*.json"))]
if twins:
    rows = [r for r in rows if (corpus / "twins" / f"{r['id']}.pdf").exists()]
if serial:
    quality = [r for r in rows if r["expected"] == "text"]
    rows = random.Random(164).sample(quality, min(serial, len(quality)))
pdf_dir = corpus / ("twins" if twins else "files")
engines = jail.engines(RELAXED)
out.mkdir(parents=True, exist_ok=True)
log_path = out / "runs.jsonl"
done = set()
if log_path.exists():
    for l in open(log_path):
        d = json.loads(l)
        done.add((d["engine"], d["id"]))
jobs_list = [(e, r) for r in rows for e in engines.values() if (e.name, r["id"]) not in done]


def one(job):
    e, r = job
    res = jail.run(e, pdf_dir / f"{r['id']}.pdf")
    d = out / "text" / e.name
    d.mkdir(parents=True, exist_ok=True)
    (d / f"{r['id']}.txt").write_bytes(res.pop("out"))
    return dict(engine=e.name, id=r["id"], **res)


with ThreadPoolExecutor(jobs) as pool, open(log_path, "a") as log:
    for i, row in enumerate(pool.map(one, jobs_list), 1):
        log.write(json.dumps(row) + "\n")
        log.flush()
        if i % 500 == 0:
            print(f"{i}/{len(jobs_list)}", flush=True)
print("done", len(jobs_list))
