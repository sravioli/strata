# Spec Delta

## ADDED Requirements

### Requirement: The proofs of a document with several revisions

A Lean model of one document SHALL use `Model.revisionStep` of 0049 for each change of one revision, with no second copy of its rules. The Lean proofs SHALL hold each theorem of the "Proof obligations" table of 0078 on the model, with no `sorry` and only the standard axioms:

- `one_ready`
- `ready_pointer`
- `ready_never_older`
- `older_than_ready_final`
- `superseded_has_newer_ready`
- `failed_stays_in_document`
- `text_of_ready_only`

#### Scenario: The proofs of the document pass

- **GIVEN** the model of a document and the seven theorems of 0078
- **WHEN** `make verify` runs on the pull request
- **THEN** each of the seven theorems exists, depends only on the standard axioms, and has no `sorry`

### Requirement: The end of a job agrees with the model of a document

An L1 test SHALL run each case of the case file against PostgreSQL, on a new document for each case. After the last action of a case, the test SHALL compare these values with the model: the state, the retry mark, the class and `no_text` of each revision, `ready_revision`, and the revisions that have text parts. The test SHALL run in less than 60 seconds.

#### Scenario: TC-78-01 Each case of the model agrees with PostgreSQL

- **GIVEN** each case of `lean/cases/document.json`
- **WHEN** the test runs its actions on a new document in PostgreSQL
- **THEN** the state, the retry mark, the class and `no_text` of each revision, `ready_revision` and the revisions with text parts are equal to the model
- **PENDING** the replay test of this change (task 4.2)

### Requirement: The actions of a case

The test SHALL run each action through the database functions of the API and the worker. A `start` SHALL create a revision. A `finish` or `finishTooLarge` SHALL write only as the finish route writes. An `extracted` or `extractFailed` SHALL end a job of that revision with `end_job`. An `extracted` action with `no_text` SHALL give no text part, and an `extracted` action without it SHALL give one text part, as the worker does.

#### Scenario: An extraction with no text gives no text part

- **GIVEN** a case with an `extracted` action that has `no_text`
- **WHEN** the test runs the action
- **THEN** `end_job` gets no text part, and the model and PostgreSQL both show no text parts for that revision
