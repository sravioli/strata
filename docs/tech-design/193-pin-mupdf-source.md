- Issue: #193
- Status: accepted
- Start date: 2026-12-09
- Decided by: sravioli, 2026-12-09

# Pin MuPDF and build mutool from source

## Problem description

Strata starts `mutool` to extract the text of a PDF with the value `accurate` (tech design 0161). The worker, the tests and CI take `mutool` from the system package `mupdf-tools`. The version of the package and the shared libraries that it loads come from the host. On a host where a shared library changed, `mutool` does not start. The worker then reports every PDF as `Crash`, and the cause is not shown.

This design pins MuPDF as a source archive. `make setup` builds `mutool` from that archive into `.tools/`. The local tests, the worker of the same host and CI all run the same binary. The goals are a fixed version of `mutool` and no dependency on the system package. A non-goal is a change to the text that `accurate` gives.

## Background and references

Tech design 0161 chooses MuPDF for `accurate` and says that `mutool` is a separate program. ADR 0014 records that rule. The licence of MuPDF is AGPL-3.0. Strata is GPL-2.0-or-later, so Strata must not link MuPDF. The check `scripts/check-no-mupdf-link.py` enforces this for `Cargo.lock`. A program that runs `mutool` as a separate process does not change that check.

The repo already builds one pinned tool from source. `scripts/install-nsjail.sh` clones the tag and commit in `.github/requirements/tools.env`, and stops when the commit is not the pin. The pins of the PDF parsers in the same file have a URL and a SHA-256. `scripts/install-parsers.sh` stops when a download has another hash.

The pinned version is MuPDF 1.28.7. The benchmark of #164 used this version. The source archive is `https://mupdf.com/downloads/archive/mupdf-1.28.7-source.tar.gz`. Its SHA-256 is `4052527c5064dc15033f8c2d842665afd409be520c9f52945ef703e5dec9d3ea`. The hash was computed from the downloaded archive on 2026-12-09.

## Requirements

- Each host that runs the tests or the worker uses the same `mutool` build. The build comes from one source archive and one SHA-256.
- `make setup` stops when the archive has another SHA-256. It writes nothing to `.tools/` in that case.
- `make setup` stops when `mutool -v` does not run. The message names the binary and the path.
- The build does not need a library of the system, except the tools of a C build: `make`, a C compiler and `pkg-config`. The build uses the third-party libraries in the archive.
- CI runs the same build. The job that installs `mupdf-tools` with apt is removed.
- The worker image holds the built `mutool`. The sandbox mounts the pinned build from `STRATA_MUTOOL` at `/usr/bin/mutool` inside the jail (0007).
- The build runs once for each change of the pin. Its run time is not measured yet.

## Proposed design

A new script `scripts/install-mupdf.sh DEST` does the work, in the form of `scripts/install-nsjail.sh`. It reads the URL and the SHA-256 of MuPDF from `.github/requirements/tools.env`. It downloads the archive to a new temporary folder, checks the SHA-256, and unpacks the archive. It runs `make build=release USE_SYSTEM_LIBS=no HAVE_LIBCRYPTO=no` in the folder of the source. It copies `build/release/mutool` to `DEST/mupdf/bin/mutool`. It removes the temporary folder.

The Makefile adds the target `$(TOOLS)/mupdf/bin/mutool`. It depends on the pins file and on the script. `make setup` depends on this target. The warning for a missing `mutool` in `make setup` runs the binary and fails when it does not run. The L0 tests of `strata-extract` take the path of `mutool` from `.tools/mupdf/bin/mutool`. The constant `MUTOOL` keeps the path inside the sandbox, `/usr/bin/mutool`. The worker reads the host path of the pinned build from `STRATA_MUTOOL`, and `make l1` sets it to `.tools/mupdf/bin/mutool`. Without the mount, the sandbox would run the system `mutool`.

CI removes `mupdf-tools` from the apt lines. The jobs cache `.tools/mupdf/` by the pin. The job runs `make setup` or the target, then `mutool -v`. The parser jobs keep the runner pin `ubuntu-26.04`.

The worker image gets the same binary. The build of the image copies `DEST/mupdf/bin/mutool`, so the image holds the binary that the tests run. The change to the worker image is part of #43.

## Alternatives considered

- **Keep the system package, and fail early.** A check that runs `mutool -v` finds the broken install, as this design also does. It still depends on the host and on the version of its distribution. Two hosts can have two versions, and a CI runner can change its image. Rejected, because the goal is one version.
- **Run `mutool` only in a container.** Each developer would need a container runtime to run the L0 tests of `strata-extract`, which do not use containers today. Rejected, because the tests run outside the sandbox (0161).
- **Use a binary from a distribution package of a fixed version.** The build of a distribution links the libraries of that distribution. It still depends on the host libraries. Rejected for the same reason as the system package.

## Proof obligations

N/A. The build and the install are not behaviour that Lean models. The text that `mutool` gives is covered by the L0 tests of each fixture (0161).

## Impacts

### Infrastructure

- `make setup` builds MuPDF once for each change of the pin. The first setup takes longer than now. The build needs `make` and a C compiler. `make setup` warns when one is missing.
- CI jobs build or restore `.tools/mupdf/`. The cache key is the pin.
- The worker image contains the built binary. Its licence material goes with it, as in #105.
- Rollback: restore the apt line and the system binary, and revert the pin. The old `mutool` in `/usr/bin` is unchanged by this design.

Observability: `make setup` prints the version of `mutool`. No new metric is needed.

### Security and tenant isolation

The install script verifies the source archive before it builds it. A changed archive stops the build. The sandbox runs the pinned build. The worker reads its path from `STRATA_MUTOOL`, which is an operator setting. No new input is untrusted.

### Data and migration

N/A. No schema or stored data changes. A revision that the worker extracts again gives the same text, when the version of MuPDF is the same.

### Developer

- A new script `scripts/install-mupdf.sh` and a new Makefile target.
- `make setup` needs `make` and a C compiler. The tools list in `docs/agents/testing.md` changes: `mupdf-tools` is no longer needed.
- The local path of `mutool` changes to `.tools/mupdf/bin/mutool`. `make rust` and `make l1` use it.

## Test cases

L0 tests cover the script. They check that a wrong hash stops the script. They check that a missing pin stops it. They check that a build gives a binary that prints its version. The tests use a local copy of the archive and do not download MuPDF.

| ID | Level | Given, when, then | Decided by | Automated test |
|---|---|---|---|---|
| TC-193-01 | L0 | Given an archive whose SHA-256 is not the pin, when the script runs, then it exits with 1 and `DEST` does not change | sravioli, 2026-12-09 | pending |
| TC-193-02 | L0 | Given the pinned archive, when the script runs, then `DEST/mupdf/bin/mutool -v` prints version 1.28.7 | sravioli, 2026-12-09 | pending |
| TC-193-03 | L2 | Given a CI run, when the job of the parsers runs, then `mupdf-tools` is not installed and `mutool -v` prints 1.28.7 | sravioli, 2026-12-09 | pending |

## Unresolved questions

None. The build needs `USE_SYSTEM_LIBS=no HAVE_LIBCRYPTO=no`. Without them, `mutool` links libcrypto, zlib, brotli and zstd of the host. With them, `ldd` shows only libc and libm.

## Changelog

- 2026-12-09: The build switches are `USE_SYSTEM_LIBS=no HAVE_LIBCRYPTO=no` (#193, PR to follow).
- 2026-12-09: The sandbox mounts the pinned build from `STRATA_MUTOOL`, not the system `mutool`. The worker reads the new setting. The design had named only the path inside the sandbox (#193, PR to follow).
- 2026-12-09: Created (#193, [diff](https://github.com/sravioli/strata/pull/194/files#diff-f2c28baecdfb4da3f25deb656e72e2f595bd0123be0028beea6fc108d9086872)). See `docs/agents/decision-workflow.md`.
- 2026-12-09: Accepted, with the parser jobs keeping the runner pin and the worker image change in #43 (#193, [diff](https://github.com/sravioli/strata/pull/194/files#diff-f2c28baecdfb4da3f25deb656e72e2f595bd0123be0028beea6fc108d9086872)). See `docs/agents/decision-workflow.md`.
