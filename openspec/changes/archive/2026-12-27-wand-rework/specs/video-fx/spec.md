## MODIFIED Requirements

### Requirement: A wand seed follows the picture from its reference frames
A wand seed SHALL, unless its `follow` is off or its row carries a formula or a link, take its position at every frame of
the event from a path laid from its keys (its reference frames): forward and backward to the midpoints between keys and to
the event's material edges. Each step SHALL move the seed by the ZNCC displacement of its region's box and then snap it,
within 8 analysis px, to the nearest pixel within the tolerance of the colour at its reference frame. A seed whose step
falls below confidence 50, or finds no such pixel for 3 frames running, SHALL hold its last good position — until the
follow finds the seed's class again, within the step's own search box and for two frames running, which re-arms it from
there; the samples between stay lost — and its span SHALL be marked lost at that frame. The region at each frame SHALL
remain the wand's region from that frame's picture and the seeds at that frame, except that a seed whose sample at that
frame says the step found no pixel of its class SHALL give NO region there — the mask absent, never a region of another
colour; a seed at its own key, a seed with follow off and a track's seed keep the read at the frame itself. The path SHALL
be a cache keyed only by what determines it, bounded by bytes, with a disk tier, and SHALL change no number of the result.
Why: the owner, kkt-26.12.05 H23 — "нормальный magic wand который работает в реальном времени"; F-MSK-010; invariants 4,
5, 11, 12; his з1 of 2026-12-25 — «оно работает отвратительно» (a lost seed's held point stood on a foreign colour and
the region flooded it; an occlusion was a dead loss to the span's end); wand-rework D1, D2. This MODIFIED amends, of
wand-follow's delta (unarchived at this change's propose), the two SHALLs named here; at the archive order
(wand-follow first) it lands on the archived text.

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

#### Scenario: A lost seed's hold ends at a re-find; its region is absent, never foreign
- **WHEN** the disc passes behind a wide column for five frames and out the other side, then leaves the picture entirely; the seed follows from one key before the column; frames inside the occlusion, past the re-find and past the leaving are read
- **THEN** the five frames between are lost samples (`found == false`); from the second frame outside where the matcher and the colour clear the bars again the seed follows on, within one analysis pixel of the disc to the span's end; past the leaving every sample says not found, and the seed gives no region there — the mask absent, never the background's colour; the pass read the span once
- **TEST** t4850 (`src/libs/kt-fx/tests/wand_follow.rs`), t4851 (`src/libs/kt-fx/tests/wand_follow.rs`)

#### Scenario: A span the source cuts short is asked once per build
- **WHEN** a seed keyed at frame 30 lies on an event whose source gives its frames to frame 39 and fails from frame 40 on, and the pass runs; then the project is changed so that a new build stands
- **THEN** the pass lays the backward span (frames 0–30), reads the forward one to the cut (frames 30–39) and asks it no more while the build stands — 41 frames read, not one more in 400 ms; from the cut the forward span is KEPT, its frames 40–59 lost at frame 39's position, so the picture is shown there and the seed is lost — never a frame whose path is not known (wand-follow D10; before it the whole span was unknown and the preview held Loading there); the row says the wand stopped at the cut — laid, no percentage, the time of frame 40 in the error style — while frame 10 has its path; the new build asks the cut span once more (51 frames read in all); the wand's row shows no percentage while the build stands and asks for no repaint
- **TEST** t4807 (`src/libs/kt-engine/tests/wand_follow.rs`; rewritten by D10's task 4.3), t4822 (`src/libs/kt-engine/tests/wand_follow.rs`), t4626b (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: The count that says done comes last
- **WHEN** the pass has laid every span of a wand whose path was missing, and a reader waits for the pass's count to read done
- **THEN** at that moment every path is in the store and the wand's row says laid — never the count first and the row a moment after
- **TEST** t4628 (`src/libs/kt-engine/tests/wand_follow.rs`; found-defects 1254: 6 of 900 runs red before the fix, 0 of 2400 after)

#### Scenario: Loss is said, at its time
- **WHEN** the disc crosses the picture's right edge, from frame 39 (its edge reaches the picture's) to frame 41 (gone)
- **THEN** the seed is lost at a frame of 39–42 and holds its last position after it; the pass's row state names the earliest frame where a span of the wand is lost (walked from its key), the mask row says "Lost at" with that frame's time in the error style, its hint says what to do (a key where the light changed, or a wider tolerance), and a click on that time moves the playhead there; from that frame the same time and what to do stand over the picture's lower corner in red, with the mask row open or closed, for as long as the frame on screen is at or past it (wand-follow D10)
- **PATH** play the event past the frame where the disc leaves → over the picture's lower corner a red line stands: "Lost at … — put a key where the light changed, or widen the tolerance" → with the mask row open: the same time in red in the row → hover it → the status line repeats the whole sentence → click the time → the playhead jumps to that frame, the outline stands where the disc last was → step back before the loss → the line is gone
- **TEST** t4623 (`src/libs/kt-engine/tests/wand_follow.rs`), t4625, t4819 (`src/apps/kt-app/src/mask_tests.rs`), planned live scenario `wand_states`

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

### Requirement: A wand mask outlines a region of the source picture per frame
A wand mask SHALL compute closed contours on every frame from the event's decoded source picture at that frame, its seeds
at that frame and its numbers: the region contiguous to the add seeds within the tolerance (or every pixel within it),
minus the subtract seeds' regions, with holes joined when asked, cut where the colour crosses the tolerance between
pixels. The contours SHALL be drawn by the one mask rasterizer with the mask's feather, falloff, expansion, opacity, invert
and mode. The same inputs SHALL give the same bytes on one machine and SHALL agree within the mask class of `FrameTol` across machines. The colour of a seed SHALL be read from the frame.
A seed that follows its picture SHALL give its region at a frame only from a pixel of its own class: at a frame whose path
sample says the step found no pixel within the tolerance of its class (a carried position, a lost run), the seed SHALL give
NO region there — the mask absent, never a region of another colour; the remaining seeds' regions stand, and a frame whose
add seeds all stand outside their classes is an empty mask. A seed at its own reference frame, a seed with follow off and a
track's seed SHALL keep the read at the frame itself. A lost run SHALL end where the follow finds the seed's class again
within the step's own search box, held for two frames running; the samples between stay lost, and the span is not laid
again for it. The frame at a seed's reference frame SHALL be complete from the key alone, with no path in the store asked.
While a gesture of the wand is open (a seed, tolerance, space or ring drag), seed positions for the preview MAY be read
from the held path of the same reference whose key differs only in the tolerance or the space; the exact key SHALL be laid
at the gesture's end, and an export SHALL always read the exact key.
Why: invariants 7 and 11 — one rasterizer; F-MSK-008; the owner, kkt-26.11.20 A20 — "самые удобные и точные"; his з1 of
2026-12-25 — «оно работает отвратительно» (the flood of a lost seed, the flicker of a dial); wand-rework D1–D5.

#### Scenario: Contiguous against every matching pixel
- **WHEN** a synthetic frame has two blue discs, one with a hole, and a blue-green gradient; a seed is put in the left disc, then "every matching pixel" is turned on, a subtract seed put in the right disc, "fill holes" turned on
- **THEN** in turn: the left disc alone; both discs; the left one; the hole joins; the contour's radius is within a quarter of an analysis pixel of the disc's
- **TEST** t3535 (`src/libs/kt-fx/tests/wand.rs`)

#### Scenario: A keyed seed follows the object
- **WHEN** a red ball moves across a grey wall whose light dims, a seed has a key at the ball's centre at frames 0, 30 and 60, and the three frames are composed; a track carries a still seed where the ball passes, composed at frames 25, 30 and 35
- **THEN** the coverage covers the ball at each frame within one analysis pixel of its disc, and the wall is uncovered, on the event and on the track
- **TEST** t3536 (`src/libs/kt-engine/tests/wand_mask.rs`)

#### Scenario: Exact bytes and the memo
- **WHEN** the contours of one frame are computed twice, here and through the Windows test build; a paused frame with a wand is composed, and the mouse moves over the preview
- **THEN** the bits are equal and equal the stored ones; the second composite's contours are a memo hit, and nothing is computed while only the mouse moves
- **TEST** t3537 (`src/libs/kt-fx/tests/wand.rs`)

#### Scenario: A list of shapes and a wand, at two decode steps
- **WHEN** a wand on the wall is intersected by a feathered, expanded ellipse over the ball, composed at one size and at twice it (each size decodes and analyses its own frame); and on a uniform picture a wand is intersected by an ellipse alone
- **THEN** the two sizes agree within two code values away from the contours, the ball is cut and the wall inside the ellipse kept; where the wand covers, the list is the ellipse's own coverage; the old shapes' bytes are those of t1269
- **TEST** t3542 (`src/libs/kt-engine/tests/wand_mask.rs`), t3541 (`src/libs/kt-fx/tests/wand.rs`)

#### Scenario: A lost seed empties its region, never floods
- **WHEN** a red disc moves off the picture at frame 40 (its class leaves the held point's pixel from frame 41 on); the seed follows with one key at frame 10; frames 39, 41 and 55 are composed
- **THEN** frame 39's coverage is the disc; at frames 41 and 55 the seed gives no region — the mask there is empty and the picture is unmasked, never a region of the background's colour; with follow off the same frame 41 still reads the colour under the point, as a static wand does
- **TEST** t4850 (`src/libs/kt-fx/tests/wand_follow.rs`)

#### Scenario: An occlusion ends: the follow looks again
- **WHEN** the disc passes behind a wide column for five frames and out the other side; the seed follows from one key before the column
- **THEN** the five frames between are lost (`found == false`); from the second frame outside where the matcher and the colour clear the bars again the seed follows on, within one analysis pixel of the disc to the span's end; the pass read the span once — the re-find happened inside the lay, no second lay
- **TEST** t4851 (`src/libs/kt-fx/tests/wand_follow.rs`), t4858 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The frame at the key is complete at once
- **WHEN** a seed is keyed at frame 30 of an event whose spans are not laid, and frame 30 and frame 31 are composed
- **THEN** frame 30 is complete — the seed stands at its key, the region is the frame's own read, the store was asked for nothing; frame 31 is incomplete (its path is not laid) and the preview says what it waits for where Loading is written (wand-follow 4.2)
- **TEST** t4852 (`src/libs/kt-engine/tests/wand_follow.rs`)

#### Scenario: A gesture previews and lays once
- **WHEN** a wand's path is laid; then the tolerance is dragged across ten values in one gesture with the preview composed at each; then the drag ends; then an export renders the event
- **THEN** during the drag every frame stays complete — the seed positions come from the held path of the same reference, the region carries the dragged tolerance; the pass starts no look and lays nothing between the drag's first and last tick; at the end the exact key is laid once; the export's frames equal a render after the pass, which lays nothing more
- **PATH** with the wand's region on screen drag the tolerance ring slowly across ten values → the picture never flashes to Loading and the region follows the ring → release → the row's progress appears once ("Tracking its region: N %") and goes
- **TEST** t4853, t4854 (`src/libs/kt-engine/tests/wand_follow.rs`)

## ADDED Requirements

### Requirement: A wand's loss is a run, and its two causes are named apart
A wand's loss state SHALL carry the lost RUNS of its seeds, not one earliest moment only: the picture's line and the
click-to time SHALL name the run the frame on screen stands in — a frame the follow holds again after a re-find SHALL
carry no loss line — and the mask row SHALL keep the earliest loss's time, as its one standing word. A wand's tracking
loss and a span the pass gave up (the source cuts it short) SHALL be named apart wherever they are said: `stopped_at`
SHALL stand beside `lost_at`, each with its own time, its own words and its own place to go; where both stand, the row
and the line say the earlier one's word with that one's time — never one cause's time under the other's word.
Why: the owner's з1 of 2026-12-25 — «не понятно как» (a line that stands over a recovered wand lies; a stop's words
over a tracking loss's time send the person to check a file that is fine); wand-rework D2, D8; it amends the loss's
time of wand-follow's follow requirement at the archive order (its "at or past F" becomes the run's).

#### Scenario: The line stands inside the lost run, and goes after the re-find
- **WHEN** the disc passes behind a column (a five-frame loss, a re-find after); the playhead is moved to a frame inside the run, then past the re-find, then back before the loss
- **THEN** inside the run the picture's lower corner says the loss with the run's own time and what to do, and a click goes to that frame; past the re-find no line stands and the outline follows the disc; before the loss no line stands; the row's «Потеряна в» keeps the earliest loss's time the whole time
- **PATH** play the event past the occlusion → over the picture's lower corner the red line stands while the disc is hidden → it is gone the moment the outline takes the disc again → step into the hidden frames → the line is back with the hidden run's time → click it → the playhead is at that frame
- **TEST** t4858 (`src/apps/kt-app/src/mask_tests.rs`), the live scenario `wand_flow` of this change

#### Scenario: A loss and a stop name their own words
- **WHEN** one seed of a wand is lost by tracking at T1, and ANOTHER of its spans is stopped by the source at T2, T1 < T2; the row is read; then the picture's line at a frame inside the stop's run
- **THEN** the row says «Потеряна в T1» — the EARLIER cause's word with that one's time, its hover the colour's sentence and the way out; the stop at T2 is said by its own word only where no earlier loss stands — never «Остановилась на T1» (never one cause's time under the other's word). The line at a frame inside the stop's run says the stop's word with the stop's time, and the row's click goes to the run the frame on screen stands in — a paused frame inside the stop's run clicks to T2 — else to the word's own time
- **PATH** open the row of the wand with both a loss and a stop → the row's one line reads "Lost at" with the loss's time in red (the earlier cause's word) → hover it → the status line says the colour takes no region there → pause inside the stop's run and click the row's word → the playhead goes to the stop run's start (T2); a paused frame the follow holds clicks to the loss's own time
- **TEST** t4859 (`src/apps/kt-app/src/mask_tests.rs`)
