# cache-graphs 1.1: the disk tiers' counters (f2ffd560)

spec-engine, 2026-12-08. Read against `cache-graphs` at `f2ffd560` (features-slow, from orch `3d07e6ae`):
- `DiskCounts` and the counters of `RenderCache` in `render_cache.rs`;
- the misses and bytes in `mix_disk.rs`;
- `Player::disk_counts`;
- t4520, in two parts.

I read the code only; nothing was built or run.

## Verdict

**Merge-ok for 1.1.**
- F1 answers features-slow's question. It changes what F-miss and M-miss count, and it should land before 1.2 draws
  them: a graph of the current count would be mostly noise.
- N1 and N2 are small.

What is right:
- The counters only grow, are `Relaxed` atomics, and are read as deltas. None is on the callback. The clocks only
  measure and steer nothing, so invariant 11 is untouched.
- `stores`, `restores`, `enc_ns` and `write_bytes` come at the commit. `read_bytes` comes with a successful read.
- The mix's write keeps its public `bool` and returns its bytes through `write_block_bytes`. A write that moved nothing
  adds 0.
- A memo copy (1162) is not a disk read, and the writer's `read_kept` is not a disk read either. Neither is counted as
  one. Right.
- t4520 starts from a new player that has counted nothing, and checks stores, encoder time, write bytes, a restore's hit
  and read bytes, and a miss. The mix part checks the write, the restore and a miss.

## F1. A miss should be a moment the tier was expected to hold, once per state

**The answer to features-slow's question: yes, as counted it is mostly noise.**
- Every ask for a moment that is absent adds one. That covers `may_hold` false, `!contains`, and an empty or
  wrong-sized `get`.
- Two callers ask. The displayed frame asks for every frame the display does not already hold
  (`restore_in_time`). The render-ahead producer asks for every moment ahead (`restore_from_disk`).
- So on a project, or a range, that the tier never wrote, F-miss runs at the play's frame rate plus the producer's
  look-ahead. That holds for a light project the tier will never write, and for a fresh project before its first rest.
- On the graph that reads as "the disk cache is failing" exactly where it has nothing to do. It also repeats: a play
  through the same cold range counts every lap again.

**The definition that says something:**
- **Only moments the tier is meant to hold:**
  - a moment in the kept set (`kept_moments`: the play keeps it, so the writer writes it);
  - or one whose measured cost at this size is heavy (`rc.heavy(step)`, the planner's own test).
  A light moment the tier would never write is not a miss. It was never the tier's.
- **Once per moment and state:**
  - a small set of `(t, state)` already counted, cleared when the state key changes (as the prerender's `done` is);
  - so a moment absent on disk is one miss, however many frames and laps ask for it;
  - bounded like `restored_as`: past a cap the memory starts again, and the only cost is one more count.
- With that, F-miss means "a moment that should come from disk did not". It is high right after an edit (the new state
  is not written yet) and falls to zero as the writer catches up. That is the shape the graph is for.

**The mix, the same way.**
- `missed` is counted per block on each read pass, and a block absent ahead is asked again on the next pass.
- Count a block once per `(ctx, block)` until the mix context changes.
- Count only blocks the kept mix wanted. The `want` slots are already that, but only a block with no manifest skips the
  `want` check, so it still counts. Make that path ask `want` too, or leave the no-manifest case out of the miss.

**D2's text.** Change "moments asked of the disk tier and not found" to "moments the tier should hold (kept, or measured
heavy at this size) asked and not found, once per state".

**t4520's miss step.** It asks an absent moment until the count moves. With F1, the absent moment must be one the tier
should hold: a heavy measured moment of this state that was not written. Then assert that one ask after another counts
once.

## Small

- **N1. V-enc includes the segment's write, and on a loaded machine the writer's wait.**
  - The commit's timer covers `store.commit`, which is the encoder's finish together with the segment's file write.
  - Both pushes are timed on the writer, a lowered thread. On a busy machine its time includes being starved.
  - Both are honest wall time, but the graph's legend says "encode". Either time only the encoder's finish (if
    `commit` can say where the finish ends), or name the series "encode and write, ms per frame" in 1.2's text.
- **N2. A read refused by the size filter read the bytes.**
  - In `restore`, `get` reads the frame and only then is it refused for its size. That read counts a miss and no bytes.
  - Count its bytes too (the disk did the read), or note it. A size mismatch is rare, so this is for honesty, not size.

## Summary

| # | Where | What | When |
|---|---|---|---|
| F1 | `render_cache.rs` (`note_miss` callers), `mix_disk.rs` (`missed`), design D2, t4520 | a miss only for a moment the tier should hold (kept, or heavy at this size), once per moment and state; the same for mix blocks | before 1.2 graphs it |
| N1 | `commit`, the prerender's and writer's pushes; 1.2's legend | say "encode and write", or time the finish alone | with 1.2 |
| N2 | `PreviewParts::restore` | a size-refused read counts its bytes | any time |
