# Spec Delta

## ADDED Requirements

### Requirement: Color Wheels grade the frame by Lift, Gamma, Gain and Offset
The video effect `color_wheels` (the family crate `src/plugins/fx-video-color`, wave W8 of F-FX-007) SHALL
have four wheels — Lift, Gamma, Gain and Offset — each three balance rows (`<wheel>_r`, `<wheel>_g`,
`<wheel>_b`: −1..1, default 0) and one level row (`<wheel>_y`: −1..1, default 0), and `lum_mix` (0..1,
default 1). The kernel SHALL compute in scene-linear light, per channel: `gain_c = max(1 + gain_c +
gain_y, 0)`, `lift_c = lift_c + lift_y`, `gamma_c = clamp(1 + gamma_c + gamma_y, 0.1, 10)`, `offset_c =
offset_c + offset_y`; then `t = lin·gain_c + lift_c·(1 − lin)`, `t = max(t, 0)^(1/gamma_c)`, `t = t +
offset_c`, where `lin` is the working space's SDR transfer as `hdr.rs` decodes a code and the output is its
code rounded once. Lift SHALL move black and not white, Gain white and not black, Gamma neither, Offset
both. With `lum_mix` the output SHALL be multiplied by `k = (Yref / Ybal)^lum_mix`, where `Ybal` is the
BT.709 luma of the reference grey (0.18 linear on all three channels) after the four wheels with their level
rows at 0: a balance keeps the grey's luma at `lum_mix = 1`, a level is never compensated. On the 8-bit path
the kernel SHALL give the GPU ONE pass with ONE table of 256 rows — the output code of each channel for each
input code — and the pass SHALL only read it: three `textureLoad`s a pixel, the alpha untouched. At the
defaults the table SHALL be the identity, made without a computation, and the effect SHALL change no byte.
In a 16-bit plan (hdr-sources-to-sdr section 5) the plugin SHALL be declared `Decl.extended`; its table SHALL
cover the encoded extended range and a value beyond white SHALL pass through the effect.
Why: the primary correction every editor has; the mathematics is the ASC CDL order in light, and one table
keeps it exact and in one pass — two passes would put the pool's 8 bits between them.

#### Scenario: The neutral is the identity
- **WHEN** a chain holds a `color_wheels` slot whose every row is at its default
- **THEN** the table is `c` on its three channels for the code `c`; every frame's bytes equal the frame without the effect; GOLDEN_VIDEO does not move
- **TEST** t4909 (`src/libs/kt-fx/tests/video_fx.rs`), t4911 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: The anchors of the four wheels
- **WHEN** only `lift_y`, only `gain_y`, only `gamma_y`, only `offset_y` is moved from 0, one at a time
- **THEN** Lift changes the table's row 0 and leaves its row 255; Gain leaves row 0 and changes row 255; Gamma leaves both; Offset changes both
- **TEST** t4909 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: A balance keeps the luma of the reference grey
- **WHEN** a wheel's puck is dragged to a colour with `lum_mix = 1`, and the same rows are set with `lum_mix = 0`
- **THEN** at `lum_mix = 1` the BT.709 luma of the table's answer to the grey (0.18 on all three channels) equals 0.18 within 1/255; at `lum_mix = 0` it does not; a level row alone is never compensated
- **TEST** t4909 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: One pass, and what the pass gives is the table
- **WHEN** a frame goes through the slot in a chain
- **THEN** the graph is one `Node::Pass` reading the picture and `Slot::Table(0)`; the frame equals the table applied by hand to each channel; two builds of one plan give one table
- **TEST** t4911 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: A value beyond white in a 16-bit plan
- **WHEN** a deep plan holds the slot with `gain_y > 0` and a source above 1.0
- **THEN** the plugin is declared `Decl.extended`, it is not an island, and the values above 1.0 come out multiplied by the gain — within `FrameTol::DEEP`
- **TEST** t4914 (`src/libs/kt-fx/tests/video_fx.rs`)
