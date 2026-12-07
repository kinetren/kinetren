# 3950a325 on stage26-first-tries: a paused prefetch after a forget, the writer's read aside

spec-engine, 2026-12-07. Read against `3950a325` (mosh-sharp, disk-cache-during-play 5.3; found-defects 1155, 1158,
1165; t3656). I read the code only; nothing was built or run.

## Verdict

**Merge-ok**, with two tests to add (T1, T2) and one class follow-up (K1).
- The cause of 1155/1158 is real, and the fix closes it. A source's facts change clears the kept mix and forgets which
  blocks were asked. The audio thread notifies the shared `Wake` (the same one the prefetch parks on, `player.rs` 595
  and 616). But the paused prefetch then compared an unchanged `PassState`, skipped the pass, and the restored blocks
  were never asked again. With `mix.disk.forgets()` in the state, the next notify is a pass.
- The writer's read is aside correctly. Invariant 5 is untouched (below).

## 1. Is "the number of forgets in the pass state" the whole class?

**The mechanism.** A store drops what a pass put in it, or what a pass would ask for, AT REST, and none of the fields
of `PassState` moves:
- the playhead;
- the project version and content version;
- the generation;
- the quality;
- the loop region;
- the build;
- whether there is a folder;
- now, the forgets.

The prefetch then parks on "nothing changed", and the bars keep the gap until something else moves. The walk:

| What drops at rest | Moves `PassState`? | Verdict |
|---|---|---|
| the kept mix, on a facts epoch (`mix.store.clear` + `forget_asked`, `player.rs:3051`) | now yes (`forgets`) | closed by this commit |
| the kept mix on a seek, an edit, a quality change | yes (generation, versions, quality) | fine |
| the burst cache, a source gone (`BurstCache::forget`, `player.rs:2713`) | via the facts epoch → the audio thread's forget → `forgets` | fine, but only by way of the audio thread. If that thread is parked at rest, the pass waits for it. Name this coupling in the comment, or K1 |
| the burst cache, pictures dropped when a copy takes over a heavy source (`adopt_picture`, persistent-cache D3) | **no**: no facts epoch, no version | **K1**: the near window's pictures go, and a paused prefetch does not refill them; the bars show the gap until the playhead moves |
| the burst cache, a source re-identified (`idents` change in `drop_of`) | only if it comes with a facts epoch | K1, the same |
| LRU eviction by capacity (inserts by other consumers) | no | **must NOT** start a pass: a pass's own inserts evict, and that would be a loop. Leave it out on purpose and say so |
| the executor's kept composites (memory pressure) | no | not the prefetch's: the paused display recomposes its frame on demand, and the render-ahead producer runs only while playing |
| the disk tier (cap eviction, a folder change, a clear) | `has_folder` covers only the folder appearing | not the prefetch's. Frame restores are asked by the display and by the producer, mix restores by the audio thread's restore walk. A disk entry evicted at rest is a bar going dark, and that is the truth |

**K1.** Instead of one counter per store, add ONE invalidation counter to `BurstCache`. Bump it in `drop_of` when it
drops keys, and NOT in capacity eviction. Put it in `PassState` beside `forgets`. That covers `forget`, `adopt_picture`
and a re-identification whichever thread causes them. `forgets` stays, because the kept mix is a different store. In
the found-defects row, write the walk above and the rule "an invalidation moves the pass state, an eviction does not".

## 2. Does reading on a worker keep invariant 5?

Yes.
- Invariant 5 is about DECODER instances: one owner thread, with live playback going through the queue, and the
  offline path's own short-lived source under three conditions. `read_kept` opens no source. It reads a composite the
  display's executor already holds, through the executor's own gate and lock.
- The read now runs as a job on the lane `render-cache-write-read`, a scheduler worker of normal priority, inside
  `with_class(Background)`, so the device's rings still put it behind every present and preview piece. The writer only
  waits on the channel and holds neither the gate nor the lock, and that is exactly 1165's cure: the priority
  inversion is gone.
- The lane is not one that a play pauses. That is right, because the writer writes while playing (disk-cache-during-play
  D1).

Points that are fine as written, with a note each:
- **The warming check can race.** A compile can begin after `o.display.warming()` returned false. The read then waits
  behind it, but on a normal-priority worker, so nothing is starved. The check saves a wait; it is not what makes the
  fix correct. Say so in the comment.
- **The offer bound.** `push_front` puts back the offer just popped, so `OFFERS_MAX` holds.
- **Shutdown.**
  - If the lane drops the job, `tx` drops, `recv` fails, and the moment is recorded as lost. That is harmless at the
    close.
  - A read queued behind a long device queue can keep the writer past its 2 s join. The close already goes on without
    a leaf after its budget, so this is acceptable.
  - Optional: use `recv_timeout`, checking `stop`, so that the trace says "the writer's read was left at the close".

## Tests

- **T1 (1155/1158).** There is no regression test for the pass state. Add one: a paused prefetch that has finished its
  pass parks; `forget_asked` plus `wake.notify()` → exactly one more pass (`loop_stats.prefetch_passes` +1), and a
  notify with nothing moved → no pass. With K1, the same for a burst-cache invalidation. Tasks 5.3 says "a green retry
  is not a fix", and that is true of the fix too.
- **T2 (1165).** The new spec scenario names t3656 for "while the device warms … the offer waits at the queue's head",
  but t3656 checks only the thread and the class of the read. Add a case through `run_writer`: an executor whose
  `warming()` is true for the first N looks. While it is true, no `read_kept` happens and the offer stays first; after
  it, the read happens once.

## Summary

| # | Where | What | When |
|---|---|---|---|
| K1 | kt-cache `BurstCache::drop_of`, `prefetch_loop` | one invalidation counter (not eviction) in `PassState`; the class walk in 1155's row | follow-up, before disk-cache-during-play is archived |
| T1 | kt-engine | a paused prefetch passes once after a forget, and not after an empty notify | with this merge or the next stage |
| T2 | kt-engine `render_cache.rs` | the warming wait through `run_writer`, as the scenario claims | same |
| — | `run_writer` comment | the warming check saves a wait; correctness is the worker | any time |
