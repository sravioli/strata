## MODIFIED Requirements

### Requirement: The extraction process detects the format from the bytes

`strata-extract` SHALL read the bytes of the file on standard input, and detect the format from the bytes, in this order:

1. Bytes that start with `%PDF-` SHALL be a PDF. A PDF SHALL go to the parser of the value of `pdf_parser` that the worker gives as the first argument of the process.
2. Bytes that start with `PK\x03\x04` SHALL be a ZIP archive. The process SHALL read the central directory, and SHALL decompress no entry to find the format. An archive with the entry `word/document.xml` SHALL be DOCX, with `ppt/presentation.xml` PPTX, and with `xl/workbook.xml` XLSX. Each other archive SHALL give `UnsupportedFormat`. A central directory that the process cannot read SHALL give `MalformedFile`.
3. Bytes that start with `D0 CF 11 E0 A1 B1 1A E1` SHALL be a CFB container, with the classes of the requirement "An Office file with a password" of `document-formats`.
4. Bytes that are text SHALL be CSV with the CSV hint, and SHALL give `UnsupportedFormat` with no hint (`document-formats`).
5. Each other file SHALL give `UnsupportedFormat`.

The file name and the declared content type SHALL NOT select a parser, except the CSV hint for bytes that are text. The worker SHALL never open an archive.

#### Scenario: TC-7-07 A ZIP archive with the name report.pdf

- **GIVEN** a file with the name `report.pdf` and the bytes of a ZIP archive
- **WHEN** the worker extracts it
- **THEN** the process detects the format from the bytes, not from the name

#### Scenario: A format that is not PDF

- **GIVEN** the bytes of a ZIP archive with no Office main part
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `UnsupportedFormat`, and the job is `Done`

#### Scenario: TC-102-09 An archive and a container that are not Office files

- **GIVEN** a ZIP archive with no Office main part, and a CFB container with no `EncryptedPackage`
- **WHEN** the worker extracts each one
- **THEN** each revision is `Failed` with `UnsupportedFormat`

#### Scenario: A PDF with a content type that is not PDF

- **GIVEN** the bytes of a PDF with the declared content type `text/plain`, and no `pdf_parser`
- **WHEN** the worker extracts it
- **THEN** MuPDF extracts its text

### Requirement: The extraction process writes one JSON document

`strata-extract` SHALL write on standard output one JSON document with the fields `format`, `count` and `blocks`. `format` SHALL be `pdf`, `docx`, `pptx`, `xlsx` or `csv`. `count` SHALL be the count of locations of the file: pages, sections, slides or worksheets. Each block SHALL have the `kind` of its format (`page` for PDF, `section` for DOCX and CSV, `slide` for PPTX, `sheet` for XLSX), its `index` from 1, and its text after the steps of `clean`. A location with no text SHALL give no block, and a file with no block SHALL give an empty list. The worker SHALL accept only the kind of the format, an `index` from 1 to `count`, and increasing indexes. `strata-extract` SHALL use one thread. Its exit codes SHALL be below 128 and SHALL NOT be 255. When the parser stops on a signal, `strata-extract` SHALL exit with its crash code. `ArchiveTooLarge` SHALL have the exit code 14.

#### Scenario: The known text of a PDF

- **GIVEN** a PDF of two pages with a known text on each page
- **WHEN** the worker extracts it with each of `accurate`, `fast` and `robust`
- **THEN** each output has `format` `pdf`, `count` 2 and one block of kind `page` for each page, with its text

#### Scenario: TC-7-09 The known text of each format

- **GIVEN** one PDF, DOCX, PPTX, XLSX and CSV file with known text
- **WHEN** the worker extracts each one
- **THEN** the output holds that text

#### Scenario: A kind that is not the kind of the format

- **GIVEN** an output with `format` `docx` and a block of kind `page`
- **WHEN** the worker checks it
- **THEN** the result is `InvalidOutput`

#### Scenario: TC-7-08 A scanned PDF with no text

- **GIVEN** a scanned PDF with no text
- **WHEN** the worker extracts it with each of `accurate`, `fast` and `robust`
- **THEN** each revision is not `Failed`, and it holds the class `NoText`

### Requirement: The sandbox has no network, no environment and no files of the worker

The worker SHALL run each extraction process in nsjail. The process SHALL have a new network namespace with no interface, a new PID namespace and a user namespace with no rights. The file system SHALL be read-only and hold only `strata-extract`, the parser of the run and their libraries. The worker SHALL mount a PDF parser only when the bytes start with `%PDF-`. For a PDF with `accurate`, the file system SHALL also hold the file of the run at `/in.pdf`. For `fast`, it SHALL hold the PDFium library at `/pdfium`. For `robust`, it SHALL hold the JRE at `/jre` and PDFBox with the class of Strata. A file that is not PDF SHALL get no parser mount, `pids.max` 2 and an empty environment. The environment SHALL be empty, except the one fixed variable of the requirement "The run of robust". The process SHALL NOT create files.

#### Scenario: TC-7-01 No network

- **GIVEN** an extraction process
- **WHEN** it tries to open a network connection
- **THEN** the attempt fails

#### Scenario: TC-7-02 No environment and no secrets

- **GIVEN** an extraction process
- **WHEN** it reads its environment and tries to read the files of the worker
- **THEN** it finds no variable of the worker and no secret

#### Scenario: No PDF parser for a file that is not PDF

- **GIVEN** a DOCX file with `pdf_parser` set to `robust`
- **WHEN** the worker builds the arguments of nsjail
- **THEN** the arguments mount no JRE and no PDFBox, and set `pids.max` 2 and no variable
