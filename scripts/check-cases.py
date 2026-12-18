#!/usr/bin/env python3
"""Checks that the case file is the output of the model (tech design 0078, ADR 0018).

Runs `lake exe document-cases` in DIR/lean, and compares its output byte for byte with the case
file. A difference fails the check, and names the file and the command that writes it.

Usage: check-cases.py [--root DIR] [--cases FILE]   (FILE defaults to DIR/lean/cases/document.json)
Exit code 1 when the file differs, 0 when it is the output of the model.
"""

import argparse
import pathlib
import subprocess
import sys


def check(root, cases):
    out = subprocess.run(["lake", "exe", "document-cases"], cwd=root / "lean", capture_output=True)
    if out.returncode != 0:
        return [f"lake exe document-cases failed:\n{out.stderr.decode()[-2000:]}"]
    if not cases.is_file() or cases.read_bytes() != out.stdout:
        return [f"{cases}: differs from the output of the model. "
                "Run `cd lean && lake exe document-cases > cases/document.json`."]
    return []


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", default=".")
    parser.add_argument("--cases")
    args = parser.parse_args()
    root = pathlib.Path(args.root)
    cases = pathlib.Path(args.cases) if args.cases else root / "lean/cases/document.json"
    failures = check(root, cases)
    for f in failures:
        print(f, file=sys.stderr)
    if failures:
        sys.exit(1)
    print(f"ok: {cases} is the output of the model")


if __name__ == "__main__":
    main()
