# Spec Delta

## MODIFIED Requirements

### Requirement: Import of an old-version project — its own door; "Open" rejects it with the address
The "File" menu SHALL have the item "Import older Kinetren project…" (the industry name —
"Import project", as in Premiere/Resolve), which reads an envelope file of the PREVIOUS version,
applying repairs of the old forms, and opens it as an UNNAMED document of the current form
(R.70: of its own `.ktren` format) with the "has edits" flag raised and a hint to save it as
`<name>.ktren` next to the source (the next record goes in the new form; the source
is not touched). An ordinary "Open" SHALL reject such a file with the file's version and with the name of the
import item in the error text (rule 19: the dialog says where to change the decision), rather than
"metadata.kt is unreadable". The item SHALL be in the verb registry and reachable from the menu and from the
open-error window.
Why: the owner's decision (R.67): "make an item in the File menu for importing old versions, and
fix it precisely in the import so that the reader can read it normally". R.70: the old path
no longer suits the document — it points to the exchange file, while the project is written in its own
format under its own name.

#### Scenario: An old file through import, "Open" names the door
- **WHEN** a v5 file with `targets: null` on the morphers (the form `untitled2_v26.09.26.otio`) is opened via "Open"; then via "Import older Kinetren project…"
- **THEN** "Open" rejects it with a text containing the file's version (5) and the name of the import item; the import opens the project: morphers with `null` act on "everything below", the number of events and morphers equals the file's, the document has no path and carries the `<name>.ktren` hint, the title bears the asterisk, saving writes its own format, and the next "Open" already reads the file itself
- **PATH** File → Open → old file → error window: "version 5; use File → Import older Kinetren project…" → File → Import older… → the same file → timeline with events and morphers, title "untitled *"
- **TEST** t783 (`src/apps/kt-app/src/reach_tests.rs`), t783b (`src/libs/kt-otio/tests/convert.rs`), live scenario `src/scripts/live/import_old.py`
