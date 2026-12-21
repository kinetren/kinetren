# Review: found-defects 946 (7db129b5, branch t3665-pause-resume, on orch 811d6bf3)

spec-engine, 2026-12-09. Read only: nothing was built or run.

**Verdict: merge-ok once S1 is fixed. F1 is closed or recorded in the same commit.**

## What was checked

- **Invariant 6.** The cpal callback (`kt-app audio_out.rs` `Sink::fill`) touches `consumed_frames` only by
  `fetch_add`. `AudioShared::fold` is taken by the render thread, by `play()` on the UI thread and by the
  prefetch thread, never by the callback. No lock or allocation reaches the callback path.
- **The fold value is the right one at each site.**
  - The render thread's direction change and loop flip fold with the value stored by the PREVIOUS pass, so it
    carries the former direction and the former effective region. That is the coordinate system the device's
    quanta were heard in.
  - The pass's own fold stores the new `(dir, effective_region)` and folds under the same guard. `before` and
    `after` for the wrap flight event are read inside the guard, as the old code read them around the advance.
- **Locks.** `seek_where_it_stands` holds `fold` across `seek_all` (the workers' read lock and `wake.notify`).
  The render thread takes `fold` with no other lock held, at all three sites. There is no inverse order, so
  there is no deadlock.
- **The class.** `consumed_frames` is zeroed in exactly three places: the generation change, the direction
  change and the loop flip. The last two now fold first. A generation change is a seek: to an absolute place
  it rightly drops the count, and the three "render again from the playhead" sites (`set_loop_region` on a
  pause, `play()` after a due settle, the prefetch thread's settle) now go through `seek_where_it_stands`.
  The other seeks in the program (kt-app `app.rs:3476` marker jump, `compliance.rs:319`, `lessons.rs:745`)
  seek to a computed place, not to the read playhead. The marker jump's `next_stop(cursor)` reads an unfolded
  cursor, but only for one render pass after a pause, and it seeks to a marker. That is not this class.
  The found-defects row records the walk.
- **The tests do not weaken t3665.** Its assertions are unchanged. The only change is `drains_flush` on its
  device thread, which is what the app's output thread sets (`audio_out.rs:508`), so the test now matches
  the app. `settled_head` waits longer than before (also until `consumed_frames == 0`), which is stricter.
  t4610 and t4611 inject the uncounted quantum by hand and assert the exact playhead; both are red on the old
  code as the row says (the old `seek(playhead())` and the old reset zeroed it).

## Findings

**S1 (must fix): a doc comment now belongs to the wrong function.** `fold_consumed` was inserted between
`seek_all`'s doc comment ("A seek: the flush BEFORE the generation …") and `seek_all`. Rustdoc joins both
blocks onto `fold_consumed`, and `seek_all` has no comment. Move the D3 comment back above `seek_all`.

**F1 (close or record): the settle during play can still lose one quantum.** `seek_where_it_stands` folds,
then `seek_all` stores the flush and bumps the generation. A callback already filling when the fold ran
pops old-ring frames and adds them to `consumed_frames` after the fold. The render thread then sees the new
generation and zeroes them. On a pause this cannot happen: the callback counts nothing while
`!is_playing()`, and a person moves an end long after the last callback. During play (the prefetch thread's
settle, `REGION_SETTLE` after an end moved into the rendered sound) the device stands back by at most one
callback quantum, about 10–20 ms heard twice. That is half of the old bound, but not closed.

Close it with either of these:
1. `seek_where_it_stands` records the generation it made (for example `shared.in_place_gen`). The render
   thread's generation branch, for that generation, folds `consumed_frames` with the old fold value instead
   of zeroing it. After the flush the callback counts nothing until the new start (`!edge.started()`), so
   whatever arrives is old-ring sound heard from the playhead the seek stood on.
2. Keep the code, and write the bound into the transport scenario and the found-defects row: "during play,
   at most the one callback in flight at the seek".

Either is enough for this stage. Option 1 is the actual fix for a path the commit message names as fixed.

## Not findings

- `set_loop_region`'s `near` reads the unfolded head. The margin is two rings, so a couple of quanta do not
  change the decision.

## Re-check of 8ef02f5e (S1, F1)

**Verdict: fix R1 first (a few lines), then merge-ok. No re-review is needed if R1 is done as written below.**

- **S1 closed.** The D3 comment is above `seek_all` again.
- **Invariant 6 holds.** The callback is unchanged: one `fetch_add`. `in_place_gen` and `fold` are not read on
  the callback path.
- **A stale `in_place_gen` cannot be inherited.** `Transport::seek_frames` bumps the generation with `fetch_add`,
  so generations never repeat. A later ordinary seek makes G+1, which never equals the stored G, and the
  generation branch drops the count, as it should. The render thread takes `fold` before it compares, and
  `seek_where_it_stands` stores `in_place_gen` before it releases `fold`. So a render thread that met the
  in-place generation always finds it named.
- **t4610 is not weakened.** The end moved from `head + Q + BURST` to `head + 2Q + 4·BURST`. That is still
  inside the two-ring "near" window, the scene guard `generation + 1` still holds, and the first assertion
  (the uncounted quantum) is unchanged. The new end only keeps the second quantum from wrapping.

**R1 (fix): `in_place_gen` names a generation read after the seek, not the one the seek made.**
`seek_where_it_stands` stores `transport.generation()` after `seek_all` returns. An ordinary `Player::seek` does
not take `fold`. If it runs on another thread between `transport.seek` and that store (the UI's seek racing the
prefetch thread's settle during play), its generation G+1 is named in place. The render thread then folds, at
the user's new place, the old ring's quantum that it should drop, and the play stands up to one quantum past
the seek's target. That is the same size as F1, in the other direction.

Fix: take the generation the seek itself made. For example `Transport::seek_frames` returns
`fetch_add(1) + 1`, `seek_all` passes it through, and `seek_where_it_stands` stores that value. The ordinary
seek's G+1 then never matches. No new test is required: the window is a few instructions wide.

**P (note, no change asked): the F1 half of t4610 does not decide between the old and new code every run.**
`set_loop_region` wakes the render thread. If that thread meets the new generation before the test's second
`fetch_add`, the quantum is folded by an ordinary pass, and the old code passes too. The test is red on
7db129b5 only when the render thread is slower than the test thread. Taking it under the commit's word that it
was red there, it still proves the fix only sometimes. Holding `player.shared.fold` from the test does not close this: the render thread may already be past
the branch. To make it decide every run, add a for-tests seam like 1033's that keeps the render thread from
meeting generations until the test has added the quantum. If
neither is wanted, say "red on the old code when the render thread meets the generation after the add" in the
test comment.
