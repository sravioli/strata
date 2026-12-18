# Tasks

Each group ends with `make` and `make l1` green. Groups 3 and 4 also end with `make corpus` green. Use the `ponytail`, `rust-router`, `tdd` and `security-and-hardening` skills for the code of each group.

## 1. The amendment of 0048 and the DTD

- [x] 1.1 Amend `docs/tech-design/0048-hostile-input-corpus.md` in place, with one changelog line and the diff link of this pull request. The check is the test target `corpus` of `strata-tests`, not of `strata-extract`, and the reason is the cycle of dependencies. TC-48-04 and TC-48-06 get the classes of the spec of this change. Remove the point on the form of the L1 command from "Unresolved questions", because `make l1` already names its features. Add the matching changelog line to ADR 0010 only if its text changes. Verify: `make prose` passes, and the scenarios of `specs/hostile-input-corpus/spec.md` agree with the table of test cases of 0048.
- [x] 1.2 In `walk` of `crates/strata-extract/src/xml.rs`, give `MalformedFile` for `Event::DocType`, before the check of `Fallback`. Verify: an L0 test passes for the scenario "A DTD in a PPTX file", and an L0 test passes for a DOCX part with a DTD and no reference to an entity. The tests of `document-formats` still pass.

## 2. The manifest and the generator

- [x] 2.1 Write `crates/strata-tests/corpus/manifest.json`. Each entry has `name`, `format`, `recipe` (a recipe name and its parameters), `content_type`, `file_name`, `expect` (`"text"`, or a list of classes), `stops` (the limit or check of the category table of 0048) and `category` (one of the ten categories of 0048). Add one entry for each file of TC-48-02 to TC-48-10, with the expected result of the spec. Add one entry that permits `ExtractionTimeout` (TC-48-09) and one that permits `ExtractionMemory` (TC-48-04 or TC-48-09), so that TC-48-01 holds. Verify: task 2.3 and task 3.2 read it.
- [x] 2.2 Write `scripts/hostile-corpus.py`, with the Python 3 standard library only and no random input. It reads the manifest, builds each file from its recipe, and writes it to `target/hostile-corpus/<name>`. Write ZIP archives byte by byte with `zlib` and `struct`, because the recipes need false sizes and shared data that `zipfile` refuses to write. A recipe that the script does not know is an error. Verify: the script runs from the repo root and writes all files in less than 100 MB together.
- [x] 2.3 Write `scripts/tests/test_hostile_corpus.py`. It checks the cheap properties of each recipe, with no expansion of a bomb: the sizes in the central directory, the count of entries that share one offset, the encryption flag, the CFB stream `EncryptedPackage`, the `%PDF-` start of the PDF with a ZIP directory, the size of the CSV file, and the same bytes on two runs. Each entry of the manifest has a known category and no `ExtractionCrash` in `expect`. Verify: `make test-cases` passes, because it runs `scripts/tests`.

## 3. The check

- [x] 3.1 Add the feature `corpus` to `crates/strata-tests/Cargo.toml`, and the test target `corpus` with `required-features = ["corpus"]`. Verify: `cargo test -p strata-tests` and `make l1` do not build or run it.
- [ ] 3.2 Write `crates/strata-tests/tests/corpus.rs`. It reads the manifest and checks TC-48-01. For each entry, and for each parser on a PDF entry, it reads the file from `target/hostile-corpus/`, gives the CSV hint from `csv_hint`, runs `Sandbox::run` with the `LIMITS` of 0007, and maps the run with `extraction::outcome`. It starts at most `min(4, cores)` runs at the same time. It collects each result that the entry does not permit, or `ExtractionCrash`, and then fails once with one line for each: the entry, the parser and the class (TC-48-11). A missing file, a missing parser or a sandbox that does not start fails the check. Use the helpers of `tests/common` for the sandbox. Verify: `make corpus` passes. A copy of an entry with a wrong `expect` makes the check fail with the name of the entry, the parser and the class. Remove that copy after the test.
- [ ] 3.3 Add the target `corpus` to the `Makefile`, with the variables and the delegated cgroup of `l1`. It runs `scripts/hostile-corpus.py`, then `cargo test --locked -p strata-tests --features corpus --test corpus` in `scripts/in-cgroup.sh`. It does not need the services of compose. Verify: `make corpus` passes locally, and its run time goes into the pull request.

## 4. CI and docs

- [ ] 4.1 In `.github/workflows/ci.yml`, add the output and the filter `extract` to the job `changes`: `crates/strata-extract/**`, `Cargo.lock`, `crates/strata/src/sandbox.rs`, `crates/strata/src/extraction.rs`, `crates/strata-tests/tests/corpus.rs`, `crates/strata-tests/corpus/**`, `scripts/hostile-corpus.py`, `scripts/install-parsers.sh`, `scripts/install-mupdf.sh`, `scripts/install-nsjail.sh`, `java/**` and `.github/workflows/ci.yml`. Add the job `corpus`, with the setup of the job `l1` (parsers, `mutool`, nsjail, `scripts/ci-nsjail-userns.sh` and the delegated cgroup), `timeout-minutes: 15`, and the condition on `extract`. It runs on pull requests and on pushes to `main`. Add `corpus` to the `needs` list of `ci-ok`. Use the `ci-cd-and-automation` skill. Verify: `make lint` passes, and the job `corpus` passes on the pull request of this change in less than 15 minutes.
- [ ] 4.2 In `docs/agents/testing.md`, add the command `make corpus`, the feature `corpus` and when CI runs it. Correct the L1 command, which says `--all-features`, to the command of `make l1`. Verify: `make prose` passes.
- [ ] 4.3 Set the column "Automated test" of TC-48-01 to TC-48-11 in 0048 to the test of `corpus.rs` or `test_hostile_corpus.py` that checks it. Verify: `make test-cases` passes.

## Workflow follow-up

- Archive the change after the merge, with `openspec-archive-change`.
- Update the map #107 and the issue #48. Close #48 after the archive.
