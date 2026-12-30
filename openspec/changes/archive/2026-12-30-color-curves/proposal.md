# Proposal: color-curves

> F-CLR-002 "RGB/Luma curves and curves by attribute", wave W9 of F-FX-007 (the wave's lines are added
> at the apply — design D8). A propose of 2026-12-22 (mosh-sharp), opened by the owner's decision of
> 2026-12-21 (kkt-26.12.20 M10, «в.2. открывай»): nothing is asked of him — how a state is seen, made and
> shown is designed here and checked by a live scenario. Documents only until the orchestrator's word.
> Tests reserved: t4915–t4924. Live scenario: `scripts/live/color_curves.py`.

## Why

Curves are the second half of the primary correction: the wheels balance, the curves shape — a sky pulled
down without the foreground, a face's hue lifted a little and nothing else. The card F-CLR-002
(`docs/features/color/primary/curves-rgb-and-luma.md`, verdict "we take it") says the order: first RGB/Luma
curves, then the five by-attribute curves (Hue vs Hue, Sat, Lum; Lum vs Sat; Sat vs Sat) — and names the
three properties without which the second half is a tool that exists and nobody uses: a point on an attribute
curve is a TRIPLE, the hue domain is CLOSED, and the colour is taken FROM THE PICTURE. Today the program has
no curve of any kind: `ParamSpec` describes a scalar (`src/libs/kt-plugin-api/src/lib.rs:324`), and the only
curve editor is the keyframe one (`automation::draw`), whose X axis is time.

## What changes

1. **A curve row in the passport** (capability `plugins`): `ParamType::Curve { cyclic }` — the row's value is
   a list of points of the unit square, kept by the slot under the row's name; it is not a number, is never in
   the numeric grid and is never automated (the road of `ParamType::Ref`); a kernel reads it whole. An older
   build keeps the field and writes it back. No version moves (capability `project-format`).
2. **The interpolation in the model**: a monotone cubic through the points (no overshoot: a curve never makes
   a colour negative), the two ends of a tone curve slide along X, the ends of an attribute curve along Y, and
   a cyclic curve is interpolated on the ring — the seam at red is closed by the TYPE and held by a micro-test.
3. **A video effect `color_curves`** (capability `video-fx`; `src/plugins/fx-video-color`): nine curve rows —
   `luma`, `red`, `green`, `blue`, `hue_hue` (cyclic), `hue_sat`, `hue_lum`, `lum_sat`, `sat_sat`. The kernel
   builds ONE table of 768 rows from the curves in f64 and gives the GPU ONE pass: the tone curves are four
   lookups and one integer scale; the attribute curves are read from the table and applied in `f32` — and are
   switched off by a uniform while they are at rest, so a project without them is byte-exact. The table slot is
   `color-wheels`'s (F-CLR-001, D2); if this change is applied first, the slot's two tasks and W8's three
   catalogue lines come into its first commit.
4. **The curve editor** (capabilities `ui-controls`, `ui-reach`): one square with nine tabs inside one
   rectangle, above the parameter grid in the effects window's form. Its point gestures — a click on empty
   space adds, a drag moves, a double-click deletes, a 9 px grab zone, the selected point — are EXTRACTED from
   `automation::graph` into one module both editors call; nothing is copied (item 221). The rule book's line
   "no effect may have its own keyframe editor" gets the word it always meant — KEYFRAME; the spec's
   requirement already says "a value over time" and does not change.
5. **The eyedropper places the points**: on an attribute curve a TRIPLE (the picked value and its two
   boundaries ±0.1), on the tone curves one point on each of the four; all grabbable at once. It is the
   program's `eyedropper` (the screen under the pointer).
6. **The catalogue at the apply**: wave W9 of F-FX-007 — one market row, the Verdict's item 9, the D2 block
   (given word for word in D8), the "Our catalogue" lists 36 → 37, and t980's frozen copy `wave W9` moves to
   `wave W99` (found-defects 1306 on `f-clr-001-propose`): with W9 real, that copy would turn right and the
   test red. The wave's lines are NOT in this propose for that reason — a propose may be merged and built.
7. **The registry**: the card F-CLR-002 → `in-progress`, its row in `docs/features/README.md`.

## The order of the apply — the dependency on `hdr-sources-to-sdr`

The same as the wheels' (color-wheels D1), in two lines:

- **Before its section 5** (tasks A): the curve row, the interpolation, the effect on the 8-bit path, the
  editor, the eyedropper, the words, the tests of the 8-bit path. Safe because no deep plan exists before it,
  and an effect not declared `extended` is an island in a deep chain (hdr D12).
- **After its 5.4** (tasks B): `Decl.extended`; the table's deep form — the tone maps over the encoded
  extended range; the tests on a deep plan. The eyedropper on a deep plan takes the SDR rendition's colour
  (hdr D15).

**On F-CLR-001:** the table slot is built by `color-wheels`, and so is wave W8 — W9's block names W8, and a
wave may name only a wave ranked before it. The recommended order is the owner's — wheels, then curves; the
other order costs this change color-wheels's two tasks of the slot and W8's three catalogue lines in its first
commit (design D8, tasks 0.3–0.4), and nothing else.

## Capabilities

- `plugins`: a new requirement — a passport row may be a curve.
- `project-format`: a new requirement — a curve row is written as its points in one field; an older build
  keeps it.
- `video-fx`: a new requirement — Color Curves: the tone curves as lookups, the attribute curves from the
  same table, the neutral is the identity, the seam is closed.
- `ui-controls`: a new requirement — a value-axis curve is edited by points with the keyframe graph's gestures
  (one base for both editors).
- `ui-reach`: a new requirement — Color Curves are reached, drawn, picked and reset; a live scenario with its
  PATH.

## Decisions the card asked for before the code

1. **The rule "one curve editor"** is the rule of the KEYFRAME editor. The spec
   (`openspec/specs/automation/spec.md:544`) says it already: "A window that lets you edit a value over time
   without this widget MUST NOT exist." A colour curve's axis is a value, not time. The rule book's shorter
   line (`src/apps/kt-app/CLAUDE.md:773`–`:777`) is reworded at the apply to say KEYFRAME; the shared part —
   the point gestures — is one module (design D6).
2. **Dithering is not in the effect.** One effect rounds once, at its own output. Dither is a property of the
   PATH's 8-bit encode (the display's and the export's), and its place is hdr-sources-to-sdr's sections 5–6,
   with the counter-based noise (R.29) — a decision of that change or of one after it, not of a curve.

## Impact

- Code (at the apply): `src/libs/kt-plugin-api/src/lib.rs` (`ParamType::Curve`, `ParamValue::Curve`); `src/libs/
  kt-model/src/{plugin_slot.rs, curve.rs}` (the storage, the interpolation — `curve_value`'s neighbour); `src/libs/
  kt-fx` (the tables in f64); `src/plugins/fx-video-color/src/{lib.rs, color_curves.wgsl}`; `src/apps/kt-app/src/
  {automation.rs, curve_editor.rs, point_gestures.rs, fx_editor.rs, i18n/*.toml}`; kt-app's `VIDEO_ORDER`,
  `param_label`.
- Documents now: the card F-CLR-002, `docs/features/README.md`.
- Format: none. The curve is a field of a plugin slot; a build without the plugin — or with it and without the
  curve type — keeps the field and writes it back unchanged.
- Not changed: GOLDEN_VIDEO and every reference of a project without the effect; the keyframe editor's looks
  and behaviour (its gestures move to the shared module, one commit, the tests t691/t693 stay green).

## Tests reserved

t4915 (`src/libs/kt-model/tests/plugin_format.rs`), t4916 (`src/libs/kt-model/tests/curve_points.rs` — a new
file), t4917, t4918, t4924 (`src/libs/kt-fx/tests/video_fx.rs`), t4919 (`src/libs/kt-engine/tests/fx.rs`),
t4920, t4921 (`src/apps/kt-app/src/layout_tests.rs`), t4922 (`src/apps/kt-app/src/reach_tests.rs`), t4923
(`src/libs/kt-fx/tests/video_fx.rs`), the live scenario `scripts/live/color_curves.py`.
