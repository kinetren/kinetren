## ADDED Requirements

### Requirement: A source is picked on the timeline
A node with a source input SHALL show a source dot; dragging from it onto an event, a track header, an expanded composition or a
composition's bin card SHALL set the source in one undo step; the graph SHALL show the source as a box with "as made / raw", "this
event / this place" and a cross; every place that read another source before (Datamosh, the compressor's key, the sound-reactive
generators, a track's device sound) SHALL use it.
Why: the owner's G1 — option (a) of Q82.

#### Scenario: Vectors from the drummer
- **WHEN** the person drags Datamosh's source dot onto an event on another track and switches the box to Raw
- **THEN** the mosh moves by that event's motion; Ctrl+Z restores the former source
- **PATH** double click an event with Datamosh → the graph shows the node with a small dot "Vectors" under its input → drag from the dot onto the drum event on track 3 → the event is outlined while the pointer is over it, the status line names it → release → a box "Source: drums.mp4 #12" wired into the dot → click "Raw" in the box → the preview's mosh follows the drums' motion → Ctrl+Z → the box says "Raw" off again
- **TEST** t4398 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: Every former place uses the source
- **WHEN** the compressor's key, a waveform generator's hearing and a video track's device sound are set by the pick gesture
- **THEN** each shows its source (the key and the hearing in a box; the device's sound track by the dot's name and the Device sound row, the owner's field `Track.sound` kept), none shows a former track number row, and a composition's bin card gives its one instance on this timeline or is refused with why (none, or "stands here N times")
- **PATH** open the music track's window → the compressor node shows a "Key" dot → drag it onto the speech track's header → a box "Source: Speech" → open a waveform generator's window → drag its "Hears" dot onto the music event → a box "Source: music.wav #4" → open a video track's window with VHS Tape → drag its sound half's "Sounds on" dot onto audio track 2's header → the dot and the Device sound row name it; no window shows a track number row
- **TEST** t4399 (`src/apps/kt-app/src/gen_audio_tests.rs`, `src/apps/kt-app/src/node_editor_tests.rs`)
