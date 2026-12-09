# Spec Delta

## MODIFIED Requirements

### Requirement: The worker process

`strata worker` SHALL connect as `strata_worker`. It SHALL run at most 2 jobs at the same time. With no job, it SHALL poll after 1 second, two times longer after each empty poll, up to 10 seconds. It SHALL run the cleanup of `Done` jobs each 60 seconds. Its logs SHALL hold no tenant content. It SHALL read the setting of a parser only when its `STRATA_PDF_PARSERS` holds the value of that parser.

#### Scenario: The cleanup runs in the worker

- **GIVEN** a `Done` job that ended 25 hours ago
- **WHEN** the loop of the worker reaches its first cleanup
- **THEN** the job does not exist

#### Scenario: A setting that is missing

- **WHEN** `strata worker` starts with no `STRATA_NSJAIL`, no `STRATA_EXTRACT` or no `STRATA_CGROUP`, with a path that does not exist, or with a cgroup that it cannot write
- **THEN** it stops with an error that names the variable

#### Scenario: A folder of a parser that is missing

- **GIVEN** `STRATA_PDF_PARSERS` set to `accurate,fast,robust`
- **WHEN** `strata worker` starts with no `STRATA_INPUT_DIR`, `STRATA_MUTOOL`, `STRATA_PDFIUM`, `STRATA_JRE` or `STRATA_PDFBOX`, or with a folder that does not exist
- **THEN** it stops with an error that names the variable

#### Scenario: An input folder that other users can read

- **WHEN** `strata worker` starts with a `STRATA_INPUT_DIR` that has a right for the group or for other users, or that belongs to a different user
- **THEN** it stops with an error that names `STRATA_INPUT_DIR`

#### Scenario: No folder of a parser that is not enabled

- **GIVEN** `STRATA_PDF_PARSERS` set to `accurate`
- **WHEN** `strata worker` starts with `STRATA_INPUT_DIR` and `STRATA_MUTOOL`, and with no `STRATA_PDFIUM`, `STRATA_JRE` or `STRATA_PDFBOX`
- **THEN** it starts

### Requirement: The settings of the parsers

`strata worker` SHALL read one folder for each enabled parser. `STRATA_INPUT_DIR` SHALL hold the file of each run of `accurate`. It SHALL exist, belong to the user of the worker, and give no right to the group or to other users. The worker SHALL NOT create it. `STRATA_MUTOOL` SHALL hold the `mutool` of `accurate`. The sandbox SHALL mount it at `/usr/bin/mutool`. `STRATA_PDFIUM` SHALL hold `libpdfium.so` for `fast`. `STRATA_JRE` SHALL hold the JRE for `robust`. `STRATA_PDFBOX` SHALL hold the PDFBox jar and the class of Strata for `robust`.

#### Scenario: The folders in the sandbox

- **GIVEN** a worker with `STRATA_PDF_PARSERS` set to `accurate,fast,robust` and each folder set
- **WHEN** it extracts one PDF with each value
- **THEN** each revision is `Ready`

#### Scenario: The pinned mutool in the sandbox

- **GIVEN** a worker with `STRATA_PDF_PARSERS` set to `accurate` and `STRATA_MUTOOL` set to the pinned build
- **WHEN** it extracts one PDF with `accurate`
- **THEN** the sandbox runs the pinned build, mounted at `/usr/bin/mutool`, and the revision is `Ready`
