# Spec Delta

## MODIFIED Requirements

### Requirement: A revision has five states

A revision SHALL be in one state: `AwaitingUpload`, `Uploaded`, `Ready`, `Failed` or `Superseded`. A `Failed` revision SHALL hold one class: `FileTooLarge` (0006), or a class of 0007: `ExtractionTimeout`, `ExtractionMemory`, `ExtractionCrash`, `ExtractionOutputTooLarge`, `ArchiveTooLarge`, `UnsupportedFormat`, `EncryptedFile`, `MalformedFile`, `InvalidOutput` or `ParserNotEnabled`. A revision in each other state SHALL hold no class. The database SHALL refuse each other state and each other class.

#### Scenario: A state that is not in the list

- **WHEN** a transaction sets the state of a revision to a value that is not in the list
- **THEN** PostgreSQL rejects the write

#### Scenario: The class ParserNotEnabled

- **WHEN** a transaction sets a revision to `Failed` with `ParserNotEnabled`
- **THEN** PostgreSQL accepts the write
