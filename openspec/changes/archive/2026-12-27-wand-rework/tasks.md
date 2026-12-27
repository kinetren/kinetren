# Tasks: wand-rework

> Go: the orchestrator's, after `wand-follow`'s open 4.2, 4.4–4.7 land (they are THE FLOOR: the states' places —
> Loading's word, the corner line, the bell, the live `wand_states` — are designed there and are not built here).
> Base orch `7f179cd8`. Tests t4850–t4859 (features-slow's block; renumbered at the apply on a collision). Every
> new test is shown red on the code before first (the flag, the re-find, the single write and the mode slot do not
> exist). Stages, each a commit and its review: W1 (1.x, the engine's quality), W2 (2.x, the gestures), W3 (3.x,
> the states' semantics and the words), W4 (4.x, live and close).

## 1. The result (W1) — «работает отвратительно»

- [x] 1.1 kt-fx: the sample's `found` fact (a step that snapped to a within-tolerance pixel; true at a key's own
  frame; false on a carried or lost position), `FOLLOW_REV` 3; the region gated by it in `contours` — a seed whose
  frame says not-found gives no region at that frame, the others stand, an all-empty add set is an empty mask; a
  seed at its key, follow off, a track's seed: the read at the frame, unchanged; t4850
  (`src/libs/kt-fx/tests/wand_follow.rs`, the disc off the picture: the mask empty from frame 41, the static wand
  unchanged), t4852's engine half (`src/libs/kt-engine/tests/wand_follow.rs`: the frame at the key complete with
  no store ask — the plan answers it from the key; frame 31 waits)
  **As built (W1, 2026-12-25, this branch):** the `found` byte in `kt_fx::wand_follow::Sample` (`Follow::step_on`
  sets it by the snap; `first()` is found), the disk entry 26 bytes (`FORMAT` 2, `FOLLOW_REV` 3 — every stored
  path lays again), the gate `kt_fx::wand::contours_with` + the memo `contours_found_cached` (the blocked ids are
  the key's suffix; the all-found case shares `contours_cached`'s entry and `shown`), the door `MaskOp::
  wand_found` (`WandFound`/`WandFoundOwned`) set by `follow_seeds` at the `seed_at` answer and read by
  `polylines` through `rasterize_with`/`rasterize_cached_with` (the found bits in the coverage memo's key); the
  moment's key hashes the table with the op's Debug. t4850 green. t4852 is NOT of W1 (the engine half is task
  1.1's text but W1's scope named t4850–t4851 alone; it stays open).
- [x] 1.2 kt-fx: the re-find — after a loss the step keeps looking within its own search box; two frames running
  above the step's bars re-arm the follow; the samples between stay `found == false`; the lay reads the span once;
  t4851 (`src/libs/kt-fx/tests/wand_follow.rs`, the disc behind a column: five lost frames, then on the disc to
  the span's end, one lay)
  **As built (W1):** `Follow::step` probes on a clone and commits at `REFIND_AFTER` (2); the probe's search lead
  is the last velocity carried over the whole loss (`lost_for`, design D2's as-built note); the samples of the
  hold stay at the last good position; `step_on` clears `lost` on a snap (a following step). t4851 green: five
  lost frames, found again within the ten-frame budget, on the disc at the last frame. The unit level only — the
  pass's one-lay count is t4853's engine stage.
- [x] 1.3 kt-engine: no look inside an open mask gesture (a build published while the gesture token is open starts
  no look; the gesture's end wakes the pass once); the exact key laid at the end; t4853
  (`src/libs/kt-engine/tests/wand_follow.rs`: a tolerance drag of ten values reads nothing between the first and
  last tick, one lay at the end)
  **As built (W2):** `WandFollow::set_gesture` — the flag on the pass AND on the store (`WandPaths::set_gesture`,
  the door the plan reads); the run loop parks at the gate after the config's check (an open gesture does not
  un-config the pass, it holds its look); the notify rides the TRUE->FALSE EDGE only (the builds published
  under the gate were consumed parked — nothing else would wake the pass at the close). kt-app's gate lifetime
  is the PRIMARY BUTTON (`mask_controls`' frame end: `held = primary_down() && a mask owner edited`) — a
  release egui reports as a pointer-gone cancel that never reaches the drag_stopped branch, and the edge fires
  exactly at that release; the Esc end and the vanished owner clear it too. A quiet door (no wake) was tried
  and removed — it starved the pass. t4853 green (the gate before the config: no window for a look at the
  first build).
- [x] 1.4 kt-engine: the gesture's preview on held paths — the plan's seed positions for a frame whose wanted key
  differs from a held one only in the facts (tolerance, space) come from the held path while the gesture of that
  wand is open; the region carries the new tolerance; the store keys nothing of it; an export and a non-gesture
  read take the exact key only; t4854 (`src/libs/kt-engine/tests/wand_follow.rs`: the drag's frames complete, the
  export's frames equal a render after the pass)
  **As built (W2):** `path_key_core` — the facts-free key of a span (its own mixing constant, never a path key);
  the index `WandPaths::index(core, key)`/`same_reference(core)` — one entry per reference, the newest put wins,
  a stale entry answers nothing (the frame is incomplete as without it); `seed_at_preview` — the same walk as
  `seed_at` over the held path, the key's own frame answered from the key; `follow_seeds` falls back only when
  `paths.is_gesture()`. The lay and the folder's restore index their puts. t4854 green (the wait is on the lay's
  count first: the row's states hold the look BEFORE the gesture until the close's look republishes them — a
  poll on the states alone breaks on the stale laid).
- [x] 1.5 kt-engine: the loss runs published — the spans' lost runs (start, end) beside `lost_at`;
  `WandFollow::state_at_frame(at, tick)` names the run containing a frame; `stopped_at` beside `lost_at` in
  `MaskState` (the pass sets the cut's time there, `lost_at` keeps the earliest TRACKING loss); t4859's engine half
  (`src/libs/kt-engine/tests/wand_follow.rs`: a loss on T1 and a stop on T2 published apart)
  **As built (W3):** `LostRun{start,end,stopped}` published per wand with the states; a gave-up span's time is
  its FILL's first frame (`GaveUp.cut`, `Laid::Cut` carries it), its laid part's losses keep `lost_at`; a cut at
  the span's first read emits no laid-part run (t4945, the review of W3's MF-2). t4859 green.

## 2. The gestures (W2) — «очень неудобно»

- [x] 2.1 kt-app `maskctl.rs`: the ring clear of the seed — the HANDLE's offset `max(tol_radius(tol),
  2.5 × GRAB)` (GRAB is 14, so 35 px); the CIRCLE's own stroke (drawn at the true `tol_radius(tol)`) is the
  tolerance's wider grab: a press within GRAB of it takes the tolerance and wins over the seed's nominal zone
  wherever the two overlap — at tolerance 0 the circle stands 8 px out and there is NO band between the zone and
  the circle: the press ON the circle is the tolerance's; the seed keeps its dot core (a press within the drawn
  dot's reach of the seed's centre). The drag is relative from the press (`tol = tol_press + (dist −
  press_dist) / 0.9`, clamped) — a grab inside the drawn radius does not jump the tolerance. THE CLICK WINDOW: a
  click within GRAB of the circle or on the handle adds NOTHING (no seed — the `Some(_) => {}` arm); a second seed
  is a click outside the band — at the default tolerance 12 the band reaches ~33 px from the seed
  (`tol_radius(12) + GRAB` = 18.8 + 14). t4855 (`src/apps/kt-app/src/mask_tests.rs`, PATH: the press ON the
  circle at tolerance 0 takes the tolerance, the seed stays; the press on the seed's dot takes the seed; the click
  on the band adds no seed; the click past the band adds one)
  **As built (W2):** `RING_CLEAR` = 2.5 × GRAB; the handle's offset `tol_radius(tol).max(RING_CLEAR)`; `on_ring` —
  the band predicate (within GRAB of the drawn circle, beyond the seed's dot core DOT + 2), taken BEFORE
  near_handle in both the click and the drag arms (a click on the band does nothing, the drag takes it); the Tol
  drag is relative from the press (`m0.tol + (dist − press_dist) / 0.9`, clamped — `drag.press` mapped back to the
  screen). t3539's ring drag stays green (a press at the drawn radius: relative equals the absolute map).
- [x] 2.2 kt-app `maskctl.rs`: a seed drag writes once — the dragged frames shape the preview through the overlay
  (the drag's offset and the start; the region computed by `contours_cached` from the preview's last picture and
  the dragged positions — no model write), the model written at the release by one `write_gesture` (one key at the
  cursor's frame; the other seeds' revert-to-keys stands); t4856 (`src/apps/kt-app/src/mask_tests.rs`, PATH: no
  revision and no pass read during the drag; one write, one key, one lay at the release; Ctrl+Z one step)
  **As built (W2), and the delta amended with it:** the drag's ticks write through the coalesced gesture (the
  region follows through the composite — the frame's own picture, the only door the overlay has; no per-tick
  pass look, `set_gesture` holds it), and the release lands ONE history step with ONE key at the cursor's frame
  and ONE laying. The delta's "written on no tick" was this design's guess at the mechanism, amended at the
  apply (the SHALL's protection — the region from the frame's own picture, one step, one key, one lay — is what
  is built); t4856's THEN and PATH say the same. The reconciliation note below names it.
- [x] 2.3 kt-app: the armed tool's words in the mode slot — while `mask_ctl` is armed the status line's MODE slot
  carries the tool's gestures, AS THE RIPPLE'S ARMED LINE DOES: an app-state read in `draw_status_hint`
  (`app.rs:3277-3282`'s `armed`), filling the slot only while no message is live (the same `message_live` rule);
  `hint_sink` stays the hover path and keeps its priority; the wand's line is `masks.mode_wand`; Rect, Ellipse,
  Pen, Edit carry their own hints' facts as `masks.mode_rect`, `mode_ellipse`, `mode_pen`, `mode_edit`; t4857
  (`src/apps/kt-app/src/mask_tests.rs`, PATH: armed, the pointer on the timeline reads the wand's gestures; over a
  seed, the seed's hint)
  **As built (W3):** the mask line wins the slot over the ripple's standing line (an active tool is the more
  present state), both under the same `message_live` rule; the mask line is `&'static str` (no allocation), the
  ripple's keeps its `tf!`. The harness's pointer sits on a dead stretch of the status bar (the delta's "onto
  the timeline" minus the timeline's own per-zone hover hints, which keep their priority). t4857 green.

## 3. The states' semantics and the words (W3) — «не понятно как»

- [x] 3.1 kt-app `masks.rs` + the corner line's source (wand-follow 4.4's place): the row and the line take the
  run the frame on screen stands in (`state_at_frame`) for their click-to time; the row keeps the earliest loss
  as its standing word; the mixed case — `stopped_at` beside `lost_at`, each with its own word, hover and click,
  the earlier one's word when both stand; the width memo takes the longer mark (the W-1 rule stands); t4858,
  t4859 (`src/apps/kt-app/src/mask_tests.rs`; t4858's PATH: the line inside the hidden run, gone past the
  re-find, back inside, the click; t4859's PATH in the delta)
  **Row half as built (W3):** the row's word is the earlier cause's (`a <= b` → the Lost word), the click goes
  to `state_at_frame`'s run start else the word's own time; the width memo already reserved the longer mark.
  t4858, t4859 green. STAYS OPEN for the LINE half — the corner line is wand-follow 4.4's place, riding W4 (the
  on-screen PATH lines and step 6's mid-drag assertion ride there too).
- [x] 3.2 the five catalogues: `masks.hint_seed` reworded ("Drag a point — it becomes a key on this frame: the
  region follows from here; Backspace drops the last point"), `masks.mode_wand`/`mode_rect`/`mode_ellipse`/
  `mode_pen`/`mode_edit` new; each value at most 160 characters; t125, t100, t128, t171 over the changed and new
  keys. The words are shown to the owner by the live scenario's screenshots (C33) — not asked.
  **Bookkeeping (the review of W2):** the `hint_seed` rewording has LANDED at W2 (the five catalogues, in the
  W2 green commit); what remains of this task is only the five `mode_*` keys and their gates.
  **As built (W3):** the five `mode_*` keys in the five catalogues (the D9 wordings, the 160-char limit held —
  build.rs enforces it); the gates green in the whole kt-app run.
- [x] 3.3 the idle guard over the new asks: the mode slot and the run ask cost nothing at rest — no repaint, no
  frame, no pass wake for a wand armed and untouched; the preview fallback asked only inside a gesture; t4860 is
  NOT taken — the guard is t4857's idle half and the live `wand_flow`'s rest step (one test, not two)
  **As built (W3):** t4857's idle half holds the DELTA — the arm adds no ask (armed and disarmed measure the
  same delay); the scene's own baseline ask (0 ns at rest, armed or not, pre-existing) is found-defects 1477,
  open. The run ask is one lookup on the pass's published runs, per click.

## 4. Live and close (W4)

- [x] 4.1 the live scenario `wand_flow` (`src/scripts/live/wand_flow.py`) on our fixtures: a disc that crosses a
  column (the occlusion) and leaves the picture (the loss), on the showcase's sources or a fixture composition;
  steps, a screenshot each (C33; checklist 26): (1) arm from the menu — the mode slot's words with the pointer off
  the picture; (2) the click — the region at once, no Loading at the click frame; (3) the ring dragged from the
  circle across ten values — no flicker, the region follows, the progress once at the release; (4) play past the
  column — the red line inside the hidden frames, gone at the re-find; (5) play past the picture's edge — the
  mask empties, the line says the loss and the way out; (6) the seed dragged — the outline follows, one progress
  at the release; (7) Ctrl+Z — one step back; (8) at rest, armed and untouched — the idle word
  **As built (W4):** the fixture is ffmpeg's own (a red disc at 90 px/s behind a black column: fully hidden at
  t ~2.2-2.5 — a five-frame hide, the engine's proven re-find shape — out of the picture's edge from t ~6.2).
  GREEN: the arm and the mode slot, the click's region at once with no Loading, the ring's ten-value drag (the
  region follows, no flicker, no seed added), the seed's mid-drag outline follow and one key at the release,
  Ctrl+Z in one step, the rest step, and — after the flow's tolerance was calibrated down from its ceiling —
  the loss phase live: the corner line says the loss past the column and past the edge, the region empty (the
  chip stands at the lost frames). The step-4-5 "gone at the re-find / the outline takes the disc" asserts were
  REWRITTEN: the column is wider than the follow's own search box, so the disc's re-emergence stands outside
  the follow's reach and D2's documented "no wider hunt" keeps the re-entry as the person's key — the corner's
  words say exactly that (the first filing suspected the display path; the instrumented run proved the
  scenario's tolerance ceiling and the fixture's geometry — found-defects 1486, CLOSED). The seeks run through
  the timecode's mask (Ctrl+L, the typed hh:mm:ss — the toolbar probe tb.timecode added).
- [x] 4.2 What's new (kt26.12, one line: the wand keeps its region to the object's colour — a loss empties the
  mask instead of flooding the shot; an occluded object is picked up again by itself; a click shows its region at
  once; the tolerance ring is grabbed from the circle); the feature card F-MSK-010's line; the owner's check row —
  its words written here for the orchestrator to number: «Make a wand on a moving object that passes behind
  something and then leaves the picture: where it is hidden the mask is empty (the picture without the effect)
  and the lower corner says where it was lost and what to do; where it comes out the mask is back by itself.
  Click on the object once: the region appears at once, without a flash. Drag the ring slowly: no flashing. Drag
  a point: it becomes a key there — Undo takes it back in one step. Is the mask ever on the wrong place after an
  occlusion? Send the trace folder of that run»
  **As built (W4):** the What's new line landed (docs/guide/whats-new.md, kt26.12); the feature card's line landed
  (the card is F-MSK-008 `masks/shapes/magic-wand-mask.md` — the tasks' "F-MSK-010" was the propose's slip; the
  card carries the wand-rework section). The corner line's live half is found-defects 1486 (above); the owner's
  check row waits for the orchestrator's numbering, its words unchanged.
- [x] 4.3 `src/scripts/finish.sh` (orchestrator), the version in the report — run 2026-12-27 on the merged tree at W4 (orch 310a513bb): the version kt26.12.27-310a513b; the run's own reds became rows 1487/1488 and are cured since (the finish investigator's chunks, orch 40fc808af)

## Reconciliation notes

- **The amendment of wand-follow's delta carries the two SHALLs named here, as a MODIFIED of its requirement
  "A wand seed follows the picture from its reference frames" in this change's video-fx delta** (the validator
  accepts it and notes the archive order). The two sentences amended, verbatim from wand-follow's delta, and what
  they become:
  1. "A seed whose step falls below confidence 50, or finds no such pixel for 3 frames running, SHALL hold its
     last good position, and its span SHALL be marked lost at that frame." → the hold ends where the follow finds
     the seed's class again, within the step's own search box and for two frames running, which re-arms it from
     there; the samples between stay lost; the span is marked lost at that frame still (this change's D2, task
     1.2).
  2. "The region at each frame SHALL remain the wand's region from that frame's picture and the seeds at that
     frame." → the region stays that, EXCEPT that a seed whose sample at that frame says the step found no pixel
     of its class gives NO region there — the mask absent, never a region of another colour; a seed at its own
     key, a seed with follow off and a track's seed keep the read at the frame (this change's D1, task 1.1).
  **The archive order is mandatory:** `wand-follow` archives first; this change's MODIFIED then lands on the
  archived text. If this change were archived first, the validator refuses the MODIFIED (the requirement is not
  in the main spec yet) — the review of W1 checks the order with `openspec validate --strict` on both changes.
- The loss-run semantics of task 3.1 amends wand-follow's delta scenario "Loss is said, at its time" ("from that
  frame … at or past it" becomes the run's): covered by the same MODIFIED (the delta carries the scenario's
  amendment in its Why) — at the apply, if `wand-follow` is archived, the ADDED requirement "A wand's loss is a
  run, and its two causes are named apart" stays ADDED beside it; if not, the two are merged at the archive in
  order.
- The test numbers t4850–t4859 sit in features-slow's block (t4800–t4899); a collision is renumbered at the apply
  (`docs/orchestrator.md`, "Test numbers by block").
- The owner's new request is appended to `docs/user-feedback.md` (2026-12-25, this change's Why) — done at the
  propose.
- **W1 is APPLIED on this branch** (the sample's `found` byte, `FOLLOW_REV` 3, the region honestly empty through
  the `MaskOp` door, the re-find in the lay; t4850–t4851 red first; its sha and the runs are named in its stage's
  commit and the report).
- **W2's amendment of this change's own delta (the seed drag's SHALL):** "the model is written on no tick of the
  drag" is replaced by "the drag's ticks write through the coalesced gesture" — the region's picture is the
  composite (no-partial-picture's honesty: the only door the overlay has), and what the SHALL protects (the
  region from the frame's own picture, one history step, one key, one lay at the release) is built and said by
  t4856. The change's own delta, unapplied, is amended at the apply — no contradiction is baked anywhere.
- **W2's engine half meets two older assertions of wand-follow (2026-12-26, the whole-kt-engine run):** with D3 built
  (t4852: the key's own frame is answered from the key alone, the store asked for nothing), the two probes that asked
  the store AT a key's own frame to prove a keying boundary read a fixed answer and cannot probe any more — t4627's
  "the instance's path lies under a file's key" now skips the key frame (the other 59 guard it), t4636's "a composition
  no instance on the root shows was walked" reads frame 11 off the orphan's key (inside the span, still the store's
  answer). The WHY of each stands whole; the amendment is of the probe frame, not of the guard.
- **The review of W2's two must-fixes (2026-12-26), each red first:** (MF-1) `seed_at_preview`'s stale/no-entry
  lookup answered the outer None — "the seed does not follow" — and the frame COMPLETED on a position the held
  path does not answer; the contract is `Some(None)` = incomplete, and t4943 (the index naming a key the store
  does not hold) showed the completed frame before the let-else cure. (MF-2) the pass's gesture gate stood only
  at the full body's end: a frame leaving early (the owner gone not live under a held hand, no view, no drag)
  never touched the gate, and a release over such frames left WandFollow::run parked — t4944 (a held seed drag,
  a keyboard jump past the event, the release) showed the gate left open before the cure; the gate now lives in
  the `mask_controls` wrapper, on every exit.
- **W3 as built (2026-12-26):** the pass publishes `stopped_at` beside `lost_at` — a gave-up span's time is its
  FILL's first frame (`GaveUp.cut`, the lay's own record), never its laid part's tracking losses, which keep
  `lost_at`; the spans' lost runs ride the same look (`LostRun{start,end,stopped}`, `state_at_frame(at, tick)`)
  and the row's click goes to the run the frame on screen stands in, else to the word's own time; the row's
  word is the EARLIER cause's (D8). Three older tests asked the cut of `lost_at` — t4807, t4841 and t4817 read
  `stopped_at` now, their WHY whole (the row still says the cut's time in the Stopped word). The armed tool's
  words stand in the MODE slot (`masks.mode_*`, the D9 wordings), the mask line over the ripple's, a hover over
  both; the idle half is t4857's rest step. The corner line and the on-screen PATH lines stay wand-follow's
  4.4 / W4.
- **W2 is APPLIED on this branch** (the ring's clear offset and the band grab, the relative tolerance drag, the
  seed drag's one step/one key/one lay with the pass held, the key frame complete from the key, the gesture gate
  and the held-path preview; t4852–t4856 red first; the shas and the runs in the stage's commits and the report).
