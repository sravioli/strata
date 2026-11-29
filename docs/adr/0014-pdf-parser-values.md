---
status: "accepted"
date: 2026-11-29
decision-makers: sravioli
tech-design: docs/tech-design/0161-pdf-parser-configuration.md
---

# The upload selects the PDF parser with three values, and MuPDF is the default

## Context and Problem Statement

No PDF parser is best on every file. Which values does the field `pdf_parser` of an upload take, and which parser runs for each value? The issue is [#161](https://github.com/sravioli/strata/issues/161). The benchmarks are [#104](https://github.com/sravioli/strata/issues/104) and [#164](https://github.com/sravioli/strata/issues/164).

## Considered Options

* Three values that describe the result (`accurate`, `fast`, `robust`), with MuPDF, PDFium and PDFBox
* Values that name the engine
* A global or tenant setting
* A fourth value with Poppler

## Decision Outcome

Chosen option: "Three values that describe the result". A value stays true if the engine changes, and the tenant chooses for each upload.

The decision has these parts:

* `accurate` is MuPDF and is the default. `fast` is PDFium. `robust` is Apache PDFBox.
* The worker image has no Poppler. It holds `mutool`, a JRE and PDFBox.
* Strata starts `mutool` as a separate program and links no crate of MuPDF. A CI check enforces this. A change or a link of MuPDF needs a new decision.
* `STRATA_PDF_PARSERS` lists the enabled values. The default is `accurate,robust`.
* One function, `clean`, makes the text of all parsers equal. It removes soft hyphens and bidi controls, and replaces other control characters with a space.
* The sandbox gets two changes: a read-only file `/in.pdf` for MuPDF, and `pids.max` 16 with fixed JVM flags for PDFBox.

### Consequences

* Good, because the tenant can choose the parser for each file.
* Good, because the API contract does not name an engine.
* Bad, because the image is larger, and every image holds AGPL-3.0 software. [#43](https://github.com/sravioli/strata/issues/43) decides if the image ships to other parties.
* Bad, because PDFBox is about 10 times slower for each page than MuPDF.

## Changelog

* 2026-11-29: Created (#161, [diff](https://github.com/sravioli/strata/pull/163/files#diff-1f08eec6ccd64583a5748780a2fe9f52e4368d6ecaa2decc6269931fcebdbacc)). See `docs/agents/decision-workflow.md`.
