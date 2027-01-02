# Design: wand-rework

> DESIGN ONLY, revision 1 (2026-12-25), base orch `7f179cd8`. The owner's z1 of the round of 2026-12-25
> ("About the magic wand - it works disgustingly, and by the way - it is very inconvenient to work with and unclear
> how", `docs/user-feedback.md`). Documents only: nothing built. The code read at this tip: `wand-follow`'s
> S1–S3b, S4 and D10's 4.1/4.3 are in the tree (its 4.2, 4.4–4.7 are not).

## The diagnosis — why "disgustingly, inconvenient, unclear"

The owner's three words, each to its mechanisms. Every place is read at this tip.

### 1. "It works disgustingly" — the result

- **[S1] A lost seed floods the mask with a foreign colour.** The region of a wand is grown, at every frame,
  from the colour read at the seed's position on THAT frame: `contours` calls `seed_colour` per seed
  (`src/libs/kt-fx/src/wand.rs:262`, the 3×3 mean at the seed, `:153-168`), and `region_of` floods the
  contiguous class of that colour, or with "every matching pixel" the whole frame's class (`:171-208`). The
  follow's lost rule holds the seed at its last good position to the span's end (wand-follow D1.4,
  `src/libs/kt-fx/src/wand_follow.rs`): the place where the object WAS. From the loss on, that pixel is whatever
  the picture now shows — usually the background — so the mask floods the background for the rest of the shot.
  The person sees the mask on the car turn into a mask on the road. Nothing on the picture says why (4.4 open);
  the row's «Потеряна в …» stands in the Geometry node's Masks group, if it is open at all.
- **[S2] A loss never ends.** D1.4: "the seed holds its last good position from there to the span's end". An
  occlusion — the common case of real footage (a car behind a pole, a head across a face, motion blur at a whip
  pan) — is a dead loss for the whole span. The person must drag the seed at every re-entry (a key each), which
  the interface does not tell him to do until 4.4's line stands.
- **[S3] The person's own edit blanks his picture.** The plan gives the masked layer no picture where a seed's
  path is unknown (wand-follow D4, no-partial-picture; `seed_at`, `src/libs/kt-engine/src/wand_paths.rs:308-319`).
  The path key carries the tolerance, the space and the reference (`path_key`, `wand_paths.rs:139-158`), so
  EVERY tolerance or space edit and every seed key re-keys and re-lays. A mask gesture publishes a build per
  tick (`write_mask_gesture` → `commit_masks` per dragged frame, `src/apps/kt-app/src/maskctl.rs:1267`,
  `:1336-1363`), and each build blanks the frame until the pass lays its first block: the person dials the
  tolerance and the picture flickers to Loading under his hand. On a composition's instance the pass's frame
  costs 15.6–19.4 ms (wand-follow D9.4's heavy-showcase numbers), so the flicker stands longer there.
- **[S4] The mixed case names the wrong cause** (the W-1 residue; found-defects 1377's variant (b) cured the
  double line, not the wrong one). After 4.3 a stopped span sets `given_up` AND `lost_at` = the cut, and
  `lost_at` is the EARLIEST of every span's first lost frame (`masks.rs:350-362`'s comment): a tracking loss on
  T1 and a stop on T2, T1 < T2, show «Остановилась на T1» — the tracking loss's time under the Stopped word, and
  the hover sends the person to check the FILE when the file is fine and the cure is a key.

### 2. "Very inconvenient" — the gestures

- **[G1] The tolerance ring's handle is ungrabbable exactly when it matters.** The handle stands at
  `tol_radius(tol) = 8 + 0.9·tol` px to the right of the selected seed (`maskctl.rs:216-218`, `:350-352`); the
  seed's grab zone is `GRAB` px (`:992-998` picks the nearest handle). At the default tolerance 12 the handle is
  18.8 px out — tight; at tolerance 0 it stands 8 px from the seed's centre, INSIDE the seed's grab: widening a
  too-tight wand drags the seed off the object (and keys it there — S3's per-tick writes). Only the dot starts
  the drag; the ring's circle (`:896-901`) is drawn but dead.
- **[G2] Dragging a seed silently keys it, tick by tick.** The correction — the seed drag — writes the model on
  EVERY dragged frame (`maskctl.rs:1267` in the drag branch → `write_mask_gesture` `:1336-1363` →
  `write_gesture` keys the moved rows at the cursor): a handful of builds and path lays per correction, each
  with S3's blanking. The hint (`hint_seed`, ru: «Тяните точку: область следует за цветом под ней») says none
  of it — not the key, not the reference frame, not what the drag does to the follow.
- **[G3] The armed tool's gestures are invisible off the picture.** The wand's words (`HINT_WAND`, `HINT_SEED`,
  `HINT_TOL`) reach the status line only under `resp.hovered()` (`maskctl.rs:1006-1024`). Armed and reaching for
  the toolbar (or on the timeline), the person has no word about what a click does, how to subtract, how to
  finish. Checklist 10's priority list has a MODE slot; no mask tool ever fills it.

### 3. "Unclear how" — the clarity

- **[D-s1] The states stand where the person does not look.** At this tip every wand state — «Потеряна в»,
  «Остановилась на», «Не отслеживается», «Стоит на месте» — lives in the mask row (`masks.rs:255-397`), which
  lives in the Geometry node's Masks group; a waiting frame says bare «Loading…» (`app.rs`'s one Loading text;
  wand-follow 4.2 open), the picture carries no line (4.4 open), the bell is silent (4.5 open). This part of the
  complaint is EXACTLY wand-follow's D10, already designed to the catalog keys and the tests — the floor of this
  change, not re-proposed.
- **[D-s2] The flow has no words.** Nothing says click → ring → it follows → correct with a drag. The menu item
  («Волшебная палочка») and the row's switch are all there is; the path's dots and the ±1 s line are drawn only
  while the wand is selected on a paused preview (`maskctl.rs:902-910`).
- **[D-s3] The row is not where the gesture is.** Arming from the preview menu (`arm_mask_tool`,
  `maskctl.rs:536-544`) opens nothing; the tolerance number, the follow switch and the states are one window
  deeper (double-click → Geometry node → Masks group). The cure for the STATES is D10's places; the cure for the
  GESTURES' words is D6 here. No auto-opening window (checklist 9: nothing superfluous; the z5 prohibition).

**What is right and stays:** the industry words («Волшебная палочка», «Допуск» — rule 21); the follow ON by default
(H23, rule 4); Esc's two-step end (`mask_escape`, `:552-565` — checklist 38's cancel); a click on empty picture
still plays (`:964-984`); the follow pass's Background priority and its yield (D4); no-partial-picture (a wrong
moment is never shown as complete); the path as a cache (D3); determinism (invariant 11).

## D1. One colour class for the follow and the region

The follow matches the seed's REFERENCE colour (wand-follow D1.3: the spiral re-finds within `tol` of the
reference at the reference frame; the template re-cuts — adapts — on confident finds, D1.2). The region ignores
that class and reads afresh at the seed's position (`wand.rs:262`). The cure: on frames a seed FOLLOWS, the
region grows from the class the follow holds; on frames it does not, the seed gives no region.

- **The sample carries the fact.** `Follow::step` knows whether it snapped to a within-`tol` pixel (the spiral's
  find, D1.3) or the carried point stood; a lost run's samples are carried. The sample gains one byte,
  `found: bool` — true at a key's own frame, true on a step that found its pixel, false on a carried or lost
  position. The path's value becomes 26 bytes a frame (D3's 25 + the flag); `FOLLOW_REV` 3 lays every stored
  path again (the flag is not derivable from x, y, conf).
- **The region gates on it.** In `contours`, a seed whose frame comes from a path sample with `found == false`
  gives NO region at that frame — empty, not foreign (`region_of` returns the empty mask for that seed; the
  remaining seeds' regions stand; an all-empty add set is an empty mask — the effect honestly does not apply).
  A subtract seed that is lost stops cutting, too. A seed at its key, a seed with follow off, a track's seed:
  today's read, unchanged — their per-frame read IS the wand's behaviour for them.
- **The door the fact takes (a): beside the shape, not on it.** The model's `Seed` gains nothing — no runtime
  field on project content. `MaskOp` (`src/libs/kt-fx/src/mask.rs:371`) already carries the wand's picture beside
  the masks (`pixels`, `:382`); it gains the found table the same way (`wand_found: Option<Arc<Vec<(MaskId,
  Vec<(u32, bool)>)>>>`), set where the sample is already in hand — the plan's `follow_seeds`
  (`src/libs/kt-engine/src/video.rs:3006-3082`, at the `seed_at` answer). The rasterizer's `polylines`
  (`mask.rs:147-157`) hands the mask's slice to a new `contours_with(pic, shape, found)` in `wand.rs`, whose memo
  key gains the found bits (two frames with the same shape and different facts are different contours);
  `contours`, `contours_cached` and `contours_shown` keep today's signatures — all found — for a static wand, a
  track's wand and the overlay.
- **The light promise is kept by adaptation, not by the fresh read.** The class moves exactly when the follow's
  template re-cuts (D1.2, on confidence): a slowly changing light rides the re-cuts, as it does today. What
  ends is only the flood: a pixel of another colour class never grows the region.
- **What the person sees:** the car leaves → the mask vanishes at the loss (the picture unmasked) → the corner
  line (4.4) stands in red — «Потеряна в …» with the way out. Before: the road wore the mask to the end of the
  shot, and only a buried row knew why.

## D2. A loss can end: the follow looks again

D1.4's hold-to-the-end was this change's own choice, not the owner's; occlusions are the normal case it got
wrong. After a loss, the step keeps looking:

- Each frame after a loss, the step runs as usual — the search box grown by the last velocity around the HELD
  point, ZNCC coarse to fine, then the colour spiral (D1's step). **As built (W1):** the search's lead is the
  last velocity CARRIED OVER THE WHOLE LOSS (`lost_for`), not one step of it — an object that kept its pace
  behind an occluder is met where it should have come out (t4851's disc, six frames behind a column, came back
  within the ten-frame budget only under the accumulated lead; the probe commits nothing, so the held samples
  stand at the last good position whatever the search counts). No wider hunt: a similar object elsewhere in
  the frame is never jumped to; a re-entry the prediction cannot reach stays the person's key (the documented
  flow, and 4.4's line says it).
- **Two frames running** above the step's own bars (confidence ≥ the lost bar AND a within-`tol` pixel) re-arms
  the follow: the seed rides on from there. One frame of a passing similar colour does not yank it.
- The samples between the loss and the re-find stay lost (`found == false`); the span is not re-laid (the pass
  laid it once; the re-find happens DURING the lay — the pass walks a span in one go, so the run is known at put
  time).
- **The state's time follows the run** (see D7): the row keeps `lost_at` = the earliest loss; the picture's line
  and the click-to time name the run the frame on screen stands in — the line is gone over a frame the follow
  holds again. Before: a line that stood to the span's end over a mask that had recovered frames ago would lie.

## D3. The frame at a reference frame is complete at once

A seed at its own key IS at the key — the path's first sample is the key's position by construction (wand-follow
D5's "a path passes through its key exactly"). The plan need not ask the store there:

- `follow_seeds`/`seed_at` answer a frame that coincides with a seed's reference frame from the KEY alone — the
  position of the key, `found = true` — with no store entry and no look. The frame under the click, under a
  correction drag (its cursor frame becomes the key on release), under a key edit is complete the moment the
  build publishes.
- The Loading then belongs only to frames strictly off the keys — the frames the pass is laying toward — and
  says what it waits for there (4.2's words).
- The one exactness note: between a key and its span's next sample the plan reads at-or-before (`seed_at`
  truncates); answering the key's frame from the key is the same reading the store would give once laid — no new
  number anywhere, invariant 11 untouched.

## D4. A gesture previews on held paths; a look starts at its end

- **No look inside a gesture.** A build published while a mask gesture of the wand is open (a seed, ring,
  tolerance or space drag; the gesture token of `apply_coalesced` still open) starts no look and no lay; the
  gesture's end — the same event that closes the undo step (`TimelineModel::end_gesture`) — wakes the pass once.
  Before: every dragged frame woke it, laid intermediate keys, and blanked the frame (S3).
  **The door (b), as built (W2):** `WandFollow::set_gesture(open)` — the flag on the pass AND on the store (the
  door the plan reads) — notifies on the TRUE->FALSE EDGE ONLY, and the edge is the wake the pass needs: the
  builds published while the gate stood were consumed parked, so nothing else would wake it. The UI's gate
  lifetime is the PRIMARY BUTTON (a release egui reports as a pointer-gone cancel that never reaches the
  drag_stopped branch, and a recorded drag would hold the gate forever): `mask_controls`' frame end sets
  `held = primary_down() && a mask owner is edited`, and `set_gesture(held)` per frame — a quiet program pays
  an atomic store per frame and nothing else (the edge's notify fires once per release). A quiet door without
  the wake was tried and removed: the builds under the gate notify while gated, and a close that does not
  wake starves the pass of its laying.
- **The preview reads the held path of the same reference.** While the gesture is live, the plan's seed
  positions may come from the held path whose key differs from the wanted one ONLY in the facts (tolerance,
  space — the same media identity, reference key, direction, step). The region is computed with the NEW
  tolerance on those positions — exactly the dial's effect the person is judging. The frame never shows another
  MOMENT (no-partial-picture keeps its meaning: the held path is the same frames, the same reference); it shows
  the edit in flight, the same class as a dragged clip's ghost (checklist 41). The export's `lay_for` and every
  non-gesture read take the exact key only; the fallback lives in the plan's preview ask alone and keys nothing
  into the store.
  **The door (c):** the held path is found by a secondary index in the store: `WandPaths` keeps, per facts-free
  tuple (the media or composition identity, the analysis, the reference key, the direction), the full key of the
  entry it holds — one per tuple, the newest put wins, dropped with its entry; the plan's preview miss looks the
  tuple up once, and only while the gesture flag (b) stands, and reads the positions from that path.
- A seed drag shows its region live from the preview's own last picture with the dragged positions
  (`contours_cached`, the analysis-size memo — the overlay computes the contour of the dragged shape, no model
  write), and writes the model ONCE at release (D6).

## D5. The ring leaves the seed's zone

- **The handle keeps the clear offset.** The tolerance dot is drawn and grabbed at `max(tol_radius(tol),
  RING_CLEAR)` screen px to the right of the seed, `RING_CLEAR` = 2.5 × `GRAB` (GRAB is 14, so 35 px): at any
  tolerance the dot is outside the seed's grab zone, and the nearest-handle rule can no longer steal the press
  for the seed.
- **The circle's own stroke is the wider grab.** A press within `GRAB` of the ring's circle (drawn at the true
  `tol_radius(tol)`, `|dist − r| ≤ GRAB`) grabs the tolerance and wins over the seed's nominal zone wherever
  the two overlap — **at tolerance 0 there is no band between the zone and the circle** (the circle stands
  8 px out): the press ON the circle is the tolerance's. The seed keeps its own core: a press within the drawn
  dot's reach (`DOT + 2` px) of the seed's centre takes the seed, so the seed stays grabbable at its dot.
- **The drag is relative from the press:** `tol = tol_press + (dist − press_dist) / 0.9`, clamped 0..100 — a
  grab inside the drawn radius does not jump the tolerance, and at the handle (pressed at its drawn radius)
  relative equals today's absolute map (`tol_of_radius`, `maskctl.rs:216-222`). **As built (W2):** the press's
  distance is computed from `MaskDrag.press` mapped back to the screen, the press's tolerance from the drag's
  start mask — no new fields.
- **The click window.** A click (press and release without movement) within `GRAB` of the circle, or on the
  handle, adds NOTHING — no seed (the existing `Some(_) => {}` arm takes them once the circle joins
  `near_handle`). A second seed is added by a click outside the band: at the default tolerance 12 the band
  reaches ~33 px from the seed (`tol_radius(12) + GRAB` = 18.8 + 14); at tolerance 100 it reaches ~104 px.
- The numeric «Допуск» field in the row is unchanged (a paired way, rule 17).

## D6. The gestures: one write, one key, said

- **A seed drag writes once.** The dragged frames shape the preview through the overlay (D4's live region from
  the preview's picture and the drag's own offset — `MaskDrag` already carries the press and the start); the
  model is written at the RELEASE (`write_gesture` once): one build, one path lay of the new key's half-spans,
  one undo step. The other seeds' revert-to-keys before `write_gesture` (D5 of wand-follow) stands.
  **As built (W2), and the delta amended with it:** the drag's ticks write through the coalesced gesture — the
  region follows through the composite, the frame's own picture (the only door the overlay has: `contours_shown`
  is the engine's, and no bytes are kept on the interface thread); the pass is HELD by `set_gesture` for the
  drag's ticks, so no tick lays; the release lands ONE history step with ONE key at the cursor's frame and ONE
  laying. The "written on no tick" of this design was the mechanism's guess; what it protected is built and said
  by t4856 (the tasks' reconciliation names the amendment).
- **The hint says the key.** `hint_seed` is reworded to say what the drag does — en: "Drag a point — it becomes
  a key on this frame: the region follows from here; Backspace drops the last point". The armed tool's words
  stand in the mode slot (D7), so both are said before the gesture, not after a mis-take.
- Everything else of the gesture surface is unchanged: click adds, Ctrl+click subtracts, Backspace drops (one
  step, the last add kept — `drop_seeds`, `maskctl.rs:624-651`), Esc ends (two steps), a click off any handle
  plays.

## D7. The armed tool says its gestures (the mode slot)

- While a mask tool is armed (`mask_ctl` is `Some`), the status line's MODE slot carries the tool's words, AS
  THE RIPPLE'S ARMED LINE DOES: an app-state read in `draw_status_hint` (`src/apps/kt-app/src/app.rs:3277-3282`
  — the ripple's `armed` line), filling the slot only while no message is live (the same `message_live` rule, so
  a note wins and the line comes back when it expires); the existing priority hover → mode → message → standby
  stands (`ui-timeline`'s "Panel order and one hint in one place") — a hover (a handle's hint, the picture's own
  hint) keeps the line over it. **`hint_sink` stays the hover path** — the armed line is not a hint put at a
  frame's end; it is the program's state read where every mode line is read. Nothing pops up (rule 10).
- The wand's mode words, en: "Magic wand: click — take a region; Ctrl+click — cut one out; drag the ring —
  tolerance; Backspace — drop the last point; Esc — done". Rect/Ellipse/Pen/Edit get theirs from their existing
  hints (the same one line each; no second wording of a hint — rule 24's spirit: one fact, one words).
- The row is not auto-opened, no overlay, no coach marks (rule 10, checklist 9, the z5 prohibition): the
  discoverability of the STATES is D10's places (the floor); the discoverability of the GESTURES is this line.

## D8. The mixed case names each cause

- `WandFollow::MaskState` gains `stopped_at: Option<Tick>` beside `lost_at` (the review of `29b4d02d`'s variant
  (a), named as the later feature in `masks.rs:350-362`): `lost_at` is the earliest TRACKING loss's frame;
  `stopped_at` is the earliest cut's frame. The row says «Потеряна в T1» when a loss stands and no stop, or the
  loss is earlier; «Остановилась на T2» when a stop stands and no loss, or the stop is earlier — each word with
  ITS time and ITS hover and ITS click. The picture's line (4.4) carries the same per-frame choice. The W-1
  guard (the row's width memo) takes the longer of the two marks as it takes the stopped mark today
  (`masks.rs:327-339`).
- With D2, a run that re-found is no longer "lost" — the earliest-loss time can stand while the frame on screen
  is fine; the row's word stays (the state stands at all), the picture's line follows the run (D7's places, this
  change's semantics for the per-frame ask: `WandFollow::state_at_frame(at, tick)` names the run containing the
  frame on screen; the row keeps the earliest).

## D9. The words

The catalogue's, ×5 (t125, t100), each value at most 160 characters (wand-follow D9.7's rule). The C33 rule: the
words are DESIGNED here and shown to the owner by the live scenario's screenshots — never asked as a choice.

- Changed: `masks.hint_seed` — "Drag a point — it becomes a key on this frame: the region follows from here;
  Backspace drops the last point" (says the key before the gesture; D6).
- New, the five mode lines written out (each ≤ 160 characters; t125, t100 over every one; the C33 screenshots at
  the apply show them, they are not asked):
  - `masks.mode_wand` — "Magic wand: click — take a region; Ctrl+click — cut one out; drag the ring — tolerance;
    Backspace — drop the last point; Esc — done"
  - `masks.mode_rect` — "Rectangle: drag over the picture — a box; Shift — a square, Alt — from the centre; Esc
    — done"
  - `masks.mode_ellipse` — "Ellipse: drag over the picture — an ellipse; Shift — a circle, Alt — from the centre;
    Esc — done"
  - `masks.mode_pen` — "Pen: click — a corner point, click and drag — a smooth one; click the first point or
    Enter closes; Backspace drops the last; Esc cancels"
  - `masks.mode_edit` — "Mask editing: drag a point, tangent, handle or the body; Alt+click — corner/smooth;
    double-click a segment adds a point; Delete removes; Esc ends"
- The D10 keys not built yet (`preview.wand_tracking`, `preview.wand_lost`, `preview.wand_stopped`,
  `notice.wand_*`, `win.notice_go_there`) stay wand-follow 4.2/4.4/4.5's — unchanged here. D8's split reuses
  them; no new key for the split (the same «Потеряна в» / «Остановилась на» with their own times).

## The engine's facts, checked against the rules

- **Determinism (invariant 11):** the `found` flag is a function of the frames and the inputs; `FOLLOW_REV` 3
  re-lays. The gesture's preview reads a held path and keys nothing; the export and every non-gesture read are
  the exact keys — the file a CLI writes equals the app's (invariant 7), a render after the pass equals one
  before it.
- **At rest costs nothing (invariant 12):** the preview fallback is asked only while a gesture is live; the
  mode hint is words the armed frame already draws; the run ask of D8 is one lookup on the pass's published
  spans — the same snapshot `states()` gives 4.4. t4858's idle half holds it.
- **The caches (the owner's rule):** the flag rides the path's key (`FOLLOW_REV` in it); nothing new is memoed
  unkeyed; the preview fallback is a read of a held entry, bounded as the store is.
- **The class walk** — "a result that goes wrong exactly where an automatic helper loses its target", and "an
  edit that blanks the picture while it is being made":

| Place | Today | Here |
|---|---|---|
| a followed wand's region at a lost frame | floods the foreign colour under the held point (`wand.rs:262`) | empty from that seed (D1); the corner line says why (4.4) |
| an occluded object | lost to the span's end; a key by hand at every re-entry | the follow re-finds within the step's box, two frames running (D2) |
| the frame under a wand edit | Loading per tick of the gesture; the pass lays intermediate keys (S3) | the key's own frame from the key (D3); no look inside a gesture; the exact lay at the end (D4) |
| a tolerance drag | re-keys per tick, flickers Loading | previews on the held path per tick; the exact key lays at release (D4, D5) |
| the tolerance ring at small tol | the handle inside the seed's grab; the seed is dragged by mistake (G1) | a clear offset and a drag from the circle (D5) |
| a seed drag | a key per tick, unspoken (G2) | one write at release; the hint says the key (D6) |
| the armed tool off the picture | no word anywhere (G3) | the mode slot carries the gestures (D7) |
| a loss on T1 and a stop on T2 | one line, the earlier time under one word (S4) | `stopped_at` beside `lost_at`, each with its own word, hover, click (D8) |
| a static wand (follow off), a track's wand | the per-frame read | unchanged on purpose — that IS their behaviour |
| the export, the poster, the cells, the editors | the store's exact paths | unchanged; the export lays the exact key (D4) |
| point-tracker's runs (designed) | the matcher shared | the re-find and the `found` fact are the follow's own; the tracker's unmasked `Template::new` stands |

## Rejected

- **Freezing the whole REGION at a loss** (the last good contour carried forward): a frozen picture-shaped region
  over a moving shot is a wrong mask shown as complete — the same lie no-partial-picture refuses; the empty
  region with the line (D1 + 4.4) is honest.
- **A frame-wide re-find hunt after a loss:** it jumps to whatever resembles the class anywhere in the frame;
  the step's own box (D2) cannot. A far re-entry is the person's key, and the line says so.
- **Taking the tolerance out of the path key** to stop the re-lays: the path DEPENDS on it (the re-find's radius
  and the lost rule are `tol`'s); a stale path under a new tolerance is a silent wrong result — the owner's cache
  rule refuses exactly this. The preview-on-held-paths (D4) is the cure that keeps the key exact.
- **Showing the region during a facts drag from the NEW tolerance's first block only** (lay fast instead of
  preview): the lay is a frame behind the pointer by construction; the dial would lag and flicker again.
- **Auto-opening the mask row after the first click:** a window the person did not ask for, over the picture he
  is aiming at (checklist 9; the z5 prohibition). The states' reach is D10's places.
- **A coach-mark overlay for the flow** (a numbered walk on first use): rule 10 — no instruction overlays; the
  mode slot (D7) and the states' places carry the same facts in the program's own voice.
- **Widening the seed's grab zone instead of the ring's offset** (make the seed HARDER to grab): the seed's
  gesture is right; the ring's affordance is the defect. Moving the ring clear of the zone (D5) fixes the aim
  without touching the seed's feel.
- **A neural object mask** (the deep cure for "disgustingly"): the owner set it aside himself — "later
  the network - a neural network" (A20); `point-tracker`'s change is its place, not this one.
