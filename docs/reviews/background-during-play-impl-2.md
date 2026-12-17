# Review: background-during-play 2.3, t4538 on the real lanes (8d26481f, f655b8aa)

On top of 54a721ea (in orch). Read only; no build, no test run.

Verdict: **merge-ok after N1 and N2** (both small).

## What holds

- Counting checkpoints instead of timing a stretch is the right check for a real lane. The open of an FFmpeg source is
  one call, ~40 ms in debug, and nothing can split it. A time bound on a short job measures that call, not the lane.
  The kt-time half (t4538) still proves that a vote stops a job at its next checkpoint. Together they prove "stops
  within a step". D1 already names the open as the slowest step.
- Thumbnails: a checkpoint after the open and after the decode, and the decoder's own checkpoint between packets.
  t4538b reads a 12 s file up to 11 s and needs at least 30 checkpoints; without the decoder's it would see 2. The
  thumbnail lane is `Class::Visible`, which `pausing()` pauses under `PRESSED`, so the count is for the lane the vote
  holds.
- Analysis: `BgCtl::should_stop` now calls `checkpoint_here` first, so each chunk is counted and held while the class
  is paused. A thread with no scheduler context gets `false` and is not counted, so a red t4538c would show a chunk
  loop that left its job's thread.
- Strips and posters go through the offline render's frame and block checkpoints. A poster is one frame, one step.

## Findings

**N1 — the counter is shared by the whole test process, so t4538b and t4538c can pass when they should fail.**
`CHECKS` is a static per class that only grows. Each test takes `checkpoints(class)` before and after its job. Any
other test in the same binary that runs a Visible job (thumbnails, effect cells, reel strips) or a Background job
(posters, analysis, the index) at the same time adds to that difference. If a later edit drops the decoder's
checkpoint, t4538b can still see 30 from a neighbour's thumbnails. This is the class of found-defects 1022: a test
that reads a process-wide count. Fix, either way:
- (a) count per job: the job's `Ctx` keeps its own count, and the test reads it for its own key; or
- (b) both tests run in their own process (the `capture-guard` list).

(a) is better: it needs no new entry in a list, and it states what the test means.

**N2 — f655b8aa deleted the `## 3. What is said` header from tasks.md.** The edit to 2.3 removed the blank line, the
header and the blank line after it. Now 3.1 and 3.2 sit under section 2. Put the three lines back.

## Not findings

- `checkpoint_here` runs inside the `cache_folder::job` closure. That is fine only while the closure runs on the
  calling thread, as it does now. If the closure ever moves to another thread, the checkpoint is silently a no-op, and
  t4538b then catches it.
- After N1 and N2 the 2.3 row is closed. Stage 4 (release measurements through heavy.sh) is next.

## Re-review: 51c6f208 (on 3ef76aa4)

Verdict: **merge-ok**. N1 and N2 are closed.

- N1: each lane now keeps its own count (`Lane::checkpoints`), and the job's `Ctx` holds an `Arc` to it. The global
  count per class is gone. t4538b reads the count of its own `ThumbService`'s lane. The analysis lane is shared by
  the whole process, so t4538c reads `analysis::lane()` and also runs `own_process!`. Both halves are needed, and both
  are there.
- N2: the section 3 heading is back.
- 3ef76aa4, read in passing:
  - `KT_BG_DURING_PLAY=0` adds `PLAYING` to the reasons that pause a class. It is read once and is a measurement
    switch, not a setting, on the `KT_FULL_PAINT` precedent. It is case A of D5.
  - `Pressure::up_ms` gives the share of time the vote was up.
  - `paused_under` stops being `const`. Nothing needed it in a const context.
  - The doc of `why::pausing` ("`PLAYING` pauses nothing") is still true without the switch.
