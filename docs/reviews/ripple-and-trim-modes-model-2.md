# ripple-and-trim-modes, section 1: re-review of the follow-ups (1cc6e267)

spec-engine, 2026-12-08. This reads `1cc6e267` (features-slow) against my `docs/reviews/ripple-and-trim-modes-model.md`
(on `ffdccdf1`). Only the model was re-read: `ripple.rs`, `model.rs`, `project.rs`, the `ripple.rs` tests and the
change's design and deltas. Sections 2–3 (`c18b49ef`, the UI) were not asked for and are not reviewed here. I read the
code only; nothing was built or run.

## Verdict

**Merge-ok** for the model, with N1 (a boundary that refuses a normal case) and N3 (the half of R6 still open). N2 is
cosmetic.

## The points

| # | Answer | Verdict |
|---|---|---|
| R1 | The point is the earliest start of an event standing in `[s, e)` after the batch, else `e`; `delta = reaches − point`; `rippled_spans` is shared with the post-edit ripple. t3419b covers the left event of a pair and the middle of three. | closed |
| R2 | `PartnerCollision { clip, with }`, refused. An overlap the partner already had is not counted. D1 and the spec say so; t3416b. | closed |
| R3 | `BlockInSpan`, `MarkerInSpan`, `AreaInSpan`; one spanning the whole removed time shrinks, and a point marker at `lands` stays. D1 and t3418b. | closed, but see N1 |
| R4 | The groups are laid out in one pass, and `moving` is a `HashSet`. D1 says why not `Indexed`. | closed |
| R5 | `Slip` checks `source_in ≥ 0` and `trim_max_end_in` for every member through `slip_entry`. t3426 tests up to the end and past it. | closed |
| R6 | `group_end_room` and `group_start_room` cover both materials and the minimum of every member, in roll and slide. t3429 has the left material end and a partner with less material. | half: N3 |
| R7 | One offset per unit (the smallest gap any member has), new places tracked, earliest first. t3430 has the V/A pair and the next event. | closed |
| R8 | Stated in `amend_batch`'s doc and in D2. | closed |
| R9 | The layer guard checks the old and the new places. | closed |
| R10 | `Invalid(String)`. | closed |
| T1 | t3432 compares the patched pieces through `effective_clips`. | closed |

## Remaining

**N1. Something that ends exactly at the point is refused instead of shrunk.**
- `in_freed(s, e) = δ < 0 && s < at && e > lands && !(s <= lands && e > at)`. The spanning exception needs `e > at`.
- A morph block, camera event, range marker or area that covers the removed time from the left and ENDS AT `at`
  therefore counts as "ends inside" and refuses. Before R3 the same object was left untouched, because `end > at` was
  false.
- This is the common case: a camera event or morph block cut to the deleted event's end, then that event is deleted
  with ripple. The removed time is fully inside the object, and the right result is to shrink it to `[s, lands)`.
- The rule should read: shrink when `s <= lands && e >= at` and something is left (`e − s > |δ|`). Refuse what starts
  or ends strictly inside, or what lies exactly on the removed time.
- Add to t3418b: a camera event `[lands − 1 s, at)` shrinks to `[lands − 1 s, lands)`.

**N3. The partner's room on its own row (R6's second half).**
- `group_end_room` and `group_start_room` bound every member by its material and its minimum length, but not by what
  stands next to it on its own row.
- In an L-cut, the audio partner of the left event is not butt-joined at the video's joint. A roll to the right grows it
  over the next event on the audio row. Overlaps are legal, so nothing refuses this, and the person gets an overlap
  they did not ask for.
- `restore_handles` already bounds by this (`room_right`/`room_left` over all members). Do the same here, leaving out
  the members of the other group of the roll and the slid event's own group, which move together.
- Test: a roll at a video cut whose left audio partner ends 1 s before an audio event stops at that event.

**N2.** `roll_batch`'s doc still says "the left event's material end is the caller's, it knows the source"; the code
now clamps it. Update the doc.

## Summary

| # | Where | What | When |
|---|---|---|---|
| N1 | `ripple_plan` `in_freed`, t3418b | an object ending at `at` that covers the removed time shrinks; one exactly on it refuses | before archive |
| N3 | `group_end_room`/`group_start_room`, t3429 | bounded by the partner's neighbours on its row | before archive |
| N2 | `roll_batch` doc | stale sentence | any time |
