# Tasks

Each group ends with `npm run check` and `npm run build` in `web/` green (the `web` job of CI).

## 1. Documents

- [x] 1.1 `forget` in `web/src/api.ts` removes a set of uploads of the person from `localStorage`. Verify: `npm run check` passes.
- [x] 1.2 `/documents` shows `not found` for each upload that the batch status omits, and a button that forgets them. Verify: the scenario "An upload that the API does not know" passes in the Playwright flow.

## 2. Browser test

- [x] 2.1 Extend `web/tests/flow.spec.ts` with the scenario. Run it locally with `make dev` and `make web`. Verify: the Playwright flow passes.
- [x] 2.2 Run `make` and the web checks of CI. Verify: each passes.

## Workflow follow-up

- Open the pull request with `Closes #181`, and add it to the project.
- After the merge, archive the change with `openspec-archive-change`.
