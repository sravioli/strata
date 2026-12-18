- Issue: #78
- Status: accepted
- Start date: 2026-12-01
- Decided by: sravioli, 2026-12-18

# Lean model of a document with several revisions, and its differential test

## Problem description

Design 0049 proves the state machine of one revision. The rules of a document with several revisions are not proved. They decide which revision a search uses:

- When a revision becomes ready, each older revision that is not `failed` becomes `superseded`.
- The document points to its ready revision.
- The text parts of the older revisions go away.

SQL writes these rules, in the statement that ends a job (`END_JOB` in `crates/strata/src/db/job.rs`). Only the L1 test cases of 0047 cover them, and each test case tries one order of events.

Goals:

- A Lean model of one document, built on the revision model of 0049.
- Theorems on the model for each rule of 0047 that is about more than one revision.
- A differential test that runs each sequence of events of a fixed bound against PostgreSQL, and compares the result with the model.

Non-goals:

- A proof of the SQL. Lean cannot see SQL (0009). The SQL stays "tested".
- Two documents, or two tenants. Row-level security and the tests of 0004 cover them.
- The removal of a document (#69), and the re-extraction of an old revision (#77).

## Background and references

- Design 0047 ([#47](https://github.com/sravioli/strata/issues/47)) sets the rules for `superseded`, in "Map from internal states".
- Design 0049 ([#49](https://github.com/sravioli/strata/issues/49)) sets `revision_step` and `may_extract`, and proves them (`lean/Strata/Proofs/Revision.lean`).
- Design 0009 ([#9](https://github.com/sravioli/strata/issues/9)) puts these rules on route 2: a Lean model and differential tests. It runs a second spike only if the model shows that a proof of the loop is worth its cost.

The code today:

- `end_job` locks the document, then the revision. It calls `revision_step` for the revision of the job.
- When the revision becomes `Ready`, one SQL statement does four writes. It writes the text parts of the revision and `documents.ready_revision`. It sets `Superseded` on each older revision in a state that `NewerReady` changes. It removes the text parts of each older revision.
- `superseded()` asks `revision_step` which states `NewerReady` changes. Thus the SQL does not decide the change of state. It only selects the rows.

## Requirements

| ID | Requirement |
|---|---|
| M1 | The Lean model of a document uses `Model.revisionStep` of 0049 for each change of one revision. It has no second copy of the rules of one revision. |
| M2 | Each rule of 0047 about several revisions has a theorem on the model. The owner approves the statements. |
| M3 | A differential test runs each case of a fixed bound against PostgreSQL, and compares each field of the model with the database. |
| M4 | The cases come from the model, and CI shows when the model and the cases differ. |
| M5 | The differential test runs in the L1 job, in less than 60 seconds. |

## Proposed design

### The model

`lean/Strata/Model/Document.lean` defines a document:

- The revisions. The model numbers them from 0, so revision `i` of the database is revision `i - 1` of the model. The case file uses the numbers of the database.
- The ready revision, or none. This is `documents.ready_revision`.
- The revisions that have text parts.

It defines five actions. Each action is a call that the API or the worker makes:

| Action | Code | Change in the model |
|---|---|---|
| `start` | start of an upload, or of a new revision | Adds a revision in `AwaitingUpload`. |
| `finish i` | finish of an upload, with an object of the maximum size or less | `revisionStep` with `finish` on revision `i`. |
| `finishTooLarge i` | finish of an upload, with an object above the maximum size | `revisionStep` with `finishTooLarge` on revision `i`. |
| `extracted i n` | end of a job with text, `n` is `no_text` | `revisionStep` with `extracted n` on revision `i`. When `i` becomes `ready`: `newerReady` on each older revision, `i` becomes the ready revision, and only `i` has text parts. |
| `extractFailed i c` | end of a job with failure class `c` | `revisionStep` with `extractFailed c` on revision `i`. |

The action `extracted` follows `END_JOB`. It applies to each revision, also to a revision that is not `uploaded`. Then `revisionStep` leaves the revision as it is, as `end_job` does for a job that ends after its revision became `superseded`.

A document is reachable when a list of actions makes it from the empty document.

### The theorems

The theorems are about each reachable document. Each proof is an induction over the list of actions, and uses the theorems of 0049 for the step of one revision. "Proof obligations" lists them.

This is the answer of #78 on a proof of the loop: the model has no loop that needs a proof on Rust code. The loop is in SQL, so a proof on the Rust code is not possible. No second spike runs.

### The cases

A Lean program `lake exe document-cases` writes `lean/cases/document.json`. The file holds each list of actions of the bound, and the document that the model gives for each list. The bound:

- At most 3 revisions.
- At most 6 actions.
- The classes `MalformedFile` (no retry) and `ExtractionCrash` (one retry). The other classes act as one of these two in `revisionStep`.
- Only the actions that the API or the worker can make at that point. `finish` and `finishTooLarge` apply only to a revision in `AwaitingUpload` or `Superseded` (rule 3 of 0047). `extracted` and `extractFailed` apply only to a revision that was `uploaded` at least one time.

The program removes a list when an earlier list ends with the same action and gives the same document. The two lists must also have the same revisions that were `uploaded` at least one time. The program does not extend a list that it removes. With this bound, the file holds 489 cases, and TC-78-01 takes about 15 seconds.

The verification job of CI runs the program, and compares the result with the file in the repository. The check of the translation (0009) works in the same way. A difference fails the check.

### The differential test

`crates/strata-tests/tests/document_model.rs` reads `lean/cases/document.json`. For each case, it creates a new document, and runs each action through the functions of the API and the worker that the action names. It uses one database for all cases. After the last action, it reads the state, the retry mark, the class and `no_text` of each revision, `ready_revision`, and the revisions that have text parts. It compares each value with the model.

The test calls the database functions directly. It does not start a sandbox. `extracted` gives `end_job` one fixed text part. With `no_text`, it gives no text part, as the worker does.

## Alternatives considered

**Write the cases by hand, from the model.** This needs no Lean program and no check in CI. But a person selects the cases, and the model gives no guarantee that they cover the bound. A change to the model does not show in the cases. M4 needs the cases to come from the model.

**A Rust copy of the model, with random tests.** A random test can try more lists of actions than a fixed bound. But the copy is not the model that the theorems are about, and a difference between the two does not show. The cases from Lean keep one model.

**Run the Lean model from the test.** The test can call a Lean program for each list. But then the L1 job needs the Lean toolchain, and the L1 job would depend on the verification job. A file in the repository keeps the two jobs separate.

**Move the rules out of SQL into a Rust function, and prove it (route 1).** A function that takes all revisions of a document needs a collection, which the proved subset does not permit (0009). The SQL would still write the result, so the test of the SQL stays. The cost is high, and the result is the same.

## Proof obligations

The theorems are about the model. The model builds on `Model.revisionStep`, and `revision_step_refines` of 0049 shows that `revision_step` gives its result. The SQL that applies the actions is "tested", and the differential test checks it (0009).

| Theorem | Requirement it covers | Plain-English statement | Lean statement | Rust function it is about |
|---|---|---|---|---|
| `one_ready` | 0047: a search uses one revision of a document | A reachable document has at most one revision that is `ready`. | `Reachable d → ∀ i j, (d.rev i).state = .ready → (d.rev j).state = .ready → i = j` | `revision_step` (model, SQL tested) |
| `ready_pointer` | 0047: the document points to its ready revision | The ready revision of the document is `ready`. A revision that is `ready` is the ready revision of the document. | `Reachable d → (d.ready = some i ↔ (d.rev i).state = .ready)` | `revision_step` (model, SQL tested) |
| `ready_never_older` | 0047: an older revision never replaces a newer one | For each action, the number of the ready revision stays the same or becomes larger. A document that has a ready revision keeps one. | `Reachable d → d.ready = some i → ∃ j, (step d a).ready = some j ∧ i ≤ j` | `revision_step` (model, SQL tested) |
| `older_than_ready_final` | 0047 rules 1 and 2 | Each revision older than the ready revision is `failed` or `superseded`. | `Reachable d → d.ready = some i → j < i → (d.rev j).state = .failed ∨ (d.rev j).state = .superseded` | `revision_step` (model, SQL tested) |
| `superseded_has_newer_ready` | 0047: `superseded` means that a newer revision is ready | A revision that is `superseded` is older than the ready revision. | `Reachable d → (d.rev i).state = .superseded → ∃ j, d.ready = some j ∧ i < j` | `revision_step` (model, SQL tested) |
| `failed_stays_in_document` | 0047 rule 2 | A revision that is `failed` stays `failed`, with the same class, for each action on the document. | `(d.rev i).state = .failed → (step d a).rev i = d.rev i` | `revision_step` (model, SQL tested) |
| `text_of_ready_only` | 0047: a search does not use the text of a `superseded` revision | Only the ready revision has text parts. | `Reachable d → i ∈ d.texts → d.ready = some i` | `revision_step` (model, SQL tested) |

## Impacts

### Infrastructure

- The verification job of CI runs `lake exe document-cases`, and compares its output with `lean/cases/document.json`.
- The L1 job runs one more test, of less than 60 seconds.

### Security and tenant isolation

N/A. The model and the test use one document of one tenant. The tenant boundary does not change.

### Data and migration

N/A. No schema change. The test writes only to the database of the L1 job.

### Developer

- A change to `revisionStep`, or to the rules of a document, needs a new case file in the same pull request. `lake exe document-cases` writes it.
- A change to `END_JOB` that makes the database differ from the model fails TC-78-01.

## Test cases

L0 covers nothing new: the theorems replace the L0 tests of the model. TC-47-03 and TC-47-13 stay. They show the two orders of 0047 in plain words.

| ID | Level | Given, when, then | Decided by | Automated test |
|---|---|---|---|---|
| TC-78-01 | L1 | Given each case of `lean/cases/document.json`. When the test runs its actions on a new document in PostgreSQL. Then the state, the retry mark, the class and `no_text` of each revision, `ready_revision` and the revisions with text parts are equal to the model. | | pending |
| TC-78-02 | L0 | Given a case file that differs from the output of `lake exe document-cases`. When the verification job of CI runs. Then the job fails. | | pending |

## Unresolved questions

- None.

## Changelog

- 2026-12-01: Created (#78, [diff](https://github.com/sravioli/strata/pull/179/files#diff-8e28288a35d2ca4f2a35400dc5b20ad3241db9a3835ceefbf06345fc580efd14)).
- 2026-12-18: Recorded the count of cases and the time of TC-78-01, and that `extracted` with `no_text` gives no text part (#78, [diff](https://github.com/sravioli/strata/pull/179/files#diff-8e28288a35d2ca4f2a35400dc5b20ad3241db9a3835ceefbf06345fc580efd14)).
