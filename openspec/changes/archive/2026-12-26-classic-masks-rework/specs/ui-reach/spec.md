## MODIFIED Requirements

### Requirement: Masks live where a person looks for them — one list widget in three existing places
The masks SHALL be reachable without a new window (rule 22): the event's picture masks in a "Masks"
group of the Geometry node's "Transform" form and from the preview's right-click menu (Mask →
Rectangle / Ellipse / Pen, for the selected event); an effect slot's masks in a "Masks" group under the
slot's parameters in the effects window; a track's masks in a "Masks" section of the track window. All
three SHALL be drawn by ONE widget: the tool buttons (Rectangle, Ellipse, Pen), and per mask a row with
its name, the mode as a row of four words, invert, opacity, feather with falloff, expansion, the path's stopwatch, an edit button
that selects it on the preview, reorder arrows and a delete button; the selected mask's curves below,
in the one automation widget (on a track — no stopwatch and no graph: its masks are static). Every number is a passport
field (limits from the passport, keys only by gesture). The texts SHALL exist in all five catalogs.
The ROW fits its window and carries every verb: both of its lines SHALL wrap, so at the effects window's
least width every control of a mask row — the four mode words, Invert, the stopwatch, the reorder arrows,
the delete button and every number field — lies inside the window; the name SHALL be elided by the shared
helper and SHALL rename on a double-click (a one-purpose field, Enter applies in one step, Esc cancels, a
name another mask holds is refused in the error style). The row SHALL hold the primitive's shape numbers —
Centre X/Y as a pair, Width/Height as a pair, Rotation, Roundness for a rect — the same passport fields
with the same gesture-only keying (a path and a wand gain none; the labels are the existing ones). The
tool buttons SHALL show which tool is armed (the armed one highlighted, the same state the preview's menu
arms — all four buttons from the one state; the Wand button's words and place stay wand-rework's, its state
rendering is this change's), and SHALL be disabled with a hint that says why while the owner's event is off
the playhead (a track's tools are never disabled). Falloff SHALL carry a hint.
Why: kkt-26.11.01 line 55 — "do not throw features anywhere"; the places are those of AE (the layer's
masks), Premiere (each effect's masks) and Resolve (a window on the node); rule 24 — one widget; the
owner's z7 of 2026-12-26 — "A convenient mechanism of classic masks. Right now it is a fucking mess." — the repeat
of his line 66: the row overflowed its window and clipped the delete button at a size the window allows,
the shape's numbers existed nowhere (a rectangle could be sized only by dragging, and a sliver had no
numeric cure), a mask could not be renamed while the model forbids duplicate names, the armed tool was
shown nowhere on its buttons, and the owner off the playhead armed into a blank picture
(classic-masks-rework D1, D4, D5; the wand's row words and states are wand-rework's and wand-follow D10's,
not re-worded here).

#### Scenario: An effect is limited to a mask from the effects window
- **WHEN** the effects window of an event with an effect is opened, the slot selected, its Masks group → Ellipse, a drag on the preview; invert is clicked; the feather field is dragged
- **THEN** the slot has one ellipse mask (the event's picture masks are untouched), inside it the effect, outside the plain event; invert swaps them; the feather reaches the model; the window's Cancel rolls all of it back
- **PATH** double-click the event → the effects window → click the effect's slot → under its parameters "Masks" → Ellipse → drag on the picture → the effect shows only inside the ellipse → tick "Invert" → it shows only outside → drag "Feather" → the edge softens
- **TEST** t1279 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The picture masks in the Geometry node and the track's masks
- **WHEN** the Geometry node's form is opened and its Masks group used to add a rectangle and an ellipse, the second set to subtract (scrolling the window's body down to it) and moved up; then the track window's Masks section adds a rectangle, and a curve on its feather is sent by command
- **THEN** the event has two masks in the new order with the modes; the track has one mask, its row has no stopwatch and no curve graph; the curve is refused (`TrackCurvesUnsupported`) and the model is untouched
- **PATH** effects window → the Geometry slot → "Masks" → Rectangle, drag → Ellipse, drag → in the ellipse's row the word "Subtract" → ↑ → the hole is cut first → track menu → Properties… → "Masks" → Rectangle, drag → the track is cut; its mask row has the numbers but no stopwatch
- **TEST** t1281 (`src/apps/kt-app/src/mask_tests.rs`), t1280 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: Mask texts in every catalog; the live path
- **WHEN** the catalogs are checked for the mask keys; the live scenario runs on our fixture
- **THEN** every key exists in all five catalogs (the glyphs are held by t100 over every catalog value); the live scenario draws a Bézier mask, feathers it, keys it at two ticks, inverts it and limits an effect to a mask, with a screenshot per step
- **PATH** right click on the picture → Mask → Pen → four points, close → Feather 40 → stopwatch, move the playhead, drag a point → Invert → effects window → the effect's Masks → Ellipse → drag → the effect only inside
- **TEST** t1283 (`src/apps/kt-app/src/mask_tests.rs`), live scenario `src/scripts/live/masks.py`

#### Scenario: The row fits its least window; the shape has numbers
- **WHEN** the effects window is at its least size and an event with two masks is selected; a rectangle mask's row is read; Width is typed 0.500; the stopwatch keyed, the playhead moved, Centre X typed
- **THEN** every control of both rows lies inside the window's rect (the mode words, Invert, the stopwatch, the arrows, the delete button, the number fields); the row shows Centre X/Centre Y, Width/Height, Rotation, Roundness as passport fields; the typed Width resizes the mask on the picture in one step; the typed Centre X keys at the cursor; the track's row shows the numbers with no stopwatch
- **PATH** the effects window at its least size → the Geometry slot → "Masks" → Rectangle, drag → read the row: the words, the switch, the stopwatch, the arrows, the ×, the numbers — all inside the window → type Width 0.5 → the mask half as wide → stopwatch, move the playhead, type Centre X → a key at the cursor
- **TEST** t5111, t5112 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The armed tool is on the buttons; off the playhead it is said
- **WHEN** a tool is armed from the row and the effects window is read; separately — from the preview's menu with the window open; separately — the selected event lies above the playhead and the tools are read
- **THEN** the armed tool's button is highlighted in the form whichever way armed it; the tools off the playhead are disabled with the hint that says to move the playhead over the event; the track's tools are never disabled
- **PATH** Masks → Rectangle → the form's Rectangle button lit → right click on the picture → Mask → Ellipse → the form's Ellipse lit, Rectangle dark → select an event off the playhead → the tools grey, the hover says why
- **TEST** t5120 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: A mask renames; the name is never clipped bare
- **WHEN** the row's name is double-clicked, "Face" typed, Enter pressed; again on the second mask's name with "Face" again; Esc from the field; a long name is set
- **THEN** the name applies in one step and reads in the row and at the outline's tag; the duplicate is refused in the error style; Esc restores the old name and the focus returns (a second Esc works); a long name truncates with an ellipsis, never a bare cut
- **PATH** double-click "Mask 1" → type "Face" → Enter → the row and the outline's tag read "Face" → double-click "Mask 2" → "Face" → the refusal → Esc → "Mask 2" stands → Esc again → mask editing ends
- **TEST** t5113 (`src/apps/kt-app/src/mask_tests.rs`)
