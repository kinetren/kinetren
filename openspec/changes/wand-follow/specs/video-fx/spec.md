## ADDED Requirements

### Requirement: A wand seed follows the picture from its reference frames
A wand seed SHALL, unless its `follow` is off or its row carries a formula or a link, take its position at every frame of
the event from a path laid from its keys (its reference frames): forward and backward to the midpoints between keys and to
the event's material edges. Each step SHALL move the seed by the ZNCC displacement of its region's box and then snap it,
within 8 analysis px, to the nearest pixel within the tolerance of the colour at its reference frame. A seed whose step
falls below confidence 50, or finds no such pixel for 3 frames running, SHALL hold its last good position, and its span
SHALL be marked lost at that frame. The region at each frame SHALL remain the wand's region from that frame's picture and
the seeds at that frame. The path SHALL be a cache keyed only by what determines it, bounded by bytes, with a disk tier,
and SHALL change no number of the result.
Why: the owner, kkt-26.12.05 H23 — "нормальный magic wand который работает в реальном времени"; F-MSK-010; invariants 4,
5, 11, 12.

#### Scenario: One click holds a moving object
- **WHEN** a red disc moves 400 px across a textured grey wall over 60 frames; one seed is put on the disc at frame 30, and the pass runs
- **THEN** at frames 0, 30 and 59 the coverage covers the disc within one analysis pixel and the wall stays uncovered; the path has 60 samples, none lost (each step's confidence ≥ 50; a flat disc on a textured wall stands near 75, D1.1's note)
- **TEST** t4620 (`src/libs/kt-fx/tests/wand_follow.rs`), t4622 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: A key re-follows only its half-spans
- **WHEN** the seed keyed at frame 30 on a disc moving 3.39 px a frame gets a second key at frame 50 where the disc is
- **THEN** only the half-spans of the frame-50 key are laid (the job reads frames 41–59 only, frame 50 once per half-span, none past the event's last frame), and frames 0–40 come from the cache unchanged
- **TEST** t4622 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: The path outlives the program
- **WHEN** a pass with the project's cache folder lays a seed's path, and the program is started again over the same folder
- **THEN** the folder holds one entry per half-span, the new run reads the path from it and decodes no frame, and its samples are the first run's
- **TEST** t4622b (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: Loss is said, at its time
- **WHEN** the disc crosses the picture's right edge, from frame 39 (its edge reaches the picture's) to frame 41 (gone)
- **THEN** the seed is lost at a frame of 39–42 and holds its last position after it; the pass's row state names the earliest frame where a span of the wand is lost (walked from its key), the mask row says "Lost at" with that frame's time in the error style, its hint says what to do (a key where the light changed, or a wider tolerance), and a click on that time moves the playhead there
- **PATH** open the event's mask row after the pass → the row reads "Lost at" and the loss frame's time in red → hover it → the status line says to put a key where the light changed or widen the tolerance → click the time → the playhead jumps to that frame, the outline stands where the disc last was
- **TEST** t4623 (`src/libs/kt-engine/tests/wand_follow.rs`), t4625 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The pass runs while a loop plays; the export lays first
- **WHEN** a seed keyed at frames 10 and 50 is put while a loop over frames 45–55 plays; then a render of the event starts before the path is complete
- **THEN** the pass runs while the play goes on, its thread lowered, the loop's spans first (the first frames it reads are the frame-50 key's), and it ends with the transport still playing; the render lays what its range lacks before its first frame, its window's phase reads "Magic wand: tracking its region: N %" and its remaining time counts from the video phase, and the exported frames (serial and pipelined) equal those of a render after the pass, which lays nothing more
- **PATH** start a render of the event before the path is laid → the render window's phase reads "Magic wand: tracking its region: 40 %" → the phase turns to "Video" with the frame count and a remaining time of the video alone
- **TEST** t4624, t4624b (`src/libs/kt-engine/tests/wand_follow.rs`), t4631 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The row, the path and the switch
- **WHEN** a wand is made on a disc in the preview, the paused frame is moved through the event, and "Track its region" is switched off
- **THEN** the click keys the seed on that frame; the seed's handle and its region's outline stand where the path has it on the frame on screen; the seed's path ±1 s is drawn with its reference dot and passes through the key exactly; off is one step, and every seed stands at its keys with the file holding `follow: false`
- **PATH** pause on the disc → right click → Mask → Magic wand → click the disc → the outline appears and the row says "Tracking its region: N %" then nothing → drag the playhead → the outline stays on the disc, a thin path line with a dot at the click → untick "Track its region" in the row → the outline falls off the disc on other frames
- **TEST** t4625 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: Rest costs nothing
- **WHEN** the heavy showcase holds a following wand on an event and one on a track, the path is known, the program is paused, the mouse moves over a static place, and the mask row is open
- **THEN** no job runs, no frame is composed for the wand, and the processor stays at rest as in t3540's idle check
- **TEST** t4626 (`src/apps/kt-app/src/idle_tests.rs`)
