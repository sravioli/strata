Issue: #193

# Proposal

## Why

The `accurate` parser runs `mutool` from the system package `mupdf-tools`. A host library change stopped `mutool` from starting. Every PDF then failed as `Crash`, and the cause was hidden. The owner accepted the tech design in `docs/tech-design/193-pin-mupdf-source.md`. It pins MuPDF 1.28.7 as a source archive and builds `mutool` from it.

## What Changes

- Add `scripts/install-mupdf.sh`. It checks the SHA-256 of the pinned archive, builds `mutool` and installs it into `.tools/mupdf/bin/mutool`.
- Pin the MuPDF archive URL and its SHA-256 in `.github/requirements/tools.env`.
- `make setup` builds the pinned `mutool`. It runs `mutool -v` and stops with a clear message when the binary does not run.
- The L0 tests of `strata-extract` use the built binary. The worker image uses the same binary.
- CI stops installing `mupdf-tools` with apt. CI caches `.tools/mupdf/` by the pin.
- The parser jobs keep `runs-on: ubuntu-26.04`.
- The text that `accurate` gives does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `dev-services`: the setup builds the pinned `mutool` from source. CI no longer installs `mupdf-tools`. The fixed runner stays, and its reason changes.

## Impact

- Code: `scripts/install-mupdf.sh` (new), `Makefile`, `.github/workflows/ci.yml`, `.github/requirements/tools.env`, `crates/strata-extract` (test path of `mutool` only).
- Infrastructure: the first `make setup` takes longer. The build needs `make` and a C compiler.
- Worker image: contains the built binary. The image change itself is part of #43.
- Docs: `docs/agents/testing.md` no longer lists `mupdf-tools` as a required package.
- Rollback: restore the apt line and revert the pin.
