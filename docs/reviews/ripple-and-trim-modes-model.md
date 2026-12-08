# ripple-and-trim-modes, section 1 (the model)

spec-engine, 2026-12-08. Read against `ripple-and-trim-modes` at `ffdccdf1` (code `9c9a3172`, features-slow, off orch
`ca506228`): `kt-model/src/ripple.rs`, the new commands and `amend_batch`/`follow_instances` in `model.rs`, the tests
`kt-model/tests/ripple.rs` and `kt-engine/tests/ripple_render.rs`. I read the code only; nothing was built or run.

## Verdict

**Changes before section 2 builds on it.**
- What is right: the shape of D1 (one vertical point, one reel, locked rows out and named, a link group moved once by
  its smallest id), the identity-keeping region cut (t3420 compares it with the manual split–trim–move), `amend_batch`,
  and the bands following a moved or slipped instance.
- R1 is a correctness defect in the most common case: deleting an event with a crossfade on its right is refused.
- R5–R7 let the model accept or build what D5/D6 say it clamps.
- R2 and R3 are places where the design's rule is not carried out, or not stated.
- R4: task 1.1 is ticked, but the plan is not built over `Indexed`.
- R8–R10 and T1 are small.

## Correctness

**R1. A rippled delete is refused when the deleted event has a crossfade on its RIGHT.**
- `rippled_delete` measures each freed span `[s, e)` from the deleted events. `restore_handles` then gives BOTH
  neighbours their handles back: the left one's end grows right by `out_offset`, and the right one's start grows left by
  `in_offset` (`ops.rs:676`, `room_left`).
- `reaches` looks only at the LEFT neighbour (`c.start < s`, its end inside the span). The right neighbour now starts
  at `e − in_offset`, before the point `at = e`. So it does not move, it ends after `lands`, and `ripple_plan` returns
  `Spanning { clip: right }`.
- Delete the left event of a crossfade pair, or the middle one of three crossfaded events, and the ripple is refused
  naming the very neighbour that should follow. t3419 checks only the left side.
- **The fix.** Per span, the point is the earliest start in `[s, e)` of an event on a moving row that stands there
  after the delete (a restored right neighbour), or `e` if there is none. `delta = reaches − point`. The tail then lands
  at the left neighbour's restored end, and the right one's restored handle sits against it.
- **Test.** Beside t3419:
  - delete the left event of a crossfaded pair: the right one moves to the freed start with its handle back;
  - delete the middle of three crossfaded events: the third starts at the first's restored end.

**R5. A slip has no stop at the material's end.**
- `Command::Slip` is refused only when `source_in + δ < 0`. D5 names two stops, `0` and `MediaRef.duration`, "a warped
  or reversed clip slips along what it reads". A slip past the end passes validation and leaves an event reading past
  its file.
- **The fix.** Validate with `slice_fits_source` on every member of the group at its new `source_in`: the one rule of a
  piece, which `start_room` already uses. A still or a generator has no stop. Add a slip past the end, and a reversed
  slip, to t3426.

**R6. Roll and slide clamp one side's material and one event of each group.**
- `roll_batch` clamps the right event's material start (`start_room`). For the left event's material end, it says "the
  caller's, it knows the source". But the project holds `MediaRef.duration`, and D5 says "clamped by both materials".
  `slide_batch` has the same gap for its left neighbour's end. A roll past the left event's media is refused at apply:
  the whole gesture fails instead of stopping at the edge.
- `TrimStart`/`TrimEnd` act on the whole link group. The clamps look only at the named events. A partner with less
  material is refused at apply. A partner that is not butt-joined on its own row runs over its neighbour there, which is
  a legal overlap, so nothing refuses it.
  - D5 says "the link groups of both".
  - `restore_handles` already clamps by "ALL members of the link group" (`room_right`/`room_left`).
- **The fix.** Add an `end_room` mirroring `start_room`, and fold both over every group member. Add tests to t3429: a
  roll stopped at the left event's media end, and a roll of a linked pair whose audio partner has less material.

**R7. `close_gaps` loses track of a partner it moved.**
- When a link group has members on two selected rows, the first row's `MoveClip` moves the partner by that row's
  offset. On the partner's own row the loop skips it (`continue`), but it sets `prev_end` from the partner's OLD place
  (`r.1 + r.2`).
- Two consequences:
  - the selected events after it on that row close up to the old end, so a gap the size of the partner's shift
    stays;
  - the partner itself can land over its predecessor on its row. That is a legal overlap, so nothing refuses it.
- **The fix.** Choose one offset per group: the smallest gap any member needs closed, so that no member lands over
  anything. Write the members' new places into the row before walking on. Test: a selected V/A pair whose gaps differ on
  the two rows.

## The design's rule, not carried out or not stated

**R2. A partner on a row out of scope is not checked.**
- D1: a group with a member out of scope "moves anyway and is reported in the refusal list if that member would
  collide". The code moves it and checks nothing: the member lands over whatever stands on its row. Since overlaps are
  legal, `apply_batch` says nothing either.
- Either refuse (`PartnerCollision { clip, with }`, the same as Spanning), or carry the collisions in `RipplePlan` so the
  status line names them. D1's wording reads as the second. Write in D1 which one it is, and test it in t3416 or
  t4239.

**R3. What stands in the freed span `[at + δ, at)` when δ < 0.**
- A clip there refuses (`Spanning`). The service rows and the references do not get one rule:
  - a morph block or camera event starting inside the span is only shortened, clamped at `MIN_CLIP_DURATION`. Its
    content's end lands before its start;
  - one lying wholly inside stays, now over the tail's first piece;
  - a marker inside stays and points at other material. A range marker or area starting inside is clamped, to 0 or
    to `MIN`.
- D1 says only "spanning stretches or shrinks by δ". It does not say what lies inside the removed span.
- I recommend that a block starting inside the span refuses the same way a clip does: owner's Q1 a, "the obstacle
  named". For markers, the design must decide whether they refuse or are removed with the span. A silent drift is the
  F-TL-001 complaint the morpher delta was written against.
- With that, the clamps are only guards. Add a test with a camera event and a marker inside the deleted span.

**R4. `Indexed` (task 1.1, Risks).**
- The plan scans linearly:
  - `p.clips` once per link group to find its members;
  - `moving.contains` on a `Vec` inside the spanning check and the layer guard.
- With `All` on a few thousand events, that is millions of comparisons per plan. `rippled_delete` builds a preview and
  a plan per freed span.
- The design promises `Indexed` (builder-cost-guard), and 1.1 is ticked. Use the index for the group members and a set
  for `moving`, or untick 1.1 and say why.

## Small

| # | Where | What |
|---|---|---|
| R8 | `amend_batch`, D2 | It joins by revision equality. A batch that changed nothing moves no revision, so a footprint recorded after it would amend the PREVIOUS, unrelated step. Say in the method's doc and in D2 that the app records the footprint only when its edit moved the revision. `note_still_rendered` moving the revision just makes it an ordinary step, which is conservative and fine. |
| R9 | the layer guard | It checks the moving clips at their OLD places. A clip coming INTO the referenced window from after it changes the layer's pieces too. Check the new place as well. |
| R10 | `rippled_delete`, `rippled_region_cut` | On a preview error they return `Ok` with the plan so far. `apply_batch` then refuses with the same error, so nothing partial lands, but the caller learns the reason later and from elsewhere. Return the error. |
| T1 | t3432 | The scenario says "`effective_clips` patches the same two pieces"; the test checks only the marker's tick. Assert the patched pieces. |

## Summary

| # | Where | What | When |
|---|---|---|---|
| R1 | `rippled_delete` | the point is the restored right neighbour's start; tests for a right-side and a two-side crossfade | before section 2 |
| R5 | `Command::Slip` validation, t3426 | `slice_fits_source` on every member (the end stop) | before 2.4 |
| R6 | `roll_batch`, `slide_batch`, t3429 | both materials, every group member | before 2.4 |
| R7 | `close_gaps`, t3430 | one offset per group, new places tracked | before 2.1 |
| R2 | D1, `ripple_plan` | an out-of-scope partner's collision refused or reported (state which) | before section 2 |
| R3 | D1, `ripple_plan` | the rule for blocks and markers inside the freed span | before section 2 |
| R4 | `ripple_plan` | over `Indexed`, or untick 1.1 | before archive |
| R8–R10, T1 | as above | small | any time |
