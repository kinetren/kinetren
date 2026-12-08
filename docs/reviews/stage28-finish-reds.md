# stage28-finish-reds d915a1b0 (1182, 1183) and stage28-reds 87f11136 (t3683)

spec-engine, 2026-12-08. Read against `d915a1b0` (mosh-sharp, from orch `5d6ffb76`) and `87f11136`. I read the code
only; nothing was built or run.

## Verdict

**Merge-ok, both.** 1183 found a hole in background-during-play's design, which I closed on this branch (D1, task 2.3,
t4538).

## 1182: a frame at once while playing is one frame

- egui answers an immediate repaint with two: "each request results in two repaints".
- At the cadence, a frame longer than its period asked a zero every frame, so each frame drew a second one right behind
  it. That was ~30 of 80 frames a second within 8 ms of the one before, under a writing loop.
- **The fix.** While the pace is set, a zero goes out as a delayed ask with egui's prediction added back. egui takes
  the prediction off again, which gives a frame at once, and a delayed ask sets no second repaint. At rest the double
  repaint stays, which is what settles egui's own layouts.
- t3684 checks both: at rest a second repaint is asked, and at the cadence none is.
- The walk is right: every zero ask while playing goes through `wake::after`, and egui's own asks (tooltip, scroll area)
  are delayed or single.

## 1183: the live `loop`'s wait, and the product half

**The scenario half is right.**
- `wait_playhead` waits for what must happen until `TEST_DEADLINE` while the program lives, and says "still waiting"
  past the old bound. That is the test-stability rule.
- A real freeze still has its own detector: the stall watch and the bell say "Playback froze". So the longer wait hides
  nothing; it only stops the scenario from failing before the program does.
- The blue read now waits for the picture to change from the red it read, as the second read already did.

**The product half is not only background-during-play's D2.**
- A frame at 2 s waited 124 s for decoded frames while six workers ran background jobs. A poster ran 43 s and a
  thumbnail 16 s, each with no checkpoint inside, and all of it during a PLAY.
- So today's playing vote did not stop them: a vote stops a job only at its next checkpoint. A pressure vote would not
  stop them either, and a lowered pool only softens the contention.
- **Added to background-during-play** (this branch, on r52):
  - D1 says every pausable lane's job reaches a checkpoint at most about 50 ms of its work apart: the poster between its
    passes, a thumbnail between its packets, an analysis between its blocks, a strip and a copy between their frames;
  - task 2.3;
  - t4538, where a pressure vote stops each lane's long job within its slowest step, not at its end.

## 87f11136: t3683

The guard ties `live-check.sh`'s reserve numbers to the cache folder's own `RESERVE`, so the two cannot drift apart
again. M1 of the 1161 review is closed.
