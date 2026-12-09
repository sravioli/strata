# Spec Delta

## ADDED Requirements

### Requirement: The setup builds the pinned mutool

`make setup` SHALL build `mutool` from the pinned MuPDF 1.28.7 source archive into `.tools/mupdf/bin/mutool`. The build SHALL stop when the SHA-256 of the archive is not its pin, and SHALL install nothing. `make setup` SHALL run the built binary and SHALL stop with an error that names the binary when it does not run. The build SHALL NOT use the libraries of the host except the tools of a C build. The `l1`, `l2` and `rust` jobs of CI SHALL use the same build.

#### Scenario: TC-193-01 A wrong archive hash stops the install

- **GIVEN** a source archive whose SHA-256 is not the pin
- **WHEN** the install script runs
- **THEN** it exits with status 1, and `.tools/mupdf/` does not change

#### Scenario: TC-193-02 The pinned mutool prints its version

- **GIVEN** the pinned source archive
- **WHEN** the install script runs
- **THEN** `.tools/mupdf/bin/mutool -v` prints version 1.28.7

#### Scenario: A mutool that does not run

- **GIVEN** a built `mutool` that cannot load a shared library
- **WHEN** `make setup` runs the binary
- **THEN** `make setup` stops with an error that names `.tools/mupdf/bin/mutool`

### Requirement: CI installs no MuPDF package

No job of CI SHALL install the apt package `mupdf-tools`. The parser jobs SHALL use the build of the pinned `mutool`, and the build SHALL be cached by its pin.

#### Scenario: TC-193-03 The parser jobs use the pinned mutool

- **WHEN** a test reads `.github/workflows/ci.yml`
- **THEN** no step installs `mupdf-tools`, and the cache key of `.tools/mupdf/` contains the MuPDF pin

## MODIFIED Requirements

### Requirement: The setup builds the pinned nsjail

`make setup` SHALL build nsjail 3.6 from source at the pinned commit `f78475530b46d0186111a9096b30725f816b55fe`, into `.tools/`. The build SHALL stop when the commit of the source is not the pin. The `l1` job of CI SHALL use the same build.

#### Scenario: The pinned build

- **WHEN** `make setup` runs on a system with the build dependencies of nsjail
- **THEN** `.tools/` holds an nsjail binary built from the pinned commit

#### Scenario: A source that is not the pin

- **GIVEN** a source of nsjail at a commit that is not the pin
- **WHEN** the build script runs
- **THEN** it stops with an error, and it installs no binary

### Requirement: The jobs that run a parser have a fixed runner

Each job of CI that runs a parser SHALL run on `ubuntu-26.04`, not on `ubuntu-latest`, so that the runner image, and with it the C toolchain of the `mutool` build, changes only with a change of the workflow. No job SHALL install `poppler-utils`.

#### Scenario: The runner of the parsers

- **WHEN** a test reads `.github/workflows/ci.yml`
- **THEN** the `rust`, `l1` and `l2` jobs have `runs-on: ubuntu-26.04`

#### Scenario: No Poppler in CI

- **WHEN** a test reads `.github/workflows/ci.yml`
- **THEN** no step installs `poppler-utils`
