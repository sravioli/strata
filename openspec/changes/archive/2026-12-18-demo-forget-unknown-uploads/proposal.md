Tech design: [docs/tech-design/0065-demo-frontend.md](../../../docs/tech-design/0065-demo-frontend.md). The site keeps its uploads in `localStorage`.
Issue: #181

# Proposal

## Why

The site keeps each upload in `localStorage`. After `make clean` (#180), or after any reset of the local database, the list still holds revisions that no longer exist. The batch status omits them (0047), so `/documents` shows `…` for them and never shows a status.

## What Changes

- `/documents` shows `not found` for each revision that the batch status omits.
- A button on `/documents` removes those uploads from `localStorage`. The site does not remove them without the button: a replica can omit a new revision for some seconds (0047).
- The Playwright flow adds an upload that the API does not know, and forgets it.

## Capabilities

### Modified Capabilities

- `demo-frontend`: uploads that the API does not know.

## Impact

- `web/src/api.ts`, `web/src/pages/documents.astro` and `web/tests/flow.spec.ts`.
- No change to the API, the worker or the database.
