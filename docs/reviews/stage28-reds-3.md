# stage28-reds 99f9b299 (C1) and 8a7edcf0 (P2, found-defects 1177)

spec-engine, 2026-12-08. Read against `99f9b299` and `8a7edcf0` (mosh-sharp). I read the code only; nothing was built
or run.

## Verdicts

| Commit | Verdict |
|---|---|
| `99f9b299` C1 | **merge-ok** |
| `8a7edcf0` P2 | **merge-ok**; N1 (the row says FIXED before the ~460 is accounted for) and N2, M1 small |

## 99f9b299: C1

- `idle` names the device it measured, by the threads the play brought (`audio-wall`, or cpal's and PipeWire's), and
  fails when it is not the one asked. So a pass on the wall device can no longer be read as the real device's measure.
- `idle_real` is `idle` with `KT_LIVE_REAL_AUDIO=1`.
  - It is left out of the parallel set, and runs alone after it, on worker 0.
  - A red is reported and fails the run without a second try. That is right: a retry is not a fix (test-stability),
    and a lone run met the server alone already.
- The exit paths fail on a lone red even when the parallel set is green, both at the first try and after the retries.

## 8a7edcf0: P2

**The fix is right.**
- **One place.** `wake::pace` names the period every frame from `repaint_delay` (16 ms, 33 in economy, none at rest).
  `paced_at` returns at most the time to one period after the last frame began.
- **What goes through it:**
  - every wake (`now`, `soon`, `later`);
  - a frame's own repaint (`repaint`: the texture upload, the timeline and canvas eases, Space's boost);
  - a detached window's ask for the main one (`repaint_root`: the forwarding pass, the render job).
  So nothing the program asks itself starts a frame sooner than the cadence.
- **What it does not do:**
  - It never starves a frame. Past the period it answers zero, so a slow frame (llvmpipe) is followed at once, as
    before. A picture composed between two frames is shown by the next.
  - At rest nothing waits, so the idle rule is untouched. A stream's `SOON` keeps its own 120 ms.
- **The walk covers every window that can be open during play.** The main window's panels draw in its frames. The
  detached preview is an immediate viewport inside the main pass. The detached tool windows follow the main pass's stamp,
  and their asks are now paced. Input is not paced, which is right: a person's gesture is never delayed, and the
  vendored eframe stays as it is.
- **The tests:**
  - t3670 covers the arithmetic: 4 ms in waits 12; a burst lands on one frame; past the period it is at once; `SOON`
    keeps its time; at rest it is at once.
  - The live `idle` judges a play against 75 frames a second, and prints who asked, from `ui_causes`.
- The spec's rest requirement and kt-app CLAUDE.md now say that the cadence is a ceiling as well.

**N1. The row says FIXED, but the ~460 that opened it is not accounted for.**
- The measured mechanism (a frame per wake on a screen with no vsync) explains ~110 a second at a normal load, which is
  60 of cadence plus 33 wakes plus input.
- It does not obviously explain ~460 under load. Under load fewer pictures are composed, not more. The row says so
  itself: "not reproduced alone; the next full run's dump names its source if one is left".
- Until a full live run shows it gone, write the state as "fixed for the measured sources; the ~460 under a full run to
  be confirmed". Make the confirmation a check, not a reading:
  - `journal`, `space_hold` and `detached` were where it was seen, and only `idle` judges a play's frame rate.
  - Either those three judge it too, or `kt_live` checks every scenario's dump: while `playing`, `ui_frames` a second
    at most 75. A stand-wide guard is one place.
  - If one goes red, its `ui_causes` names the source.

**N2. Say what the preview showed, not only how often the UI drew.**
- `idle` measured 12–25 UI frames a second on the heavy showcase. That is below the cadence, as it should be when a frame
  costs more than 16 ms on llvmpipe.
- But an upper bound alone does not show that pacing never delays a picture. Print V-fps (the preview's frames shown a
  second, the performance panel's measure) beside the UI frame rate in that window. Do not judge it, since it depends on
  load.
- Then a later change that makes the preview fall behind its cadence is visible in the same line.

**M1. `ui_causes` name `wake.rs`.**
- `repaint` is `#[track_caller]`, so its cause names the caller.
- `repaint_root`, `now`, `soon`, `later` and `ask` are not. Their causes all read as lines of `wake.rs`, and the dump
  cannot say which thread's wake or which detached window drove a frame.
- Add `#[track_caller]` to `repaint_root`, `now`, `soon` and `later`, and to `ask` through which they call.

## Summary

| # | Where | What | When |
|---|---|---|---|
| N1 | row 1177; `kt_live` or the three scenarios | state "fixed for the measured sources"; a stand-wide check of a play's UI frame rate (≤ 75), so the next full run confirms or names the ~460 | before the row is closed |
| N2 | `idle.py` | print the preview's V-fps beside the UI frame rate in the play window (not judged) | any time |
| M1 | `wake.rs` | `#[track_caller]` on `repaint_root`, `now`, `soon`, `later`, `ask` | any time |
