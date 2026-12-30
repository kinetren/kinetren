# Spec Delta

## ADDED Requirements

### Requirement: Color Curves bend the tones and select by attribute
The video effect `color_curves` (the family crate `src/plugins/fx-video-color`, wave W9 of F-FX-007) SHALL
have nine curve rows: `luma`, `red`, `green`, `blue` — tone curves whose two ends stand at `y` 0 and 1 and
slide along `x`; `hue_hue` — cyclic; and `hue_sat`, `hue_lum`, `lum_sat`, `sat_sat` — the neutral line
`y = 0.5`, a factor `2y`. The kernel SHALL evaluate the curves in f64 into ONE table of 768 rows — the four
tone maps at rows 0–255 read by the input code, the three hue functions at rows 256–511 read by the hue, the
luma and the saturation factors read by the luma and by the saturation — and SHALL give the GPU ONE pass
that reads the picture and the table. The tone stage SHALL be lookups and integer arithmetic only: the three
channels by their maps, then the scale by the luma curve in integers, the program's integer luma. The
attribute stage SHALL run in `f32` and SHALL be skipped while the five curves are at their defaults. The
order inside the pass SHALL be the tone curves, then the attribute curves. At the defaults the table SHALL be
the identity, and the effect SHALL change no byte. The hue domain SHALL be closed: a selection at red is one
bump across the seam, not two. In a 16-bit plan (hdr-sources-to-sdr section 5) the plugin SHALL be declared
`Decl.extended` and its tone maps SHALL cover the encoded extended range.
Why: the second half of the primary correction; the table is one pass and exact where it can be — the
hue's seam is the defect the card quotes in Resolve ("the curve stops at 0.00 instead of wrapping").

#### Scenario: The neutral is the identity
- **WHEN** a chain holds a `color_curves` slot whose nine curves are at their defaults
- **THEN** rows 0–255 are the identity, the attribute stage is off, every frame's bytes equal the frame without the effect; GOLDEN_VIDEO does not move
- **TEST** t4917 (`src/libs/kt-fx/tests/video_fx.rs`), t4919 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: A known curve gives its rows
- **WHEN** `luma` is set to `(0, 0), (0.25, 0.2), (0.75, 0.8), (1, 1)` and the table is built twice
- **THEN** row 64's fourth channel is 51 within one code, row 191's is 204 within one code, the three other tone maps are the identity; the two builds are equal
- **TEST** t4917 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: The attribute stage selects by hue and is off at rest
- **WHEN** `hue_sat` carries a triple at the hue of a red patch; and then the five curves are returned to their defaults
- **THEN** with the triple only the red patch's saturation falls, with the falloff of the two boundaries; at the defaults the stage is skipped and the frame equals the tone stage's alone
- **TEST** t4918 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: The seam is closed
- **WHEN** `hue_hue` carries a bump whose centre is at `x = 0.99` and whose boundaries are at 0.89 and 0.09
- **THEN** the hue rows 227..=255 and 0..=23 form one bump: continuous at the seam, and monotone on each side of the centre
- **TEST** t4924 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: A value beyond white in a 16-bit plan
- **WHEN** a deep plan holds the slot with a tone curve that lifts the top and a source above 1.0
- **THEN** the plugin is declared `Decl.extended`, it is not an island, and the values above 1.0 follow the curve — within `FrameTol::DEEP`
- **TEST** t4923 (`src/libs/kt-fx/tests/video_fx.rs`)
