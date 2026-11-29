"""Phase 1, step 1: each engine on a small PDF with the exact limits of the worker. Where it fails,
relax one limit at a time by the smallest step of a ladder, and print the smallest set that works.
Run in a delegated cgroup: scripts/in-cgroup.sh .bench/venv/bin/python -I probe.py FILE.pdf"""
import dataclasses
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # -I leaves our own folder out
import jail  # noqa: E402

LADDER = {"pids": [2, 4, 8, 16, 32, 64, 128], "nofile": [32, 64, 128, 256, 1024], "as_factor": [4, 8, 16, 32]}


def works(e, pdf):
    r = jail.run(e, pdf)
    return r["stop"] == "ok" and b"alpha" in r["out"], r


def smallest(e, pdf):
    ok, r = works(e, pdf)
    if ok:
        return e.limits, r, []
    # One limit at a time, each other limit at its largest step: find which limits matter.
    top = jail.Limits(**{k: v[-1] for k, v in LADDER.items()})
    ok, r = works(dataclasses.replace(e, limits=top), pdf)
    if not ok:
        return None, r, ["fails even with the largest ladder"]
    lim, notes = top, []
    for k, steps in LADDER.items():
        for v in steps:
            trial = dataclasses.replace(lim, **{k: v})
            if works(dataclasses.replace(e, limits=trial), pdf)[0]:
                lim = trial
                break
    ok, r = works(dataclasses.replace(e, limits=lim), pdf)
    for k in LADDER:
        if getattr(lim, k) != getattr(jail.EXACT, k):
            notes.append(f"{k}: {getattr(jail.EXACT, k)} -> {getattr(lim, k)}")
    return lim, r, notes


if __name__ == "__main__":
    pdf = sys.argv[1]
    names = sys.argv[2:] or list(jail.engines())
    for name, e in jail.engines().items():
        if name not in names:
            continue
        ok, r = works(e, pdf)
        print(f"== {name}: exact limits -> {r['stop']} (exit {r['code']}), "
              f"{r['wall_ms']:.0f} ms, {r['peak_mb']} MB, out {r['out'][:40]!r}", flush=True)
        if not ok:
            lim, r2, notes = smallest(e, pdf)
            print(f"   smallest relaxation: {notes} -> {r2['stop']}, {r2['wall_ms']:.0f} ms, {r2['peak_mb']} MB", flush=True)
            if lim:
                print("   " + json.dumps(dataclasses.asdict(lim)), flush=True)
