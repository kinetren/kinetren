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
- [ ] 0.4 the table slot is `color-wheels`'s (F-CLR-001, tasks A.1–A.2): nothing here when it is applied
  first; when this change goes first, those two tasks come here as they stand — AND W8's three lines
  (that change's commit) come into the commit of 0.3 with the lists 35 → 36: W9's block names W8, and a
  wave may name only a wave ranked before it — without W8 in the tree t982 is red (`W9 names W8, which
  is not a wave`; shown on a copy by the port)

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

- [ ] A.4 the passport (nine curve rows), the three variants, the table of 768 rows in f64 over the frozen
  math; t4917 (`src/libs/kt-fx/tests/video_fx.rs`)
- [ ] A.5 the pass `color_curves.wgsl`: the tone stage (lookups and integers), the attribute stage in `f32`
  behind its uniform, off at rest; t4918, t4924 (`src/libs/kt-fx/tests/video_fx.rs`)
- [ ] A.6 the registration places of `src/libs/kt-fx/CLAUDE.md`'s checklist (as color-wheels's A.4);
  kt-engine: the slot in a chain — one pass, the frame equals the table applied by hand, the neutral is
  today's bytes; t4919 (`src/libs/kt-engine/tests/fx.rs`)

### The editor

- [ ] A.7 `src/apps/kt-app/src/point_gestures.rs` extracted from `automation.rs` in ONE commit (the
  keyframe editor's behaviour unchanged; t691, t693 stay green); t4922
  (`src/apps/kt-app/src/reach_tests.rs`)
- [ ] A.8 `src/apps/kt-app/src/curve_editor.rs`: the square, the nine tabs, the points, the ends' one axis,
  the seam, the numbers X and Y, reset per curve; t4920 (`src/apps/kt-app/src/layout_tests.rs`)
- [ ] A.9 the eyedropper: the triple on an attribute curve, the four points on the tone curves; t4921
  (`src/apps/kt-app/src/layout_tests.rs`)
- [ ] A.10 the rule book's line reworded — KEYFRAME (`src/apps/kt-app/CLAUDE.md`, "Automation in the UI")
- [ ] A.11 the words: i18n ×5 (the tab names, the buttons, the hints, `fxreg.kw.color_curves`, the three
  variant keys); the glyphs of the new labels (t100); the distinguishability of the menu items (t171)
- [ ] A.12 the live scenario `src/scripts/live/color_curves.py` (the `src/` prefix is taken here — the
  delta names it without it); `scripts/live-check.sh color_curves` green; the PATH of `ui-reach` walked
  by hand and written into the report with what was seen
- [ ] A.13 the UI checklist of `src/apps/kt-app/CLAUDE.md` (items 1–27, 28–43) on the running window
  through `scripts/live-check.sh`; `cargo test` of the touched crates, clippy; commit

## B. The 16-bit path — after hdr-sources-to-sdr 5.4

- [ ] B.1 the deep form: the four tone maps over the encoded extended range (4096 rows, two-row
  interpolation), the attribute stage on linear light, `Decl.extended`; measured, written into D4 before
  the test; t4923 (`src/libs/kt-fx/tests/video_fx.rs`)
- [ ] B.2 the eyedropper on a deep plan takes the SDR rendition's colour (hdr D15); GOLDEN_VIDEO and every
  8-bit reference untouched; commit

## C. Close

- [ ] C.1 What's new; F-CLR-002's verdict → `CAPABILITY: openspec/specs/video-fx/`; the cards of the mask
  editor (F-MSK-002, F-MSK-003) get the line that their points take `point_gestures` (design D10, class 1)
- [ ] C.2 `src/scripts/finish.sh` (the orchestrator), the version in the report
