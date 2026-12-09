# Tasks

## 1. Verify the build before the script

- [x] 1.1 Build MuPDF 1.28.7 from the pinned archive in a scratch folder and verify the build works with `make` and a C compiler only. Verify the build log has no missing-library error.
- [x] 1.2 Run `ldd` on the built `mutool`. Verify that no library comes from cmark-gfm or another host package outside the C runtime. Record the build switch that selects the bundled libraries in the design (`docs/tech-design/193-pin-mupdf-source.md`, unresolved questions).

## 2. Pin and install script

- [x] 2.1 Add the MuPDF archive URL and SHA-256 to `.github/requirements/tools.env`. Verify the hash equals `4052527c5064dc15033f8c2d842665afd409be520c9f52945ef703e5dec9d3ea`.
- [x] 2.2 Write `scripts/install-mupdf.sh DEST` in the form of `scripts/install-nsjail.sh`. It verifies the SHA-256 before it unpacks the archive, builds into a temporary folder and copies `build/release/mutool` to `DEST/mupdf/bin/mutool`. Verify TC-193-01: a wrong hash exits with 1 and leaves `DEST` unchanged.
- [x] 2.3 Verify TC-193-02: run the script with the pinned archive and verify that `DEST/mupdf/bin/mutool -v` prints version 1.28.7.

## 3. Makefile and setup

- [x] 3.1 Add the target `$(TOOLS)/mupdf/bin/mutool` and make `setup` depend on it. Verify `make setup` builds the binary once and a second run does nothing.
- [x] 3.2 Replace the `command -v mutool` test in `setup` with a run of `mutool -v`. Verify that a binary that cannot load a library makes `make setup` stop and name the path.
- [x] 3.3 Point the L0 tests of `strata-extract` and the `make rust` and `make l1` targets at `.tools/mupdf/bin/mutool`. Keep `MUTOOL` as `/usr/bin/mutool` inside the sandbox, and mount the build of `STRATA_MUTOOL` there. Verify `make l1` passes the six `accurate` tests.

## 4. CI

- [x] 4.1 Remove `mupdf-tools` from the apt lines in `.github/workflows/ci.yml`. Verify TC-193-03: a test that reads the workflow finds no `mupdf-tools`.
- [x] 4.2 Cache `.tools/mupdf/` in the jobs that use it, keyed by the MuPDF pin. Verify the cache key contains the pin.
- [x] 4.3 Keep `runs-on: ubuntu-26.04` on the `rust`, `l1` and `l2` jobs. Verify the existing requirement test still passes.

## 5. Docs and tests

- [x] 5.1 Update `docs/agents/testing.md` to drop `mupdf-tools` from the required packages and to name `make setup` as the source of `mutool`. Verify `make prose` reports no hard violations.
- [x] 5.2 Add a spec test for each scenario in `dev-services` that names TC-193-01, TC-193-02 and TC-193-03. Verify each test runs in `make l0` and passes.

## 6. Integration

- [x] 6.1 Run `make setup` from a clean `.tools/` on this host and verify `.tools/mupdf/bin/mutool -v` prints 1.28.7 and `make l1` passes.
- [x] 6.2 Run `openspec validate pin-mupdf-source --strict` and verify it reports no errors.

## Workflow follow-up

- Put the worker image change in #43. It is not part of this change.
- Archive the change after the owner merges the pull request.
