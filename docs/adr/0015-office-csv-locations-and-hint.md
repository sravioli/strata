---
status: "accepted"
date: 2026-12-01
decision-makers: sravioli
tech-design: docs/tech-design/0102-office-and-csv-extraction.md
---

# DOCX and CSV use the location `section`, and a hint selects CSV only for text

## Context and Problem Statement

Strata extracts DOCX, PPTX, XLSX and CSV in the sandbox of tech design 0007. A DOCX file and a CSV file have no pages, and `text_parts` permits only `page`, `sheet` and `slide`. A CSV file has no magic bytes, and TC-7-07 does not let the file name select a parser. Where does a search hit in each format point, and how does `strata-extract` find a CSV file? The issue is [#102](https://github.com/sravioli/strata/issues/102).

## Considered Options

* A new location kind `section` for DOCX and CSV, and a CSV hint for bytes that are text
* The kind `file` with the number 1 for DOCX and CSV
* Pages of a DOCX file from explicit page breaks
* CSV from the bytes only, or CSV in [#149](https://github.com/sravioli/strata/issues/149)

## Decision Outcome

Chosen option: "A new location kind `section`, and a CSV hint for bytes that are text". A long report gives one hit for each part that starts at a heading, and the hint never selects a parser for binary bytes.

The decision has these parts:

* A section of a DOCX file starts at each paragraph with the outline level 0. A CSV file is section 1. PPTX uses `slide` and XLSX uses `sheet`.
* DOCX also gives the text of its headers and footers, in section 1. Its footnotes, endnotes and comments go into the section of their reference. PPTX gives the notes of each slide in the slide.
* Bytes that are valid UTF-8 with no NUL are text. Only then does the content type `text/csv` or the name `*.csv` select the CSV reader. The separator is the comma.
* `strata-extract` finds DOCX, PPTX and XLSX from the names of the main parts in the central directory. An Office file with a password gives `EncryptedFile`.
* The archive limit of 500 MB applies to the sum of the declared sizes and to the bytes that the readers decompress. The readers stop at 50 MB of text.
* The output field `count` replaces `pages`. The worker never opens an archive.

### Consequences

* Good, because a hit in a long DOCX file points to a part that a reader can find.
* Good, because [#149](https://github.com/sravioli/strata/issues/149) can use `section` and the text check for other text formats.
* Bad, because the search API gets a new location kind, and a client that knows only `page` must accept it.
* Bad, because a CSV file with semicolons gives one field for each line.

## Changelog

* 2026-12-01: Created (#102, [diff](https://github.com/sravioli/strata/pull/171/files#diff-244aca5653b615cc3428262b1fab42d15148397993a45d16f917b4ab4b818ec0)). See `docs/agents/decision-workflow.md`.
