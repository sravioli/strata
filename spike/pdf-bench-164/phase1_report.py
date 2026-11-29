"""Phase 1 report: outcomes per engine, the share of files where two engines disagree on failure,
and the corpus size that this share needs. Usage: python -I phase1_report.py OUT"""
import itertools
import json
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # -I leaves our own folder out
import score  # noqa: E402

out = Path(sys.argv[1])
old = Path(sys.argv[2]) if len(sys.argv) > 2 else None
rows = [json.loads(l) for l in open(out / "runs.jsonl")]
fail = defaultdict(dict)
by_engine = defaultdict(list)
for r in rows:
    text = (out / "text" / r["engine"] / (r["tier"] + "__" + r["file"] + ".txt")).read_text(errors="replace")
    r["failed"] = score.failed(r["expected"], r["stop"], text)
    if old and r["tier"] == "generated":
        truth = (old / "corpus/generated" / r["file"].replace(".pdf", ".txt")).read_text()
        meta = json.loads((old / "corpus/generated" / r["file"].replace(".pdf", ".json")).read_text())
        r["quality"] = score.sim(truth, text) if meta.get("ordered", True) else score.f1(truth, text)
    fail[r["engine"]][(r["tier"], r["file"])] = r["failed"]
    by_engine[r["engine"]].append(r)
engines = sorted(fail)
files = sorted(next(iter(fail.values())))

print("| engine | failed | stops | median ms (all) | median MB | max MB | mean quality (generated) |")
print("|---|---|---|---|---|---|---|")
for e in engines:
    rs = by_engine[e]
    stops = defaultdict(int)
    for r in rs:
        stops[r["stop"]] += 1
    q = [r["quality"] for r in rs if "quality" in r]
    print(f"| {e} | {sum(r['failed'] for r in rs)}/{len(rs)} | {dict(stops)} | "
          f"{statistics.median(r['wall_ms'] for r in rs):.0f} | {statistics.median(r['peak_mb'] for r in rs):.1f} | "
          f"{max(r['peak_mb'] for r in rs):.0f} | {statistics.fmean(q):.3f} |" if q else "")

print("\n| pair | discordant share | rate difference | n for a 95 % CI of +/- 1 point |")
print("|---|---|---|---|")
worst = 0.0
for a, b in itertools.combinations(engines, 2):
    xa, xb = [fail[a][f] for f in files], [fail[b][f] for f in files]
    disc = sum(x != y for x, y in zip(xa, xb)) / len(files)
    diff = (sum(xa) - sum(xb)) / len(files)
    n = math.ceil(1.96 ** 2 * max(disc - diff ** 2, 1e-9) / 0.01 ** 2)
    worst = max(worst, disc)
    print(f"| {a} / {b} | {disc:.3f} | {diff:+.3f} | {n} |")
print(f"\nLargest discordant share: {worst:.3f}. n for it: {math.ceil(1.96 ** 2 * worst / 0.01 ** 2)}.")
