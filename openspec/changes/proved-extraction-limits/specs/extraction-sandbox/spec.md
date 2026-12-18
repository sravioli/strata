## ADDED Requirements

### Requirement: The proofs of the archive limit and of the result of a run

The Lean proofs SHALL hold each theorem of the "Proof obligations" table of 0176, with no `sorry` and only the standard axioms. A refinement theorem SHALL show that each function of the table agrees with the model in `Strata/Model/Extraction.lean`.

#### Scenario: TC-176-02 The proof check of the archive limit and of the result passes

- **GIVEN** the theorems of the 0176 table
- **WHEN** the verification job of CI runs
- **THEN** each theorem exists, depends only on the standard axioms, and is about the current translation of the core crate
- **AND** the theorems are `count_within_limit`, `count_over_sticky`, `count_reads_bounded`, `declared_no_sum_fails`, `memory_first`, `stop_order`, `nsjail_failure_not_charged`, `signal_codes`, `cancelled_writes_nothing`, `text_only_from_clean_exit`, `exit_codes`, `exit_classes` and `extraction_total`
- **PENDING** the proofs of this change (task 3.3)

### Requirement: One table of exit codes

The exit codes of the extraction process SHALL have one definition, which the extraction process and the worker both use. Each code SHALL be below 128, and SHALL give the same exit value again.

#### Scenario: TC-176-01 Each exit code gives its value again

- **GIVEN** each pair of an exit value and its code in the table of 0007 and 0161
- **WHEN** a test turns the value into its code, and the code into a value
- **THEN** each code is the code of the table, and gives the same value again
- **PENDING** the test of this change (task 1.1)
