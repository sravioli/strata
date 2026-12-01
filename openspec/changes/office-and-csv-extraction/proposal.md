Issue: #102

# Proposal

## Why

Tech design 0102 decides how `strata-extract` reads DOCX, PPTX, XLSX and CSV in the sandbox of 0007. `strata-extract` reads only PDF now, and gives `UnsupportedFormat` to each other file. This change implements 0102.

## What Changes

- `strata-extract` finds the format from the first bytes, as 0102 says. `PK\x03\x04` is a ZIP archive, and the names of its main parts in the central directory give DOCX, PPTX or XLSX. `D0 CF 11 E0 A1 B1 1A E1` is a CFB container, and the stream `EncryptedPackage` gives `EncryptedFile`. Text is valid UTF-8 with no NUL, and text with the CSV hint is CSV. Each other file gives `UnsupportedFormat`.
- New readers in `strata-extract`, all in safe Rust:
  - DOCX with `zip` and `quick-xml`: the body, the tables, the headers, the footers, the footnotes, the endnotes and the comments, in sections that start at a paragraph with the outline level 0.
  - PPTX with `zip` and `quick-xml`: the text and the notes of each slide, in the order of the presentation.
  - XLSX with `calamine`: one block for each worksheet.
  - CSV with `csv`: one block, `section` 1, with the comma as the separator.
- The archive limit of 500 MB: a check of the declared sizes before a reader decompresses an entry, and a counter of the decompressed bytes for DOCX and PPTX. Both give the new exit code 14, which the worker maps to `ArchiveTooLarge`.
- The readers of DOCX, PPTX, XLSX and CSV stop at 50 MB of text with `OutputTooLarge`.
- The output field `pages` becomes `count`. Each block has the location kind of its format: `page`, `section`, `slide` or `sheet`. The worker check accepts only the kind of the format. **BREAKING** for the output of `strata-extract`, which only the worker reads.
- The worker gives `strata-extract` a second argument, `csv`, when the media type of `content_type` is `text/csv` or `file_name` ends with `.csv`, in any case.
- The worker writes the location kind of each part to `text_parts`. A migration `V8` adds `section` to the check of `text_parts.location_kind`.
- The search response can hold the location kind `section`. The route and its fields do not change.
- The label `format` of the extraction metric and span: the `format` of the output when the extraction succeeds, and otherwise `pdf`, `zip`, `cfb` or `other` from the first bytes. The worker never opens an archive.
- New dependencies of `strata-extract`: `zip` 9.9.0 with only the feature `deflate`, `quick-xml` 0.42.0, `calamine` 0.39.0, `csv` 1.4.0 and `cfb` 0.16.0.

Not in this change:

- Plain-text formats other than CSV, and encodings other than UTF-8 ([#149](https://github.com/sravioli/strata/issues/149)).
- Legacy Office formats ([#76](https://github.com/sravioli/strata/issues/76)), and decryption ([#98](https://github.com/sravioli/strata/issues/98)).
- The other limits and classes of 0007, and the seccomp allowlist ([#103](https://github.com/sravioli/strata/issues/103)).
- The entries of the hostile corpus for the new formats ([#48](https://github.com/sravioli/strata/issues/48)).

## Points that 0102 does not settle

Task 8.2 writes the points that change a design into designs 0102 and 0161.

- **`pdf_parser` for a file that is not PDF.** 0161 says that Strata ignores the field for formats that are not PDF. The worker checks the value against `STRATA_PDF_PARSERS` at the claim, before it reads the bytes. Thus a DOCX file with `fast` fails with `ParserNotEnabled` when the worker does not enable `fast`. The check moves after the worker reads the bytes, and applies only when the bytes start with `%PDF-`. The sandbox mounts the parser of the value, with its process limit and its variable, only for a PDF. A file that is not PDF gets no parser mount and `pids.max` 2. `strata-extract` still gets the value as its first argument, and ignores it for a file that is not PDF.
- **One function for the first bytes.** `strata-extract` and the worker use one pure function that reads only the first bytes and gives `pdf`, `zip`, `cfb` or `other`. Thus the worker and the process agree on a PDF, and the worker opens no archive.
- **The CSV hint as a pure function.** The function that reads `content_type` and `file_name` is in `strata-extract`, with L0 tests. The worker calls it. A second argument that is not `csv` gives `Crash`, as a first argument that is not one of the three values does.
- **Test files in code.** The tests build each DOCX, PPTX, XLSX, CSV and CFB file in code, with `zip` and `cfb`, so the repository holds no binary fixture of these formats. The builders are in a module of `strata-extract` behind the feature `fixtures`, so the L0 tests and the L1 and L2 tests use the same files.
- **False sizes in the central directory.** `zip` 9.9.0 stops each entry with an error when it expands beyond its declared size, for DOCX, PPTX and XLSX (`calamine` uses the same reader). Thus a file with false sizes stops at its small declared size, long before 500 MB and the memory limit, and gets `MalformedFile`. TC-102-08 expects `MalformedFile`, not `ArchiveTooLarge`. The counter of 0102 stays as a second guard, in case a later `zip` drops its check. The sentence of 0007 on an XLSX archive with false sizes changes the same way. The file of TC-102-08 holds many small XML comments, so it has little text.

## Test cases

This change carries these test cases as scenarios with their TC ID:

- 0102: TC-102-01 to TC-102-11.
- 0007: TC-7-03, TC-7-07 and TC-7-09. TC-7-09 loses its marker `PENDING`.
- 0161: TC-161-07. It loses its marker `PENDING`.

## Capabilities

### New Capabilities

- `document-formats`: the text and the locations of DOCX, PPTX, XLSX and CSV, the CSV hint, the archive limit and the text limit of the readers.

### Modified Capabilities

- `extraction-sandbox`: the detection of each format from the bytes, the output with `count` and the location kinds, and the mount of a PDF parser only for a PDF.
- `document-text`: a text part holds one location, and `location_kind` can be `section`.
- `pdf-parser`: the API and the worker ignore `pdf_parser` for a file that is not PDF, and TC-161-07 has its test.
- `observability`: the values of the attribute `format` of the extraction metric and span.

## Impact

- `crates/strata-extract/`: the detection, the five readers, the archive counter, the text limit, the CSV hint, the exit code 14, the module of test files, and the new dependencies.
- `crates/strata/migrations/V8__section_location.sql`: the new kind in the check of `location_kind`.
- `crates/strata/src/`: the check of the output and the kind of each part (`extraction.rs`), the insert of the parts (`db/job.rs`), the read of `content_type` and `file_name` (`db/job.rs`), the place of the check of `pdf_parser` and the label of the format (`worker.rs`), and the mounts (`sandbox.rs`).
- `crates/strata-tests/`: L1 tests of each format in the sandbox, and an L2 test of the search.
- `deny.toml`, if a new crate needs it.
- `docs/tech-design/0102-office-and-csv-extraction.md`, `docs/tech-design/0161-pdf-parser-configuration.md`.
