# Tasks

Each group ends with `npm run check` and `npm run build` in `web/` green (the `web` job of CI). Use the `frontend-ui-engineering` and `ponytail` skills.

## 1. Formats and content types

- [x] 1.1 Add `web/src/formats.ts`: the accepted extensions and their content types, the content type of a file (the type of the browser, or else of its extension), a test for a PDF, the values of `pdf_parser`, and the plain text of each failure class of 0007 and 0161. Verify: `npm run check` passes.
- [x] 1.2 `put` in `web/src/api.ts` takes the content type. Verify: `npm run check` passes.

## 2. Upload

- [x] 2.1 `/upload` accepts the five formats in both forms, shows the selector for `pdf_parser` for a PDF only, sends the content type of the file, and sends `pdf_parser` for a PDF only. Verify: the scenario "The selector for a PDF only" passes in the Playwright flow.

## 3. Documents and the revision page

- [x] 3.1 `/documents` shows the plain text and the name of a failure class, and links each row to `/revision?document_id=…&revision=…`. Verify: `npm run check` passes.
- [x] 3.2 Add `/revision`, and add it to the navigation only as a link from `/documents`. It reads the single-revision route, shows each field, and polls after `Retry-After` until the status is final. Verify: the scenario "A status that is not final" passes in the Playwright flow.

## 4. Browser test

- [x] 4.1 Extend `web/tests/flow.spec.ts` with the scenario "The new features in the browser" and the selector check. Run it locally with `make dev` and `make web`. Verify: the Playwright flow passes.
- [x] 4.2 Run `make` and the web checks of CI. Verify: each passes.

## Workflow follow-up

- Open the pull request with `Closes #174`, and add it to the project.
- After the merge, archive the change with `openspec-archive-change`.
