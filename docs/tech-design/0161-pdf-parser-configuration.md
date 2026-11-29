- Issue: #161
- Status: draft
- Start date: 2026-11-29
- Decided by: (owner's name and date, filled in on the decision)

# Configuration of the PDF parser

## Problem description

Tech design 0007 supports two PDF parsers: Poppler (`accurate`) and PDFium (`fast`). The benchmarks of [#104](https://github.com/sravioli/strata/issues/104) and [#164](https://github.com/sravioli/strata/issues/164) show that no parser is best on every file. This design sets the parsers from the result of #164. The upload selects the parser with the field `pdf_parser`, and the values of the field do not name the engine.

Goals: give `pdf_parser` three values, one for each name of #164. Make MuPDF the parser of the default value `accurate`. Make the text from the three parsers equal in the ways that search needs.

Non-goals:

- A fallback to a second parser when the first one fails ([#162](https://github.com/sravioli/strata/issues/162)).
- A global or per-tenant setting.
- A new extraction of an old revision ([#77](https://github.com/sravioli/strata/issues/77)).

## Background and references

Owner decision on 2026-11-27: Poppler stays the default. The owner decided on 2026-11-29: Strata supports three parsers, the user selects one with a setting, and the setting does not name the engine. On 2026-11-29 the owner also chose the scope "each upload", and decided that the rerun of #164 sets the names and the default.

The owner decided the names on 2026-11-29, from the result of #164:

| Value | Parser | Why |
|---|---|---|
| `accurate` | MuPDF | The highest aggregated quality (0.834). It is also the default, by the default rule of #164. |
| `fast` | PDFium | The lowest median time for each page (13.8 ms). |
| `robust` | Apache PDFBox | The highest median of text kept from damaged files (0.500). PDFBox is not Poppler, PDFium or MuPDF, so the owner decided it separately. |

The owner also decided on 2026-11-29:

1. Poppler leaves the worker. No value selects it. Poppler is 6th of 7 on quality, 5th on speed and 5th on damaged files. Its one lead is the lowest failure rate, and each engine is within 2 points of it.
2. No fourth value. MuPDF is already the balanced choice, and no other engine gives the tenant more than the three values do.
3. The worker image always holds MuPDF and PDFBox.

The result of #164 is in `spike/pdf-bench-164/phase2-report.md` on the branch `spike/164-pdf-bench-rerun`, and in [the comment on #164](https://github.com/sravioli/strata/issues/164#issuecomment-7259227197). The seven engines ran 6,015 generated files in nsjail, with the arguments and limits of 0007, and the scores use the rules of #164:

| | MuPDF | PDFium | PDFBox | Poppler |
|---|---|---|---|---|
| Failure rate | 1.06 % | 0.13 % | 0.57 % | 0.03 % |
| Quality (aggregated) | 0.834 | 0.808 | 0.814 | 0.778 |
| Text kept from damaged files (median) | 0.368 | 0.010 | 0.500 | 0.110 |
| Time for each page (median, one run at a time) | 14.3 ms | 13.8 ms | 141.2 ms | 15.6 ms |
| Peak memory (median, maximum) | 2.8 MB, 52 MB | 2.0 MB, 100 MB | 87 MB, 301 MB | 3.7 MB, 81 MB |

The times include the start of the program in a new sandbox, as in production. Most failures are files with no ToUnicode map, where the engine gives no letter. No run reached the time, memory or output limit.

The benchmark of #104 found that Poppler writes bidi control characters and PDFium writes stray control characters inside the text of a page. These are the reasons for `clean` (see "Proposed design").

## Requirements

- The tenant selects the parser for each upload, with one of three values. A client that sends no value gets `accurate`. The value does not change, but its parser changes from Poppler to MuPDF. No deployment uses the field yet (0049).
- The values describe what the tenant gets, not the engine. A value stays true if the engine changes.
- The three parsers run in the same sandbox, with the limits of 0007. These are 1 GB of memory, 60 seconds of CPU, 120 seconds in total and 50 MB of output. Two parsers need a change to the sandbox, and 0007 records each change (see "Proposed design").
- The text from each parser must have no bidi marks, no stray control characters and no soft hyphens. Search then sees the same characters, but the parsers can still give different words or a different order.
- The licence of each parser is met. Strata is GPL-2.0-or-later ([#50](https://github.com/sravioli/strata/pull/50)).

## Proposed design

The field `pdf_parser` has three values:

| Value | Parser | How it runs |
|---|---|---|
| `accurate` | MuPDF | `strata-extract` starts the program `mutool draw -q -F text -o - /in.pdf` in the sandbox. |
| `fast` | PDFium | The crate `pdfium-render`, linked in `strata-extract` ([#103](https://github.com/sravioli/strata/issues/103)). |
| `robust` | Apache PDFBox | `strata-extract` starts a Java Runtime Environment (JRE) in the sandbox. A small class calls `PDFTextStripper` with its defaults. |

The scope does not change. The start of an upload (ADR 0005) has the optional field `pdf_parser`. The revision holds the value. The worker reads it and gives it to the extraction process. Strata ignores the field for formats that are not PDF. A value that is not one of the three gets a `400` response.

The variable `STRATA_PDF_PARSERS` of the API and of the worker lists the values that a deployment enables, separated by commas. Its default is `accurate,robust`. The API answers `400` to a value that is not in the list. The worker does not start a parser that is not in the list. Thus no revision gets a parser that the worker image does not have. This applies to `fast` until the release of the helper for PDFium ([#103](https://github.com/sravioli/strata/issues/103)).

### Changes to the sandbox

The benchmark of #164 ran each parser with the arguments of `crates/strata/src/sandbox.rs`. Two parsers need a change. Each change is the smallest one that the benchmark found, and it applies only to the run of that parser.

MuPDF (`accurate`):

- `mutool` cannot read a pipe. It stops with "cannot seek". The sandbox has no `/proc`, so `/dev/stdin` does not work. `RLIMIT_FSIZE` is 0, so the process cannot write a file.
- Thus the worker writes the bytes of the file to a new file in a directory that only the worker can read. The sandbox mounts that file read-only at `/in.pdf`. The worker removes the file after the run.
- The file holds the same bytes that the process reads on standard input now. The process can read the file but cannot change it.

PDFBox (`robust`):

- The JVM starts threads. With `pids.max` 2 it stops at the start. The control group of this run has `pids.max` 16.
- The JRE finds its libraries through `$ORIGIN`, and glibc resolves `$ORIGIN` through `/proc/self/exe`. Thus the run gets one fixed variable: `LD_LIBRARY_PATH=/jre/lib:/jre/lib/server`. No variable of the worker passes to the process.
- With no `/proc`, the JVM cannot read its control group. It then sizes its heap from the memory of the machine. Thus the run gives fixed JVM flags: `-Xmx640m -Xss1m -XX:+UseSerialGC -XX:CICompilerCount=2 -XX:ReservedCodeCacheSize=64m -XX:-UsePerfData -Xlog:disable -Xlog:all=off`. The log flags stop the JVM from writing warnings into the text.

The memory limit (1 GB) stays for each parser. The heap of 640 MB and the code cache stay below it.

### Text

`strata-extract` gets one function, `clean`, that all three parsers use. `strata-extract` first divides the text into pages at the form feed, as it does now. Then `clean` runs on the text of each page, before `strata-extract` writes the block. It replaces the removal of NUL in the code now. It does these steps:

1. It removes a soft hyphen (U+00AD) at the end of a line, together with the line break after it. The two parts of the word then join.
2. It removes each other soft hyphen.
3. It removes the bidi controls (U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069).
4. It replaces each other control character with a space. These are U+0000 to U+001F other than newline and tab, U+007F, and U+0080 to U+009F. A carriage return is one of them. A space and not a removal keeps two words apart, as in the benchmark.

`clean` changes no other character. Text in a right-to-left script keeps its logical order. The client that shows a snippet sets the order on the screen. One function for all parsers keeps the text equal in the ways of the requirement. The scores of #164 used the same steps.

### Licences

The worker image holds `mutool` (the package `mupdf-tools`), a JRE and PDFBox. It no longer holds `pdftotext`. It holds the licence text of each parser and of the JRE, and an offer of the source where the licence asks for one.

MuPDF is AGPL-3.0. Section 13 of the AGPL-3.0 adds an obligation for a modified version that users reach over a network. It does not apply to an unmodified program. A program that only starts `mutool` and reads its output is a separate program, so the AGPL does not apply to the code of Strata. The owner accepted these rules on 2026-11-29:

1. Strata starts `mutool` as a separate program. No crate of Strata links MuPDF. A check in CI fails if `Cargo.lock` holds a crate that links MuPDF.
2. Strata uses the package `mupdf-tools` of the distribution of the image, with no change and at a pinned version.
3. The worker image holds the licence text of MuPDF and an offer of its source.

On 2026-11-29 the owner also decided that every worker image holds MuPDF. Before, MuPDF was optional, so that a customer who does not accept AGPL software could use an image with no MuPDF. Now MuPDF is the parser of the default value, so an image with no MuPDF has no default parser. A customer who does not accept AGPL software cannot use the image. The design of [#43](https://github.com/sravioli/strata/issues/43) decides if Strata ships the image to other parties.

If Strata must change MuPDF, for example for a security fix, or must link it, the owner decides again first. A change makes section 13 apply to MuPDF. A link makes the AGPL-3.0 apply to the code of Strata. This is the position of this design, not legal advice.

PDFBox is Apache-2.0. The JRE (Eclipse Temurin) is GPL-2.0 with the Classpath Exception. Strata starts the JRE as a separate program and does not link either one. The image holds the licence text and the `NOTICE` file of PDFBox, and the licence text of the JRE. The Apache-2.0 licence asks for the `NOTICE` file with each copy.

## Alternatives considered

A global setting, or one setting for each tenant. This sets the parser for all uploads of the scope. A tenant with mixed documents cannot choose the better parser for each one. 0007 already scopes the choice to the upload. The owner chose "each upload" on 2026-11-29.

Values that name the engine (`poppler`, `mupdf`, `pdfbox`). The owner rejected this on 2026-11-29. If Strata replaces the engine, a value that names it breaks the contract of the API. It also tells the tenant a fact that the tenant does not need.

Keep Poppler with a fourth value, for example `balanced`. The owner rejected this on 2026-11-29. Poppler leads on no measure but the failure rate, and MuPDF gives better text, faster, and keeps more text from damaged files. xpdf was the only other candidate for a fourth value, and MuPDF is better than xpdf on the same three measures.

Keep Poppler in the image with no value, for the fallback of #162. Rejected on 2026-11-29: it is code and image size with no use now. The design of #162 can choose its fallback from the three parsers.

Keep MuPDF or PDFBox optional in the image. Rejected on 2026-11-29. With MuPDF as the default, an image with no MuPDF has no default parser. The owner chose that each image supports each value.

Fix the weak points of a parser in `strata-extract`, for example the reading order of columns. This is a large change in parser logic. Rejected.

## Proof obligations

N/A. The design has no theorem. L0 tests cover `clean` (pure function). L1 tests cover the choice of the parser, the field and the changes to the sandbox. L2 covers search on the text of each parser.

## Impacts

### Infrastructure

The worker image gets `mutool`, a JRE (about 100 MB or more), PDFBox and their licence texts. It loses `pdftotext`. The image is larger. No new service, queue or secret. The worker needs a private directory for the file of each MuPDF run.

Rollout: the worker image first, then the API. A rollback of the worker image to an image with no MuPDF or PDFBox makes the extraction of revisions with `accurate` or `robust` fail. The same order applies to `fast` when the helper for PDFium is released.

Metrics: the extraction time and the failure class, labelled with the value of `pdf_parser` (the value does not name a tenant). PDFBox is about 10 times slower for each page than MuPDF and uses about 30 times more memory, mostly for the start of the JVM. The metrics show the effect of `robust` on the worker.

### Security and tenant isolation

MuPDF and PDFBox are new parsers on untrusted input. Each one runs in the same sandbox and has the limits of 0007, with the changes above. The worker checks the output in the same way (E1, E2, E6).

- An exploit of `mutool` reaches the file that it reads and no other file. The mount of the file is read-only, and the directory holds only the file of this run.
- PDFBox is Java, but the JVM is native code. Its run has 16 processes in place of 2, and one fixed variable. The variable holds no value of the worker.

The hostile corpus of [#48](https://github.com/sravioli/strata/issues/48) runs each PDF entry three times, one for each value. The value of `pdf_parser` is a closed list. The API rejects any other value.

### Data and migration

The revision holds `pdf_parser` (0007). The skeleton does not have the column yet (0049). When the column arrives, its check lists the three values, and no later migration is needed. No row holds a value yet, so the change of the parser of `accurate` affects no stored revision.

### Developer

The test image and the local dev image need `mutool`, the JRE and PDFBox. They no longer need `pdftotext`. PDFium stays a binary dependency (0007). The small class for PDFBox is part of the source of Strata, and the build of the worker image compiles it.

The walking skeleton runs `pdftotext` now (`strata-extract`, `crates/strata/src/sandbox.rs` and their tests). ADR 0006, ADR 0010, ADR 0011, designs 0048 and 0049, and the specs `extraction-sandbox` and `dev-services` name Poppler. The change that implements this design updates each of them.

## Test cases

L0 covers each step of `clean`. A soft hyphen at the end of a line joins the word. A control character becomes a space. Text with none of them stays equal.

| ID | Level | Given, when, then | Decided by | Automated test |
|---|---|---|---|---|
| TC-161-01 | L1 | Given three uploads of the same PDF, with `pdf_parser` set to `accurate`, `fast` and `robust`. When the worker extracts each one. Then MuPDF, PDFium and PDFBox extract them in this order, and each revision holds its value. | | pending |
| TC-161-06 | L1 | Given an upload of a PDF with no `pdf_parser`. When the worker extracts it. Then MuPDF extracts it, and the revision holds `accurate`. | | pending |
| TC-161-07 | L1 | Given an upload of a DOCX file with `pdf_parser` set to `robust`. When the worker extracts it. Then the DOCX parser extracts it, and the API did not answer `400`. | | pending |
| TC-161-08 | L1 | Given `STRATA_PDF_PARSERS` set to `accurate`. When a client starts an upload with `pdf_parser` set to `robust` or `fast`. Then the API answers `400` and creates no revision. | | pending |
| TC-161-09 | L0 | Given a `Cargo.lock` with a crate that links MuPDF. When the CI check runs. Then the check fails. | | pending |
| TC-161-02 | L1 | Given an upload with `pdf_parser` set to `mupdf`. When the client starts it. Then the API answers `400` and creates no revision. | | pending |
| TC-161-03 | L1 | Given a PDF with a bidi mark, a stray control character and a soft hyphen in the text of each parser. When the worker extracts it with each value. Then the text parts hold none of the three. | | pending |
| TC-161-04 | L2 | Given a PDF uploaded with `robust`. When the worker is done and the client searches for a word of the file. Then the search finds the file. | | pending |
| TC-161-05 | L2 | Given a damaged PDF that MuPDF rejects and PDFBox reads (from the corpus of #48). When the tenant uploads it with `robust`. Then the revision is `Ready`. | | pending |
| TC-161-10 | L1 | Given an upload with `pdf_parser` set to `accurate`. When the worker extracts it. Then `mutool` reads the file at `/in.pdf`, a write to `/in.pdf` fails, and the worker removes the file after the run. | | pending |
| TC-161-11 | L1 | Given an upload with `pdf_parser` set to `robust`. When the worker extracts it. Then the run has `pids.max` 16 and only the variable `LD_LIBRARY_PATH`, and the text holds no warning of the JVM. A run with `accurate` keeps `pids.max` 2 and an empty environment. | | pending |

## Unresolved questions

For the owner:

- Is it right that `clean` removes the soft hyphen, and joins a word at the end of a line? The benchmark of #104 found no soft hyphen in the output of Poppler, so the effect on real files is not known. If the owner prefers to keep the soft hyphen, search misses a word that has one.
- Will Strata ship the worker image to other parties, for example as a public image or to customers who host it? The owner does not know yet. The design of [#43](https://github.com/sravioli/strata/issues/43) answers it. If the image is not shipped, the obligations of the licences for distribution do not apply. The rules above stay in each case.

For the implementation:

- The release of the Rust helper for PDFium depends on [#103](https://github.com/sravioli/strata/issues/103). The change for `fast` can ship after the change for `accurate` and `robust`.
- The fallback when a parser fails is [#162](https://github.com/sravioli/strata/issues/162).
- The pinned versions of `mupdf-tools`, the JRE and PDFBox. The benchmark used MuPDF built from source, Temurin JRE 21.0.13.1+2 and PDFBox 3.0.8 (`spike/pdf-bench-164/versions.txt`).
