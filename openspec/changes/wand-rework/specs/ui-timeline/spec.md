## MODIFIED Requirements

### Requirement: Panel order and one hint in one place
Everything that is filled in during a frame (the hover hint) SHALL be drawn at the END of the frame by a separate non-interactive layer; a panel drawn before the sources MUST NOT read it. The hint SHALL be exactly one — the bottom right of the status line through a single sink, priority hover → mode → message → standby line; there are no pop-up instruction tooltips. The test SHALL check what is DRAWN, not the internal field. While a mask tool is armed on the preview, the tool's gestures SHALL stand in the MODE slot of that same line — what a click does, what the modifier adds, how the tolerance ring is dragged, how to end — so the armed tool speaks off the picture too; a hover keeps its priority over it.
Why: "WHERE HAVE THE BUTTON HINTS GONE?!" — the status bar was a second panel of the frame and always read an empty hint; the tests read the field after the frame and were falsely green. The owner's з1 of 2026-12-25 — «не понятно как» with the wand armed: its gestures were said only under the pointer (wand-rework D7).

#### Scenario: The hint reaches the status line
- **WHEN** the cursor is over a button, a zone of the timeline, a combo box, the preview, the meters
- **THEN** the rendered status line contains the contextual hint; the timeline has hints per zone (marker, region border, ruler, track, trim, clip, empty place)
- **TEST** t83 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The hints of shared widgets inside windows also arrive
- **WHEN** a parameter widget inside `Window::show` (where there is no `&mut KtApp`) is hovered
- **THEN** the hint goes through the sink and is shown in the same place of the status line; an unknown kind of generator is announced loudly, not as an empty cell
- **TEST** t518 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The armed wand speaks off the picture
- **WHEN** the Magic wand is armed from the preview's menu; the pointer is moved off the picture onto the timeline; then over the picture's seed handle
- **THEN** the status line carries the wand's gestures (click — take a region; Ctrl+click — cut one out; the ring — tolerance; Backspace — drop the last point; Esc — done) while the pointer is off the picture; over a handle the handle's hint takes the line, as the hover's priority does
- **PATH** right click on the picture → Mask → Magic wand → move the pointer to the timeline → the status line reads the wand's gestures → move it back over the seed → the status line reads the seed's hint
- **TEST** t4857 (`src/apps/kt-app/src/mask_tests.rs`)

### Requirement: Masks are drawn and edited on the preview picture with the frame's gestures
While a mask owner is being edited, the preview SHALL show its masks over the picture through the
same placement the render uses (a picture or slot mask follows the event's Geometry node; a track
mask is in the canvas) and SHALL hide the R.64 frame (one set of handles at a time). Tools: Rectangle
and Ellipse draw by a drag (Shift — square/circle, Alt — from the centre); Pen adds a corner vertex by
a click and a smooth vertex by a click-drag, closes on a click on the first vertex or Enter, Esc drops
an unfinished path, Backspace removes its last vertex. Editing: a drag of a vertex, a tangent, a scale
or rotation handle, the body, or the feather handle on the dashed outer contour; Alt+click on a
vertex toggles corner/smooth; a double-click on a segment inserts a vertex; Delete removes the
selected vertex (a path keeps three — the refusal is shown as an error). Grab zones are the frame's;
the nearest handle wins; every drag is recomputed from the press and is ONE history step; a row with
a live curve gets a key at the cursor only by the gesture. During playback the contours follow the
animation and the handles are hidden. A click on the picture outside every handle and contour still
plays and pauses.
A wand's tolerance ring SHALL be grabbed clear of the seed: the ring's handle SHALL keep a minimum
screen offset from the seed's grab zone at every tolerance, and the tolerance drag SHALL start from
anywhere on the ring's circle, not only from the handle. A drag of a wand's seed SHALL shape the
preview live — the region follows the pointer from the frame's own picture — and SHALL land as ONE
history step with ONE key at the cursor's frame and ONE laying of the new key's spans at the release;
the pass starts no look for the drag's ticks, and the exact key lays at the gesture's end (the drag's
ticks write through the coalesced gesture, as every live drag of a mask does: the region's picture is
the composite, and one undo step is what the person keeps).
Why: R.64 — "editing right in the preview, convenient"; F-MSK-001's admission that a contour needs a
third kind of editor, introduced once and shared by every owner; the owner's з1 of 2026-12-25 — «очень
неудобно» (the ring's handle inside the seed's grab at a small tolerance; the silent per-tick keying);
wand-rework D5, D6.

#### Scenario: A rectangle drawn from the preview menu is one step
- **WHEN** a video event is selected under the playhead; the preview's right-click menu → Mask → Rectangle; a drag over the picture; then undo
- **THEN** the event has one rectangle mask covering the dragged box (in source coordinates through the placement), the picture outside it shows the lower layer; the frame's handles are hidden and the mask's are shown; undo removes the mask in one step
- **PATH** right click on the picture → Mask → Rectangle → the cursor is a cross → drag a box over the face → the box stays, outside it the track below shows through, eight handles sit on the box → Ctrl+Z → the mask is gone
- **TEST** t1276 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The pen draws a Bézier path
- **WHEN** the Pen tool is armed; three clicks and one click-drag place four vertices; a click on the first vertex closes; separately — an unfinished path is dropped by Esc
- **THEN** a path mask with four vertices, the dragged one smooth with mirrored tangents, the others corners; after Esc nothing was created and a second Esc leaves mask editing (the frame returns)
- **PATH** Masks → Pen → click, click, click-and-pull → a curved segment appears under the cursor → click the first point → the path closes and cuts the picture → Pen again, two clicks, Esc → the dots disappear → Esc → the transform frame is back
- **TEST** t1277 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: Dragging a point of an animated path keys the whole path
- **WHEN** a path is keyed by its stopwatch at one tick; the playhead moves; a vertex is dragged; separately — a mask without curves is merely drawn for many frames
- **THEN** every shape row has a key at the new tick and only the dragged vertex moved; drawing without a gesture writes nothing; the drag is one history step
- **PATH** in the mask row click the stopwatch → move the playhead → drag a point → the path bends; the graph below shows keys at both ticks on every point
- **TEST** t1278 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The preview click and the playback around masks
- **WHEN** a mask is being edited; a click on the picture far from every handle and contour; then playback starts
- **THEN** the click plays and pauses as before; during playback the contour is drawn at the animated position and no handle is hit-tested
- **PATH** with a mask selected click an empty corner of the picture → playback starts → the mask's line moves with the animation, its points are gone → click again → it stops, the points are back
- **TEST** t1282 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The ring is grabbed from the circle, never the seed by mistake
- **WHEN** a wand's tolerance stands at 0 and a press lands ON the ring's circle (its drawn radius at its minimum — there is no band between the seed's grab zone and the circle: the circle stands 8 px out); the press drags outward; separately a press lands on the seed's dot; separately a click lands within GRAB of the circle, and a click beyond the band
- **THEN** the press on the circle grabs the TOLERANCE (the seed stays on the object), and the outward drag grows it from the press without a jump; the press on the seed's dot takes the SEED; the click within GRAB of the circle adds no seed; the click beyond the band adds a second seed; the handle keeps a clear screen offset (2.5 × GRAB) from the seed's grab zone at every tolerance
- **PATH** arm the wand, click an object → the ring is drawn around the seed → press on the ring's circle and drag outward → the region widens, the seed stays → narrow it back with the same grab → click just outside the ring → a second seed appears → Ctrl+Z → click on the ring itself → no seed appears
- **TEST** t4855 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: A seed drag writes once, at the release
- **WHEN** a following seed is dragged from its place to another point of the object over twenty dragged frames; the model's revisions and the pass's reads are counted during the drag; then the drag ends
- **THEN** during the drag the region follows the pointer and the pass starts no look for the drag's ticks; at the release ONE history step lands — one new key at the cursor's frame (the other seeds keep theirs), and the pass lays the new key's spans once; undo removes the key in one step
- **PATH** pause on the object → drag the seed slowly across the picture → the outline follows the pointer the whole way → release → the row shows the progress once, then the outline stands on the object at the new place → Ctrl+Z → the seed is back at its old key
- **TEST** t4856 (`src/apps/kt-app/src/mask_tests.rs`)
