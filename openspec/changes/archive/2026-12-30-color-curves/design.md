# Design: color-curves

> F-CLR-002, wave W9 of F-FX-007 (its lines are added at the apply — D8). Read at orch `685861ac`
> (2026-12-22). What the owner decided is quoted; everything else is designed here and is the reviewer's
> and the orchestrator's to change. Tests: t4915–t4924. Live: `scripts/live/color_curves.py`.

## D0. What the card said, and what the tree answers today

| The card (2026-09-07) | The tree (2026-12-22) | What the change does with it |
|---|---|---|
| "Nothing from colour correction … zero matches for `hue\|saturation\|gamma`" | `color_grade` has hue and saturation; `duotone`, `posterize`, `vignette`, `channels` — F-CLR-007 is done | The curves are the next plugin of the same family crate |
| `ParamSpec { name, min, max, default, step, unit, kind }` describes a scalar; a curve is a new kind of data inside `FxInstance` | So today, as `ParamType` of the plugin API (`src/libs/kt-plugin-api/src/lib.rs:324`): `Num`, `Flag`, `Color`, `Choice`, `Text`, `Media`, `Ref`. An effect is a plugin slot, not an enum variant | A `ParamType::Curve { cyclic }`; the slot keeps the points under the row's name (D2) |
| `KT_META_VERSION` = 4; the envelope needs v5 | A curve is a FIELD of a plugin slot; a build that does not read a field keeps it and writes it back (found-defects 49's road) | No version moves |
| "The automation widget cannot be reused — the rule needs a decision from the owner" | The spec's requirement (`openspec/specs/automation/spec.md:544`) is exact: "A window that lets you edit a value over TIME without this widget MUST NOT exist." The rule book's shorter line (`src/apps/kt-app/CLAUDE.md:773`–`:777`) says "keyframe editor" | The decision is made by reading, not by asking (D6): the keyframe editor stays one; the point gestures become one module; the rule book's line is reworded at the apply |
| The GPU has one bind group layout: three textures and a 128-byte uniform; "a LUT in a texture — a fourth slot" | Still three textures (`texture_entry`, `engine.rs:1822`) — and `color-wheels` (F-CLR-001) adds the table slot: a pass reads a plugin's table as its second texture | The table slot; one table of 768 rows (D4) |
| The eight-bit path is a property of the device; dithering must be decided before the first kernel | Sections 1–4 of `hdr-sources-to-sdr` are applied; section 5 (the 16-bit path) is not | Dither is not an effect's business (D9); the dependency is color-wheels' D1 |
| `curve_value` / `apply_fx_auto` collapse a curve into one `f64` before the executor (`project.rs:1652`) | `src/libs/kt-model/src/project.rs:5223` and `:5295` — the same, for KEYFRAME curves (`ParamCurve`, `:4848`) | A colour curve is not a keyframe curve and is not collapsed: it reaches the kernel whole |
| "A post-composite stage" is missing; a grade on the morpher lands on each clip | Unchanged (F-MPH-007); a TRACK has its own chain (`project.rs:3478`) | The curves live on a clip's or a track's chain |

The card's body is not edited: `candidate` → `in-progress`, a dated line under "What is missing".

## D1. The dependency on `hdr-sources-to-sdr`

The owner's condition (2026-12-21, kkt-26.12.20 M10): the colour cards are APPLIED after the 16-bit path. It
is the wheels' dependency and it is said whole there (`openspec/changes/color-wheels/design.md`, D1):

- **Before section 5** (tasks A): the curve row, the interpolation, the effect on the 8-bit path, the editor,
  the eyedropper, the words, the tests of the 8-bit path. Safe: no deep plan exists before hdr's 5.1–5.3, and an
  effect not declared `extended` is an island in a deep chain (hdr D12) — today's bytes.
- **After hdr's 5.4** (tasks B): `Decl.extended`; the table's deep form — the four tone maps over the encoded
  extended range (4096 rows, two-row interpolation, `FrameTol::DEEP`), the attribute stage on linear light; the
  tests on a deep plan; the eyedropper takes the SDR rendition's colour there (hdr D15).

**On F-CLR-001:** the table slot is built by `color-wheels` (its D2, tasks A.1–A.2). If this change is
applied first, those two tasks come into it as they stand; nothing else differs.

## D2. The curve row — the passport, the slot, the file

```rust
// kt_plugin_api
pub enum ParamType {
    // …
    /// A value-axis curve: points of the unit square (x and y 0..=1), 2..=32, sorted by x, interpolated by
    /// the model (a monotone cubic; on the ring when `cyclic`). Not a number: never in the numeric grid,
    /// never automated (as `Ref`); a kernel reads it whole. The slot keeps it under the row's name.
    Curve { cyclic: bool },
}
// ParamValue
Curve(Vec<[f64; 2]>),
// UiVariant — a variant may set a curve (R.53: presets set everything)
pub curves: &'static [(&'static str, &'static [[f64; 2]])],
```

- **The store.** The row's place in `PluginSlot.values` is unused (`Store::Ref`, 0.0); the points live in
  `extra` under the row's name — `extra["luma"] = [[x, y], …]` — the road of "a row this build does not read"
  (`src/libs/kt-model/src/plugin_slot.rs:34`): an older build keeps the field and writes it back unchanged.
  `PluginSlot` gets `get_curve(name)` and `set_curve(name, points)` (sorted, deduplicated by x, clamped to the
  square); `set_idx` never touches a curve row's field.
- **The hash.** `extra` is part of the slot's Debug text, which is part of `content_hash` — a curve moved
  re-renders, a slot without curves prints as it did before the type existed (t4915 holds the text).
- **The file.** The slot writes its rows in passport order; a curve row is one field of the row's name whose
  value is a flat array on one line — `luma = [0, 0, 0.25, 0.2, 0.75, 0.8, 1, 1]` in the project's text form,
  a JSON array in the doors that take JSON — omitted when the curve is its default points.
- **Who reads it.** The kernel, whole; the curve editor; a preset (`UiVariant.curves`). Not the numeric grid,
  not `automation::draw`, not a link (F-AUT-008) — a curve is not a number.
- **`register` refuses**: a `Curve` row with a non-`Ref` store; a cyclic row named as a colour channel.

## D3. The interpolation — in the model

One place: `src/libs/kt-model/src/curve.rs`, beside `curve_value` (`project.rs:5223`); in f64.

- **Monotone cubic Hermite** (Fritsch–Carlson): the tangents from the secants, limited so that the curve is
  monotone wherever the points are; at a local extremum the tangent is 0. No overshoot — a curve never makes a
  colour negative or a factor beyond its points (the reason it is not a Catmull-Rom spline).
- **Through collinear points the curve is the line** — exactly (the tangent equals the secant): the default
  `(0, 0), (1, 1)` is the identity, and the table of a default curve is the identity row by row.
- **The ends of a tone curve** (`luma`, `red`, `green`, `blue`): two points always present; the first has
  `y = 0` and `x` in `[0, 0.5]`, the last `y = 1` and `x` in `[0.5, 1]` — the black and the white point slide
  along X (the VEGAS request of the card); left of the first the curve is 0, right of the last 1.
- **The ends of an attribute curve** (`hue_sat`, `hue_lum`, `lum_sat`, `sat_sat`): two points at `x = 0` and
  `x = 1`, their `y` free; the neutral is the line `y = 0.5`.
- **A cyclic curve** (`hue_hue`): no ends; the points are on the ring — the last's next is the first — and
  the interpolation is the same on the ring: the seam at red (x = 0 ≡ 1) is closed by the TYPE. The neutral is
  the line `y = 0.5`.
- **What a point's `y` means**: for a tone curve the output code over 255; for `hue_hue` a shift in turns,
  `y − 0.5` in `[−0.5, 0.5]`; for the four factor curves a factor `2y` (`0.5` → ×1, `1` → ×2, `0` → ×0).
- **Evaluated 256 times** into the table (D4), never per pixel on the CPU.

## D4. The plugin `color_curves`

Family crate `src/plugins/fx-video-color`. `UiDecl { name: "Color Curves", category_key: "fxreg.cat.color",
keywords_key: "fxreg.kw.color_curves", variants: COLOR_CURVES_VARIANTS, .. }` — an industry term, not
translated. Variants (R.54): "S-curve" (a contrast on `luma`: `(0,0), (0.25,0.2), (0.75,0.8), (1,1)`), "Brighter
midtones" (`luma`: `(0,0), (0.5,0.58), (1,1)`), "Faded" (`luma`: `(0,0.06), (1,0.94)`) — three new keys.

- **The passport** — nine curve rows and nothing else:

  | row | cyclic | the ends | the neutral |
  |---|---|---|---|
  | `luma`, `red`, `green`, `blue` | no | slide along X, `y` 0 and 1 | the diagonal |
  | `hue_hue` | yes | none | `y = 0.5` |
  | `hue_sat`, `hue_lum`, `lum_sat`, `sat_sat` | no | at `x` 0 and 1, `y` free | `y = 0.5` |

- **The declaration.** `Decl { video_class: Some(VideoClass::Barrier), gpu: Gpu::Barrier, tables: 1, .. }`,
  `reads_time() == false`; the graph is one `Node::Pass` reading the picture and `Slot::Table(0)`.
- **The table — 768 rows, one texture** (color-wheels D2):

  | rows | read at | R | G | B | A |
  |---|---|---|---|---|---|
  | 0..=255 | the input code `c` | `red(c)` | `green(c)` | `blue(c)` | `luma(c)` — the four tone curves as codes |
  | 256..=511 | the hue `hi = round(h·255)` | `hue_hue`: a shift in turns | `hue_sat`: a factor | `hue_lum`: a factor | read at the LUMA `li`: `lum_sat`, a factor |
  | 512..=767 | the saturation `si = round(s·255)` | `sat_sat`: a factor | — | — | — |

  Every row is computed in f64 over the frozen math: a curve evaluated by the model (D3), the factors clamped.
- **The pass** (`color_curves.wgsl`), in two stages:

  1. **The tone stage — lookups and integers only.** `r, g, b` are read from rows 0–255 by the pixel's own
     codes; the integer luma of the mapped colour is the program's (`color_grade.wgsl:11`):
     `y = (77r + 150g + 29b) / 256`; the luma curve is read at `y`; every channel is scaled by `ly / y` in
     integers with round half up — `(2·c·ly + y) / (2·y)`, and 0 where `y` is 0. Integer arithmetic is exact on
     every GPU, so this stage is byte-exact by construction. (The luma curve scales the colour: it keeps the
     hue and the saturation, as a luma curve does in every editor.)
  2. **The attribute stage — `f32`, and off while at rest.** The pixel's hue, saturation (HSV) and luma are
     computed from the stage-1 colour; the shift and the four factors are read from rows 256–767; `s' =
     clamp(s·fs·ls·ss)`, `v' = clamp(v·fl)`, `h' = fract(h + dh)`; back to RGB; rounded once. While the five
     curves are at their defaults a uniform (`u[2] = 0`) skips the stage — a project that uses only the tone
     curves is byte-exact; with the stage on, the stage is within the tolerance class of the point-wise taps
     (t329's table), as every `f32` kernel is.
- **The order inside the pass is fixed**: the tone curves, then the attribute curves on their result. It is
  what the eyedropper sees: the colour on the screen is the colour the attribute curves act on (D7 says the one
  place where that is not so).
- **The neutral.** Nine default curves: rows 0–255 are the identity, the luma scale is `c` again
  (`(2cy + y)/(2y) = c` in integers), the attribute stage is off: the effect changes no byte.
- **One pass.** The pool's 8 bits are not put between the tone and the attribute stage (color-wheels D3).

**The deep form (section B).** Rows 0–255 become 4096 rows over the encoded extended range (color-wheels D4);
the attribute stage works on the linear light; the numbers are measured at B.

**The deep form as built (B.1, measured 2026-12-28 — the numbers are the contract).**

- **The past-white extension.** A tone map continues past white by the curve's own slope at the white
  point, in linear light: for the linear input `x > 1`, `out = 1 + s·(x − 1)` where `s` is the last
  segment's slope `(1 − yₙ₋₁)/(1 − xₙ₋₁)` when the white point stands at `x = 1`, and `0` when it
  stands before (the curve holds `1.0` from the white point on — its gain at white is 0). The identity
  continues as the identity (`s = 1`), so the default passes the highlights whole; the S-curve's
  `s = 0.8` lets a 1.5 highlight come back at 1.4 — "the values above 1.0 follow the curve" (the
  delta's scenario). At the black end the tone curve is `0` left of the first point, as on the 8-bit
  path. (A linear-light slope and the code-space slope are the same number at white — `enc'·dec' = 1`
  there — and the extension is cut in linear light, where the working space lives.)
- **The table.** `Decl.tables` is 2. Table 0 in the deep context: 4096 rows over the encoded extended
  range, row `r` at the code `r/4` (`0 .. 1024`), channels `[red, green, blue, luma]`, each value the
  map's ENCODED output as `f32` (unrounded; `MAX_TABLE` exactly). Above the range the last row; below
  0, row 0. Table 1, in BOTH contexts: 512 rows — the hue rows at `0..=255` (`[hue_hue, hue_sat,
  hue_lum, lum_sat]`), the saturation rows at `256..=511` (`[sat_sat, 0, 0, 0]`). Table 0 in the
  8-bit context is today's 768 rows, bit for bit. BOTH graphs bind both tables (`[Src, Table(0),
  Table(1)]`) — `check_graph` refuses a declared table no pass reads, and the 8-bit pass reads only
  binding 4, so its bytes do not move; the extra texture is 512 rows uploaded by the bytes' hash.
- **The pass** (`color_curves_deep.wgsl`, self-contained like the deep taps'): `enc` at the read, the
  tone stage on the encoded values — the two-row interpolation at the index `code·4`, the same
  integer-luma formula `(77r + 150g + 29b)/256` in `f32`, the scale `ly/y` with no round (the 8-bit
  path keeps its integer round half up) — then ONE decode to linear and the attribute stage on the
  linear light: the HSV of the decoded stage-1 colour, the hue and saturation indices as on the 8-bit
  path (`round(h·255)`, `round(s·255)`, clamped), the Luma→Sat index the linear BT.709 luma
  `0.2126R + 0.7152G + 0.0722B` scaled to codes and clamped, the saturation clamped `0..1`, the value
  factor UNCLAMPED past 1.0 (a lifted highlight scales), written linear with the alpha through.
- **The measured numbers.** Row step `1/4` code; the two-row interpolation against the exact f64 map:
  worst `0.00011` code (the S-curve over `0..1023.75`; the identity row set is collinear, its read
  EXACT for every code — the neutral passes the table bit for bit). Past `1023.75` the last row
  holds (a ≤ `0.25`-code clamp, linear-relative `8·10⁻⁴` at the top — inside `FrameTol::DEEP`). The
  whole pass against its f64 mirror: ~`10⁻⁷`; the `enc`/`dec` edges' f32 round trip ≤ `2.7·10⁻⁷`; the
  f16 store has the last word (its step at 1.4 is `3.9·10⁻⁴`). The test holds `0.002` absolute at the
  probes — the t3890 class. An SDR pixel moves within one code of the 8-bit path's result (the rows
  unrounded and the scale unrounded: ≤ 0.5 code each); the two forms are two paths, each held to its
  own class.

## D5. The curve editor

**Where.** The effects window's form of the slot, where the faces stand (`fx_editor.rs:2385`–`:2391`): the
plugin has no numeric rows, so the editor is the form's content. A new module
`src/apps/kt-app/src/curve_editor.rs`.

**One rectangle, nine tabs** (rule 13: "a second graph does not get a second strip — tabs inside one
rectangle"): Luma · R · G · B · Hue→Hue · Hue→Sat · Hue→Lum · Lum→Sat · Sat→Sat — the names from the
catalogues; the row scrolls at a narrow width and never wraps into a second strip.

**The square.** The side is the lesser of the form's width and 320 logical px; both axes are 0..1 and NEVER
rescale — a floating scale would move the diagonal, and the diagonal is "do nothing" (the card). The grid at
quarters; the diagonal faint; under the square a thin strip of the axis: the hue ring for a hue curve, a grey
ramp for luma, a saturation ramp for saturation.

**The curves drawn.** The selected tab's curve in its colour, 2 px: luma white, red, green, blue; the five
attribute curves in colours of their own, named by their tab. On a tone tab the other three tone curves are
drawn faint — the Photoshop way, to see where the channels part. A cyclic curve is drawn through the seam: the
segment from the last point to the first one one turn further.

**The points.** 4 px circles; the grab zone 9 px — the keyframe graph's (`automation.rs:29`), moved to the
shared module (D6); the selected point white with a ring, a hovered one ringed. The selected point's X and Y
are two `DragValue`s in the editor's header, in codes 0..255 — the keyboard's way to a value (rule: every
value can be typed).

**The gestures** (the base of D6, nothing of its own):
- a click on empty space adds a point ON the curve at that `x`, and selects it;
- a drag moves the selected point: `y` clamped to the square; `x` free between its neighbours — an end of a
  tone curve moves along X only, an end of an attribute curve along Y only; a point of a cyclic curve dragged
  past an edge comes in at the other;
- a double-click on a point deletes it — never an end; Delete or Backspace deletes the selected;
- the arrows move the selected point by 1/255 — the 256 levels the VEGAS users asked for (the card); Home/End
  go to the first/last point;
- one gesture is one undo step (`apply_coalesced`, `app.rs:5560`): an add, a drag, a delete, a placement by the
  eyedropper, a reset.

**Reset.** A button at the end of the tab row — "reset this curve" — returns the selected curve to its default
points; the slot's Reset, the program's, returns the nine.

**The words.** i18n ×5 (`src/apps/kt-app/i18n/`): the tab names (en Luma, R, G, B, Hue→Hue, Hue→Sat,
Hue→Lum, Lum→Sat, Sat→Sat; ru «Люма», «Кр», «Зел», «Син», «Оттенок→Оттенок», «Оттенок→Нас», «Оттенок→Ярк»,
«Ярк→Нас», «Нас→Нас» — designed, not asked), the buttons, the hint of the status line under a point and
under the eyedropper; no tooltips. The glyphs of the new labels (t100).

## D6. The point gestures are one module — and the rule's word

**What `automation::graph` has** (`src/apps/kt-app/src/automation.rs`): the grab radius `KEY_GRAB_PX = 9.0`
(`:29`: "wider than the drawing (rule 1 of the checklist)"), the hit by the nearest key inside it
(`AutoView::key_at`, `:325`), the grab by the PRESS point (`:1446`–`:1479`: "egui declares a drag when the
pointer has already moved past the threshold"), the selected key in white, a double-click's delete. These are
the gestures the card lists as what MUST be reused — "it has to be EXTRACTED from `automation.rs`, not
copied: item 221".

**The module.** `src/apps/kt-app/src/point_gestures.rs`:

```rust
/// The grab radius of a point, wider than its drawing (rule 1): one definition for every editor of points.
pub const GRAB_PX: f32 = 9.0;
/// The nearest point within the grab zone, by the PRESS point.
pub fn hit(points: &[[f32; 2]], press: Pos2, to_screen: impl Fn([f32; 2]) -> Pos2) -> Option<usize>;
/// What a press did.
pub enum Press { Point(usize), Empty { at: [f32; 2] } }
pub fn press(points: &[[f32; 2]], press: Pos2, to_screen: impl Fn([f32; 2]) -> Pos2) -> Press;
```

`automation::graph` calls `point_gestures::{hit, press}` and keeps what is its own (the frame grid, the time
axis, the value window); `curve_editor` calls the same two. The keyframe editor's looks and behaviour do not
change — one commit moves the code, and t691/t693 (the one-widget guard) stay green; t4922 reads the sources:
`GRAB_PX` is defined once and both editors call the module.

**The rule's word.** `src/apps/kt-app/CLAUDE.md:773`–`:777` today: "The curves are drawn by ONE widget —
`automation::draw` (graph ↔ table). No effect may have its own keyframe editor". At the apply it says: "The
KEYFRAME curves are drawn by ONE widget — `automation::draw`. No effect may have its own KEYFRAME editor. A
value-axis curve (a colour curve) is drawn by the curve editor, which takes its point gestures from the same
module." The spec's requirement does not change: it already says "a value over time". So the owner is not
asked: the decision was in his own text.

## D7. The eyedropper and the triple

**The control** is the program's: `crate::eyedropper::button(ui, id, probe) -> Option<[u8; 3]>`
(`src/apps/kt-app/src/eyedropper.rs`), at the left of the tab row. It reads the SCREEN under the pointer
(ui-controls, "A colour is taken from the screen with the eyedropper"), armed by a drag out of the button too.

**What a pick places:**
- **On a tone tab** (Luma, R, G, B): a point on EACH of the four curves at the picked colour's value — the
  integer luma on `luma`, the code on `red`, `green`, `blue` — with `y` equal to the curve's value there: the
  picture does not change until the point is dragged (FCP's and Resolve's way). The point of the active tab is
  selected.
- **On an attribute tab**: a TRIPLE — the centre at the picked colour's hue, luma or saturation with `y` equal
  to the curve's value there (selected), and two boundaries at ±0.1 (wrapped around for hue) with the neutral
  `y = 0.5`, placed only where the curve has no point within 0.02. The boundaries are the softness of the
  selection, on the curve, dragged like any point — the card's "mandatory" falloff, with no second place for
  one value (rule 17).
- **All the points are grabbable at once** — the Lumetri complaint of the card ("the point cannot be grabbed
  with the mouse"): the 9 px zone counts from the point's centre, and the selected point is the one just placed.
- One pick is one undo step.

**Where it is honest and where it is not.** The picked colour is the colour on the screen: after every effect
of the chain, this one included. With `hue_hue` at work the hue the curve acts on is not the hue on the screen,
and the point lands one shift away from where that colour is now. It is written in the status line's hint
while the picker is armed on the Hue tabs ("the hue is taken from the picture as shown"), and the cure — a pick
from the effect's INPUT — is not in this change (D11).

## D8. The catalogue — wave W9, added at the apply

The rule (`openspec/specs/video-fx/spec.md:386`): a new kind arrives only through a wave. The wave's three
lines are not in this propose: t980 holds a frozen copy that is red only while no ninth wave exists
(`src/apps/kt-cli/tests/fx_catalogue.rs:449`: "Bump mapping → wave W9" must say "names wave W9, which the
Verdict list does not have"); a propose may be merged and built. They are added by the change's first commit
of the apply, in one commit with that line of the test:

- the note `docs/features/fx/catalogue/market-catalogue-and-waves.md` — the market row (after the wheels')
  and the Verdict's item; `openspec/specs/video-fx/design.md` D2 — the block after W8's. The three lines,
  word for word as the apply adds them:

  ```text
  | Primary colour: curves | Resolve: Custom Curves and Hue vs Hue / Sat / Lum, Lum vs Sat, Sat vs Sat; Premiere: Lumetri Curves; FCP: Color Curves and Hue/Saturation Curves `[NOT VERIFIED]` (the five editors' table is F-CLR-002's) | `color_grade` (brightness, contrast, saturation, hue — F-CLR-007, done); no curves | wave W9 |

  9. **W9 — Primary colour: curves** (appended with W8, by the same decision): Luma, R, G and B curves and
     the five by-attribute curves as one plugin — a curve is a row of the passport, edited by one curve
     editor. Depends on F-CLR-002, F-CLR-001.

  **W9 — Primary colour: curves** (`src/plugins/fx-video-color`;
  capabilities `video-fx`, `plugins` and `ui-controls`; depends on F-CLR-002, F-CLR-001; opened as
  the change color-curves):
  - `color_curves` (B): Luma, R, G and B curves and the five by-attribute curves as ONE pass through one
    1D table of 768 rows the kernel builds from the curve rows — the table slot of W8; a curve is a row of
    the passport (a new passport type), edited by one curve editor over the keyframe graph's point gestures.
  ```

- the test: `fx_catalogue.rs:449` — `"wave W9"` and its culprit become `"wave W99"`.
- the note's "Our catalogue" lists: 36 → 37 (t978).
- **the order of the two waves.** W9's block names W8 ("the table slot of W8"), and a wave may name only a
  wave ranked before it: W8's three lines (`color-wheels`'s commit) MUST be in the tree first — that change
  merged, or, when this change goes first, its lines in the same commit (task 0.4; the lists then 35 → 36).

**Checked now, on a copy.** The three lines were put into copies of the two files and the port of the guard
(`/tmp/mosh-zcode/clr/catalogue_guard.py`) was run on them: t979, t981, t982, t983 rc 0; t980's frozen copy
"wave W9" turned NOT red — the found-defect 1306 shown — and red again with the test's line moved to W99;
without W8 in the tree t982 is red (`W9 names W8, which is not a wave`). The Rust test itself is not run: no
builds in this order.

## D9. The decisions, and what is not here

- **Dithering: not in the effect.** One effect rounds once, at its own output; the bands the card quotes are
  the PATH's — 8 bits between effects and at the encode. The place to dither is the 8-bit encode of the display
  and of the export, after hdr's section 5, with the counter-based noise (R.29): a decision of that change or
  of one after it. The decision the card asked for before the first kernel is made: no dither in a curve.
- **The lines at 16 and 235** (the VEGAS request): not here — the working space is full range 0..255, and the
  lines would say what is not true.
- **Export to LUT** (the VEGAS request): not here — the table IS the LUT; F-CLR-004 takes the export.
- **A keyframe type on a curve's point**: there is none — a colour curve's point has no Linear/Hold (the
  VEGAS confusion of the card); the interpolation is the curve's, not the point's.
- **Point types of its own** (corner, smooth): not here — the monotone cubic only; a corner is made by two
  points close together. A Revision if the live check asks for it.
- **The pick from the effect's input** (D7's limit), **more than three variants**, **the scopes** (F-CLR-005),
  **a grade on the composite** (F-MPH-007): not here.

## D10. Determinism, cost, the class walk, the tests

- **Invariant 11.** The table is a pure function of the curve rows in f64; the tone stage is lookups and
  integers — exact on every GPU; the attribute stage is `f32` within its tolerance class, and off at rest; the
  neutral changes no byte.
- **Invariant 12.** The table is built when the plan is built — when a point moves, not per frame; the editor
  repaints while a drag moves, as any dragger.
- **The class walk:**
  1. *"An editor of points with its own hit test"* — `automation::graph` (the keyframe editor), the mask
     editor's Bézier points (F-MSK-002…: researched, not built), the curve editor. The base is extracted once
     (D6); the mask editor takes it when it is built — written into its card's line at this change's close.
  2. *"A value that is not a number inside a slot"* — `ParamType::{Text, Media, Ref, Choice}` keep their
     value by key or by role; a curve is the fifth. The members were read: each has its own accessor and none
     goes through the numeric grid — the curve follows `Ref`'s road. No row.
  3. *"A negative copy proved red by a value that is free today"* — found-defects 1306 (on
     `f-clr-001-propose`); this change's 0.3 cures its nearest member.
- **The tests** (numbers reserved):

  | test | where | what it holds |
  |---|---|---|
  | t4915 | `src/libs/kt-model/tests/plugin_format.rs` | a curve row: the type, the storage under the row's name, the file form on one line, the round trip, the Debug text of a slot without curves unchanged |
  | t4916 | `src/libs/kt-model/tests/curve_points.rs` | the interpolation: collinear points give the line; monotone between monotone points, no overshoot at an extremum; the ends of a tone curve slide along X; the seam of a cyclic curve — continuous and monotone across 0/1 |
  | t4917 | `src/libs/kt-fx/tests/video_fx.rs` | the table: the identity at the defaults; a known curve gives its rows within one code; the 768 layout (the four tone maps, the hue rows, the luma and saturation factors); two builds equal |
  | t4918 | `src/libs/kt-fx/tests/video_fx.rs` | the attribute stage: Hue vs Sat mutes only the selected hue, the falloff is the triple's boundaries; the luma integer scale; the stage off at rest |
  | t4919 | `src/libs/kt-engine/tests/fx.rs` | the slot in a chain: one pass; the frame equals the table applied by hand; the neutral is today's bytes; GOLDEN_VIDEO untouched |
  | t4920 | `src/apps/kt-app/src/layout_tests.rs` | the editor: a click adds, a drag moves, a double-click deletes, the grab zone, the ends' one axis, the arrows' 1/255, one undo step a gesture, reset per curve, the words in five catalogues |
  | t4921 | `src/apps/kt-app/src/layout_tests.rs` | the eyedropper: a triple on an attribute curve and four points on the tone curves; the placed point is grabbed by the first press |
  | t4922 | `src/apps/kt-app/src/reach_tests.rs` | the base is one: `GRAB_PX` once, both editors call `point_gestures` |
  | t4923 | `src/libs/kt-fx/tests/video_fx.rs` | the deep form after hdr's 5.4 |
  | t4924 | `src/libs/kt-fx/tests/video_fx.rs` | the hue table across the seam: a selection at red is one bump, not two half-bumps |

  and the live scenario `scripts/live/color_curves.py` (its PATH in `ui-reach`).

## The UI checklist of kt-app — answered here, held at the apply

Walked at the apply's review with the running window; the decisions taken here: the editor is fitted into the
form and takes no new panel (rules 8, 13); the diagonal never moves (the axes are fixed); a point is grabbed
the first time (rule 1: 9 px, the keyframe graph's); no labels "R:", "G:" — the colour of the line is the label
(rule 9); one undo step a gesture; no tooltips — the hint in the status line; the names in five catalogues.
