- Issue: #161
- Status: draft
- Start date: 2026-11-29
- Decided by: (owner's name and date, filled in on the decision)

# Configuration of the PDF parser

## Problem description

Tech design 0007 supports two PDF parsers: Poppler (`accurate`) and PDFium (`fast`). The benchmark of [#104](https://github.com/sravioli/strata/issues/104) shows that no parser is best on every file. This design adds MuPDF as a third parser. The upload selects the parser with the field `pdf_parser`, and the values of the field do not name the engine.

Goals: add `robust` (MuPDF) to `pdf_parser`. Keep `accurate` as the default. Make the text from the three parsers equal in the ways that search needs.

Non-goals: a fallback to a second parser when the first one fails ([#162](https://github.com/sravioli/strata/issues/162)), a global or per-tenant setting, and a new extraction of an old revision ([#77](https://github.com/sravioli/strata/issues/77)).

## Background and references

Owner decision on 2026-11-27: Poppler stays the default. The owner decided on 2026-11-29: Strata supports all three parsers, the user selects one with a setting, and the setting does not name the engine. On 2026-11-29 the owner also confirmed the value `robust` and the scope "each upload".

The findings of #104 are in [the comment on #104](https://github.com/sravioli/strata/issues/104#issuecomment-7238968765). The branch `spike/104-pdf-extractor-bench` holds the benchmark. It is not merged. Real-PDF scores in it are agreement between the tools, not accuracy. Podman limits stood in for nsjail. The corpus has no OCR, encrypted or hostile file.

| | Poppler | PDFium | MuPDF |
|---|---|---|---|
| Files that failed (of 108) | 23 | 28 | 19 |
| Median time for each page | 3.6 ms | 7.3 ms (2.3 ms in the process) | 2.65 ms |
| Peak memory | 38 MB | 51 MB | 118 MB |
| Text similarity, known text | 0.934 | 0.953 | 0.964 |
| Text kept from damaged files (median) | 0.17 | 0.0 | 0.996 |

Poppler writes 10,062 bidi control characters in the real PDFs. PDFium writes stray control characters (322 replaced in the benchmark). MuPDF writes neither.

## Requirements

- The tenant selects the parser for each upload, with one of three values. A client that sends no value gets `accurate`, so existing clients do not change.
- The values describe what the tenant gets, not the engine. A value stays true if the engine changes.
- The three parsers run in the same sandbox, with the limits of 0007. These are 1 GB of memory, 60 seconds of CPU, 120 seconds in total and 50 MB of output. The peak memory of MuPDF in the benchmark (118 MB) is far below the limit.
- Search must see the same text from each parser, in these ways: no bidi marks, no stray control characters, and no soft hyphens.
- The licence of each parser is met. Strata is GPL-2.0-or-later ([#50](https://github.com/sravioli/strata/pull/50)).

## Proposed design

The field `pdf_parser` has three values:

| Value | Parser | Why this name | How it runs |
|---|---|---|---|
| `accurate` | Poppler | The default. Best text on documents with a simple layout. | The program `pdftotext`, started by `strata-extract` in the sandbox. |
| `fast` | PDFium | Lowest time in the process: 2.3 ms for each page. | The crate `pdfium-render`, linked in `strata-extract` ([#103](https://github.com/sravioli/strata/issues/103)). |
| `robust` | MuPDF | Reads the most text from a damaged file. | The program `mutool draw -F text`, started by `strata-extract` in the sandbox. |

The benchmark ran PDFium through Python, and its wall time includes about 35 ms of start-up. A Rust helper has no such cost, so the time in the process is the fair figure.

The scope does not change. The start of an upload (ADR 0005) has the optional field `pdf_parser`. The revision holds the value. The worker reads it and gives it to the extraction process. Strata ignores the field for formats that are not PDF. A value that is not one of the three gets a `400` response.

`strata-extract` gets one function, `clean`, that all three parsers use. It removes the bidi controls (U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), the control characters other than newline, tab and form feed, and the soft hyphen (U+00AD). It runs on the text of each parser before `strata-extract` writes the blocks. One function for all parsers keeps the text equal in the ways of the requirement. It does not change the words.

The sandbox does not change. The three parsers run under E1 to E3 of 0007. The worker image gets the program `mutool` (the package `mupdf-tools`) and the licence text and source offer of MuPDF.

MuPDF is AGPL-3.0. Strata starts `mutool` as a separate program and does not link it. The worker image holds its licence text and an offer of its source, in the same way as for Poppler ([#105](https://github.com/sravioli/strata/issues/105)). Strata runs no modified MuPDF. The worker image therefore passes the obligations of the licence. If Strata changes MuPDF later, the owner decides again.

## Alternatives considered

A global setting, or one setting for each tenant. This sets the parser for all uploads of the scope. A tenant with mixed documents cannot choose the better parser for each one. 0007 already scopes the choice to the upload. The owner chose "each upload" on 2026-11-29.

Values that name the engine (`poppler`, `pdfium`, `mupdf`). The owner rejected this on 2026-11-29. A value that names an engine breaks the contract of the API if Strata replaces the engine, and it tells the tenant a fact that the tenant does not need.

Fix the weak points of Poppler in `strata-extract`, for example the reading order of columns. This is a large change in parser logic. Rejected.

## Proof obligations

N/A. The design has no theorem. L0 tests cover `clean` (pure function). L1 tests cover the choice of the parser and the field. L2 covers search on the text of each parser.

## Impacts

### Infrastructure

The worker image gets `mutool` and the licence text of MuPDF. The image is larger. No new service, queue or secret. Rollout: the new value is accepted when the worker image has `mutool`. A rollback of the worker image while revisions with `robust` exist makes the extraction of them fail. The rollout order is therefore the worker image first, then the API. Metrics: the extraction time and the failure class, labelled with the value of `pdf_parser` (the value does not name a tenant).

### Security and tenant isolation

MuPDF is a new parser on untrusted input. It runs in the same sandbox as the other parsers, with the same limits, and the worker checks its output as for the other parsers (E1, E2, E6). An exploit of `mutool` reaches the file that it reads and no other file. The hostile corpus of [#48](https://github.com/sravioli/strata/issues/48) runs each PDF entry three times, one for each value. The value of `pdf_parser` is a closed list. The API rejects any other value.

### Data and migration

The revision holds `pdf_parser` (0007). The skeleton does not have the column yet (0049). When the column arrives, its check lists the three values, and no later migration is needed. Old rows are valid. Old and new code run side by side: old code rejects `robust`, so deploy the new code on the worker and API together or in the order above.

### Developer

The test image needs `mutool`. The local dev image needs it too. PDFium stays a binary dependency (0007).

## Test cases

L0 covers `clean`: the removal of each class of character, and text with none of them stays equal.

| ID | Level | Given, when, then | Decided by | Automated test |
|---|---|---|---|---|
| TC-161-01 | L1 | Given three uploads of the same PDF, with `pdf_parser` set to `accurate`, `fast` and `robust`. When the worker extracts each one. Then Poppler, PDFium and MuPDF extract them in this order, and each revision holds its value. | | pending |
| TC-161-02 | L1 | Given an upload with `pdf_parser` set to `mupdf`. When the client starts it. Then the API answers `400` and creates no revision. | | pending |
| TC-161-03 | L1 | Given a PDF with a bidi mark, a stray control character and a soft hyphen in the text of each parser. When the worker extracts it with each value. Then the text parts hold none of the three. | | pending |
| TC-161-04 | L2 | Given a PDF uploaded with `robust`. When the worker is done and the client searches for a word of the file. Then the search finds the file. | | pending |
| TC-161-05 | L2 | Given a damaged PDF that Poppler rejects and MuPDF reads (from the corpus of #48). When the tenant uploads it with `robust`. Then the revision is `Ready`. | | pending |

## Unresolved questions

For the owner:

- Is it right that `clean` removes the soft hyphen? It joins a word that a line break splits, so search finds it. If the owner prefers to keep the soft hyphen, search misses such a word.
- Does the owner accept the note on the AGPL of MuPDF: a separate program, no changes, the licence text and a source offer in the image?

For the implementation:

- The exact flags of `mutool draw` for the output with the reading order of the benchmark.
- The release of the Rust helper for PDFium depends on [#103](https://github.com/sravioli/strata/issues/103). The change for `robust` and the change for `fast` can ship at different times.
- The fallback when a parser fails is [#162](https://github.com/sravioli/strata/issues/162).
