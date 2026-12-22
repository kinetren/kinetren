# Spec Delta

## ADDED Requirements

### Requirement: A wheel is one control over passport rows
A plugin that declares wheels (`UiDecl.wheels`, each `WheelDecl` naming three balance rows and one level row
of its passport — `register` refuses any other) SHALL be drawn by one host control: for each wheel a disc
with a puck and a level ring, above the parameter grid. A drag on the disc SHALL move the puck RELATIVELY —
from the place it has, by the pointer's travel — and SHALL write the three balance rows with the sum 0 (the
primaries at 12, 4 and 8 o'clock: red, green, blue); a vertical drag on the ring SHALL write the level row.
The drag SHALL NOT end at the rim or at the control's edge — the pointer is captured while the button is
held — and the puck SHALL stop at the rim; with the slow modifier the travel SHALL be ×0.2. The numbers under
a wheel SHALL be the grid's own fields of the same rows (`widgets::param_row_bound`; with a live curve the
selected key), and the rows a wheel names SHALL NOT be drawn twice. One gesture SHALL be one undo step. Each
wheel SHALL be reset alone — a double-click on its disc zeroes its balance, on its ring its level, its reset
button the four — and never with the others. The wheel and the fields SHALL agree to the bit because there is
one write for both.
Why: the puck is a balance and the ring is a level in every editor that has wheels; the complaints of the
card (a puck that jumps to the pointer and stops in five millimetres; one reset wiping a whole panel) are
cured by the relative drag, the capture and the reset per wheel.

#### Scenario: The drag is relative and does not stop
- **WHEN** the pointer goes down on a disc away from the puck and travels past the rim and past the control's edge
- **THEN** the puck starts where it was, moves by the travel, stops at the rim while its angle keeps following the pointer; the three rows read the puck's weights; with the slow modifier the same travel moves a fifth; the history has one step for the drag
- **PATH** put the pointer on the Lift disc away from the puck → press and travel past the rim and on over the next window → the puck starts where it was, stops at the rim, and its angle follows the pointer; the three numbers under Lift move with it → release → the history has one step for the drag → hold the slow modifier and make the same travel → a fifth of the move
- **TEST** t4912 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Each wheel is reset alone
- **WHEN** the four wheels are moved and one wheel's disc is double-clicked, then another's reset button
- **THEN** the first wheel's three balance rows are 0 and its level stays; the second's four rows are 0; the other wheels' rows are as they were; each reset is one step
- **PATH** move all four wheels → double-click the Gain disc → only Gain's three balance numbers return to 0 and its Y stays → click the Offset wheel's reset button → its four numbers are 0 → Lift and Gamma are as they were
- **TEST** t4912 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The wheel and its fields are one write
- **WHEN** a field under a wheel is typed to a value, and then the wheel is dragged
- **THEN** the puck stands at the place of the typed rows' sum-zero part; after the drag the fields show what the wheel wrote through the same clamped, cast write; the rows are drawn once in the form
- **PATH** type 0.500 into Lift's R field → the puck stands toward red at a third of the radius → drag the puck back to the centre → the R field reads 0.000; the rows are once in the form
- **TEST** t4912 (`src/apps/kt-app/src/layout_tests.rs`)
