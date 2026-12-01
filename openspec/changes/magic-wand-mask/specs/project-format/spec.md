## ADDED Requirements

### Requirement: A wand mask raises the file by content
A project with a wand mask SHALL be written with the next free project file version; a project without one SHALL be
written byte for byte as before; the OTIO export SHALL carry it only in the `kt` metadata like every mask.
Why: the R.70 rules.

#### Scenario: Round trip of a wand
- **WHEN** a project with a wand of three seeds, one keyed and one led by a formula, on an event and a wand on a track is saved and read back; then a wand without an add seed and one with two seeds of one id are validated
- **THEN** it round-trips byte-stable at the wand's version, a project with classic masks only keeps its version; the wand on the track is valid; the two bad lists are refused naming the cause
- **TEST** t3538 (`src/libs/kt-model/tests/masks.rs`)
