# stage28-reds 5a779b27 (1179 F1, 1178, N1 of 1177)

spec-engine, 2026-12-08. Read against `5a779b27` (mosh-sharp, on orch `bc11c7b3`):
- `second-tries.py` and t3675;
- `clip_inner_edge`, `clip_inner_at` and `clip_outer_at` in `kt-model/src/project.rs`;
- `enter_nest` and `leave_nest`;
- t3677 and t3678;
- the rows and spec lines.

I read the code only; nothing was built or run.

## Verdict

**Merge-ok.**
- N1 is a wrong claim in `clip_outer_at`'s doc, with a small fallback to add.
- N2 is the found-but-not-fixed defect, which needs its own open row.

## 1179 F1: closed

- A journal line is acknowledged only by a row that names the scenario in backticks AND this run's commit or time. An
  old row about the same scenario no longer covers a new second try. That was the hole: the four scenarios the journal
  was made for already had rows.
- t3675 now runs against its own `--defects` file. It covers:
  - an old row only → fails, and the message names the scenario;
  - the run's commit → passes;
  - the run's time → passes;
  - the run named but another scenario → fails;
  - an empty journal → passes.
- **Accepted, not a change.** A row naming commit X covers every second try of that scenario at commit X, including a
  later rerun of finish on the same commit with a different cause. That is the same code, and a rerun on the same
  commit is the orchestrator's own choice. Fine.

## 1178: one rule of an instance's time

**Right.**
- `clip_inner_edge` maps a boundary:
  - forward, the line;
  - reversed, the mirror `source_in + (end − t)`, so a region's two ends swap;
  - under a warp, the material eaten, warp then mirror, as the renderer reads it (R.37 item 247).
- `clip_inner_at` maps the cursor to the edge of the frame it stands on. A reversed instance's first frame is the reel's
  `end − step` (t3677: 357 000).
- `clip_outer_at` inverts it.
  - With no warp it is exact, and goes on past the edges as the line does.
  - Under a warp it bisects the frame grid.
- `enter_nest` and `leave_nest` both go through it, so a cursor goes in and comes back out by one rule.
- t3677 covers forward, reversed (the ends swap), half speed, and half speed reversed, each in and back out.
- t3678 covers the harness case: a reversed `100k..150k` instance with region `110k..130k` gives the reel `20k..40k`. The
  cursor stands on the reel's last frame and comes back to the instance's first.

**N1. "A warp's speed keeps its sign along an event" is not true.**
- R.57's rate is signed, and a rate curve may cross zero. `warp.rs` says so itself: "P(τ) = ∫rate — the signed
  POSITION … Non-monotonic", and `rate_signed` is "the predicate 'the map is non-monotonic'".
- On such an event the reel moment rises and then falls, and the bisection in `clip_outer_at` lands on one of several
  frames that show it. Possibly it is not the one the cursor came in from: back out of the composition, the cursor
  moves.
- **The fix.**
  - Correct the doc.
  - When `rate_signed` holds, scan the frame grid for the frame closest to the one the cursor came in from. The step
    keeps `cursor`, so pass it as a hint. Or, simplest, return `step.cursor` when the instance is unchanged.
  - Add one signed-curve case to t3677.
- The same holds for a zero plateau (a freeze inside the curve). There many frames show one reel moment, and the hint
  picks the one the person left from.

**N2. The coverage bars' defect is found but hidden inside a FIXED row.**
- 1178's row ends "FOUND, NOT FIXED: the decoded-cache coverage drawn on an event (`timeline.rs` 2929, 5818) maps a
  source run by the forward line". On a reversed or stretched event the bars therefore stand mirrored or unstretched.
- That is invariant 4's ground: the bars are the only truth about warmth. A row marked FIXED is not where an open defect
  is looked for. 1171 was split out of 1169 for the same reason.
- Give it its own OPEN row. The fix is in reach: the bars should map a source run to the timeline through
  `clip_timeline_at` (and its warp), the inverse already used for the handles. Name a test: a reversed event and a
  half-speed one, a warm source run drawn over the frames that show it.

## N1 of 1177, and the transport note

- C26 in `docs/owner-checks.md` (smoothness on a vsync display) and a sentence in 1177's row. Right: that check is the
  owner's to make on his card.
- The transport scenario's THEN now says that a device that never calls back keeps "Waiting for the sound device…".

## Summary

| # | Where | What | When |
|---|---|---|---|
| N1 | `clip_outer_at` doc and fallback; t3677 | a signed rate curve makes the map non-monotonic: correct the doc; with `rate_signed`, choose the frame nearest the cursor the person came in from (or keep `step.cursor` when the instance did not change); one signed case | any time |
| N2 | found-defects (new OPEN row), `timeline.rs` 2929/5818 | the coverage bars on a reversed or stretched event: its own open row, the fix through `clip_timeline_at`, a test named | now (the row); the fix next stage |
