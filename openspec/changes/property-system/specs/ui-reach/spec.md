## ADDED Requirements

### Requirement: A binding is set from the parameter row in one gesture
Every animatable parameter row SHALL carry "Driven by…" on the row itself, fed by the model's source enumeration;
picking a source on a row without a curve SHALL create the curve with its link in the SAME undo step, and the row's
field SHALL show the resolved value at once. "Unlink" and "Curve…" SHALL stand beside it on the row and behave as
the curve block's do — one behaviour for paired ways. A row that cannot be driven SHALL show the entry with the
reason in its hint (the same words validation refuses with), never a silent grey.
Why: the owner's з6 of 2026-12-25 — "мы вроде пытались уже но результатов я особо не вижу": the one door stood in
the curve block, behind a curve created first and a graph opened; C33 (2026-12-20) says a state shows where the
person looks, and the row is where a value is edited.

#### Scenario: A link is made from a plain row and undone in one step
- **PATH** open the effects window of event A → press "Driven by…" on its Blur's radius row → pick event B's Geometry: position X → the row's field follows B as B is dragged on the preview → Ctrl+Z: no curve, no link, the field back at its number
- **WHEN** a link is set from the row of a parameter that had no curve, then undone
- **THEN** one undo step removes the curve and the link together; before the undo the radius follows the source at every frame; the picker listed events of the whole reel with their numeric properties, the asking event first
- **TEST** t5106 (`src/apps/kt-app/src/reach_tests.rs`); live scenario `bindings`

#### Scenario: A row that cannot be driven says why
- **PATH** open a track's properties window → press "Driven by…" on the track's level row → the entry stands greyed with the hint "the track's time domain is the next piece of work"; the same on a warp's rate row: "the value would be its own cause"
- **WHEN** the row menu is opened on a row whose carrier refuses curves or the link
- **THEN** the entry is visible with its reason in the hint, the model is untouched, and no error is recorded
- **TEST** t5106 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: A driven row shows its driver at itself
A parameter row whose value is driven by a link or a formula SHALL carry a quiet mark with the driver's short
caption at the row, for as long as the binding stands; the status line's hint SHALL name the full address in words;
nothing SHALL flash. The mark SHALL not move the row's width, and the mark's frames SHALL stay inside the play's
cadence (nothing at rest).
Why: C33 (2026-12-20) — "a state is shown where the person looks, for as long as it stands"; rule 13 (no new strip
for a word a row can carry); rule 33 (the words say what the person cannot see).

#### Scenario: The mark stands while the binding stands
- **PATH** bind radius (as above) → the row reads "radius ← #12 Geometry", hovering names "follows #12/geometry/pos_x" in the status line → the mouse rests elsewhere, nothing redraws → Unlink: the mark is gone, the field shows the stored value
- **WHEN** a row is driven, hovered, and left alone; then unlinked
- **THEN** the mark shows the driver's short caption; the hint names the address in words once per hover; at rest no frame is asked by the mark; after Unlink the row looks ordinary again
- **TEST** t5106 (`src/apps/kt-app/src/reach_tests.rs`), t5110 (`src/apps/kt-app/src/idle_tests.rs`)

### Requirement: The bindings of an event are listed in one place with removal
The event's effects window SHALL hold a Bindings section listing every row of the event a source drives (with the
source's address in words) and every row of the event that drives a row of another event (with the target named);
each entry SHALL offer "show" (opens that curve in its block) and "remove" (one undo step). There SHALL be no new
window and no new panel for bindings.
Why: the owner's з6 — there was no place that answers "what drives what"; rule 22 (no new windows), rule 24 (not a
copy), the з5 prohibition (nothing thrown into a random corner).

#### Scenario: The section lists, shows and removes
- **PATH** open the effects window of event A with radius bound to #12 and event A's opacity driving #19's Blur strength → open "Bindings" → two rows: "radius ← #12 Geometry: position X", "this event's opacity drives #19 Blur: strength" → press "show" on the first: the radius curve opens in its block → press "remove" on the second: one undo step, #19's strength returns to its stored value
- **WHEN** the Bindings section is opened on an event with an incoming and an outgoing binding
- **THEN** both are listed with their addresses in words; "show" opens the curve; "remove" unlinks in one undo step; an event without bindings shows the section collapsed and one line when opened
- **TEST** t5107 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: Threshold and snapshots are edited where the link is set
Where a link drives a flag, choice, text, media or colour target, the stops SHALL be editable in the curve block
under the link field: the marks of the driver's value axis and the value taken between marks, a flag edited as its
threshold. A snapshot of a non-numeric type into a numeric target SHALL be refused with its reason.
Why: the model has held `LinkStop` since R.61 with no editing place; the owner's R.61 decision covered non-numeric
values and the interface never gave them a door.

#### Scenario: A flag follows a threshold
- **PATH** bind a title's "show badge" flag to another event's Geometry zoom → the block shows the threshold table → set the mark at 1.5 → zoom crosses 1.5 on the preview: the badge appears; below it: gone
- **WHEN** a flag is bound by threshold and the driver crosses the mark
- **THEN** the flag switches at the threshold and does not flicker on equality; between marks the previous snapshot holds; a snapshot offered into a numeric target is refused with the target's type named
- **TEST** t5108 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: The row menu works during playback and costs nothing at rest
The row's "Driven by…" menu SHALL open during playback (the enumeration is built on press, never per frame); a
project with bindings SHALL pass the idle check — no frame asked at rest by the marks, the lists or the menus.
Why: rule 2 (the gate "only when paused" only for an engine invariant); the owner's rule of 2026-11-07 (the
program at rest costs nothing, and this is tested).

#### Scenario: Binding while playing, rest with bindings standing
- **PATH** play the project → open the effects window → press "Driven by…" on a row → the list opens, a source is picked, the value follows from the next frame → pause, let the mouse rest over a static place with the window open: nothing redraws
- **WHEN** a binding is set during playback and the program is then left at rest
- **THEN** the menu opens and applies mid-playback; at rest no frame is asked by the marks, the Bindings section or any menu
- **TEST** t5109 (`src/apps/kt-app/src/layout_tests.rs`), t5110 (`src/apps/kt-app/src/idle_tests.rs`)
