## ADDED Requirements

### Requirement: The site forgets uploads that the API does not know

The page `/documents` SHALL show `not found` for each upload that the batch status omits. It SHALL then show a button that removes those uploads from `localStorage`. The site SHALL not remove an upload without the button, because a replica can omit a new revision for some seconds (0047).

#### Scenario: An upload that the API does not know

- **GIVEN** a signed-in person whose `localStorage` holds a revision that does not exist
- **WHEN** the person opens `/documents`
- **THEN** the row of the revision shows `not found`
- **WHEN** the person clicks the button that forgets it
- **THEN** the row goes away, and `localStorage` no longer holds the revision
