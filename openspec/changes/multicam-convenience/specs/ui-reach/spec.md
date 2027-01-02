## ADDED Requirements

### Requirement: Multicam is created, viewed and switched where the edit is
"Create multicam…" SHALL stand in the selection's right-click menu and the Edit menu, one body for both;
the angle viewer SHALL be an "Angles" button in the preview's corner row, shown while the playhead stands
on a multicam instance and always while the grid is open; pressed, the preview SHALL split into the
program picture and the angles' grid (the split drags and is remembered), each cell carrying its number
and name, the active one stroked. A click on a cell and a bare digit 1–9 SHALL do the same
cut-and-switch, Shift+digit the switch-only — inside the gate (the playhead on a multicam instance, no
text field focused) taking precedence over a style's own Shift+digit (the After Effects style's Shift+8
Marker keeps its binding outside the gate); cameras past nine are click-only; while the grid is open the
corner button stands in the split layout's corner and stays through playback. The audio mode ("Audio follows the angle") and "Expand multicam" SHALL stand in
the instance's right-click menu. A state of the flow SHALL stand where the person looks, for as long as
it stands: the sync's rows in the create window (the percentage, and the hold's cause while held), the
not-found row until answered, the dimmed former frame of a starved cell — and nothing SHALL flash, open
or close by itself; the grid stays until pressed off.
Why: UI rules 9, 17, 20, 22; the owner's M1 — not the morpher's UI, nothing "just anywhere"; C33 — the
states' places are designed here, shown by the live scenario's screenshots, never asked.

#### Scenario: From three clips to a switched edit by mouse
- **WHEN** three camera clips are selected → right click → "Create multicam…" → "By sound" (preselected) → OK; the "Angles" corner button is pressed; Play; cells 2 and 1 are clicked; Stop
- **THEN** one linked pair of instances replaces the clips with the multicam badge; the grid shows three angles beside the program picture, the active one outlined, the cells named; two cuts appear at the clicked moments with angles 2 and 1; the sound stays the first camera's microphone; one Undo removes the whole pass; the split closes only when the button is pressed again
- **PATH** select three clips → right click → "Create multicam…" → the window names each camera's sync, "By sound" preselected → OK → one event with the multicam badge → click "Angles" in the preview's corner → the grid beside the picture, each cell with its number and name → Space → click cell 2 → a cut lands at the shown moment, the stroke moves → click cell 1 → another cut → Space → the pass is one history step
- **TEST** t5121 (`src/apps/kt-app/src/reach_tests.rs`), t5122 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `multicam` (t5126)

#### Scenario: Digits and Shift, and where they do nothing
- **WHEN** on a paused instance 2, then Shift+3 are pressed; a digit is typed into a text field; a digit is pressed with the playhead off the instance; the angle the piece already shows is clicked; the sound mode is set to follow the angle and 1 is pressed; in the After Effects style Shift+8 is pressed inside the gate and again outside it
- **THEN** a cut with angle 2, then the piece's angle 3 without a cut; the text field keeps its digit and the edit takes none; off the instance nothing changes; the click on the shown angle adds no cut; the last press switches the sound with the picture; inside the gate Shift+8 switches to camera 8, outside it the marker is set
- **PATH** click on the timeline inside the instance → press 2: a cut, the picture of camera 2 → Shift+3: the same piece shows camera 3 → right click → "Audio follows the angle" → press 1: a cut, the picture and the sound of camera 1 → Ctrl+Z four times: one piece, camera 1, the fixed sound and the sound mode back with it
- **TEST** t5123 (`src/apps/kt-app/src/reach_tests.rs`)
