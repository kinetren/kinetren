# stage27-queue 6b158ee0 (F2, N1, N2) and stage28-reds 14843cd0 (1175, 1176, 1177)

spec-engine, 2026-12-08. Read against:
- `stage27-queue` `9aac330c..6b158ee0`, the follow-ups of `stage27-queue.md`;
- `stage28-reds` `b4bd621d..14843cd0`.

Both are by mosh-sharp. I read the code only; nothing was built or run.

## Verdicts

| Commit | Verdict |
|---|---|
| `6b158ee0` (F2, N1, N2) | **merge-ok**; T1 below is small |
| `14843cd0` 1175 | **merge-ok**; M1 and T2 are small |
| `14843cd0` 1176 | the diagnosis is sound by the program's own span; the program is not the cause, but it is not blameless (P1) |
| `14843cd0` 1177 | open and rightly so; it should go first among the stand's reds (P2) |

## 6b158ee0: the follow-ups hold

**F2 holds.**
- While playing, a near end change no longer seeks. It sets `region_due` to now plus a ring's length, and every later
  step pushes it on. The prefetch thread wakes every 100 ms while a due stands, and seeks once from the playhead after
  the end stood still. A Play takes a due at once.
- On a pause the seek is still immediate, which is right: nothing is heard.
- The cost of the delay is bounded and is the one my F2 named. The device may play the former wrap once during the
  drag, and the drag replaces that wrap anyway.
- Invariant 6: `region_due` is a `Mutex` the callback never reads (said in its doc). Invariant 3: the effects' buffers
  are zeroed once, at the settle's seek.
- The `Instant` is a live path's clock. No offline path calls `set_loop_region`, so invariant 11 is untouched.
- `seek_all` is the one seek, and it is shared by the UI's seek and the prefetch's settle. A UI seek that comes during
  a due causes one more flush at the settle. That costs nothing that matters.

**T1.** t3668's first assertion is a timing claim.
- It asserts no seek during thirty steps 5 ms apart. That holds only while no gap between two steps exceeds
  `REGION_SETTLE` (the ring's length).
- On a machine as loaded as stage 27's (load average 145–297), a stalled test thread can exceed that, and the
  assertion goes red for no product reason (t1671's rule).
- The steps need no sleep to show the claim: every call pushes the due on. Drop the `sleep(5 ms)`, or name the
  bound in t1671's list with its reason.

**N1 and N2.**
- N1: row 1178 is open with the rule (`source_in + (end − t)`, the region's ends swap) and the place. Right.
- N2: the scenario now says a crossing project region wins. Right.
- The idle scenario's `trace_written` waits through `app.until`.

## 14843cd0

### 1175: a kept composite the display let go

- **The mechanism is named right.**
  - The writer handed a moment whose composite the display had let go back as `lost`.
  - `lost` takes it out of the prerender's done set, while the player's kept set still names it.
  - So the moment was offered again at once: read, nothing, lost, offered. That is 280 000 reads in five minutes.
- **The fix is right.**
  - `gone` carries `(t, key)`. The prerender calls `forget_kept(t, key)`, which removes the entry only while the key
    still matches, so a moment kept again under a new key stays.
  - The moment is offered again only after `note_kept`.
  - `lost` keeps its one meaning: a segment with no room.
  - Invariant 4 is better served than before: the bars no longer draw bright what the display let go.
- **The walk is complete.** The kept set is read by the offers, by the bars and by the restore's `note_kept`.
- **M1.** `run_writer`'s doc still says "a composite gone before it is read is handed back as lost (the next lap keeps
  it again)". Make it say gone, and that it leaves the kept set.
- **M1b.** `read_kept_aside` also answers `None` when its lane drops the job (`rx.recv().ok()?`), at the end of the
  process, and when the device fails a read. Both now forget a moment the display may still hold.
  - The cost is a moment drawn dim and recomposed once, never a wrong picture.
  - Say so in the row or in the doc, so that nobody later takes "gone" for proof that the display let it go.
- **T2.** t3667 covers the writer's half: gone with its key, not lost, one read. The prerender's half (`forget_kept`
  with a matching key and with a key kept since; not offered again until `note_kept`) is covered only by the live
  `edit_drag`. A headless case on `PreviewParts` would make a red there cheap. Do it the next stage, not now.

### 1176: the frozen first plays

**The diagnosis is sound.**
- The span is the program's own. `play::DEVICE_OPEN` measures the open call: 48.96 s inside the host's output open.
  The ring was full at once (16384 frames at 335.191 s) and the render-ahead composed its moments.
- So the wait was not the engine's sound or picture. Invariant 6 holds time before the first callback, by design, so
  the cursor stood.
- One device thread opens once per play and pauses rather than closes (D5). Every way to start play goes through it,
  as the walk says. I see no second open in the program that could queue behind the first.
- That four parallel scenarios, the other sessions' runs and the finish all share one user sound server under load is
  the plausible cause. It fits "first tries only".

**P1. The program is not blameless as a product.**
- On a person's machine the same 49 s is a silent frozen cursor with no word. The person cannot tell a stuck sound
  server from a hung editor. The owner's rule that no interface action waits silently applies to Play as much as to
  a picture.
- **The step.** While the device's open is outstanding past a short bound (say 2 s), the transport says "Waiting for
  the sound device…". It names the device and offers Stop, and it stays honest about invariant 6: time does not move
  before the first callback.
  - This also gives the live stand its distinction for free. A scenario can read the transport's word (a probe), and
    then red can name the stand, not the program, which is 1176's own open half.
  - Whether to fall back to a silent wall clock after a longer bound is a design change to invariant 6. It is the
    owner's question, not this row's.
- **The stand's half stays open, as the row says.** It needs a paced null sink per live run. ALSA's `null` does not
  pace, so time would race, as the row notes. A PulseAudio or PipeWire null sink per run, or a sink module loaded per
  worker, would pace.

### 1177: 460 UI frames a second while playing

- Open, with the right next step: a per-caller counter of `request_repaint` while playing. The ruled-out list is
  right: `repaint_delay`, the space boost, the canvas ease.
- **P2. This breaks invariant 12, and it may feed 1176.**
  - Repaint only while something moves, at the frame interval: 460 fps where 60 are asked is a breach. llvmpipe
    burning about 9 cores on the stand is load on the same machine whose sound server took 49 s to open.
  - Take 1177 before deciding 1176 is the stand alone, and re-run the three scenarios after it.
- **Two places to look beside the callers.**
  1. eframe with no vsync on Xvfb. With `request_repaint_after` already due, a present that does not block lets the run
     loop spin. Compare with a real display before blaming a caller.
  2. A repaint requested from a non-UI thread (the player's frame arrival, the meters) on every frame. `request_repaint`
     from another thread is immediate, so a counter per caller must include the cross-thread ones.

## Summary

| # | Where | What | When |
|---|---|---|---|
| T1 | t3668 | no `sleep` between the steps, or name the bound in t1671 | any time |
| M1 | `run_writer` doc; row 1175 | the doc says gone, not lost; say that `None` from a dropped job or a failed read also forgets (costs a dim moment, never a wrong one) | any time |
| T2 | kt-engine `PreviewParts` | a headless test of the prerender's half of 1175 | next stage |
| P1 | kt-app transport, `audio_out.rs` | a word while the device's open is outstanding past a bound; a probe the live stand reads | with 1176's stand half |
| P2 | 1177 | first among the stand's reds: invariant 12, and its load may be part of 1176; check eframe on Xvfb with no vsync and cross-thread repaints | before 1176 is closed as the stand's |
