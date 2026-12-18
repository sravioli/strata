- Issue: #176
- Status: accepted
- Start date: 2026-12-01
- Decided by: sravioli, 2026-12-18

# Proofs of the archive limit and of the result of an extraction run

## Problem description

Two parts of the extraction are pure logic, but only tests cover them:

1. The archive limit of design 0102. An Office file must not expand to more than 500 MB. A reader adds the bytes of each part to one count, and stops when the count is above the limit.
2. The result of a sandbox run. The worker reads how a run ended. A run ends at a limit (memory, output or time), on a failure of nsjail, on a signal or with an exit code. It then gives the result of the run. The result is text, a failure class for the revision, a failure of the job only, or no write.

A fault in either part has a high cost. A fault in the archive limit lets a zip bomb use the memory of the worker. A fault in the result can store text from a run that the worker stopped. It can also charge a failure of nsjail to the file of a tenant.

Goals:

- Move each part into a pure function in `strata-core`, in the proved subset of design 0009.
- Prove each property below in Lean, with a refinement theorem for each function.

Non-goals:

- The sum of the declared sizes. The `zip` crate calculates it, and design 0009 cannot prove library code. Tests cover it.
- The check of the JSON output (E6 of 0007). It uses serde and strings. Tests cover it.
- The process control in `sandbox.rs`: cgroups, signals, the read of the output and the wall-clock timer. Tests cover it.

## Background and references

- Design 0007 ([#7](https://github.com/sravioli/strata/issues/7)) sets the limits of the sandbox, the exit codes of `strata-extract` and the failure classes.
- Design 0102 ([#102](https://github.com/sravioli/strata/issues/102)) sets the archive limit. It has two checks: the declared sizes of the entries, and a count of the decompressed bytes.
- Design 0009 ([#9](https://github.com/sravioli/strata/issues/9)) sets the proved subset, the definition of "proved" and route 1.
- Design 0049 ([#49](https://github.com/sravioli/strata/issues/49)) proves `revision_step`. That function takes the failure class that this design gives. Its theorem `retry_once` decides which classes retry.

The code today:

- `Counted::read` in `crates/strata-extract/src/archive.rs` adds the bytes of each read to a shared count with a saturating add. It fails the read when the count is above the limit. A later read adds to the same count, so it fails too.
- `Archive::check_declared` compares the sum of the declared sizes with the limit. The `zip` crate gives no sum when the sum overflows `u128`, or when an entry has a data descriptor.
- `run_in` in `crates/strata/src/sandbox.rs` gives a `Stop` from four facts, in one `match`. The facts are an OOM kill, the output limit, a stop by the caller, and the exit status.
- `outcome` in `crates/strata/src/extraction.rs` gives the result from the `Stop` and the check of the output.
- `Exit::from_code` in `crates/strata-extract/src/lib.rs` finds an exit code with an iterator. Design 0009 does not permit iterator chains.

## Requirements

| ID | Requirement |
|---|---|
| P1 | The count of decompressed bytes accepts a read only when the new count is not above the limit. |
| P2 | After one read that is above the limit, each later read of the same archive fails. |
| P3 | A sum of declared sizes that the `zip` crate cannot give, for example a sum that overflows, fails the archive limit. |
| P4 | An OOM kill gives `ExtractionMemory`, whatever the exit code. The output limit comes next, and then a stop by the caller. |
| P5 | A failure of nsjail gives a failure of the job, and no class for the revision. Exit 255, a stop of nsjail on a signal and an error of the wait are failures of nsjail. |
| P6 | A stop by the caller writes no result. |
| P7 | The worker accepts text only from exit code 0 of `strata-extract`, with output that passed the check, and with no other stop. |
| P8 | Each exit code of `strata-extract` gives its class of 0007 and 0161. Each other code below 128 gives `ExtractionCrash`. A code of 128 or more is never an exit code of `strata-extract`. |

The functions run once for each read of a part, and once for each run. They add no measurable time.

## Proposed design

### The functions in `strata-core`

A new module `extraction` in `strata-core` holds five functions and their types. Each is in the proved subset: enums, structs, `match`, `Option`, comparison and a saturating add.

| Function | Input | Result | Replaces |
|---|---|---|---|
| `count_read` | the count, the size of the read, the limit | the new count, and true when it is above the limit | the arithmetic of `Counted::read` |
| `declared_within` | the sum of the declared sizes or no sum, the limit | true when the sum exists and is not above the limit | the compare of `Archive::check_declared` |
| `run_stop` | the OOM kill, the output limit, the stop by the caller, the wait | the `Stop` | the `match` of `run_in` |
| `exit_from_code` | an exit code | the `Exit`, or no value | `Exit::from_code` |
| `run_result` | the `Stop`, and true when the output passed the check | the `RunResult` | the `match` of `outcome` |

The types move with them:

- `Exit` moves from `strata-extract` to `strata-core`. `strata-extract` re-exports it, so its callers do not change. `exit_from_code` and `exit_code` use a `match` on the integer.
- `Stop` moves from `strata` to `strata-core`. `sandbox.rs` re-exports it.
- `Wait` is new: an error of the wait, a stop of nsjail on a signal, or an exit code.
- `RunResult` is new: text, a failure class, a failure of the sandbox, or cancelled. It holds no text parts. `outcome` keeps the parts, and calls the serde check only for exit code 0.

`strata-extract` gets a dependency on `strata-core`. `strata-core` has no dependencies, so the sandbox binary gets no new crate from outside the workspace.

### The callers

- `Counted::read` calls `count_read`, stores the new count, and fails the read when the result is above the limit.
- `check_declared` calls `declared_within` with the result of `decompressed_size`.
- `run_in` builds the `Wait` from the exit status, and calls `run_stop`.
- `outcome` calls `run_result`. For `Text`, it adds the format and the parts from the check.

The behaviour does not change. The L0 and L1 tests of 0007 and 0102 stay, and must pass with no change.

### The Lean side

A model `Strata/Model/Extraction.lean` defines each function on natural numbers and enums. `Strata/Proofs/Extraction.lean` holds the refinement theorems and the theorems below. `scripts/translate.sh` adds the five functions through the table below, as for each accepted design. The CI checks of 0009 apply with no change.

## Alternatives considered

**Prove the functions where they are.** `Counted::read` is a method of `Read` on a reader with a `Cell`. `run_in` is async and reads files of the cgroup. `outcome` calls serde. None of them is in the proved subset, and Charon starts only from `strata-core` (0009). A pure function that the caller calls keeps the I/O outside the proof.

**Differential tests only (route 2).** The functions are small and in the proved subset. Route 1 proves each input, and costs little more than a model. Design 0009 keeps route 2 for code outside the subset.

**Prove the sum of the declared sizes.** The sum is in the `zip` crate. A copy of it in `strata-core` would need the list of entries, a collection that the subset does not permit. A proof of the copy would also say nothing about the code of the crate. The L0 test `a_declared_sum_above_the_limit_or_that_overflows` and TC-102-08 stay.

**Keep `Exit` in `strata-extract`, and copy it into `strata-core`.** Two copies can differ. A move with a re-export keeps one definition.

## Proof obligations

| Theorem | Requirement it covers | Plain-English statement | Lean statement | Rust function it is about |
|---|---|---|---|---|
| `count_within_limit` | P1 | When a read is not above the limit, the new count is the old count plus the size of the read. The new count is not above the limit. | `count_read c n l = ok (c', false) → c'.val = c.val + n.val ∧ c'.val ≤ l.val` | `count_read` |
| `count_over_sticky` | P2 | When the count is above the limit, each read is above the limit, whatever its size. | `c.val > l.val → ∃ c', count_read c n l = ok (c', true) ∧ c'.val > l.val` | `count_read` |
| `count_reads_bounded` | P1, P2 | For each list of reads that starts from 0, the reads before the first read above the limit add to no more than the limit. Each read after it is above the limit too. | `Model.countReads l ns = (accepted, rest) → sum accepted ≤ l ∧ ∀ r ∈ rest, r.over` | `count_read` |
| `declared_no_sum_fails` | P3 | With no sum, the declared sizes fail the limit. With a sum, they pass only when the sum is not above the limit. | `declared_within none l = ok false ∧ (declared_within (some s) l = ok b → (b ↔ s.val ≤ l.val))` | `declared_within` |
| `memory_first` | P4 | An OOM kill gives `Memory`, whatever the other facts are. | `run_stop true o s w = ok .Memory` | `run_stop` |
| `stop_order` | P4 | With no OOM kill, the output limit gives `OutputTooLarge`. With neither, a stop by the caller gives that stop. | `run_stop false true s w = ok .OutputTooLarge ∧ run_stop false false (some x) w = ok x` | `run_stop` |
| `nsjail_failure_not_charged` | P5 | An error of the wait gives a failure of the sandbox when no other fact applies. A stop of nsjail on a signal and exit code 255 do too. A failure of the sandbox gives no failure class. | `w = .Error ∨ w = .Signal ∨ w = .Code 255 → run_stop false false none w = ok .SandboxFailure` and `run_result .SandboxFailure v = ok .SandboxFailure` | `run_stop`, `run_result` |
| `cancelled_writes_nothing` | P6 | The result is `Cancelled` exactly when the stop is `Cancelled`. | `run_result s v = ok .Cancelled ↔ s = .Cancelled` | `run_result` |
| `text_only_from_clean_exit` | P7 | The result is text exactly when the exit code is 0 and the output passed the check. Also, there is no OOM kill, no output limit and no stop by the caller. | `run_stop m o s w = ok x → run_result x v = ok .Text ↔ (m = false ∧ o = false ∧ s = none ∧ w = .Code 0 ∧ v = true)` | `run_stop`, `run_result` |
| `exit_codes` | P8 | Each `Exit` has a code below 128, and the code gives that `Exit` again. A code of 128 or more gives no `Exit`. | `exit_code e = ok c → c.val < 128 ∧ exit_from_code c = ok (some e)` and `c.val ≥ 128 → exit_from_code c = ok none` | `exit_code`, `exit_from_code` |
| `exit_classes` | P8 | Exit codes 10 to 15 give `UnsupportedFormat`, `EncryptedFile`, `MalformedFile`, `ExtractionOutputTooLarge`, `ArchiveTooLarge` and `ExtractionMemory`. Each other code below 128 except 0 gives `ExtractionCrash`. Exit code 0 with output that failed the check gives `InvalidOutput`. | `run_result (.Exit c) v = ok (.Failed (Model.exitClass c))` for each `c ≠ 0`, with `Model.exitClass` as the table of 0007 and 0161, and `run_result (.Exit 0) false = ok (.Failed .InvalidOutput)` | `run_result` |
| `signal_codes` | P5, P8 | With no other fact, exit code 137 gives `Timeout`, and each other code from 128 to 254 gives `Crash`. | `run_stop false false none (.Code 137) = ok .Timeout ∧ (128 ≤ c < 255 ∧ c ≠ 137 → run_stop false false none (.Code c) = ok .Crash)` | `run_stop` |
| `extraction_total` | 0009 | The five functions give a result for each input and never stop with an error, and the result is the result of the model. | `∀ …, ∃ r, f … = ok r ∧ abs r = Model.f …` for each function | `count_read`, `declared_within`, `run_stop`, `exit_from_code`, `run_result` |

`count_reads_bounded` is a theorem of the model over a list. It applies to the Rust code through the refinement theorem of `count_read`. The proofs rest on one assumption: one archive has one count, and `Counted` stores each new count before the next read. A `Cell` in one thread gives this. L0 tests check it.

## Impacts

### Infrastructure

N/A. No service, storage or metric changes. The metric labels of 0133 come from `class` in `extraction.rs`, which does not change.

### Security and tenant isolation

- The archive limit and the result of a run are a part of the protection against a hostile file (0007, 0102). The proofs show that the logic has no gap for any input, not only for the inputs of the tests.
- The proofs do not cover the facts that the functions get: the read of `memory.events`, the output limit and the exit status. A fault there gives a correct result from a false fact. The L1 tests TC-7-04, TC-7-05, TC-7-06 and TC-7-13 stay.
- `strata-extract` runs in the sandbox. The new dependency is a crate of the workspace with no dependencies, so the sandbox gets no new code from outside.

### Data and migration

N/A. No data changes.

### Developer

- A change to one of the five functions needs a new translation and new proofs in the same pull request (0009).
- The Lean build gets one model and one proof file.

## Test cases

The proofs replace no test. The L0 tests of `archive.rs`, `extraction.rs` and `sandbox.rs` stay and pass with no change. Each of them now also calls the functions in `strata-core`. These L1 test cases cover the code outside the proofs, and stay: TC-7-03, TC-7-04, TC-7-05, TC-7-06, TC-7-13 and TC-102-08.

| ID | Level | Given, when, then | Decided by | Automated test |
|---|---|---|---|---|
| TC-176-01 | L0 | Given each pair of an `Exit` and its code in the table of 0007. When the test calls `exit_code` and `exit_from_code`. Then each code is the code of 0007, and gives the same `Exit` again. | | pending |
| TC-176-02 | L0 | Given the theorems of this table. When the verification job of CI runs. Then each theorem exists, depends only on the standard axioms, and is about the current translation of `strata-core`. | | pending |

## Unresolved questions

- None for the owner. The names of the functions and the types can change in implementation. The table above then changes with them.

## Changelog

- 2026-12-01: Created (#176, [diff](https://github.com/sravioli/strata/pull/178/files#diff-954302671c13781647b00dcd922bffbe1df6c914b5dd423ea843f534528d16fc)).
