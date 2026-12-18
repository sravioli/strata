# Spec Delta

## MODIFIED Requirements

### Requirement: Malformed Office files

XML that the reader cannot parse, a missing main part, and an archive that the reader cannot read SHALL give `MalformedFile`. The DOCX and PPTX reader SHALL give `MalformedFile` to an XML part with a document type declaration (DTD), before it reads an entity of the DTD. Office parts do not need a DTD. This class SHALL NOT retry.

#### Scenario: Broken XML in a DOCX file

- **GIVEN** a DOCX file whose `word/document.xml` is not well-formed XML
- **WHEN** the worker extracts it
- **THEN** the revision is `Failed` with `MalformedFile`, and the job is `Done`

#### Scenario: A DTD in a PPTX file

- **GIVEN** a PPTX file whose slide part has a DTD, and no reference to an entity of the DTD
- **WHEN** the extraction process reads it
- **THEN** the class is `MalformedFile`
