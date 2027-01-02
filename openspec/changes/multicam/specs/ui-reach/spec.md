## ADDED Requirements

### Requirement: Multicam is created, viewed and switched where the edit is
"Create multicam…" SHALL be in the selection's right-click menu and the Edit menu (with the sync method);
the angle viewer SHALL be a corner button of the preview, shown while the playhead is on a multicam instance;
a click on a cell, a digit 1–9 and the menu item SHALL do the same switch, Shift switching without a cut; the audio mode and "Expand multicam" SHALL be in the instance's right-click menu.
Why: UI rules 17 and 22; the owner: "not to throw features just anywhere".

#### Scenario: From three clips to a switched edit by mouse
- **WHEN** three camera clips are selected → right click → "Create multicam…" → "By sound" → OK; the "Angles" toggle is pressed; Play; cells 2 and 1 are clicked; Stop
- **THEN** one instance replaces the clips; the grid shows three angles beside the program picture, the active one outlined; two cuts appear at the clicked moments with angles 2 and 1; the sound stays on the first camera's microphone
- **PATH** select three clips → right click → "Create multicam…" → choose "By sound" → OK → one event with a multicam badge → click "Angles" in the preview's corner → a 2×2 grid beside the picture → Space → click cell 2 → a cut appears, the picture switches → click cell 1 → another cut → Space → the pass is one history step
- **TEST** t3513 (`src/apps/kt-app/src/reach_tests.rs`), planned live scenario `multicam` (t3514)

#### Scenario: Digits and Shift, and where they do nothing
- **WHEN** on a paused instance 2, then Shift+3 are pressed; a digit is typed into a text field and pressed with the playhead off the instance; the sound mode is set to follow the angle and 1 is pressed
- **THEN** a cut with angle 2, then the piece's angle 3 without a cut; the others change nothing in the edit; the last switches the sound with the picture
- **PATH** click on the timeline inside the instance → press 2: a cut, the picture of camera 2 → Shift+3: the same piece shows camera 3 → right click → "Audio follows the angle" → press 1: a cut, the picture and the sound of camera 1 → Ctrl+Z three times: one piece, camera 1
- **TEST** t4249 (`src/apps/kt-app/src/reach_tests.rs`)
