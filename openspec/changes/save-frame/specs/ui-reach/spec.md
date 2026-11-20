## ADDED Requirements

### Requirement: Save frame is reached from the preview, File → Export and a key
"Save frame as image" SHALL be in the preview's right-click menu and in File → Export, each a submenu of
sizes (full, half, and 1280×720 for a 16:9 picture larger than it), and SHALL be bound to a key
(Ctrl+Shift+E in the Own and Premiere styles, and in other styles where the key-conflict guard finds it
free) that saves at the last size used; all paths SHALL call the same command; no window outside the
registry SHALL open — the native save dialog chooses the name and the type (PNG first, JPEG), and the
last type, size and folder SHALL be remembered.
Why: UI rules 17 (paired paths), 22 (no new window), 23 (a tool remembers).

#### Scenario: Three paths, one command
- **WHEN** the frame is saved from the preview menu, from File → Export, and by Ctrl+Shift+E, each by mouse or key as a person does, twice in a row
- **THEN** each produced the same file for the same frame and size; the key used the last size; the save dialog offered PNG and JPEG with the last type first; no window outside the registry opened; the key works the second time
- **PATH** right click the preview → "Save frame as image ▸" → Half size → the save dialog with PNG selected → Save → the hint names the file → File → Export ▸ Frame as image ▸ Half size → Save → Ctrl+Shift+E → the dialog with the same folder → Save → Ctrl+Shift+E again → the dialog again
- **TEST** t4143 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `save_frame` (t4148, `src/scripts/live/save_frame.py`)
