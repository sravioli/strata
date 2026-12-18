# Spec Delta

## MODIFIED Requirements

### Requirement: The run of robust

A run of `robust` SHALL have `pids.max` 16. Its environment SHALL hold only `LD_LIBRARY_PATH=/jre/lib:/jre/lib/server`. No variable of the worker SHALL pass to the process. The JVM SHALL start with the flags `-Xmx640m -Xss1m -XX:+UseSerialGC -XX:CICompilerCount=2 -XX:ReservedCodeCacheSize=64m -XX:-UsePerfData -Xlog:disable -Xlog:all=off`. When the heap of the JVM is full, the run SHALL exit with the code 15 of `strata-extract`, and the result SHALL be `ExtractionMemory`. A run of `accurate` or `fast` SHALL keep `pids.max` 2 and an empty environment.

#### Scenario: TC-161-11 The process limit and the variable of robust

- **GIVEN** an upload with `pdf_parser` set to `robust`
- **WHEN** the worker extracts it
- **THEN** the run has `pids.max` 16 and only the variable `LD_LIBRARY_PATH`, and the text holds no warning of the JVM
- **AND** a run with `accurate` or `fast` keeps `pids.max` 2 and an empty environment

#### Scenario: The heap of the JVM is full

- **GIVEN** a PDF whose text fills the heap of 640 MB of the JVM, below the memory limit of 1 GB
- **WHEN** the worker extracts it with `robust`
- **THEN** the result is `ExtractionMemory`, not `ExtractionCrash`, and the job does not retry
