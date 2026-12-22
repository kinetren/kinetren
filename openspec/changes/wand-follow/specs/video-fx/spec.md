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

#### Scenario: A span the source cuts short is asked once per build
- **WHEN** a seed keyed at frame 30 lies on an event whose source gives its frames to frame 39 and fails from frame 40 on, and the pass runs; then the project is changed so that a new build stands
- **THEN** the pass lays the backward span (frames 0–30), reads the forward one to the cut (frames 30–39) and asks it no more while the build stands — 41 frames read, not one more in 400 ms; the row says the wand is not laid and no frame lost, and the seed at frame 50 says its path is not known while frame 10 has its path; the new build asks the cut span once more (51 frames read in all); the wand's row shows no percentage while the build stands and asks for no repaint
- **TEST** t4807 (`src/libs/kt-engine/tests/wand_follow.rs`), t4626b (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: The count that says done comes last
- **WHEN** the pass has laid every span of a wand whose path was missing, and a reader waits for the pass's count to read done
- **THEN** at that moment every path is in the store and the wand's row says laid — never the count first and the row a moment after
- **TEST** t4628 (`src/libs/kt-engine/tests/wand_follow.rs`; found-defects 1254: 6 of 900 runs red before the fix, 0 of 2400 after)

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
- **WHEN** a wand is made on a disc in the preview, the paused frame is moved through the event, and "Track its region" is switched off; the same on a composition's instance
- **THEN** the click keys the seed on that frame; the seed's handle and its region's outline stand where the path has it on the frame on screen; the seed's path ±1 s is drawn with its reference dot and passes through the key exactly; off is one step, and every seed stands at its keys with the file holding `follow: false`; the instance's row is the same — its switch on, the progress and "Lost at" as for a file
- **PATH** pause on the disc → right click → Mask → Magic wand → click the disc → the outline appears and the row says "Tracking its region: N %" then nothing → drag the playhead → the outline stays on the disc, a thin path line with a dot at the click → untick "Track its region" in the row → the outline falls off the disc on other frames → the same on a composition's instance: its row's switch is on and says "Tracking its region: N %" while the pass lays, then nothing → untick it → the outline falls off
- **TEST** t4625 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: Rest costs nothing
- **WHEN** the heavy showcase holds a following wand on an event, a following wand on a composition's instance and a static wand on a track (D8.2); their paths are laid; the program is paused, the mouse moves over a still place, and the mask row is open
- **THEN** no job runs, no frame is composed for any of the three (the track's wand asks the pass for nothing at all; the instance's asks no composite at rest), and the processor stays at rest as in t3540's idle check; and the rest is held over a SHOWN picture — once the paths are laid the preview shows the frame under the playhead with no Loading over it (a rest under Loading is no check of a picture: found-defects 1266)
- **PATH** pause with the instance's mask row open, its path laid → the frame under the playhead is shown, no Loading over it → move the mouse over a still place → the row shows no "Tracking its region", the outline stands still, nothing repaints
- **TEST** t4626 (`src/apps/kt-app/src/idle_tests.rs`), the heavy showcase: live `idle_wands` (`src/scripts/live/idle_wands.py`)

### Requirement: A wand follows on every event, and a track's wand stands still and says why
A wand on any event SHALL follow: on an event of one file, generator or title in that source's frames; on an event
under a time-stretch effect, in its source's frames at the time the effect maps each frame to — the path an unwarped
event of that file has; on a composition instance, in the composition's picture at each frame of the instance's own
time (one sub-composite and one readback per frame of the pass; the path keyed by the composition's content and the
identities of the media it reads, not by the instance's place or length, so two instances of one composition read one
path); an event inside a composition follows there as it does on the root; and an instance under a time-stretch effect
has the composition for its source, so its path is sampled on the grid of its own time, as any instance's is, and the
effect changes only which of its ticks a root frame reads. A key SHALL name its spans by the moment the owner's plan
shows at the key's tick — an event's frame, an instance's continuous moment of the reel — the one tick for the pass
that lays the path and the plan that reads it. A wand on a track SHALL NOT follow, as
no track mask holds a key; its row SHALL carry no switch and its hover SHALL say that it stands still and where a
moving region is tracked (on the event, or on a composition instance). Where the pass does not follow a wand — a pass
with no executor for a composition's picture, or a source inside the composition it cannot open — its row SHALL NOT
show the switch on: the switch is greyed with the reason in its hover.
Why: the owner, kkt-26.12.05 H23; no option keyed to one event kind (2026-11-29); a track has no time domain for masks
(`automation` design). wand-follow D8, D9.

#### Scenario: A composition instance's wand follows
- **WHEN** the moving disc is placed in a composition, and an instance of it on the root carries a wand seeded on the disc at frame 30 of the instance's own time; the pass runs with an executor; then the same with the instance under Slowed
- **THEN** at frames 0, 30 and 59 of the instance's own time the region covers the disc within one analysis pixel; the pass composes one sub-composite and reads back once per frame it lays; the path is kept under the composition's key and survives a restart as a file's path does; under Slowed the instance reads that same path at the ticks the effect maps its frames to
- **TEST** t4627 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: The key of a composition's path
- **WHEN** a path of an instance's wand is laid; then a layer inside the composition is moved, a file inside it is relinked and a nested composition is edited; then another event is added on the root and the instance itself is moved; two instances of the composition carry wands; the project is saved and loaded again
- **THEN** each edit inside re-lays the path; the edits beside it leave the path in the cache; both instances read one path; the key is equal after the load
- **TEST** t4635 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: A key off the frame grid on a composition's instance names one span
- **WHEN** a following wand on a composition's instance is keyed at a tick that stands between two frames — the arithmetic middle of the instance, as the heavy showcase keys it, or any key a click makes on an instance whose own start stands between frames; the pass runs with an executor
- **THEN** the pass and the plan name the seed's spans by one tick, the moment the instance's plan shows at the key's; the plan finds the path at every frame of the instance and the region covers the disc at frames 0, 30 and 59; the pass composed the reel's moments half a frame off the grid, the key's own — before the cure of found-defects 1266 the pass named the span by the frame it floored the key to, the plan by the moment, and the frame stayed incomplete for good: "Loading…" over a black preview at rest while the row said the wand laid
- **TEST** t4825 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: An event's wand follows inside a composition as on the root
- **WHEN** the disc's file event lies inside a composition with a wand seeded on the disc at frame 30 of the event's own material time, and an instance of the composition stands on the root; the pass runs
- **THEN** at the instance's frames 0, 30 and 59 the region covers the disc within one analysis pixel; the pass composes no sub-composite and reads nothing back; the path is the file's — the key an event of that file on the root has
- **TEST** t4636 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: A wand on an event under a time-stretch effect follows in its source's frames
- **WHEN** the disc's event carries Slowed with its rate at −1 (the event plays backwards) and a wand seeded at frame 30; separately, the same with the effect's frame row on "blend"
- **THEN** at frames 0, 30 and 59 the region covers the disc within one analysis pixel; the pass composes no sub-composite and reads nothing back; the path is the file's — the one an unwarped event of that file reads — and survives a restart; with "blend" the seed at a frame is within one source frame's motion of the second blended frame
- **TEST** t4628 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: The window of a time-stretched event is where its frames are
- **WHEN** an event under Slowed runs back past its file's start (its rate at −1 from the file's last frame over one frame more than the file has), is reversed under the effect, or blends frames with its entry point between two of them
- **THEN** the pass lays over the frames the event shows and no other: from the file's first frame, never a tick below zero; a reversed event's window a frame lower, as its picture is; a blending one takes the frame after each position that stands between frames, and none after one on the grid — the same window the plan reads the path with
- **TEST** t4808 (`src/libs/kt-engine/src/wand_paths.rs`)

#### Scenario: A track's wand stands still and says why; nothing reads on where nothing follows
- **WHEN** a wand is made on a track over the moving disc; the pass runs; the track's Masks row is hovered; and a composition instance's wand is given to a pass that has no executor for its picture
- **THEN** the pass lays nothing for the track's wand and its region is the colour's at every frame from the one seed position; the track's row has no switch and its hover says the masks of a track stand still and to make the wand on the event or on a composition instance; the instance's switch is greyed with its reason
- **PATH** open the track window → Masks → Magic wand → click the disc → the outline appears, no "Tracking its region" in the row → hover the wand's row → the status line says a track's masks stand still and where to track a moving object → drag the playhead → the outline stays where the colour is, the seed stands still
- **TEST** t4629 (`src/libs/kt-engine/tests/wand_follow.rs`), t4625 (`src/apps/kt-app/src/mask_tests.rs`)
