Issue: #78

# Proposal

## Why

SQL writes the rules of a document with several revisions, in `END_JOB`. Only the L1 test cases of 0047 cover them, and each test case tries one order of events. Tech design 0078 proves the rules on a Lean model, and checks the SQL against the model with a differential test. The owner accepted 0078 on 2026-12-18.

## What Changes

- A Lean model of one document, `lean/Strata/Model/Document.lean`. It uses `Model.revisionStep` of 0049 for each change of one revision.
- The seven theorems of the "Proof obligations" table of 0078, in `lean/Strata/Proofs/Document.lean`.
- A Lean program `lake exe document-cases`. It writes each list of actions of the bound of 0078, and the document of the model for each list, to `lean/cases/document.json`.
- The `verify` job runs the program, and fails when its output differs from `lean/cases/document.json` (TC-78-02).
- An L1 test, `crates/strata-tests/tests/document_model.rs`, runs each case against PostgreSQL through the functions of the API and the worker, and compares each value with the model (TC-78-01).
- The `l1` job also runs when `lean/cases/` changes.
- Tech design 0078: an `extracted` action with `no_text` gives no text part, as the worker does (`Extracted(parts.is_empty())`).

## Capabilities

### New Capabilities

### Modified Capabilities

- `revision-lifecycle`: the rules of a document with several revisions get a Lean model with theorems, and a differential test of `END_JOB`.
- `proof-verification`: the verification job checks that the case file is the output of the model.

## Impact

- New Lean files and one `[[lean_exe]]` target in `lean/lakefile.toml`. The model and the program import no Aeneas and no Mathlib.
- A new L1 test target in `crates/strata-tests`. No change to the Rust code of the API, the worker or the SQL.
- `Makefile` target `verify`, and the filters of `.github/workflows/ci.yml`.
- No schema change and no change to the tenant boundary.
