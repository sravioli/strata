# Spec Delta

## MODIFIED Requirements

### Requirement: The setup builds the pinned nsjail

`make setup` SHALL build nsjail 3.6 from source at the pinned commit `f78475530b46d0186111a9096b30725f816b55fe`, into `.tools/`. The build SHALL stop when the commit of the source is not the pin. `make setup` SHALL warn when `mutool` is missing. The `l1` job of CI SHALL use the same build.

#### Scenario: The pinned build

- **WHEN** `make setup` runs on a system with the build dependencies of nsjail
- **THEN** `.tools/` holds an nsjail binary built from the pinned commit

#### Scenario: A source that is not the pin

- **GIVEN** a source of nsjail at a commit that is not the pin
- **WHEN** the build script runs
- **THEN** it stops with an error, and it installs no binary

### Requirement: CI runs the L2 tests

The `l2` job of CI SHALL run on each pull request after the `l1` job. It SHALL have the same services, nsjail, delegated cgroup, `mutool`, JRE, PDFBox and PDFium as the `l1` job, and SHALL run `make l2`. The job that gates the pull request SHALL need the `l2` job.

#### Scenario: The l2 job runs after l1

- **WHEN** CI runs for a pull request
- **THEN** the `l2` job starts after the `l1` job passes, and runs `make l2`
- **AND** a failed `l2` job fails the gate of the pull request

## ADDED Requirements

### Requirement: The setup installs the pinned parsers

`make setup` SHALL install into `.tools/` the pinned Temurin JRE, the pinned PDFBox jar and the pinned PDFium library. It SHALL compile the class of Strata for PDFBox with the pinned Temurin JDK. The JDK SHALL serve only the build, and the sandbox SHALL NOT mount it. The install SHALL stop when the SHA-256 of a download is not its pin, and SHALL install nothing. The `l1` and `l2` jobs of CI SHALL use the same install.

#### Scenario: The pinned parsers

- **WHEN** `make setup` runs
- **THEN** `.tools/` holds the pinned JRE, the pinned PDFBox jar, the pinned PDFium library and the compiled class of Strata

#### Scenario: A download that is not the pin

- **GIVEN** a download of the JRE, the JDK, PDFBox or PDFium with a SHA-256 that is not its pin
- **WHEN** the install script runs
- **THEN** it stops with an error, and it installs nothing

### Requirement: The jobs that run a parser have a fixed runner

Each job of CI that runs a parser SHALL run on `ubuntu-26.04`, not on `ubuntu-latest`, so that the version of `mupdf-tools` changes only with a change of the workflow. No job SHALL install `poppler-utils`.

#### Scenario: The runner of the parsers

- **WHEN** a test reads `.github/workflows/ci.yml`
- **THEN** the `rust`, `l1` and `l2` jobs have `runs-on: ubuntu-26.04`

#### Scenario: No Poppler in CI

- **WHEN** a test reads `.github/workflows/ci.yml`
- **THEN** no step installs `poppler-utils`
