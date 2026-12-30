# Spec Delta

## ADDED Requirements

### Requirement: A value-axis curve is edited by points with the keyframe graph's gestures
A curve row SHALL be drawn by one curve editor: a square with both axes fixed 0..1 (the diagonal is "do
nothing" and MUST NOT move), the curves of one plugin as tabs inside ONE rectangle, the selected curve in
its colour, its points as circles. The point gestures SHALL be one module for every editor of points: a
press on a point grabs it — by the PRESS point, within a grab zone of 9 px —, a press on empty space adds a
point on the curve, a drag moves, a double-click deletes (never an end), the arrows move by 1/255. One
gesture SHALL be one undo step. The ends of a tone curve SHALL move along `x` only, the ends of an attribute
curve along `y` only; a point of a cyclic curve dragged past an edge SHALL come in at the other. The
selected point's `x` and `y` SHALL be two fields in codes 0..255. Each curve SHALL be reset alone. The
keyframe editor (`automation::draw`) SHALL keep its behaviour and SHALL take its point gestures from the
same module; a second grab constant MUST NOT exist.
Why: the card's item 221 — two editors that each kept its own gestures drifted apart; and the Lumetri
complaint that a point placed by the eyedropper cannot be grabbed.

#### Scenario: The gestures on a curve
- **PATH** open a clip's effects → add Color Curves → the square stands with the diagonal, the nine tabs above it → click on the diagonal at a quarter of the width → a point appears there, selected → drag it down → the shadows fall, the history has one step for the drag → double-click the point → it is gone, one step → press on an end of the Luma curve and drag it right → it slides along the bottom edge only → select the point again and press an arrow → it moves by one code
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`); the arrow's one-code move is walked on the real display by `scripts/live/color_curves.py`

#### Scenario: The seam of a hue curve
- **PATH** open the Hue→Hue tab → drag a point past the right edge → it comes in at the left, the curve is one line across the seam
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Reset one curve
- **PATH** move points on Luma and on Red → click "reset this curve" with Red selected → Red is the diagonal again and Luma keeps its points
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The eyedropper places points that can be grabbed at once
- **PATH** open the Hue→Sat tab → press the eyedropper and click a colour in the preview → three points stand on the curve: the centre at that hue, selected, and its two boundaries → press the centre → it is grabbed by the first press
- **TEST** t4921 (`src/apps/kt-app/src/layout_tests.rs`)
