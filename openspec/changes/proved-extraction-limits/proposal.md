Issue: #176

# Proposal

## Why

The archive limit of 0102 and the result of a sandbox run of 0007 are pure logic, but only tests cover them. A fault in either part lets a zip bomb use the memory of the worker, keeps text from a run that the worker stopped, or charges a failure of nsjail to the file of a tenant. Tech design 0176 (ADR 0017) moves this logic into `strata-core` and proves it in Lean.

## What Changes

- A new module `extraction` in `strata-core` holds five pure functions: `count_read`, `declared_within`, `run_stop`, `exit_from_code` and `run_result`, and `exit_code`.
- `Exit` moves from `strata-extract` to `strata-core`, and `Stop` moves from `strata` to `strata-core`. Each old crate re-exports its type, so callers do not change. The new types are `Wait` and `RunResult`.
- `strata-extract` gets a dependency on `strata-core`, a crate of the workspace with no dependencies.
- `Counted::read`, `Archive::check_declared`, `run_in` and `outcome` call the new functions. The behaviour does not change.
- The Lean project gets the model `Strata/Model/Extraction.lean` and the proofs `Strata/Proofs/Extraction.lean`: the 13 theorems of the 0176 table and a refinement theorem for each function.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `extraction-sandbox`: the proofs of the archive limit and of the result of a run, and the table of exit codes in one place.

## Impact

- Code: `crates/core`, `crates/strata-extract` (`lib.rs`, `archive.rs`, `Cargo.toml`), `crates/strata` (`sandbox.rs`, `extraction.rs`).
- Lean: the translation `lean/Strata/Generated/` grows by the six functions. Two new Lean files.
- CI: no new job. `make verify` enforces the 0176 table as soon as the functions exist, so the Rust code, the translation and the proofs land in one commit.
- The sandbox binary gets no new crate from outside the workspace.
