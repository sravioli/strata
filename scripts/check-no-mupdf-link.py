#!/usr/bin/env python3
"""Fail when Cargo.lock holds a crate that links MuPDF (tech design 0161, licence rule 1).

MuPDF is AGPL-3.0. Strata starts `mutool` as a separate program, so no crate of Strata may link it.
A crate links MuPDF when its name starts with `mupdf` or is `fitz` (the old name of MuPDF).

Usage: check-no-mupdf-link.py [CARGO_LOCK]   (CARGO_LOCK defaults to Cargo.lock)
Exit code 1 names each such crate. Exit code 0 when none exists.
"""

import sys
import tomllib


def links_mupdf(name):
    return name.startswith("mupdf") or name == "fitz"


def offenders(lock_text):
    packages = tomllib.loads(lock_text).get("package", [])
    return sorted({p["name"] for p in packages if links_mupdf(p["name"])})


def main(argv):
    path = argv[1] if len(argv) > 1 else "Cargo.lock"
    with open(path, encoding="utf-8") as f:
        found = offenders(f.read())
    for name in found:
        print(f"fail: {path} holds the crate {name}, which links MuPDF (AGPL-3.0). Run mutool as a program.", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
