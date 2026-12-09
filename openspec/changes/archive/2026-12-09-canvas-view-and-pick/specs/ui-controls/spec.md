## ADDED Requirements

### Requirement: A zoomable canvas has the one view behaviour
Every zoomable canvas SHALL read its input through one shared reading and move through one shared glide: Ctrl+wheel and a
pinch anywhere over the canvas (by the pointer's rectangle, over its nodes and handles too), smooth and anchored at the
pointer; the wheel SHALL pan an axis the content overflows and SHALL NOT also scroll the window; a middle drag SHALL pan;
Frame all SHALL fit the content. A glide SHALL ask frames only while it moves; a change of the canvas's layout SHALL be
shown at once.
Why: the owner's kkt-26.12.05 з5/з6 — the graph's Ctrl+wheel worked "every other time", nothing was smooth, Frame all did
nothing; the preview had "the same cheapness".

#### Scenario: The shared glide and anchor
- **WHEN** the glide runs at frame times of 1/60, 0.1, 0.25 and alternating; a zoom is anchored at a point; Frame all fits a content
- **THEN** it converges without overshoot at every one; the point under the pointer stays; the content is inside the margin
- **PATH** (no gesture: the shared view's arithmetic under the preview's and the graph's gestures)
- **TEST** t4412, t4413 (`src/apps/kt-app/src/canvas_view.rs`)

#### Scenario: The preview zooms continuously and glides
- **WHEN** Ctrl+wheel is turned over the preview, up to the range's end and down
- **THEN** the zoom walks continuously to 400 % and to 25 %, the canvas glides to it, a look composes nothing and the program at rest asks no frame
- **PATH** the pointer over the preview → Ctrl+wheel up → the picture grows smoothly around the pointer, the corner says a percent → on to 400 % → Ctrl+wheel down to 25 % → hands off: nothing moves
- **TEST** t3599 (`src/apps/kt-app/src/idle_tests.rs`), t3597, t4229 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A key is read as pressed
A command key SHALL be read as the key the person pressed: where Shift with NumLock on turned a numpad digit into a
navigation key, the physical digit SHALL be read.
Why: the owner's з6 — Shift+0 on the numpad did not fit the preview.

#### Scenario: Shift and the numpad's 0 fit the preview
- **WHEN** the preview is zoomed in and Shift with the numpad's 0 is pressed (the event's key Insert, its physical key the digit)
- **THEN** the preview is at Fit
- **PATH** the preview zoomed in by Ctrl+wheel → Shift held, numpad 0 pressed → the picture is whole again, the corner says Fit
- **TEST** t4414 (`src/apps/kt-app/src/layout_tests.rs`)
