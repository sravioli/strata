---
# MADR 4.0.0, minimal template with front matter (github.com/adr/madr, MIT OR CC0-1.0).
status: "accepted"
date: 2026-12-09
decision-makers: sravioli
tech-design: docs/tech-design/193-pin-mupdf-source.md
---

# Pinned MuPDF source build of mutool

## Context and Problem Statement

`accurate` runs `mutool` (0161). Tests and CI took `mutool` from the system package. A host library change stopped it from starting. Every PDF then failed as `Crash` (#193). The design of #193 is the source of the decision.

## Considered Options

* Pin MuPDF 1.28.7 as a source archive and build `mutool` into `.tools/`
* Keep the system package and check it early
* Run `mutool` only in a container

## Decision Outcome

Chosen option: "Pin MuPDF 1.28.7 as a source archive and build `mutool` into `.tools/`". It is chosen because each host and CI run the same binary. The archive is checked by its SHA-256 before the build.

### Consequences

* Good, because the version of `mutool` does not depend on the host.
* Good, because the install checks the archive before it builds it.
* Bad, because `make setup` builds MuPDF, which needs `make` and a C compiler.

## Changelog

* 2026-12-09: Created (#193, [diff](https://github.com/sravioli/strata/pull/194/files#diff-f2c28baecdfb4da3f25deb656e72e2f595bd0123be0028beea6fc108d9086872)). See `docs/agents/decision-workflow.md`.
