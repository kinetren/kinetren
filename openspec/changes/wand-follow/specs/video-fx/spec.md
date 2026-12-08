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
- **WHEN** the seed of t4620 is dragged at frame 50 to the disc's edge, keying it there
- **THEN** only the half-spans around the frame-50 key are laid again (the job reads frames 40–59 only), and frames 0–39 come from the cache unchanged
- **TEST** t4622 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: Loss is said, at its time
- **WHEN** the disc leaves the frame at frame 45
- **THEN** the seed holds its frame-44 position after it; the mask row says "lost at" with frame 45's time in the error style, and a click on that time moves the playhead there
- **PATH** open the event's mask row after the pass → the row reads "lost at 00:00:01:15" in red → click the time → the playhead jumps to frame 45, the outline stands where the disc last was
- **TEST** t4623 (`src/libs/kt-engine/tests/wand_follow.rs`), t4625 (`src/apps/kt-app/src/maskctl_tests.rs`)

#### Scenario: The pass waits while playing and says so; the export waits for it
- **WHEN** the pass runs and playback starts, then stops; then a render of the event starts before the path is complete
- **THEN** the job makes no progress while playing, and the row and the status line say "paused while playing" with its percent; at the pause it goes on; the render's progress names the following and its percent, and the exported frames equal those of a render after the pass
- **TEST** t4624 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: The row, the path and the switch
- **WHEN** a wand is made on the moving disc in the preview, the paused frame is moved through the event, and "Follow the picture" is switched off
- **THEN** the region stays on the disc at every frame visited, the seed's path ±1 s is drawn with its reference dot; off, the seed stands at its key and the file holds `follow: false`
- **PATH** pause on the moving disc → right click → Mask → Magic wand → click the disc → the outline appears and the row says "Following… N %" then nothing → drag the playhead → the outline stays on the disc, a thin path line with a dot at the click → untick "Follow the picture" in the row → the outline falls off the disc on other frames
- **TEST** t4625 (`src/apps/kt-app/src/maskctl_tests.rs`)

#### Scenario: Rest costs nothing
- **WHEN** the heavy showcase holds a following wand on an event and one on a track, the path is known, the program is paused, the mouse moves over a static place, and the mask row is open
- **THEN** no job runs, no frame is composed for the wand, and the processor stays at rest as in t3540's idle check
- **TEST** t4626 (`src/apps/kt-app/src/idle_tests.rs`)
