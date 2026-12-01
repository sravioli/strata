Issue: #174

# Proposal

## Why

Requirement 1 of design 0065 says that the demo site covers each feature that the API has now. The API has gained DOCX, PPTX, XLSX and CSV (design 0102), the field `pdf_parser` (design 0161), and the failure classes of 0007 and 0161. The site still uploads PDF only, sends no `pdf_parser`, shows a failed revision as its raw class, and does not use the status route of one revision (design 0047).

## What Changes

- `/upload` accepts PDF, DOCX, PPTX, XLSX and CSV. The start body and the PUT use the content type of the file: the type that the browser gives, or else the type of its extension.
- `/upload` shows a selector for `pdf_parser` (`accurate`, `fast`, `robust`) when the file is a PDF, and sends the value only for a PDF. The default is `accurate`.
- `/documents` shows the class of a failed revision in plain words, with the class name, and links each row to its revision.
- A new page `/revision` reads `GET /v1/documents/{document_id}/revisions/{revision}`, shows each field of the status, and reads it again after its `Retry-After` until it is final.
- The Playwright flow uploads a CSV file and a PDF with `robust`, and opens the revision page.

Not in this change:

- A list route of the API (#140). The site still lists the uploads of the browser.
- Keycloak in CI (#141). The browser test stays local.

## Capabilities

### Modified Capabilities

- `demo-frontend`: the pages, the formats, the parser selector, the failure classes in plain words, and the revision page.

## Impact

- `web/src/api.ts`, `web/src/pages/upload.astro`, `web/src/pages/documents.astro`, `web/src/layouts/Base.astro`, `web/src/pages/revision.astro` (new), a new module `web/src/formats.ts`, and `web/tests/flow.spec.ts`.
- No change to the API, the worker or the database.
