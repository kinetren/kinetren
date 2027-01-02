# Spec Delta

## MODIFIED Requirements

### Requirement: Multiple selection, marquee, moving a batch, double clicks
The selection SHALL be a set: Ctrl+click adds/removes and does not move
the cursor, a plain click selects one and places the cursor. The frame starts ONLY from
empty space (Ctrl+drag always; a plain drag — in the "Selection
tool" button mode); Ctrl on an event still disables snapping. Moving a batch moves EVERYTHING selected, whichever piece is grabbed: the selected morph and
camera blocks go with the events by the same shift, each on its own row, in the same undo step; a
press on a selected event or block keeps the selection. A frame in progress is anchored in the
timeline's time and rows, not on the screen: a wheel scroll or zoom during it keeps its corner on
the moment it was pressed at. Moving a batch moves along
time and, by as many rows as the event under the pointer, across the tracks of that event's kind (the
selected events of the other kind and the link partners keep theirs; kkt-26.11.29 F1); mutual shifts do
not change, the stop is the first contact of any participant or the first or last track of the kind,
the commit is one batch from the ORIGINAL starts with the crossfade handles returned.
Operations that make no sense on a set require exactly one selected item and say so.
Double-click on an event — the FX window; a TRIPLE click on an event, Shift+double-click and the
menu item — the region from the event (one body: the span of the event's link group); double-click
on the ribbon of a range marker — the region along its bounds plus selection of its events.
A triple click SHALL leave nothing of its second click behind: the FX window that this gesture's
double click opened closes again, a reel that it expanded in place collapses again; on the level
line, whose double click resets the level, the third click does nothing more.
COPY (Ctrl+C and the menu item) SHALL take, in this order: (1) when the selection is exactly ONE
event (with its link partners, which travel with it anyway) — that event, whole, whether a region
exists or not; (2) otherwise, when a region exists — what lies in the region on all tracks,
cropped to it; (3) otherwise — the selected events with their link groups. The status line SHALL
name which of them was taken ("the selected event", "the region", "the selected events") and the
count; a region left in place by rule (1) is not cleared. The selection of morpher layers and
cameras does not take part in Copy (unchanged).
Why: "area selection is missing… ctrl… or as in Vegas — a toggle button";
the hint promised "double-click — FX" since R.18, but the gesture set a region.
ktprompts 26.10.18 (2026-10-27), the owner: "4. If I selected one event, copy-paste must take it,
not the region I selected. 5. A triple click on an event selects a region over its bounds." Before
this, the region always won: a loop region kept for listening made a click on one event and
Ctrl+C copy every event of every track inside the loop.

#### Scenario: Ctrl+click and frame
- **WHEN** Ctrl+click on events; Ctrl+drag from empty space; a plain drag from empty space without the button
- **THEN** the set grows and shrinks, the cursor stays; the frame catches ANY intersection and creates no region; without Ctrl a region is created as before
- **TEST** t202 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: "Selection tool" button
- **WHEN** the button is turned on by a click
- **THEN** a plain drag over empty space catches events with the frame; turning it off returns to the region
- **TEST** t203 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Three-step batch move
- **WHEN** two events are selected and one of them is dragged (press → 8 px → target)
- **THEN** both have moved by one shift, the unselected one stays in place, the durations are intact, the stop counts the block as a whole, undo returns it in one step
- **TEST** t204 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A selection moves everything it caught
- **WHEN** a frame catches an event, the morph block and the camera block over it; the event is dragged 30 px to the right; undo; the frame again, and the morph block is dragged 30 px to the right
- **THEN** the morph and camera blocks moved by the event's shift, each on its own row; one undo brings all three back; grabbed by the morph block, the event and the camera block go by its shift and the selection stays (kkt-26.12.07 J1: "the morpher is selected but on trying to move it - only the main events move" — the press on the event cleared the service blocks' selection before the move)
- **PATH** a frame over event 2 and the morph and camera blocks above it → all three are lit → drag event 2 to the right → the morph and camera blocks travel with it while the button is held and stay there on release → Ctrl+Z → all three are back → the frame again → drag the morph block to the right → event 2 and the camera block travel with it
- **TEST** t3763 (`src/apps/kt-app/src/layout_tests.rs`); live `selection_carry`

#### Scenario: A frame in progress keeps its corner in time under the wheel
- **WHEN** the frame is pressed at 0.6 s and dragged to 0.9 s; the wheel slides the view and Ctrl+wheel zooms it out while the button is held; release
- **THEN** the frame's corner stays at 0.6 s on the ruler and the frame remembered starts at 0.6 s, not at the tick now under the screen point of the press (kkt-26.12.07 J1: "the selection stays relative to the screen position, but it should be recomputed by the timeline's zoom")
- **PATH** the selection tool → press on an empty spot at 0.6 s → drag to 0.9 s → turn the wheel (the view slides) → Ctrl+wheel (the view zooms out) → the frame's corner stays at 0.6 s on the ruler → release → the frame remembered starts at 0.6 s
- **TEST** t3764 (`src/apps/kt-app/src/layout_tests.rs`); live `selection_carry`

#### Scenario: The frame becomes a named area
- **WHEN** after the frame, "save as area" is invoked
- **THEN** the area is created along the frame bounds in one history step, the name is made unique, the prefix on insertion is available from the same window
- **TEST** t248 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Operations over the whole selection
- **WHEN** Del, copy-paste, morpher targets on the set
- **THEN** they go over the whole selection in one history step; right-click on a member of the selection does not break the batch
- **TEST** t205 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Double clicks
- **WHEN** double-click on an event, Shift+double-click, double-click on the ribbon of a range marker (harness with a step of 0.02 s, a separate one for each gesture)
- **THEN** the FX window; a region from the event; a region from the marker with the events inside selected; with several overlapping, by flag/name
- **TEST** t206, t207 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: One selected event wins over the region
- **WHEN** a region covers three events on two tracks; one of them, which has an audio partner, is clicked; Ctrl+C; Ctrl+V at a free place
- **THEN** the clipboard holds that event and its partner, whole (not cropped to the region), and the paste puts exactly these two; the region is still in place with the loop state unchanged; the status line names "the selected event" and the count 2; on the code before the change the clipboard held all three events cropped to the region
- **PATH** drag on the ruler → the region over three events → click one event → it is highlighted, the region stays → Ctrl+C → the status line "Copied the selected event: 2" → move the playhead to empty time → Ctrl+V → the event and its audio appear there whole
- **TEST** t924 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Several selected events, nothing selected, no region
- **WHEN** a region exists and two events of different link groups are Ctrl+clicked; Ctrl+C; then Esc and the region is set again with nothing selected; Ctrl+C; then with no region two events are selected; Ctrl+C
- **THEN** the first copy is the region block (every crossing event, cropped) and the status line says "the region"; the second is the region block too; the third is the two events with their groups and the status line says "the selected events"
- **PATH** drag on the ruler → region → Ctrl+click two events → Ctrl+C → "Copied the region: N" → Esc → drag the region again → Ctrl+C → "Copied the region: N" → Esc twice → Ctrl+click two events → Ctrl+C → "Copied the selected events: 2"
- **TEST** t925 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Copy after a double-click on a range marker
- **WHEN** a range marker crosses three events and is double-clicked; Ctrl+C; separately a range marker that crosses exactly one event is double-clicked; Ctrl+C
- **THEN** with three events the region block is copied (cropped to the marker's range, the marker travels with it), as before the change; with one event the marker's range crops that one selected event, so its part under the marker and its partner's are copied (kkt-26.11.01b B10, change region-crops-copy) and the status line says "the selected event's part under the region"
- **PATH** double-click the ribbon of a range marker over three events → region over it, three events highlighted → Ctrl+C → "Copied the region: 3" → double-click a range marker inside one event → one event highlighted → Ctrl+C → "Copied the selected event's part under the region: 2"
- **TEST** t926 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A region that crops the one selected event copies its part
- **WHEN** a region covers the first part of an event with an audio partner and part of another event on the same track, and the event is clicked AFTER the region; Ctrl+C; Ctrl+V at a free place; then the event is clicked and the same region is set after it; Ctrl+C; then a region away from the selected event; Ctrl+C
- **THEN** the first clipboard holds the clicked event and its partner cropped to the region and nothing of the other event, the paste puts these two parts; a region set after the click copies itself with its events, cropped (kkt-26.11.29 F2: what was done last is copied); the region away from the event copies the region's own events, not the selected one
- **PATH** drag a region over an event's first part that also crosses the event before it → click the event → Ctrl+C → "Copied the selected event's part under the region: 2" → Ctrl+V elsewhere → only that part and its audio appear; click the event → drag a region over it and its neighbour → Ctrl+C → "Copied the region: 3"
- **TEST** t3105 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Ctrl+X cuts what Ctrl+C copies
- **WHEN** a region covers parts of two events; Ctrl+X; the playhead moves; Ctrl+V; then one event is selected with no region; Ctrl+X; Ctrl+Z
- **THEN** the clipboard holds the region's parts and the region's interior is empty on every track, the parts outside it stay in place, the paste puts the cut parts; the selected event goes whole and one undo brings it back
- **PATH** drag a region over parts of two events → Ctrl+X (or Edit › Cut) → the region's interior is empty, the status says what was copied → move the playhead → Ctrl+V → the cut parts stand there; click one event → Ctrl+X → it is gone → Ctrl+Z → it is back
- **TEST** t3751 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: Several selected events go to other tracks
- **WHEN** two video events on V1 and an audio event are selected and one video event is dragged a row down, then on below the last video track, then a row up
- **THEN** both video events stand on V2 shifted together in time and the audio event keeps its track; past the last video track they stay on V2; up again they stand on V1
- **PATH** Ctrl+click two video events and an audio event → drag one video event down a row → both video events move to V2 together, the audio stays on A1 → drag on further down → they stop at V2
- **TEST** t3750 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: An event with a fade is lengthened by its edge
- **WHEN** a video event with a corner fade-in is dragged by its left edge below the top strip, and an audio event with a corner fade-out by its right edge
- **THEN** both events grow by the drag and their fades stand at their new ends unchanged
- **PATH** an event with a fade-in → the pointer on its left edge below the top strip → drag left → the event is longer, the fade-in at its new start
- **TEST** t3748 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: A fade is pushed in to nothing at every zoom
- **WHEN** at 2000, 1000, 300, 90 and 30 ticks a pixel a corner fade's inner edge is dragged below the top strip to within a pixel of the event's corner, on a video fade-in and an audio fade-out
- **THEN** both fades are gone at every zoom
- **PATH** an event with a fade-in, any zoom → drag the fade's inner edge to the event's corner → release → the fade is gone
- **TEST** t3749 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: Triple click on an event sets the region over it
- **WHEN** an event with an audio partner and no FX window open is triple-clicked on its body (harness step 0.02 s between clicks); separately with the FX window of another event already open
- **THEN** the region equals the span of the event and its partner, the event is selected, no FX window of this event is open after the third click; the already open FX window of the other event stays open; one triple click adds no history step
- **PATH** triple-click the body of an event → the FX window flashes open on the second click and is gone after the third → the region band over exactly the event and its audio → press L → the loop plays exactly the event
- **TEST** t927 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A click elsewhere does not turn a double click into a triple
- **WHEN** an event is clicked, and 0.06 s later another event is double-clicked (inside egui's triple window, twice the double-click window; the program widens that window by its busy frame, up to 2.6 s for a triple); then the same event is clicked a third time
- **THEN** the double click opens the second event's FX window and sets no region (a triple is three clicks of ONE gesture: the click before the third must itself be a double, `clicks::effective`); the third click of this gesture is the triple of t927 and sets the region over the event. Every double and triple click of the program is read through `clicks::double`/`clicks::triple` (found-defects 817)
- **PATH** click one event → double-click another event right away → its effects window opens, no region band → click it a third time → the window closes, the region band stands over the event
- **TEST** t3130 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Triple click on a reel and on the level line
- **WHEN** a reel instance is triple-clicked on its body; separately the level line of an audio event set to −6 dB is triple-clicked
- **THEN** on the reel the region covers the instance and the reel is NOT left expanded (the second click's expansion is undone); on the level line the gain is 0 dB (the double click's reset, one history step) and the region is unchanged
- **PATH** triple-click a reel instance → it expands on the second click and collapses back on the third → the region band over the instance → triple-click an audio event's level line → the line jumps to 0 dB, the region stays where it was
- **TEST** t928 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Three ways to a region over an event are one body and are promised
- **WHEN** for the same event the region is set by a triple click, by Shift+double-click and by the menu item "Region over this event"; the event's hover hint and the menu item's chord column are read
- **THEN** the three regions are equal; the hint of an event names the triple click next to "double click — FX" in all five catalogs; the menu item's chord column names the triple click; the hint does not promise a gesture the timeline does not perform (t83 family)
- **PATH** hover an event → the status line "… double click — FX, triple click — region …" → right-click it → "Region over this event   3×click" → click the item → the same region as the triple click gave
- **TEST** t929 (`src/apps/kt-app/src/reach_tests.rs`)
