## ADDED Requirements

### Requirement: A multicam composition groups synchronized angles
"Create multicam…" SHALL build, in one undo step, a composition whose angles are video tracks (each with
its linked audio) aligned by sound, by timecode or by start, and replace the selected clips by one linked
pair of instances spanning them; a file without picture SHALL become the recorder — a plain audio track
and the instance's default sound. An alignment by sound that cannot find an angle's offset SHALL be
refused in a row naming the angle, with the three answers (leave at its place, place by hand later,
cancel); it SHALL never apply a zero shift as a match. The angle's name is the camera clip's name at
creation and the angle track's name afterwards.
Why: the owner's M1 "one does not have to suffer when mixing the cameras"; the sync ground exists
(`kt_media::sync::offset_from_pyramids`) and takes one body for the pair item and the create window
(rule 17); the composition of angles is his answer (A18 Q28).

#### Scenario: Three cameras and a recorder become one instance
- **WHEN** three camera clips with sound offset by 1.2 s, 0.4 s and 0 s and a recorder clip are selected and created by sound; and the same four are created by timecode, one file carrying none; and one camera's sound is laid below the confidence
- **THEN** a composition with three angles and the recorder track is created in one undo step, the offsets match the known ones within one audio granule (the frame rounded for the picture, the sound kept), one linked pair of instances replaces the four clips; by timecode the files stand by their own timecodes, drop-frame understood, and the file without one refuses the choice naming it; the not-found camera is a row with the three buttons and no creation applies a silent zero
- **TEST** t5111 (`src/libs/kt-model/tests/multicam.rs`), t5117 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

### Requirement: An instance plays one angle and its chosen sound
An instance of a multicam composition SHALL carry its angle and its sound as values of two reserved
handles of the composition, applied before morphers in the single output point; it SHALL compose only its
active angle's video track and play the sound its sound handle names (a fixed angle's sound, a
non-angle track, or the active angle's sound when following); the other angles SHALL cause no decode,
prefetch or coverage. Cut-and-switch SHALL split the pair at the displayed frame and set the right
piece's angle; switch-only (Shift) SHALL set the angle of the piece under the playhead; switching SHALL
work while playing, one pass from Play to Stop SHALL be one undo step, and a switch onto the angle the
piece already shows SHALL do nothing. With a fixed sound, a cut SHALL leave the sound byte-identical to
the uncut instance, whatever effects ring inside the angles.
Why: invariant 4 (no work for what is not shown); his Q2/Q3 answers (one sound, the per-instance option);
the resolution stays in kt-model's one output point and the engine is handed ordinary reel renders (the
viewer's cells are composed app-side — the `media-index` delta).

#### Scenario: Only the active angle is decoded
- **WHEN** a 9-angle multicam instance plays with angle 3 active and the angle viewer closed
- **THEN** decode requests and coverage concern only angle 3's media (and the chosen audio's); the other eight have none
- **TEST** t5118 (`src/libs/kt-engine/tests/multicam.rs`)

#### Scenario: A live pass is one undo step and keeps the sound
- **WHEN** during playback digits 2, 1, 3 are pressed at three moments, then Stop, then Undo once; and the audio of the cut instance is rendered against the uncut one with the fixed sound
- **THEN** three cuts with angles 2, 1, 3 appear at the displayed frames; one Undo removes all three; the audio is byte-equal to the uncut instance's with an equaliser, a compressor and a reverb inside an angle, played through and after a seek; a fourth press of 3 on a piece already showing angle 3 adds no cut and no step
- **TEST** t5113 (`src/libs/kt-model/tests/multicam.rs`), t5119 (`src/libs/kt-engine/tests/multicam.rs`)

#### Scenario: The angle travels as a composition parameter
- **WHEN** a piece with angle 2 is copied, split, pasted into another project with the composition, saved, read, and its instance form is opened; and a title inside another angle is edited
- **THEN** every copy plays angle 2 and the form shows it; the edit of the hidden title changes no key of the piece; the two reserved handles cannot be unpublished or published twice
- **TEST** t5110 (`src/libs/kt-model/tests/multicam.rs`)

#### Scenario: Expand keeps what plays
- **WHEN** a piece with angle 2 and a graded angle track is expanded
- **THEN** the piece becomes angle 2's events with the grade and the chosen sound; the picture and sound of the range are equal before and after
- **TEST** t5114 (`src/libs/kt-engine/tests/multicam.rs`)
