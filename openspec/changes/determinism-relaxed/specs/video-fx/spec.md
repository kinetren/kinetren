## MODIFIED Requirements

### Requirement: The effect thumbnail is "fit and apply", and no more
A cell of an event or a morpher (a variant, a strength-axis point, a library preset) SHALL be the
frame the preview composes after the click: the project the player plays at the cursor's moment,
the candidate at the tail of the event's chain (its track soloed) or of the morpher's video patch,
composed by `frame_plan` on the offline side engine at the REFERENCE size (320×180), then shrunk
into the cell. A second path that re-creates the chain around the effect in the UI MUST NOT be
introduced. Until the composite is complete the cell SHALL show Loading — never the sample, a
source still or a partial composite. The built-in sample (held by its stored reference, with a transparent
variant) is the base only where no chain exists: the sample job is "fit and apply" of the chain on
the offline engine with `in_scale = 1`; its icon of a kind with an identity default is the first
variant; the grain of noise SHALL be pinned to the tick.
Why: the picture in the picker must coincide with what results after a click; the owner
(2026-11-14): "НИГДЕ НЕ ДОПУСТИМО чтобы эффекты накладывались мимо цепочки" — a still with
"chain + candidate" showed Datamosh's candidates over the un-moshed frame (found-defects 460).
Pixel parameters give a different strength at 96×54 and at 1080p — the reference size stays.

#### Scenario: The sample is frozen and deterministic
- **WHEN** the sample is generated twice in three sizes/modes
- **THEN** the two runs are equal byte for byte, each pattern is within `FrameTol::BILINEAR` of its stored reference (`t544_<name>`), the sizes and the alpha flag are correct
- **TEST** t544 (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: The sample feeds every class of effects
- **WHEN** a mirror on any axis, greenscreen, colour, blur/sharpen/edges/pixelate/raster are applied to the sample
- **THEN** each result differs from the input, and greenscreen produces pixels with zero alpha
- **TEST** t544b (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: Identity remains identity, the variant does not
- **WHEN** the thumbnail is computed for the identity default of a kind and for its variant with zoom
- **THEN** the default equals the fitted sample, the variant differs
- **TEST** t544c (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: A shadow requires an alpha sample
- **WHEN** DropShadow is computed on an opaque sample and on an alpha sample
- **THEN** on the opaque one — passthrough, on the alpha sample — not
- **TEST** t544d (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: The candidate goes where the click puts it
- **WHEN** a scene is made for an event on the second video track with a bypassed slot, for a missing event and for a missing morpher
- **THEN** the candidate stands at the tail of the event's chain unbypassed, only that event's track is soloed, and the missing places give no scene
- **TEST** t2554 (`src/apps/kt-app/src/fx_thumbs.rs`)

#### Scenario: A cell is the frame after the click
- **WHEN** a cell renders the candidate mirror for an event with posterize on a track with its own posterize stage
- **THEN** the cell equals, byte for byte, the offline composite of the project with mirror appended, fitted into a cell, and differs from the chain over the sample
- **TEST** t2555 (`src/apps/kt-app/src/fx_thumbs.rs`)
- **PATH** open an event's effects window, wait out the misclick guard: each cell of the gallery shows the event's frame as the preview will after that click

#### Scenario: A cell after Datamosh shows the candidate over the mosh
- **WHEN** a cell renders the candidate mirror for shot B of a cut mosh (datamosh on shot B), inside the mosh
- **THEN** the cell equals the composite after the click (the history pre-rolled) and differs from mirror over the un-moshed frame
- **TEST** t2556 (`src/apps/kt-app/src/fx_thumbs.rs`)
- **PATH** open the effects window of an event with Datamosh: the cells show "Loading" while the history is computed, then each candidate over the mosh

### Requirement: The mask rasterizer — shapes, antialiasing, feather with falloff, expansion, modes
One kt-fx function SHALL turn an ordered mask list, an affine "reference-normalized → raster px" and a
raster size into an 8-bit coverage: a rectangle (with corner roundness), an ellipse and a closed cubic
Bézier path are flattened deterministically; the inside is the nonzero winding at pixel centres; a
signed distance to the contour is computed in a band around it; one mask's coverage is a one-pixel
ramp without feather and `falloff(clamp(0.5 + d/feather))` with it (centred on the contour; falloff
linear or smoothstep), where `d` includes the expansion; then invert and opacity. Masks SHALL combine
top to bottom by the soft Boolean forms: add `a+m−am`, subtract `a(1−m)`, intersect `am`, difference
`a+m−2am`, starting from empty — or from the full frame when the first mask subtracts or intersects.
Feather and expansion are in px of the reference frame and scale with the raster, so a mask covers the
same region at every preview quality. The coverage SHALL be the same bytes run to run on one machine and
within `FrameTol::BILINEAR` of its stored reference on every platform (determinism-relaxed); a bounded memo keyed by the
static masks, the affine and the size MUST be invisible to the bytes.
Why: F-MSK-001 — feather and expansion are the classic controls; resolution invariance is why the
coordinates are normalized; determinism is invariant 11.

#### Scenario: Shapes cover their area with antialiased edges
- **WHEN** a rectangle, a rotated rectangle, a rounded rectangle, an ellipse and a Bézier path approximating a circle are rasterized without feather
- **THEN** the coverage sum equals the analytic area within 0.5 %; edge pixels take intermediate values, pixels a pixel away from the contour are 0 or 255; the Bézier circle matches the ellipse within one LSB on 99 % of pixels
- **TEST** t1266 (`src/libs/kt-fx/tests/masks.rs`)

#### Scenario: Feather, falloff, expansion and resolution
- **WHEN** a disc is rasterized with feather 0/20/80 px, both falloffs, expansion −10/+10 px, and the same mask at 1/4 and at 1/1 of the raster
- **THEN** the profile across the edge is monotonic, the 50 % level stays on the contour (moved by the expansion exactly), a wider feather is wider, smooth is steeper in the middle than linear; the 1/4 raster equals the 1/1 raster box-downsampled within 3 LSB
- **TEST** t1267 (`src/libs/kt-fx/tests/masks.rs`)

#### Scenario: The coverage is deterministic and the memo is invisible
- **WHEN** a fixed scene of masks is rasterized twice, with and without the memo
- **THEN** the coverage is within `FrameTol::BILINEAR` of its stored reference `t1269_coverage`, and the bytes are equal with and without the memo
- **TEST** t1269 (`src/libs/kt-fx/tests/masks.rs`)
