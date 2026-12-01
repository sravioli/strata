---
status: "accepted"
date: 2026-11-19
decision-makers: sravioli
tech-design: docs/tech-design/0007-extraction-sandbox.md
---

# Extraction of each file in a separate process in an nsjail sandbox, with three parsers for PDF

## Context and Problem Statement

A worker must get the text and the structure out of each uploaded file. Each file comes from a client, so each file is hostile input. If the worker parses the file in its own process, an exploit of a parser gets the database role of the worker. That role can open a tenant transaction for each tenant (ADR 0001). How does Strata extract files so that an attack on a parser reaches only one file? The issue is [#7](https://github.com/sravioli/strata/issues/7).

## Considered Options

* A separate process for each file, in an nsjail sandbox
* Parse in the worker process
* A separate container or pod for extraction
* bubblewrap instead of nsjail
* A Rust sandbox crate, for example hakoniwa or sandlock
* Apache Tika as a separate service
* One parser for PDF

## Decision Outcome

Chosen option: "A separate process for each file, in an nsjail sandbox". It gives no credentials, no network and hard limits on one machine, with one established tool.

The decision has these parts:

* The worker reads the file from storage. It starts the binary `strata-extract` in nsjail, sends the bytes on standard input, and reads JSON on standard output.
* One process reads one file, then stops.
* The process has no credentials, no network, no environment variables of the worker, and no writable files.
* Limits: 1 GB of memory, 60 seconds of CPU and 120 seconds in total. Also 50 MB of output, and 500 MB for an expanded archive. The worker also enforces the time and output limits itself.
* The worker treats the output as untrusted input, and checks it before it writes it.
* Formats in v1: PDF, DOCX, PPTX, XLSX and CSV. The process detects the format from the bytes. The declared content type or the file name selects only the CSV reader, and only for bytes that are text (tech design 0102). Legacy formats (DOC, PPT, XLS) get the class `UnsupportedFormat`.
* A file that needs a password gets the class `EncryptedFile`: a PDF with a user password, or an Office file with a password. Strata does not decrypt files in v1 ([#98](https://github.com/sravioli/strata/issues/98)).
* PDF has three parsers. The tenant selects one for each upload with the optional field `pdf_parser`. The values are `accurate` (the program `mutool` of MuPDF), `fast` (PDFium) and `robust` (Apache PDFBox in a JRE). The default is `accurate`. The revision holds the value. The benchmark of [#164](https://github.com/sravioli/strata/issues/164) sets the parser of each value (tech design 0161).
* A failure for a reason in the file sets the revision to `Failed` with a class, and the job is `Done` with no retry. A failure outside the file retries (ADR 0004). A crash, the time limit or output that fails the check retries one time, because a fault in Strata can also cause it. The second such result sets the revision to `Failed` with `ExtractionCrash`, `ExtractionTimeout` or `InvalidOutput`. A retry mark on the revision counts the retry, not the count of attempts of the job. Thus a worker that stops does not use the retry.
* A PDF with no text continues with the class `NoText`. OCR is not in v1, but a later version must add it.

### Consequences

* Good, because an exploit of a parser reaches only the file that it reads.
* Good, because a hostile file fails one revision and does not stop the worker.
* Good, because a tenant can select text quality, speed or the most text from damaged files for each PDF.
* Bad, because the sandbox needs user namespaces, also inside containers. Implementation must check this on the development system and in CI.
* Bad, because a fault in the kernel can let an exploit escape the sandbox. seccomp limits the system calls. A separate container or virtual machine is the next step if this risk becomes too high.
* Bad, because three PDF parsers are more code and more dependencies, and PDFBox needs a JRE in the worker image.
* Bad, because MuPDF is AGPL-3.0. Strata starts `mutool` as a separate program and does not link or change it. The worker image must hold the licence texts of MuPDF, PDFBox (Apache-2.0, with its `NOTICE` file) and the JRE. It must also hold an offer of the source where a licence asks for one (tech design 0161).
* Not decided: the list of system calls for seccomp, the exact fields of the output, and OCR (M2).

## Changelog

* 2026-11-19: Created (#7, [diff](https://github.com/sravioli/strata/pull/27/files#diff-d8bf08a67bef30a9a4a2ba3f1bef99ba39f6e6ef007c449c869c334a06a51434)).
* 2026-11-21: Set the licence texts of Poppler from the licence of Strata (#85, [diff](https://github.com/sravioli/strata/pull/86/files#diff-d8bf08a67bef30a9a4a2ba3f1bef99ba39f6e6ef007c449c869c334a06a51434)).
* 2026-11-21: Retried a crash, the time limit and output that fails the check one time (#47, [diff](https://github.com/sravioli/strata/pull/60/files#diff-d8bf08a67bef30a9a4a2ba3f1bef99ba39f6e6ef007c449c869c334a06a51434)).
* 2026-11-21: Let a retry mark on the revision decide the retry, not the count of attempts (#95, [diff](https://github.com/sravioli/strata/pull/95/files#diff-d8bf08a67bef30a9a4a2ba3f1bef99ba39f6e6ef007c449c869c334a06a51434)).
* 2026-11-21: Added the class `EncryptedFile` (#48, [diff](https://github.com/sravioli/strata/pull/96/files#diff-d8bf08a67bef30a9a4a2ba3f1bef99ba39f6e6ef007c449c869c334a06a51434)).
* 2026-11-29: Set the PDF parsers to MuPDF, PDFium and PDFBox, and their licence texts. Also rewrote the file as a snapshot of its decisions, with the amendment notes moved into this changelog (#161, [diff](https://github.com/sravioli/strata/pull/163/files#diff-d8bf08a67bef30a9a4a2ba3f1bef99ba39f6e6ef007c449c869c334a06a51434)).
* 2026-12-01: Let the declared content type or the file name select the CSV reader for bytes that are text (#102, [diff](https://github.com/sravioli/strata/pull/171/files#diff-d8bf08a67bef30a9a4a2ba3f1bef99ba39f6e6ef007c449c869c334a06a51434)).
