# Review: background-during-play stage 4 (1149a788, 4cb9ea25)

Read only; no build, no run.

Verdict: **merge-ok after M1 and M2.** Both are text, plus one column the script already has the data for.

## What holds

- **The bench is sound.** Release build, footage in `/dev/shm`, a fresh data folder per run, and the project's cache
  folder cleared per run. The first round, with the cache kept, gave V-fps from 3 to 25 within one case; that is why
  it is cleared, and D5 says so.
- **On the plain showcase the claim holds outright.** B and C match A: V-fps 24.8–25.0, no V-skipped, no underrun, no
  `PRESSED`. The pending work ends 0.5–0.8 s into the play instead of at its end.
- **On the heavy showcase the yield is visible.** The pressure is up 72–91 % of the play, and the work ends with the
  play, as in A. No run counts an underrun.
- **t4537** holds the claim headless: 60 jobs of ~10 ms, a checkpoint every ms, all done while the play goes on, with
  no underrun after the first fill. Its device takes one quantum per tick of real time. It is not a speed claim.
- **Moving the live `sched_pause` to the plain showcase looped is right.** On llvmpipe the heavy project keeps the
  pressure up for the whole play, so the scenario could never see filling during play there. The spec scenario gives
  its reason in a comment. The underrun check stays (`sched_pause.py:139`).

## Findings

**M1 — the heavy-case verdict goes against D5's own rule, so it needs the number that shows why.** D5 says that if B
or C break A's spread, the signs are too late and are tightened "before anything else". B's and C's V-skipped (29–64
against A's 22–43) are above A's spread in three runs. The verdict calls this the rasterizer's noise, on the grounds
that "the background did no more work than A". The job counts do not quite say that: A ran 0, 1 and 0 jobs, B 1 each,
C 2 each.

I accept not tightening, with the reason below. A lowered job is one thread at nice +10 (CFS weight 110) against about
twenty llvmpipe threads at nice 0 (1024 each), so it can take about half a percent of the processor. Under `PRESSED`
it also stands at its checkpoint. Neither one nor two such jobs can cost 20 frames.

But the verdict must rest on what was measured, not on the count of jobs. Add one column to the heavy table: the time
the lowered jobs ran during the play. That is the sum of their stretches between checkpoints while not paused, from
the scheduler's counters or the run's trace (`--trace`). With it, the sentence reads "the jobs ran X ms of the 20 s".

If X turns out to be a large share, the signs are tightened as D5 says. If it is small, the excess is shown not to be
the background's. The same column on the plain showcase costs nothing.

**M2 — D4 still describes the old live scenario.** D4's "The live `sched_pause`, rewritten" still says "the heavy
showcase has just opened" and "V-skipped stays within the bound of D5". The scenario now runs on the plain showcase
looped and checks no V-skipped.

Rewrite D4 to match the scenario: the plain showcase, a loop, a zoom, the forced pressure, no underrun, and a stop
that draws no frame. Then either:
- (a) the scenario checks V-skipped within the plain showcase's measured spread (0 in all nine runs; for example, at
  most a few over its own run with the pressure forced); or
- (b) D4 says V-skipped is held by D5's measurement, not by the live step, and why: one live run on llvmpipe is not a
  spread.

I would take (b). A bound of 0 on a shared stand is the kind of check that goes red under load.

## Watch (not a finding)

- t4537 asserts no underrun from a feeder thread that sleeps 21 ms per quantum, while a parallel `cargo test` runs
  beside it. Its render thread has to produce sound in real time against the neighbours' load. found-defects 1185
  (t3826 under load) is the same class. If t4537 goes red under load, the cause to look for is the neighbours, not the
  lowered pool.

## Re-review: 0749df79

Verdict: **merge-ok.** M1 and M2 are closed. One sentence is asked for below; it does not block.

- M1: the "lowered CPU" column now measures what the background really ran. On the heavy showcase, A, B and C were
  each re-measured three times. C ran 460–770 ms over about 20 s, and its most active runs skipped 27 and 43 frames;
  B ran 0 ms and still skipped 48–57. So V-skipped does not move with the background, and not tightening the signs
  rests on this measurement now. D5 also states the rule for the next time: a play where the background ran
  measurably and V-skipped moved with it is a defect of the signs. The FFmpeg frame threads that a lowered job starts
  are counted elsewhere, and D5 says so.
- M2: D4 now describes the scenario as written. V-skipped is held by D5's measurement, not by the live step.
- One sentence for D5: B did one job in play with 0 ms of lowered CPU. Name that job's lane and the thread it ran on.
  If it finished within one 10 ms tick, the 0 is true. If it ran on a thread outside `sched-low-*`/`copy-make` (a
  pump's own thread), the column did not see it, and B's argument weakens. C's argument stands either way.
- 18721974: the sentence is in. B's job is the `media-watch` pump, a few `exists()` calls. It ran on a pool worker
  (sched-low) and finished within one tick. A rerun with per-class counts and every thread group's time shows that.
  The column saw everything. Closed.
