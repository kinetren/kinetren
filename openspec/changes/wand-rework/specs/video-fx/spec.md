## MODIFIED Requirements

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
- **WHEN** one seed of a wand is lost by tracking at T1, and ANOTHER of its spans is stopped by the source at T2, T1 < T2; the row is read; then the picture's line at a frame past T2
- **THEN** the row says «Остановилась на T2» — the stop's word with the stop's time, its hover the file's sentence and the way out, its click to T2; the line at a frame past T2 says the same; the loss at T1 is said by its own word only where no earlier stop stands — never «Остановилась на T1»
- **PATH** open the row of the wand with both a loss and a stop → the row's one line reads "Stopped at" with the stop's time in red → hover it → the status line says the file gives no frame there → click → the playhead is at the cut
- **TEST** t4859 (`src/apps/kt-app/src/mask_tests.rs`)
