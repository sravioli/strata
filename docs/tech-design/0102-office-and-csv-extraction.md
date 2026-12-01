- Issue: #102
- Status: accepted
- Start date: 2026-12-01
- Decided by: sravioli, 2026-12-01

# Extraction of DOCX, PPTX, XLSX and CSV

## Problem description

Tech design 0007 decides that v1 extracts PDF, DOCX, PPTX, XLSX and CSV in the sandbox, and it selects a crate for each format. The walking skeleton extracts only PDF (design 0049). This design gives the details that 0007 does not give:

- How `strata-extract` finds each format from the bytes.
- The location of a search hit in each format. A DOCX file and a CSV file have no pages, and `text_parts` permits only `page`, `sheet` and `slide`.
- How `strata-extract` finds a CSV file. A CSV file has no magic bytes, and TC-7-07 does not let the file name select a parser.
- The text of each format, the output fields, and the archive limit.

Goals: extract the text of DOCX, PPTX, XLSX and CSV in the sandbox of 0007, with the limits of 0007. Give each search hit a location that a reader can find in the file.

Non-goals:

- Plain-text formats other than CSV: `.txt`, Markdown, JSON and others ([#149](https://github.com/sravioli/strata/issues/149)).
- Legacy Office formats DOC, PPT and XLS ([#76](https://github.com/sravioli/strata/issues/76)).
- Decryption of a file with a password ([#98](https://github.com/sravioli/strata/issues/98)).
- The limits and classes of 0007 other than `ArchiveTooLarge`, `UnsupportedFormat` and `EncryptedFile` for Office files ([#103](https://github.com/sravioli/strata/issues/103)).

## Background and references

- 0007 selects the crates: `zip` and `quick-xml` with a small reader for DOCX and PPTX, `calamine` for XLSX, and `csv` for CSV. It sets the limit of 500 MB for the expanded size of an archive, and the class `ArchiveTooLarge`.
- 0007 gives `EncryptedFile` to an Office file with a password. Such a file is a Compound File Binary (CFB) container with the stream `EncryptedPackage`.
- 0049 splits each block of the output into parts of at most 64 KB. Each part has a location: `location_kind` and `location_number`.
- 0145 gives one search hit for each location, with the best part of the location.
- DOCX, PPTX and XLSX are Office Open XML (ECMA-376): ZIP archives of XML parts. A DOCX file has no pages. Word computes the pages when it shows the file, so the page of a word is not in the file.

The versions on crates.io on 2026-12-01:

| Crate | Version | Licence |
|---|---|---|
| `zip` | 9.9.0 | MIT |
| `quick-xml` | 0.42.0 | MIT |
| `calamine` | 0.39.0 | MIT |
| `csv` | 1.4.0 | Unlicense OR MIT |
| `cfb` | 0.16.0 | MIT |

`calamine` 0.39.0 uses `zip` with only the feature `deflate`, `quick-xml` 0.42 and `cfb` 0.16. Thus `strata-extract` uses the same versions, and the build has one copy of each crate.

## Requirements

- `strata-extract` finds DOCX, PPTX, XLSX and CSV, and writes the text of each one.
- A search hit in each format points to a location that a reader can find in the file.
- An archive that expands above 500 MB fails with `ArchiveTooLarge`, and the worker continues with other jobs (TC-7-03).
- An Office file with a password fails with `EncryptedFile`.
- The file name and the declared content type never select a parser for binary bytes (TC-7-07).
- The parsers are safe Rust, with no native code.

## Proposed design

### Formats and locations

| Format | `format` | Location | Number |
|---|---|---|---|
| PDF | `pdf` | `page` | The page, from 1 |
| DOCX | `docx` | `section` | The section, from 1 (see "DOCX") |
| PPTX | `pptx` | `slide` | The slide in the order of the presentation, from 1 |
| XLSX | `xlsx` | `sheet` | The worksheet in the order of the workbook, from 1 |
| CSV | `csv` | `section` | Always 1. The file is one section. |

`section` is a new location kind. A section is a part of a file that starts at a heading, or the whole file when the file has no headings. #149 can use `section` for text files.

### Detection

`strata-extract` reads the first bytes, in this order:

1. `%PDF-`: PDF, as in 0161.
2. `PK\x03\x04`: a ZIP archive. `strata-extract` reads the central directory of the archive, and decompresses no entry. An archive with the entry `word/document.xml` is DOCX. An archive with `ppt/presentation.xml` is PPTX. An archive with `xl/workbook.xml` is XLSX. Each other archive gives `UnsupportedFormat`, for example a plain ZIP, an OpenDocument file or an EPUB. A central directory that `zip` cannot read gives `MalformedFile`.
3. `D0 CF 11 E0 A1 B1 1A E1`: a CFB container. A container with the stream `EncryptedPackage` at its root gives `EncryptedFile`. Each other container gives `UnsupportedFormat` (#76).
4. Each other file is text when all its bytes are valid UTF-8 and no byte is NUL. A UTF-8 byte order mark at the start is permitted, and `strata-extract` removes it. Text with the CSV hint is CSV. Text with no CSV hint gives `UnsupportedFormat` (#149).
5. Each other file gives `UnsupportedFormat`.

Office files with macros (`.docm`, `.pptm`, `.xlsm`) have the same parts, and `strata-extract` reads them the same way. It reads no macro.

### The CSV hint

The worker reads `content_type` and `file_name` of the revision. The revision has the CSV hint when one of these is true:

- The media type of `content_type`, with no parameters, is `text/csv`, in any case.
- `file_name` ends with `.csv`, in any case.

The worker gives the hint to `strata-extract` as a second argument, `csv`. The first argument stays the value of `pdf_parser`. A second argument that is not `csv`, and a third argument, give `Crash`, as a first argument that is not one of the three values does.

The hint selects a reader only in step 4 of "Detection", when the bytes are already text. It never selects a parser for bytes that are not text. Thus a ZIP archive with the name `report.csv` is DOCX, PPTX, XLSX or `UnsupportedFormat`, from its bytes (TC-7-07). The worst result of a false hint is that a text file becomes CSV. The CSV reader is safe Rust, and the text of a CSV file is close to the text of the file.

### DOCX

`strata-extract` reads `word/document.xml` and `word/styles.xml` with `quick-xml`. When the archive has them, it also reads the headers, the footers, the footnotes, the endnotes and the comments. See "Other parts of a DOCX file".

The text:

- The text of each `w:t`.
- A tab for each `w:tab`, and a newline for each `w:br` and `w:cr`.
- A newline at the end of each paragraph (`w:p`).
- A tab at the end of each table cell (`w:tc`). The end of the last paragraph of a cell gives no newline, so one row of a table is one line.
- The text of text boxes, because a text box is inside `word/document.xml`.
- No text that a tracked change removes (`w:delText`), and no field codes (`w:instrText`).
- No content of `mc:Fallback`. Word writes a text box two times, in `mc:Choice` and in `mc:Fallback` of `mc:AlternateContent`, so the text comes one time. This rule applies to each Office part.

Sections: a paragraph with the outline level 0 that is in no table cell starts a new section. The outline level comes from `w:outlineLvl` in the properties of the paragraph. When the paragraph has none, it comes from its style in `word/styles.xml`. When that style has none, it comes from the parent style (`w:basedOn`), to a depth of 10. The built-in style "Heading 1" has the outline level 0 in each language of Word. The text before the first such paragraph is section 1. When section 1 has no text, the first heading is in section 1. Thus a file with no headings is one section, and a file that starts with a heading does not start with an empty section.

### Other parts of a DOCX file

The text of these parts goes into a section after the text of the body of that section:

- A footnote, an endnote and a comment go into the section of their reference in `word/document.xml` (`w:footnoteReference`, `w:endnoteReference` and `w:commentReference`, with the same `w:id`). An item with no reference gives no text.
- The headers (`word/header*.xml`) and the footers (`word/footer*.xml`) go into section 1, one time for each part. A header shows on each page, but it is one text, so it gives one hit.

The text of each part follows the rules of the body. Each part goes through the counter of the archive and the limit of the text.

### PPTX

`strata-extract` reads `ppt/presentation.xml` and `ppt/_rels/presentation.xml.rels`. The order of `p:sldId` in `p:sldIdLst` gives the order of the slides. The relationship of each `p:sldId` gives the part of the slide. A hidden slide is a slide too. A relationship that points to no part of the archive gives `MalformedFile`.

The text of a slide: the text of each `a:t`, a newline for each `a:br`, and a newline at the end of each paragraph (`a:p`). The text comes in the order of the XML of the slide. A slide with no text gets no block, as a page with no text in a PDF. The notes of a slide go into the location of the slide, after the text of the slide. The relationship of the slide of type `notesSlide` gives the part of the notes. `strata-extract` does not read the masters or the layouts, because their text shows on each slide and does not tell the slides apart.

### XLSX

Before `calamine` opens the file, `strata-extract` checks the archive limit (see "The archive limit"). Then `calamine` streams the cells of each worksheet in the order of the workbook. A chart sheet gets no number. The reader builds the lines from the cells. Thus a worksheet with few cells far apart does not become a grid of empty cells in memory.

The text of a worksheet: one line for each row with a value, and a tab between the cells of a row. Empty cells at the end of a row give nothing. A cell holds the value that `calamine` gives: the cached value of a formula, the text of a string, and the number of a date. A hidden worksheet is a worksheet too. A worksheet with no value gets no block.

### CSV

`csv` reads the text with the comma as the separator. Records can have different counts of fields, and a field in quotes can hold a newline. `strata-extract` writes one line for each record and a tab between the fields. The quotes go, and a doubled quote in a field becomes one quote. The text of the file is one block of kind `section` with the number 1.

The separator is the comma only. A CSV file with semicolons, which is common in some locales, gives one field for each line. Its text is the same except the semicolons, so search still finds its words.

### The archive limit

The limit is 500 MB of expanded bytes for each archive (0007). `strata-extract` checks it two times:

1. Before it decompresses any entry of a DOCX, PPTX or XLSX archive, it adds the uncompressed sizes in the central directory. Above 500 MB, the result is `ArchiveTooLarge`. A sum that overflows is above the limit.
2. For DOCX and PPTX, it reads each part through one counter for the archive. When the count passes 500 MB, it stops and gives `ArchiveTooLarge`.

The readers stream each part. `quick-xml` reads from the reader of the entry, and `strata-extract` does not read a whole part into memory. Thus check 2 stops a zip bomb before the memory limit.

`calamine` reads the XLSX archive itself, so check 2 does not apply to XLSX.

`zip` stops each entry with an error when it expands beyond its declared size, for DOCX, PPTX and XLSX (`calamine` uses the same reader). Thus an archive whose directory gives false sizes stops at its declared sizes, long before 500 MB and the memory limit, and gets `MalformedFile`. Check 2 stays as a second guard, in case a later version of `zip` drops its check.

### Malformed files

A part that is encrypted in the ZIP itself gives `EncryptedFile`. XML that `quick-xml` cannot parse, a missing part, a relationship that points to no part, and an error of `zip` or `calamine` give `MalformedFile`. A CSV file cannot be malformed after step 4 of "Detection", because `csv` accepts each UTF-8 text.

### Output

The output of `strata-extract` has these fields (0049):

```json
{"format": "docx", "count": 3, "blocks": [{"kind": "section", "index": 1, "text": "…"}]}
```

- `format` is one of `pdf`, `docx`, `pptx`, `xlsx` and `csv`.
- `count` is the count of locations of the file: pages, sections, slides or worksheets. The field is `count`, not `pages`, because a DOCX file has no pages.
- The `kind` of each block is the location kind of the format in the table of "Formats and locations". `index` is the location number.

The readers of DOCX, PPTX, XLSX and CSV run in the process of `strata-extract`, so no pipe limits their text. Each reader counts the bytes of its text, and stops with `OutputTooLarge` above 50 MB (TC-7-06).

The worker check of 0007 accepts only the kind of the format, an `index` from 1 to `count`, and increasing indexes. A location with no text gets no block, as a page with no text in a PDF. A file with no block gets `NoText`. Each text goes through `clean` of 0161.

### Exit codes

`ArchiveTooLarge` gets the exit code 14. The worker maps it to the class `ArchiveTooLarge`, with no retry, as `UnsupportedFormat`.

### The worker

The worker never opens an archive. Its label of the format for metrics and traces comes from the first bytes only: `pdf`, `zip`, `cfb` or `other`. When the extraction succeeds, the label is the `format` of the output.

The worker checks `pdf_parser` against `STRATA_PDF_PARSERS` only for a PDF, after it reads the bytes. A file that is not PDF ignores the value (0161). Thus a DOCX file with a value that the worker does not enable gets its text. The sandbox mounts the parser of the value, with its process limit and its variable, only when the bytes start with `%PDF-`. A file that is not PDF gets no parser mount, `pids.max` 2 and an empty environment.

### Licences

`zip`, `quick-xml`, `calamine` and `cfb` are MIT. `csv` is Unlicense OR MIT, and Strata uses it under MIT. Each licence is in the allow list of `deny.toml`. Each one permits use in a GPL-2.0-or-later program. The crates link into `strata-extract`, so the worker image holds no new program.

## Alternatives considered

**The kind `file` for DOCX, with the number 1.** One location for the whole file. It is simpler, but a report of 200 pages gives one hit with one snippet, and the reader must search the file again.

**Pages for DOCX from explicit page breaks.** The number does not agree with the page that Word shows, because Word computes most pages when it shows the file.

**CSV from the bytes only.** For example, text where the first lines have the same count of commas. Each rule of this kind gives wrong answers for some files, and #149 must then use the same rule for text.

**CSV in #149, with the other text formats.** It keeps the hint out of #102. But CSV is in v1 (E8 of 0007), and the hint of this design is a rule that #149 can extend to other text formats.

**Office files with a password in #103.** The check is a part of the detection of Office files, so it goes with the readers.

**`[Content_Types].xml` for the detection of Office files.** It gives the type of the main part, but `strata-extract` must then decompress and parse XML before it checks the archive limit. The names of the main parts are fixed by ECMA-376, and the central directory holds them.

## Proof obligations

N/A. The design has no theorem. L0 tests cover the detection, the text of each reader, the sections of DOCX and the archive counter. L1 tests cover each format in the sandbox.

## Impacts

### Infrastructure

No new service, queue, secret or program. `strata-extract` is larger. The metrics of the extraction get the labels of the new formats.

Rollout: the migration first, then the worker. The API does not change. A rollback of the worker to a version with no Office readers gives `UnsupportedFormat` to new Office files. A rollback of the migration needs no `section` rows in `text_parts`.

### Security and tenant isolation

Each reader parses untrusted input in the sandbox of 0007, with its limits. The readers are safe Rust. `zip` has only the feature `deflate`, with the backend `zlib-rs` in Rust, so no C codec (bzip2, zstd, lzma) is in the sandbox. The archive limit stops a zip bomb before the memory limit. `zip` stops an archive with false sizes at its declared sizes.

The hint comes from the client, and it is not trusted. It selects a reader only for bytes that are text, and both readers for text are safe Rust. The worker does not open an archive, so a hostile archive reaches only the sandbox.

The hostile corpus of [#48](https://github.com/sravioli/strata/issues/48) gets entries for the new formats. They are a zip bomb, false sizes in the central directory, an archive with many entries, deep XML, and a relationship to a missing part.

### Data and migration

The migration `V8` changes the check of `text_parts.location_kind` to `page`, `section`, `sheet` and `slide`. The table has no `sheet`, `slide` or `section` rows yet, so no row changes.

The response of `QUERY /v1/search` gets the location kind `section`. A client that knows only `page` must accept the new kind. The demo site shows the kind as text, so it needs no change.

### Developer

The L1 tests need small DOCX, PPTX, XLSX and CSV files with known text. The tests make them in code with `zip`, so the repository holds no binary fixtures.

## Test cases

L0 covers the detection of each format, the text of each reader, the sections of DOCX, the archive counter and the CSV hint.

| ID | Level | Given, when, then | Decided by | Automated test |
|---|---|---|---|---|
| TC-102-01 | L1 | Given a DOCX file with text before its first heading and two headings of level 1. When the worker extracts it. Then the text parts have the locations `section` 1, 2 and 3, each with its text. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_01_sections_at_headings_of_level_1` |
| TC-102-02 | L1 | Given a PPTX file of three slides, where slide 2 has no text. When the worker extracts it. Then the text parts have the locations `slide` 1 and 3. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_02_a_slide_with_no_text` |
| TC-102-03 | L1 | Given an XLSX file of two worksheets with known values. When the worker extracts it. Then the text parts have the locations `sheet` 1 and 2, each with the values of its worksheet. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_03_two_worksheets` |
| TC-102-04 | L1 | Given a CSV file with a field in quotes that holds a comma and a newline. When the worker extracts it with the content type `text/csv`. Then the text part has the location `section` 1 and the text of the field with no quotes. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_04_a_field_in_quotes` |
| TC-102-05 | L1 | Given UTF-8 text with the name `data.csv` and the content type `application/octet-stream`. When the worker extracts it. Then it is CSV. The same text with the name `data.txt` and the content type `text/plain` gives `UnsupportedFormat`. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_05_the_name_or_the_content_type_gives_the_hint` |
| TC-102-06 | L1 | Given the bytes of an XLSX file with the name `report.csv` and the content type `text/csv`. When the worker extracts it. Then `calamine` reads it as XLSX. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_06_an_xlsx_file_with_a_csv_name` |
| TC-102-07 | L1 | Given an Office file with a password (a CFB container with the stream `EncryptedPackage`). When the worker extracts it. Then the revision is `Failed` with `EncryptedFile`, and the job is `Done`. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_07_an_office_file_with_a_password` |
| TC-102-08 | L1 | Given a DOCX file whose central directory gives small sizes, and whose `word/document.xml` expands above 500 MB. When the worker extracts it. Then the revision is `Failed` with `MalformedFile`, not `ExtractionMemory`. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_08_false_sizes_in_the_central_directory` |
| TC-102-09 | L1 | Given a ZIP archive with no Office main part, and a CFB container with no `EncryptedPackage`. When the worker extracts each one. Then each revision is `Failed` with `UnsupportedFormat`. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_09_an_archive_and_a_container_that_are_not_office_files` |
| TC-102-11 | L1 | Given a DOCX file with a header, and a footnote and a comment in section 2, and a PPTX file with notes on slide 1. When the worker extracts each one. Then the header is in `section` 1, the footnote and the comment are in `section` 2, and the notes are in `slide` 1. | sravioli, 2026-12-01 | `crates/strata-tests/tests/upload.rs::tc_102_11_headers_notes_and_comments` |
| TC-102-10 | L2 | Given a DOCX, a PPTX, an XLSX and a CSV file, each with one known word. When the worker is done and the client searches for each word. Then the search finds each file, with the location of the word. | sravioli, 2026-12-01 | `crates/strata-tests/tests/l2.rs::tc_102_10_a_search_in_each_format` |

These test cases move from pending to automated in this change:

- TC-7-03: a DOCX file above 500 MB gives `ArchiveTooLarge`.
- TC-7-09: the known text of each format.
- TC-161-07: a DOCX file with `pdf_parser` set to `robust`.

## Unresolved questions

None.

## Changelog

- 2026-12-01: Created (#102, [diff](https://github.com/sravioli/strata/pull/171/files#diff-3407e72102b84ddb79647925d14435dd81326482b161bca69aeb13b598de8727)).
- 2026-12-01: Let `zip` give `MalformedFile` to an archive with false sizes, and checked `pdf_parser` only for a PDF. Skipped `mc:Fallback`, kept a heading in a table in its section, and streamed the cells of XLSX. Gave `EncryptedFile` to a part encrypted in the ZIP, and filled the automated tests (#102, [diff](https://github.com/sravioli/strata/pull/PRNUM/files#diff-3407e72102b84ddb79647925d14435dd81326482b161bca69aeb13b598de8727)).
