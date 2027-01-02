# Review: color-wheels at a50c97e797d7c8aa85548313e0dc78536105407b — the propose of F-CLR-001, Lift / Gamma / Gain (and Offset) wheels, wave W8 of F-FX-007 (mosh-sharp's, branch `f-clr-001-propose`: `36970f4f` + the merge of orch `7554b279`) — 2026-12-22, 22:46

Reviewer: spec. Scope: the order of 22:21, item 5, as a PROPOSE. Thirteen files over orch `7554b279`, +711/−7: the change's seven (`design.md` 380, `proposal.md`
90, `tasks.md` 68, four deltas 136), the card F-CLR-001 (+17/−6), its README row, the catalogue note F-FX-007 (+5), `openspec/specs/video-fx/design.md`
(+11: the block W8), row 1306. A review by reading: the owner's word, the card, the tree at `685861ac`, the deltas by script, one arithmetic done here;
validate and the six guards on an export of orch with both colour proposes. Nothing was built; the catalogue guard's port is the author's.

**Verdict: merge-ok a50c97e797d7c8aa85548313e0dc78536105407b as a PROPOSE — with one finding for the design, owed before the apply's first line
(F1); no blocker for the merge.** The table slot of the plugin API, the one-table grade in scene-linear light and the declared wheels' face hold
against the tree where each cites it (sections 1–2). The order of the apply — A before `hdr-sources-to-sdr`'s section 5, B after its 5.4 — is the
design's recommendation and the orchestrator's decision alike. **F1:** D5's "for saturated colours nearly" is false by arithmetic: under the grey
form a saturated colour's luma moves by tens of percent where the reference editor keeps every pixel's (section 3). The deltas: four ADDED, thirteen
scenarios with TEST, the UI ones with PATH (section 4). Row 1306 and t4907–t4914 are free; into orch's tip `ef91835a` the merge conflicts in
`docs/found-defects.md` alone, by adjacency; with `color-curves` one hunk of the README — both resolved by rows, and on the assembled export validate
79 of 79 and six guards rc 0 (section 5). Advisories A1–A4, words.

## (1) The owner's word and the card

- **His word** is «v.2. open them» (`kkt-26.12.20.txt`, M10; `docs/user-feedback.md:3344`): the cards of priority A open as changes — F-RES-009 first,
  F-CLR-001 and F-CLR-002 after it, "each proposed, reviewed and applied like any other change".
- **D0** reads the card of 2026-09-07 against the tree, nine lines: an effect is a plugin now (`PluginSlot`, `plugin_slot.rs:23`); the three-executor
  parity is gone (`kt-fx/CLAUDE.md:96`); the matrix and the range are read at decode; `color_grade`, `duotone`, `posterize` exist; three faces are
  matched by `p.id` (`fx_editor.rs:2385-2390`).
- **A1 — whose condition it is.** D1 opens: "The owner's words …: the colour ones are APPLIED after the 16-bit path of `hdr-sources-to-sdr`", and
  the card's new paragraph says "By the owner's condition". He said «open them» alone. The order of the apply is the CARD's own condition of
  2026-09-07 ("first a separate note and work on bit depth and colour management, then the wheels"), kept because the card is not changed — the
  orchestrator's reading of 2026-12-21 and his decision of tonight ("A after the review, B after hdr's 5.4"). Say so in both places: a limit
  attributed to his words is harder to move later than one attributed to ours.

## (2) The design against the tree

- **D2, the table slot.** A pass has three textures and eight floats (`barrier.rs:108`, `:112`, `:115`); a point-wise tap "reads only its
  arguments — no texture, no host uniform `P`" (`kt-plugin-api/src/lib.rs:1600-1602`); `texture_entry` (`kt-gpu/src/engine.rs:1822`), the pick closure
  (`:4602`). `Slot::Table(i)`, `Decl.tables`, `BarrierKernel::table`, `MAX_TABLE = 4096`; `Rgba32Float` `L×1`, `textureLoad` only, no sampler; asked
  when the plan is built (`kt-fx/src/video.rs:74`), uploaded when its bytes change; the registry's refusals (`check_graph`). A plugin with
  `tables: 0` — every one today — keeps its graph and bind group.
- **D3, the plugin.** One pass, three lookups, the alpha untouched; the Barrier class, not PointWise — it reads a texture, so it cannot fuse. One
  pass, so the pool's 8 bits are not put between Lift and Gamma.
- **D4, the mathematics.** `lin(c) = (c / 255)^2.4` is the power `hdr.rs` decodes an SDR code with (`:211`); the luma is BT.709's (`:77`); the ASC CDL
  order; the anchors — Lift moves black and not white, Gain white and not black, Gamma neither; the neutral is the identity by construction.
- **D6, the face.** Declared by the plugin (`UiDecl.wheels`, `WheelDecl`) — the road of `UiDecl.handles` (`lib.rs:1126`); drawn above the grid at the
  deck face's seam; the fields through `widgets::param_row_bound` (`kt-app/CLAUDE.md:659`); one undo step a drag (`app.rs:5560`); a relative drag
  with capture; reset per wheel; rule 17 — one write for the wheel and its fields. The disc's map is a pure function of the plugin crate.
- **D8, the wave.** `openspec/specs/video-fx/spec.md:386` — a new kind arrives through a wave. The note's row, the Verdict's item 8, the design's
  block W8 in the file's own notation (`(B)`, as `lens_dirt`, `glitch_blocks`). The author ran the catalogue guard's five functions by a port on
  copies: rc 0. **Row 1306** is what the port found — t980's negative copies (`fx_catalogue.rs:449`, `:453`, `:281`, `:285`, `:667`: the cites hold)
  are red by values that are free today; the nearest member is cured by color-curves's task 0.3, the orchestrator's decision.

## (3) F1 — the luma compensation's claim (owed before the apply's first line)

- **What D5 says.** The compensation is measured once, on the reference grey — one table, three reads — against Resolve's per-pixel form; and:
  "`lum_mix = 1` (the default): a pure balance keeps the grey's luma — for greys exactly, for saturated colours nearly (their luma is not what the
  eye judges)."
- **What arithmetic says.** On the disc's own map — a red drag of ρ = 0.3, the weights 1, −½, −½, on the Gain wheel: the gains (1.3, 0.85, 0.85),
  `Ybal` of the grey 0.1702, `k = 1.0575`:

  | the pixel | luma before | after the grey form | the per-pixel form |
  |---|---|---|---|
  | pure red | 0.2126 | +37.5 % | 0 |
  | pure green, pure blue, cyan | — | −10.1 % | 0 |
  | magenta | 0.2848 | +25.4 % | 0 |
  | a grey | — | 0 | 0 |

  So for saturated colours it is not "nearly": the reds of a picture brighten by a third under a warm balance — the very complaint the wheel
  answers ("the picture brightens when the person only wanted it warmer"), on the colours a warm balance is used on. The sentence is false by
  arithmetic; and the cost of the other form is known from D5's own words: `Decl.tables = 2` and about ten `f32` operations a pixel.
- **What to do.** D5 states the numbers. The live scenario `color_wheels` shows the owner a saturated chart under both forms — a screenshot each;
  his C33: how it looks is shown, never asked as words. The choice is the orchestrator's on that evidence; the per-pixel form is the reference
  editor's, and the apply waits for hdr's section 5 anyway.

## (4) The deltas

- **Four ADDED, no MODIFIED** — main's specs untouched: `plugins` "A plugin may bring 1D tables, and a pass reads one as a slot" (two scenarios);
  `video-fx` "Color Wheels grade the frame by Lift, Gamma, Gain and Offset" (five: the neutral, the anchors, the luma of the reference grey, one
  pass, beyond white in a 16-bit plan); `ui-controls` "A wheel is one control over passport rows" (three); `ui-reach` "Color Wheels are reached,
  dragged, reset and keyed in the effects window" (three). Every scenario has a TEST line; the six UI scenarios have PATH.
- The live scenario is named `scripts/live/color_wheels.py` in two TEST lines; task A.9 says the `src/` form is taken when the file lands.
- **A2.** The scenario "A balance keeps the luma of the reference grey" is true as written — and will read as F1's claim the day a person meets a
  saturated red. Its THEN says what is kept and what is not.
- **A3.** Three reserved tests stand in no TEST line of the deltas: t4910 (the disc's map, `kt-fx/tests/video_fx.rs`) — the ui-controls scenario
  "The drag is relative and does not stop" could carry it. (The curves' two are in that review.)

## (5) The numbers, the merges

- **Row 1306** — five cells, OPEN, mosh-sharp's block. **Tests t4907–t4914** — no test of these numbers in the tree.
- **Into orch's tip `ef91835a`.** `f-clr-002-propose` merges clean. `f-clr-001-propose` conflicts in `docs/found-defects.md` alone — row 1306 is
  added where orch's row 1307 (`wdo-design-a1a3a4`) stands beside 1305: adjacent lines. Resolved by rows with a three-way script
  (`/tmp/spec-r62-clr-ktkbLP/merge3.py`): orch's file and row 1306 between 1305 and 1307; the diff against orch's file is that one line. The file:
  `/tmp/spec-r62-clr-ktkbLP/fd-orch-001.md`. The two colour branches together conflict in `docs/features/README.md` alone — the rows F-CLR-001 and
  F-CLR-002, adjacent: both kept (`readme-merged.md` there).
- **On the assembled export** of orch + both proposes (`/tmp/spec-r62-clrm-tnIrQJ`): validate 79 of 79 (57 active and 22 specs); six guards rc 0.

## Advisories — words

- **A4.** D1's "For the orchestrator: A …, or the whole after section 5" is answered — the tasks' head can say the decision (A after the review, B
  after hdr's 5.4).
- **A5.** `hdr.rs:102` is cited for `enc(l) = round(255 · l^(1/2.4))`; that line is the doc of `Codes` ("2048 steps an octave from 2⁻²⁴ to 1"). The
  formula is the design's inverse of `:211` — cite `:211` for both, or say "the inverse, ours".

## Not verified — what a run would tell

- The catalogue guard t979–t983 by its Rust tests; the author's port ran on copies.
- Everything of the product: the slot, the table texture, the pass, the face at the running window; the deep form's `N` and its error (B).

---

# Review: color-curves at 9138eb71276c48c3fb0c3b0b6106b09c99568c29 — the propose of F-CLR-002, RGB/Luma curves and curves by attribute, wave W9 of F-FX-007 (mosh-sharp's, branch `f-clr-002-propose`: `6ff44391` + the merge of orch `7554b279`) — 2026-12-22, 22:46

Scope: item 5, second half, as a PROPOSE. Eleven files, +685/−7: the change's nine (`design.md` 335, `proposal.md` 108, `tasks.md` 77, five deltas
141), the card F-CLR-002 (+21/−6), its README row.

**Verdict: merge-ok 9138eb71276c48c3fb0c3b0b6106b09c99568c29 as a PROPOSE. No finding.** The curve row, the monotone interpolation, the one-table
plugin and the curve editor over the keyframe graph's gestures hold against the tree where each cites it (sections 1–2); the wave's lines wait for
the apply by a reason the guard gives (section 2); the deltas are five ADDED, fourteen scenarios with TEST, the six UI ones with PATH (section 3).
Tests t4915–t4924 are free; no row is taken; the merge into orch is clean (section 4). Advisories A1–A5, words.

## (1) The card's question and the owner's rule

- The card asked his decision: "the automation widget cannot be reused — the rule needs a decision from the owner". **The design answers it by
  reading:** the spec's requirement says "a window that lets you edit a value over TIME without this widget MUST NOT exist"
  (`openspec/specs/automation/spec.md:548`); a colour curve's axis is a value, not time. The rule book's shorter line (`src/apps/kt-app/CLAUDE.md:773-777`)
  is reworded at the apply to say KEYFRAME (task A.10), and the point gestures become one module both editors call — his item 221, "one widget, no
  copy", kept. **A1:** tell him so in the stage's report as a decision made from his own text; a question it is not, unless the orchestrator wants
  his word on it.
- **A2.** The same attribution as the wheels' A1: D1's "The owner's condition (2026-12-21…)" — his word is «open them»; the order of the apply is the
  card's condition kept.

## (2) The design against the tree

- **D0, D2.** `ParamType` has no curve (`kt-plugin-api/src/lib.rs:324`: `Num`, `Flag`, `Color`, `Choice`, `Text`, `Media`, `Ref`); the slot's `extra`
  is the road of "a row this build does not read" (`kt-model/src/plugin_slot.rs:34`); a keyframe curve is `ParamCurve`, `curve_value`,
  `apply_fx_auto` (`project.rs:5223`, `:4848`, `:5295`). No version moves.
- **D3, D4.** The monotone cubic (Fritsch–Carlson), the ends of a tone curve sliding along X, a cyclic curve on the ring. The integer luma is the
  program's (`color_grade.wgsl:11`: `(77r + 150g + 29b) / 256`); the tone stage is lookups and integers — exact on every GPU; the attribute stage
  is `f32` within the taps' tolerance class and off at rest; one pass.
- **D5, D6.** The grab radius `KEY_GRAB_PX = 9.0` (`automation.rs:29`), `key_at` (`:325`); `point_gestures.rs` is one module both editors call;
  t691 and t693 stay green (they exist: `layout_tests.rs:13113`, `reach_tests.rs:2351`).
- **D7.** The program's eyedropper (`eyedropper.rs:37`); the triple on an attribute curve; four points on the tone curves; the limit named — with
  `hue_hue` at work the picked hue is the screen's.
- **D8.** The wave's three lines are NOT in this propose, by a reason the guard gives: t980's frozen copy "wave W9" (`fx_catalogue.rs:449`) would
  turn right and the test red. They come with the apply's first commit, and the copy moves to W99 (task 0.3 — row 1306's nearest member). The
  author ran the guard's port on copies; not run here.

## (3) The deltas

- **Five ADDED, no MODIFIED:** `plugins` (two scenarios), `project-format` (one), `ui-controls` (four), `ui-reach` (two), `video-fx` (five). Every
  scenario has a TEST line; the six UI scenarios have PATH. The live scenario is named `scripts/live/color_curves.py` in two TEST lines; task A.9
  takes the `src/` form when the file lands.
- **A3.** Two reserved tests stand in no TEST line: t4916 (the interpolation — `kt-model/tests/curve_points.rs`, a new file) and t4922 (the base is
  one — `reach_tests.rs`). The scenarios "The seam is closed" and "The gestures on a curve" could carry them.

## (4) The numbers, the merge

- **Tests t4915–t4924** — no test of these numbers in the tree; no row of found-defects taken (1306 is the wheels').
- **Into orch's tip `ef91835a`:** clean, tree `167b27c7`. With the wheels merged after it: two conflicts — `docs/found-defects.md` (row 1306
  beside 1307) and `docs/features/README.md` (the two rows) — both resolved by rows, the files in the wheels' review, section 5; on the same
  assembled export validate 79 of 79 and six guards rc 0.

## Advisories — words

- **A4.** D7's "not in this change (D11)": the design has D0–D10 — name D9, where the limit is listed.
- **A5.** D7's limit is a thing seen and not built — the pick is from the screen, not from the effect's input: a row of found-defects at the apply
  (the one list of what was seen and not fixed), with the hint that stands meanwhile.

## Not verified — what a run would tell

- t980 with W9 in the tree (the author's port); the catalogue guard by its Rust tests.
- Everything of the product: the row's round trip, the interpolation at the seam, the pass, the editor at the running window; the deep form (B);
  the live scenario.
