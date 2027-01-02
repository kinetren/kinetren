# Design: classic-masks-rework

> DESIGN ONLY, revision 1 (2026-12-26), base `7f179cd8`. The owner's z7 of the round of 2026-12-26
> (verbatim): "A convenient mechanism of classic masks. Right now it is a fucking mess." — the repeat of his
> kkt-26.11.01 line 66 ("A convenient mechanism of classic masks.", row S1), which `shape-masks` answered in
> 2026-11. A repeated remark = the class was not taken: the mechanisms below are that class. Documents only.
> The code read at this tip: `src/apps/kt-app/src/{masks.rs,maskctl.rs,mask_tests.rs}`,
> `src/libs/kt-model/src/mask.rs`, `src/apps/kt-app/src/automation.rs`, the `[masks]` catalogs, the specs
> `ui-timeline` ("Masks are drawn and edited on the preview picture with the frame's gestures") and
> `ui-reach` ("Masks live where a person looks for them"). THE SIBLING: `wand-rework` (the same base; its
> propose merged in orch `2bc0030a0`) owns the magic wand — its diagnosis, gestures, words and states' places
> are the masks-area ground this change REUSES and names; it does not own a line of the classic flow.

## The diagnosis — why "a fucking mess"

The owner's two sentences: the first asks for the CLASSIC mechanism (rectangle, ellipse, pen, the params) —
it exists; the second is the verdict on its use. Each fault below is a mechanism with its place, read as a
person works: arm a tool, draw, take a handle, type a number, read the picture.

### The creation — C1–C5

- **[C1] The armed tool is nowhere on its button.** `masks.rs:121` draws the four tool buttons with
  `ui.button(label)` — no selected state, no highlight; after the click the form looks exactly as before.
  The only sign of the armed state is the crosshair over the picture (`maskctl.rs:1011-1016`, set under
  `resp.hovered()`). A state visible through a highlight must be highlighted (checklist 9's own class); and
  the armed tool's gestures are said only under the pointer (`maskctl.rs:1006-1024`) — the MODE slot that
  answers this is the sibling's D7, taken here for the classic tools as it takes the wand.
- **[C2] A jittered click makes a junk mask.** The draw's degeneracy guard is `hx < 1.0 || hy < 1.0` in
  REFERENCE px (`maskctl.rs:1302-1304`) — on a 1920-wide source that is a fraction of one screen pixel; any
  press that drifts two pixels creates the mask (written on the drag's FIRST frame, `:1316-1331`). The
  person now owns an invisible sliver: no handles fit it, no field can find it (P1), and the only cure is
  finding its row and pressing the × (which R1 clips). A drawing tool must not turn a shaky click into an
  entity (t254's class: the click reaches its target — here the click's target is "nothing", and the drag's
  two pixels exceed it).
- **[C3] An in-flight draw cannot be cancelled.** `mask_escape` (`maskctl.rs:552-566`) drops an unfinished
  pen path, disarms a tool, ends editing — and has no branch for a Draw drag in flight. The mask already
  exists from the drag's first frame; Esc during the drag does nothing to it. Checklist 38's cancel ("Esc,
  a right click or a click on nothing disarms, with the model untouched") is half-built: it holds for the
  pen, not for the rectangle and the ellipse.
- **[C4] During playback the armed tool is dead in silence.** `maskctl.rs:877-879` returns `true` before the
  hints, the cursor and every gesture: the contours follow the animation, the handles hide — right — and a
  press does NOTHING, says NOTHING (the hint code stands below the return, `:1006-1024`). The gate itself is
  right: a mask gesture keys at the cursor (`Mask::write_gesture`, `kt-model/src/mask.rs:578-600`), and a
  running playhead would smear keys along the play — an engine reason, not "to avoid thinking" (checklist 2).
  The sin is the silence (rule 16: an impossibility is an error, not a dead press).
- **[C5] An owner off the playhead blanks the picture silently.** `maskctl.rs:801-806`: the owner's event is
  not under the playhead → return `true` — the R.64 frame is hidden, no contours are drawn, and the
  `no_target` word stands only while the pointer is over the picture. A non-video clip does the same through
  `:723-725` (`mask_view` → `None`) and `:807`. The person armed a tool from a form, and the preview lost
  its frame and drew nothing, for no word he was given (rule 34: warned before the action).

### The handles — H1–H3

- **[H1] The feather handle's place is wrong three ways.** It hangs above the outline's FIRST topmost point
  minus `d + 10` px (`maskctl.rs:887-893`), where `d = feather/2 · px · zoom` grows with the feather:
  (a) at a wide feather the handle runs off the picture — the control its own size pushes away;
  (b) at a small feather it stands 10 px above the first topmost point — for an axis-aligned rectangle that
  is the top-RIGHT corner (the winding starts at `corners[0] = (hw, −hh)`, `kt-model/src/mask.rs:761-776`,
  and `min_by` keeps the first of the ties, `:890`) — inside the corner Box handle's GRAB = 14
  (`geomctl.rs:32`), while the rotation arm hangs 22 px above the top-edge CENTRE (`maskctl.rs:29-30`,
  `:369-376`): on a small mask the feather diamond, the rot circle and the corner handles sit in one grab
  pile, and `near_handle` picks the nearest (`:992-998`) — the person takes the resize when he aims at the
  feather;
  (c) the anchor is recomputed every frame, so during a rotation drag the feather handle teleports between
  corners — a control that moves under a gesture that does not touch it.
- **[H2] The feather drag reads the vertical only.** `maskctl.rs:1260-1264`: `up = press_c.1 − pc.1`; the
  hint says "Drag outward to widen the feather" (`[masks] hint_feather`). On a rotated shape outward is not
  up: the person pulls along the edge, the feather does not move, and the words promised it would (a control
  says what it does before it is pressed — class 33; the words lie).
- **[H3] A resize has no minimum.** The Box drag takes `l.0.abs()` (`maskctl.rs:1218-1233`): a corner dragged
  across the centre flips through zero into a mirrored sliver — the shape passes through degenerate and grows
  the other way under the pointer. Combined with C2, a degenerate mask is a normal outcome of an imprecise
  gesture, and P1 leaves no numeric cure.

### The params — P1–P2

- **[P1] The shape's numbers exist nowhere.** The row draws only `["opacity", "feather", "expansion", "tol"]`
  (`masks.rs:203`); the "Curves of the mask" widget is the automation widget, which returns on an empty
  curve list (`automation.rs:682`, reached from `masks.rs:421-453`) — a mask WITHOUT keys has no
  cx/cy/w/h/rot/round field and no vertex field in any place. The person can only drag; the person who wants
  a rectangle of exactly the title's size, or a cure for the sliver of C2/H3, has nothing. Every number is a
  passport row (`Mask::specs`, `kt-model/src/mask.rs:359-396`) — the model is ready; the row shows four of
  the ten-plus rows. The paired way of a gesture (rule 17) is missing for the shape.
- **[P2] Falloff has no words.** The combo `masks.rs:213-218` is the row's only control without a
  `hint_into`; Smooth and Linear differ invisibly until rendered. One sentence is owed.

### The row — R1–R4

- **[R1] The row overflows its window and clips the delete verb.** The whole first line is one
  `ui.horizontal` (`masks.rs:147-198`): name + four mode words + Invert + stopwatch + ↑ ↓ × — over 500 px
  against the effects window's least width 460 (`fx_editor.rs:466`). egui clips: at a size the window
  ALLOWS, the × — the ONLY delete verb of a mask — is unreachable. The wand's follow row already wraps
  (`masks.rs:281`); the classic row does not. Checklist 7 ("the text fits") fails not on a long name but on
  the row's own width.
- **[R2] The name is cut without an ellipsis.** `masks.rs:148`: `m.name.chars().take(18)` — a hard cut,
  while the shared `widgets::elided_name` exists (checklist 7, closed by t255 — this row never took it).
- **[R3] A mask cannot be renamed.** The name is the select button (`masks.rs:149-152`); there is no field,
  no menu item, no gesture. The model FORBIDS duplicate names (`MaskError::DuplicateName`,
  `kt-model/src/mask.rs:859-861`) — a person who made two masks cannot tell them apart by name and cannot
  fix it. Class 28 ("nothing created is a dead end: what a person can make, the person can … change"); and
  the machine guard of this class, t253's `verbs()` (`reach_tests.rs:878`), covers `TlEntity` — a Mask is
  not a timeline entity, so the gap sat outside every guard. This change gives the mask its own verbs check.
- **[R4] No key deletes the whole mask.** `mask_keys` (`maskctl.rs:570-622`) removes a selected VERTEX and
  refuses under three points; with nothing selected on a primitive it falls through in SILENCE
  (`:604-621`). The whole-mask verb is the row's × alone (clipped by R1), reachable by no key, and the
  preview menu creates masks but says nothing about the one being edited.

### The picture's reading — S1–S3

- **[S1] The click picks the BOTTOM of the combine order.** `mask_under` iterates `.rev()`
  (`maskctl.rs:1000-1005`): on overlapping masks the press selects the LAST row — while the row hints say
  "the masks combine from the top down" (`[masks] up_hint`) and the rasterizer combines top to bottom. The
  selection contradicts the order the program itself describes; every other editor picks the topmost.
- **[S2] The picture carries no identity.** All masks draw dim, the selected accent (`maskctl.rs:831-856`);
  no name stands anywhere on the picture. With two masks the person cannot tell which outline the ↑ moves;
  the ORDER arrows reorder shapes he cannot name on the canvas he is looking at. The row is the only place
  the names live, and the eyes are on the picture (rule 13's own test: the fact exists, the place the person
  looks does not show it).
- **[S3] The pen's closing click is unmarked.** The first point draws like every other 8×8 dot
  (`maskctl.rs:865-868`); the close is a click within GRAB of it (`:1031-1034`) or Enter — said only in the
  hint (`[masks] hint_pen`). The affordance the gesture needs (which point closes?) is painted nowhere.

**What is right and stays:** the three places of the list and the one widget (ui-reach's requirement; the
owner's "do not throw features anywhere", kkt-26.11.01 line 55 — a limit he set); the industry words —
Rectangle, Ellipse, Pen, Add, Subtract, Intersect, Difference, Invert, Opacity, Feather, Expansion, Tolerance
(rule 21, t756c); the mode as a row of four words, one click, all visible (shape-masks' decision, as the
conform rule); the passport fields with limits and keys only by gesture (R.67); the pen's click/click-drag
verbs and Esc's two-step end (`mask_escape`, checklist 38's cancel); one gesture one history step
(`commit_masks` with the gesture token; t1276); the draw's modifiers Shift/Alt as they are; a click on empty
picture still plays and pauses (t1282); the wand's row, ring, seeds, states and words — the sibling's, not
re-proposed; the model's shapes, passport and gesture keying (`kt-model/src/mask.rs`) — right as built.

## D1. The armed state is on the buttons; the safe creation

- **The form shows the armed tool.** ALL FOUR tool buttons (the Wand's words and place stay the sibling's;
  the state rendering of the row's buttons is this change's) draw from `mask_ctl`'s tool: the armed one as a
  selected label, the others plain (one state, one truth — `mask_ctl.tool`; the preview menu arms the same
  state, so the form's highlight follows a menu arming too). No new state is invented.
- **A draw starts past a screen threshold.** `drag_draw` creates nothing until the pointer is 4 screen px
  from the press (half the drawn dot's width: `DOT` is 4.0 and the dot is drawn `DOT * 2` = 8 px across);
  below it, a release makes nothing and the tool stays armed
  — a jittered click is a click (its today's meaning: nothing, `maskctl.rs:1079`). The mask is still created
  on the first frame PAST the threshold and reshaped by the same gesture token: t1276's one undo step stands.
  The threshold is SCREEN px measured on `press_c` ↔ the pointer's canvas position (`View::canvas_of_screen`)
  — quality-independent.
- **Esc cancels a draw.** `mask_escape` gains the Draw branch before the tool branch: with
  `drag.grab == Grab::Draw`, the mask the drag made (its id is in `drag.start`) is removed with the SAME
  gesture token (the whole draw+cancel collapses into one history step — `apply_coalesced`), the drag is
  cleared, the tool stays armed. A pen path keeps its today's first-branch drop.
- **A resize never makes a sliver.** The Box drag and `drag_draw` clamp each half-size at 2 screen px mapped
  to reference (`2 / (sp.px · zoom)`); the mirror across the centre STAYS (`abs()` is the standard feel — the
  handles swap sides and the drag keeps working); what ends is the flip through a degenerate zero. The
  numeric cure for a shape too small to grab is D4's fields.

## D2. The feather handle below; the drag along the edge

- **The top is the rotation's, the bottom is the feather's.** The feather handle's anchor is the outline's
  BOTTOMMOST point (the first of the ties, as today's `min_by` picks), FROZEN at the press for the whole
  gesture — no teleport during a rotation (H1c). For every shape the top then carries only the rot arm
  (primitives) and the corner handles; the bottom carries the feather. The bottommost point of an
  axis-aligned rectangle is the bottom-right corner; the feather diamond hangs BELOW it — clear of the corner
  handle's zone at the default offset.
- **The offset is clamped, the true edge stays.** The handle is drawn at `clamp(d, 18, 60)` screen px outward
  along the anchor's outward normal (the orientation `offset` already computes, `maskctl.rs:294-308`): never
  inside another handle's grab (18 > GRAB 14), never off the picture (60), and the DASHED TRUE EDGE keeps
  today's drawn place (the honest line of the real feather; the painter clips it naturally when it is big).
- **The drag reads the normal, relative from the press.** `feather = press_feather + 2 · ((cur − press) · n̂) /
  (sp.px · zoom)`, clamped 0..FEATHER_MAX — outward along the anchor's normal works on a rotated shape (H2);
  relative, so a grab off the exact handle does not jump the value (the sibling's D5 ring map, reused); the
  factor 2 is the centred feather's, as today (`:1263`). The row's Feather field is the paired way and keeps
  the same clamp (rule 17).
- **The pen's closing ring.** While the pen has ≥ 3 points and the pointer is within GRAB of the first point,
  the first dot draws a ring of GRAB radius — the closing click's affordance on the picture (S3); paint only,
  no sense, it steals no press. The words already say the close (`hint_pen`, and the sibling's `mode_pen`).

## D3. The pick order follows the combine order; the name stands on the outline

- **A click takes the FIRST row.** `mask_under` drops `.rev()`: on overlapping masks the press selects the
  topmost row of the list — the combine order the hints describe (S1). One line, one test.
- **The selected mask's name is painted at its outline.** A small tag (the name, the selection colour) just
  outside the outline at the selected mask's topmost point, offset 14 px outward along its normal; the tag is
  PAINT ONLY — no sense, it can steal no press, and if it visually meets the rot arm on a small primitive the
  handles still win (a Label over a handle is paint, not a widget). The others stay dim and unnamed: the row
  is their place (rule 13 — no new strip, no labels for every mask).

## D4. The numbers are in the row

- The row's numbers line gains the primitive's shape rows: Centre X and Centre Y as a pair, Width and Height
  as a pair (class 40: "a pair of numbers stands on one row"), Rotation, and Roundness for a rect — the SAME
  passport fields through the same `param_row_bound_ex`, the same CurveBind (a live curve edits its key at
  the cursor; a track has no bind, as today). The labels exist: `masks.label_cx` … `label_round`, written for
  the curves' labels — reused, no new words for them.
- A PATH gains no fields: its numbers are meaningless to type, its handles are their fields, and the vertex
  rows stay in the curves widget when keyed. A WAND's numbers (tolerance) are the sibling's row word; not
  touched here.
- The numbers line is where the passport fields already stand (`masks.rs:200-223`); the shape fields join it,
  the line wraps with the row (D5's wrap). Falloff gains its hint (P2).

## D5. The row fits its window and carries every verb

- **The row wraps.** Both lines are `horizontal_wrapped` (the wand's follow row's own widget, `masks.rs:281`):
  at the effects window's least width 460 nothing is clipped — the × and every control stay inside. A harness
  test at the minimum size asserts the delete button's rect is inside the window (R1's guard).
- **The name is elided by the shared helper.** `widgets::elided_name` replaces the 18-char cut (R2).
- **Rename.** A double-click on the name turns it into a one-purpose field (`widgets::one_purpose`, Enter
  applies — class 37; Esc cancels, the focus returns — checklist 14); a name that collides is refused in the
  error style with the taken name named (the model's `DuplicateName` becomes a word the person sees). One
  step per rename.
- **Delete by key.** Delete (or Backspace) with the Edit tool and NOTHING finer selected (no vertex, no seed
  — a vertex or a seed selected keeps today's verbs) deletes the whole mask: one step, the row's × is the
  paired way. On a path's third-to-last vertex the vertex verb keeps its THREE_POINTS refusal (error style,
  as today); the whole-mask verb has no refusal — it is always possible.
- **The verbs are machine-checked.** A mask_tests guard in t253's spirit: Create (the tools, the menu),
  Rename (double-click), Delete (×, the key), Edit on the picture (the row's label) — each asserted from the
  places a person acts, so no mask verb is lost again outside TlEntity's table (R3's class).

## D6. The states said where they are (reused, named)

- **The pause refusal.** During playback a press on the picture (any tool) shows the refusal
  `masks.pause_first` — "Pause to edit masks: a gesture writes a key at the playhead" — in the ERROR style
  (rule 16), once per press, while the contours keep following (t1282's behaviour stands). The gate itself
  stays: the engine reason (keys at the cursor) is real. The armed tool's standing words off the picture are
  the sibling D7's mode slot — `masks.mode_rect`, `mode_ellipse`, `mode_pen`, `mode_edit` exist as its keys;
  this change adds NO mode-line word and edits none of theirs.
- **The owner off the playhead.** The tool buttons — all four, armed included — are DISABLED with the hint
  `masks.off_target_hint` ("Move the playhead over this event to draw its masks") when `mask_owner_live` is
  false (a track owner is always live): the greyed control's hint says why it is greyed (checklist 10's
  disabled rule, the t4625 mechanism), and the preview menu keeps its refusal for the same case (today's
  `refuse(why.key())`). Armed and greyed show together — the armed highlight under the disabled grey, the
  hint says why, Esc disarms (checklist 38's cancel); one rule, no exception, so the Wand cannot arm into
  the same blank picture (C5's class, every place). If the playhead moves away WHILE armed, the picture's
  corner keeps the standing words while the tool is armed — the preview place's own words, the place
  `lost-device-words` built for a missing device (reused: the words stand in the picture's corner, not a
  hover). `no_target` stays the word of that corner.
- The wand's states — its row's tracking words, its corner line, its Loading and bell — are `wand-follow`'s
  D10 and the sibling's; not this change's.

## D7. The words (×5, shown by screenshots, never asked)

The catalogs' five (`i18n/{en,ru,zh-Hans,ar,es}.toml`, the `[masks]` section), each value at most 160
characters (t125, t100, t1283 over every one; the C33 rule: designed HERE, shown to the owner by the live
scenario's screenshots — never asked as a choice).

- Changed: `masks.hint_feather` — "Drag outward along the edge to widen the feather; the dashed line is the
  soft edge's true place" (the normal's word; the handle's own word now matches the gesture, H2).
- New, one line each:
  - `masks.pause_first` — "Pause to edit masks: a gesture writes a key at the playhead"
  - `masks.off_target_hint` — "Move the playhead over this event to draw its masks"
  - `masks.rename_hint` — "Double-click the name to rename; Enter applies"
  - `masks.rename_taken` — "This name is taken"
  - `masks.falloff_hint` — "Smooth eases the fade at both ends of the edge; Linear fades evenly"
- Reused without change: `label_cx` … `label_round` (the curves' labels, D4), `no_target` (the corner's
  word, D6), the mode words, `rect`/`ellipse`/`pen` and their draw hints, the sibling's `mode_*` lines.

## The seams with the sibling (wand-rework)

| Place | The sibling owns | This change owns | How they meet |
|---|---|---|---|
| `maskctl.rs` `handles()` / `near_handle` / the drag match | the Wand arms: `Grab::Seed`, `Grab::Tol`, the ring's offset and click window (its D5), the seed's single write (its D6) | the `Grab::Feather`, `Grab::Box`, `Grab::Draw` arms and `mask_escape`'s Draw branch | disjoint match arms in one file; the apply rebases onto the sibling's landed W2 if it landed first |
| `maskctl.rs` `mask_keys()` | — | the whole-mask Delete (the Edit-tool fall-through); the Wand seed-drop branch at its top is the sibling's ground and W2 does not touch it | the same function, disjoint branches; the apply rebases onto the sibling's landed text if it landed first |
| `masks.rs` the tool row | the Wand button's words and its place | the state rendering of all FOUR buttons — the armed highlight and the off-playhead grey — from the one `mask_ctl.tool` state | the Wand button's words and place stay the sibling's; its state rendering is this change's |
| `masks.rs` the mask row | the wand's follow row (`STATE_LINE_WIDTH`, the state words, the width memo) | the wrap, the name, the shape fields, the classic controls | the wand's row block stands; the classic lines wrap independently |
| i18n `[masks]` | `mode_*`, `hint_seed`'s reword (its D9) | `pause_first`, `off_target_hint`, `rename_*`, `falloff_hint`, `hint_feather`'s reword | merges by key; no key is written by both |
| the specs | `ui-timeline`'s "Panel order…" (the mode slot) and the wand paragraph in the masks requirement | the classic paragraphs in the same two requirements | both deltas MODIFY the same requirement names; the apply takes the sibling's landed text first (its wand paragraph stands verbatim) and appends the classic's |

## The class walk (R.8 item 17 — the mechanism, then every place it can act)

The mechanism behind the owner's verdict: **a control's state or refusal is silent, and the precise way is
missing where the gesture is coarse.** Where else it can act:

| Place | Checked | Found |
|---|---|---|
| the mask tools (armed, playback, off-screen) | here | C1, C4, C5 — cured by D1, D6 |
| the wand's ring and seeds | the sibling's diagnosis (G1–G3) | theirs, landed in W2 |
| the R.64 transform frame (`geomctl.rs`) | its mode is named on the toggle (`TOGGLE` with the next mode's name), its handles have the frame's zones and its numbers live in the Geometry form — the paired way exists | nothing of this class; its GRAB is the zone this change reuses |
| the geometry gizmos on the canvas (`preview-canvas-and-gizmos`, `handlectl.rs`) | the fields live in the Geometry form beside the gizmo — the paired way exists; the armed mode is the frame's named mode | nothing of this class |
| the automation widget's keyless rows | for FX params the fields stand beside the graph (the rows' own widgets) | the MASK's shape rows were the hole (P1) — D4 fills it in the row, the widget stays |
| controls without hints across the masks row | walked: every control of the row has a `hint_into` except the falloff combo | P2 — the one hint added; t4613's mechanism re-checked by its count |
| the morpher, camera, generator forms | their numbers have fields in their forms (the paired way exists); their armed gestures are the frame's named modes | nothing of this class |
| the pen of the title editor / the curve pen | a click places, Enter/cancel semantics per their own widgets; their verbs are menu- and key-reachable | nothing of this class; the pen's closing ring is the mask pen's own gap (S3) |

## Rejected

- **Drawing masks during playback** (drop the gate): a gesture keys at the cursor; with the play running,
  every dragged frame keys at a different tick — the person would lay a smeared key trail and call it a
  defect. The gate is the engine's honest limit; the cure is the said refusal (D6), not a silent or broken
  write.
- **Numeric fields for a path's vertices in the row** (six rows per vertex): a vertex is a picture thing;
  its numbers are meaningless to type and the pile would swamp the row — the handles are their fields, and
  keyed vertex rows keep their place in the curves widget. A path's shape number the person needs is a
  handle's drag away.
- **A mode drop-down to shorten the row** (a ComboBox instead of the four words): the four-words row was the
  shape-masks decision — one click, all visible (as the conform rule); the wrap (D5) takes the width without
  taking the click back.
- **Numbers only in the curves widget** (make the widget show keyless values): it would change a widget
  shared with every FX carrier to fix a masks row — the row is where the passport fields live (rule 24: one
  widget for a quantity that exists already, not a second form under a graph heading).
- **Names painted on every mask's outline**: three masks paint three tags over the picture the person is
  grading (rule 13's waste; the picture is the work, not a legend); the SELECTED mask's one tag (D3) names
  what the handles hold, the row names the rest.
- **A delete confirmation dialog**: a mask is one undo step away (Ctrl+Z restores it whole, t1276's step);
  a dialog per delete is the friction the owner's "inconvenient" names. The refusal style is for the IMPOSSIBLE,
  not for the possible.
- **Moving the rotation arm to make room for the feather handle at the top**: the rot arm's place and feel
  are the frame's, earned across rounds; the feather handle's bottom anchor (D2) clears the pile without
  touching the rotation.
- **A wand tool removed from the classic tool row** (separate the areas visually): the row is one surface
  the person knows; the sibling owns the Wand's words and gestures, not its place. The classic buttons get
  their highlight; the Wand keeps its place and its own words.
