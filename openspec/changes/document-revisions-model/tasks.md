# Tasks

## 1. The model and the cases, measured first

- [x] 1.1 Write `lean/Strata/Model/Document.lean`: a document (revisions, ready revision, revisions with text), the five actions of 0078, `step`, and `Reachable`. `step` uses `Model.revisionStep` for each change of one revision. `step` is total: an action on an index with no revision changes nothing, and `rev i` for such an index gives a revision in `AwaitingUpload`. An `extracted i n` that makes `i` ready gives text to `i` only when `n` is false. The file imports only `Strata.Model.Revision`. Verify: `lake build Strata.Model.Document` passes.
- [x] 1.2 Write the program `document-cases` (a `[[lean_exe]]` in `lean/lakefile.toml`, with no Aeneas and no Mathlib). It lists each list of actions of the bound of 0078, removes each list that gives the same document as a shorter list with the same last action, and writes the cases to `lean/cases/document.json` in a fixed order. Verify: two runs give the same bytes.
- [x] 1.3 Measure the count of cases, and the time of the replay in PostgreSQL. The bound of 6 actions gives 489 cases, with 2676 actions. The full replay takes about 15 seconds, below 60, so the bound stays. Verify: the count and the time are in 0078 and in the pull request.

## 2. The proofs

- [x] 2.1 Write the seven theorems of 0078 in `lean/Strata/Proofs/Document.lean`, in `namespace Strata`, with the Lean statements of the table. Use the theorems of 0049 for the step of one revision. Use no `native_decide`. Import the file in `lean/Strata.lean`. Verify: `python3 scripts/check-proofs.py` passes.

## 3. The check of the case file

- [x] 3.1 Add the check to `make verify`: run `lake exe document-cases` to a temporary file, and compare it with `lean/cases/document.json`. A difference fails the check and names the file. Verify: `make verify` passes.
- [x] 3.2 Add a test in `scripts/tests` that carries TC-78-02: a changed case file fails the check. Remove the PENDING marker of TC-78-02. Verify: `python3 -m unittest discover -s scripts/tests` passes.

## 4. The differential test

- [x] 4.1 Correct 0078: an `extracted` action with `no_text` gives no text part, as the worker does. Verify: `make prose` passes.
- [x] 4.2 Write `crates/strata-tests/tests/document_model.rs` (feature `l1`), which carries TC-78-01. For each case: a new document; `start` with `start_document` or `start_revision`; `finish` and `finishTooLarge` as the finish route (lock, `revision_step`, `write_finish` only for `AwaitingUpload`); `extracted` and `extractFailed` with a new due job of that revision, which the test inserts as the superuser and claims, then `end_job`. Before each claim, no other job is due. Then compare each value with the model, and name the case and the field in a failure. Remove the PENDING marker of TC-78-01. Verify: the test passes in less than 60 seconds.
- [x] 4.3 Check that the `l1` job runs when `lean/cases/` changes. The `l1` job has no filter: it runs on each pull request, so no change is necessary. Verify: `.github/workflows/ci.yml` gives `l1` only the condition `github.event_name == 'pull_request'`.

## 5. The status of the test cases

- [x] 5.1 Remove the PENDING markers that tasks 3.2 and 4.2 did not remove, and run the check of the test cases. Verify: `make test-cases` passes.
