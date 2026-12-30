# Spec Delta

## ADDED Requirements

### Requirement: A curve row is written as its points, in one field
A curve row of a plugin slot SHALL be written as one field of the row's name whose value is the points in
order, `x` and `y` a pair, on one line; a curve at its default points SHALL NOT be written. The version of
the file SHALL NOT move for a curve: a build that does not know the field keeps it and writes it back
unchanged, as it does for a row of a newer build. A slot without a curve SHALL be written as it was before
this requirement, byte for byte.
Why: the project's format moves by content (the envelope's rule); a field a build keeps without reading is
not content it loses.

#### Scenario: The round trip and the older build
- **WHEN** a project with a curve of three points is written and read, and read again by a build without the curve type
- **THEN** the first read gives the three points; the second keeps the field and writes the same text; a project whose curves are at their defaults is written as before the change, and the slot's content hash of it is the same
- **TEST** t4915 (`src/libs/kt-model/tests/plugin_format.rs`)
