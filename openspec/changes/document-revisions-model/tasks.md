# Tasks

## 1. The model and the cases, measured first

- [ ] 1.1 Write `lean/Strata/Model/Document.lean`: a document (revisions, ready revision, revisions with text), the five actions of 0078, `step`, and `Reachable`. `step` uses `Model.revisionStep` for each change of one revision. `step` is total: an action on an index with no revision changes nothing, and `rev i` for such an index gives a revision in `AwaitingUpload`. An `extracted i n` that makes `i` ready gives text to `i` only when `n` is false. The file imports only `Strata.Model.Revision`. Verify: `lake build Strata.Model.Document` passes.
- [ ] 1.2 Write the program `document-cases` (a `[[lean_exe]]` in `lean/lakefile.toml`, with no Aeneas and no Mathlib). It lists each list of actions of the bound of 0078, removes each list that gives the same document as a shorter list with the same last action, and writes the cases to `lean/cases/document.json` in a fixed order. Verify: two runs give the same bytes.
- [ ] 1.3 Measure the count of cases, and the time of a replay of a sample of them in PostgreSQL. If the full replay takes 60 seconds or more, use the bound of 5 actions, and record the bound in 0078. If 5 actions are also too slow, stop and ask the owner. Verify: the count and the time are in the pull request.

## 2. The proofs

- [ ] 2.1 Write the seven theorems of 0078 in `lean/Strata/Proofs/Document.lean`, in `namespace Strata`, with the Lean statements of the table. Use the theorems of 0049 for the step of one revision. Use no `native_decide`. Import the file in `lean/Strata.lean`. Verify: `python3 scripts/check-proofs.py` passes.

## 3. The check of the case file

- [ ] 3.1 Add the check to `make verify`: run `lake exe document-cases` to a temporary file, and compare it with `lean/cases/document.json`. A difference fails the check and names the file. Verify: `make verify` passes.
- [ ] 3.2 Add a test in `scripts/tests` that carries TC-78-02: a changed case file fails the check. Remove the PENDING marker of TC-78-02. Verify: `python3 -m unittest discover -s scripts/tests` passes.

## 4. The differential test

- [ ] 4.1 Correct 0078: an `extracted` action with `no_text` gives no text part, as the worker does. Verify: `make prose` passes.
- [ ] 4.2 Write `crates/strata-tests/tests/document_model.rs` (feature `l1`), which carries TC-78-01. For each case: a new document; `start` with `start_document` or `start_revision`; `finish` and `finishTooLarge` as the finish route (lock, `revision_step`, `write_finish` only for `AwaitingUpload`); `extracted` and `extractFailed` with a new due job of that revision, which the test inserts as the superuser and claims, then `end_job`. Before each claim, no other job is due. Then compare each value with the model, and name the case and the field in a failure. Remove the PENDING marker of TC-78-01. Verify: the test passes in less than 60 seconds.
- [ ] 4.3 Add `lean/cases/**` to the filter of the `l1` job in `.github/workflows/ci.yml`. Verify: `make lint` passes.

## 5. The status of the test cases

- [ ] 5.1 Remove the PENDING markers that tasks 3.2 and 4.2 did not remove, and run the check of the test cases. Verify: `make test-cases` passes.
