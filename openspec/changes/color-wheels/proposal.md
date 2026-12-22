# Proposal: color-wheels

> F-CLR-001 "Lift / Gamma / Gain (and Offset) wheels", wave W8 of F-FX-007. A propose of 2026-12-22
> (mosh-sharp), opened by the owner's decision of 2026-12-21 (kkt-26.12.20 M10, «в.2. открывай»): a card of
> priority A opens as a change, and nothing is asked of him — how a state is seen, made and shown is designed
> here and checked by a live scenario. Documents only until the orchestrator's word.
> Tests reserved: t4907–t4914. Live scenario: `scripts/live/color_wheels.py`. Rows: from 1306.

## Why

A person who comes from any of the five editors looks for the colour wheels first: they are the primary
correction in Resolve (the Primaries palettes), in Premiere (Lumetri's Basic Correction) and in FCP (Color
Wheels). The card F-CLR-001 (`docs/features/color/primary/lift-gamma-gain-wheels.md`, verdict "take, priority
A") has stood since 2026-09-07 behind one condition of its own: "first a separate note and work on bit depth
and colour management, then the wheels". Both have been done since — F-CLR-009 is applied to its 8-bit half
(`hdr-sources-to-sdr`, sections 1–4) and the source's matrix and range are read at decode (source-colour-matrix)
— and the owner ordered the priority A cards opened. What the program has today is `color_grade` (brightness,
contrast, saturation, hue — F-CLR-007, done): four sliders that cannot balance a shot, cannot lift the shadows
without touching the highlights, and cannot be reset one by one.

## What changes

1. **The plugin API gets a table slot** (capability `plugins`): a plugin may bring 1D tables — `Decl.tables`
   counts them, a `BarrierKernel` builds each one as `Vec<[f32; 4]>` in f64 from the passport values, and a pass
   reads the table `i` as `Slot::Table(i)`, one of its three texture slots. The host uploads a table when its
   bytes change and never between two frames of the same plan. Today a pass has exactly three textures and eight
   floats: a point-wise tap cannot read a texture at all (`src/libs/kt-plugin-api/src/lib.rs:1602`: it "reads only
   its arguments — no texture, no host uniform `P`"), and the wheels need seventeen numbers. The table is also the
   road the curves (F-CLR-002) and the LUTs (F-CLR-004) take.
2. **A video effect `color_wheels`** (capability `video-fx`; family crate `src/plugins/fx-video-color`): Lift,
   Gamma, Gain and Offset — twelve balance rows (`lift_r/_g/_b`, `gamma_…`, `gain_…`, `offset_…`) and four level
   rows (`lift_y`, `gamma_y`, `gain_y`, `offset_y`), plus `lum_mix`. The kernel computes the whole grade in
   scene-linear light in f64 and gives the GPU ONE pass that reads the frame and one 256-entry table: three
   lookups a pixel, no arithmetic on the GPU in the 8-bit path. At the defaults the table is the identity and
   the effect changes no byte.
3. **The wheels' face** (capabilities `ui-controls`, `ui-reach`): four discs with a puck and a level ring, drawn
   above the parameter grid in the effects window's form, as the VHS tape's deck face is. A plugin DECLARES its
   wheels (`UiDecl.wheels`), the host draws any plugin that declares them — handles from types, not a widget per
   effect (preview-canvas-and-gizmos D3). The numbers under a wheel are the grid's own rows through
   `widgets::param_row_bound` (rule 17, curves included); a drag is one undo step; each wheel is reset alone;
   the drag does not end at the rim (pointer capture).
4. **The catalogue** (F-FX-007, `video-fx` design D2): the wave W8 — one row in the market table, one item of
   the Verdict, one block of D2. The "Our catalogue" lists grow at the apply (35 → 36).
5. **The words** in the five catalogues (`src/apps/kt-app/i18n/{ar,en,es,ru,zh-Hans}.toml`).
6. **The registry**: the card F-CLR-001 → `in-progress`, its row in `docs/features/README.md`.

## The order of the apply — the dependency on `hdr-sources-to-sdr`

The owner's condition (2026-12-21): the colour cards are APPLIED after the 16-bit path of `hdr-sources-to-sdr`
(its section 5, tasks 5.1–5.6). The design says it whole (D1); in two lines:

- **What waits for section 5** (tasks B): the table's deep form, the declaration `Decl.extended` ("goes beyond
  white", built by hdr's task 5.4), the tests on a deep plan. A graded HDR source can only be shown after the deep
  path exists — this is the owner's reason and it stands.
- **What can be applied before it** (tasks A): everything else — the table slot, the effect on the 8-bit path, the
  face, the words, the tests of the 8-bit path. It is safe before section 5 because no deep plan exists before
  it: every plan is 8-bit until hdr's 5.1–5.3 build `FramePlan.deep`, and an effect that is not declared
  `extended` is an island in a deep chain by hdr's D12 (to_sdr → 8-bit passes → from_sdr) — the same bytes as today.

The orchestrator chooses: A then B, or the whole after section 5. Nothing in A is thrown away by B.

## Capabilities

- `plugins`: a new requirement — a plugin may bring 1D tables and a pass reads one as a slot.
- `video-fx`: a new requirement — Color Wheels, one table pass, the grade in scene-linear light, the neutral is
  the identity.
- `ui-controls`: a new requirement — a wheel is one control over passport rows (the puck is a balance, the ring is
  a level, relative drag with capture, a precision drag, reset per wheel, the numbers are the grid's rows).
- `ui-reach`: a new requirement — Color Wheels are reached in the effects window, dragged, reset per wheel and
  keyed; a live scenario with its PATH.

## Impact

- Code (at the apply): `src/libs/kt-plugin-api/src/{lib.rs, barrier.rs}` (the table slot, `UiDecl.wheels`,
  `WheelDecl`); `src/libs/kt-gpu/src/{engine.rs, compiled.rs}` (the table texture, the binding of `Slot::Table`);
  `src/plugins/fx-video-color/src/{lib.rs, color_wheels.wgsl}` (the plugin and its f64 table over the frozen
  math); `src/apps/kt-app/src/{fx_editor.rs, wheels_face.rs, i18n/*.toml}` (the face, the words), kt-app's
  `VIDEO_ORDER` (`fx_registry.rs`) and `param_label` (`widgets.rs`).
- Documents now: the card F-CLR-001, `docs/features/README.md`, the catalogue note F-FX-007, `video-fx` design D2/D3.
- Format: none. The effect is a plugin slot (`kind`, the plugin id, the rows); a build without the plugin keeps the
  slot's bytes and writes them back unchanged (plugin-api-stage1 D3, `plugin_missing.rs`). No version moves.
- Not changed: GOLDEN_VIDEO and every reference of a project without the effect (the default of every row is the
  identity — item 228); the exports; the audio; the cache keys.

## Tests reserved

t4907 (`src/libs/kt-plugin-api/tests/barrier_registry.rs`), t4908 (`src/libs/kt-gpu/tests/barrier_graph.rs`),
t4909, t4910, t4914 (`src/libs/kt-fx/tests/video_fx.rs`), t4911 (`src/libs/kt-engine/tests/fx.rs`), t4912, t4913
(`src/apps/kt-app/src/layout_tests.rs`), the live scenario `scripts/live/color_wheels.py`. Found-defects rows from
1306, if the apply finds any.
