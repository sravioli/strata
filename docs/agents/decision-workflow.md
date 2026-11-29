# Decision workflow

Every change to what Strata does, or to how it is built, passes through a **tech design** that the owner decides on. Until the owner decides, everything is a **draft**: recommendations written in issues, the background in `docs/reference/`, and any tech design whose status is not `accepted`.

## Steps

1. **Issue.** Start from a GitHub issue (see `issue-tracker.md`). If none covers the work, create one under the map first. Done when you have its number.

2. **Tech design.** On a branch, write `docs/tech-design/NNNN-slug.md`, where `NNNN` is the issue number, from one of the two templates in that folder:
   - `0000-template-rfc.md` for behaviour: what Strata does. Domain logic, APIs, algorithms, anything with theorems.
   - `0000-template-system.md` for the system: how Strata is built and run. Storage, queues, sandboxing, deployment, capacity.

   Open a draft pull request titled `design: <issue title>` whose body says `Refs #<issue>`. Done when the pull request is open, every section is filled or marked N/A with a reason, and every question the issue asks is either answered or listed under Unresolved questions.

3. **Owner decides.** Hand the pull request to the owner and wait. The owner accepts, edits or rejects the design, and with it the test cases and theorem statements that need the owner (see `testing.md`). Done when the owner has said which, in the pull request or in the session.

4. **ADR.** In the same pull request, set the design's status, and record an accepted decision as `docs/adr/NNNN-slug.md` from `docs/adr/0000-template.md`, numbered in sequence. Add any terms it settles to `GLOSSARY.md`. Done when the owner has merged the pull request.

5. **Implement.** Create an OpenSpec change with `/openspec-propose`. Its `design.md` is one line pointing at the tech design; its specs carry the test cases as scenarios; its `tasks.md` is the plan. Work through it with `/openspec-apply-change` in a separate pull request, then archive the change. Done when that pull request is merged and the issue is closed.

The pull request that finishes an issue's work says `Closes #<issue>`. An issue that is only a decision has nothing to implement, so it skips step 5 and its design pull request closes it.

## Writing a tech design

A tech design is a snapshot of the decisions at one time. It is not a record of how the decisions came to be. These rules apply to each tech design and each ADR:

- Write each decision as a fact in the present tense: "The default is `accurate`." Do not write "The owner decided on 2026-11-29 that the default is `accurate`."
- Do not tell what the text said before, or what was true before: no "before, …", "now …" or "is new".
- The owner takes each decision, so the text does not name the owner as the source of a decision or a fact: no "the owner decided", "the owner chose" or "(owner, date)". Only the header `Decided by` and the column `Decided by` of the test cases record who decided and when.
- An alternative gets its reason only. Do not write who rejected it or when.
- A question for the owner stays under "Unresolved questions" until the owner answers it. Then the answer goes into the text as a fact, and the question goes away.

The last section of each file is `## Changelog`. It lists the creation of the file and each edit after the owner accepted it, oldest first, one list item for each edit (an ADR uses `*` in place of `-`):

```markdown
- YYYY-MM-DD: <a short, accurate phrase about the edit> (#<issue>, [diff](<link>)).
```

`#<issue>` is the issue of the edit, or the pull request when no issue exists. The link points to the change of this file in the pull request of the edit: `https://github.com/sravioli/strata/pull/<N>/files#diff-<hash>`. The hash is the SHA-256 of the path of the file in the repo, from `printf '%s' <path> | sha256sum`. Link to the pull request, not to a commit, because the pull request holds the whole edit, and the link works before the merge. The first entry is `Created`, with the link to the pull request that added the file. The edits to a draft before the owner accepts it get no entry.

## Changes to an accepted design

A later decision can change an accepted design. Then the pull request of that decision edits the text of the design and of its ADR in place. Each file stays a snapshot (see "Writing a tech design"). It adds no note at the changed place. It adds one line to the `## Changelog` of each file that it edits. The owner decides the change when they merge the pull request. A test case row follows `testing.md` after its spec scenario exists.

The ADR numbers and the tech design numbers are different. Cite an ADR with its subject, for example "ADR 0004 (job queue)". `docs/adr/README.md` lists each ADR with its tech design and its issue.

## Writing

Write every tech design, ADR and OpenSpec artifact with the `asd-ste100` skill. The aim is simple, clear text that keeps every detail.

## Research and prototype issues

Issues labelled `wayfinder:research` or `wayfinder:prototype` answer a question for a later tech design, so they skip steps 2 to 5. Post the findings as a comment on the issue and link the branch. The branch stays unmerged; code from it reaches `main` only through a tech design.

## Repo chores

Repo chores need no tech design: the setup of agent skills, and CI configuration. They still arrive through a pull request that the owner merges.

## The owner and Lean

Agents write the Lean. The owner reads the plain-English statement of each theorem in the design's Proof obligations table and approves that; CI checks the proof. A theorem whose statement the owner has not approved is a draft.

## Landing work

`main` is protected: every change arrives through a pull request, and the owner merges. Commit messages follow Conventional Commits (`cog.toml`).
