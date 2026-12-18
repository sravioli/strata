# revision-lifecycle Specification

## Purpose
Defines the five internal states of a revision and the one pure function that changes them, with Lean proofs of the rules of 0047 and 0007 (tech design 0049, "The lifecycle of a revision").

## Requirements

### Requirement: A revision has five states

A revision SHALL be in one state: `AwaitingUpload`, `Uploaded`, `Ready`, `Failed` or `Superseded`. A `Failed` revision SHALL hold one class: `FileTooLarge` (0006), or a class of 0007: `ExtractionTimeout`, `ExtractionMemory`, `ExtractionCrash`, `ExtractionOutputTooLarge`, `ArchiveTooLarge`, `UnsupportedFormat`, `EncryptedFile`, `MalformedFile`, `InvalidOutput` or `ParserNotEnabled`. A revision in each other state SHALL hold no class. The database SHALL refuse each other state and each other class.

#### Scenario: A state that is not in the list

- **WHEN** a transaction sets the state of a revision to a value that is not in the list
- **THEN** PostgreSQL rejects the write

#### Scenario: The class ParserNotEnabled

- **WHEN** a transaction sets a revision to `Failed` with `ParserNotEnabled`
- **THEN** PostgreSQL accepts the write

### Requirement: The revision state function holds the table of events

One pure function SHALL give the next revision for a revision and an event, with the table of events of 0049. Each pair of a state and an event that the table does not name SHALL leave the revision as it is. The API and the worker SHALL write the result of this function, and SHALL not decide a change in SQL.

#### Scenario: The finish events

- **GIVEN** a revision in `AwaitingUpload`
- **WHEN** the function gets `Finish`
- **THEN** the revision is `Uploaded`
- **WHEN** the function gets `FinishTooLarge`
- **THEN** the revision is `Failed` with `FileTooLarge`

#### Scenario: A successful extraction

- **GIVEN** a revision in `Uploaded`
- **WHEN** the function gets `Extracted(no_text)`
- **THEN** the revision is `Ready`, with that value of `no_text`

#### Scenario: A crash, the time limit or invalid output retries one time

- **GIVEN** a revision in `Uploaded` with no retry mark
- **WHEN** the function gets `ExtractFailed` with `ExtractionCrash`, `ExtractionTimeout` or `InvalidOutput`
- **THEN** the revision stays `Uploaded` and gets the retry mark
- **WHEN** the function gets the same event for the revision with the mark
- **THEN** the revision is `Failed` with that class

#### Scenario: Each other class fails at once

- **GIVEN** a revision in `Uploaded`, with or without the retry mark
- **WHEN** the function gets `ExtractFailed` with a class other than `ExtractionCrash`, `ExtractionTimeout` and `InvalidOutput`
- **THEN** the revision is `Failed` with that class

#### Scenario: A newer revision becomes ready

- **GIVEN** a revision in `AwaitingUpload`, `Uploaded` or `Ready`
- **WHEN** the function gets `NewerReady`
- **THEN** the revision is `Superseded`

#### Scenario: Each pair of a state and an event

- **WHEN** an L0 test applies each event to a revision in each state, with and without the retry mark
- **THEN** each result is the result of the table, and each pair that the table does not name gives the same revision

#### Scenario: The finish writes the result of the function

- **GIVEN** a revision in `AwaitingUpload` with its object
- **WHEN** the client finishes the upload
- **THEN** the state that the database holds is the state that the function gives for `Finish`

### Requirement: Extraction only of an uploaded revision

A second pure function SHALL be true for an `Uploaded` revision only. The worker SHALL use it to decide if it extracts a revision.

#### Scenario: Each state

- **WHEN** an L0 test applies the function to a revision in each state
- **THEN** the result is true for `Uploaded` only

### Requirement: The proofs of the revision state function

The Lean proofs SHALL hold each theorem of the "Proof obligations" table of 0049, with no `sorry` and only the standard axioms:

- `final_sticky`
- `ready_only_superseded`
- `retry_once`
- `extract_only_uploaded`
- `revision_total`

`Strata.revision_step_refines` and `Strata.may_extract_refines` SHALL show that each function agrees with the model in `Strata/Model/Revision.lean`.

#### Scenario: The proof check passes

- **WHEN** `make verify` runs on the pull request
- **THEN** the translation agrees with the Rust code, and each named theorem exists and checks

#### Scenario: A change to the function with no new proof fails

- **WHEN** the Rust function changes and the Lean translation does not
- **THEN** `make verify` fails

### Requirement: One transaction ends a job

The worker SHALL end a `ProcessDocument` job with one tenant transaction. It SHALL lock the document with `for update`, read the revision, and write the result of `revision_step` for the result of the extraction. For a new `Ready` state, it SHALL also write the text parts, `ready_revision`, and `Superseded` with `status_at` for each older revision in `AwaitingUpload`, `Uploaded` or `Ready`.

#### Scenario: The worker writes the result of the function

- **GIVEN** an `Uploaded` revision and a result of its extraction
- **WHEN** the job ends
- **THEN** the state, `retry_mark`, `error_class` and `no_text` that the database holds are the result of `revision_step` for the event of that result

#### Scenario: A Ready revision becomes the ready revision of its document

- **GIVEN** an `Uploaded` revision 2 of a document, with revision 1 in `Uploaded`
- **WHEN** the job of revision 2 ends with text
- **THEN** revision 2 is `Ready`, `ready_revision` of the document is 2, and revision 1 is `Superseded` with a new `status_at`

#### Scenario: Two jobs of one document

- **GIVEN** the jobs of revisions 1 and 2 of one document, each with text
- **WHEN** both jobs end at the same time, in each order
- **THEN** exactly one revision of the document is `Ready`, and it is revision 2
- **AND** revision 1 is `Superseded`

#### Scenario: TC-49-03 The job of an older revision ends late

- **GIVEN** revision 2 of a document is `Ready`
- **WHEN** the job of revision 1 ends after that
- **THEN** revision 1 stays `Superseded`, the worker writes no text for it, and the job is `Done`

### Requirement: The end of a job follows the result

A result that sets the retry mark SHALL end the job with `Fail`. Each other result SHALL end the job with `Succeed`, also a result that sets `Failed`. A write of the revision and the end of the job SHALL be in the same transaction, and a `lease_token` that changed SHALL roll back both.

#### Scenario: A lease_token that changed

- **GIVEN** a job whose `lease_token` changed after the claim
- **WHEN** the worker ends the job with a result
- **THEN** the transaction rolls back, and the revision and its text parts do not change

### Requirement: No extraction when the function says no

At the claim, the worker SHALL read the revision. When `may_extract` is false, the job SHALL end with `Succeed`, and the worker SHALL start no extraction.

#### Scenario: TC-47-16 A superseded revision does no extraction

- **GIVEN** revision 1 is `processing` or `uploading`, and revision 2 of the same document becomes ready
- **WHEN** the job of revision 1 runs, or the client finishes revision 1
- **THEN** the job does no extraction, no new job exists, and revision 1 stays `superseded`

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

### Requirement: The actions of a case

The test SHALL run each action through the database functions of the API and the worker. A `start` SHALL create a revision. A `finish` or `finishTooLarge` SHALL write only as the finish route writes. An `extracted` or `extractFailed` SHALL end a job of that revision with `end_job`. An `extracted` action with `no_text` SHALL give no text part, and an `extracted` action without it SHALL give one text part, as the worker does.

#### Scenario: An extraction with no text gives no text part

- **GIVEN** a case with an `extracted` action that has `no_text`
- **WHEN** the test runs the action
- **THEN** `end_job` gets no text part, and the model and PostgreSQL both show no text parts for that revision
