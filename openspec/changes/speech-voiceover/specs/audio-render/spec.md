## ADDED Requirements

### Requirement: A re-spoken voice is heard at once
A change of a voice event's take SHALL change the scene key of every burst the event sounds in, the
content hash of every composition holding it and the key of every cached render covering it, so that
no kept final mix, reel preview or cached render replays the old voice; bursts the event does not reach
SHALL keep their kept mix.
Why: invariant 2 — the kept final mix is keyed by the fingerprints heard; the voice's digest is in the
fingerprint (design D2, D12).

#### Scenario: The kept mix after a re-speak
- **WHEN** a range with a voice event is played until its mix is kept, the second sentence is re-spoken with the same length, and the range is played again
- **THEN** the bursts of the second sentence are rendered anew and carry the new take; the bursts before it are handed out from the kept mix; the composition holding the event has a new content hash
- **TEST** t4319 (`src/libs/kt-engine/tests/speech_mix.rs`)
