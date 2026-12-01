## MODIFIED Requirements

### Requirement: The worker records its metrics

The worker SHALL record `strata.jobs.waiting` and `strata.jobs.oldest_waiting_age`, by kind. It SHALL read them every 15 seconds. It SHALL record `strata.job.attempts`, by kind and result, and `strata.extraction.duration`, by format, result and `pdf_parser`. The attribute `pdf_parser` SHALL hold the value of the revision, which names no tenant. The attribute `format` SHALL hold the `format` of the output when the extraction succeeds, and otherwise `pdf`, `zip`, `cfb` or `other` from the first bytes of the file. The span of the call of `strata-extract` SHALL hold the same format.

#### Scenario: TC-133-04 No ID in a metric

- **GIVEN** the exporters write to memory
- **WHEN** two tenants each send requests to each route and each run a job
- **THEN** no metric data point has an attribute that holds a tenant ID, a document ID, an account ID or a revision number

#### Scenario: The extraction time by value

- **GIVEN** the exporters write to memory
- **WHEN** the worker extracts one PDF with `accurate` and one with `robust`
- **THEN** `strata.extraction.duration` has one data point with `pdf_parser` `accurate` and one with `pdf_parser` `robust`

#### Scenario: The format of an Office file

- **GIVEN** the exporters write to memory
- **WHEN** the worker extracts one DOCX file, and one ZIP archive with no Office main part
- **THEN** `strata.extraction.duration` has one data point with `format` `docx` and one with `format` `zip`
