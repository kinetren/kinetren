## ADDED Requirements

### Requirement: A binding is set from the parameter row in one gesture
Every animatable parameter row whose carrier holds the automation widget's bind SHALL carry
the row's binding door — a small LINK button beside the value, taking no room of its own —
fed by the model's source enumeration; picking a source on a row without a curve SHALL create
the curve with its link in the SAME undo step, and the row's field SHALL show the RESOLVED
value at once (the door's document resolves the freshly made link for display — a zero the
render does not hold is a lie about the state). "Unlink" and "Curve…" SHALL stand in the door's menu and behave as the curve
block's do — one behaviour for paired ways. A carrier whose rows do not carry the widget's
bind (a track's properties, a wand-followed mask) carries no door: its refusal stays where it
has always been — loud at validation.
Why: the owner's z6 of 2026-12-25 — "we kind of already tried but I especially see no results":
the one door stood in the curve block, behind a curve created first and a graph opened; C33
(2026-12-20) says a state shows where the person looks, and the row is where a value is
edited. The door is a VISIBLE button, not a hidden gesture: the binding was invisible — the
answer is not more invisibility.

#### Scenario: A link is made from a plain row and undone in one step
- **PATH** open the effects window of event A → press the LINK button beside its Blur's radius → the picker lists this event's rows and the reel's by the model's enumeration → pick event B's Geometry: position X → the row is driven (its door now carries Unlink) → Ctrl+Z: no curve, no link, the field back at its number
- **WHEN** a link is set from the row of a parameter that had no curve, then undone
- **THEN** one undo step removes the curve and the link together; before the undo the radius follows the source; the picker offered the events of the whole reel, the asking event first
- **TEST** t5106 (`src/apps/kt-app/src/reach_tests.rs`); live scenario `bindings`

#### Scenario: The door works again after a popup of its own has closed
- **PATH** bind a row → Unlink in the same door → press the LINK button once more → the picker opens and offers the rows again
- **WHEN** the door is pressed right after a popup of its own has closed
- **THEN** the picker opens (egui holds the button's id for a moment; the person's second click opens — the live form sends it, the harness's helper repeats the gesture)
- **TEST** t5106 (`src/apps/kt-app/src/reach_tests.rs`); live scenario `bindings`

### Requirement: A driven row shows its driver at itself
A parameter row whose value is driven by a link or a formula SHALL carry a quiet mark with the driver's short
caption at the row, for as long as the binding stands; the status line's hint SHALL name the full address in words;
nothing SHALL flash. The mark SHALL not move the row's width, and the mark's frames SHALL stay inside the play's
cadence (nothing at rest).
Why: C33 (2026-12-20) — "a state is shown where the person looks, for as long as it stands"; rule 13 (no new strip
for a word a row can carry); rule 33 (the words say what the person cannot see).

#### Scenario: The mark stands while the binding stands
- **PATH** bind radius (as above) → the row reads "radius <- This event Blur 2" (the ASCII arrow the curve block also prints, truncated at the caption's own size), hovering names the address in words in the status line → the mouse rests elsewhere, nothing redraws → Unlink: the mark is gone, the field shows the stored value
- **WHEN** a row is driven, hovered, and left alone; then unlinked
- **THEN** the mark shows the driver's short caption; the hint names the address in words once per hover; at rest no frame is asked by the mark; after Unlink the row looks ordinary again
- **TEST** t5106 (`src/apps/kt-app/src/reach_tests.rs`), t5110 (`src/apps/kt-app/src/idle_tests.rs`)

### Requirement: The bindings of an event are listed in one place with removal
The event's effects window SHALL hold a Bindings section listing the event's rows a source
drives (the chain's slots, the Geometry node, the event's and the slots' masks — each with
the driver's address in words) and the rows of OTHER events whose address names this event,
each with "remove" (one undo step); the chain's, the Geometry node's IN entries carry "show"
(selects the carrier and opens its curve), and "show" is DRAWN on no other IN entry — the
masks' entries have remove without show. The generator's rows keep their own door on the
window's head. There SHALL be no new window and no new panel for bindings, and a project
without bindings SHALL show the section OPEN with one line ("no bindings") — the header's first frame keeps the fold in egui, so both branches open. The section SHALL stand with the
anchor's own form, after its masks, and SHOW at the stand size; its lists SHALL be built
only while the header stands open and cached by the model's (instance, revision) — never
per frame at rest, and not built at all with the header closed (t1914).
Why: the owner's z6 — there was no place that answers "what drives what"; rule 22 (no new
windows), rule 24 (not a copy), the z5 prohibition (nothing thrown into a random corner);
rule 33 (a button that does nothing is a lie about the state — the re-review's must-fix);
the ui-frame-cost invariant (a frame costs what is visible, not the project — the
re-review's must-fix).

#### Scenario: The section lists, shows and removes
- **PATH** open the effects window of event A with its radius bound to #3's Geometry and A's row driving #19's Blur strength → the Bindings section lists both ("Blur: radius ← 3/geometry/zoom", the OUT line "#19: Blur: strength ← …") → "Show" on the IN line: the row's carrier is selected and its curve opens in the block → "Remove" on the OUT line: one undo step, #19's strength returns to its stored value
- **WHEN** the Bindings section is opened on an event with an incoming and an outgoing binding
- **THEN** both sides are listed with their addresses in words, inside the window's body at the stand size; "show" selects the carrier and opens its curve in the block, and is drawn on no mask's entry; "remove" unlinks in one undo step; an event without bindings shows the section OPEN with one line ("no bindings") — the header's first frame keeps the fold in egui, so both branches open
- **TEST** t5107 (`src/apps/kt-app/src/reach_tests.rs`); live scenario `bindings`

### Requirement: The R.61 marks of a non-numeric target stay data until the target has a home
The threshold and snapshot marks of a link to a NON-NUMERIC target (R.61's `LinkStop`) SHALL
stay what they are today — data in the file, round-tripping, validated — and SHALL NOT be
declared editable or applied by this change: validation REFUSES a non-numeric target's curve
at storage (the generator's automatable set holds numeric `Smooth` rows alone), so there is
no door to build and nothing to apply. The change's design names the target's automatable
home as the ground the follow-up stands on.
Why: honesty about R.61's open half — the marks were decided and serialized in R.61 and never
had an application path; this change found the storage refusal and recorded it instead of
building a door to nowhere.

#### Scenario: The marks are still data, still validated
- **WHEN** a file carries a link with marks on a non-numeric target, and a project declares one on a target the passport does not automate
- **THEN** the file's marks round-trip byte for byte; the refusing project is rejected loudly with its address, as before
- **TEST** t704 (`src/libs/kt-model/tests/links.rs`)

### Requirement: The row menu works during playback and costs nothing at rest
The row's "Driven by…" menu SHALL open during playback (the enumeration is built on press, never per frame); a
project with bindings SHALL pass the idle check — no frame asked at rest by the marks, the lists or the menus.
Why: rule 2 (the gate "only when paused" only for an engine invariant); the owner's rule of 2026-11-07 (the
program at rest costs nothing, and this is tested).

#### Scenario: Binding while playing, rest with bindings standing
- **PATH** play the project → open the effects window → press the LINK button beside a value → the list opens, a source is picked, the value follows from the next frame → pause, let the mouse rest over a static place with the window open: nothing redraws
- **WHEN** a binding is set during playback and the program is then left at rest
- **THEN** the menu opens and applies mid-playback; at rest no frame is asked by the marks, the Bindings section or any menu
- **TEST** t5109 (`src/apps/kt-app/src/layout_tests.rs`), t5110 (`src/apps/kt-app/src/idle_tests.rs`)
