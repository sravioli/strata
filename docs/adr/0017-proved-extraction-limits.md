---
# MADR 4.0.0, minimal template with front matter (github.com/adr/madr, MIT OR CC0-1.0).
status: "accepted"
date: 2026-12-18
decision-makers: sravioli
tech-design: docs/tech-design/0176-proved-extraction-limits.md
---

# Proved archive limit and result of an extraction run

## Context and Problem Statement

The archive limit of 0102 and the result of a sandbox run are pure logic, and only tests cover them. A fault in the archive limit lets a zip bomb use the memory of the worker. A fault in the result can store text from a stopped run, or charge a failure of nsjail to a tenant. The design of #176 is the source of the decision.

## Considered Options

* Move each part into a pure function in `strata-core`, and prove it in Lean (route 1 of 0009)
* Prove the functions where they are now
* Differential tests only (route 2 of 0009)
* Also prove the sum of the declared sizes of the `zip` crate

## Decision Outcome

Chosen option: "Move each part into a pure function in `strata-core`, and prove it in Lean (route 1 of 0009)". It is chosen because the functions are small and fit the proved subset. A proof covers each input, not only the inputs of the tests. `Exit` moves to `strata-core`, and `strata-extract` re-exports it, so one definition stays.

### Consequences

* Good, because the archive limit and the result of a run have no gap for any input.
* Good, because the I/O stays outside the proof, in the callers of the functions.
* Bad, because a change to one of the five functions needs a new translation and new proofs in the same pull request.
* Bad, because the proofs do not cover the facts that the functions get. The L1 tests of 0007 stay for them.

## Changelog

* 2026-12-18: Created (#176, [diff](https://github.com/sravioli/strata/pull/178/files#diff-4648e13d08fd5bc4df4cfec2d78ec8a9df21842bc3fcce168ba7efe94ce6c941)). See `docs/agents/decision-workflow.md`.
