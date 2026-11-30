## ADDED Requirements

### Requirement: Check the edit, with jumps to every finding
Edit → "Check the edit" SHALL list, without decoding, flash frames shorter than the threshold, gaps where no
picture event is active, events on missing media or with missing plugins, and events barred by the fit rule;
the render window SHALL show the same list when it opens and the export's picture findings after it; a click
on a finding SHALL move the playhead to it and select its event; "Mark all" SHALL put every finding on the ruler as a
marker of kind Check of its check, replacing that check's former ones, in one undo step; nothing SHALL be changed by itself.
Why: F-EXP-009 trick 1 — half of the mistakes are in the edit; rule 20.

#### Scenario: A flash frame and a gap found and marked
- **WHEN** an edit with a one-frame leftover after a cut and two gaps is checked from the Edit menu, the flash row clicked, then "Mark all", then Undo
- **THEN** the list shows the flash and the gaps at their times; the click puts the playhead on the leftover and selects it; "Mark all" adds a Check marker per finding and leaves the person's marker; one Undo removes them all; a file that goes missing and comes back with no edit is listed and then not
- **PATH** click "Edit" → "Check the edit" → the Diagnostics window's Edit check section lists the gaps and "Flash frame: 1 frames" at their times → click the flash row → the playhead jumps, the leftover is selected → click "Mark all" → red triangles over the findings on the ruler → Ctrl+Z → gone
- **TEST** t3909 (`src/libs/kt-model/tests/lint.rs`), t3910 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `compliance`

### Requirement: Every check has its own switch in a Compliance section
The render window SHALL list every check of the picture, the sound and the edit in a Compliance section, each with its own checkbox,
its rule and its last result; an edit or picture check that is off SHALL be neither computed nor reported, a sound check that is
off SHALL not be reported (the sound's findings ride the loudness meter's one pass); with a picture check on the card SHALL say BEFORE
the render that the frames are read on the computer, and the export SHALL then pass every frame through it so the checks measure;
"Mark" SHALL make markers of kind Check of that check only, replaced by its next run.
Why: the owner, `kkt-26.11.30.txt` line 9: "нужно по всем проверкам делать галочку в рендере отдельную типо в раздел комплаенса";
line 8: marker kinds.

#### Scenario: Two checks off, one marked twice
- **WHEN** the person turns off flashing and levels, renders, marks the black spans, edits one away and renders again
- **THEN** neither flashing nor levels is computed or listed; with black and frozen still on the card says before the render that the frames are read on the computer; after the second render the black-span markers are the remaining ones and his own markers are untouched
- **PATH** File › Render… → the Compliance card lists the checks with ticks under Edit, Picture and Sound → untick Flashing and Levels → Render → the result lists the findings of the other checks → "Mark" beside the Black row → triangles on the ruler → delete one black gap → render again → "Mark" → one triangle less, his flags stay
- **TEST** t4405 (`src/apps/kt-app/src/reach_tests.rs`), t4406 (`src/libs/kt-engine/tests/picture_check.rs`)
