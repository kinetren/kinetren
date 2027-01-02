## ADDED Requirements

### Requirement: One gesture is one undo step, in a window too
Every edit SHALL close its undo step at the end of the person's gesture: a released pointer button, Enter or
Tab, or the focus moving to another field. A window that edits live SHALL NOT merge its whole session into one
step; its Cancel SHALL still restore the state it opened on. This replaces every clause that made "a window's
session one history step" (effects, morpher, transition, camera, track and composition-parameter windows).

Why: the owner, kkt-26.11.29 F6 — "I press ctrl+z in the automation curves - and it fucking cancels all my
steps there".

#### Scenario: Two drags in an open effects window, one Ctrl+Z
- **PATH** Double click an event → its effects window → click the Geometry node → drag Zoom to the right, release → drag it again, release → Ctrl+Z → Zoom is the first drag's value and the window stays open → Ctrl+Z → Zoom is back at its start
- **WHEN** a field of an open effects window is dragged twice and Ctrl+Z is pressed
- **THEN** only the second drag is taken back, the window stays open, and a second Ctrl+Z takes back the first
- **TEST** t3278 (`src/apps/kt-app/src/layout_tests.rs`), live `undo_gesture`
