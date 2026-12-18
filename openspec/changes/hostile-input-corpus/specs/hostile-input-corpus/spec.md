# Spec Delta

## Purpose

A corpus of generated hostile files, and a check that runs each file in the real extraction sandbox. The check shows that each limit and check of tech design 0007 stops the files that it must stop, and that no parser crashes on them.

## ADDED Requirements

### Requirement: The manifest of the corpus

A manifest in git SHALL list each entry of the corpus. Each entry SHALL have a name, a format, a recipe, a declared content type, the expected result, and the limit or check that must stop it. The expected result SHALL be one class, a set of permitted classes, or "text": the extraction succeeds. No expected result SHALL hold `ExtractionCrash`.

#### Scenario: An entry that expects a crash

- **GIVEN** a manifest with an entry whose expected result holds `ExtractionCrash`
- **WHEN** the tests of the generator run
- **THEN** they fail, and name the entry

### Requirement: Each class has an entry

At least one entry SHALL permit each class of tech design 0007 for a reason in the file, except `ExtractionCrash`: `ExtractionTimeout`, `ExtractionMemory`, `ExtractionOutputTooLarge`, `ArchiveTooLarge`, `UnsupportedFormat`, `EncryptedFile` and `MalformedFile`. Each entry SHALL be in one category of tech design 0048.

#### Scenario: TC-48-01 Each entry is complete, and each class has an entry

- **GIVEN** the manifest
- **WHEN** the check runs
- **THEN** each entry has a file, an expected result and the limit or check that must stop it
- **AND** at least one entry permits each class of 0007 for a reason in the file, except `ExtractionCrash`
- **AND** no entry expects `ExtractionCrash`
- **PENDING** the check of this change (tasks 3.2 and 2.3)

### Requirement: The generated files

A script with the Python 3 standard library only SHALL build each file of the corpus from its recipe, on each run, into `target/hostile-corpus/`. The script SHALL give the same bytes on each run. Git SHALL hold no generated hostile file. The only exception SHALL be a regression file from fuzzing, with the recipe `file` and a manifest entry that says that the file is hostile. All generated files together SHALL be below 100 MB.

#### Scenario: The same bytes on each run

- **GIVEN** the manifest
- **WHEN** the generator runs two times
- **THEN** each file has the same bytes after the second run as after the first run

### Requirement: The check runs the real extraction

The check SHALL run the real `strata-extract` in the real sandbox, with the limits of tech design 0007, through the code that the worker uses. It SHALL run each PDF entry one time with each value of `pdf_parser`: `accurate`, `fast` and `robust`. It SHALL start at most 4 extractions at the same time, and not more than the count of CPU cores. It SHALL fail, and SHALL NOT skip, when nsjail, user namespaces, a parser or a corpus file is not available.

#### Scenario: TC-48-02 A zip bomb with true sizes

- **GIVEN** a DOCX, a PPTX and an XLSX file with true sizes, each with an XML part that expands to more than 500 MB of whitespace
- **WHEN** the check extracts each one
- **THEN** the class is `ArchiveTooLarge`
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-03 Entries that share data

- **GIVEN** an XLSX file with 1,000 sheet entries that point to the same compressed data of 1 MB
- **WHEN** the check extracts it
- **THEN** the class is `ArchiveTooLarge`, and the XLSX reader does not open the file
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-04 False directory sizes

- **GIVEN** a DOCX, a PPTX and an XLSX file whose headers say that each entry is below 1 KB, but whose data expands to more than 500 MB
- **WHEN** the check extracts each one
- **THEN** the DOCX and the PPTX get `MalformedFile`, because an entry expands beyond its declared size
- **AND** the XLSX gets `MalformedFile` or `ExtractionMemory`
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-05 XML entity expansion

- **GIVEN** a DOCX, a PPTX and an XLSX file, each with an XML part that has a DTD of nested entities
- **WHEN** the check extracts each one
- **THEN** no entity expands
- **AND** the DOCX and the PPTX get `MalformedFile`
- **AND** the XLSX gets `MalformedFile`, or its text with no expanded entity
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-06 Encrypted files

- **GIVEN** a PDF with only an owner password, a PDF with a user password, a DOCX file with a password, and a DOCX file with a ZIP entry that has the encryption flag
- **WHEN** the check extracts each one
- **THEN** the first PDF gives its text with each parser
- **AND** the second PDF gets `EncryptedFile` with each parser
- **AND** the DOCX file with a password and the DOCX file with the encryption flag get `EncryptedFile`
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-07 A type that does not agree with the content

- **GIVEN** a file with the declared type `application/pdf` and the bytes of a DOCX file, a file with bytes in no supported format, and a valid PDF that also has a ZIP central directory at the end
- **WHEN** the check extracts each one
- **THEN** the first gives the text of the DOCX
- **AND** the second gets `UnsupportedFormat`
- **AND** the third gives the text of the PDF with each parser, because detection reads the start of the file
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-08 Large output

- **GIVEN** a CSV file of 60 MB of text
- **WHEN** the check extracts it
- **THEN** the class is `ExtractionOutputTooLarge`
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-09 A compressed PDF stream

- **GIVEN** a PDF with a compressed content stream that expands to more than 1 GB of text operators
- **WHEN** the check extracts it with each parser
- **THEN** the class is `ExtractionOutputTooLarge`, `ExtractionMemory` or `ExtractionTimeout`
- **PENDING** the check of this change (tasks 3.2 and 2.3)

#### Scenario: TC-48-10 Truncated, malformed and deep files

- **GIVEN** a DOCX file with no central directory, a PDF cut in half, a DOCX file with 1,000,000 nested elements, and a PDF with 1,000,000 nested arrays
- **WHEN** the check extracts each one, and each PDF with each parser
- **THEN** each one gives text or gets `MalformedFile`
- **PENDING** the check of this change (tasks 3.2 and 2.3)

### Requirement: A failure of the check names the entry

The check SHALL fail when the result of an entry is `ExtractionCrash`, or a class that its entry does not permit. The failure message SHALL name the entry, the parser and the class.

#### Scenario: TC-48-11 A result that the entry does not permit

- **GIVEN** any entry
- **WHEN** its result is `ExtractionCrash`, or a class that its entry does not permit
- **THEN** the check fails, and the failure names the entry, the parser and the class
- **PENDING** the check of this change (tasks 3.2 and 2.3)

### Requirement: When the check runs

`make corpus` SHALL run the generator, then the check. CI SHALL run `make corpus` in the job `corpus` on each pull request and each push to `main` that changes the crate `strata-extract`, `Cargo.lock`, the configuration of the sandbox, the generator, the manifest or the check. The job SHALL have a timeout of 15 minutes. The required check `ci-ok` SHALL need the job `corpus`, so a failure of the corpus stops the merge. `make l1` SHALL NOT run the check.

#### Scenario: A change to extraction runs the corpus

- **GIVEN** a pull request that changes a file of `crates/strata-extract/`
- **WHEN** CI runs
- **THEN** the job `corpus` runs `make corpus`, and `ci-ok` fails when the job fails

#### Scenario: A change outside extraction skips the corpus

- **GIVEN** a pull request that changes only `docs/`
- **WHEN** CI runs
- **THEN** the job `corpus` does not run, and `ci-ok` does not fail for it
