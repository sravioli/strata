# demo-frontend Specification

## Purpose

A local web frontend for demonstrations, as a real browser client of the API. A person signs in with Keycloak, uploads a PDF, reads its status and searches (tech design 0065, ADR 0013).

## Requirements

### Requirement: The site has one page for each feature

The site SHALL be static, and SHALL have the pages `/` (sign-in and sign-out, with the tenant and the `sub` of the token), `/upload`, `/documents`, `/revision` and `/search`. It SHALL load no script from another origin. It SHALL send no telemetry and no `traceparent`.

#### Scenario: The site builds

- **WHEN** CI runs the check and the build of the site
- **THEN** both pass, and the output has the five pages

### Requirement: The site signs in with the code flow and PKCE

The site SHALL sign in through the realm `strata` of the local Keycloak, as the public client `strata-web`, with the authorization code flow and PKCE `S256`. It SHALL keep the token in memory and in `sessionStorage`, and SHALL renew it before it ends. It SHALL send the access token only in the `Authorization` header of its calls to the API, and SHALL send no cookie to the API.

#### Scenario: TC-65-06 The realm file

- **GIVEN** `dev/keycloak/strata-realm.json`
- **WHEN** the test reads it
- **THEN** the client `strata-web` is public, has only the standard flow, requires PKCE `S256`, and has only redirect URIs and web origins on `http://localhost:4321`
- **AND** each user has a fixed `id` and a `tenant` attribute
- **AND** the access token lifetime is not more than 300 seconds

### Requirement: The site shows the answers of the API as they are

The site SHALL call the API at `http://127.0.0.1:8080`. For an error, it SHALL show the status code and the error body of the API. It SHALL not retry a call, except a status read after its `Retry-After`.

#### Scenario: An error of the API

- **GIVEN** a signed-in person on `/search`
- **WHEN** the API answers a search with a status code of an error
- **THEN** the page shows that status code and the error body

### Requirement: The site remembers its uploads for each person

The page `/upload` SHALL do the start, the PUT to the signed URL, and the finish of an upload. The start body and the PUT SHALL have the same content type: the type that the browser gives for the file, or else the type of its extension. It SHALL also start a new revision of a document that the site knows. The site SHALL keep each `(document_id, revision)` that it uploaded in `localStorage`, under one key for each issuer, tenant and `sub`. The page `/documents` SHALL read their status with the batch status, and SHALL read a status that is not final again after its `Retry-After`.

#### Scenario: Two people in one browser

- **GIVEN** `alice@acme` uploaded a document in a browser, and signed out
- **WHEN** `alice@globex` signs in in the same browser and opens `/documents`
- **THEN** the page does not list the document of `alice@acme`

#### Scenario: A CSV file

- **GIVEN** a signed-in person on `/upload`
- **WHEN** the person uploads `data.csv`, which the browser gives no type
- **THEN** the start body and the PUT have the content type `text/csv`

### Requirement: The browser flow works end to end

A browser test SHALL drive the site through the sign-in, an upload, the status and a search, for two tenants. It SHALL also upload a CSV file and a PDF with `robust`, and open the revision page of an upload.

#### Scenario: TC-65-07 From sign-in to search in the browser

- **PENDING** It runs locally with Playwright. CI cannot start Keycloak yet (#141).
- **GIVEN** `make dev` and `make web`, run locally
- **WHEN** `alice@acme` signs in, uploads `two-pages.pdf`, waits on `/documents` until its status is final, and searches for a word of it
- **THEN** the status is `ready`, and the search has a hit of the document
- **WHEN** `alice@globex` signs in in a new browser context and searches for the same word
- **THEN** the search has no hit

#### Scenario: The new features in the browser

- **GIVEN** `make dev` and `make web`, run locally
- **WHEN** `alice@acme` uploads a CSV file with a known word, and `two-pages.pdf` with `robust`
- **THEN** the revision page of each upload shows `ready`, the search finds the word of the CSV file in `section 1`, and the PDF holds `robust`

### Requirement: The search page shows each hit with its snippet

The page `/search` SHALL show one row for each hit of the response, in the order of the response, with the location and the snippet of the hit. It SHALL put the text of each segment in the page as text, never as HTML. It SHALL show a segment with `match` in bold.

#### Scenario: A hit with a matched word

- **GIVEN** a signed-in person on `/search`, and a document of the tenant with the word `bravo` on one page
- **WHEN** the person searches for `bravo`
- **THEN** the page shows one row for that page
- **AND** the row shows the words around `bravo`, with `bravo` in bold

#### Scenario: A snippet that holds markup

- **GIVEN** a hit whose segments hold the text `if x < y && a > b`
- **WHEN** the page shows the hit
- **THEN** the page shows the characters of the text, and it adds no element for them

### Requirement: The upload form accepts each format of the API

The file input of `/upload` SHALL accept PDF, DOCX, PPTX, XLSX and CSV. The page SHALL show a selector for `pdf_parser`, with the values `accurate`, `fast` and `robust` and the default `accurate`, when the file is a PDF. The page SHALL send `pdf_parser` only for a PDF. A `400` of the API for a value that the deployment does not enable SHALL show as the other errors of the API.

#### Scenario: The selector for a PDF only

- **GIVEN** a signed-in person on `/upload`
- **WHEN** the person selects a PDF file, and then a DOCX file
- **THEN** the selector shows for the PDF file and hides for the DOCX file

### Requirement: The site shows a failure class in plain words

For a failed revision, `/documents` and `/revision` SHALL show a short text for its class, and the name of the class. Each class of 0007 and 0161 SHALL have a text. A class that the site does not know SHALL show its name only.

#### Scenario: A file that is not supported

- **GIVEN** a revision that is `failed` with `UnsupportedFormat`
- **WHEN** the person opens `/documents`
- **THEN** the row shows that Strata cannot read this format, with the class name `UnsupportedFormat`

### Requirement: The revision page reads the status of one revision

The page `/revision` SHALL take `document_id` and `revision` from its query string. It SHALL read `GET /v1/documents/{document_id}/revisions/{revision}`, and SHALL show the state, the time of the last change, the class of a failed revision and the mark `no_text` of a ready revision. It SHALL read a status that is not final again after its `Retry-After`. Each row of `/documents` SHALL link to the revision page of its upload.

#### Scenario: A status that is not final

- **GIVEN** a revision that is `processing`
- **WHEN** the person opens its revision page
- **THEN** the page shows `processing`, reads the status again after its `Retry-After`, and shows `ready` when the revision is ready

### Requirement: The site forgets uploads that the API does not know

The page `/documents` SHALL show `not found` for each upload that the batch status omits. It SHALL then show a button that removes those uploads from `localStorage`. The site SHALL not remove an upload without the button, because a replica can omit a new revision for some seconds (0047).

#### Scenario: An upload that the API does not know

- **GIVEN** a signed-in person whose `localStorage` holds a revision that does not exist
- **WHEN** the person opens `/documents`
- **THEN** the row of the revision shows `not found`
- **WHEN** the person clicks the button that forgets it
- **THEN** the row goes away, and `localStorage` no longer holds the revision
