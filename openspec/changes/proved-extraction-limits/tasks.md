# Tasks

`make verify` enforces the 0176 table as soon as a function that it names exists in `crates/core/src`. So groups 1 to 3 land in one commit: the Rust functions, the translation and the proofs.

## 1. The functions in `strata-core`

- [ ] 1.1 Add the module `extraction` to `crates/core`, with `Exit` (moved from `strata-extract`, with `ALL`, `code` and `from_code`), `exit_code` and `exit_from_code` (each a `match` on the integer, with no cast and no iterator). Move the exit-code test of `strata-extract` with it, and give it the ID TC-176-01. Remove the PENDING marker of TC-176-01. Verify: `cargo test -p strata-core` passes.
- [ ] 1.2 Add `count_read` (a saturating add and one compare) and `declared_within` (`Option<u128>` and the limit) to the module. Verify: L0 tests of the module pass for a read at the limit, a read above it, and no sum.
- [ ] 1.3 Move `Stop` from `strata` to the module. Add `Wait` (an error of the wait, a stop of nsjail on a signal, or an exit code), `run_stop` (the `match` of `run_in`), `RunResult` (text, a failure class, a failure of the sandbox, or cancelled) and `run_result` (the `match` of `outcome`, with true when the output passed the check). Verify: `cargo test -p strata-core` passes.

## 2. The callers

- [ ] 2.1 Give `strata-extract` a dependency on `strata-core`. Re-export `Exit` from `strata-extract`. `Counted::read` calls `count_read` and stores the new count before it returns. `Archive::check_declared` calls `declared_within` with the result of `decompressed_size`. Verify: the L0 tests of `archive.rs` and `lib.rs` pass with no change.
- [ ] 2.2 Re-export `Stop` from `sandbox.rs`. `run_in` builds the `Wait` from the exit status and calls `run_stop`. `outcome` runs the check of the output only for `Stop::Exit(0)`, calls `run_result`, and adds the format and the parts for `Text`. Verify: the L0 tests of `extraction.rs` and `sandbox.rs` pass with no change.
- [ ] 2.3 Check that the sandbox binary gets no crate from outside the workspace. Verify: `cargo tree -p strata-extract --edges normal` adds only `strata-core`, and `make deny` passes.

## 3. The translation and the proofs

- [ ] 3.1 Run `scripts/translate.sh`. The table of 0176 gives the start points. Verify: `scripts/translate.sh --check` passes, and the translation has the six functions.
- [ ] 3.2 Write `lean/Strata/Model/Extraction.lean`: each function on natural numbers and enums, `Model.exitClass` as the table of 0007 and 0161, and `Model.countReads` over a list of reads. Verify: `lake build Strata.Model.Extraction` passes.
- [ ] 3.3 Write `lean/Strata/Proofs/Extraction.lean`, in `namespace Strata`: the 13 theorems of the 0176 table and a `<function>_refines` theorem for each function. Use no `native_decide`. Import both files in `lean/Strata.lean`. Remove the PENDING marker of TC-176-02. Verify: `python3 scripts/check-proofs.py` passes.
- [ ] 3.4 If a name or a Lean statement of the table must change to fit the translation, change the table of 0176 and add a line to its Changelog. Keep the plain-English statements. Verify: `make prose` passes, and `check-proofs.py` passes on the new table.

## 4. The checks

- [ ] 4.1 Run `make verify`, `make lint`, `make test-cases` and the L1 tests TC-7-03, TC-7-04, TC-7-05, TC-7-06, TC-7-13 and TC-102-08. Verify: each passes with no change to a test.
