# Spec Delta

## ADDED Requirements

### Requirement: Color Wheels are reached, dragged, reset and keyed in the effects window
The effect Color Wheels SHALL be added from the picker's Color category and SHALL open with its four wheels
at rest and the frame unchanged. The face SHALL stand above the parameter grid of the slot's form, in the
language of the interface (the wheel names are translated; the effect's name is the industry term), and the
status line's hint under a wheel SHALL name its gestures; there MUST NOT be a tooltip. A row of a wheel
SHALL take a key as any numeric row does, and a drag with a live curve on a row SHALL write the selected key.
Why: the card's UI rules 4, 8, 13, 17, 20; R.67 — how a state is seen, made and shown is checked by a live
scenario.

#### Scenario: The wheels from the picker
- **PATH** open a clip's effects → add Color Wheels from the Color category → the four wheels (Lift, Gamma, Gain, Offset) stand above the grid with R, G, B, Y under each, every number 0, and the frame is as it was → drag the Lift puck to the upper left → the shadows go yellow, the fields under Lift read the same balance on R, G and B → drag the Gain ring down → the frame darkens and `gain_y` reads the level → double-click the Gain disc → only Gain's balance returns to 0
- **TEST** t4912 (`src/apps/kt-app/src/layout_tests.rs`), `scripts/live/color_wheels.py`

#### Scenario: A drag past the edge and a slow drag
- **PATH** drag the Offset puck beyond the wheel's edge and on over the next window → the puck stops at the rim, its angle still follows the pointer, the numbers stop at the rows' ends → press Undo once → the whole drag is one step back → hold the slow modifier and drag Gamma's ring → the level moves a fifth of the travel
- **TEST** t4912 (`src/apps/kt-app/src/layout_tests.rs`), `scripts/live/color_wheels.py`

#### Scenario: A keyed row is written through the wheel
- **PATH** put a key on `lift_y` in the automation table → drag the Lift ring → the key under the cursor moves, not the row's base
- **TEST** t4913 (`src/apps/kt-app/src/layout_tests.rs`)
