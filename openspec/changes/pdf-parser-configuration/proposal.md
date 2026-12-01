Issue: #161

# Proposal

## Why

Tech design 0161 gives the field `pdf_parser` three values: `accurate` (MuPDF), `fast` (PDFium) and `robust` (Apache PDFBox). The walking skeleton has no such field, and it extracts each PDF with `pdftotext` (Poppler). This change implements 0161 for the three values, and removes Poppler. PDFium moves from [#103](https://github.com/sravioli/strata/issues/103) to this change. #103 keeps the other limits and failure classes of 0007 and the seccomp allowlist.

## What Changes

- Add the optional field `pdf_parser` to the start of an upload, for a new document and for a new revision. The values are `accurate`, `fast` and `robust`. No value gives `accurate`. Each other value gives `400` and creates no row.
- Add the variable `STRATA_PDF_PARSERS` to the API and to the worker. It lists the enabled values, separated by commas. Its default is `accurate,robust`. The API answers `400` to a value that is not in the list.
- Add the failure class `ParserNotEnabled`. A revision whose value is not in the list of the worker is `Failed` with this class, and its job is `Done`. The worker starts no parser, and the job does not retry. This changes `core`, the Lean model and its proofs, and the check of the column `error_class`.
- Add a migration `V7`. It adds the column `pdf_parser` to `revisions`, `not null`, with the default `accurate` and a check that lists the three values. It adds `ParserNotEnabled` to the check of `error_class`.
- The worker reads `pdf_parser` of the revision and gives it to `strata-extract` as its one argument.
- `accurate`: `strata-extract` runs `mutool draw -q -F text -o - /in.pdf`. The worker writes the bytes to a file in the folder of `STRATA_INPUT_DIR`, mounts the file read-only at `/in.pdf`, and removes it after the run.
- `fast`: `strata-extract` reads the PDF with the crate `pdfium-render`, which loads `libpdfium.so` from `/pdfium`. The run has the limits of 0007 with no change: `pids.max` 2 and an empty environment.
- `robust`: `strata-extract` runs the JRE with the fixed flags of 0161 and a small Java class of Strata. The class calls `PDFTextStripper` and ends each page with a form feed. This run gets `pids.max` 16 and the one variable `LD_LIBRARY_PATH=/jre/lib:/jre/lib/server`.
- Add the function `clean` to `strata-extract`, with the four steps of 0161. It runs on the text of each page for each parser. A NUL now becomes a space, not nothing. No stored data exists.
- Map the failures of each parser to `EncryptedFile`, `MalformedFile` and `Crash`, as for `pdftotext` now.
- Add the attribute `pdf_parser` to the metric `strata.extraction.duration`.
- Add a check of `Cargo.lock` that fails when a crate links MuPDF, to `make lint` and CI.
- `make setup` installs the pinned Temurin JRE, the pinned PDFBox jar and the pinned PDFium library into `.tools/`, and compiles the Java class with a pinned Temurin JDK that only the build uses. It warns when `mutool` is missing.
- Remove `pdftotext` and `poppler-utils` from `strata-extract`, the sandbox, `make setup`, CI and the docs.
- Pin the jobs of CI that run a parser to `ubuntu-26.04`, in place of `ubuntu-latest`.
- Update ADR 0011, design 0049 and `docs/agents/testing.md`, which name Poppler. Add `ParserNotEnabled` and `STRATA_INPUT_DIR` to designs 0007 and 0161. Each design and ADR that changes gets a Changelog line.

Not in this change:

- The other limits and failure classes of 0007, and the seccomp allowlist ([#103](https://github.com/sravioli/strata/issues/103)).
- DOCX and the other formats ([#102](https://github.com/sravioli/strata/issues/102)).
- The hostile corpus, with three runs of each PDF entry ([#48](https://github.com/sravioli/strata/issues/48)).
- The worker image, the licence texts and offers of source in it, and the pinned versions in it ([#43](https://github.com/sravioli/strata/issues/43)).
- A fallback to a second parser ([#162](https://github.com/sravioli/strata/issues/162)).
- A selector for `pdf_parser` in the demo frontend. The frontend sends no value, so it gets `accurate`.

## Points that 0161 does not settle

Task 9.1 writes the points that change a design into designs 0007 and 0161.

- **A revision with a value that is not in the list of the worker.** The API and the worker can have different lists. The worker then starts no parser. The revision is `Failed` with the new class `ParserNotEnabled`, and the job is `Done`. A retry gives the same result until the list changes, so the job does not retry. The tenant uploads the file again after the fix.
- **No value when the list has no `accurate`.** A start with no `pdf_parser` gets `accurate`. When `STRATA_PDF_PARSERS` does not hold `accurate`, the API answers `400` to that start, as for a value that is not in the list. Thus no revision gets a value that the deployment does not enable at the start.
- **The JRE of production, and a JDK for the build only.** The sandbox runs the Temurin JRE 21.0.13.1+2, the JRE of #164 (SHA-256 `18f44fab9065217f3ba61d0eef8a7b5f3c3713aa7293001b0d4ac10ede3850f0`). The worker image of #43 holds the same JRE. The Java class needs `javac`, so the build compiles it with the Temurin JDK 21.0.13.1+2. The JDK does not go into the sandbox.
- **The pinned downloads.** `.github/requirements/tools.env` holds the version and the SHA-256 of the JRE, the JDK, `pdfbox-app-3.0.8.jar` (`f6b3a80c39747ff0ef5d06708bc03882152403de58dbef4a1fbffbee568eceb1`) and `pdfium-linux-x64.tgz` of `bblanchon/pdfium-binaries` `chromium/8179` (`b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b`). These are the downloads of #164. The install script stops when a SHA-256 is different, and installs nothing.
- **`pdfium-render` 0.9.6.** The version of #164, with no default features and the features `pdfium_latest` and `thread_safe`. It loads `libpdfium.so` at run time, so the build does not need PDFium. `cargo deny` checks its licence.
- **Settings for the folders of the parsers.** Each setting names a folder:
  - `STRATA_INPUT_DIR` holds the file of each run of `accurate`. It must exist, belong to the user of the worker, and have no rights for the group or other users. The worker does not create it.
  - `STRATA_PDFIUM` holds `libpdfium.so`.
  - `STRATA_JRE` holds the JRE.
  - `STRATA_PDFBOX` holds `pdfbox-app.jar` and the compiled class.

  This is the same pattern as `STRATA_NSJAIL` and `STRATA_EXTRACT`. The worker reads a setting only when its list holds the value of that setting. A missing setting, or a folder that breaks its rule, stops `strata worker` with an error that names the variable. `make l1`, `make dev`, `make l2` and CI set each setting.
- **`mutool` from the system, and a pinned runner.** Locally and in CI, `mutool` comes from the package `mupdf-tools` of the system (0161, rule 2). `ubuntu-latest` is now Ubuntu 26.04, with MuPDF 1.27.0. The jobs that run a parser pin `ubuntu-26.04`, so the version does not change when `ubuntu-latest` changes. The benchmark of #164 used 1.28.7. The pinned version of production comes with the image (#43).
- **The exit codes of the Java class.** The class exits with 0, 11 for a password that it needs (`InvalidPasswordException`), and 12 for each other error of PDFBox. `strata-extract` maps 11 to `EncryptedFile`, 12 to `MalformedFile`, and each other result to `Crash`.
- **The failures of `mutool` and PDFium.** `mutool` exits with 1 for a user password and for a broken file. `strata-extract` reads the bytes, as it does for `pdftotext` now: a file with `/Encrypt` gives `EncryptedFile`, and each other file gives `MalformedFile`. For PDFium, the password error of `pdfium-render` gives `EncryptedFile`, and its format and file errors give `MalformedFile`.
- **The check of `Cargo.lock`.** A crate links MuPDF when its name starts with `mupdf` or is `fitz`. The check is a Python script in `scripts/`, with a test in `scripts/tests/`.

A probe on 2026-11-29 ran `mutool` 1.28.7 and the Java class of #164 on the fixtures of `crates/strata-tests/fixtures/`, outside the sandbox. Both parsers end each page with a form feed. Both give exit 1 for `user-password.pdf` and `broken.pdf`, and give the text of `two-pages.pdf` and `owner-password.pdf`. Thus the classes of the fixtures stay the same for these two parsers. The probe did not use PDFium, the `mupdf-tools` package of a distribution, or the sandbox. Task 1.4 checks them before the parsers change.

## Test cases

This change carries these test cases as scenarios with their TC ID:

- 0161: TC-161-01, TC-161-02, TC-161-03, TC-161-04, TC-161-06, TC-161-08, TC-161-09, TC-161-10 and TC-161-11.
- 0007: TC-7-11.

These test cases get a scenario with the marker `PENDING`, because a part of them needs a later change:

| Test case | The part in this change | The part that waits | Issue |
|---|---|---|---|
| TC-161-07 | A scenario with no TC ID checks that the API accepts `pdf_parser` for a file that is not PDF. | The DOCX parser. | [#102](https://github.com/sravioli/strata/issues/102) |
| TC-161-05 | None. | The damaged PDF of the corpus. | [#48](https://github.com/sravioli/strata/issues/48) |

## Capabilities

### New Capabilities

- `pdf-parser`: the field `pdf_parser` of the start body and its column, `STRATA_PDF_PARSERS`, `ParserNotEnabled`, the parser of each value, the function `clean`, and the check of `Cargo.lock` for MuPDF. The requirement "The API checks the start body" of `document-upload` does not change, because the new field is optional.

### Modified Capabilities

- `extraction-sandbox`: the PDF goes to the parser of the value, not to `pdftotext`. The file system of the sandbox holds the parser of the run. `accurate` gets the file at `/in.pdf`. `fast` gets PDFium at `/pdfium`. `robust` gets `pids.max` 16 and one fixed variable.
- `revision-lifecycle`: a `Failed` revision can hold `ParserNotEnabled`.
- `job-queue`: `strata worker` reads `STRATA_INPUT_DIR`, `STRATA_PDFIUM`, `STRATA_JRE` and `STRATA_PDFBOX`.
- `observability`: `strata.extraction.duration` has the attribute `pdf_parser`.
- `dev-services`: `make setup` installs the JRE, PDFBox and PDFium, compiles the class, and warns when `mutool` is missing. The jobs of CI that run a parser pin `ubuntu-26.04` and have no `poppler-utils`.

## Impact

- `crates/core/src/revision.rs`: the class `ParserNotEnabled`. `lean/`: the regenerated translation, the class in the model, and the map of the classes in the proofs. The theorem statements do not change.
- `crates/strata/migrations/V7__pdf_parser.sql`: the new column and the new class.
- `crates/strata/src/`: the start body (`upload.rs`, `db/upload.rs`), `STRATA_PDF_PARSERS` (API and worker), the worker (`worker.rs`, `extraction.rs`), the sandbox (`sandbox.rs`), and the metric (`telemetry.rs`).
- `crates/strata-extract/`: the three parsers, `clean`, and the map of the failures. `PDFTOTEXT` goes away. New dependency: `pdfium-render` 0.9.6.
- `java/` (new): the Java class for PDFBox, with no other Java code.
- `crates/strata-tests/`: L1 tests of the field, the list, the three parsers and the sandbox, and L2 tests with `robust`.
- `scripts/`: the install of the JRE, the JDK, PDFBox and PDFium, and the check of `Cargo.lock`, with tests in `scripts/tests/`.
- `Makefile`, `.github/workflows/ci.yml`, `.github/requirements/tools.env`, `deny.toml`.
- `docs/adr/0011-walking-skeleton-postgres-search.md`, `docs/tech-design/0049-walking-skeleton.md`, `docs/tech-design/0007-extraction-sandbox.md`, `docs/tech-design/0161-pdf-parser-configuration.md`, `docs/agents/testing.md`.
