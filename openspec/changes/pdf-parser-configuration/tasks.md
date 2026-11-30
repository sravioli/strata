# Tasks

Each group ends with `make` and `make l1` green. Poppler stays until group 6 replaces it.

## 1. Tools

- [x] 1.1 Add `scripts/install-parsers.sh`. It downloads four files and checks the SHA-256 of each against `.github/requirements/tools.env`:
  - the Temurin JRE 21.0.13.1+2 for x86_64 Linux, into `.tools/jre/`,
  - the Temurin JDK 21.0.13.1+2 for x86_64 Linux, into `.tools/jdk/`, for the build only,
  - `pdfbox-app-3.0.8.jar`, into `.tools/pdfbox/pdfbox-app.jar`,
  - `pdfium-linux-x64.tgz` of `bblanchon/pdfium-binaries` `chromium/8179`, with `libpdfium.so` into `.tools/pdfium/`.

  Use the SHA-256 values of the proposal for the JRE, PDFBox and PDFium. Read the SHA-256 of the JDK from the checksum file of Adoptium. Check the jar against the SHA-512 of Apache before you write its pin. A SHA-256 that is different stops the script, and the script installs nothing. Add a test in `scripts/tests/` for a download with a wrong SHA-256. Use the `security-and-hardening` skill. Verify: the script installs the four, the test passes, and `make lint` passes.
- [x] 1.2 Add `java/PdfboxText.java`. It reads the PDF on standard input, calls `PDFTextStripper` with its defaults and a page end of form feed, and writes UTF-8 text on standard output. It exits with 0, with 11 for `InvalidPasswordException`, and with 12 for each other error of PDFBox. It writes nothing to standard output on an error. Compile it with the `javac` of `.tools/jdk/` into `.tools/pdfbox/classes/`, with `--release 21`. Add rules for 1.1 and 1.2 to `make setup`. `make setup` warns when `mutool` is missing. Verify: `make setup` compiles the class, and the JRE of `.tools/jre/` runs it on `crates/strata-tests/fixtures/two-pages.pdf` with a form feed after each page.
- [x] 1.3 In `.github/workflows/ci.yml`, set `runs-on: ubuntu-26.04` for the `rust`, `l1` and `l2` jobs. Add `mupdf-tools`, the install of 1.1 and the compile of 1.2 to these jobs. Keep `poppler-utils` until group 6. Cache `.tools/jre/`, `.tools/jdk/`, `.tools/pdfbox/` and `.tools/pdfium/` by the pins. Use the `ci-cd-and-automation` skill. Add the test of the scenario "The runner of the parsers" to `scripts/tests/`. Verify: in a pull request, each job passes, `mutool -v` prints its version in the log, and `make lint` passes (actionlint, zizmor).
- [x] 1.4 Run `mutool`, PDFium (the `pdfium_text` program of #164, built against `.tools/pdfium/`) and the class of 1.2 on the JRE in nsjail, with the mounts and limits of `crates/strata/src/sandbox.rs`. Give `mutool` the file at `/in.pdf`. Give the JVM `pids.max` 16 and `LD_LIBRARY_PATH`. Do it locally and on the CI runner (Ubuntu 26.04, MuPDF 1.27.0). For each fixture of `crates/strata-tests/fixtures/`, record the exit code, the form feed after each page, and the text. Record also each data folder that `mutool` reads, as `pdftotext` reads `/usr/share/poppler`. If a result is different from the probe of the proposal, or a parser writes a log line to standard output, stop and tell the owner. Verify: a comment on #161 lists each result for each system.

## 2. clean

- [x] 2.1 Add `clean` to `crates/strata-extract/src/lib.rs` as a pure function, with the steps of the requirements "Soft hyphens go" and "Bidi controls and control characters go". Use it in `pdf_document` on each page, in place of the removal of NUL. Change the test `a_text_loses_its_nul_characters`: a NUL now becomes a space. Add L0 tests for each scenario of `clean` in the `pdf-parser` spec. Verify: `cargo test -p strata-extract` passes.

## 3. The check of Cargo.lock

- [x] 3.1 Add `scripts/check-no-mupdf-link.py`. It reads `Cargo.lock` and fails when a package name starts with `mupdf` or is `fitz`, and names the package. Add it to `make lint` and to the lint job of CI. Add the tests of TC-161-09 and of the scenario "The Cargo.lock of the repository" to `scripts/tests/`. Verify: the tests pass, `make lint` passes, and the pending marker of TC-161-09 is gone.

## 4. The class ParserNotEnabled

- [x] 4.1 Add `ParserNotEnabled` to `FailureClass` in `crates/core/src/revision.rs`. It does not retry. Add L0 tests of `revision_step` with `ExtractFailed(ParserNotEnabled)`. Run `make verify` to regenerate `lean/Strata/Generated/StrataCore.lean`. Add `parserNotEnabled` to `FailureClass` in `lean/Strata/Model/Revision.lean`, with no retry, and to `absClass` in `lean/Strata/Proofs/Revision.lean`. The theorem statements do not change. If a proof needs a new lemma, tell the owner in plain English. Verify: `make verify` passes with no `sorry`, and `cargo test -p core` passes.

## 5. Schema and API

- [x] 5.1 Add `crates/strata/migrations/V7__pdf_parser.sql`:
  - the column `pdf_parser text not null default 'accurate'` on `revisions`, with a check that permits `accurate`, `fast` and `robust`,
  - `ParserNotEnabled` in the check of `error_class`.

  The grants do not change. Add the class to the list of `crates/strata/src/db/upload.rs` that maps the classes to text. Verify: `make sql` passes, and `strata migrate` applies V7 on a database with V6. The L1 tests of the scenarios "A value out of the list" and "The class ParserNotEnabled" pass.
- [x] 5.2 Add the parse of `STRATA_PDF_PARSERS`, with the default `accurate,robust`, in one function that the API and the worker use. A value that is not one of the three, an empty item and an empty list each give an error that names the variable. Add L0 tests. Verify: the L1 test of the scenario "A list that is not valid" passes for `strata api` and `strata worker`.
- [x] 5.3 Add the optional field `pdf_parser` to `check_start` and `StartBody`, and write it in `NewRevision` for both start routes. The API answers `400` to a value that is not in its list. Verify: the L1 tests TC-161-02 and TC-161-08 pass. The L1 tests of the scenarios "Values that are not one of the three", "No value gives accurate" and "The next revision holds its own value" pass. The tests of `document-upload` pass with no change. Remove the pending markers of TC-161-02 and TC-161-08.

## 6. The parsers in the sandbox

The tasks of this group land in one commit, because the real `strata-extract` needs its argument and its mounts at the same time.

- [x] 6.1 `strata-extract` takes the value of `pdf_parser` as its one argument. A missing argument, or a value that is not one of the three, gives `Crash`. It keeps one thread. The parsers:
  - `accurate` runs `/usr/bin/mutool draw -q -F text -o - /in.pdf`.
  - `fast` uses `pdfium-render` 0.9.6, with no default features and the features `pdfium_latest` and `thread_safe`. It binds `/pdfium/libpdfium.so`, loads the bytes, and writes the text of each page with a form feed after it.
  - `robust` runs `/jre/bin/java` with the flags of the requirement "The run of robust", `-cp /pdfbox/classes:/pdfbox/pdfbox-app.jar PdfboxText`, and the bytes on standard input. It writes the bytes, closes the pipe, and then reads the output.

  Map the failures as the proposal says. Remove `PDFTOTEXT` and `pdftotext_failure`. Replace `crates/strata-extract/tests/pdftotext.rs` with L0 tests of each fixture with each value, outside the sandbox. The tests give the paths of `mutool`, the file, PDFium, the JRE and PDFBox to an internal function of the crate. Add `pdfium-render` to `deny.toml` if its licence needs it. Verify: each fixture gives the class of the spec with each value, `two-pages.pdf` gives two blocks, and `make deny` passes.
- [x] 6.2 Add the settings of the requirement "The settings of the parsers" to the worker. It reads a setting only when its list holds the value of that setting. `STRATA_INPUT_DIR` must exist, belong to the user of the worker, and have no right for the group or for other users. Set each setting in the environment of the L1 tests, in `make dev`, `make l2`, and the `l1` and `l2` jobs. `make l1` and `make dev` create the input folder with mode `0700`. Verify: the L1 tests of the scenarios "A folder of a parser that is missing", "An input folder that other users can read" and "No folder of a parser that is not enabled" pass.
- [x] 6.3 In `crates/strata/src/sandbox.rs`, give `Sandbox::run` the value of `pdf_parser`, and add it as the argument after `/strata-extract`. Mount only the parser of the value, with the data folders that 1.4 found:
  - for `accurate`, `/usr/bin/mutool`, and the file of the run at `/in.pdf` with `--bindmount_ro`,
  - for `fast`, `STRATA_PDFIUM` at `/pdfium`,
  - for `robust`, `STRATA_JRE` at `/jre` and `STRATA_PDFBOX` at `/pdfbox`, `--cgroup_pids_max 16`, and `LD_LIBRARY_PATH=/jre/lib:/jre/lib/server` with `-E`.

  Remove `/usr/share/poppler` and `PDFTOTEXT` from the mounts. Use the `security-and-hardening` skill. Verify: the L0 test of the arguments checks `pids.max` 2 and no `-E` for `accurate` and `fast`, and `pids.max` 16 and one `-E` for `robust`.
- [x] 6.4 Each run of `accurate` writes the bytes to a new file with a unique name in `STRATA_INPUT_DIR`, and removes the file after the run for each stop. The worker reads `pdf_parser` of the revision at the claim and gives it to the run. For a value that is not in the list of the worker, the worker starts no run. It gives `ExtractFailed(ParserNotEnabled)` to `revision_step`, and ends the job with `Succeed`. Verify: the L1 test of the scenario "The file goes after a stop at a limit" passes. The L1 test of the scenario "A revision with a value that the worker does not enable" passes.
- [x] 6.5 Remove Poppler: `poppler-utils` from the jobs of CI, the warning for `pdftotext` from `make setup`, the comment of `deny.toml` that names Poppler, and the mention of `pdftotext` in `docs/agents/testing.md`. The toolchain list says that `make rust` and `make l1` need `mutool` (`mupdf-tools`), and that `make setup` installs the JRE, the JDK, PDFBox and PDFium. Add the test of the scenario "No Poppler in CI" to `scripts/tests/`. Verify: the test passes, and `git grep -n -i -E 'pdftotext|poppler'` finds no line outside `docs/adr/`, `docs/tech-design/`, `openspec/` and the fixtures.
- [x] 6.6 Run `make` and `make l1`. Verify: each target passes, and the L1 tests with the real `strata-extract` pass with no `pdf_parser`, so with `accurate`.

## 7. Tests of the sandbox and of the worker

- [x] 7.1 Add three behaviours to the test program `hostile-extract`: write to `/in.pdf`, start 10 threads, and print the environment. Add the L1 tests TC-161-10 and TC-161-11 with the sandbox of group 6. TC-161-11 checks that 10 threads start with `robust` and fail with `accurate` and `fast`. It checks the environment of each run, and that the text of a real run of `robust` holds no line of the JVM. Verify: the tests pass, and TC-7-01, TC-7-02, TC-7-05, TC-7-06 and TC-49-10 still pass. Remove the pending markers of TC-161-10 and TC-161-11.
- [ ] 7.2 Add the attribute `pdf_parser` to `strata.extraction.duration` in `crates/strata/src/telemetry.rs`, and to the span of the extraction. Verify: the L1 test of the scenario "The extraction time by value" passes, and TC-133-04 passes.
- [ ] 7.3 Add L1 tests with the real `strata-extract` and each of the three parsers in the sandbox. Each test goes from an upload through the finish to the end of the job. Add these tests:
  - TC-161-01, TC-161-03, TC-161-06 and TC-7-11,
  - "A file that is not PDF with a value",
  - "The folders in the sandbox".

  Add a fixture PDF with a bidi mark, a stray control character and a soft hyphen in its text, with a `.ps` source as for the other fixtures. Run these scenarios of `extraction-sandbox` with each value: TC-7-07, TC-7-08, "The known text of a PDF", "A PDF with a content type that is not PDF", "A format that is not PDF", "A PDF with a user password", "A PDF with only an owner password" and "A PDF with a broken structure". Verify: the tests pass. Remove the pending markers of TC-161-01, TC-161-03, TC-161-06 and TC-7-11.
- [ ] 7.4 Add the L2 test TC-161-04 to `crates/strata-tests/tests/l2.rs`: an upload with `robust`, the poll of the status, and a search for a word of the file. Verify: `make l2` passes, and TC-49-01 still passes. Remove the pending marker of TC-161-04.

## 8. The tracker

- [x] 8.1 Edit the body of #103: PDFium, `pdf_parser` and TC-7-11 move to #161. #103 keeps the other limits and failure classes of 0007 and the seccomp allowlist. Update the milestone map #107 in the same way. Verify: the bodies of #103 and #107 name #161 for PDFium.

## 9. Docs

- [ ] 9.1 Write the points of the proposal that change a design, in place, as snapshots:
  - In design 0007, add `ParserNotEnabled` to the classes of "Results and failures", with its row: no parser starts, `Failed`, and the job is `Done`.
  - In design 0161, add `ParserNotEnabled`, `STRATA_INPUT_DIR`, `STRATA_PDFIUM`, `STRATA_JRE` and `STRATA_PDFBOX`, the JRE in the sandbox and the JDK for the build only.
  - In ADR 0011 and design 0049, change each statement that names `pdftotext` or Poppler as the parser of the worker.

  Add one Changelog line to each file, with `#161` and the `pull/N/files#diff-<sha256 of the path>` link of the pull request of this change. Do not write "amended" notes or "the owner decided". Use the `domain-modeling` skill for the ADR. Verify: the link of each line opens the diff of that file, and `make lint` passes.
- [ ] 9.2 In designs 0161 and 0007, fill the column "Automated test" of each test case that this change implements. Verify: `python3 scripts/check-test-cases.py` passes.

## 10. Integration and gates

- [ ] 10.1 Run `make`, `make l1`, `make l2` and `make verify`. Verify: each target passes, and the coverage of `CONSTRAINTS.md` is at its number or more. `python3 scripts/check-test-cases.py --report` shows each scenario of this change as `implemented`. Only the scenarios with a `PENDING` marker for #102 or #48 stay pending. If the coverage is below the number, add tests. Do not lower the number.

## Workflow follow-up

- Open the pull request with the `pr` skill, and add it to project 1. Task 9.1 needs its number.
- Update the milestone map #107 and the issue #161 when the pull request opens and when it merges.
- Archive the change with `/openspec-archive-change` after the owner merges the pull request.
