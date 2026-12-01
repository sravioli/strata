## MODIFIED Requirements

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
