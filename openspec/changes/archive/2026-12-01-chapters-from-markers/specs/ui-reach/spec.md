## ADDED Requirements

### Requirement: Chapters are made on the marker and copied where the render is set
A marker's right-click menu SHALL carry "Chapter" (a check item) and "Copy chapter list" naming its range (the
region or the whole project); a chapter marker SHALL be drawn with a chapter flag on the ruler, its name on the
time caption row. The render settings' File group SHALL show one Chapters line — the count from markers, "in the
file" (on by default), "Copy chapter list" — with the list's findings in the error style and, for a list with no
chapter at its start, the action "Add a chapter marker at the start"; the finished render SHALL say how many
chapters it wrote and offer the same Copy. Copy SHALL put the list on the clipboard and say so in the status hint.
With the render window open on a project with chapter markers and nothing moving the program SHALL request no
repaint.
Why: rules 13, 16, 17, 18, 20; Q1 (a) — Premiere and Final Cut Pro make chapters a marker kind.

#### Scenario: From markers to a copied list by mouse
- **WHEN** the harness right-clicks three markers and picks Kind › Chapter on each, one of them 7 s from the next, opens Render settings, reads the Chapters line, presses "Copy chapter list", moves the short chapter's marker 5 s later, presses Copy again, and the render finishes
- **THEN** the markers are chapters; the Chapters line reads 3 with a red finding naming the 7 s chapter at its time; the clipboard holds the list as it stands and the status line says it was copied; after the move the finding is gone and the clipboard holds the new list; the finished render says how many chapters it wrote beside the same Copy
- **PATH** right-click the marker at 0:00 → Kind › Chapter → the marker shows the chapter pennant → the same on the markers at 0:40 and 0:47 → File → Render… → the File group reads "Chapters: 3 from markers · in the file ✓ · Copy chapter list" with a red line "00:40 Chapter 2 — 7 s, YouTube needs 10 s" → click "Copy chapter list" → the status line says "Chapter list copied — chapters: 3" → the marker at 0:47 moved to 0:52 → no red line → Copy → the finished render reads "Chapters written: 3" beside Copy chapter list
- **TEST** t4367 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `chapters` (t4369)

#### Scenario: A list without a chapter at its start offers the fix as a gesture
- **WHEN** the only chapter markers stand at 0:05, 0:30 and 1:00 and the render window is opened
- **THEN** the Chapters line names "no chapter at 00:00" and offers "Add a chapter marker at the start"; pressing it adds a chapter marker "Intro" at the range's start in one undo step and the finding is gone; nothing changes until it is pressed
- **PATH** File → Render… → the File group shows the red line "No chapter at 00:00 — YouTube will not show chapters" and the button "Add a chapter marker at the start" → click it → the ruler shows a chapter flag "Intro" at 0:00 → the red line is gone → Ctrl+Z → the flag and the line come back
- **TEST** t4367 (`src/apps/kt-app/src/layout_tests.rs`)
