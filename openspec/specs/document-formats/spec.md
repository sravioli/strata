# document-formats Specification

## Purpose
Reads the text of DOCX, PPTX, XLSX and CSV files in the sandbox, and gives each text a location that a reader can find in the file (tech design 0102).

## Requirements

### Requirement: The sections of a DOCX file

For a DOCX file, the extraction process SHALL write one block of kind `section` for each section with text. A paragraph with the outline level 0 that is in no table cell SHALL start a new section. The outline level SHALL come from the paragraph, or else from its style or the parent styles of that style, to a depth of 10. The text before the first such paragraph SHALL be section 1. When section 1 has no text, the first such paragraph SHALL be in section 1.

#### Scenario: TC-102-01 Sections at headings of level 1

- **GIVEN** a DOCX file with text before its first heading and two headings of level 1
- **WHEN** the worker extracts it
- **THEN** the text parts have the locations `section` 1, 2 and 3, each with its text

#### Scenario: A file with no heading

- **GIVEN** a DOCX file with two paragraphs and no heading of level 1
- **WHEN** the extraction process reads it
- **THEN** the output has `count` 1 and one block of kind `section` with the number 1

#### Scenario: A file that starts with a heading

- **GIVEN** a DOCX file that starts with a heading of level 1, and has a second heading of level 1
- **WHEN** the extraction process reads it
- **THEN** the output has two sections, and section 1 starts with the first heading

#### Scenario: A heading from a style in another language

- **GIVEN** a DOCX file whose heading style has the identifier `berschrift1` and the outline level 0 in `word/styles.xml`
- **WHEN** the extraction process reads it
- **THEN** each paragraph of that style starts a section

### Requirement: The text of the body of a DOCX file

The text SHALL hold the text of each run, a tab for each tab, and a newline for each line break and at the end of each paragraph. A table cell SHALL end with a tab, so one row of a table is one line. The text SHALL hold the text of text boxes. It SHALL NOT hold the text that a tracked change removes, field codes, or the content of `mc:Fallback`, which repeats its `mc:Choice`.

#### Scenario: A table row is one line

- **GIVEN** a DOCX file with a table of two rows and two cells in each row
- **WHEN** the extraction process reads it
- **THEN** the text has one line for each row, with a tab after each cell

#### Scenario: A text box of Word

- **GIVEN** a DOCX file with a text box in `mc:AlternateContent`, with the same text in `mc:Choice` and in `mc:Fallback`
- **WHEN** the extraction process reads it
- **THEN** the text holds the text of the box one time

#### Scenario: No removed text and no field codes

- **GIVEN** a DOCX file with a tracked removal and a field code
- **WHEN** the extraction process reads it
- **THEN** the text holds neither of them

### Requirement: The other parts of a DOCX file

A footnote, an endnote and a comment SHALL go into the section of their reference, after the text of the body of that section. An item with no reference SHALL give no text. Each header and each footer SHALL go into section 1, one time.

#### Scenario: TC-102-11 Headers, notes and comments

- **GIVEN** a DOCX file with a header, and a footnote and a comment in section 2, and a PPTX file with notes on slide 1
- **WHEN** the worker extracts each one
- **THEN** the header is in `section` 1, the footnote and the comment are in `section` 2, and the notes are in `slide` 1

### Requirement: The text of a PPTX file

For a PPTX file, the extraction process SHALL write one block of kind `slide` for each slide with text, numbered from 1 in the order of the presentation. A hidden slide SHALL be a slide. The text of a slide SHALL hold the text of each run, a newline for each line break and at the end of each paragraph, in the order of the XML of the slide. The notes of a slide SHALL follow the text of the slide in its block. The extraction process SHALL NOT read the masters or the layouts.

#### Scenario: TC-102-02 A slide with no text

- **GIVEN** a PPTX file of three slides, where slide 2 has no text
- **WHEN** the worker extracts it
- **THEN** the text parts have the locations `slide` 1 and 3

### Requirement: A PPTX file with a missing part

A relationship of a slide or of the list of slides that points to no part of the archive SHALL give `MalformedFile`.

#### Scenario: A relationship to a missing part

- **GIVEN** a PPTX file whose list of slides points to a part that the archive does not hold
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `MalformedFile`, and the job is `Done`

### Requirement: The text of an XLSX file

For an XLSX file, the extraction process SHALL write one block of kind `sheet` for each worksheet with a value, numbered from 1 in the order of the workbook. A chart sheet SHALL get no number. A hidden worksheet SHALL be a worksheet. The text SHALL have one line for each row with a value and a tab between the cells of a row. Empty cells at the end of a row SHALL give nothing. A formula SHALL give its cached value.

#### Scenario: TC-102-03 Two worksheets

- **GIVEN** an XLSX file of two worksheets with known values
- **WHEN** the worker extracts it
- **THEN** the text parts have the locations `sheet` 1 and 2, each with the values of its worksheet

### Requirement: The XLSX reader streams the cells

The reader SHALL stream the cells, so a worksheet with few cells far apart SHALL NOT use memory for each empty cell.

#### Scenario: A sparse worksheet

- **GIVEN** an XLSX file with values only in `A1` and `CV1000000`
- **WHEN** the extraction process reads it
- **THEN** the text holds both values, and the process stays far below the memory limit

### Requirement: The text of a CSV file

For a CSV file, the extraction process SHALL read the text with the comma as the separator. Records SHALL be able to have different counts of fields, and a field in quotes SHALL be able to hold a newline. The text SHALL have one line for each record and a tab between the fields, with no quotes around a field and one quote for each doubled quote. The text SHALL be one block of kind `section` with the number 1.

#### Scenario: TC-102-04 A field in quotes

- **GIVEN** a CSV file with a field in quotes that holds a comma and a newline
- **WHEN** the worker extracts it with the content type `text/csv`
- **THEN** the text part has the location `section` 1 and the text of the field with no quotes

#### Scenario: A CSV file with semicolons

- **GIVEN** a CSV file with the hint, whose fields are separated by semicolons
- **WHEN** the extraction process reads it
- **THEN** each line is one field, and the text holds each word of the file

### Requirement: The CSV hint selects a reader only for text

The worker SHALL give the CSV hint to the extraction process when the media type of the declared content type, with no parameters, is `text/csv` in any case. It SHALL also give the hint when the file name ends with `.csv` in any case. Text with the hint SHALL be CSV. Text with no hint SHALL give `UnsupportedFormat`. The hint SHALL NOT select a parser for bytes that are not text.

#### Scenario: TC-102-05 The name or the content type gives the hint

- **GIVEN** UTF-8 text with the name `data.csv` and the content type `application/octet-stream`
- **WHEN** the worker extracts it
- **THEN** it is CSV
- **AND** the same text with the name `data.txt` and the content type `text/plain` gives `UnsupportedFormat`

#### Scenario: TC-102-06 An XLSX file with a CSV name

- **GIVEN** the bytes of an XLSX file with the name `report.csv` and the content type `text/csv`
- **WHEN** the worker extracts it
- **THEN** the XLSX reader reads it

### Requirement: Bytes that are text

Bytes SHALL be text when they are valid UTF-8 and hold no NUL. One UTF-8 byte order mark at the start SHALL be permitted, and the extraction process SHALL remove it.

#### Scenario: A byte order mark

- **GIVEN** a CSV file with the hint that starts with a UTF-8 byte order mark
- **WHEN** the extraction process reads it
- **THEN** the text does not start with the mark

#### Scenario: Bytes that are not UTF-8, with the hint

- **GIVEN** a file with the name `data.csv` whose bytes are Latin-1 text with a byte above 127
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `UnsupportedFormat`

#### Scenario: A content type with parameters

- **GIVEN** UTF-8 text with the content type `Text/CSV; charset=utf-8` and the name `export`
- **WHEN** the worker extracts it
- **THEN** it is CSV

### Requirement: An Office file with a password

The extraction process SHALL give `EncryptedFile` to a CFB container with the stream `EncryptedPackage` at its root, and to an Office archive whose part is encrypted in the ZIP. It SHALL give `UnsupportedFormat` to each other CFB container. These classes SHALL NOT retry.

#### Scenario: TC-102-07 An Office file with a password

- **GIVEN** an Office file with a password (a CFB container with the stream `EncryptedPackage`)
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `EncryptedFile`, and the job is `Done`

### Requirement: The archive limit

The extraction process SHALL add the uncompressed sizes in the central directory of a DOCX, PPTX or XLSX archive before it decompresses an entry. A sum above 500 MB, or a sum that overflows, SHALL give `ArchiveTooLarge`. For DOCX and PPTX, it SHALL count the bytes that it decompresses from all parts of the archive, and SHALL stop with `ArchiveTooLarge` when the count passes 500 MB. The readers SHALL stream each part, and SHALL NOT read a whole part into memory. `ArchiveTooLarge` SHALL NOT retry.

#### Scenario: TC-7-03 A DOCX file that expands to more than 500 MB

- **GIVEN** a DOCX file that expands to more than 500 MB
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `ArchiveTooLarge`, the job is `Done`, and the worker continues with other jobs

### Requirement: False sizes in an archive

An entry that expands beyond its declared size SHALL give `MalformedFile`, before the memory limit. This class SHALL NOT retry.

#### Scenario: TC-102-08 False sizes in the central directory

- **GIVEN** a DOCX file whose central directory gives small sizes, and whose `word/document.xml` expands above 500 MB
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `MalformedFile`, not `ExtractionMemory`

### Requirement: The readers stop at the output limit

The readers of DOCX, PPTX, XLSX and CSV SHALL count the bytes of their text, and SHALL stop with `ExtractionOutputTooLarge` when the count passes 50 MB.

#### Scenario: A DOCX file with more than 50 MB of text

- **GIVEN** a DOCX file with 60 MB of text that expands to less than 500 MB
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `ExtractionOutputTooLarge`

### Requirement: Malformed Office files

XML that the reader cannot parse, a missing main part, and an archive that the reader cannot read SHALL give `MalformedFile`. The DOCX and PPTX reader SHALL give `MalformedFile` to an XML part with a document type declaration (DTD), before it reads an entity of the DTD. Office parts do not need a DTD. This class SHALL NOT retry.

#### Scenario: Broken XML in a DOCX file

- **GIVEN** a DOCX file whose `word/document.xml` is not well-formed XML
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `MalformedFile`, and the job is `Done`

#### Scenario: A DTD in a PPTX file

- **GIVEN** a PPTX file whose slide part has a DTD, and no reference to an entity of the DTD
- **WHEN** the extraction process reads it
- **THEN** the class is `MalformedFile`

### Requirement: Search finds each format

The search SHALL find the text of each format, with the location of the text.

#### Scenario: TC-102-10 A search in each format

- **GIVEN** a DOCX, a PPTX, an XLSX and a CSV file, each with one known word
- **WHEN** the worker is done and the client searches for each word
- **THEN** the search finds each file, with the location of the word
