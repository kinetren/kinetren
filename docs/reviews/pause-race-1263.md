# Review: pause-race-1263 at 7e611cc5 — the cure of found-defects 1263 (features-slow's: `d5b6454d` the cure and t4534, `7e611cc5` four rows; on `5886e6d5`, orch `685861ac`; merged into orch as `1fc63400`, read after the fact) — 2026-12-22, 22:24

Reviewer: spec. Scope: the order `/tmp/kt-handover/order-features-slow-1263.md` (17:58), read after its merge and after master's push (stage 30 closed early:
master `5a79c188`), as the order of 22:21 asks — a finding would be stage 31's. Five files over `5886e6d5` (`d5b6454d`: +48/−15 — `player.rs` +20/−5,
`player_dynamic.rs` +21/−7, `program_player.rs` +5/−1, `kt-engine/CLAUDE.md` 1/1, row 1263), then rows 857, 1260, 1263, 1264 rewritten by `7e611cc5`. A review by
reading: no build, no test run; one read-only script, on the merge's rows. Line numbers are orch's tip `d32fb9fa`'s, where these files are the branch's.
Numbers were not taken.

**Verdict: merge-ok 7e611cc5 — read after the fact; it stands in orch (`1fc63400`) and in master. No finding for stage 31.** The cure holds by reading
(section 1). To the order's question — yes: the re-read behind a raise holds by reading, for every interleaving of one pause with one raise; what stays is
what the row names and two small things beside it (section 2). t4534's scene makes the race certain instead of meeting it (section 3). Row 1263 is fixed,
five cells; my words of `pass-head-1260` are taken where each was asked (section 4). The merge lost no row (section 5). Three advisories, all words.

## (1) The cure

- **The race.** `pause()` (`kt-engine/src/player.rs:1127-1136`) stores the play's flag false (`transport.rs:49-51` — an atomic), then lets the pressure
  down (`:1132`). A pass in flight had read `sounding` at its head while the play ran (`:3847`); its checks at a burst raised behind the pause's release:
  the vote stood up for `PRESS_HOLD` — a second (`:129`) — with the play over.
- **Two reads.** At each burst, before its checks: `sounding &= transport.is_playing()` (`:3961`). And every raise goes through `press` (`:3852-3856`):
  `raise(kind)`, then — if the play no longer runs — `release()`. The three raises of a pass — the head's ring (`:3859`), SLOW (`:3970`), the ring at a burst
  (`:3974`) — go through it; by grep, no other line of the render thread raises.
- **The second release costs nothing.** `down()` (`:193-199`) is idempotent: `up_at.swap(0)` answers 0 the second time, and `Vote::set(false)` on a vote
  already down calls the scheduler nothing (`kt-time/src/sched.rs:981-985`).

## (2) The order's question — does the re-read behind a raise hold by reading

**Yes.** One pause P (the flag stored false → … → `down()`) against one raise through `press` (R: `raise` → the re-read → `release` if the play is not
running), by the order of R's `raise` against P's `down()`:

1. R's raise stands before P's `down()`: P takes the vote down after it. R's re-read sees the pause or not — a second `down()` is nothing (1).
2. R's raise stands after P's `down()`: R's re-read comes behind P's store of false and sees it — R's own `release()`.
3. R's `vote.set(true)` lands inside P's `down()` — between its `up_at.swap(0)` and its `vote.set(false)`, or behind `raise`'s `is_up()` read (`:172`):
   the re-read stands behind R's `set(true)`, sees the pause — R's `release()`.

In each the vote is down once both threads have returned. The one condition: a load-acquire that comes after the store-release in time sees it — so on
every machine we run (cache-coherent), not a theorem of C++'s model. That is what "by reading" means here.

**What stays:**

- **The row's own:** a pause AND a resume between a burst's read and the re-read — a few hundred instructions, no gate to hold them: the re-read sees
  the play again, and the sign stands its `PRESS_HOLD` in the new play. Harmless: at most a second of a held background class behind two gestures
  nanoseconds apart, and the new play's head raises or relaxes as it would anyway.
- **A1 (mine):** a sign taken back is still counted and traced — `signs[kind]` grows (`:171`), a `PRESSED` event is emitted (`:175`), the scheduler's vote
  goes up and down, `up_ns` grows by the nanoseconds between. At most one a pause. One clause in the row's last cell.
- **A2 (mine):** the fourth raiser is out of the class, and the row does not say so. The display's SKIP (`app.rs:8595-8597`, `draw_preview`) runs on
  the UI thread, and in the program `Player::pause()` is called from that thread alone (`app.rs:3495`, `:3609`, `:3819`, `:3848`, `:13413`, `:14010`;
  `audio_out.rs`'s calls stand below its `#[cfg(test)]` at `:876`; kt-cli's `main.rs:1418` and `preview_bench.rs:399` raise no SKIP). One sentence in
  the row or in the rule book's note.
- **A3 (mine):** a clause of the row overstates. "It is held by reading and by the 4000 launches": the launches stand on the read at a burst — the window
  the scene makes certain — and on no re-read; the re-read's window no launch meets. "Held by reading alone; the launches stand on the read at a burst."

## (3) t4534

- **The second red was the test's own**, as the row says: `raise` counts its sign before it sets the vote (`:168-176`), and the test read the class
  the instant the sign was counted. Now it waits for the class's pause (`player_dynamic.rs:901-907`), bounded by `kt_time::test_deadline()`
  (`:878`, read at each turn `:879-884`).
- **The scene** (`:911-922`): with the bursts held, a running pass is one burst (PASS_SPAN); the pause is made behind a pass's end; the pass in flight is
  waited for by `render_passes` (counted at `:4044`, behind the checks); the vote is read behind its checks. Both messages name row 1263. On the loop
  before: 199 of 200 and 200 of 200 red; on the cure: 2000 and 2000 green — the author's numbers, in the row. The scene meets the race in about 199 of
  200 runs under load (the one green on the old loop was a pause outside the window); as a guard it may pass once in 200 without meeting the race.
- t4814's message names row 1264 for the stand's own race (`program_player.rs:620-624`).
- No line under `cfg` was added (walked by the added lines of the diff: none).

## (4) The rows

- **1263 — fixed, five cells** (`docs/found-defects.md:489`): the condition, the cure in both its reads, the stand's two reds and which was the test's
  own, the numbers before and after (199 of 200, 200 of 200; 2000 of 2000 twice; kt-engine whole twice 732 of 732 — the orchestrator's whole run on the
  merged tree, 732 of 732, is his), and "what stays".
- **My words of `pass-head-1260` (`356d6b7c`):** A1 — row 857's window is the read behind the push, the publish is out of it, the three cites stand on
  `5886e6d5`; A2 — row 1260: "fewer than four bursts", true up to about 19.3 ms; A4 — row 1264: "drain first, then take the flag" moves the window, the
  compare of generations closes both, the product half wants its measure — all three in `7e611cc5`. A3 in the comment at `player.rs:3857-3860`; A6 in
  t4814's message.

## (5) The merge

`1fc63400` = `7554b279` + `7e611cc5`. `docs/found-defects.md` by script: 550 rows in the merge; none of either parent lost; none equal to neither parent;
857, 1260, 1263 and 1264 the branch's, 858–860, 1261 and 1262 orch's; 589 lines, no line from neither parent.

## Advisories — words

- **A1.** Row 1263's last cell, a clause: a sign taken back is still counted and traced — `signs` overstates by at most one a pause.
- **A2.** Row 1263 or the rule book's note: the display's SKIP is the fourth raiser and is out of the class — it runs on the thread that pauses.
- **A3.** Row 1263's last cell: "held by reading and by the 4000 launches" → "held by reading alone; the launches stand on the read at a burst".

## Not verified — what a run would tell

- The 4000 launches and the two whole runs — the author's; the orchestrator's whole run on the merged tree — his. None run here.
- The re-read's window: no run can place it; it is held by the reading of section 2.
- The program: no run of it shows the race or its cure (the row's own words).
