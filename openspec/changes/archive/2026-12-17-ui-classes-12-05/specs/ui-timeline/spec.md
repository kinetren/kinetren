## MODIFIED Requirements

### Requirement: A marker's note is typed at its flag and read on hover
The marker's right-click menu SHALL offer "Note…", which opens a multi-line field at the marker's
flag: Enter or a click elsewhere SHALL keep the text as one undo step, Ctrl+Enter SHALL start a new line, Esc SHALL
leave the note as it was. A marker with a note SHALL show the note glyph after its name on the time-label row, and
hovering its flag SHALL read the note in the status line and show the whole note, wrapped, under the flag.
Why: `v26.10` line 34, the owner: "a notes mechanism is needed (so one can really write multi-line text
with annotations…)"; kkt-26.12.05 lines 22 and 42 (H18, H33): "the comments in markers are very inconvenient to read", "pressing
enter applied the note. well yes, and ctrl+enter a new line" — the decision that inverts t3113's Enter.

#### Scenario: A note is typed at the flag and read on hover
- **WHEN** a marker's menu gives Note…, two lines are typed with Ctrl+Enter between them and Enter pressed; the flag is
  hovered; Note… is opened again, more is typed and Esc pressed
- **THEN** the field is multi-line, nothing is written while typing, Ctrl+Enter keeps the field open with a new line,
  Enter keeps both lines as one undo step, the note glyph is drawn, the status line reads "take 3 · warmer" and the
  whole note stands under the flag, and Esc changes nothing
- **PATH** right-click a marker's flag → Note… → a multi-line field under the flag; type two lines (Ctrl+Enter between
  them) and press Enter → the note glyph stands after the flag; hover the flag → the status line reads both lines and
  the note stands under the flag; Note… again, type more, Esc → the note as it was
- **TEST** t3113 (`src/apps/kt-app/src/layout_tests.rs`)
