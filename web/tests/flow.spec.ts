// TC-65-07: from sign-in to search in the browser, for two tenants (spec demo-frontend).
// Run make dev and make web first, then `npm run test:e2e` in web/.
import { expect, test, type Page } from "@playwright/test";

const FIXTURE = new URL("../../crates/strata-tests/fixtures/two-pages.pdf", import.meta.url).pathname;
/** A word of page 2 of the fixture. */
const WORD = "bravo";

/** The sign-in through the login page of Keycloak, with the passwords of dev/README.md. */
async function signIn(page: Page, user: string, password: string) {
  await page.goto("/");
  await page.getByRole("button", { name: "Sign in with Keycloak" }).click();
  await page.locator("#username").fill(user);
  await page.locator("#password").fill(password);
  await page.locator("#kc-login").click();
  await expect(page.getByRole("status")).toContainText("Signed in. Tenant: ");
}

async function search(page: Page, word = WORD) {
  await page.goto("/search");
  await page.getByLabel("Words").fill(word);
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByRole("status")).toHaveText(/hits?\.$/);
  return page.locator("#hits li").allTextContents();
}

test("TC-65-07 from sign-in to search in the browser", async ({ browser }) => {
  const acme = await (await browser.newContext()).newPage();
  await signIn(acme, "alice@acme", "alice-acme-dev");

  await acme.goto("/upload");
  await acme.locator("#new input[type=file]").setInputFiles(FIXTURE);
  await acme.getByRole("button", { name: "Upload", exact: true }).click();
  const uploaded = acme.getByRole("status");
  await expect(uploaded).toContainText("Uploaded two-pages.pdf");
  const document_id = (await uploaded.textContent())!.match(/document ([0-9a-f-]{36})/)![1];

  await acme.goto("/documents");
  const row = acme.locator("tr", { hasText: document_id });
  await expect(row.locator("td[data-state]")).toHaveAttribute("data-state", /^(ready|failed|superseded)$/, {
    timeout: 60_000,
  });
  await expect(row.locator("td[data-state]")).toHaveAttribute("data-state", "ready");
  expect((await search(acme)).some((h) => h.includes(document_id))).toBe(true);
  // The hit of the document shows the searched word in bold, in its snippet.
  const hit = acme.locator("#hits li", { hasText: document_id });
  await expect(hit.locator("blockquote strong").first()).toHaveText(WORD);

  const globex = await (await browser.newContext()).newPage();
  await signIn(globex, "alice@globex", "alice-globex-dev");
  expect(await search(globex)).toEqual([]);
});

/** A file of the test in memory. The tsconfig of the site has no Node types, and Playwright runs on Node. */
const bytes = (text: string) => (globalThis as any).Buffer.from(text);

/** The document of the last upload, from the result of /upload. */
async function uploaded(page: Page, name: string): Promise<string> {
  const status = page.getByRole("status");
  await expect(status).toContainText(`Uploaded ${name}`);
  return (await status.textContent())!.match(/document ([0-9a-f-]{36})/)![1];
}

/** The revision page of `document_id`, from its link on /documents, until the state is final. */
async function revisionState(page: Page, document_id: string) {
  await page.goto("/documents");
  await page.locator("tr", { hasText: document_id }).getByRole("link").click();
  await expect(page).toHaveURL(/\/revision\?document_id=/);
  const state = page.locator("dd[data-state]");
  await expect(state).toHaveAttribute("data-state", /^(ready|failed|superseded)$/, { timeout: 60_000 });
  return state.getAttribute("data-state");
}

test("the formats, pdf_parser and the revision page in the browser", async ({ browser }) => {
  const page = await (await browser.newContext()).newPage();
  await signIn(page, "alice@acme", "alice-acme-dev");
  await page.goto("/upload");
  const file = page.locator("#new input[type=file]");
  const parser = page.locator("#new .parser");

  // The selector for a PDF only.
  await file.setInputFiles(FIXTURE);
  await expect(parser).toBeVisible();
  const docx = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
  await file.setInputFiles({ name: "a.docx", mimeType: docx, buffer: bytes("PK") });
  await expect(parser).toBeHidden();

  // A PDF with robust: the start body holds the value.
  await file.setInputFiles(FIXTURE);
  await page.getByLabel("PDF parser").first().selectOption("robust");
  const start = page.waitForRequest((r) => r.method() === "POST" && r.url().endsWith("/v1/documents"));
  await page.getByRole("button", { name: "Upload", exact: true }).click();
  expect((await start).postDataJSON().pdf_parser).toBe("robust");
  const pdf = await uploaded(page, "two-pages.pdf");

  // A CSV file with no type from the browser: the content type comes from its extension.
  const word = `csv${Date.now().toString(36)}`;
  await file.setInputFiles({ name: "data.csv", mimeType: "", buffer: bytes(`name,value\nx,${word}\n`) });
  await expect(parser).toBeHidden();
  const csvStart = page.waitForRequest((r) => r.method() === "POST" && r.url().endsWith("/v1/documents"));
  await page.getByRole("button", { name: "Upload", exact: true }).click();
  const body = (await csvStart).postDataJSON();
  expect(body.content_type).toBe("text/csv");
  expect(body.pdf_parser).toBeUndefined();
  const csv = await uploaded(page, "data.csv");

  expect(await revisionState(page, pdf)).toBe("ready");
  expect(await revisionState(page, csv)).toBe("ready");
  const hits = await search(page, word);
  expect(hits.some((h) => h.includes(csv) && h.includes("section 1"))).toBe(true);
});

test("an upload that the API does not know", async ({ browser }) => {
  const page = await (await browser.newContext()).newPage();
  await signIn(page, "alice@acme", "alice-acme-dev");
  // The key of alice@acme: the issuer, the tenant and the fixed id of dev/keycloak/strata-realm.json.
  const key = "strata-uploads:http://localhost:8180/realms/strata:acme:6a0c1e4e-0000-4000-8000-00000000a1ce";
  const gone = { document_id: "00000000-0000-4000-8000-00000000dead", revision: 1, file_name: "gone.pdf" };
  await page.evaluate(([k, u]) => localStorage.setItem(k, JSON.stringify([u])), [key, gone] as const);

  await page.goto("/documents");
  await expect(page.locator("tr", { hasText: gone.document_id }).locator("td[data-state]")).toHaveAttribute(
    "data-state",
    "not_found",
  );
  await page.getByRole("button", { name: "Forget them in this browser" }).click();
  await expect(page.locator("tr", { hasText: gone.document_id })).toHaveCount(0);
  expect(await page.evaluate((k) => localStorage.getItem(k), key)).toBe("[]");
});
