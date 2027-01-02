## Purpose

Point and planar tracking: an event's tracker with up to four points, or a plane, that follow its picture, sampled
per material frame with a confidence by a deterministic matcher — the wand's, built by `wand-follow` — run as a
correctable session whose samples are project content, and exposed as an address that any property can link to.

## ADDED Requirements

### Requirement: Track samples are tied to the material, are project content and made deterministically
A tracker SHALL belong to an event and hold up to four points, each with a feature box, a search box and
samples (position in the source, confidence) keyed by the material tick of the frame the plan shows; split,
trim, move, reverse and speed changes SHALL change no sample. The samples SHALL be project content — saved with
the event, corrected by hand, held behind one pointer so that a document's clone never copies them — and never a
cache: a tracker with a manual correction cannot be dropped and built again. Samples SHALL be computed by zero-mean
normalized cross-correlation on an integer luma pyramid with sub-pixel refinement — `kt_fx::track`, the matcher
`wand-follow` built (`Luma`, `Pyramid`, `Template`, `step`; t4620, t4620b) — on the native-size frame, and the same
media, boxes and start frame SHALL give the same samples on one machine and samples within 0.01 px across machines.
Why: the keys' representation rule (R.33); invariant 11's spirit for stored analysis. A track is corrected, saved
and applied; the wand's path is rebuilt — that is why the one is content and the other a cache.

#### Scenario: A synthetic target is followed to a tenth of a pixel
- **WHEN** a fixture moves a textured patch along a known sub-pixel path with noise over 120 frames and a point is tracked forward from frame 0
- **THEN** every sample lies within 0.1 px of the known path, confidence ≥ 90; tracking the same from the last frame backward gives the same path within 0.1 px; two runs are byte-identical
- **TEST** t3520 (`src/libs/kt-fx/tests/tracker.rs`) — a guard on the wand's matcher in the tracker's form, expected green on today's code

#### Scenario: Edits never shift samples
- **WHEN** a tracked event is split, trimmed, moved and slowed to 0.5
- **THEN** the stored samples are unchanged and the tracker's value at each timeline tick is the sample of the material frame shown there
- **TEST** t3521 (`src/libs/kt-model/tests/tracker.rs`)

#### Scenario: A document's clone copies no samples
- **WHEN** a project with a four-point tracker of 600 samples a point is cloned by `Model::document`, and a sample of one point is then corrected in the original
- **THEN** the clone shares the four tables by pointer; the correction makes one new table for that point and the clone's four are the old ones, whole
- **TEST** t4904 (`src/libs/kt-model/tests/tracker.rs`)

### Requirement: Tracking is a session that stops and continues
A tracking run SHALL start at the material frame under the playhead, go forward or backward by one frame
or continuously, and stop at a confidence below the tracker's threshold, at the event's material edge and on
Esc, showing the stop frame and its confidence as an error; a point dragged at a frame SHALL
become a manual sample from which the next run continues. A run SHALL be a job of background class asked by the
session — never woken by a build, as the wand's paths are — that goes on under a play and says so in its row while
the play's pressure holds it; it SHALL read the event's frames through the follow pass's reader (its opener, an
event's material window, a backward span in forward blocks) at the native size; and it SHALL be one undo step, its
samples written with one command at its end or at its stop. `kt-cli track` SHALL be the same body by a command,
writing the project.
Why: F-MSK-005 trick 2 — a broken track is the normal case. The owner's rule of 2026-12-06 for the wand's pass —
a background job goes on under a play — stands for the run too.

#### Scenario: An occlusion stops the run and a correction continues it
- **WHEN** a fixture's patch is covered for 10 frames at frame 60 and a forward run starts at 0; the point is dragged onto the patch at frame 71 and tracking continues
- **THEN** the run stops at the first covered frame with its confidence shown; the frames 61–70 have no good samples; after the correction samples resume from 71 to the end; the session is two undo steps
- **TEST** t3522 (`src/libs/kt-engine/tests/tracker.rs`)

#### Scenario: The run yields to a play and is one undo step
- **WHEN** a forward run stands while the transport plays a loop, and the run ends
- **THEN** the row says that the play holds the run, the run goes on between the play's asks, no frame of the loop is late because of it, and the history holds one step for the whole run
- **TEST** t3522 (`src/libs/kt-engine/tests/tracker.rs`)

#### Scenario: kt-cli tracks by the session's body
- **WHEN** `kt-cli track` is run on a project for one event and one point from a tick, both ways, and the same is tracked in the program
- **THEN** the two give the same samples byte for byte; the project the command wrote opens in the program with the tracker and its history whole
- **TEST** t4906 (`src/apps/kt-cli/tests/cli.rs`)

### Requirement: A planar tracker follows a flat surface by its homography
A tracker of the planar kind SHALL hold a reference quad and, per material frame, a homography from the reference
frame with a confidence, computed from corner matches by a seeded robust fit and refined over the whole region on
an integer luma pyramid, leaving out an optional mask of the event; the corner matches SHALL be the wand's
matcher's (`kt_fx::track::step` with a masked template where the ignore mask covers a box), and the same media, quad and
start frame SHALL give the same samples on one machine and samples within 0.01 px across machines. Its corners,
centre, angle, scale and homography SHALL be link channels.
Why: the owner, 2026-11-20 (A20) — the point AND the planar tracker now; F-MSK-005 — the plane averages the error
over the area, so an occlusion degrades it instead of knocking it down.

#### Scenario: A plane under a known perspective path, partly covered
- **WHEN** a fixture warps a textured plane by a known homography path over 120 frames, with a disc covering 20 % of it for 30 frames, tracked once without and once with the disc's mask named as ignored
- **THEN** every corner lies within 0.2 px of the known path without the cover and within 0.5 px under it with the ignore mask; confidence stays ≥ 70 % with the mask; two runs are byte-identical
- **TEST** t3528 (`src/libs/kt-fx/tests/tracker.rs`)

#### Scenario: A plane pins a layer in perspective
- **WHEN** the plane of t3528 is applied as "Attach event…" to a picture event and as "Attach a mask…" to a mask, and the project is exported
- **THEN** the attached picture's corners match the tracked quad within 0.5 px at every frame; the mask's vertices follow the homography within 0.5 px; preview and export are equal
- **TEST** t3529 (`src/libs/kt-engine/tests/tracker_links.rs`)

### Requirement: The tracker's defaults are the most convenient and exact
A new point SHALL get a feature box of 1/24 of the shorter picture side (24–96 px) centred on the click and a search
box three times larger moved by the predicted motion; one "Track" SHALL run both directions from the frame under the
playhead to the event's edges; matching SHALL use the native-size frame with sub-pixel refinement whatever the
preview quality; the stop threshold SHALL be 60 % for points and 70 % for a plane.
Why: the owner, 2026-11-20 (A20) — "by default - the most convenient and exact".

#### Scenario: One click and one Track, at a low preview quality
- **WHEN** at preview quality 1/4 a point is placed on a 1080p fixture's patch by one click and "Track" is pressed once in the middle of the event
- **THEN** the boxes are 45 and 135 px; samples cover the event from its start to its end; they equal the samples of the same run at preview 1/1 byte for byte
- **TEST** t3530 (`src/libs/kt-fx/tests/tracker.rs`)
