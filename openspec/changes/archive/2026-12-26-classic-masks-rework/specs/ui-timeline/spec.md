## MODIFIED Requirements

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
The CLASSIC creation is safe and said: a Rectangle or Ellipse draw SHALL create the mask only after the
drag passes a small screen threshold from the press (a jittered click creates nothing and the tool stays
armed), Esc during a draw SHALL remove the mask that drag made in the drag's one history step and keep the
tool armed, and a resize (a box handle or the draw) SHALL clamp each half-size at a small screen minimum —
never a degenerate sliver; the mirror of a corner dragged across the centre stays. The feather handle SHALL
hang BELOW the shape — anchored at the outline's bottommost point frozen at the press, drawn along the
outward normal at a screen offset clamped so it is inside the picture and clear of every other handle's
grab zone — while the rotation arm keeps the top; the dashed line keeps the feather's TRUE edge; the
feather drag SHALL read the motion along that normal, relative from the press, so outward works on a
rotated shape. A click on overlapping masks SHALL select the FIRST row of the list — the top of the
combine order; the selected mask's name SHALL be painted just outside its outline (a tag with no sense, it
steals no press); the pen's first point SHALL draw a ring while the pointer is within the grab zone of it
and at least three points stand. A press on the picture during playback SHALL show the pause refusal in
the error style (a gesture writes a key at the playhead) and create nothing. Delete or Backspace with
nothing finer selected (no vertex, no seed) SHALL delete the whole mask in one step; with a vertex or a
seed selected the today's verbs stand.
Why: R.64 — "editing right in the preview, convenient"; F-MSK-001's admission that a contour needs a
third kind of editor, introduced once and shared by every owner; the owner's z7 of 2026-12-26 — "A convenient
mechanism of classic masks. Right now it is a fucking mess." — the repeat of his kkt-26.11.01 line 66: the
creation turned a shaky click into a junk mask and could not be cancelled, the feather handle stood inside
another handle's grab and ran off the picture with its own size, its drag read the vertical while its words
said outward, the click picked the bottom of the combine order the hints describe, and the pause was
silent (classic-masks-rework D1–D3, D6; the wand's ring and seed paragraphs of this requirement are
wand-rework's, not re-worded here).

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

#### Scenario: A shaky click makes nothing and a draw cancels
- **WHEN** the Rectangle tool is armed; a press that drifts two screen pixels is released; separately — a box is drawn and Esc is pressed mid-drag; separately — a corner is dragged across the centre and past it
- **THEN** the jittered press creates no mask and the tool stays armed; the Esc'd draw leaves no mask and one Ctrl+Z returns to before the draw (the draw and its cancel are one history step), the tool still armed; the crossed corner mirrors the mask, its half-sizes never under the screen minimum
- **PATH** Masks → Rectangle → press, twitch, release → no mask exists → draw a box, Esc mid-drag → no mask, Ctrl+Z once → the scene as before the draw → drag a corner through the centre → the mask mirrors, no sliver
- **TEST** t5116 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The feather handle sits below and pulls along the edge
- **WHEN** a rectangle has feather 0; separately — feather 800 on a small preview; separately — the rectangle rotated 45° by its rotation handle, then the feather handle dragged along the edge's outward normal, and straight up
- **THEN** the feather handle is a press away from the bottom corner (the hint at it names the feather; the corner takes the resize), at feather 800 it stands clamped on the picture while the dashed true edge sits at the real distance; on the rotated shape the drag along the normal widens the feather, the same-length drag straight up changes it little; the row's Feather field and the handle agree after either way
- **PATH** Masks → Rectangle, drag → the diamond hangs below the bottom corner → press it → the hint says the feather → drag outward along the edge after a rotation → the soft edge widens with the pull
- **TEST** t5117, t5118 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The click takes the top of the combine order; the name stands on the outline
- **WHEN** two overlapping rectangle masks exist, the second subtracts; a click lands on the overlap; separately — the Pen holds three points and the pointer moves over the first point
- **THEN** the click selects the FIRST row (the tag at its outline reads its name), not the last; the pen's first point draws a ring around it, the click there closes the path
- **PATH** draw a rectangle, draw a second over it, the second's word "Subtract" → click the overlap → the first row is selected and its name stands at its outline → Pen, three clicks, hover the first → the ring, click → closed
- **TEST** t5119 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The pause is said, the whole mask deletes by key
- **WHEN** playback runs and a press lands on the picture with a tool armed; separately — the Edit tool holds a mask with nothing finer selected and Delete is pressed; separately — a vertex is selected first
- **THEN** the press shows the pause refusal in the error style once, creates nothing, the contours keep following; the keyless Delete removes the whole mask in one step (Ctrl+Z restores it); the selected-vertex Delete keeps the vertex verb and its three-points refusal in the error style
- **PATH** play → press the picture → the refusal words, nothing created → stop → select the mask's body → Delete → the mask is gone → Ctrl+Z → back → select a point → Delete → the point is gone
- **TEST** t5114, t5120 (`src/apps/kt-app/src/mask_tests.rs`)
