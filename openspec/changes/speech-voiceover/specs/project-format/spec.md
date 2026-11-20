## ADDED Requirements

### Requirement: Scripts raise the file by content and stay text
A project with a script SHALL be written with the next free project file version, one sentence and one
take word per line, with no sound inside the file; a project without scripts SHALL be written byte for
byte as before; an older build SHALL refuse it naming the version. The OTIO export SHALL carry scripts
only in the `kt` metadata and a voice event as a `kt.speech` generator reference.
Why: R.70 — the project file is git-readable text; an older build must not open voice events as silent
placeholders and drop the scripts on save.

#### Scenario: Version by content and the OTIO door
- **WHEN** projects without a script and with a spoken script are saved, read back, read by a build that knows one version less, and exported to OTIO and imported back
- **THEN** the first keeps its version and bytes; the second carries the new version, round-trips exactly with a line per sentence and per word, and is refused by the older reader naming its version; the OTIO round trip restores the scripts and the voice events
- **TEST** t4107 (`src/libs/kt-model/tests/project_file.rs`), t4125 (`src/libs/kt-otio/tests/speech.rs`)
