# Review: `start-window-1262` — 0f29efac on orch `496a739d` (the start's ring committed in two halves with the head between them; found-defects 1262, the catch t4834) — 2026-12-24, 05:19

Reviewer: spec. Scope: the order of 05:17; one commit read whole (player.rs +29/−3, the catch +66, the row), the commit section traced against the old lines at
`496a739d`, t4834 whole. Nothing was built or run — the author's numbers: the stand of 2000 direct launches under the load of kt-engine whole (2000 PASS, 0 FAIL),
kt-engine whole 737 passed, 3 skipped, 365 s; guards rc 0, validate 79/79. The four document guards rc 0 in my tree.

**Verdict: merge-ok 0f29efac** (row 1262 fixed). The commit is the right half of the race: the renders stay whole (found-defects 158's substance), the COMMIT is
split with the head's checks between, and every window the split opens is either closed by a check or named. No words of weight; two small ones (W-1, W-2).

## The cure by reading

- **The halves.** `half = len / 2 / burst * burst` — rounded DOWN to a burst boundary; a pass shorter than two bursts gives `half == 0`, the first write is skipped
  and the pass keeps the old single-commit path — short passes degrade correctly. The first half writes under the generation check as before; the drain is inside
  the `Ok`, so a failed first write (no room — practically impossible, the pass was built against `slots()`, and the callback only frees) leaves the pass whole for
  the old path.
- **The head between the halves** re-reads exactly the three things a press in the window moves: the generation (D3 — the seek's answer, as in 857), the rate's
  SIGN, the loop region. Caught → `flush` + clear: the first half is dropped by the head's flush, the second never lands, and the direction's own pass renders
  next. Not caught → the `else if` re-checks the generation before the second half and keeps the flush behind it — the old code's last line kept. A pause in the
  window changes none of the three and lands the second half — right: the pause resumes from the committed ring. A rate of 0 (or NaN) either flips the signum or
  fails the equality — the flush direction is the safe one.
- **Found-defects 158.** The whole pass is RENDERED before the first half lands — the substance (the callback eats nothing of a ring still rendering) holds; the
  letter ("sees nothing of the pass, then all of it") is touched for the microseconds between the halves, and the row names the window and the size (~170 ms of
  the first half). Said, not hidden.
- **The row** — five cells, fixed, the design told (the commit, not the renders), the red line quoted with its file:line, the stand's two numbers, "found by
  reading; in the program not reproduced — the stand's gates make the window deterministic" — the honesty the house asks for.

## t4834 — the catch holds the right gate

The thread is held at `RenderHold::Commit` — BEFORE the halves (the gate stands in both the old and the new code) — the reverse is pressed while it stands, the
gate released. The reset must land within 2 s (the product's own promised bound — not a t1671 violation: the wait is for a promised consequence within its
promised time), and `forward_fill` — the frames of `QUANTUM..2*QUANTUM` matching the forward ramp — must be 0: one quantum of the former direction is allowed (it
may sit in the device), past it none. RED on the old lines with the exact message ("one fill of the former direction sounded after the press: 1024 frames of the
forward ramp from frame 0", `program_player.rs:800`), GREEN after. The `LetGo` drop releases all four gates; the `SERIAL` lock keeps the file's gates from
crossing. t4813's first scene (a seek at the commit's gate) is unaffected — the generation is checked before each half and behind the second, as before.

## Words

- **W-1.** The second half stands at the `RenderHold::Committing` gate — a test that holds THAT gate holds the ring with its first half committed for as long as
  the test likes. Production never holds it; the harness's own tests that do (this one's `LetGo`, t4813's) release it — but a future test holding `Committing`
  without a bound would stall the audio render thread behind half a ring. One sentence in the gates' doc (`hold_render_thread_for_tests`'s comment): `Committing`
  holds between the halves — bound it.
- **W-2.** The comment says the halves are "a few microseconds" apart — with `stand_held` between them the gap is two gate checks plus a mutex lock; true in
  production. The `region2 != region` comparison compares the whole `LoopRegion` value — a region "set" to the SAME value (re-set the same loop) is not caught and
  lands the second half — correct: nothing changed for the ear.

## Not verified — what a run would tell

The runner alone — the owner's next push; the window in the program (a reverse pressed inside the first 300 ms of a Play) — the stand's gates make it
deterministic there, and the author's 2000 launches are its number.
