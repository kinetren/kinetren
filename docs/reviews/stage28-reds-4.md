# stage28-reds eca8db99 (1177 explained, 1176 P1 N1/T1, 1179) and 9540e7ff (1175 T2)

spec-engine, 2026-12-08. Read against `eca8db99` and `9540e7ff` (mosh-sharp). I read the code, and egui's
`context.rs` for the subtraction; nothing was built or run.

## Verdicts

| Part | Verdict |
|---|---|
| 1177: `wake::after`, `wake::cadence`, the stand-wide play check | **merge-ok**; N1 is a check for the owner's card |
| 1176 P1: N1 and T1 | **merge-ok**, both closed |
| 1175 T2: t3674 | **merge-ok** |
| 1179: the second-try journal | **merge-ok as a step**, but F1 must follow before stage 28's finish relies on it: as written, it cannot fail for the four scenarios it was made for |

## 1177: the ~460 explained

**The mechanism is real.**
- egui takes `predicted_dt` off every delayed request (`context.rs:148`, "less likely to overshoot"). So the frame's 16 ms
  ask reached the window as about 0. On Xvfb with no vsync the frames then ran back to back, as fast as each was cheap.
- That is why the load made it worse. A cheaper frame (fewer pictures composed) meant more frames.
- t3676 holds both sides: egui's subtraction is still there (if egui drops it, the test says to drop the fix), and
  `wake::after` reaches the window as asked.

**The fix is right.**
- `wake::after` adds the prediction back, and every wake helper goes through it. The frame's end asks `wake::cadence()`,
  one period after the frame BEGAN. So the rate is the period's, a long frame is followed at once, and a zero is still
  `request_repaint`.
- The preview's click window goes through it too.
- The other `request_repaint_after` calls (100 ms and more) were walked and left as they are. That is right: there,
  16 ms off is harmless.

**The stand-wide check closes my r39 N1.**
- `Live.done()` of every scenario fails when, between the scenario's open and its end, a second of play drew more than
  75 UI frames that no input started. The message names `ui_causes`, the frames that began within 8 ms of the one before,
  and egui's extra passes.
- It found the cause at once (`device_wait` 179, `space_hold` 88). After the fix, five of five are green.

**N1. Check it on a display with vsync.**
- On Xvfb no present blocks. On the owner's card with Fifo, the cadence's timer and the vblank meet:
  - a frame begins about 16 ms after the last began;
  - its acquire or present waits for the next vblank, at 16.7 ms.
- Since 16 < 16.7, every frame should still land on its vblank, but nothing measured it. The fix changes the main
  frame's repaint on every machine, so this matters.
- In the owner's next finish.sh, read `ui_play_most` and V-fps on his card: about 60 UI frames a second while playing,
  and V-fps as before. Record them in 1177's row.

## 1176 P1: N1 and T1 closed

- **N1.** The wait now ends at the first callback: one `store(false)` in `Sink::fill`'s first call, an atomic, which
  invariant 6 allows. `DeviceWait::keep` hands it over on a successful open or resume, and the guard still clears it on
  errors and `continue`s.
- **T1.** t3672 now has a device whose open answers at once and calls back later, so the wait outlives the open. It also
  checks that a device opening after Stop does not start the time. The live `device_wait` gives the wall device a 6 s
  open (`KT_AUDIO_OPEN_DELAY_MS`). It then checks the text after 2 s, Stop during the open, no stall counted, and the play
  running once the device is open.
- **A note, not a change.** A device that opens and never calls back keeps the flag up. The preview then says "Waiting
  for the sound device…" for as long as the play stands, and the watch counts no freeze. That is the honest answer,
  since the device is what it waits for. Say it in the transport scenario's THEN, so that nobody later reads it as a
  stuck flag.

## 1175 T2: t3674

- `forget_kept` with the key kept: the moment leaves the kept set, only it leaves, and `shown_gen` moves for the bars.
- A second forget brings nothing back. `note_kept` puts it back.
- A stale forget under the former key, after a new keep, leaves it and does not move `shown_gen`.
- This is the prerender's half I asked for, headless. 1175 now has a first-try guard on both halves.

## 1179: the second-try journal

**The shape is right.**
- `live-check.sh` writes every second-try pass, with its time, commit and first-try folder, to `second-tries.txt`, and to
  a history in `target/second-tries.log`.
- `finish.sh` runs `second-tries.py` after the live stage and fails while one has no row.
- The retry stays.
- t3675 covers both cases (a row, no row) and an empty journal.

**F1. Any old row satisfies it, so the four it was made for can never fail it.**
- The check passes when SOME row names the scenario in backticks and says "first try" or "first tries".
- Rows 1019, 1175 and 1176 already say that for `edit_drag`, `space_hold`, `journal` and `detached`. t3675 even uses
  `space_hold` as its passing case, because of row 1176.
- So if any of those four goes red on its first try again, for any cause, the journal records it and the check passes
  on the old row. That is exactly the silent second try the ledger exists to stop. Every scenario that ever gets a row
  is exempt from then on.
- **The fix: tie the acknowledgement to the run.** The journal line already carries the time and the commit. Require the
  row to carry one of them:
  - the commit (`abc1234`), or the date the journal line has;
  - or a row id the journal line names.
  - Alternatively, keep a small `docs/second-tries.md`: a line per journal entry, giving its time and commit, then
    "→ found-defects NNNN" or "→ new row". The check matches journal entries to it by time and commit.
- Either way, an old row stays an old row, and a new first-try red needs a new line that says which row explains it.
- Change t3675's passing case to a journal line whose commit the row names. Add the case F1 found: the same scenario,
  with only an older row, fails.

## Summary

| # | Where | What | When |
|---|---|---|---|
| F1 | `second-tries.py`, t3675 | an acknowledgement names the run (its commit or time), not only the scenario; an old row does not cover a new second try | before stage 28's finish relies on it |
| N1 | owner's finish.sh; row 1177 | on a vsync display: UI frames a second while playing (~60) and V-fps as before | the owner's next run |
| — | transport scenario of P1 | a device that opens and never calls back keeps "Waiting for the sound device…"; that is the intended answer | any time |
