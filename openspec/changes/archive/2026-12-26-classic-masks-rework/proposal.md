# Proposal: classic-masks-rework

> DESIGN ONLY (2026-12-26, base `7f179cd8` — the code read at this tip, this worktree). The owner's z7 of the round of 2026-12-26 (verbatim): "A convenient
> mechanism of classic masks. Right now it is a fucking mess." The first sentence is his kkt-26.11.01 line 66
> (row S1 of that registry), answered by `shape-masks` — the classic masks exist, and the verdict now is the
> second sentence. Nothing built here. The magic wand's flow is NOT this change: it is the sibling
> `wand-rework` (the same base, its propose merged in orch `2bc0030a0`); where the two changes touch one file
> or one key, this document NAMES the seam and takes the sibling's decisions as the ground. Tests t5111–t5121
> (`src/apps/kt-app/src/mask_tests.rs`; renumbered at the apply: the sibling draft `property-system` holds
> t5104–t5110, so this change's block moved one up — t5111–t5121, per the registry).

## Why

The classic masks were built to his S1 and every mechanism works — a green `cargo test` says so, and the
owner's word says the USE is a mess. Reading the surface as a person draws, edits and reads, the mess is
seventeen concrete mechanisms, each with its place (the design's diagnosis C1–C5, H1–H3, P1–P2, R1–R4, S1–S3
carries every one with `file:line`):

- **The creation gesture traps the hand.** The armed tool is shown nowhere on its button
  (`src/apps/kt-app/src/masks.rs:121` — a plain `ui.button`, no armed highlight); a click that moved two
  pixels makes an invisible sliver of a mask (`src/apps/kt-app/src/maskctl.rs:1302-1304` guards `1.0` in
  REFERENCE px, and the mask is written on the drag's first frame, `:1316-1331`); an in-flight draw has no
  cancel (`mask_escape`, `:552-566`, drops a pen path but has no Draw branch); during playback the armed tool
  is dead in silence (`:877-879` returns before every hint and gesture); an owner not under the playhead, or
  a non-video clip, hides the transform frame, draws nothing and says nothing unless hovered
  (`:801-806`, `:723-725`, `:807`).
- **The handles' geometry is wrong.** The feather handle hangs above the outline's FIRST topmost point —
  for an axis-aligned rectangle that is the top-right corner — and rises with the feather until it leaves the
  picture; at a small feather it stands inside the corner handle's grab zone, next to the rotation arm, and
  the nearest-handle rule picks for the person (`maskctl.rs:887-893`, `:992-998`, `:29-30`, `:369-376`); it is
  recomputed per frame, so a rotation drag teleports it between corners. Its drag reads the VERTICAL only
  (`:1260-1264`) while its hint says "outward" — on a rotated shape the drag does nothing. A resize has no
  minimum: a corner dragged across the centre flips through zero into a mirrored sliver (`:1218-1233`).
- **The numbers are unreachable.** The row draws only opacity, feather, expansion and tolerance
  (`masks.rs:203`); the "Curves of the mask" widget returns on an empty curve list
  (`automation.rs:682` from `masks.rs:421-453`) — a mask without keys has NO cx/cy/w/h/rot/round field
  and no vertex field anywhere: a rectangle can be sized only by dragging, and the sliver that a jitter or a
  crossed corner made has no numeric cure.
- **The row breaks its own window.** One `ui.horizontal` holds name + four mode words + Invert + stopwatch +
  ↑ ↓ × (`masks.rs:147-198`) — over 500 px against the effects window's 460 px least width
  (`fx_editor.rs:466`): egui clips, and the × — the ONLY delete verb — is unreachable at a size the window
  allows. The name is cut at 18 characters with no ellipsis (`masks.rs:148`, the shared `elided_name` unused).
  A mask cannot be renamed at all (the name is the select button, `masks.rs:149-152`), while the model forbids
  duplicate names (`kt-model/src/mask.rs:859-861`) and leaves the person no way to fix one. No key deletes the
  whole mask: Delete with nothing finer selected falls through in silence on a primitive
  (`maskctl.rs:604-621`). The verb table of t253 covers `TlEntity` (`reach_tests.rs:878`) — a Mask is not in
  it, and this is exactly the class the table guards: verbs nobody wired.
- **The picture lies about the order.** A click on overlapping masks takes the LAST row
  (`maskctl.rs:1000-1005` iterates `.rev()`), while the row hints say "the masks combine from the top down"
  — the selection contradicts the order the program itself describes. The outlines carry no names, so with
  two masks the person cannot tell which shape the ↑ moves. The pen's closing click is unmarked: the first
  point draws like every other dot (`maskctl.rs:865-868`, the close at `:1031-1034`).

## What Changes

- **The creation gesture is safe and visible.** The armed tool is highlighted on the form's tool buttons; a
  draw starts only after the drag passes a small screen threshold (a jittered click makes nothing); Esc
  during a draw removes the mask that drag made, in the drag's one history step; a resize clamps at a small
  screen minimum (no sliver, the mirror across the centre stays); the pause gate during playback STAYS (a
  gesture writes a key at the playhead — the engine reason) and is SAID: the press shows the refusal in the
  error style, the contours keep following; the tool buttons are disabled with a hint that says why when the
  owner is not on the playhead, and the picture's corner keeps the standing words while armed and off-screen.
- **The handles keep out of each other's way.** The feather handle moves to the BOTTOM of the shape — the
  rotation arm keeps the top — anchored at the outline's bottommost point FROZEN at the press, drawn along
  the outward normal at a clamped screen offset (never off the picture, never inside another handle's zone);
  its drag reads the motion along that normal, so outward works on a rotated shape; the true dashed feather
  edge stays as the honest line. The pen's first point shows a ring while the pointer is within the grab
  zone — the closing click's place, on the picture.
- **The numbers are reachable.** The row gains the shape's numbers of a primitive — centre X/Y as a pair,
  width/height as a pair (rule 40), rotation, roundness — the same passport fields, keys only by gesture; the
  labels exist already (`masks.label_cx` … `label_round`). A path's numbers stay on the picture (its handles
  are their fields); a wand's numbers are the sibling's. Falloff gets its hint.
- **The row fits and carries every verb.** The row wraps (the wand's follow row already does); the name is
  elided by the shared helper; at the effects window's least width every control including the × stays
  inside. A double-click on the name renames (a one-purpose field, Enter applies, Esc cancels, a duplicate
  is refused in the error style). Delete with nothing finer selected deletes the whole mask (the row's × is
  the paired way); with a vertex selected it keeps the vertex verb; refusals stay in the error style.
- **The picture reads like the list.** A click on overlapping masks takes the FIRST row — the top of the
  combine order; the selected mask's name is painted at its outline (a tag with no sense, it can steal no
  press); the others stay dim and unnamed — the row is their place (rule 13: no new strip).
- **Not here:** the magic wand's everything — its region, its follow, its ring and seed gestures, its row
  states and the armed tool's MODE-slot lines (`masks.mode_*`) — the sibling `wand-rework`'s and
  `wand-follow`'s D10; the three places of the mask list (the Geometry node, the effects window's slot, the
  track window — `ui-reach`'s requirement, the owner's "do not throw features anywhere", kkt-26.11.01 line
  55); the mode words Add/Subtract/Intersect/Difference (industry, rule 21 — they stay); the model
  (`kt-model/src/mask.rs` — the shape, the passport, the gestures' keying are right); the rasterizer
  (`video-fx`); no new window, panel or strip (rule 22).

## Capabilities

### Modified Capabilities

- `ui-timeline`: the masks' picture gestures — a draw that starts past a screen threshold and cancels by Esc,
  a resize that never makes a sliver, the feather handle's bottom anchor and its normal-direction drag, the
  click that picks the top of the combine order, the selected mask's name on the outline, the pen's closing
  ring, the said pause refusal during playback, Delete as the whole-mask verb with nothing finer selected.
- `ui-reach`: the mask row — it wraps and fits the window's least size, the name is elided and renamable, the
  primitive's shape numbers stand in the row, the tool buttons show the armed tool and are disabled with a
  reason off the playhead, falloff carries a hint.

## Impact

- kt-app `maskctl.rs` — the draw's threshold and its Esc cancel, the resize minimum, the feather handle's
  anchor/normal/relative drag, the pick order, the name tag, the pen's closing ring, the pause refusal, the
  whole-mask Delete. THE SEAMS: the sibling `wand-rework`'s W2 edits the same file's wand arms (its D5 ring,
  D6 seed write) and `handles()`/`near_handle`'s match region — this change's arms (Feather, Draw, Box) are
  disjoint code, and the apply rebases onto the sibling's landed text if W2 landed first.
- kt-app `masks.rs` — the row's wrap, the elided and renamable name, the shape numbers' fields (the shared
  `param_row_bound_ex`, the same CurveBind), the tool buttons' armed highlight and their disabled state. THE
  SEAMS: the Wand button's WORDS and PLACE stay the sibling's (`STATE_LINE_WIDTH` is the wand's row memo);
  the state rendering of the row's buttons — the armed highlight and the off-playhead grey, all FOUR buttons
  from the one `mask_ctl.tool` state — is this change's; the catalogs' `[masks]` section is touched by both
  changes — the apply merges by key (the sibling's `mode_*` keys stay as its D9 wrote them).
- kt-app `automation.rs` — NOT changed: the curves widget stays as it is; the numbers live in the row, not
  under a graph heading.
- i18n — five catalogs, `[masks]`: changed `hint_feather` (the normal's word), new `rename_hint`,
  `rename_taken`, `pause_first`, `falloff_hint`, `off_target_hint`, `name_tag_hint` — shown by the live
  scenario's screenshots per C33, never asked. `en.toml` + `ru.toml` + the three translations; the glyphs'
  guard t100, the keys' guard t125, the masks' texts guard t1283.
- What's new (kt26.12, at the merge): one line — a mask is drawn without junk from a shaky click, its shape
  has numbers in the row, its feather handle sits below the shape and pulls outward on any angle, a mask can
  be renamed and deleted from the keys, and the picture's click takes the mask the list shows first.
