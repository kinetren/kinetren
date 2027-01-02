## ADDED Requirements

### Requirement: A wand mask outlines a region of the source picture per frame
A wand mask SHALL compute closed contours on every frame from the event's decoded source picture at that frame, its seeds
at that frame and its numbers: the region contiguous to the add seeds within the tolerance (or every pixel within it),
minus the subtract seeds' regions, with holes joined when asked, cut where the colour crosses the tolerance between
pixels. The contours SHALL be drawn by the one mask rasterizer with the mask's feather, falloff, expansion, opacity, invert
and mode. The same inputs SHALL give the same bytes on one machine and SHALL agree within the mask class of `FrameTol` across machines. The colour of a seed SHALL be read from the frame.
Why: invariants 7 and 11 — one rasterizer; F-MSK-008; the owner, kkt-26.11.20 A20 — "the most convenient and precise".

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

### Requirement: A wand reads the picture of whatever owns it
A wand SHALL work on every owner of a mask list: on an event it SHALL read the event's decoded source frame (on an event
with a stream stage that frame, ordered as part of the moment, the moment incomplete until it is there); on a track or a
composition instance, whose picture exists only on the device, the executor SHALL read that sub-composite back reduced to
the analysis size, and only when the contours of its key are not already known: a held or looped range SHALL read nothing
back after its first lap, and nothing SHALL be read at rest. The key of a moment SHALL name the source's frame, not the
process's serials.
Why: the owner's choice, kkt-26.11.20 A20 (Q35) — the source picture; his rule of 29.11 — no behaviour refused by the
kind of its owner; the orchestrator's condition on the readback (2026-12-01); invariant 4.

#### Scenario: Datamosh under a wand
- **WHEN** a Datamosh event has a wand on its picture and is composed with every frame of its order but its own source frame, then with it, and warm
- **THEN** the source frame is in the moment's order; without it the moment is incomplete; with it the moment is complete and equals the warm one, the wand cutting part of the frame
- **TEST** t3543 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: A track's wand reads back only a changed picture
- **WHEN** a track carries a wand and four frames are composed twice in a row, then one frame three times; then an event carries a wand
- **THEN** the sub-composite is read back four times in all; the held frame reads nothing; the event's wand reads no sub-composite
- **TEST** t3544 (`src/libs/kt-engine/tests/wand_mask.rs`)
