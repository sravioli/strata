Issue: #48

## Why

Tech design 0007 puts each parse in a sandbox with hard limits, and gives a class to each failure. The L1 tests of 0007 reach some limits with known files, but no test shows that each limit stops a hostile file. Tech design 0048 (ADR 0010) adds a corpus of generated hostile files and a check that runs each file in the real sandbox. The owner accepted 0048 on 2026-11-21. The check waited for `strata-extract`, which exists now.

## What Changes

- A manifest in git, `crates/strata-tests/corpus/manifest.json`. Each entry has a name, a format, a recipe, a declared type, the expected result and the limit or check that must stop it.
- A generator, `scripts/hostile-corpus.py`, in Python 3 with the standard library only. It builds each file from its recipe into `target/hostile-corpus/`, with the same bytes on each run. Its L0 tests go in `scripts/tests/`.
- A check, the test target `corpus` of `strata-tests` with `required-features = ["corpus"]`. For each entry, and for each PDF parser on a PDF entry, it runs `strata-extract` in the sandbox through `Sandbox::run` and `extraction::outcome`, the code that the worker calls. It compares the class with the expected result.
- The DOCX and PPTX reader gives `MalformedFile` to an XML part with a DTD. Today the reader ignores a DTD, and gives `MalformedFile` only when the text refers to an entity of the DTD.
- A full heap of the JVM of `robust` gets `ExtractionMemory`, not `ExtractionCrash`, with the new exit code 15 of `strata-extract`. The corpus found this case. This change amends 0161 in place for it.
- `make corpus` runs the generator, then the check. A new CI job `corpus` runs `make corpus` when the new path filter `extract` matches. `ci-ok` needs the job.
- `docs/agents/testing.md` gets the command of the corpus.

The check is in `strata-tests`, not in `strata-extract` as 0048 says. The sandbox and the map from a run to its class are in the crate `strata`, and `strata` depends on `strata-extract`. A test target of `strata-extract` cannot call that code without a cycle of dependencies. The L1 tests of the sandbox are in `strata-tests` for the same reason. This change amends 0048 in place for this point, with a changelog line.

Design 0102 (accepted 2026-12-01, after 0048) changed two expected results of 0048. This change follows 0102 and the main spec `document-formats`, and amends the test cases of 0048 for them:

- TC-48-04: an entry that expands beyond its declared size gives `MalformedFile` (requirement "False sizes in an archive"). Thus the DOCX and the PPTX with false sizes get `MalformedFile`, not `ArchiveTooLarge`. The XLSX gets `MalformedFile` or `ExtractionMemory`.
- TC-48-06: an Office part that is encrypted in the ZIP gives `EncryptedFile` (requirement "An Office file with a password", TC-102-07). Thus the DOCX with the encryption flag gets `EncryptedFile`, not `MalformedFile`.

The L1 command of 0048 needs no change. `make l1` already gives `--features strata/testing,strata-tests/l1`, not `--all-features`, so it does not enable `corpus`.

## Capabilities

### New Capabilities

- `hostile-input-corpus`: the manifest, the generator and the check of the hostile files, and when CI runs the check.

### Modified Capabilities

- `document-formats`: the DOCX and PPTX reader gives `MalformedFile` to an XML part with a DTD.
- `extraction-sandbox`: a full heap of the JVM of `robust` gives `ExtractionMemory`.

## Impact

- Code: `crates/strata-extract/src/xml.rs` (the DTD), `crates/strata-tests` (the feature `corpus`, the test target and the manifest), `scripts/hostile-corpus.py` and its tests.
- Build and CI: the target `corpus` of the `Makefile`, the filter `extract` and the job `corpus` in `.github/workflows/ci.yml`, and the `needs` list of `ci-ok`. The job needs the parsers, nsjail and a delegated cgroup, as the job `l1` does.
- Docs: `docs/agents/testing.md`, and an amendment of `docs/tech-design/0048-hostile-input-corpus.md`.
- No change to the API, the schema or production.
