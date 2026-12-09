# background-during-play, stages A and B (0a94a750, 62f71c0a, a772829c, 63926330)

spec-engine, 2026-12-09. Read against `background-during-play` at `63926330` (mosh-sharp, on orch `8c16df33`):
- the pressure vote and its signs in `player.rs`;
- the two pools and `checkpoint_here` in `kt_time::sched`;
- `prio::Want::Pool`;
- the copies' hold;
- the tests named.

Checked against my design (D1–D7, with 2.3). I read the code only; nothing was built or run.

## Verdict

**Merge-ok for stages A and B.**
- C1 answers the copies question, and it is a change to make before stage 4's measurement.
- S1 is small.
- The rest of the change (2.2/t4535, t4538 on the real lanes, 4.x) stays as listed.

## What is right

**The pressure vote (D1).**
- `why::PRESSED` replaces `PLAYING` in `pausing()`.
- `Pressure` holds its vote `PRESS_HOLD` (1 s) after the last sign. A pause releases it at once. Render passes and UI
  frames relax it.
- **The signs are read where they are known, never in the callback** (invariant 6):
  - the ring below a third, at each pass's start and at each burst;
  - a skipped preview frame, in the app;
  - a slow pass, judged per burst.
- **The per-burst judgment is the right correction of my D1.** A render slower than the device never ends its pass,
  so a check at the pass's end would never come. t4534 caught it.
- The bar says "waits" only while pressure is up, and Diagnostics has the line. t2231, t2238, t2495, t3641 and t3756
  are rewritten as D4 said; t4533, t4534 and t4536 are new.

**The lowered pool (D2).**
- `sched-low-*` has a quarter of the cores, 1 to 3. Each worker asks `Want::Pool` first: nice +10 and the idle I/O
  class, and Windows' background mode for its own thread.
- `pick` takes a lane only in its own pool. So now, answer, near and offline never land low, and the `capped` rule
  applies to the normal pool only.
- t4532 and t4532b read the lowered priority back. t2230, t2233, t3636 and t4117 are rewritten for two pools.

**The checkpoints (2.3, in part).**
- `checkpoint_here()` reaches the running job's context through a thread-local `Ctx`. On a thread with no job, such as
  playback's media workers, which run the same decoder loops, it costs one TLS read and does nothing. Right.
- The longest stretch between checkpoints is measured per class, and t4538 reads it.
- The checkpoints sit in the decoders' packet loops and in the offline render's frame and block loops.

## C1. Copies run during play now, at normal priority: lower their work, not their thread

- Before this change a proxy copy waited for the play (`is_playing`). Now it is held only by pressure and by an export.
  That is right by the owner's rule: a copy is a cache.
- But its thread keeps normal priority, because t4117 says it starts the playback media worker on a swap, and a
  worker started from a lowered thread would inherit the nice.
- So a copy's transcode — a decode, an encode with FFmpeg's own threads, the disk — runs during play as the render's
  equal. Pressure stops it only after the play is already short: a skip or a starved ring has already happened.
- That is the class D2 exists for. "Only pressure between frames" does not meet it.
- **The fix.** Keep the copies' thread at normal priority for what it starts for playback, and run each copy's `make` on
  a short-lived leaf thread that lowers itself first (`prio::ask(Want::Background)`).
  - A thread can always lower itself. FFmpeg's encoder threads started inside `make` then inherit the lowered priority,
    which is right for them.
  - The swap, which starts the media worker, stays on the normal thread.
  - Add the leaf to t4117 as "background".
- D6's row for copies then reads "runs, its make lowered; held by pressure between frames".

## S1. One slow burst raises a second of pressure

- The slow sign compares the pass's elapsed time with 75 % of what its bursts cover, from the first burst on.
- At one burst the bound is 16 ms. One burst that is slow for a reason of its own (a reverb's first block after a seek,
  a chain rebuilt) raises `PRESSED` for a whole second, though the ring is full.
- Over a long play these blips add up in D5's "share of time PRESSED was up", and the background runs less than the
  machine allows.
- **The fix.** Judge the slow sign only after a few bursts (at least 4, about 85 ms covered). Or require the ring to be
  falling as well. The ring sign itself already catches a pass that is genuinely behind.
- Stage 4 measures the share, and this keeps it honest.

## Found under load (not this branch's, from mosh-sharp)

- **t4622b** (wand-follow): `laid()` waits for `done == of` while `of` does not yet include the second span under load.
  It is a race in the test, for features-slow: wait for the paths to be in the store, not for a progress count.
- **t3826**: a child writer exited unsuccessfully with no message, after 47 s, with no OOM in the kernel's log. It needs
  a found-defects row with the child's exit status and its stderr kept, so that the next time it names itself.

## Summary

| # | Where | What | When |
|---|---|---|---|
| C1 | kt-engine `copies.rs` (`make` on a lowered leaf), t4117, D6's row | a copy's work lowered, its thread kept normal for the playback worker | before stage 4's measurement |
| S1 | `player.rs` the slow sign | judge it after a few bursts (or with a falling ring) | before stage 4 |
| — | t4622b, t3826 | the test race to features-slow; a row for t3826 with the child's status and stderr | any time |
