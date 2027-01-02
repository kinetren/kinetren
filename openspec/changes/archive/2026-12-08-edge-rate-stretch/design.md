# Design: edge-rate-stretch

> DESIGN ONLY (spec-features, 2026-12-07, base orch `03e2d016`). Feature note F-SPD-001 (candidate; its verdict
> records this change). Implementation-ready.

## Context

Read on `03e2d016`:
- **The warp slot.** `FxInstance::warps_time()` finds a slot whose plugin declares `Decl.time_warp`. Only Slowed+Reverb
  declares one (`plugins/fx-audio-modulation/src/lib.rs:1385`): `rate` row 0, −32…32 (R.57: signed, zero = freeze),
  `frames` row 7.
- **The pair.** `sync_warp_to_link_group` (`kt-model/src/model.rs:182`) copies the event's own warp slot (not one inside
  an arm, fx-graph-dag D2) and its `rate` curve to the link partners, by kind, not by index.
- **The curve axis.** `clip_material_at(source_in, start, duration, reversed, step, t)` = `source_in + (t − start)`, or
  its mirror. Since R.37 the speed does NOT scale this axis. So the keys of `fx_auto`, `gen_auto`, `geometry_auto`,
  the masks' curves and `Hold.at` sit at "the event's own offset + `source_in`". Change the length without moving them
  and they slide over other frames of the picture.
- **Holds** (frame-hold-kinds): `Hold { at, len }`, `at` on that axis, `len` timeline time. `holds_len()` is the time
  they take.
- **The trim drag** (`timeline.rs:4204–4230`, `4513–4518`) clamps by `MIN_CLIP_DURATION` and by `trim_max_end_in`, the
  material's end. `snap_off` follows Ctrl every frame (`timeline.rs:3300`), and the trim moves the one dragged event;
  `DragState.extra` serves moves only.
- **`ripple-and-trim-modes`** (implementation-ready):
  - modifiers are read at the PRESS from `Event::PointerButton.modifiers`;
  - Shift or Alt on an edge = roll, Shift or Alt on the body = slip, Ctrl+Shift or Ctrl+Alt on the body = slide;
  - Ctrl alone on an edge is not taken.

## D1. The gesture

- A press on `ClipZone::TrimStart` or `TrimEnd` whose `PointerButton` modifiers hold Ctrl (and neither Shift nor Alt)
  starts `DragMode::StretchStart` or `StretchEnd`. A later Ctrl does not turn a trim into a stretch, and releasing Ctrl
  mid-stretch does not end it: the gesture is decided once (the ripple design's rule).
- During a stretch the magnet stays ON: Ctrl is the stretch's. To stretch without snapping, use the toolbar's magnet
  button. Fitting a piece to a beat or a marker is the main use, and it needs the snap.
- The live edge follows the pointer, snapped. The status line shows "Speed 0.75× (was 1.00×) · 3.20 s" in the hint
  slot, and the event's chip (D5) shows the live value. Nothing is committed until the release: one
  `Command::StretchClip` per event, one `apply_batch`, one undo step.
- **Clamps**, shown in the error style (checklist 16):
  - `|rate'|` stays within [0.01, 32]: the edge stops there, drawn red, with the hint "the speed limit is 32×" or
    "0.01×";
  - `MIN_CLIP_DURATION` as for a trim;
  - no material limit: the event consumes the same material, so the material's end does not move.
- **A freeze frame** (rate 0, or a rate curve that is 0 everywhere) consumes no material, so there is nothing to
  stretch. The Ctrl+edge drag is then a plain trim, and the status line says "a frozen frame has no speed to change:
  trimmed". The person sees why the speed chip did not move.
- **A selection** (two or more selected, the press on one of them): every selected event's same edge moves by the same
  delta, and each gets its own rate. A clamp on any of them stops the whole gesture at the point where that one hits
  it, and it is the one drawn red (the move batch's rule, `plan_move_block`). The same mechanism is `mass-edge-edits`
  D1 (J2). Implement it once there and use it here.

## D2. The arithmetic: `StretchClip`

`Command::StretchClip { id, edge: Edge::Start | Edge::End, to: Tick }` in kt-model, one mutation:

1. Let `free = duration − holds_len()` (the time the event actually plays its material) and `free'` the same after the
   edge moves (`to` sets `start` or the end). `k = free' / free` (rational in ticks, no float drift: computed as i128).
2. **The rate.** The event's own warp slot (`warps_time`, not in an arm) gets `rate' = rate / k` on its base, and every
   key value of its `rate` curve is divided by `k`. With no warp slot, a `slowed` slot (D4) is inserted where the model adds a time kind — at the end of a line, at the end of the trunk of a branched chain (`add_time_slot`; spec-engine's review M4),
   with `rate = 1/k` and `frames` = nearest. The slot vectors (`fx_bypass`, `fx_auto`, `fx_in`, masks) shift by the
   graph's own insertion (`fx_strip`), never by hand.
3. **The axis.** Every key time on the event's own axis (`fx_auto`, `gen_auto`, `geometry_auto`, the mask curves) and
   every `Hold.at` maps `a ↦ source_in + (a − source_in)·k`. This is exact: the keys and `Hold.at` lie on the axis
   WITHOUT holds (`expand_holds` cuts the unheld view and freezes the curves at the hold's moment), so there is no key
   "under" a hold, the unheld time scales by exactly `k`, and the holds keep their `len`, so a pause stays as long as it
   was (spec-engine's review). A reversed event's axis reads `si + d − frame_step − u`, so its keys take
   `+ (k − 1)·frame_step` as well. Two keys a squeeze brings onto one tick stay one tick apart.
4. **`source_in` does not change.** The left edge's stretch moves `start` and keeps the end, the right edge's keeps the
   start. A reversed event mirrors on the same axis, and the map in (3) is symmetric about `source_in`, so it holds.
5. **The pair: one `k`** (spec-engine's review S1). The named event's `k` is the group's: every member's speed and
   speed keys are divided by it, and each member's two edges map around the named event's fixed edge `E` (its start for
   the end's stretch, its end for the start's), `t ↦ E + k·(t − E)`, `source_in` unchanged. So an L-cut's tail and a
   J-cut's lead scale with the picture, and the material under the video's last frame is the audio's there too. Every
   member is checked at that `k`. A partner on a locked
   track refuses the batch, as for any trim (`check_on`).
6. **Validation**: |rate| in [0.01, 32] on the base and on every key; else `CommandError::RateOutOfRange`. A freeze is
   refused as `NothingToStretch`, and the app turns that gesture into a trim before it gets there.

The command is pure model; the engine is untouched. A new rate is an ordinary edit of a slot (invariant 3: FX state is
kept by clip id, and `set_params` gets the new rate).

## D3. Ripple

When `ripple-and-trim-modes` auto-ripple is on, a stretch of the end appends `ripple_plan(at = old end, delta =
new end − old end)`, and a stretch of the start keeps the end, so nothing ripples. This is the same rule as a trim,
which that design names as its non-goal for F-SPD-001. If that change has not landed, nothing ripples (no flag here).

## D4. The Slowed effect

- `plugins/fx-audio-modulation`: `Slowed`, id `slowed`, category `fxreg.cat.timestretch`, keywords "slowed speed rate
  stretch varispeed".
- Rows: `rate` (−32…32, default 1, the same `smooth` spec as Slowed+Reverb's row 0) and `frames` (`FRAME_MODES`).
- `Decl { time_warp: Some(TimeWarp { rate_row: 0, frames_row: Some(1) }), state: false, tail: None }`. Its kernel is a
  pass-through: the warp half is the host's machinery, exactly as for Slowed+Reverb, so the two share one consumption
  path (audio-fx "Warp is not a node").
- The name follows the owner's word. "Slowed" is the genre's industry word (slowed + reverb), and the hint says "the
  event's speed; the pitch follows it, as a record played slower" (checklist 21: the familiar word first).
- It is a normal effect: it can be added from the picker, has a curve for `rate`, and its slot works on video (the frame
  choice) and on audio. Adding it to an event that already has an own warp is refused, as two warps of one event are
  today (the `migrate`/`check` rule at `project.rs:2949`), naming the slot that already sets the speed.
- `kt-plugins-builtin` lists `slowed`. t322/t328/t329 (the registry frames) run it.

## D5. The speed on the event (F-SPD-001 "What is missing" 5)

- A chip after the source name, in the place the level chip uses ("×0.75", "×−1.00", "×0 freeze"), drawn when the
  event's own rate is not 1 or has a curve ("×~" with the range in the hint). Checklist 13: an occupied place, no new
  row. It is drawn from the same per-state `EventIndex` facts. Invariant 12: no allocation per frame, the text cached
  by revision.
- The hint of the chip: "Speed ×0.75 — Ctrl+drag an edge to change it with the length; the effect Slowed holds it".

## D6. Class walk: "length and speed are set in two places that must agree by hand"

- **Transitions at a stretched edge**: a crossfade window lives in timeline time at the joint. A stretch of an edge
  that carries a transition moves the joint as a trim does (`reconcile_transitions` once per batch). The window keeps its
  length. Nothing new.
- **Compositions**: an instance's warp changes how fast its insides play; `compositions` already reads the instance
  map. No new path.
- **Generators**: their animation curves are on the same axis (D2.3), so a title's typing stays over the same letters.
- **Markers inside the event**: they are timeline objects, not the event's, and do not move with a stretch, as with a
  trim. Named here because Vegas's markers do not move either.
- **The waveform and the filmstrip**: they read `ClipWarp::material_off`, so the new rate shows by itself, with no new
  decode (invariant 8).
- **Morpher blocks and cameras**: they have no material. Ctrl+edge stays their plain resize, and the guide says so.
- **Region/loop**: untouched (a convenience).

## D7. Determinism and idle

- Old projects do not change: no slot is added unless a stretch is made, and Slowed+Reverb keeps its rows.
- Invariant 11: integer tick arithmetic in D2, and the rate is an f64 row computed from i128 ratios once per command.
- Idle: the drag repaints while moving; the chip is static.

## Rejected

- **Writing the rate into Slowed+Reverb with mix 0** (the owner's "brute-force"). He asked for the separate effect, and a
  reverb slot with mix 0 still costs its state and its tail in the chain's planning.
- **A stretch that keeps the pitch**: a second DSP (F-SPD-001 verdict, `pitch-shift` note). The Slowed effect can get a
  "keep pitch" row when that DSP exists, defaulting to off so no byte changes.
- **A Rate Stretch tool button** (Premiere): checklist 41, a modifier on the gesture first, and no tool mode to forget.
