# Design: color-wheels

> F-CLR-001, wave W8 of F-FX-007. Read at orch `685861ac` (2026-12-22). What the owner decided is
> quoted; everything else is designed here and is the reviewer's and the orchestrator's to change.
> Tests: t4907–t4914. Live: `scripts/live/color_wheels.py`. Rows: 1306.

## D0. What the card said, and what the tree answers today

The card was written on 2026-09-07 against the tree of that day. Read line by line against orch
`685861ac`, its "What gets in the way" stands in six places and is behind the tree in three:

| The card (2026-09-07) | The tree (2026-12-22) | What the change does with it |
|---|---|---|
| An effect is a variant of the typed enum `FxInstance` with `params_for!`; an old build refuses the whole project (item 12) | An effect is a PLUGIN: a `Manifest` in a family crate (`src/libs/kt-plugin-api/src/lib.rs`), the slot is `PluginSlot { family, id, values, extra }` (`src/libs/kt-model/src/plugin_slot.rs:23`); a build without the plugin keeps the slot's bytes and writes them back (`plugin_missing.rs`) | No format change, no version. The wheels are a plugin of `src/plugins/fx-video-color` |
| "The scalar code, AVX2 and WGSL compute the same thing byte for byte"; the table is the way around `pow()` parity | Video kernels run on the GPU only (`src/libs/kt-fx/AGENTS.md:96`: SIMD is audio's). The three-executor parity is gone | The table stays, for two other reasons: a pass has no room for seventeen numbers (D2), and a table is exact where a formula on the GPU is within a tolerance (D4) |
| "We do not know WHAT our RGB means" — the matrix is lost at decode (item 2) | Read: `source-colour-matrix` (archived 2026-11-17) reads the source's matrix and range; `hdr-sources-to-sdr` sections 1–4 bring the transfer (`src/libs/kt-ffmpeg/src/hdr.rs`) | Nothing to do; the kernel takes the working space's transfer from `hdr.rs` (D4) |
| "There is no effect that changes the tone or colour of the frame" | `color_grade` (brightness, contrast, saturation, hue), `duotone`, `posterize` — F-CLR-007 is done | They stay. None of them balances a shot or lifts shadows alone: that is the wheels |
| `BurstKind::PostFxVideo { quality, fx_hash }`: any wheel move throws away the stock (item 4) | The kind is gone. What stays: an effect's frames are memoized by the chain's content, and a drag moves it — as for every effect | Nothing new is built: the drag writes the rows, the program re-renders the frame under the cursor first, as it does for a slider |
| A grade on a morpher is not an adjustment clip (item 5, F-MPH-007) | Unchanged: F-MPH-007 is `researched`. A TRACK has its own chain today (`fx`, `fx_bypass`, `fx_off`, `fx_auto`, `fx_in` — `src/libs/kt-model/src/project.rs:3478`), which is the "everything" place | The wheels live on a clip's chain or a track's; the composite's grade is F-MPH-007's decision |
| "The wheel is the first real 2D control" (item 6) | Still true. Three faces are drawn above the grid by a `match p.id` — `eq_graph`, `band_graph`, `deck_face` (`src/apps/kt-app/src/fx_editor.rs:2385`); `UiDecl.handles` declares preview handles by type (`lib.rs:1126`) | The wheels are DECLARED by the plugin (`UiDecl.wheels`) and drawn by one host control (D6) — the road of the handles |
| Dithering by the counter-based noise of `kt-fx/src/video.rs` | The noise is a plugin of its own; the table rounds once, at its own output | Not needed: one effect, one rounding |
| Size L; "first a separate note and work on bit depth and colour management, then the wheels" | F-CLR-009 is half applied (the 8-bit half); F-CLR-008 (`researched`) is not ordered | The owner's condition becomes the order of the apply (D1) |

The card's body is not edited: `candidate` → `in-progress`, a dated line under "What is missing".

## D1. The dependency on `hdr-sources-to-sdr` — and what can be applied before it

**The owner's words (2026-12-21, kkt-26.12.20 M10, "v.2. open it"):** the cards of priority A open as
changes without a change of the card; the colour ones are APPLIED after the 16-bit path of
`hdr-sources-to-sdr` — its section 5 (tasks 5.1–5.6: `Precision`, the deep forms in the pool, `Decl.extended`
and the island, the tone-mapped display, the export).

**Why the condition is right for the wheels.** `hdr-sources-to-sdr` D12: in a 16-bit plan the working
space is scene-linear BT.2020 in `Rgba16Float`, 1.0 = 203 cd/m², the project's peak 1000 cd/m²; an effect
that goes beyond white declares `Decl.extended` and runs in the deep chain on `enc(x)`; everything else is
an island (`to_sdr` → its 8-bit passes → `from_sdr`) and a chain row marks "8-bit". The wheels MOVE white:
`gain_y > 0` makes values above 1.0. In an island those values would be clamped at `to_sdr` — a highlight
pulled up by Gain would come back flat. So the wheels are an `extended` effect, and `Decl.extended` is
built by hdr's task 5.4 (which names "gain-like taps" for its list). That is the whole dependency: one
declaration and the table's deep form.

**The two halves.**

- **A — before section 5** (tasks A): the table slot, the effect on the 8-bit path, the face, the words,
  the tests of the 8-bit path. It is safe before section 5 because no deep plan exists before hdr's 5.1–5.3:
  every `FramePlan` is 8-bit, and when the deep plans come, an effect not yet declared `extended` is an
  island by hdr's D12 — the bytes of today. Nothing of A is thrown away by B.
- **B — after hdr's 5.4** (tasks B): the declaration `Decl.extended`; the table's deep form — over the
  encoded extended range, its length and its error measured at B and written into this design (D4 says the
  form it takes); the tests on a deep plan; the face on a deep plan.

**What the 8-bit half does and does not promise.** Inside the effect nothing is lost: the table maps a code
to a code in f64 and the GPU only reads it. The joints BETWEEN effects stay 8-bit (`pool::FORMAT =
Rgba8Uint`) until the deep path — that is hdr's work, not this change's, and it is why the owner put the
apply after section 5. A grade on the 8-bit path looks right on the frame and bands on a steep sky exactly
as every 8-bit effect does today.

**For the orchestrator:** A may be applied and merged before section 5; B follows 5.4. Or the whole after
section 5. The recommendation is A first: it is self-contained, and section 5 is large.

## D2. The table slot — the plugin API's extension

Today a pass of a barrier's GPU graph has three textures (`Node::Pass { inputs: [Slot; 3] }`, `Slot::{Src,
Prev, Saved, In, None}` — `src/libs/kt-plugin-api/src/barrier.rs:81`) and eight floats; a point-wise tap
"reads only its arguments — no texture, no host uniform `P`" (`src/libs/kt-plugin-api/src/lib.rs:1602`) and
has no way to hold a function of 256 codes. The wheels need seventeen numbers or one function.

```rust
// kt_plugin_api::Decl
/// How many 1D tables the plugin brings; 0 — none (every plugin today).
pub tables: u8,
/// The most rows a table has.
pub const MAX_TABLE: usize = 4096;

// kt_plugin_api::barrier
pub enum Slot { Src, Prev, Saved(u8), In(u8), /* NEW */ Table(u8), None }

pub trait BarrierKernel {
    // …
    /// The table `i` (`i < Decl.tables`) for these passport values: rows of four `f32`, computed in f64
    /// over the frozen math; 1..=MAX_TABLE rows, the same count for one plan.
    fn table(&self, i: u8, values: &[f64], cx: &GpuCtx) -> Vec<[f32; 4]>;
}
```

- **Who asks, when.** kt-engine asks the kernel's tables when it builds the chain's GPU graph — the
  moment `slot.plugin()?.barrier()` is read today (`src/libs/kt-fx/src/video.rs:74`), i.e. when the plan is
  built, which is when the slot's content hash moved. The rows travel with the graph to kt-gpu.
- **What kt-gpu does.** One `Rgba32Float` texture `L×1` a table, `texture_2d<f32>` in the layout, read by
  `textureLoad` only (no sampler: float textures are bindable everywhere wgpu runs, filterable not
  everywhere — and a table must not be filtered). `engine.rs`'s `pick` (`src/libs/kt-gpu/src/engine.rs:4602`)
  gets the arm `Slot::Table(i)`. The texture lives as long as the plan; a table whose bytes did not change
  is not uploaded again (the hash of its bytes is the key).
- **What the registry refuses** (`check_graph`, `barrier.rs:168`): a pass reading `Table(i)` with `i ≥
  Decl.tables`; a declared table no pass reads; a kernel whose `table(i, …)` returns 0 rows or more than
  `MAX_TABLE`, or two counts for one values-and-plan.
- **Why `f32` rows and not bytes.** One form serves both paths: on the 8-bit path the kernel stores whole
  codes in `f32` (0..255 is exact), on the deep path it stores the encoded extended values. `Rgba8Uint`
  would do for the wheels today and nothing for the curves' factors tomorrow.
- **Invariant 11.** The table is a pure function of the passport values and the plan, in f64 over the frozen
  math — the same values give the same rows on every machine; `textureLoad` returns the bits that were
  uploaded; the pass rounds once. No tolerance class is needed for a lookup.
- **Invariant 12.** Built at the plan's build — a drag, not a frame. 256 rows × about twenty `f64` operations.
- **What does not change.** A plugin with `tables: 0` (every one today): the same graph, the same bind
  group, no texture. The layout gains one texture entry per table slot only for pipes whose graph names
  one (the three entries are the same `texture_entry` — `engine.rs:1822`); a pipe without a table binds the
  1×1 stub as today.
- **Later through the same door:** the curves' nine functions (F-CLR-002, one table of 768 rows), the LUTs
  (F-CLR-004), a wasm or OFX plugin's table.

## D3. The plugin `color_wheels`

Family crate `src/plugins/fx-video-color` (with `color_grade`, `duotone`, `posterize`, `vignette`).

- **The manifest.** `id: "color_wheels"`, `media: Media::VideoFx`; `UiDecl { name: "Color Wheels",
  category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.color_wheels", variants: COLOR_WHEELS_VARIANTS,
  wheels: WHEELS, .. }` — the name is an industry term and is not translated (t48). Variants (R.54 — an empty
  list is a forgotten entry, t543): "Warm" and "Cool" (the existing keys `fxreg.var.warm`, `fxreg.var.cool`)
  and "Faded" (a new key): sets of rows only.
- **The passport** — seventeen smooth numbers, `ParamSpec::num`, by wheel so that a wheel's four stand
  together:

  | wheel | the balance rows (−1..1, step 0.001, default 0) | the level row (−1..1, step 0.001, default 0) |
  |---|---|---|
  | Lift | `lift_r`, `lift_g`, `lift_b` | `lift_y` |
  | Gamma | `gamma_r`, `gamma_g`, `gamma_b` | `gamma_y` |
  | Gain | `gain_r`, `gain_g`, `gain_b` | `gain_y` |
  | Offset | `offset_r`, `offset_g`, `offset_b` | `offset_y` |

  and `lum_mix` (0..1, step 0.01, default 1). The stores are `color_grade`'s (`f32_row(true)`): the rows a
  new slot leaves at their defaults are omitted in the file.
- **The declaration.** `Decl { video_class: Some(VideoClass::Barrier), gpu: Gpu::Barrier, tables: 1, .. }`
  and `reads_time() == false`. The class is Barrier, not PointWise: the wheels are point-wise by nature but
  own a pass (they read a texture, so they cannot fuse into a neighbour's tap), and the chain treats them as
  a barrier — an own pass, no fusion.
- **The graph.** One node: `Node::Pass { shader: 0, inputs: [Slot::Prev, Slot::Table(0), Slot::None], u:
  [w, h, 0, 0, 0, 0, 0, 0], f: [0.0; 8] }`. The alpha passes untouched (`AlphaRel::Preserves`).
- **The pass** (`color_wheels.wgsl`), whole:

  ```wgsl
  @fragment fn main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<u32> {
      let px = textureLoad(T0, vec2<i32>(p.xy), 0);
      let r = textureLoad(T1, vec2<i32>(i32(px.r), 0), 0).r;
      let g = textureLoad(T1, vec2<i32>(i32(px.g), 0), 0).g;
      let b = textureLoad(T1, vec2<i32>(i32(px.b), 0), 0).b;
      return vec4<u32>(u32(r + 0.5), u32(g + 0.5), u32(b + 0.5), px.a);
  }
  ```

  Three reads a pixel, no arithmetic that can differ between machines. (The names of the bindings and the
  entry point follow the barrier pipes' existing form — the executor copies it from `vignette_out.wgsl`.)
- **Why one pass.** Two passes of one effect would put the pool's 8 bits BETWEEN them (`engine.rs:4602`: a
  pass reads the previous node's output, `Rgba8Uint`): Lift's result rounded before Gamma is applied — a
  joint inside one grade. One pass, one rounding.

## D4. The mathematics (the 8-bit path)

All in f64 over the frozen math, one place in the plugin crate (`kt_plugin_api::math`, as `posterize` does).

- **The working space's transfer**, one definition: `lin(c) = (c / 255)^2.4` — the power `hdr.rs` decodes
  an SDR code with (`Path::Sdr => table(&|e| pow(e, 2.4))`, `src/libs/kt-ffmpeg/src/hdr.rs:211`); the code of a
  linear value is its inverse, rounded once and clamped: `enc(l) = round(255 · l^(1/2.4))` (`hdr.rs:102` —
  "the 8-bit code of a linear value").
- **The luma** is BT.709's in linear light: `Y = 0.2126·R + 0.7152·G + 0.0722·B` (`hdr.rs:77`).
- **A wheel's rows to a channel's numbers** (`c` ∈ {r, g, b}; the balance row `<w>_c`, the level `<w>_y`):
  - `gain_c = max(1 + <gain>_c + gain_y, 0)`
  - `lift_c = <lift>_c + lift_y`
  - `gamma_c = clamp(1 + <gamma>_c + gamma_y, 0.1, 10)`
  - `offset_c = <offset>_c + offset_y`
- **The channel's function**, in scene-linear light, in the ASC CDL order:
  `t = lin·gain_c + lift_c·(1 − lin)`; `t = max(t, 0)^(1/gamma_c)`; `t = t + offset_c`.
- **The anchors** — the card's trick 2, held by a test: Lift moves black (`f(0) = lift_c`) and not white
  (`f(1) = gain_c` with `lift·0`); Gain moves white and not black; Gamma neither (`0^a = 0`, `1^a = 1`);
  Offset both.
- **The luma compensation** multiplies the output by `k` (D5): `out_c = enc(k · t_c)`.
- **The table**: `T[c] = (out_r(lin(c)), out_g(lin(c)), out_b(lin(c)), 1.0)` for `c` in 0..=255 — the first
  channel is what the input code `c` of the RED channel becomes, the second of the green, the third of the
  blue; the pass reads row `in.r` for red, row `in.g` for green, row `in.b` for blue (D3).
- **The neutral.** When every row is at its default the kernel returns the identity — `T[c] = (c, c, c,
  1.0)` — without computing a power: the effect at its defaults changes no byte by construction, whatever
  the machine's `libm` (item 228; GOLDEN_VIDEO untouched). One power round trip (`enc(lin(c)) = c`) would
  hold too — the error is below `2⁻⁴⁰` — but it would hold by arithmetic, not by construction.
- **A chain is not a function composition on the GPU**: two `color_wheels` in a chain are two passes, two
  tables, the pool's 8 bits between them — the known joint, not this change's.

**The deep form (section B, after hdr's 5.4).** The plan is deep: the table's rows are over the encoded
extended range of `enc(x) = sign(x)·|x|^(1/2.4)·255` (hdr D12: "with no ceiling"): `N` rows for the codes
`0..=1024` (the linear 28.1; the project peak of 1000 cd/m² is the code 495.5, 1.0 is 255), `N = 4096`; a
row is `enc(k·t(decode(code)))` as `f32`; the pass reads two rows and interpolates in `f32` — inside
`FrameTol::DEEP`. `N` and the error are measured at B and written here before the test t4914 is written.
Values below 0 are 0; above the range the last row.

## D5. The luma compensation — `lum_mix`

**The complaint it answers** (the card, "What users say"): a drag of a wheel toward a colour also changes
the brightness — the picture brightens when the person only wanted it warmer. Resolve's answer is Lum Mix.

**The decision: the compensation is measured once, on the reference grey.** The reference is the scene-linear
grey of the working space — 0.18 on all three channels. `Ybal` is its BT.709 luma after the four wheels
applied WITH THEIR LEVEL ROWS AT 0 (the balance only); `k = (0.18 / Ybal)^lum_mix`. So:

- `lum_mix = 1` (the default): a pure balance keeps the grey's luma — for greys exactly, for saturated
  colours nearly (their luma is not what the eye judges).
- `lum_mix = 0`: no compensation (a drag changes the brightness too).
- A level (a Y row) is never compensated: the levels are what changes the brightness on purpose. `Ybal = 0`
  (a balance that kills the grey — only by extreme rows) gives `k = 1`.

**Why not per pixel.** Resolve compensates per pixel: `out = f(x)·(Y(x)/Ybal(x))^lum_mix`. That needs the
linear decode of every pixel and its balance-only transform at the pass — two tables and about ten `f32`
operations a pixel, on both paths — where the grey form keeps one table and three reads. The grey form is
exact where it matters (a neutral ramp stays neutral in luma) and costs nothing. The per-pixel form is
written here for a Revision by the owner's or the reviewer's word: `Decl.tables = 2`, the second table the
balance-only transform in linear light, the pass computes `Y` of both and the scale.

## D6. The face — the wheels' control

**Where.** In the effects window's form of the slot, ABOVE the parameter grid — the seam the deck face
takes (`src/apps/kt-app/src/fx_editor.rs:2390`: `if crate::deck_face::is_deck(f) { ch |=
crate::deck_face::draw(ui, f, bind.as_deref_mut(), pubc); }`). A new module `src/apps/kt-app/src/
wheels_face.rs`, called from the next line of that seam. The fields remain under the wheels (R.48, item 347:
"the graph complements them, it does not replace them").

**Declared, not matched.** The three older faces are switched by `f.tag() == "eq"`, `is_band_split(f)`,
`is_deck(f)` — a widget per effect. The wheels take the road of the handles ("handles from types, not a
widget per effect", preview-canvas-and-gizmos D3 — `UiDecl.handles`, `lib.rs:1126`):

```rust
// kt_plugin_api
pub struct WheelDecl {
    /// The catalog key of the wheel's name (translated: Lift, Gamma, Gain, Offset).
    pub name_key: &'static str,
    /// The three balance rows of the passport; `register` refuses a name that is not a smooth number.
    pub balance: [&'static str; 3],
    /// The level row.
    pub level: &'static str,
}
// UiDecl
pub wheels: &'static [WheelDecl],
```

`register` refuses a `WheelDecl` whose rows are missing or not smooth numbers. The host draws the face for
any plugin with a non-empty `wheels`; the grid's skip list is made from the declaration (the twelve balance
rows and the four level rows), not from a `match p.id`.

**One wheel.** A disc of radius 36 logical px (four across the form from 560 logical px; two by two below
that — the form wraps, nothing is squeezed). The ring of the disc is the hue circle built from the same three
primaries: red at 12 o'clock, green at 4, blue at 8; yellow, cyan and magenta between. The puck stands where
the current balance points. Around the disc a thin level ring: filled from its centre notch up for `+y`,
down for `−y`. Under the disc, four compact fields — R, G, B, Y — `widgets::param_row_bound` of the same
passport rows (the rule book `src/apps/kt-app/AGENTS.md:659`: a numeric effect parameter is drawn only by
`param_row`/`params_grid`; a live curve's SELECTED key is edited, as in the grid). A small reset button at
the wheel's corner.

**The map of the disc** (a pure function of the plugin crate, so that it is tested without a window):

- the pointer's place in the disc: an angle φ (0 at 12 o'clock, clockwise) and a radius ρ ≤ 1;
- the three weights `w_c(φ) = cos(φ − φ_c) − mean` at `φ_r = 0°`, `φ_g = 120°`, `φ_b = 240°` (the mean of
  three cosines 120° apart is 0, so the weights sum to 0 by construction);
- the balance rows get `ρ · w_c · S`, with the scale `S = 1` (the rim = the row's full range);
- so up is red (r +, g −, b −), the upper left yellow (r +, g +, b −), the upper right magenta, down blue,
  the lower left green, the lower right cyan;
- the inverse — the puck's place for typed rows: the rows' sum-zero part is projected back to `(φ, ρ)`; a
  typed balance whose sum is not 0 shows its sum-zero part (the fields are the truth, the wheel is a view
  of them).

**The gestures.**

- **A drag on the disc is relative.** The puck starts where it is; the pointer's travel is added to it
  (`Δρ` in disc radii per 150 logical px of travel). It does not jump to the pointer — the Lumetri complaint
  "five millimetres and it stops" (the card).
- **The drag does not end at the rim or at the control's edge.** The pointer is captured while the button is
  held (egui's drag: a widget that senses a drag keeps it outside its rectangle); the puck stops at the rim
  and the rows saturate, the angle keeps following the pointer.
- **Slow.** With the modifier the program's other drags use for a slow move (read at the apply; if there is
  none, Shift) the travel is ×0.2.
- **The level ring**: a vertical drag writes the level row (150 logical px = the full range; the slow
  modifier the same).
- **Reset per wheel** — the Vegas complaint of the card ("resetting the panel wipes out all the other
  adjustments"): a double-click on a disc zeroes ITS three balance rows; on the ring, its level; the reset
  button zeroes the four. The other three wheels are not touched. (The slot's own Reset, the program's, is
  as for every effect.)
- **The keyboard**: with a wheel focused, the arrows move its balance in steps of 0.01, PageUp/PageDown its
  level; the fields are typed into as any `DragValue`.
- **One undo step a drag** (`apply_coalesced(cmd, gesture)`, `src/apps/kt-app/src/app.rs:5560`); a click
  without a travel is not a step; a reset is one step.

**Rule 17 — the pair.** The wheel is RELATIVE (a drag adds), the field is ABSOLUTE (a value sets): both go
through one write — `PluginSlot::set_idx` (clamped to the passport, cast to the row's store) under the
automation's write when the row has a live curve — and both show the same `get` after it. They agree to the
bit because there is one write, not two that were made alike (t4912).

**No new panel, no new window** (rule 13; rule 20): the face is a row of the form. The economy UI follows
what the deck face does at the apply (its rule is read there, not guessed here).

**The words** (`src/apps/kt-app/i18n/{ar,en,es,ru,zh-Hans}.toml`, five catalogues): the wheel's name is
translated — en Lift / Gamma / Gain / Offset; ru «Тени / Полутона / Света / Смещение» (designed, not asked;
the Russian names of the tones are what a person who comes from Resolve knows); ar, es, zh-Hans at the apply.
The effect's name "Color Wheels" stays as is in all five (an industry term, t48); the Russian keyword line
carries «цветовые колеса». The status line's hint under the pointer names the wheel and its gesture ("Lift:
drag — the balance; the ring — the level; double-click — reset this wheel"); no tooltips (ui-reach).

## D7. Automation, presets, copies

- The rows are ordinary numeric rows: `automation::draw` draws their curves below the form as for any
  effect — nothing of the automation changes. A drag of a wheel with a live curve on a row writes the
  curve's selected key through the fields' road (R.43 item 291): t4913 holds it.
- The variants set rows only (R.53: "presets set everything").
- Copy, paste, the picker's template, a link from an envelope (F-AUT-008) — as for any plugin slot.

## D8. The catalogue — wave W8 of F-FX-007

`openspec/specs/video-fx/spec.md:386`: "New video kinds SHALL arrive only through a wave of that list: each
wave is its own change … and it names the note ids it depends on". So this change IS a wave:

- the note `docs/features/fx/catalogue/market-catalogue-and-waves.md`: one row of the market table ("Primary
  colour: lift / gamma / gain wheels", the market cell `[NOT VERIFIED]` — the note's Sources list has no
  live source for it; the five editors' table is the card's, accessed 2026-09-07), the Verdict's item 8;
- `openspec/specs/video-fx/design.md` D2: the block `**W8 — …**` after W6; D3: one sentence that W8 stands
  after the others by number only (the owner's order of 2026-12-21).

The guard (`src/apps/kt-cli/tests/fx_catalogue.rs`, t979–t983) is a Rust test and is not run in this order
(no builds). Its five functions were ported to Python (`/tmp/mosh-zcode/clr/catalogue_guard.py`) and run on
the edited files: rc 0; the control on orch's files: rc 0 (the port reproduces the green the test has at
orch). t978 (the "Our catalogue" lists against the built registry) is untouched by this propose: the lists
grow at the apply, 35 → 36.

**Found on the way (found-defects 1306):** t980 proves a copy red by "wave W9, which the Verdict list does
not have" — W9 is free TODAY. The next wave (F-CLR-002) makes the copy right and the test red. The row
carries the class and its cure.

## D9. Determinism, cost, the class walk

- **Invariant 7** (one composition code): the effect is in the plan's chain; preview and export read the
  same table.
- **Invariant 11**: one definition in f64; the identity by construction; the GPU reads.
- **Invariant 12**: the table is built when the plan is built; the face repaints only while a drag moves.
- **The class walk** — where else is the same class:
  1. *"A face per plugin by `match p.id`"* (`fx_editor.rs:2056`–`:2067`, `:2385`–`:2391`): three members
     today. The wheels take the declared road and are the precedent; the three are not refactoured here
     (each is one effect's face by the owner's order: the equalizer R.48, the crossover, the tape) — no
     row: it is a direction, not a defect of behaviour.
  2. *"Two passes of one effect put the pool's 8 bits between them"* (`engine.rs:4602`, `pool.rs:12`): the
     members are the barrier effects whose graph has two grading passes — none today grades twice (their
     second passes blur, matte or compose). The rule is written here for the waves to come: a grade is one
     pass. No row.
  3. *"A negative copy proved red by a value that is free today"* — found-defects 1306, with its members.
  4. *"A 2D control writing N rows"* — the first of its class. Its base (a relative drag with capture, the
     slow modifier, one undo step) is written as a function the next 2D control takes (a hue/saturation
     square of a qualifier, F-CLR-003).
- **The tests** (numbers reserved):

  | test | where | what it holds |
  |---|---|---|
  | t4907 | `src/libs/kt-plugin-api/tests/barrier_registry.rs` | the registry's refusals of the table slot |
  | t4908 | `src/libs/kt-gpu/tests/barrier_graph.rs` | the table asked at the plan's build, uploaded once per change of its bytes, read back bit-exact |
  | t4909 | `src/libs/kt-fx/tests/video_fx.rs` | the table: the identity at the defaults, the four anchors, the compensation on the grey, two builds equal |
  | t4910 | `src/libs/kt-fx/tests/video_fx.rs` | the disc's map and its inverse: sum 0, the six directions, the rim |
  | t4911 | `src/libs/kt-engine/tests/fx.rs` | the slot in a chain: one pass, the frame equals the table applied by hand, the neutral is today's bytes |
  | t4912 | `src/apps/kt-app/src/layout_tests.rs` | the face: a relative drag, the capture past the rim, the slow modifier, the level ring, reset per wheel, one undo step, the fields by `param_row_bound`, the words in five catalogues |
  | t4913 | `src/apps/kt-app/src/layout_tests.rs` | a wheel row with a live curve: the selected key is written |
  | t4914 | `src/libs/kt-fx/tests/video_fx.rs` | the deep form after hdr's 5.4: values beyond white pass |

  and the live scenario `scripts/live/color_wheels.py` (its PATH in `ui-reach`).

## D10. What is not in this change

Log wheels (another mathematics — the card's trick 3), the ASC CDL import and export, the scopes (F-CLR-005:
the `scopes` change is designed; until it lands a person judges by eye, as the owner does — kkt-26.11.01
"I turn the colour by eye on an uncalibrated monitor"), the LUTs (F-CLR-004 — they take the table slot), the
secondaries (F-CLR-003), a grade on the composite (F-MPH-007), more than three variants. On the scopes the
owner grades by eye today — kkt-26.11.01, item 8 "Scopes": "I turn the colour by eye on an uncalibrated monitor"
(`docs/ktprompts/kkt-26.11.01-candidates.md:32`).

## The UI checklist of kt-app — answered here, held at the apply

The list of `src/apps/kt-app/AGENTS.md` ("UI/UX is made FOR THE USER", items 1–27) is walked at the apply's
review with the running window; the decisions this design takes: the widget is fitted into the form, not
stuck on (rule 8) and takes no new panel (13); one undo step a gesture; no tooltips — the hint in the status
line (ui-reach); the names in five catalogues, the glyphs of the new labels (t100); the reset is per wheel
and says so; a drag is relative and never stops at the edge; the fields stay (rule 17).
