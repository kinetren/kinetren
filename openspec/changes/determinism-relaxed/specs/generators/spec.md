## MODIFIED Requirements

### Requirement: A title is deterministic — vendored font, pins, its own reference
The frame of a title SHALL be a pure function (parameters, W, H) without time, locale and
environment; rasterization SHALL go in a crate without GUI. The font of the frame — ONLY the
vendored one (passport `FONT-MANIFEST.txt` with sha256), the shaper and the rasterizer
move on patch releases only (`~x.y.z`), hinting is not executed, and a sixth FFmpeg library
(libass/freetype/avfilter) MUST NOT appear. A change of the font file or a shaper release that moves the title outside
`FrameTol::GEOM` SHALL mean re-storing the title's reference with an entry in the manifest; the export's reference MUST
NOT move — the scene with a title lives in its own stored frames (`t485_title_video`). Positions
SHALL be computed by the shaper (GPOS kerning, ligatures), pixels — by the rasterizer from the
same bytes; the scale is derived via `units_per_em` in one function. The sizes of
the parameters are relative (the size of the type is a fraction of the frame height, the rest are fractions of em). The system
family SHALL resolve to a concrete file whose path and bytes enter the identity of the
frame; a miss on this machine — substitution by the vendored byte-for-byte plus a visible
notification (once per family). Codepoints without a glyph SHALL be visible to the
user. The styling (plate/shadow/outline/fill) SHALL be composed by the stored `order`.
Why: Noto Sans has no legacy `kern` — without the shaper the kerning would be zero;
`PxScale` is the height, not the em; a release of the rasterizer can shift the glyphs; the stored
raster within GEOM says when it did.

#### Scenario: The rasterization anchor and the metric
- **WHEN** a title is rendered with the vendored font; the layout is computed in the ×2 frame
- **THEN** the same input gives the same bytes and the raster is within GEOM of its stored reference `t480_title` (a guard of the shaper releases and the font); the layout is exactly ×2 (the PxScale trap)
- **TEST** t480, t481 (`src/libs/kt-text/src/lib.rs`), t480 (`src/libs/kt-media/tests/title_raster.rs`)

#### Scenario: GPOS kerning and uncovered codepoints
- **WHEN** the pair "AV" and a string with a character outside the font are laid out
- **THEN** the width of the pair is less than the sum of the singles; the list of uncovered codepoints is non-empty and exact
- **TEST** t482, t483 (`src/libs/kt-text/src/lib.rs`)

#### Scenario: Styling and the order of layers
- **WHEN** the title has the plate, shadow and outline enabled in the given `order`
- **THEN** the outline does not eat the stroke of the glyph (fill on top), the shadow is a shifted blurred silhouette of one channel, the plate follows the line
- **TEST** t486 (`src/libs/kt-text/src/lib.rs`)

#### Scenario: System families and substitution
- **WHEN** a system family that is absent on the machine is requested; the list of families is polled again
- **THEN** the frame is byte-for-byte equal to the vendored one and marked "substituted"; the list is built once
- **TEST** t490, t506 (`src/libs/kt-text/src/lib.rs`)

#### Scenario: UI notices — "no glyph" and "font substituted", once
- **WHEN** the user enters a character without a glyph; the project carries a missing family and is edited many times
- **THEN** the form shows "No glyph: „…“ U+…"; the notice about the substitution is issued once per family, not on every keystroke
- **TEST** t488, t505 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A separate golden for the title
- **WHEN** a scene with a title over a solid is exported
- **THEN** the result is deterministic on one machine, within `FrameTol::GEOM` of the stored `t485_title_video` frames, preview == export; moving the values to the event did not shift the reference
- **TEST** t485, t662 (`src/libs/kt-engine/tests/title_golden.rs`), t484 (`src/libs/kt-media/src/generator.rs`)
