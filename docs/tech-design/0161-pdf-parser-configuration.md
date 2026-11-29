- Issue: #161
- Status: draft
- Start date: 2026-11-29
- Decided by: (owner's name and date, filled in on the decision)

# Configuration of the PDF parser

## Problem description

Tech design 0007 supports two PDF parsers: Poppler (`accurate`) and PDFium (`fast`). The benchmark of [#104](https://github.com/sravioli/strata/issues/104) shows that no parser is best on every file. This design adds MuPDF as a third parser. The upload selects the parser with the field `pdf_parser`, and the values of the field do not name the engine.

Goals: add `robust` (MuPDF) to `pdf_parser`. Keep `accurate` as the default. Make the text from the three parsers equal in the ways that search needs.

Non-goals:

- A fallback to a second parser when the first one fails ([#162](https://github.com/sravioli/strata/issues/162)).
- A global or per-tenant setting.
- A new extraction of an old revision ([#77](https://github.com/sravioli/strata/issues/77)).

## Background and references

Owner decision on 2026-11-27: Poppler stays the default. The owner decided on 2026-11-29: Strata supports all three parsers, the user selects one with a setting, and the setting does not name the engine. On 2026-11-29 the owner also chose the value `robust` and the scope "each upload". The names and the default can change after [#164](https://github.com/sravioli/strata/issues/164). On 2026-11-29 the owner also accepted the rules for the licence of MuPDF (see "Proposed design").

The findings of #104 are in [the comment on #104](https://github.com/sravioli/strata/issues/104#issuecomment-7238968765). The branch `spike/104-pdf-extractor-bench` holds the benchmark. It is not merged. Real-PDF scores in it are agreement between the tools, not accuracy. Podman limits stood in for nsjail. The corpus has no OCR, encrypted or hostile file.

| | Poppler | PDFium | MuPDF |
|---|---|---|---|
| Files that failed (of 108) | 23 | 28 | 19 |
| Median time for each page | 3.6 ms | 7.3 ms (2.3 ms in the process) | 2.65 ms |
| Peak memory | 38 MB | 51 MB | 118 MB |
| Text similarity, known text | 0.934 | 0.953 | 0.964 |
| Text kept from damaged files (median) | 0.17 | 0.0 | 0.996 |

Poppler writes 10,062 bidi control characters in the real PDFs. PDFium writes stray control characters inside the text of a page (322 in the benchmark, which replaced each one with a space). MuPDF writes neither. No soft hyphen (U+00AD) is in the output of Poppler for the files of the corpus. The benchmark did not count soft hyphens for PDFium and MuPDF.

The data does not show that Poppler gives the best text. Its similarity to the known text is the lowest of the three. By layout, Poppler is equal to or worse than the other two parsers on most layouts. The exceptions are Arabic script and rotated pages. On multiple columns its mean is 0.921, against 0.997 (PDFium) and 0.996 (MuPDF). Poppler is the best only on one measure. This is the share of English words in its text of the real English PDFs: 0.942, against 0.929 for each of the other two. The name `accurate` comes from 0007, from before the benchmark. See the first question for the owner.

## Requirements

- The tenant selects the parser for each upload, with one of three values. A client that sends no value gets `accurate`, so existing clients do not change.
- The values describe what the tenant gets, not the engine. A value stays true if the engine changes.
- The three parsers run in the same sandbox, with the limits of 0007. These are 1 GB of memory, 60 seconds of CPU, 120 seconds in total and 50 MB of output. The peak memory of MuPDF in the benchmark (118 MB) is far below the limit.
- The text from each parser must have no bidi marks, no stray control characters and no soft hyphens. Search then sees the same characters, but the parsers can still give different words or a different order.
- The licence of each parser is met. Strata is GPL-2.0-or-later ([#50](https://github.com/sravioli/strata/pull/50)).

## Proposed design

The field `pdf_parser` has three values:

| Value | Parser | Why this name | How it runs |
|---|---|---|---|
| `accurate` | Poppler | The default, and the name of 0007. The data of #104 does not support the name (see "Background and references"). | The program `pdftotext`, started by `strata-extract` in the sandbox. |
| `fast` | PDFium | Lowest time in the process: 2.3 ms for each page. MuPDF (2.65 ms) is near it, but its time includes the start of a program. | The crate `pdfium-render`, linked in `strata-extract` ([#103](https://github.com/sravioli/strata/issues/103)). |
| `robust` | MuPDF | Reads the most text from a damaged file. | The program `mutool draw -F text`, started by `strata-extract` in the sandbox. |

The benchmark ran PDFium through Python, and its wall time includes about 35 ms of start-up. A Rust helper has no such cost, so the time in the process is the fair figure.

The scope does not change. The start of an upload (ADR 0005) has the optional field `pdf_parser`. The revision holds the value. The worker reads it and gives it to the extraction process. Strata ignores the field for formats that are not PDF. A value that is not one of the three gets a `400` response.

The variable `STRATA_PDF_PARSERS` of the API and of the worker lists the values that a deployment enables, separated by commas. Its default is `accurate`. The API answers `400` to a value that is not in the list. The worker does not start a parser that is not in the list. Thus no revision gets a parser that the worker image does not have. This applies to `fast` until the release of the helper for PDFium ([#103](https://github.com/sravioli/strata/issues/103)). It also applies to an image with no MuPDF (see the licence rules below).

`strata-extract` gets one function, `clean`, that all three parsers use. `strata-extract` first divides the text into pages at the form feed, as it does now. Then `clean` runs on the text of each page, before `strata-extract` writes the block. It replaces the removal of NUL in the code now. It does these steps:

1. It removes a soft hyphen (U+00AD) at the end of a line, together with the line break after it. The two parts of the word then join.
2. It removes each other soft hyphen.
3. It removes the bidi controls (U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069).
4. It replaces each other control character with a space. These are U+0000 to U+001F other than newline and tab, U+007F, and U+0080 to U+009F. A carriage return is one of them. A space and not a removal keeps two words apart, as in the benchmark.

`clean` changes no other character. Text in a right-to-left script keeps its logical order. The client that shows a snippet sets the order on the screen. One function for all parsers keeps the text equal in the ways of the requirement.

The sandbox does not change. The three parsers run under E1 to E3 of 0007. The worker image gets the program `mutool` (the package `mupdf-tools`) and the licence text and source offer of MuPDF.

MuPDF is AGPL-3.0. Section 13 of the AGPL-3.0 adds an obligation for a modified version that users reach over a network. It does not apply to an unmodified program. A program that only starts `mutool` and reads its output is a separate program, so the AGPL does not apply to the code of Strata. The owner accepted these rules on 2026-11-29:

1. Strata starts `mutool` as a separate program. No crate of Strata links MuPDF. A check in CI fails if `Cargo.lock` holds a crate that links MuPDF.
2. Strata uses the package `mupdf-tools` of the distribution of the image, with no change and at a pinned version.
3. The worker image holds the licence text of MuPDF and an offer of its source, in the same way as for Poppler ([#105](https://github.com/sravioli/strata/issues/105)).
4. MuPDF is optional in the build of the worker image. An image with no MuPDF does not list `robust` in `STRATA_PDF_PARSERS`. Thus a customer who does not accept AGPL software can use an image with no MuPDF.

If Strata must change MuPDF, for example for a security fix, or must link it, the owner decides again first. A change makes section 13 apply to MuPDF. A link makes the AGPL-3.0 apply to the code of Strata. This is the position of this design, not legal advice.

## Alternatives considered

A global setting, or one setting for each tenant. This sets the parser for all uploads of the scope. A tenant with mixed documents cannot choose the better parser for each one. 0007 already scopes the choice to the upload. The owner chose "each upload" on 2026-11-29.

Values that name the engine (`poppler`, `pdfium`, `mupdf`). The owner rejected this on 2026-11-29. If Strata replaces the engine, a value that names it breaks the contract of the API. It also tells the tenant a fact that the tenant does not need.

Fix the weak points of Poppler in `strata-extract`, for example the reading order of columns. This is a large change in parser logic. Rejected.

## Proof obligations

N/A. The design has no theorem. L0 tests cover `clean` (pure function). L1 tests cover the choice of the parser and the field. L2 covers search on the text of each parser.

## Impacts

### Infrastructure

The worker image gets `mutool` and the licence text of MuPDF. The image is larger. No new service, queue or secret. Rollout: a deployment adds `robust` to `STRATA_PDF_PARSERS` when the worker image has `mutool`. A rollback of the worker image while revisions with `robust` exist makes the extraction of them fail. The rollout order is therefore the worker image first, then the API. The same order applies to `fast` when the helper for PDFium is released. Metrics: the extraction time and the failure class, labelled with the value of `pdf_parser` (the value does not name a tenant).

### Security and tenant isolation

MuPDF is a new parser on untrusted input. It runs in the same sandbox and has the same limits as the other parsers. The worker checks its output in the same way (E1, E2, E6). An exploit of `mutool` reaches the file that it reads and no other file. The hostile corpus of [#48](https://github.com/sravioli/strata/issues/48) runs each PDF entry three times, one for each value. The value of `pdf_parser` is a closed list. The API rejects any other value.

### Data and migration

The revision holds `pdf_parser` (0007). The skeleton does not have the column yet (0049). When the column arrives, its check lists the three values, and no later migration is needed. Old rows are valid. Old code rejects `robust`. Thus deploy the new code in the order above.

### Developer

The test image needs `mutool`. The local dev image needs it too. PDFium stays a binary dependency (0007).

## Test cases

L0 covers each step of `clean`. A soft hyphen at the end of a line joins the word. A control character becomes a space. Text with none of them stays equal.

| ID | Level | Given, when, then | Decided by | Automated test |
|---|---|---|---|---|
| TC-161-01 | L1 | Given three uploads of the same PDF, with `pdf_parser` set to `accurate`, `fast` and `robust`. When the worker extracts each one. Then Poppler, PDFium and MuPDF extract them in this order, and each revision holds its value. | | pending |
| TC-161-06 | L1 | Given an upload of a PDF with no `pdf_parser`. When the worker extracts it. Then Poppler extracts it, and the revision holds `accurate`. | | pending |
| TC-161-07 | L1 | Given an upload of a DOCX file with `pdf_parser` set to `robust`. When the worker extracts it. Then the DOCX parser extracts it, and the API did not answer `400`. | | pending |
| TC-161-08 | L1 | Given `STRATA_PDF_PARSERS` set to `accurate`. When a client starts an upload with `pdf_parser` set to `robust` or `fast`. Then the API answers `400` and creates no revision. | | pending |
| TC-161-09 | L0 | Given a `Cargo.lock` with a crate that links MuPDF. When the CI check runs. Then the check fails. | | pending |
| TC-161-02 | L1 | Given an upload with `pdf_parser` set to `mupdf`. When the client starts it. Then the API answers `400` and creates no revision. | | pending |
| TC-161-03 | L1 | Given a PDF with a bidi mark, a stray control character and a soft hyphen in the text of each parser. When the worker extracts it with each value. Then the text parts hold none of the three. | | pending |
| TC-161-04 | L2 | Given a PDF uploaded with `robust`. When the worker is done and the client searches for a word of the file. Then the search finds the file. | | pending |
| TC-161-05 | L2 | Given a damaged PDF that Poppler rejects and MuPDF reads (from the corpus of #48). When the tenant uploads it with `robust`. Then the revision is `Ready`. | | pending |

## Unresolved questions

For the owner:

- The names of the values and the default. The owner decided on 2026-11-29: the rerun of the benchmark ([#164](https://github.com/sravioli/strata/issues/164)) decides them, with the rules of that issue. The default rule uses X = 2 percentage points. The data of #104 does not support the name `accurate`, but it is too small to decide. This design stays a draft until #164 is done.
- Is it right that `clean` removes the soft hyphen, and joins a word at the end of a line? The benchmark found no soft hyphen in the output of Poppler, so the effect on real files is not known. If the owner prefers to keep the soft hyphen, search misses a word that has one.
- Will Strata ship the worker image to other parties, for example as a public image or to customers who host it? The owner does not know yet. The design of [#43](https://github.com/sravioli/strata/issues/43) answers it. If the image is not shipped, the obligations of the licences for distribution do not apply. The rules above stay in each case.
- The rerun of #164 also measures pdf_oxide, Apache PDFBox, pdf.js and xpdf. If one of them is better, it can take a value later with no change to the API, after a new decision of the owner.

For the implementation:

- The exact flags of `mutool draw` for the output with the reading order of the benchmark.
- The release of the Rust helper for PDFium depends on [#103](https://github.com/sravioli/strata/issues/103). The change for `robust` and the change for `fast` can ship at different times.
- The fallback when a parser fails is [#162](https://github.com/sravioli/strata/issues/162).
