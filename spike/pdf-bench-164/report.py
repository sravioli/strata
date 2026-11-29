"""Phase 2 report by rules.md. Usage:
  .bench/venv/bin/python -I report.py CORPUS RUN [--twins TWIN_RUN] [--serial SERIAL_RUN] [--min N] [--json OUT]
RUN, TWIN_RUN and SERIAL_RUN are the OUT folders of phase2.py. --min (default 100) is the minimum of
files for a value; the pilot sets it lower to see each value. Writes Markdown to standard output."""
import json
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # -I leaves our own folder out
import score  # noqa: E402

DIMS = ["producer", "layout", "script", "fonts", "hidden", "geometry", "interactive", "structure",
        "encryption", "size", "damage"]  # the DIMS of gen/build.py
DEFAULT = dict(fonts="standard", hidden="none", geometry="upright", interactive="none", structure="classic",
               encryption="none", size="normal", damage="none")
CONTROL_SCRIPTS = {"en", "de"}


def arg(name, default=None):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


corpus, run = Path(sys.argv[1]), Path(sys.argv[2])
twin_run, serial_run = arg("--twins"), arg("--serial")
minimum = int(arg("--min", 100))
manifest = {r["id"]: r for r in (json.loads(p.read_text()) for p in (corpus / "files").glob("*.json"))}


def runs(folder):
    """{(engine, id): run row}; the last row wins if phase2 ran a pair twice."""
    out = {}
    for l in open(Path(folder) / "runs.jsonl"):
        d = json.loads(l)
        out[(d["engine"], d["id"])] = d
    return out


def text(folder, engine, rid):
    return (Path(folder) / "text" / engine / f"{rid}.txt").read_bytes().decode("utf-8", "replace")


def measure(folder, truth_dir):
    """One row for each run: the dimension values, failed, quality or kept, cpu_ms, peak_mb."""
    rows = []
    for (e, rid), d in sorted(runs(folder).items()):
        r = manifest[rid]
        truth = (truth_dir / f"{rid}.txt").read_text()
        out = text(folder, e, rid)
        exp = "text" if truth_dir.name == "twins" else r["expected"]
        row = dict({k: r[k] for k in DIMS if k in r}, engine=e, id=rid, expected=exp, stop=d["stop"],
                   failed=score.failed(exp, d["stop"], out), cpu_ms=d.get("cpu_ms"), peak_mb=d.get("peak_mb"),
                   wall_ms=d["wall_ms"], pages=r.get("pages"))
        if exp == "text":
            row["quality"] = score.quality(r, truth, out)
        if exp == "damaged":
            row["kept"] = score.kept(truth, out)
        rows.append(row)
    return rows


def med(xs):
    xs = [x for x in xs if x is not None]
    return statistics.median(xs) if xs else None


def f(x, n=3):
    return "-" if x is None else f"{x:.{n}f}"


rows = measure(run, corpus / "files")
engines = sorted({r["engine"] for r in rows})
by_e = defaultdict(list)
for r in rows:
    by_e[r["engine"]].append(r)
result = {}
print(f"# Phase 2 of #164\n\n{len(manifest)} files in the corpus, {len(rows)} runs, minimum {minimum} files a value.\n")
lost = [m for m in manifest.values() if m.get("lost")]
print(f"- {sum(m.get('control', False) and m['kind'] == 'base' for m in manifest.values())} control files (plain, one column, en or de).")
print(f"- {len(lost)} files lost glyphs in TeX (the font has no glyph, so the page does not show the character); "
      "these characters are not in their truth. By script: "
      + ", ".join(f"{k} {v}" for k, v in sorted(Counter(m["script"] for m in lost).items())) + ".")


# Truth check: quarantine.
q = defaultdict(dict)
for r in rows:
    if "quality" in r:
        q[r["id"]][r["engine"]] = r["quality"]
quar = sorted(i for i, s in q.items() if len(s) == len(engines) and max(s.values()) < 0.5)
print(f"\n## Truth check\n\n{len(quar)} quality files where each engine has `quality` below 0.5:\n")
for i in quar:
    r = manifest[i]
    print(f"- {i}: " + ", ".join(f"{k}={r[k]}" for k in DIMS if r.get(k) not in (None, DEFAULT.get(k))),
          f"(best {max(q[i].values()):.2f})")
result["quarantine"] = quar
quarset = set(quar)

# Failure rate, plain share over all files.
fail = {e: {r["id"]: int(r["failed"]) for r in by_e[e]} for e in engines}
ids = sorted(set.intersection(*(set(v) for v in fail.values())))
rate = {e: sum(fail[e][i] for i in ids) / len(ids) for e in engines}
best = min(rate, key=rate.get)
print(f"\n## Failure rate\n\nOver the {len(ids)} files that each engine ran. CI: paired bootstrap, 10,000 samples, "
      f"against `{best}` (the lowest).\n\n| Engine | Rate | Difference | 95 % CI | Within 2 points | Stops |\n|---|---|---|---|---|---|")
within = {}
for e in engines:
    est, lo, hi = score.paired_diff_ci([fail[e][i] for i in ids], [fail[best][i] for i in ids])
    within[e] = "yes" if hi <= 0.02 else ("no" if lo > 0.02 else "owner decides")
    stops = defaultdict(int)
    for r in by_e[e]:
        if r["failed"]:
            stops[r["stop"]] += 1
    print(f"| {e} | {rate[e]:.2%} | {est * 100:+.2f} | [{lo * 100:+.2f}, {hi * 100:+.2f}] | {within[e]} | "
          + ", ".join(f"{k} {v}" for k, v in sorted(stops.items())) + " |")
result["failure"] = dict(rate=rate, within=within)


def agg_table(name, measure_key, exclude=()):
    scores, tables, skipped = {}, {}, set()
    for e in engines:
        rs = [r for r in by_e[e] if measure_key in r and r["id"] not in exclude]
        scores[e], tables[e], sk = score.aggregate(rs, measure_key, DIMS, minimum)
        skipped |= {(d, v, n) for d, v, n in sk}
    print(f"\n## {name}\n\n| Engine | Aggregated |\n|---|---|")
    for e in sorted(engines, key=lambda e: -(scores[e] or 0)):
        print(f"| {e} | {f(scores[e])} |")
    keys = sorted({k for t in tables.values() for k in t}, key=str)
    print(f"\nEach value (mean, files):\n\n| Dimension | Value | n | " + " | ".join(engines) + " |\n|---|---|---|"
          + "---|" * len(engines))
    for k in keys:
        n = next(t[k][1] for t in tables.values() if k in t)
        print(f"| {k[0]} | {k[1]} | {n} | " + " | ".join(f(tables[e].get(k, (None,))[0]) for e in engines) + " |")
    if skipped:
        print(f"\nValues not used (fewer than {minimum} files): "
              + "; ".join(f"{d}={v} ({n})" for d, v, n in sorted({(d, v, n) for d, v, n in skipped}, key=str)))
    return scores


# The quarantine is held aside for a person to examine, not dropped: a file with a true truth counts.
qual = agg_table("Quality (all quality files; the names use this)", "quality")
qual_x = agg_table("Quality with the quarantine left out (for comparison)", "quality", quarset)
kept = {e: med([r["kept"] for r in by_e[e] if "kept" in r]) for e in engines}
print("\n## Kept (damaged files)\n\n| Engine | Median kept | Mean kept | Files |\n|---|---|---|---|")
for e in sorted(engines, key=lambda e: -(kept[e] or 0)):
    ks = [r["kept"] for r in by_e[e] if "kept" in r]
    print(f"| {e} | {f(kept[e])} | {f(statistics.fmean(ks) if ks else None)} | {len(ks)} |")
print("\n## Resources (all runs, parallel)\n\n| Engine | Median cpu_ms | Median peak_mb | Max peak_mb |\n|---|---|---|---|")
for e in engines:
    pk = [r["peak_mb"] for r in by_e[e] if r["peak_mb"] is not None]
    print(f"| {e} | {f(med([r['cpu_ms'] for r in by_e[e]]), 1)} | {f(med(pk), 1)} | {f(max(pk) if pk else None, 1)} |")
result.update(quality=qual, quality_without_quarantine=qual_x, kept=kept)

ms = {}
if serial_run:
    srows = runs(serial_run)
    print("\n## Time (serial run)\n\n| Engine | Median ms_page | Files |\n|---|---|---|")
    for e in engines:
        xs = [d["wall_ms"] / manifest[i]["pages"] for (en, i), d in srows.items()
              if en == e and manifest[i].get("pages")]
        ms[e] = med(xs)
    for e in sorted(engines, key=lambda e: ms[e] or 1e18):
        print(f"| {e} | {f(ms[e], 1)} | {sum(1 for (en, _) in srows if en == e)} |")
    result["ms_page"] = ms

# Names and default, by rules.md.
ELIGIBLE = ("poppler", "pdfium", "mupdf")  # another engine takes a name only after a new decision of the owner
best_of = dict(accurate=lambda es: max(es, key=lambda e: qual[e] or 0),
               robust=lambda es: max(es, key=lambda e: kept[e] or 0))
if ms:
    best_of["fast"] = lambda es: min(es, key=lambda e: ms[e] or 1e18)
keep = [e for e in engines if within[e] != "no"]
default = max(keep, key=lambda e: qual[e] or 0)
names = {n: fn(engines) for n, fn in best_of.items()}
names_el = {n: fn([e for e in engines if e in ELIGIBLE]) for n, fn in best_of.items()}
print("\n## Names and default\n\n| Name | Best of all engines | Best of Poppler, PDFium, MuPDF |\n|---|---|---|")
for n in best_of:
    print(f"| `{n}` | {names[n]} | {names_el[n]} |")
print(f"\n- Engines within 2 points of the lowest failure rate: {', '.join(keep)}.")
print(f"- Default (the highest quality of those): {default}.")
owner = [f"`{n}` goes to {names[n]}, which is not Poppler, PDFium or MuPDF: it takes the name only after a new "
         f"decision of the owner; of the three, {names_el[n]}" for n in best_of if names[n] != names_el[n]]
owner += [f"the CI of {e} includes the 2-point limit" for e in keep if within[e] == "owner decides"]
wins = Counter(names_el.values())
owner += [f"{e} wins {', '.join(f'`{n}`' for n in names_el if names_el[n] == e)} among the three: one engine wins two "
          "names" for e, k in wins.items() if k > 1]
if default not in ELIGIBLE:
    owner.append(f"the default {default} is not Poppler, PDFium or MuPDF")
print("\nDecisions for the owner:\n\n" + ("\n".join(f"- {x}." for x in owner) if owner else "- None."))
result.update(names=names, names_eligible=names_el, default=default, owner=owner)

# Twins: the controls of the truth check.
if twin_run:
    trows = measure(twin_run, corpus / "twins")
    print("\n## Twins (each base before its transform, against its own truth)\n\n| Transform | n | "
          + " | ".join(engines) + " |\n|---|---|" + "---|" * len(engines))
    g = defaultdict(lambda: defaultdict(list))
    for r in trows:
        g["/".join(manifest[r["id"]]["transform"])][r["engine"]].append(r["quality"])
    for t in sorted(g):
        n = max(len(v) for v in g[t].values())
        print(f"| {t} | {n} | " + " | ".join(f(statistics.fmean(g[t][e]) if g[t][e] else None) for e in engines) + " |")

# Control cells: one column, Latin script, every other value at its default. A twin is the base
# before its transform, so its transform dimension is at its default too.
def plain(m, twin):
    skip = m["transform"][0] if twin else None
    return (m["kind"] == "base" and (twin or "transform" not in m) and m["layout"] == "1col"
            and m["script"] in CONTROL_SCRIPTS
            and all(m.get(k) == v for k, v in DEFAULT.items() if k not in ("structure", skip)))


ctrl = defaultdict(lambda: defaultdict(list))
for rs, twin in [(rows, False)] + ([(trows, True)] if twin_run else []):
    for r in rs:
        m = manifest[r["id"]]
        if "quality" in r and plain(m, twin):
            ctrl[m.get("via", m["producer"]) if twin else m["producer"]][r["engine"]].append(r["quality"])
print("\n## Control cells (1col, en or de, every other value at its default; about 1.0 expected)\n\n"
      "Plain files and twins.\n\n| Producer | n | " + " | ".join(engines) + " |\n|---|---|" + "---|" * len(engines))
for p in sorted(ctrl):
    n = max(len(v) for v in ctrl[p].values())
    print(f"| {p} | {n} | " + " | ".join(f(statistics.fmean(ctrl[p][e]) if ctrl[p][e] else None) for e in engines) + " |")

if arg("--json"):
    Path(arg("--json")).write_text(json.dumps(result, indent=1, default=str))
