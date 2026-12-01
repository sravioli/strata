# Tasks

Each group ends with `make` and `make l1` green. Use the `ponytail`, `rust-router`, `tdd` and `security-and-hardening` skills for the code of each group.

## 1. Dependencies, first bytes and exit codes

- [x] 1.1 Add to `crates/strata-extract/Cargo.toml`, each with an exact version: `zip` `=9.9.0` with `default-features = false` and the feature `deflate`, `quick-xml` `=0.42.0`, `calamine` `=0.39.0`, `csv` `=1.4.0` and `cfb` `=0.16.0`. Verify: `make deny` passes. `cargo tree -p strata-extract -e normal` shows one version of `zip`, `quick-xml` and `cfb`, and no `bzip2`, `zstd`, `lzma-rust2`, `ppmd-rust` or `aes` crate.
- [x] 1.2 Add a pure function to `strata-extract` that reads only the first bytes and gives `pdf`, `zip`, `cfb` or `other`. `detect` and the worker use it. Add the exit code `ArchiveTooLarge = 14` to `Exit` and `Exit::ALL`. In `crates/strata/src/extraction.rs`, map it to the class `ArchiveTooLarge` and the label `ArchiveTooLarge`. Verify: the L0 tests of the first bytes and of the exit codes pass, with 14 in `each_exit_code_is_below_128_and_reads_back`.
- [x] 1.3 Add a pure function `csv_hint(content_type, file_name)` to `strata-extract`, with the rule of the requirement "The CSV hint selects a reader only for text". Verify: L0 tests pass for `text/csv`, `Text/CSV; charset=utf-8`, `data.CSV`, `data.txt` with `text/plain`, `text/csvx`, and an empty name.
- [x] 1.4 Add the module of test files to `strata-extract`, behind the feature `fixtures` and `cfg(test)`. It builds a DOCX, PPTX, XLSX or CSV file, a CFB container, and a plain ZIP archive in memory, from the text that a test gives. XLSX needs a minimal workbook, with no new dependency. Add the feature to the dev-dependency of `strata-tests`. Verify: an L0 test opens each built archive with `zip` and finds its main part.

## 2. The output format and the location kind

- [x] 2.1 Rename the field `pages` to `count` in the output of `strata-extract` and in the check of the worker. Give `Part` the location kind of its block. The check accepts only the kind of the `format` of the table of design 0102, and the formats `pdf`, `docx`, `pptx`, `xlsx` and `csv`. Change the L0 tests of `check`, and add the scenario "A kind that is not the kind of the format". Verify: `cargo test -p strata-extract -p strata` passes.
- [x] 2.2 Add `crates/strata/migrations/V8__section_location.sql`. It replaces the check of `text_parts.location_kind` with a check that permits `page`, `section`, `sheet` and `slide`. The grants do not change. `END_JOB` in `crates/strata/src/db/job.rs` writes the kind of each part from a new array parameter, in place of the literal `'page'`. Use the `postgres` skill. Verify: `make sql` passes, and `strata migrate` applies V8 on a database with V7. The L1 tests of the scenarios "A value out of range" and "The kind section" pass, and the tests of `search.rs` pass.

## 3. Detection, CFB and CSV

- [x] 3.1 `strata-extract` takes an optional second argument, `csv`. Each other second argument, and a third argument, give `Crash`. `run` detects the format in the order of the requirement "The extraction process detects the format from the bytes". It reads the central directory of a ZIP archive with `zip` and decompresses no entry. A central directory that `zip` cannot read gives `MalformedFile`. Verify: L0 tests pass for each step of the order, TC-7-07 and the plain ZIP archive.
- [x] 3.2 A CFB container with the stream `EncryptedPackage` at its root gives `EncryptedFile`. Each other container gives `UnsupportedFormat`. Use `cfb`. Verify: L0 tests pass for both containers.
- [x] 3.3 The CSV reader: the text check with the removal of one byte order mark, then `csv` with the comma, `flexible(true)` and no header row. It writes one block `section` 1, with one line for each record and a tab between the fields, through `clean`. It stops with `OutputTooLarge` above 50 MB of text. Verify: L0 tests pass for the scenarios of `document-formats` on CSV and on bytes that are text, and for 50 MB and one byte of text.

## 4. The archive limit and DOCX

- [x] 4.1 Add the archive limit: the sum of the uncompressed sizes of the central directory with `checked_add`, and one counter for each archive that wraps the reader of each entry. The sum or the count above 500 MB gives `ArchiveTooLarge`. Verify: L0 tests pass for a sum above the limit, a sum that overflows, and a counter that passes the limit inside one entry and across two entries.
- [x] 4.2 The DOCX reader with `quick-xml`, streaming from the entry through the counter:
  - the outline level of each style of `word/styles.xml`, with the chain of `w:basedOn` to a depth of 10,
  - the text of the body by the rules of the requirement "The text of the body of a DOCX file",
  - the sections by the rules of the requirement "The sections of a DOCX file",
  - the section of each reference of a footnote, an endnote and a comment.

  It stops with `OutputTooLarge` above 50 MB of text. XML that `quick-xml` cannot parse, and a missing `word/document.xml`, give `MalformedFile`. Verify: L0 tests pass for each scenario of the DOCX requirements of `document-formats`.
- [x] 4.3 The other parts of DOCX: the footnotes, the endnotes and the comments go into the section of their reference, and the headers and the footers go into section 1. Each part goes through the counter and the text limit. Verify: the L0 part of TC-102-11 passes.

## 5. PPTX

- [x] 5.1 The PPTX reader: the order of `p:sldIdLst` in `ppt/presentation.xml`, the targets of `ppt/_rels/presentation.xml.rels`, the text of each slide, and the notes from the relationship of the slide of type `notesSlide`. Each part goes through the counter and the text limit. A relationship that points to no part gives `MalformedFile`. Verify: L0 tests pass for TC-102-02, the notes of TC-102-11, a hidden slide, and the scenario "A relationship to a missing part".

## 6. XLSX

- [x] 6.1 The XLSX reader: the check of the declared sizes, then `calamine` on the bytes in memory. Each worksheet in the order of the workbook gets its number, and a chart sheet gets none. One line for each row with a value, a tab between cells, and no empty cells at the end of a row. An error of `calamine` gives `MalformedFile`. It stops with `OutputTooLarge` above 50 MB of text. Verify: L0 tests pass for TC-102-03, a hidden worksheet, and a formula with a cached value.

## 7. The worker and the sandbox

- [x] 7.1 `READ_REVISION` reads `content_type` and `file_name`. The worker calls `csv_hint` and gives `csv` as the second argument of `strata-extract` when it is true. Verify: the L0 test of the arguments of nsjail checks `-- /strata-extract accurate csv` with the hint, and no second argument with no hint.
- [x] 7.2 `Sandbox::run` mounts the parser of the value, its process limit and its variable only when the first bytes give `pdf`. A file that is not PDF gets no parser mount, `pids.max` 2, no `-E` and no file at `/in.pdf`. A worker with no setting of a parser can run a file that is not PDF. Verify: the L0 test of the scenario "No PDF parser for a file that is not PDF" passes.
- [x] 7.3 Move the check of `pdf_parser` against `STRATA_PDF_PARSERS` after the read of the bytes. It applies only when the first bytes give `pdf`, and then gives `ExtractFailed(ParserNotEnabled)` with no run. Verify: the L1 tests of the scenarios "A revision with a value that the worker does not enable" and "A DOCX file with a value that the worker does not enable" pass.
- [x] 7.4 The label `format` of the span and the metric: the `format` of the output on success, and otherwise the result of the function of 1.2. Verify: the L1 test of the scenario "The format of an Office file" passes in `crates/strata-tests/tests/telemetry.rs`.
- [x] 7.5 Add the L1 tests in the sandbox, with the files of 1.4: TC-7-03, TC-7-09, TC-102-01 to TC-102-09, TC-102-11, TC-161-07, the scenario "A DOCX file with more than 50 MB of text", and the scenario "Broken XML in a DOCX file". The file of TC-102-08 holds many small XML comments, and its central directory and local header give a small size. Verify: `make l1` passes, and each test runs in nsjail with the limits of 0007.

## 8. Search and documents

- [x] 8.1 Add the L2 test TC-102-10 to `crates/strata-tests/tests/l2.rs`: a DOCX, a PPTX, an XLSX and a CSV file, each with one known word, and a search for each word that gives the location of the word. Verify: `make l2` passes.
- [x] 8.2 Write the points of the proposal that change a design into design 0102 ("The worker", "The CSV hint", "The archive limit" and TC-102-08 with `MalformedFile`), design 0007 (an XLSX archive with false sizes gets `MalformedFile`) and design 0161 (the check of `pdf_parser` only for a PDF, and no parser mount for a file that is not PDF). Fill the column "Automated test" of TC-102-01 to TC-102-11 in design 0102, of TC-7-03 and TC-7-09 in design 0007, and of TC-161-07 in design 0161. Add a Changelog line to each file that changes. Use the `asd-ste100` skill. Verify: `make prose lint test-cases` passes, and no scenario of this change has the marker `PENDING`.
- [ ] 8.3 Run `make`, `make l1` and `make l2`. Verify: each target passes, and the coverage stays at 90% or more.

## Workflow follow-up

- Open the pull request with `Closes #102`, and add it to the project.
- After the merge, archive the change with `openspec-archive-change`.
