---
# MADR 4.0.0, minimal template with front matter (github.com/adr/madr, MIT OR CC0-1.0).
status: "accepted"
date: 2026-12-18
decision-makers: sravioli
tech-design: docs/tech-design/0078-document-revisions-model.md
---

# Lean writes the cases of a differential test, and CI checks them

## Context and Problem Statement

SQL writes the rules of a document with several revisions, in `END_JOB`. Lean cannot see SQL (0009), so the SQL stays "tested". Design 0078 proves the rules on a Lean model, and a differential test runs the cases of the model against PostgreSQL. The cases must come from the model, and the L1 job must not need Lean. The design of #78 is the source of the decision.

## Considered Options

* Lean writes a case file in the repository, and CI checks that the file is the output of the model
* A person writes the cases by hand, from the model
* A Rust copy of the model, with random tests
* The L1 test runs the Lean model for each case

## Decision Outcome

Chosen option: "Lean writes a case file in the repository, and CI checks that the file is the output of the model". It is chosen because the cases come from the one model that the theorems are about. Also, the L1 job does not need the Lean toolchain. Each later design on route 2 of 0009 uses the same pattern.

### Consequences

* Good, because a change to the model that the case file does not show fails CI.
* Good, because the L1 job and the verification job stay separate.
* Bad, because a change to the model needs a new case file in the same pull request.
* Bad, because the cases cover only the bound of the design, not each sequence of actions.

## Changelog

* 2026-12-18: Created (#78, [diff](https://github.com/sravioli/strata/pull/179/files#diff-190e651448f7be19828e115232937239b4018c6e5bde9ed4ecfb567de3dcb9ba)). See `docs/agents/decision-workflow.md`.
