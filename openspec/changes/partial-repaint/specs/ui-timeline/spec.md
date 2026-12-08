## ADDED Requirements

### Requirement: A changed frame paints only the part that changed
A painted frame of a patched viewport SHALL tessellate and draw only the shapes that meet its damage. The damage is the
rectangles of the shapes that differ from the last painted frame (both old and new, found by common prefix and
suffix), plus the shapes whose texture changed. It SHALL be drawn into a target kept between frames, and the whole
kept target SHALL be presented. The damage SHALL be the whole window on:
- a resize, a scale change, or a change of the clear colour or of the tessellation options;
- the first frame, or a lost device;
- a whole font-atlas upload;
- a paint callback, a screenshot, or a plain `touch()`.

The presented picture SHALL equal, byte for byte, the same frame painted in full. A frame that is not skippable but has
no damage, or that follows a present that did not happen (a failed acquire), SHALL present the kept target alone. The
partial path SHALL run only on a gamma (non-sRGB) surface with an opaque clear colour, one sample and no depth buffer;
else every frame SHALL paint as upstream. Immediate viewports SHALL paint in full as upstream. `KT_FULL_PAINT=1` SHALL
force the full paint for diagnosis.
Why: found-defects 847, part 7: after `hover-rest-2` a frame that really changed still painted the whole window. On
llvmpipe that is about 100 ms of its threads, and live `idle` measured the deck panel at 190 %, Diagnostics under a
hover at 220 %, the render dialog at 172 % and the effects window at 83 % for hover tints and hints. The owner's rule:
the program at rest costs nothing, and it is tested.

#### Scenario: The damage is what differs
- **WHEN** two frames differ by one tint changed in place; separately by a tooltip appended; separately by a shape inserted mid-list; separately by a thumbnail's texture delta; separately by a size change
- **THEN** the damage is the tint's rectangle (feathering added, rounded to pixels); the tooltip's alone; the middle span only; the rectangles of the shapes naming that texture; the whole window
- **PATH** rest the mouse over the timeline → move it onto an event (its tint changes) → only the event's area is painted again; hover a button until its hint shows → only the hint's area; resize the window → all of it
- **TEST** t4483, t4484, t4485, t4486, t4487, t4488 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: A partial paint is the same picture as a full one
- **WHEN** frame A is painted in full into the kept target, then frame B partially over it with its damage, and presented
- **THEN** the presented bytes equal frame B painted in full, at scale 1.0, 1.25 and 1.5, with a tint changed in place, a feather crossing a damage edge, a sharp polyline, touching damage rectangles and a translucent shape over a damage edge, on llvmpipe and on a real device; after a present the status hook skipped, the next identical pointer-only frame presents the new frame
- **PATH** hover the effects window's nodes one after another → the window looks exactly as before, pixel for pixel, while only the hovered parts are painted
- **TEST** t4482 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: A failed present is owed
- **WHEN** a frame's present fails (the surface times out or is occluded) and the next frame is a pointer move over a still place
- **THEN** that frame is not skipped but presents the kept target; a present that goes through pays the debt, and the frame after is skipped again
- **PATH** the window is covered while a frame presents → the mouse moves over it → the window shows the frame the failed present held
- **TEST** t4482b (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: The window's clear colour is opaque
- **WHEN** the app the window runs (the wrapper a detached window's pass shares) is asked its clear colour, in the dark and the light look
- **THEN** its alpha is 1, so the partial paint runs in the real window
- **PATH** start the program → move the mouse over a button → only the button's area is drawn again
- **TEST** t4604 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: Far changes damage themselves, a column over a strip stays two
- **WHEN** a shape changes early in the list and one late, a block is inserted between them and a large panel stands unchanged among them; and a thin column changes over a changed full-width strip
- **THEN** the damage holds the two changes and the block, not the panel; the column and the strip are cut disjoint, their area no more than their own, not their bounding box
- **PATH** play → the playhead, the timecode, the meters and the preview's picture change → only they are drawn, not the panels around them
- **TEST** t4605 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: A hover over each place costs its target
- **WHEN** live `idle` moves the mouse slowly over the deck panel, the effects window, the render dialog, Diagnostics, the track window's graph, the timeline, the status bar and a bin card on the heavy showcase; then again with `KT_FULL_PAINT=1`
- **THEN** each place stays under its target (deck panel ≤ 40 %, effects window ≤ 30 %, render dialog ≤ 30 %, Diagnostics ≤ 40 %, the graph ≤ 25 %, the timeline ≤ 20 %, the status bar ≤ 10 %, a bin card ≤ 25 %); the full-paint run gives the "before" figures; the painted frames' damage area is printed per place
- **PATH** open the heavy showcase → move the mouse slowly over the cassette deck panel, the effects window, the render dialog, Diagnostics, the track window's graph, the timeline, the status bar and a bin card → the hover looks change as before, and the processor stays under each target
- **TEST** t4489: live scenario `idle` (`src/scripts/live/idle.py`), the targets of design D5
