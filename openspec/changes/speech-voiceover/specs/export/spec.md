## ADDED Requirements

### Requirement: An export never synthesizes a voice
An export SHALL read voice takes from the take store and SHALL NOT run the synthesizer; a voice event
in the export range with a sentence not yet spoken SHALL stop the export before it starts, naming the
sentences; two exports of a project with voice events SHALL be equal byte for byte in their audio.
"Bake voice to file" SHALL write exactly the event's source sound as a lossless file and add it to the
bin without replacing the event.
Why: invariant 11 — audio byte for byte, always; rule 16 — an impossible action names its obstacle.

#### Scenario: Drafts stop the export, takes render identically
- **WHEN** a project with a voice sentence still a draft is exported, then after the take lands exported twice, then the event is baked
- **THEN** the first export refuses naming the sentence and writes nothing; the two later audio streams are equal byte for byte; the baked file decodes to the event's source samples exactly
- **TEST** t4320 (`src/libs/kt-engine/tests/speech_export.rs`), t4334 (`src/libs/kt-engine/tests/speech_export.rs`)
