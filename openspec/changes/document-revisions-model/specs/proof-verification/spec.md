# Spec Delta

## ADDED Requirements

### Requirement: Fresh case file

The `verify` job SHALL run `lake exe document-cases`, and SHALL compare its output with `lean/cases/document.json` byte for byte. A difference SHALL fail the job. The output of the program SHALL be the same on each run.

#### Scenario: TC-78-02 A case file that differs from the model fails

- **GIVEN** a case file that differs from the output of `lake exe document-cases`
- **WHEN** the verification job of CI runs
- **THEN** the job fails, and names the case file
- **PENDING** the check of this change (task 3.2)
