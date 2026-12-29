# Tasks: color-curves

> Opened 2026-12-22 by the owner's decision of 2026-12-21 (kkt-26.12.20 M10, «в.2. открывай»; F-CLR-002,
> wave W9 of F-FX-007). What may start first: section A — it does not wait for `hdr-sources-to-sdr`
> section 5 (design D1). Section B waits for its task 5.4. Tests: t4915–t4924. Live:
> `scripts/live/color_curves.py`.

## 0. Notes first

- [x] 0.1 the proposal, the design (D0–D10, the class walk), the five deltas (`plugins`, `project-format`,
  `video-fx`, `ui-controls`, `ui-reach`); `openspec validate color-curves --strict` — the propose of
  2026-12-22
- [x] 0.2 the card F-CLR-002 → `in-progress`, its README row — in the propose
- [x] 0.3 the FIRST commit of the apply: wave W9's three lines (design D8, word for word — the market row,
  the Verdict's item 9, the D2 block) and t980's frozen copy `"wave W9"` → `"wave W99"` with its culprit
  (`src/apps/kt-cli/tests/fx_catalogue.rs:449`) — in ONE commit: with W9 real and the copy unmoved the
  test is red (found-defects 1306 on `f-clr-001-propose`; shown red on the tree — t980 FAILED with the
  lines in and the copy unmoved, 6/6 green after the move). This change goes first, so the count line
  rides the plugin's commit as 35 → 36 (0.4's order; the note says 35 while `color_wheels` is not
  applied — t978 green in this commit)
- [x] 0.4 the table slot is `color-wheels`'s (F-CLR-001, tasks A.1–A.2): nothing here when it is applied
  first; when this change goes first, those two tasks come here as they stand — AND W8's three lines
  (that change's commit) come into the commit of 0.3 with the lists 35 → 36: W9's block names W8, and a
  wave may name only a wave ranked before it — without W8 in the tree t982 is red (`W9 names W8, which
  is not a wave`; shown on a copy by the port). AS APPLIED: color-wheels is NOT applied at the orch tip
  (its W8 catalogue lines were in the propose, its plugin and table slot were not), so A.1–A.2 landed
  here — A.1 with t4907, A.2 on the orchestrator's authorization of the one `Slot::Table` arm in
  `engine.rs`; W8's lines were already in the tree, so the count rides THIS change's plugin as
  35 → 36, and color-wheels's later landing moves it 36 → 37

## A. The 8-bit path — before hdr-sources-to-sdr section 5

### The row and the model

- [x] A.1 kt-plugin-api: `ParamType::Curve { cyclic }`, `ParamValue::Curve`, `UiVariant.curves`,
  `register`'s refusals (a `Curve` row on a store but `Ref`; a cyclic row named as a colour channel).
  `Store::Ref(RowRole)` carries a role, so the curve row's unused value place gets the neutral
  `RowRole::Curve` — the role is only ever compared by equality, no routing reads it
- [x] A.2 kt-model: the points under the row's name in the slot's `extra` (a flat array, the file form
  on one line), `get_curve` / `set_curve` (sorted, deduplicated by x — the later wins, clamped,
  2..=`MAX_CURVE_POINTS` with the ends kept; an empty list clears the field, so a reset writes
  nothing), `set_idx` refuses a curve row, the serializer skips a curve row's unused value place,
  the Debug text of a slot without curves unchanged; t4915
  (`src/libs/kt-model/tests/plugin_format.rs`) — compile-red first (the APIs did not exist), 14/14
  green with t4916
- [x] A.3 kt-model: `curve.rs` — the monotone cubic (Fritsch–Carlson), the ends of a tone curve and of
  an attribute curve, the ring of a cyclic curve; through collinear points the curve is the line
  EXACTLY (the tangent-equals-secant segment is evaluated as the line — the default two-point curve
  is the identity bit for bit); t4916 (`src/libs/kt-model/tests/curve_points.rs`, a new file).
  Whole crates: kt-plugin-api 21/21, kt-model 322/322

### The plugin

- [x] A.4 the passport (nine curve rows), the three variants, the table of 768 rows in f64 over the frozen
  math; t4917 (`src/libs/kt-fx/tests/video_fx.rs`). The kernel reads the rows by `BarrierKernel::table`'s
  `CurveRead` (`None` — unset, the kernel maps it to its own neutral: only it knows tone from attribute);
  the table slot itself is color-wheels A.1 (Decl.tables, MAX_TABLE, Slot::Table, BarrierKernel::table,
  the registry's refusals) landed here per 0.4, its t4907 in `src/libs/kt-plugin-api/tests/barrier_registry.rs`
- [x] A.5 the pass `color_curves.wgsl`: the tone stage (lookups and integers, the program's integer luma,
  the scale `(2cy+y)/(2y)`, 0 at y 0), the attribute stage in `f32` behind its uniform `u0.z`, off at rest;
  t4918, t4924 (`src/libs/kt-fx/tests/video_fx.rs`) — t4918 holds the table, the gate and the frame
  saturation through `kt_gpu::testkit::chain`
- [x] A.6 the registration places of `src/libs/kt-fx/CLAUDE.md`'s checklist (as color-wheels's A.4):
  the family's `plugins()`, `BUILTIN_IDS`, kt-app's `VIDEO_ORDER` (`fx_registry.rs`), the `fxreg.*` keys
  ×5 catalogs (kw + the three variant keys; the tab names ride A.11), the note's "Our catalogue"
  35 → 36 (t978); the GPU side of the table slot (the `Rgba32Float L×1` texture, its layouts, the
  upload keyed by the bytes' hash, the one `Slot::Table` arm in `engine.rs`'s pick) is color-wheels A.2
  landed here per 0.4, the arm by the orchestrator's authorization of this run;
  kt-engine: the slot in a chain — one pass, the frame equals the table applied by hand, the neutral is
  today's bytes; t4919 (`src/libs/kt-engine/tests/fx.rs`)

### The editor

- [x] A.7 `src/apps/kt-app/src/point_gestures.rs` extracted from `automation.rs` (GRAB_PX 9 px, the
  hit by the PRESS point, the nearest point within the zone, the Press classification; the graph's
  `key_at` and its grab branch call the module; t691, t693 green); t4922
  (`src/apps/kt-app/src/reach_tests.rs`) holds the base ONE — the point editors' radius defined
  once (band_graph's x-only band half-width renamed BAND_HALF_W_PX: a different quantity, not a
  second point radius); the test landed with the editor's commit, it reads both editors
- [x] A.8 `src/apps/kt-app/src/curve_editor.rs`: the square (the side the lesser of the form's width
  and 320, the axes fixed 0..1), the nine tabs inside one rectangle (a horizontal scroll at a narrow
  width, probes curves.tab.<row>), the points, the ends' one axis, the seam (a ring point dragged
  past an edge comes in at the other), the numbers X and Y in codes 0..255, reset per curve; the
  probes curves.square / curves.x / curves.y / curves.reset for the harness and the live scenario;
  t4920 (`src/apps/kt-app/src/layout_tests.rs`)
- [x] A.9 the eyedropper (the program's `eyedropper::button` at the left of the tab row): the triple
  on an attribute curve (the boundaries ±0.1 wrapped for hue, at the neutral, placed only where the
  curve has no point within 0.02; a centre at a domain end carries its value at BOTH ends — the
  closed hue domain, 0 ≡ 1, the t4918 form), the four points on the tone curves; one pick is one
  undo step; t4921 (`src/apps/kt-app/src/layout_tests.rs`)
- [x] A.10 the rule book's line reworded — KEYFRAME (`src/apps/kt-app/CLAUDE.md`, "Automation in the UI"):
  the KEYFRAME curves by ONE widget, a value-axis curve by the curve editor on the shared
  `point_gestures`
- [x] A.11 the words: i18n ×5 (the nine tab names `›` for the arrow — no font of ours has `→`, the
  reset, X/Y, the hint under a point and over the square, the two eyedropper hints, `fxreg.kw.color_curves`,
  the three variant keys — the kw and the variants ride A.6's commit with the subset); the glyphs of
  the new labels — the subsets rebuilt, byte-identical (t100 green); the distinguishability (t171 green);
  the gesture rows added to `docs/guide/shortcuts.md` (the guide is THE key reference)
- [x] A.12 the live scenario `src/scripts/live/color_curves.py` RUN through `scripts/live-check.sh`
  on the real display (Xvfb, XTest) — GREEN, all expectations: from the picker, the square, the
  neutral byte-exact, the Red drag and its reset, the pick that changes no byte, the grab by the
  first press, the X field's aim, ArrowUp's one code, the typed "255" in the Y field applied
  (the tones rose (50, 5, 3) → (255, 28, 16)). Found and fixed on the way (found-defects 1473):
  the X/Y header fields updated a local `pts` and never called `set_curve` — the typed code was
  lost; the model door landed. The scenario's coordinate space fixed along the way: the dump's
  rects are window-local (wpt), the curve's y is bottom-up (the screen fraction is 1−y), the
  pick's colour is read before the eyedropper is armed; the PATH's "drag the diagonal up" reads
  as click-then-drag (D5's letter). The harness's swallowed keys remain row 1472
- [x] A.13 the UI checklist walked on the running window (the live steps' screenshots 01–10 +
  the harness runs): rule 1/33 — the 9 px grab and the tabs' layer-aware click (the row's
  suppressed hover is the rule 33 class, found-defects 1472); rule 9/10 — the colour of the line is
  the label, the hints in the status line via hint_into, no tooltips; rule 11 — `›` glyphs, t100
  green; rule 13 — the tabs inside ONE rectangle; rule 21 — the industry name; rule 22 — no new
  window; rule 25's class — the X/Y fields write only on `changed()`, no per-frame writes (the
  commit-under-XTest gap is row 1473); rule 26 — the PATH in the delta, a screenshot per step;
  rule 28 — the reset always reachable (moved out of the scrolling row); `cargo test` of the
  touched crates green (344 model+api, 5 fx/engine filtered, 16 kt-app, 6 kt-cli), clippy clean;
  the reviewer's whole-list walk at the review

## B. The 16-bit path — after hdr-sources-to-sdr 5.4

- [x] B.1 the deep form: the four tone maps over the encoded extended range (4096 rows, two-row
  interpolation), the attribute stage on linear light, `Decl.extended`; measured, written into D4 before
  the test; t4923 (`src/libs/kt-fx/tests/video_fx.rs`)
  - As-built (the executor of section B, on the 5.4 base fd18b5a3a): the red committed at 0ece08ed1 and
    shown by run (1 failed at "color_curves is declared extended", 0 passed); the deep form landed at
    6f6eca9ce — `Decl.extended`, tables 2 (table 0 deep 4096 rows over the encoded range, 8-bit 768 bit
    for bit; table 1 the attribute rows in both contexts), `color_curves_deep.wgsl` (the two-row
    interpolation at `code*4`, the integer-luma formula in f32, the scale unrounded, ONE decode, the
    attribute stage on the linear light with the value factor unclamped past 1.0),
    `BarrierKernel::deep_shaders` + `GpuCtx.deep` (kt-plugin-api), the planner islands an extended
    barrier whose pass lacks its deep text (`barrier_lacks_deep`; a barrier-for-outputs kind with no
    wire reading an output gives no pass), the executor's `Which::BarrierDeep` dispatch (Pass/PassAt and
    Node::Out, the deep table layouts and bind groups) and the ISLAND INTERIOR building 8-bit
    (`chain_ops` tracks the island span — an islanded kernel's graphs and tables are the 8-bit ones
    whatever the plan's precision). The test tail is ONE coherent block (the predecessor's mid-write
    double edit untangled, its content kept). Gate: the five touched crates 1074/1074 passed under
    heavy.sh, clippy 0 errors; GOLDEN_VIDEO and every 8-bit reference untouched
- [x] B.2 the eyedropper on a deep plan takes the SDR rendition's colour (hdr D15); GOLDEN_VIDEO and every
  8-bit reference untouched; commit
  - As-built: t4925 (`src/plugins/fx-video-color/tests/precision.rs`, beside t3890/t3891) holds the
    deep-specific half at the level a test can reach: a deep plan through `present` + `read_display`
    shows the SDR rendition (D13.1) — the neutral curves slot changes no shown byte, the SDR white at
    the D3 table's 230 (not the 255 a composite-byte read would give), the past-white highlight ordered
    above the white. The pick itself reads the SCREEN (x11rb / GetPixel) — the rendition by
    construction, one code path whatever the plan's precision (the pick path has no `deep` branch:
    eyedropper.rs, curve_editor.rs); t4921 (the placement, 8-bit) stands untouched. GOLDEN_VIDEO and
    every 8-bit reference untouched

## C. Close

- [x] C.1 What's new (the kt26.12 line: the curves are in, one editor, the pipette, the picture
  changes only on a drag); F-CLR-002's card → `status: done`, the tests listed, the verdict frozen to
  `CAPABILITY: openspec/specs/video-fx/` (the 16-bit deep form named as landing after hdr's 5.4,
  t4923 reserved); the README row → done; the mask cards F-MSK-002 and F-MSK-003 carry the note that
  their points take `point_gestures` (design D10, class 1); features-index rc 0
- [x] C.2 `src/scripts/finish.sh` (the orchestrator, 2026-12-27 on the merged tree): the version captured **kt26.12.27-310a513b**; the run itself red - rows 1487 (the libtest deadlock cluster SIGTERMed) and 1488 (the stage failures) filed, the cure is their own work item. B.1–B.2 BLOCKED on B.1–B.2 BLOCKED on
  `hdr-sources-to-sdr` 5.4 (its tasks 5.1–5.4 are unchecked at the branch base — no `Decl.extended`
  exists); the reserved t4923 and the deep form are that change's landing, per design D1
  - As-built: the 5.4 base landed (fd18b5a3a); B.1–B.2 unblocked and done — see section B
