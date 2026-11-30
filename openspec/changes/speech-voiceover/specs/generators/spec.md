## ADDED Requirements

### Requirement: The voice is a core audio-only kind with a real end
The `Speech` generator kind SHALL be a core kind (not a plugin: it reads take files), audio only, whose
material is the plan of its sentence range (takes joined with the script's gaps and pause marks) and
whose duration is that plan's length; it SHALL carry the digest of its plan so that every fingerprint
of the event changes when its voice changes; it SHALL NOT be created from the kind menu, SHALL NOT be a
morpher substitute source, and its trims SHALL stop at the plan's end.
Why: plugins may do no I/O; fingerprints are the event's Debug form (design D2).

#### Scenario: The source plays the plan sample-accurately
- **WHEN** a voice event of three sentences with known test takes is read burst by burst from a seek into the middle of the second sentence
- **THEN** every burst equals the reference (24 kHz takes through the engine's resampler, gaps as silence) sample for sample on that machine; the source reports no video and the plan's duration; a changed digest with a changed length makes the player recreate the source, an equal length retunes it
- **TEST** t4318 (`src/libs/kt-media/tests/speech_source.rs`)

#### Scenario: Waveforms of a voice need no decode on scroll
- **WHEN** a timeline with ten voice events is drawn, scrolled and zoomed after their peaks were made
- **THEN** no take is read during the scroll; the peaks come from the per-take rows keyed by take key
- **TEST** t4321 (`src/libs/kt-engine/tests/speech_peaks.rs`)
