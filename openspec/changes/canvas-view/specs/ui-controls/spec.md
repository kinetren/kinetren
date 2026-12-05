## ADDED Requirements

### Requirement: Every zoomable view is one canvas
The effect graph, the preview, the curve editor and the timeline SHALL share one canvas view. Ctrl+wheel and a pinch
anywhere over the canvas, its children included and nothing above it, SHALL zoom it smoothly about the pointer, keeping
the canvas point under the pointer fixed at every frame of the ease. A middle drag SHALL pan it. Frame all (its key, the
corner or menu item, a double click on empty canvas) SHALL ease the content into the viewport and keep it framed while
nothing else moves the view. The zoom keys SHALL act on the canvas under the pointer. Where Shift+Num0 is bound, the
numpad's shifted 0 (Shift+Insert) SHALL do the same over a canvas. An ease SHALL repaint only while it moves. The effect
graph SHALL be drawn through the view's transform with text and widgets sized by the zoom and its chips as a lower level
of detail of the same layout.
Why: the owner, kkt-26.12.05 з5, з6; UI checklist 31; invariant 12.

#### Scenario: The anchor holds through the ease, on a long axis too
- **WHEN** a canvas view over a 10-hour time axis is zoomed by three Ctrl+wheel notches at a pointer, and the harness steps frames until the ease ends
- **THEN** at every frame the canvas point under the pointer is within 0.5 px of where it was; the zoom ends at 1.2³ of the start; no repaint is asked a frame after the ease
- **PATH** over the timeline of a ten-hour project, rest the mouse on an event → turn Ctrl+wheel up three notches → the timeline grows smoothly, the event stays under the pointer the whole time → stop → nothing moves any more
- **TEST** t4438, t4439 (`src/apps/kt-app/src/canvas_view_tests.rs`)

#### Scenario: The graph zooms over a node, pans, and frames all
- **WHEN** the effects window holds a chain of six effects; Ctrl+wheel is turned with the pointer over a node, then over empty canvas; a middle drag is made; Frame all is pressed; the window is resized
- **THEN** both wheel turns zoom about the pointer; the nodes' text grows with them and stays sharp; the middle drag moves the graph both ways; Frame all brings every node into view; the resize re-frames only while framed
- **PATH** open an event with six effects → double-click it → the graph shows all six → turn Ctrl+wheel up over the third node → the graph grows smoothly around that node, its sliders larger → turn it down over empty space → it shrinks around the pointer; past a point the nodes become text, then chips, in place → hold the wheel and drag → the graph slides → press Frame all → the six nodes ease into view
- **TEST** t4440 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: The graph's layout is today's at zoom 1
- **WHEN** the graph's test chains are laid out at zoom 1, pan 0
- **THEN** every node, chip, end and wire rect equals the fixture captured from the code before this change
- **PATH** open the effects window of each test chain → at the opening zoom of 1 every node stands where it stood before this change
- **TEST** t4441 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: Levels of detail without flicker, and a bounded glyph atlas
- **WHEN** the zoom is swept from 0.3 to 2 and back in eased steps, and held at 0.75 ± 0.02 for ten frames
- **THEN** the level changes once each way at its threshold, never back and forth at 0.75; the font atlas grows only by the whole pixel sizes passed
- **PATH** in the effects window turn Ctrl+wheel down slowly → the detailed nodes become text nodes at one point, then chips at another, each change once → turn it back up → they return once each
- **TEST** t4442 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: A long chain opens banded, and the bands stay after a zoom
- **WHEN** a chain of thirty effects opens in a narrow window, the window is widened, then the graph is zoomed and the window narrowed
- **THEN** it opens framed in bands; widening re-bands while framed; after the zoom, narrowing moves no node
- **PATH** open an event with thirty effects in a narrow effects window → the graph shows them in bands with nothing hidden → widen the window → the bands re-flow → turn Ctrl+wheel once → narrow the window → no node moves
- **TEST** t4443 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: The preview zooms smoothly, its overlays follow, and the numpad frames it
- **WHEN** a mask is drawn on the preview, Ctrl+wheel is turned over its vertex, Shift+Insert is pressed over the preview, then Shift+Num0
- **THEN** the picture zooms smoothly about the pointer and the vertex stays on its picture point at every frame; Shift+Insert and Shift+Num0 each bring the preview back to Fit
- **PATH** draw a rectangle mask on the preview → turn Ctrl+wheel over its corner → the picture grows smoothly around the corner, the corner handle stays on the same spot of the picture, the corner button reads the rounded percent → press Shift and the numpad's 0 (NumLock on) → the picture eases back to Fit
- **TEST** t4444 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The curves and the timeline ease about the pointer
- **WHEN** an automation lane and the timeline are each zoomed by Ctrl+wheel at a key and at an event, panned by a middle drag, and fitted
- **THEN** the key and the event stay under the pointer through the ease; the middle drag moves time (and tracks on the timeline); fit shows the whole carrier and the whole project; no decode is requested during the timeline's ease
- **PATH** open an automation lane → turn Ctrl+wheel over a key → the lane grows smoothly around the key → hold the wheel and drag → time slides → click fit → the whole curve shows → on the timeline turn Ctrl+wheel over an event → it grows around the event → middle-drag → time and tracks slide
- **TEST** t4445 (`src/apps/kt-app/src/layout_tests.rs`), t4446 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Every canvas answers every gesture, and rests
- **WHEN** each entry of `CANVASES` is opened in the harness and given Ctrl+wheel over a child and over empty space, a middle drag, Frame all by key and by double click, and Shift+Insert where Shift+Num0 is bound; then all four stand open on the heavy showcase at rest with the mouse moving over a static place
- **THEN** each gesture changes the content's screen rect as stated; at rest no frame is asked by any canvas and the processor stays idle
- **PATH** open the effects window, the preview, an automation lane and the timeline in turn → in each, Ctrl+wheel over a child and over empty space zooms around the pointer, a middle drag pans, Frame all fits, Shift with the numpad's 0 fits where it is bound → leave all four open and move the mouse over a static place → nothing redraws
- **TEST** t4447 (`src/apps/kt-app/src/canvas_view_tests.rs`, `src/apps/kt-app/src/idle_tests.rs`)
