# Review: pass-head-1260 at 5886e6d5d3291847f3094af7296507e1be143cbc — the review's A2, A1–A5 and B1–B3 taken, and the cure of found-defects 1260: a running pass ends by its time too (features-slow's, branch `pass-head-1260`: `a188ff9c`, `abd2ab23`, orch `685861ac` merged in as `846f10a7`, the rows' numbers as `5886e6d5`) — 2026-12-22, 17:30

Reviewer: spec. Scope: the order `/tmp/kt-handover/order-features-slow-1260.md` (order C) against my two readings of the 857 fix
(`docs/reviews/seek-in-pass-857.md`: A1–A5, the re-check's B1–B3). Five files over orch `685861ac`: `src/libs/kt-engine/src/player.rs`
(+95/−27), `tests/program_player.rs` (+281/−4), `tests/player_dynamic.rs` (+51), `kt-engine/CLAUDE.md` (one line),
`docs/found-defects.md` (+6/−3). The branch stands on orch's tip, so the merged tree is its own (tree `9a49409c`). A review by reading: no
build, no test run; what ran were read-only scripts. Line numbers are the tip's. Numbers were not taken.

**Verdict: merge-ok 5886e6d5d3291847f3094af7296507e1be143cbc.** No finding. Item 1 takes A2 as it was asked — the three pieces t4813 could
not reach have their gates and a scene each (t4814), and the seeker's split has a door of its own — and A1, A3, A4, A5 and B3 in the rows
and the crate's note. Item 2's cure holds the fix of 857 whole (the three reads of the generation stand, each cut stores the flush where
it is seen, the span's check stands behind that store), does not starve the ring on a level play (counted in 2.2: the sleep's absence
behind a cut pass is what keeps 17–21 ms a burst whole), and reproduces B1's numbers before the cure (12 at 19 ms against my ~13, 1 at
21 ms, 123 with no hold against my 125) and names honestly what it could not reach after it (59 at 19 ms, not 125: a slow render's
head runs once a burst at best). Rows 1260 and 1262–1264 have five cells each and were free. The trial merge is clean; on the branch's
tree validate 76 of 76 and six guards rc 0. Five advisories, all words; three open rows are the orchestrator's verdict (section 5).

## (1) Item 1 (`a188ff9c`) — by the letters

- **A2 — what t4813 cannot reach: now reached.** Two more gates, `RenderHold::{Pushing, Committing}` (`player.rs:2900-2908`): `Pushing`
  stands the fill loop BEHIND the seek's check of a running pass's burst, the burst rendered and not pushed (`:3982`); `Committing`
  stands it behind the commit's check, the start's pass rendered and not written (`:4006`). A seek landing there goes out behind the
  consumer's drain, and only the check behind the push (`:3986`) or the write (`:4010`) asks for the reset that drops it — the third
  gate I asked for. The second store of `seek_all` has its door: `hold_a_seek_for_tests` stands every seek between its two stores
  (`:2792-2798`), where a push still reads the old generation. t4814 (`program_player.rs:518`) lands a seek in each of the three
  places: scene 1 behind a push, scene 2 behind a commit's write, scene 3 between the seeker's stores. The commit's message says what
  the author ran on the built tree: each piece removed alone reddens its own scene (the check behind a push → 1, behind a commit → 2,
  the second store → 3, the store at the cut → 1 and 2), and t4813 stays green in every variant — as I read it would. The gates are
  reached by `tests/program_player.rs` alone (every caller of the four doors, by `git grep` over `src/`); t4813's `LetGo` now releases
  all four (`:397-403`), t4814's and t4815's too, and the stage thread of scene 3 has one of its own (`:587`).
- **A1 — the window that stays.** The `cut` flag is gone; at each of the three cuts the flush is stored at once, where the cut is seen
  (`:3975`, `:3987`, `:4011`), before the meter's publish (`:4001`). What stays is one fill of the old place between a pass's last push
  and the generation read behind it — row 857 says so, and the crate's note says it exactly. One half of the row's sentence is stale
  (A1 of this review).
- **A3 — row 857's three sentences:** present. The window; "In the program by reading and by the stand … no run of the program shows
  it"; "the CI's `test` job … and the Windows runner's first run of t4813 and t4814 are shown at the next push of master (the owner's
  alone); the numbers here are Linux's".
- **A4 — row 1260's three:** taken in its rewrite. (a) The members by reading are named: the fold and the two branches at the pass's
  HEAD, the prefetch asks there too, the publish at its END. (b) What the person gets, before and after. (c) The door: t4815 presses
  reverse and sets a loop region behind the gate `Pushing`, with `PASS_BURST_HOLD_MS` making every burst 30 ms — on any machine. The
  crate's note names its rows (857, 1260, 158).
- **A5 — row 1261's width:** the counts by script as I gave them (412 rows, 253 of six cells, …), the one shape by script declined by
  the orchestrator, and "what this row owes is its true width in words — given here".
- **B1 — row 1260's first cell:** my words ("one burst a pass keeps up only below 13.3 ms … about 75 ms at 19 ms, 213 ms at 20.5, 1.3 s
  at 21.2"; "341 ms is the ring's span, not a pass's bound").
- **B2 — row 1261's class:** "The class is the whole Internal table's, written by every chat that writes there … Row 858 is five cells
  by the header and renders as written".
- **B3 — two words of row 1260:** the publish "after the fill loop — once per pass, at its end"; the prefetch asks among what is read.

## (2) Item 2 (`abd2ab23`) — the cure of 1260

**What it is.** `PASS_SPAN` (`:118-126`) is the sleep's own 8 ms. A running pass is cut behind a push once it has rendered that long
(`:3995-3998`) and is not followed by the sleep (`:4035-4037`); the loop's head runs between the bursts. The start's whole pass is never
cut (`!whole_pass`).

### 2.1 The fix of 857 holds

- The generation is read before each push (`:3974`), behind it (`:3986`) and around the commit's write (`:4005`, `:4010`) — as in
  `2534281f`. Each read that sees a seek stores the flush at once and ends the pass; `seek_all` keeps its second store (`:2801`).
- The span's check stands BEHIND the push's check (`:3995` after `:3986`): a burst of a place a seek has left is never "cut by span" —
  it is dropped, and its reset asked for.
- A pass cut by a seek keeps the sleep: `by_span` is set only in the running branch, behind a push that passed the check. The new
  place's pass begins 8 ms later, as before.
- The stand of t4813 and t4501: `device_with_log` gains `slots` (a read of the ring's level) and `by_hand` (quanta the device takes
  although it does not listen — a test's hand, counted down by the device, `:156-158`); a listening device is untouched by both.

### 2.2 The ring on a level play — counted

A burst is 1024 frames, 21.3 ms of sound; the device takes 47 a second; the ring holds 16. The thread can push `1000 / t_r` bursts a
second at a render of `t_r` a burst.

| a burst's render | what the thread can push | the sleep behind every cut pass (the variant) | the ring |
|---|---|---|---|
| up to 8 ms | 125 and more | — (no pass is cut) | full; the head every 8 ms, as before |
| 8 to 13.3 ms | 75–125 | — | full: a slot the device frees is answered within 8 ms |
| 17 ms | 59 | 40 a second | whole: it refills whenever it is not full |
| 19 ms | 52.6 | 37 | whole, 5.7 a second to spare |
| 21 ms | 47.6 | 34.5 | whole, 0.7 a second to spare |
| 21.3 ms and more | 47 and less | — | drains: a render slower than the device, as before and after |

- **A pass cut by its span is not starved of its next burst:** the next pass begins at once and finds the room the same push left. A
  pass that finds no room ends empty, is not cut (`by_span` stays false) and is followed by the sleep — so in the full phase a freed slot
  is answered within one sleep, as before or sooner.
- **Why the sleep could not stay:** it takes 8 of every burst's 21 ms off the supply. From 17 to 21 ms the supply falls under the
  device's 47 a second and the ring drains — at 17 ms in 16 / (47 − 40) = 2.3 s, which is the author's "about two seconds", 7170
  underruns in 2.6 s on that variant. t4816 holds the no-sleep half on the bench's wall-clocked device (`player_dynamic.rs:1000`).
- **The head's cost between bursts:** the fold, the branches, `held()` and one idempotent `prefetch_audio_pass` — microseconds; the
  loop iterated 125 times a second at a fast render before, and does now.

### 2.3 B1's numbers — reproduced, and named honestly

The bench, before → after (the author's, `loop_stats.render_passes` a second): no hold 123 → 123 (mine: about 125 — the rhythm of a
full ring); 19 ms 12 → 59 (mine before: about 13); 21 ms 1 → 47.5 (mine at 21.2: about 1.3 s a head); underruns 0. After the cure 59 is
not 125, and the row says why: 125 is a head every 8 ms, the ceiling of a full ring with a fast render; with whole bursts a slow render's
head runs once a burst at best — 52.6 a second at 19 ms (the bench's 59 counts the empty passes of the full ring too) and 47.6 at 21.
"A head oftener than that needs a second thread or a burst split in two — not ordered." Right by my arithmetic, and the row does not
claim the ceiling.

### 2.4 SLOW across passes

The window was one pass (`pass_bursts` from the fourth burst); once a pass is one burst it would never hold four. Now the render times
of the last four bursts of running passes, across the passes of one play (`:3432`, `:3947-3956`), emptied at a start (`:3854-3856`).
For a uniform long pass the two forms agree; for a pass slow at its head the new window forgets the slow bursts four later, where the
old average carried them to the pass's end. One difference by reading (A3).

### 2.5 What the cure leaves, by its own design

The start's whole pass (found-defects 158) hands nothing to its head while it renders a ring — row 1262. A pass in flight at a pause
raises the pressure behind the pause's release — row 1263. The consumer's swap-then-drain — row 1264. All three are on the old loop
alike, written by reading and by the stands, and are the orchestrator's verdict.

## (3) The tests

- **t4814** (`program_player.rs:518`): three scenes as A2 asked; the device takes the ring BY HAND after each seek — eighteen quanta,
  counted (`hear_a_ring`, `:497`) — so the play cannot run into the project's end inside a scene: the cure of the stand's flake (4 of
  400). Scene 1 also stops the pass's next burst before ITS check, so that check cannot do the work of the one behind the push.
- **t4815** (`:632`): on the stand without a clock, every burst 30 ms. Scene 1 counts passes, the playhead's step and the meter's
  publishes in 900 ms (`passes ≥ 8`: about 30 are possible); scene 2 presses reverse behind `Pushing` and wants the ring dropped in
  under half a second and the place before it heard frame after frame; scene 3 sets a loop region behind `Pushing` and wants a wrap in
  under five seconds. Red on the unfixed pass by construction and by the author's run ("0 passes in 900 ms").
- **t4816** (`player_dynamic.rs:1000`): the bench's device at 17 ms a burst — at most 2000 callback underruns in 2.6 s. Green on the old
  loop (its ring stayed full), red on the variant with the sleep behind a cut pass (7170): a guard of the cure's second half.
- Every wait goes through `wait()` (`:171-177`), bounded by `kt_time::test_deadline()`; the fixed sleeps of t4815 and t4816 are
  measurement windows, not waits. No test is weakened: t4813's and t4501's bodies are as they were; t4813's `LetGo` grew from two
  gates to four. The branch adds no line under a cfg predicate (walked by its diff).
- The author's numbers, read not run: kt-engine whole 732 of 732 (3 skipped; my count of the tree: 735 `#[test]` less 3 ignored), on the
  merged tree 731 of 732 and then 732 of 732 — the one red named as t4534's race, row 1263; t4815 400 of 400, t4816 224 of 224, t4814
  200 of 200 and 1997 of 2000 under 200 copies (its three reds named as row 1264's), t4813 200 of 200, t4501 800 launches and 0 hangs.

## (4) Rows 1260 and 1262–1264

Five cells each — `#`, Item, Where, State, Verdict, the Internal table's header (`docs/found-defects.md:144`); 1262–1264 are touched by
one commit, `abd2ab23`, and were free (orch's rows end at 1215).

- **1260 — fixed** (the second commit of the branch; features-slow): the condition, B1's words, the cure, the numbers before and after,
  what each test holds and what was not run in the program. `5886e6d5` adds the merged tree's numbers to it and to 1263.
- **1262 — open:** the start's whole pass hands nothing to its head while it renders a ring — a press of reverse or a loop set in that
  window waits up to 300 ms after Play or a seek at 19 ms a burst; the sound is not late, only the press. Found by reading; "not
  reproduced in the program".
- **1263 — open:** a pass in flight at a pause raises the pressure again — 20 of 2800 under the stands of 8 and 200 copies, 10 of 1400
  on the old loop; once in the whole crate's run of the merged tree.
- **1264 — open:** the consumer's drain of a flush is swap-then-drain; a start's ring committed between the two is dropped. The stand
  of t4814 under 200 copies: 2 of 1000, on the old loop alike. In the product: by reading, "never recorded".

## (5) The merge

`git merge-tree orch-26-11-01 5886e6d5` is clean (the merge-base is orch's tip `685861ac`; the merged tree is the branch's,
`9a49409c`). On a full export of it: `openspec validate --all --strict` 76 of 76 (54 active and 22 specs); six guards rc 0 —
`features-index`, `live-coverage`, `specs-user-path`, `ktprompts-index`, `capture-guard` and `dist-check` (from the export's root, by
the export's own script).

## Advisories — words

- **A1.** Row 857's State cell: "the window is the generation read of `:3958` or `:3974` and `live_m.maybe_publish` of `:3965`" — the
  publish is no longer in the window: the store stands at the cut, before it. "The window is the generation read behind the push
  alone" (the crate's note says so). And its three cites "`player.rs:3946`, `:3958`, `:3974` of that commit's tree" stand at `:3975`,
  `:3987`, `:4011` on the branch's tip.
- **A2.** Row 1260's "(a pass there was one burst)" for the old SLOW at 17–20 ms: by arithmetic a pass held `8 / (21.3 − t_r)` bursts —
  two at 17 ms, three or four at 19 (the bench's own 12 passes a second says as much), six at 20 — so the reason is "fewer than four
  bursts a pass", which is true up to about 19.3 ms and not beyond.
- **A3.** SLOW's window is emptied at a start alone (`:3854`). After a pause that keeps the ring the three bursts before it count on
  resume, and SLOW can come three bursts early; harmless by reading (the play is slow if they were, and `relax` follows) — one clause
  in the comment.
- **A4.** Row 1264's Verdict cell proposes "drain first, then take the flag". By reading it moves the window: a burst pushed between
  the drain and the swap, before the seeker's bump, stays behind a swap that comes after the seeker's second store — one old burst
  after a seek. The compare of generations closes both (row 857's own words). And the product half wants its measure: the commit must
  land between the callback's swap and the end of its pop loop (`audio_out.rs:163-164`) — the head's D3 check after the swap and a
  whole ring's render before the drain ends; the stand reaches it by its gates and by a deschedule under 200 copies, the product by a
  stall of its callback of that length.
- **A5 — for the orchestrator's verdict, shown.** Three rows are open by this branch, none a regression: **1263** (the pause's race —
  already one red in a whole-crate run; it will redden stands and the CI at random; its first cure is one atomic read at a burst, in
  the file just touched), **1262** (a press waits in the start's window, up to 300 ms at 19 ms a burst; its cure is a design's — the
  ring committed in two halves) and **1264** (a rare gap after a seek by reading; its cure is the consumer's compare of generations — a
  change of its own). My recommendation: 1263 now, as a small commit on a branch of its own before stage 30's finish run; 1262 and 1264
  after the owner's word, with their cures designed.
- **A6.** The two remaining reds of t4814 under 200 copies are the stand's (1264): the test's message could name the row, as t4534's
  does for 1263 — one clause.

## Not verified — what a run would tell

The author's numbers (the bench before and after, the stands of 200, 400, 2000 and the whole crate twice); t4814's three variants with a
piece removed; the product's callback at a render of 17–21 ms (the bench's device is the evidence, the product's is not). The CI's
`test` job and the Windows runner: at the next push of master (the owner's alone).
