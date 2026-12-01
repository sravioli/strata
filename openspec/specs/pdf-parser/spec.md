# pdf-parser Specification

## Purpose
Lets the tenant select the PDF parser for each upload with the field `pdf_parser` (tech design 0161). Makes the text of each parser equal in the ways that search needs.

## Requirements

### Requirement: The start of an upload takes an optional pdf_parser

The start body of `POST /v1/documents` and of `POST /v1/documents/{document_id}/revisions` SHALL accept the optional field `pdf_parser`. Its values SHALL be `accurate`, `fast` and `robust`. A start with no `pdf_parser` SHALL give `accurate`. A value that is not a string, or is not one of the three values, SHALL get `400`, and the API SHALL create no row. The revision SHALL hold the value.

#### Scenario: TC-161-02 A value that names an engine

- **WHEN** a client starts an upload with `pdf_parser` set to `mupdf`
- **THEN** the API answers `400`, and creates no document, revision or row of `upload_slots`

#### Scenario: Values that are not one of the three

- **WHEN** a client starts an upload with `pdf_parser` set to `""`, `"Accurate"`, `1` or `null`
- **THEN** the API answers `400` to each, and creates no row

#### Scenario: No value gives accurate

- **WHEN** a client starts an upload with no `pdf_parser`
- **THEN** the API answers `201`, and the revision holds `accurate`

#### Scenario: The next revision holds its own value

- **GIVEN** a document whose revision 1 holds `accurate`
- **WHEN** a client starts revision 2 with `pdf_parser` set to `robust`
- **THEN** revision 2 holds `robust`, and revision 1 still holds `accurate`

### Requirement: The API does not check pdf_parser against the format

The API SHALL accept `pdf_parser` for each declared content type, and SHALL NOT check it against the format of the file. The extraction process SHALL ignore the value for a file that is not PDF.

#### Scenario: TC-161-07 A DOCX file with robust

- **GIVEN** an upload of a DOCX file with `pdf_parser` set to `robust`
- **WHEN** the worker extracts it
- **THEN** the DOCX parser extracts it, and the API did not answer `400`

#### Scenario: A file that is not PDF with a value

- **GIVEN** a start with the declared content type of DOCX and `pdf_parser` set to `robust`
- **WHEN** the client starts the upload and sends the bytes of a ZIP archive with no Office main part
- **THEN** the API answers `201`, and the revision is `Failed` with `UnsupportedFormat` after the worker is done

### Requirement: The column pdf_parser holds only the three values

The table `revisions` SHALL have the column `pdf_parser`. It SHALL be `not null`, with the default `accurate`, and a check that permits only `accurate`, `fast` and `robust`.

#### Scenario: A value out of the list

- **WHEN** the worker role or the API role writes `pdf_parser` = `mupdf` to a revision
- **THEN** PostgreSQL rejects the write with a check violation

### Requirement: STRATA_PDF_PARSERS lists the enabled values

The API and the worker SHALL read the variable `STRATA_PDF_PARSERS`. It lists the enabled values, separated by commas. Its default SHALL be `accurate,robust`. A value that is not one of the three SHALL stop the process at start with an error that names the variable. An empty list SHALL do the same. The API SHALL answer `400` to a start with a value that is not in the list, and SHALL create no row. This rule SHALL also apply to `accurate` when a start has no `pdf_parser`.

#### Scenario: TC-161-08 A value that the deployment does not enable

- **GIVEN** `STRATA_PDF_PARSERS` set to `accurate`
- **WHEN** a client starts an upload with `pdf_parser` set to `robust` or `fast`
- **THEN** the API answers `400` to each, and creates no revision

#### Scenario: No value and no accurate in the list

- **GIVEN** `STRATA_PDF_PARSERS` set to `fast,robust`
- **WHEN** a client starts an upload with no `pdf_parser`
- **THEN** the API answers `400`, and creates no row

#### Scenario: A list that is not valid

- **WHEN** `strata api` or `strata worker` starts with `STRATA_PDF_PARSERS` set to `accurate,mupdf`, or to an empty value
- **THEN** the process stops with an error that names `STRATA_PDF_PARSERS`

### Requirement: The worker starts only an enabled parser

The worker SHALL NOT start a parser for a PDF whose value is not in its `STRATA_PDF_PARSERS`. The worker SHALL read the bytes before this check, and the check SHALL apply only when the bytes start with `%PDF-`. For such a PDF, the revision SHALL be `Failed` with the class `ParserNotEnabled`, and the job SHALL be `Done`. The job SHALL NOT retry, and the revision SHALL get no retry mark. A file that is not PDF SHALL be extracted with each value.

#### Scenario: A revision with a value that the worker does not enable

- **GIVEN** a PDF revision that holds `robust`, and a worker with `STRATA_PDF_PARSERS` set to `accurate`
- **WHEN** the worker claims its job
- **THEN** no extraction process starts, the revision is `Failed` with `ParserNotEnabled`, and the job is `Done`

#### Scenario: A DOCX file with a value that the worker does not enable

- **GIVEN** a DOCX revision that holds `fast`, and a worker with `STRATA_PDF_PARSERS` set to `accurate`
- **WHEN** the worker extracts it
- **THEN** the revision is `Ready` with the text of the file

### Requirement: Each value selects one parser

The worker SHALL give the value of the revision to the extraction process. `accurate` SHALL select MuPDF (`mutool`). `robust` SHALL select Apache PDFBox. `fast` SHALL select PDFium. The parser of a value SHALL NOT change at run time. Each parser SHALL give the classes of the requirement "A PDF that the parser cannot read gets a class" of `extraction-sandbox`.

#### Scenario: TC-161-01 Each value has its parser

- **GIVEN** three uploads of the same PDF, with `pdf_parser` set to `accurate`, `fast` and `robust`
- **WHEN** the worker extracts each one
- **THEN** MuPDF, PDFium and PDFBox extract them in this order, and each revision holds its value

#### Scenario: TC-7-11 fast and no value

- **GIVEN** two uploads of the same PDF, one with `pdf_parser` set to `fast` and one with no `pdf_parser`
- **WHEN** the worker extracts each one
- **THEN** PDFium extracts the first one, MuPDF extracts the second one, and each revision holds its value of `pdf_parser`

#### Scenario: TC-161-06 No value gives MuPDF

- **GIVEN** an upload of a PDF with no `pdf_parser`
- **WHEN** the worker extracts it
- **THEN** MuPDF extracts it, and the revision holds `accurate`

#### Scenario: TC-161-04 Search finds a file of robust

- **GIVEN** a PDF uploaded with `robust`
- **WHEN** the worker is done and the client searches for a word of the file
- **THEN** the search finds the file

#### Scenario: TC-161-05 A damaged PDF that only PDFBox reads

- **GIVEN** a damaged PDF that MuPDF rejects and PDFBox reads (from the corpus of #48)
- **WHEN** the tenant uploads it with `robust`
- **THEN** the revision is `Ready`
- **PENDING** The corpus comes with #48.

### Requirement: The text of each parser is clean

The extraction process SHALL divide the text into pages at the form feed. Then it SHALL apply `clean` to each page before it writes the block. For `fast`, the extraction process SHALL first replace each U+0002 and U+FFFE with a soft hyphen and a line break: PDFium gives these characters in place of a soft hyphen at the end of a line. `clean` is the steps of the requirement "Soft hyphens go", then the steps of the requirement "Bidi controls and control characters go".

#### Scenario: TC-161-03 No bidi mark, control character or soft hyphen

- **GIVEN** a PDF with a bidi mark, a stray control character and a soft hyphen in the text of each parser
- **WHEN** the worker extracts it with each value
- **THEN** the text parts hold none of the three

### Requirement: Soft hyphens go

`clean` SHALL first remove a soft hyphen (U+00AD) at the end of a line, together with the line break after it. Then it SHALL remove each other soft hyphen.

#### Scenario: A soft hyphen at the end of a line joins the word

- **GIVEN** the text of a page `exam\u{ad}\nple text`
- **WHEN** the extraction process cleans it
- **THEN** the text is `example text`

### Requirement: Bidi controls and control characters go

After the soft hyphens, `clean` SHALL remove the bidi controls (U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069). Then it SHALL replace with a space each control character other than newline and tab (U+0000 to U+001F, U+007F, U+0080 to U+009F).

#### Scenario: Each other soft hyphen and each bidi control goes

- **GIVEN** the text of a page `co\u{ad}op \u{200f}abc\u{2066}def\u{2069}`
- **WHEN** the extraction process cleans it
- **THEN** the text is `coop abcdef`

#### Scenario: A control character becomes a space

- **GIVEN** the text of a page `one\u{0}two\rthree\u{1b}four\u{85}five`, with a newline and a tab
- **WHEN** the extraction process cleans it
- **THEN** each of NUL, carriage return, escape and U+0085 is a space, and the newline and the tab stay

### Requirement: clean changes no other character

The steps of `clean` SHALL change no other character. Text in a right-to-left script SHALL keep its logical order. The client that shows a snippet sets the order on the screen.

#### Scenario: Text with none of them stays equal

- **GIVEN** the text of a page with Latin, Arabic and Hebrew letters, digits, punctuation, newlines and tabs only
- **WHEN** the extraction process cleans it
- **THEN** the text does not change, and the order of its characters does not change

### Requirement: No crate of Strata links MuPDF

Strata SHALL start `mutool` as a separate program. A check SHALL fail when `Cargo.lock` holds a package whose name starts with `mupdf` or is `fitz`. `make lint` and CI SHALL run the check.

#### Scenario: TC-161-09 A crate that links MuPDF

- **GIVEN** a `Cargo.lock` with a crate that links MuPDF
- **WHEN** the CI check runs
- **THEN** the check fails

#### Scenario: The Cargo.lock of the repository

- **WHEN** the check runs on the `Cargo.lock` of the repository
- **THEN** the check passes
