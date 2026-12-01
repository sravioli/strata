## RENAMED Requirements

- FROM: `### Requirement: A text part holds one page`
- TO: `### Requirement: A text part holds one location`

## MODIFIED Requirements

### Requirement: A text part holds one location

`text_parts` SHALL be a tenant-owned table with the primary key `(tenant_id, document_id, revision, part)` and a foreign key to the revision. `part` SHALL count from 1 in the order of the text. `location_kind` SHALL be `page`, `section`, `sheet` or `slide`, and `location_number` SHALL be its number from 1. The worker SHALL write the kind of the block of each part. `part_text` SHALL hold at most 64 KB.

#### Scenario: A value out of range

- **WHEN** a transaction writes a `part` of 0, a `location_kind` that is not in the list, a `location_number` of 0 or a `part_text` above 64 KB
- **THEN** PostgreSQL rejects the write

#### Scenario: The kind section

- **WHEN** a transaction writes a part with the `location_kind` `section`
- **THEN** PostgreSQL accepts the write
