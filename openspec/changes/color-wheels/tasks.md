# Tasks: color-wheels

> Opened 2026-12-22 by the owner's decision of 2026-12-21 (kkt-26.12.20 M10, «в.2. открывай»; F-CLR-001,
> wave W8). What may start first: section A — it does not wait for `hdr-sources-to-sdr` section 5 (design
> D1). Section B waits for its task 5.4. Tests: t4907–t4914. Live: `scripts/live/color_wheels.py`.
> Rows: 1306.

## 0. Notes first

- [x] 0.1 the proposal, the design (D0–D10, the class walk), the four deltas (`plugins`, `video-fx`,
  `ui-controls`, `ui-reach`); `openspec validate color-wheels --strict` — the propose of 2026-12-22
- [x] 0.2 the catalogue's wave W8: the note F-FX-007 (the market row, the Verdict's item 8) and `video-fx`
  design D2/D3 — in the propose; checked by the port of t979–t983, the Rust test itself at the first build
- [x] 0.3 the card F-CLR-001 → `in-progress`, its README row — in the propose
- [ ] 0.4 found-defects 1306 at its cure's door: the review of this design says whether the class's cure (the
  copies take their values from the lists at run time) is one change of its own or rides color-curves's 0.3

## A. The 8-bit path — before hdr-sources-to-sdr section 5

### The table slot

- [ ] A.1 kt-plugin-api: `Decl.tables`, `MAX_TABLE`, `Slot::Table(i)`, `BarrierKernel::table`, the registry's
  refusals (a table the declaration does not count; a declared table no pass reads; a wrong count of rows);
  t4907 (`src/libs/kt-plugin-api/tests/barrier_registry.rs`)
- [ ] A.2 kt-gpu: the table texture (`Rgba32Float`, `L×1`, `texture_2d<f32>`, no sampler), the arm of
  `engine.rs`'s `pick`, asked when the plan is built, uploaded once per change of the bytes; every plugin
  with `tables: 0` binds as before; t4908 (`src/libs/kt-gpu/tests/barrier_graph.rs`)

### The plugin

- [ ] A.3 the passport (seventeen rows, by wheel), the kernel of D4 in f64 over the frozen math, the identity
  at the defaults by construction, the compensation on the grey (D5), the one pass `color_wheels.wgsl`;
  t4909, t4910 (`src/libs/kt-fx/tests/video_fx.rs`)
- [ ] A.4 the registration places of `src/libs/kt-fx/CLAUDE.md`'s checklist "add a video effect": the
  family's `plugins()`, `BUILTIN_IDS`, kt-app's `VIDEO_ORDER` (`fx_registry.rs`), `param_label`
  (`widgets.rs`), the `fxreg.*` keys; the note's "Our catalogue" lists 35 → 36 (t978); a tolerance class
  in t329's table; the semantic test in geo_fuse
- [ ] A.5 kt-engine: the slot in a chain — one pass, the frame equals the table applied by hand, the neutral
  is today's bytes, GOLDEN_VIDEO and every reference untouched; t4911 (`src/libs/kt-engine/tests/fx.rs`)

### The face

- [ ] A.6 `WheelDecl`, `UiDecl.wheels`, `register`'s refusals; `src/apps/kt-app/src/wheels_face.rs` at the
  seam of the deck face (`fx_editor.rs`); the skip list from the declaration; the disc's map and its inverse
  in the plugin crate; t4912 (`src/apps/kt-app/src/layout_tests.rs`)
- [ ] A.7 the fields through `widgets::param_row_bound`; a wheel row with a live curve writes the selected
  key; t4913 (`src/apps/kt-app/src/layout_tests.rs`)
- [ ] A.8 the words: `fxreg.kw.color_wheels`, `fxreg.var.faded`, the four wheel names — i18n ×5; the glyphs of
  the new labels (t100); the distinguishability of the menu items (t171); the font subsets rebuilt
- [ ] A.9 the live scenario `src/scripts/live/color_wheels.py` (the `src/` prefix is taken here — the delta
  names it without it); `scripts/live-check.sh color_wheels` green; the PATH of `ui-reach` walked by hand
  and written into the report with what was seen
- [ ] A.10 the UI checklist of `src/apps/kt-app/CLAUDE.md` (items 1–27, 28–43) walked on the running window
  through `scripts/live-check.sh`; `cargo test` of the touched crates, clippy; commit

## B. The 16-bit path — after hdr-sources-to-sdr 5.4

- [ ] B.1 the deep table: `N`, its error and the two-row interpolation measured on a deep plan and written
  into D4 before the test; `Decl.extended`; t4914 (`src/libs/kt-fx/tests/video_fx.rs`)
- [ ] B.2 a deep plan with a graded HDR source shown through `live-check.sh` (hdr's `hdr_project` scene
  with a wheel on it); the face on a deep plan unchanged
- [ ] B.3 GOLDEN_VIDEO and every 8-bit reference untouched after B; commit

## C. Close

- [ ] C.1 What's new; F-CLR-001's verdict → `CAPABILITY: openspec/specs/video-fx/`; F-CLR-007's card gets
  the cross-reference
- [ ] C.2 `src/scripts/finish.sh` (the orchestrator), the version in the report
