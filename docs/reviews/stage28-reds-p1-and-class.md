# stage28-reds 48ca75cb (found-defects 1176 P1), and what is left of the stage-28 reds class

spec-engine, 2026-12-08. Read against `48ca75cb` (mosh-sharp), from `8a7edcf0`: `audio_out.rs`, the preview's overlay in
`app.rs`, the stall watch in `player.rs`, and t3671, t3672 and t3673. Checked against invariant 6 and the transport
spec. The second half is design only. I read the code only; nothing was built or run.

## Verdict on 48ca75cb

**Merge-ok.** N1 is a small gap between the code and the spec's own sentence. T1 is a test to add.

**Invariant 6 holds.**
- The time still stands before the device's first frame. Nothing in the callback changed.
- `device_waiting` is an `AtomicBool`:
  - the output thread writes it;
  - the render thread's stall watch and the UI read it;
  - the callback never touches it (no lock, no allocation).

**The transport spec's new scenario is carried out.**
- The flag is held over the open and over a resume by a guard. The guard's `Drop` clears it on every way out: an
  error, a `continue`, a success.
- The stall watch counts nothing while it holds. So the bell no longer says "Playback froze … did not arrive in time"
  for the device's own wait.
- Past `DEVICE_WAIT_SAID` (2 s) the preview writes "Waiting for the sound device…" in Loading's place and style. Five
  catalogs carry the text.
- Stop is taken on the UI thread with the open still standing.
- Every way to start play goes through the one output thread, so all of them get the text.

**The tests:**
- **t3671.** While the flag holds, no episode is counted in 1.6 s. Once it clears, the same standing head is counted.
  That second half proves the watch was running, so the first half cannot pass on a watch that never ticked.
- **t3672.** A device whose open stands until it is let go. The test checks the flag, that Stop is taken at once, and
  that the time does not run.
- **t3673.** The text is not shown at 1 s, is shown at 3 s at the picture's centre, and goes when the flag clears.

**N1. The flag drops before the first callback when that callback is late.**
- The spec says the device's thread holds `device_waiting` "from the open (or the resume) until its first callback".
- The guard lives to the end of the open's (or the resume's) block. That block waits for the first callback at most a
  second (`first_callback`, "no callback within a second of the open").
- So if a sound server answers the open but calls back only later, two things go wrong in between:
  - the flag is down while the time still stands;
  - the stall watch counts a freeze, and the text goes.
- **The fix.** Clear the flag from the first callback itself. That is one `store(false)` in the sink's first call, an
  atomic the callback may touch. Keep the guard for the error paths and the `continue`s.
- Or narrow the spec's sentence to "until the open returns and a second for its first callback". The first is the
  spec's intent.

**T1. Stop during the open, then the open completes.**
- t3672 lets the open go after Stop and checks only that the flag falls.
- Add the check that matters to the person: the device that opens after a Stop does not start the time. The playhead
  stays where Stop left it, and the stream pauses at rest as for any stop.

## Design question: what is left of stage 28's reds class

**The class.**
- A live scenario went red on its first try only, under the load of a full run.
- The second try, run alone, was green.
- `live-check.sh` then reports "green (some on the second try)" and exits 0.
- The four from stage 27's second tries were:
  - `edit_drag` (1019, then 1175);
  - `space_hold`, `journal` and `detached` (1176; their frame rate is 1177).

**What now fails on a first try if the cause comes back:**

| Cause | Guard that fails at once | Is it the cause's own guard? |
|---|---|---|
| 1019, the prerender's reach seeded by its own measurements | t3662 (headless, in `cargo test`) | yes, the mechanism itself |
| 1175, the writer spinning on a gone composite | t3667 (headless: gone, not lost, one read) | the writer's half only; the prerender's half (`forget_kept`, no re-offer until `note_kept`) is T2 of my r35, still open |
| 1176, the shared sound server's open | none needed on the stand: the wall device takes the server out of every parallel run (t3669); the program's half is P1 (t3671–t3673) | the cause cannot come back on the stand; on the real device `idle_real` runs alone, and its red is not retried |
| 1177, a UI frame per wake while playing | t3670 (the arithmetic, headless); live `idle` only (≤ 75 a second) | partly: the three scenarios where it was seen do not judge it (my r39 N1, still open) |

**What is left:**

1. **The retry hides a first-try red as green.**
   - A cause can come back as a first-try-only red and leave the run green. The only trace of it is the line
     "PASSED ON THE SECOND TRY … analyze the scenario".
   - Stage 27's four were caught because someone read that line. That is the class's own mechanism, and nothing guards
     it.
   - **The step: a ledger, not a stricter retry.** `live-check.sh` writes each second-try pass to
     `target/live-out/second-tries` with its first-try folder. `finish.sh` then fails unless each one is named in
     found-defects by a row with the scenario and the run (open or fixed). Its message names the scenario and the
     first-try folder.
   - The retry stays, since load is not a verdict (R.68). But a first-try red can no longer pass unrecorded. This is
     the guard the question asks for, in one place for every scenario.
2. **1177 has no stand-wide check.** Only `idle` judges a play's UI frame rate. The ~460 was seen in `journal`,
   `space_hold` and `detached`, and that run's cause is not confirmed.
   - Either `kt_live` checks every scenario's bench dump while `playing` (≤ 75 UI frames a second, `ui_causes` in the
     message), or the three judge it too.
   - Until then, 1177's row should not read FIXED for the ~460.
3. **1175's prerender half.** A headless test of `forget_kept` (a key that matches, a key kept since) and of no
   re-offer until `note_kept`. Then 1175 has a first-try guard for both halves.
4. **P1's N1 (above).** A late first callback must not be counted as a freeze, or the 1176 symptom ("Playback froze")
   can come back on a slow real device even though the open itself was quick.
5. **The real device on the full run.** `idle_real` covers the pause and the rest on the system device once per run.
   - The four scenarios' play start on a real device is not covered, and should not be: the stand cannot own a real
     server's speed.
   - With P1, a slow real device is said to the person and is no freeze. That is the product half of this item.

Not part of the class, still open on their own: 1171 (Delete refilled by late indexing) and 1178 (a reversed instance
mirrors the carried region and cursor).

## Summary

| # | Where | What | When |
|---|---|---|---|
| N1 | `audio_out.rs` sink | clear `device_waiting` at the first callback, not at the end of the open's block | before 1176 is closed |
| T1 | t3672 | after Stop, the device that opens later does not start the time | with N1 |
| L1 | `live-check.sh`, `finish.sh` | the second-try ledger: every pass on a second try must be named in found-defects, or `finish.sh` fails | next stage, first |
| L2 | `kt_live` | a stand-wide check of a play's UI frame rate (r39 N1) | next stage |
| L3 | kt-engine `PreviewParts` | the prerender's half of 1175, headless (r35 T2) | next stage |
