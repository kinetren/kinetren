## ADDED Requirements

### Requirement: Versions are reached from the title row, the Edit menu and the selection
With two or more versions the current version's name SHALL stand as a crumb between the project name and
the composition crumbs on the title row, and nothing SHALL be drawn for a project with one version; a
click on it SHALL open the versions (the current checked) and the verbs new, duplicate, rename, delete
(refused for the last one) and length limit; the Edit menu SHALL offer "New version from this edit" and
"New empty version"; a selection's right-click menu SHALL offer "Send to version" and "Send to version as
shared piece"; every path SHALL reach the same commands; no window SHALL be opened for any of them.
Why: UI rules 13 (an occupied row), 17 (paired paths), 20 (a version never appears by itself), 22 (no
new window).

#### Scenario: From one cut to a pair by mouse
- **WHEN** in a project with one version the person selects two events, sends them to a new version, opens it from the crumb, renames it "Short", and returns to the main version
- **THEN** no crumb before the send; after it the crumb row reads "demo › Main"; the new version holds the two events; after the rename the menu lists "Main, Short"; every item is reachable by a click with no aiming; no window outside the registry opened
- **PATH** drag a frame over two events → right click on one → "Send to version ▸ New version…" → the hint "Sent to Version 2 — click the crumb to open it", the title row reads "demo › Main" → click "Main" → the menu lists Main ✓ and Version 2 → click Version 2 → the timeline shows the two events at the playhead, the preview shows them → click the crumb → Rename… → type "Short" → Enter → the crumb reads "Short" → click it → Main → the timeline shows the full cut again
- **TEST** t4382 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `edit_versions` (t4387, `src/scripts/live/edit_versions.py`)
