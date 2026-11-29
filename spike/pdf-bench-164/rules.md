# Rules of the rerun (#164)

These rules are fixed before the run collects data. `score.py` applies them. The owner can change them until the results are computed. After that they do not change.

The owner decided X = 2 percentage points. The owner accepted these rules on 2026-11-29, after phase 1 and before the run of phase 2. On the same day the owner accepted a minimum of 100 files for each value and about 4,000 files in total, from the measures of phase 1.

## Engines

Poppler `pdftotext`, PDFium (Rust, `pdfium-render`), MuPDF `mutool`, pdf_oxide (Rust), Apache PDFBox, pdf.js and xpdf `pdftotext` 4.x. `versions.txt` records the exact version of each one.

## How an engine runs

- Each run is one engine on one file, under `.tools/bin/nsjail`, with the arguments of `crates/strata/src/sandbox.rs` and the limits of 0007: 1 GB memory, 60 s CPU, 120 s wall, 50 MB output, `pids.max` 2.
- The engine gets the PDF on standard input, as `strata-extract` does. It writes UTF-8 text to standard output, with a form feed after each page.
- If an engine cannot run with a limit, the harness relaxes only that limit, by the smallest step that works. `deviations.md` records it. A deviation is a finding: the engine needs it in production too.

## Truth

All text that a person sees on the page is in the truth. This includes headers, footers, watermarks and the values of form fields. These are also in the truth:

- Invisible text in render mode 3 over an image (an OCR layer). It is there so that search finds the text of a scan.

These are not in the truth:

- Text that a person does not see: white on white, text outside the CropBox, text in an optional content layer that is off.
- Annotations (comments, FreeText, stamps), the names of form fields, attachments, JavaScript, metadata.

An engine that writes text that is not in the truth loses score (edit similarity and F1 both count extra text).

## Expected outcome

Each file has one expected outcome in `manifest.jsonl`:

- `text`: the engine must give text. Empty output is a failure.
- `notext`: a scan with no text layer, or text drawn as outlines. Output with more than 20 letters is a failure.
- `reject`: a file with a user password. Output with more than 20 letters is a failure. A non-zero exit is the expected result.
- `damaged`: text or a non-zero exit are both expected.

For each outcome, a timeout, a memory stop, a crash, an output over the limit, or a failure of the sandbox is a failure.

## Scoring

Normalisation, the same for the truth and each output, before each measure:

1. Remove the bidi controls U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069, and the soft hyphen U+00AD. A soft hyphen at the end of a line also removes the line break after it (the `clean` of design 0161).
2. Replace each other control character, other than newline and tab, with a space. The form feed becomes a space after the split into pages.
3. Unicode NFC.
4. Each run of white space becomes one space.

A ligature code point (for example U+FB01) stays. It counts as a wrong character, because search does not find `office` in it. NFKC is not used.

Measures for each file:

- `sim`: edit similarity, 1 − Levenshtein distance / the length of the longer text. Used where the manifest says the order is defined.
- `f1`: F1 of the multiset of words (split on white space). Used for all files. It is the measure of quality where the order is not defined.
- `quality`: `sim` where the order is defined, otherwise `f1`.
- `kept`: for a damaged file, the word recall against the truth of its base file.
- `ms_page`: the wall time of the run, including the start of the engine, divided by the pages of the base file. Production starts a new sandbox for each file, so the start is part of the cost.
- `cpu_ms`: `usage_usec` of `cpu.stat` of the cgroup of the run.
- `peak_mb`: `memory.peak` of the cgroup of the run.

## Groups

- Quality files: `expected` is `text`. They feed `quality`.
- Damaged files: `expected` is `damaged`. They feed `kept`.
- All files feed the failure rate.
- Time: a serial run (one run at a time) of a fixed sample of at least 300 quality files feeds `ms_page`. The other runs can be parallel, so their wall time is not used.

## Aggregation

Each file has one value in each dimension of `manifest.jsonl`. For a measure:

1. The mean over the files of each value of a dimension.
2. The mean over the values of that dimension.
3. The mean over the dimensions.

A value with fewer than 100 files is not used, and the report names it. Phase 1 measured a standard deviation of the paired difference of `quality` of 0.03 to 0.27. With 100 files, the 95 % interval of the mean of one value is about ±0.03 for the pairs with the largest spread. Weights are equal. The report gives each value, so the owner can weight again later.

The failure rate is the plain share of failed runs over all files, not aggregated by dimension. Its 95 % confidence interval for a paired difference between two engines comes from a paired bootstrap with 10,000 samples over files.

## Names and default

- `accurate`: the highest aggregated `quality`.
- `fast`: the lowest median `ms_page`.
- `robust`: the highest median `kept`.
- Default: keep each engine whose failure rate is not more than 2 points above the lowest failure rate. Of these, the highest aggregated `quality` is the default. If the confidence interval of a difference includes the 2-point limit, the owner decides.
- If one engine wins two names, the owner decides.
- An engine that is not Poppler, PDFium or MuPDF can take a value only after a new decision of the owner.

## Truth check

A file where each engine has a `quality` below 0.5 goes to quarantine. A person examines it before the results. The usual cause is an error in the truth. The report gives the count of files in quarantine and the cause of each.
