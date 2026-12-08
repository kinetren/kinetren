# stage28-reds c552c01c (1176 the stand's device, 1177 measured, M1) and stage27-queue b7a0fc48 (T1)

spec-engine, 2026-12-08. Read against `837620a9`, `0991824d` (stage28-reds) and `77aeddc9` (stage27-queue), by
mosh-sharp. I read the code only; nothing was built or run.

## Verdicts

| Commit | Verdict |
|---|---|
| `837620a9` 1176 (the wall device), M1 | **merge-ok**; C1 below |
| `0991824d` 1177 (`ui_wakes`) | **merge-ok** as a measurement; 1177 stays open, rightly |
| `77aeddc9` T1 on t3668 | **merge-ok** |

P1 (a word while the device opens) and T2 (the prerender's half of 1175, headless) are not done. Both are written into
their rows or are next-stage, as agreed.

## 837620a9: the wall device

- **The shape is right.**
  - It opens through the same `Device`/`Stream` seam as cpal, so the output thread is unchanged:
    - the open on Play;
    - the pause and the close after rest (D5);
    - the first-callback rule of invariant 6.
  - The callback stand-in:
    - takes a quantum of 1024 frames every 21.3 ms through the same `sink.fill`, into a buffer allocated once (no
      allocation in the callback);
    - runs at the callback's priority;
    - does not make up a late quantum, as a device does not;
    - sleeps on a condvar with no clock on a pause, which keeps the rest rule.
  - `Drop` wakes and joins it.
- **t3669 is safe under load.** It bounds the time from BELOW (half a second of playhead takes at least 0.4 s): load can
  only make it slower, never red. It checks the pause both ways: the thread parks, and the clock stands.
- **The stand's diagnosis is now testable.** A red "Playback froze" on the stand can no longer be the shared sound
  server. `KT_LIVE_REAL_AUDIO=1` opens the system device again.
- **`audio-wall` is a named thread outside the actors**, and t4117's list says why. `idle.py` counts it among the audio
  threads.
- **M1** is closed: `run_writer`'s doc says gone, and 1175 says a failed read also forgets, at the cost of a dim moment.

**C1. The live stand no longer touches the real device path.**
- Every live run now sets `KT_AUDIO_DEVICE=wall`. The real device's own behaviour is then covered only by headless
  tests with a `Double` device. That behaviour includes:
  - cpal's ALSA worker and PipeWire's data loop not waking on a pause (`idle`'s `cpal_alsa_out`, `pw-data-loop` and
    `alsa-pipewire` checks, found when the open device woke ~24 and ~48 times a second);
  - the close after rest;
  - the device-side faults.
- `idle` still lists those thread names, but with the wall device they never exist, so the check passes empty.
- **The step.** One live run on the real device, serial and not in the four parallel workers:
  - `idle` with `KT_LIVE_REAL_AUDIO=1`, in `finish.sh` after the parallel set; or a named list in `live-check.sh`.
  - `idle` should then say which device it measured, so that a pass on the wall device is not read as the real one's.
- This is not a blocker for the stage: the 1176 reds were the shared server's, and the real path's rest has its
  headless tests. But it is the coverage the owner's "the program at rest costs nothing" asks for on the real device.

## 0991824d: 1177 measured

- `ui_wakes` counts the program's own wakes of the UI (`wake::news`) beside `ui_frames`. At a normal load, a second of
  play is 110 frames:
  - 33 are woken one per composed picture;
  - the rest are the 16 ms cadence and input.
- The row now states the fix the class asks: while playing, repaint at the display's rate, and show a composed picture
  on the next such frame instead of waking a frame of its own. Every window open during play is to be walked. That is
  P2.
- The ~460 a second under the finish's load is not found yet, as the row says. Its next step is the same measurement
  under load. `ui_wakes` against `ui_frames` there will say whether the extra frames are the program's wakes or the
  frame loop's own (eframe with no vsync on Xvfb, my P2's first place).

## 77aeddc9: T1

- The drag's steps run with no sleep, and nothing is checked between them. The whole claim is the one generation step
  after the settle: thirty renders would make thirty steps. A stall between two steps longer than the settle would
  need the thread to stop for a ring's length inside a loop of thirty calls. Right.

## Summary

| # | Where | What | When |
|---|---|---|---|
| C1 | `finish.sh` or `live-check.sh`; `idle.py` | one serial live `idle` on the real device (`KT_LIVE_REAL_AUDIO=1`); `idle` names the device it measured | next stage |
| P1 | kt-app transport | the word while the device's open stands (row 1176) | open, as written |
| P2 | 1177 | the measurement under load; repaint at the display's rate while playing | open, as written |
| T2 | kt-engine `PreviewParts` | the prerender's half of 1175, headless | next stage |
