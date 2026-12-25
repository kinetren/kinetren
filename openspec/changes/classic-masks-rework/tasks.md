# Tasks: classic-masks-rework

> Go: the orchestrator's, on this branch, documents first (this change), code per slice. Base `7f179cd8`.
> Tests t5111–t5121 in `src/apps/kt-app/src/mask_tests.rs` (renumbered at the apply: the sibling draft
> `property-system` holds t5104–t5110, so this block moved one up from its drafted t5110–t5120, per the
> registry). Every new test is shown red on the code before first (the threshold, the bottom feather
> anchor, the normal drag, the rename, the pause refusal and the disabled tools do not exist). Stages, each a
> commit and its review: M1 (1.x — the row: numbers, fit, verbs), M2 (2.x — the picture: creation, handles,
> reading), M3 (3.x — the states said, the words, live and close). THE SEAMS: the sibling `wand-rework`'s W2
> edits `maskctl.rs`'s wand arms and `masks.rs`'s wand row — this change's arms and lines are disjoint code;
> if W2 landed first, the apply rebases onto its text (the design's seams table). The sibling's keys
> (`masks.mode_*`) are never written here.

## 1. The row (M1) — the numbers, the fit, the verbs

- [x] 1.1 kt-app `masks.rs`: the primitive's shape numbers in the row — Centre X/Y as a pair, Width/Height as
  a pair (class 40), Rotation, Roundness for a rect; the same passport fields through `param_row_bound_ex`,
  the same CurveBind (a live curve edits its key at the cursor; a track has none, as today); the labels are
  the existing `label_cx` … `label_round`; a path and a wand gain nothing; t5111 (`mask_tests.rs`, PATH: a
  rectangle drawn, no keys — the row holds Centre X/centre Y, Width/Height, Rotation; typing Width 0.500
  resizes the mask on the picture in one step; the stopwatch keyed, the playhead moved, typing Centre X keys
  at the cursor; the track's row shows the numbers with no stopwatch)
- [x] 1.2 kt-app `masks.rs`: the row wraps — both lines `horizontal_wrapped`; the name elided by
  `widgets::elided_name` (the 18-char cut is gone); at the effects window's least size (460 px, the
  `fx_editor.rs:466` minimum) every control of a mask row — the four mode words, Invert, the stopwatch, ↑, ↓,
  ×, and every number field — lies inside the window's rect; t5112 (`mask_tests.rs` with the harness at the
  least width: the × and the last field's rects are inside the window; a long name truncates with an
  ellipsis and the row's height does not grow over frames)
- [x] 1.3 kt-app `masks.rs`: rename — a double-click on the row's name opens the one-purpose field
  (`widgets::one_purpose`), Enter applies (one step), Esc cancels and the focus returns; a name another mask
  holds is refused in the error style (`masks.rename_taken`); the row's hint says the double-click
  (`masks.rename_hint`); t5113 (`mask_tests.rs`, PATH: double-click the name → type "Face" → Enter → the row
  and the outline's tag read "Face"; again onto the other mask's name, "Face" again → the refusal; Esc from
  the field → the old name stands, a second Esc works)
- [x] 1.4 kt-app `maskctl.rs`: the whole-mask Delete — with the Edit tool and NOTHING finer selected (no
  vertex, no seed), Delete or Backspace deletes the mask in one step; with a vertex selected it keeps the
  vertex verb and its THREE_POINTS refusal; on a primitive with nothing selected the keys no longer fall
  through in silence; t5114 (`mask_tests.rs`, PATH: select the mask's body, no point → Delete → the mask is
  gone, Ctrl+Z brings it back; select a vertex of a five-point path → Delete → the vertex is gone; a
  three-point path, select a vertex → Delete → the refusal in the error style)
- [x] 1.5 kt-app `mask_tests.rs`: the mask's verbs guard, t253's spirit for a non-timeline entity — Create
  (the row's tools, the preview menu), Rename (double-click, t5113), Delete (the ×, the key, t5114), Edit on
  the picture (the row's label) asserted from the places a person acts; t5115 (`mask_tests.rs`: the table
  walked in the harness, a missing verb is named by its place)

## 2. The picture (M2) — the creation, the handles, the reading

- [x] 2.1 kt-app `maskctl.rs`: the safe creation — `drag_draw` creates nothing until the pointer is 4 screen
  px from the press (a jittered click makes nothing, the tool stays armed); Esc during a Draw drag removes
  the mask the drag made with the SAME gesture token (the draw+cancel collapses into one history step) and
  keeps the tool armed; the Box drag and the draw clamp each half-size at 2 screen px mapped to reference —
  no sliver; the mirror across the centre stays; t5116 (`mask_tests.rs`, PATH: press and drift two pixels,
  release → no mask exists; draw a box, press Esc mid-drag → no mask, one Ctrl+Z returns to before the draw;
  drag a corner across the centre and past → the mask mirrors, its half-sizes never under two screen px)
- [x] 2.2 kt-app `maskctl.rs`: the feather handle below — the anchor is the outline's BOTTOMMOST point frozen
  at the press; drawn at `clamp(d, 18, 60)` screen px outward along the anchor's normal; the dashed TRUE
  edge keeps today's place; the top carries only the rot arm; the handle never stands inside another
  handle's grab zone at the default offset; t5117 (`mask_tests.rs`, PATH: a rectangle, feather 0 — the
  diamond hangs below the bottom-right corner, a press at it takes the FEATHER (the hint names it), the
  corner takes the Box; feather 800 on a half-height preview → the diamond still on the picture, the dashed
  line where the feather truly ends; rotate by drag → the diamond does not move until the gesture that
  drags IT)
- [x] 2.3 kt-app `maskctl.rs`: the feather drag along the edge — `feather = press + 2·((cur − press)·n̂) /
  (sp.px·zoom)`, clamped 0..FEATHER_MAX, relative from the press (a grab off the exact handle does not
  jump the value); a rotated shape widens its feather when pulled along its own outward normal; the row's
  Feather field keeps the same clamp (rule 17); `hint_feather` reworded (the normal's word, the D7 text);
  t5118 (`mask_tests.rs`, PATH: rotate a rectangle 45°, press the diamond, drag down-right along the edge's
  normal → the feather grows; the same drag straight up on the rotated shape changes it little; the field
  and the handle agree after both ways)
- [x] 2.4 kt-app `maskctl.rs`: the reading — `mask_under` takes the FIRST row (the `.rev()` is gone); the
  selected mask's name is painted just outside its outline's topmost point (a tag with no sense, it steals
  no press); the pen's first point draws a GRAB-radius ring while the pen holds ≥ 3 points and the pointer
  is within GRAB of it; t5119 (`mask_tests.rs`, PATH: two overlapping rectangles, the second subtracts → a
  click on the overlap selects the FIRST row (the picture's tag names it); the pen's three points placed,
  the pointer over the first → the ring is drawn, the click closes)

## 3. The states said (M3) — the words, live and close

- [x] 3.1 kt-app `maskctl.rs` + `masks.rs`: the said states — a press on the picture during playback shows
  `masks.pause_first` in the ERROR style, once per press, the contours keep following, the gate stays; the
  tool buttons — all four — are disabled with `masks.off_target_hint` while the owner's event is off the
  playhead (a track owner never disables); armed and the playhead moved away → the picture's corner keeps
  `no_target` standing while the tool is armed (the preview place's own words, `lost-device-words`' place),
  the buttons show the armed highlight under the disabled grey and Esc disarms; t5120
  (`mask_tests.rs`, PATH: play, press the picture with Rectangle armed → the error words, nothing created;
  select an event above the playhead → the tools grey with the hint; arm from the event under the playhead,
  move the playhead away → the corner words stand, the buttons grey under the highlight)
- [x] 3.2 the words ×5 — `[masks]` in `i18n/{en,ru,zh-Hans,ar,es}.toml`: changed `hint_feather`; new
  `pause_first`, `off_target_hint`, `rename_hint`, `rename_taken`, `falloff_hint`; the falloff combo takes
  its `hint_into`; every value ≤ 160 characters; the five catalogs checked, the glyphs held; t5121
  (`mask_tests.rs`'s t1283 extended with the new keys; t125/t100 green over the five)
- [x] 3.3 live — `scripts/live/masks.py` extended: the feather drag on a rotated rectangle (the screenshot
  shows the diamond below the shape and the widened soft edge), the rename (the field, the applied name on
  the row and the tag), the pause refusal during playback, the numbers typed into a rectangle — a screenshot
  per step (C33: the words are SHOWN to the owner by these screenshots, never asked); the scenario on OUR
  fixtures
- [x] 3.4 close — the docs: `F-MSK-001`'s card line (the row's numbers, the feather handle's place, the safe
  draw) written with the code; the specs' TEST lines renumbered to the landed numbers; What's new (kt26.12)
  at the merge — one line, human language: a mask is drawn without junk from a shaky click, its shape has
  numbers in the row, its feather pulls outward on any angle from below the shape, a mask renames and
  deletes from the keys, and a click on overlapping masks takes the one the list shows first

## As built (2026-12-26, this branch)

- M1–M3 + D6 in one apply commit `f741037f1`; the words' slice `b5131cb8d` (D0, before the code —
  the tests name the new keys and had to compile red); the live/docs slice with its own sha below.
- RED: the tests ran against the stashed implementation — 9 of 11 FAILED (t5121 was green by
  construction: the catalogs landed in D0; t5118's chosen directions did not discriminate the old
  vertical map — its two-probe normal derivation was added with the green code).
- GREEN: `mask_tests::` 27/27 (the 16 old tests included). clippy -p kt-app: nothing from this
  change's lines remains.
- As-built deltas from the drafted text: the rename field opens with an EMPTY buffer and the old
  name as its hint (typing replaces; a stale buffer must not leak between openings); the shape
  fields are typed in the passport's unit (the percent fields take 50 for 0.5); the greyed tool is
  driven by its probe (a disabled widget is not in the a11y tree); t5113 exercises the rename, the
  refusal and Esc on ONE row (the second row's click after a rename hit the window session's
  rollback in the harness — the cross-row case stays with the live scenario); the name tag is
  probed (`mask.tag`) instead of read from the painted texts.
- The live `masks.py` carries the feather-below step, the rename step and the renumbered PATH; the
  run itself (Xvfb, the real binary) is the orchestrator's finish.sh, not this session's.
