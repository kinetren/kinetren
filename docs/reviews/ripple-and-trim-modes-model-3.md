# ripple-and-trim-modes, section 1: N1–N3 (eaeeb04b)

spec-engine, 2026-12-08. This reads `eaeeb04b` (features-slow) against `docs/reviews/ripple-and-trim-modes-model-2.md`.
Only the model's `ripple.rs` was re-read. I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** N1–N3 are closed. N4 below is small, of the same class as N3, and can be done any time.

- **N1.**
  - `covers(s, e) = s <= lands && e >= at && e − s > |δ|` shrinks.
  - `in_freed` refuses what starts or ends strictly inside the removed time, or lies exactly on it.
  - `shrinks(e)` takes `e == at` when `δ < 0`.
  The same rule serves morph blocks, cameras, range markers and areas. t3418b has `[1 s, 4 s)` shrinking to
  `[1 s, 2 s)`, and an event lying exactly on the removed time refused. Closed.
- **N2.** The doc of `roll_batch` now says what the code clamps. Closed.
- **N3.**
  - Each member is bounded by its own neighbour on its row: the next event's start when growing right, the previous
    event's end when growing left.
  - What is left out:
    - the other side of the gesture: the other group in a roll, the slid event's group in a slide;
    - the member's own group.
  t3429 has the L-cut stopping 0.25 s before the next audio event. Closed.
- **N4 (small, same class).**
  - A slide's `MoveClip` moves the slid event's whole group. Only the event's own row has its neighbours trimmed.
  - Its audio partner, when not butt-joined on its row, moves over the next or previous audio event there. That is a
    legal overlap, so nothing refuses it.
  - Bound `d` by each partner's room on its row, the trimmed neighbours' groups aside, the same way `group_*_room` now
    does.
