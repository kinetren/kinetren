## ADDED Requirements

### Requirement: Computed levels are stored apart from the person's levels
The project file SHALL keep the computed levels in the document's `levels` list (a reel's in its own `levels`), written only
when not empty, the switch `auto_level`, written only when on, and the program stage's person's part as `trim_db`, written only when
not zero; the version SHALL be raised by content when any of them is present. An older file holding loudness-match marks (`matched`) or a program stage's total
`gain_db` SHALL be refused by the plain Open naming "Import older Kinetren project…", and the import SHALL turn each mark into
a computed part (`gain_db − gain_before`) with the event's or track's gain back at `gain_before`, and the stage's total into
a trim (`gain_db − measured.gain_db`, or all of it when nothing was measured); a file with any mark SHALL be imported
with auto-level on and no job run; every heard level unchanged. The OTIO export
SHALL write the heard gain as the clip's and track's gain and both parts into `metadata["kt"]["levels"]`.
Why: the owner, kkt-26.12.09 K4 (corrections never baked); R.67: an old form is read by the import door, not by the reader;
a foreign editor must hear what we hear. program-loudness-levels D16.

#### Scenario: An older file comes in through the door with the same sound
- **WHEN** a format-15 file with two matched events, a matched track and a measured program stage is opened, then imported
- **THEN** Open refuses it naming the import item; the import gives every event and track the same resolved gain as before and the stage the same played gain, with the computed and the person's parts split as the requirement says; the saved file round-trips byte for byte
- **TEST** t4547 (`src/libs/kt-otio/tests/legacy_import.rs`)

#### Scenario: The OTIO export carries the heard gain
- **WHEN** a leveled and corrected project is exported to OTIO and read back
- **THEN** each clip's and track's gain in the `.otio` is the heard one; both parts come back from `metadata["kt"]`
- **TEST** t4547b (`src/libs/kt-otio/tests/convert.rs`)
