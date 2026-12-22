# Spec Delta

## ADDED Requirements

### Requirement: A passport row may be a curve
A passport row SHALL be allowed the type `Curve { cyclic }`: its value is a list of 2..=32 points of the
unit square (`x` and `y` in 0..=1), sorted by `x`, with no two points at one `x`. A curve row SHALL NOT be a
number: it MUST NOT be drawn in the numeric grid, MUST NOT take a keyframe curve and MUST NOT take a link;
a kernel SHALL read it whole. The slot SHALL keep the points under the row's name, and a build that does not
read them SHALL keep them and write them back unchanged. The interpolation SHALL be the model's — a monotone
cubic through the points, on the ring when `cyclic` — so that the curve never overshoots its points. A
variant SHALL be able to set a curve (`UiVariant.curves`). `register` SHALL refuse a `Curve` row whose store
is not `Ref`.
Why: a colour curve is a function, not a value; today a passport knows only numbers, text, choices, media
and references, and a function of 256 codes cannot be carried by eight floats.

#### Scenario: The curve reaches the kernel whole
- **WHEN** a plugin with a curve row is asked for its table for two slots whose curves differ by one point
- **THEN** the kernel sees the two lists of points as they were set; no number stands in for a curve in the passport's values
- **TEST** t4917 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: A curve row is neither in the grid nor automated
- **WHEN** the rows of such a plugin are drawn and the automation's publication is asked for them
- **THEN** the grid holds no field of the curve row and the automation holds no curve of it
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`)
