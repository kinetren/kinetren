# Review: `wand-follow-s5` tip `a9ecf224` — the nine commits after `31a12143` (the six advisories of `docs/reviews/wand-follow-s5.md` taken; t4826, t4827; rows 1261, 1267, 1270) — 2026-12-23, 23:20

Reviewer: spec. Scope: the order of 23:15, its second item. Eight commits plus the merge of orch `c83f794a` (`5e60be54`, composed by hand): `a0dec0ed` (A2), `2b5bec0f`
(row 1261), `7aef87a3` (the CI cures' words), `21f45544` (A1+A5+A6), `f0c3f0f9` (A4), `b8cdc46c` (t4827 first), `d883ff13` (A3), `a9ecf224` (row 1270). A review by
reading: every diff whole against `5e60be54`, the tests' final form, the rows. Nothing was built or run. On a full export of the trial merge into orch `794047e6`
(clean, tree `b96ecb87`): the six guards rc 0, validate 79 of 79.

**Verdict: merge-ok a9ecf224.** All six advisories of my s5 review are taken and each is honest about its taking; the test-first discipline of t4827 is the house's
own. One word (W1) on the class of t1671 that the red stand of 22:57 left behind, and the answer to row 1270's open question (below, with options and a
recommendation — it is yours to decide).

## The six advisories, taken

- **A1** — `design.md:719` and `kt-app/CLAUDE.md:9` now say "three words of the catalogues (W1, 2026-12-23)"; "while C33 waits" is gone; `design.md:728`'s "; In" →
  "; in".
- **A2** — all eleven messages of `idle_wands.py` are assertions with the data, as `idle.py`'s are ("the preview shows the frame under the playhead once the pass laid
  everything", "a rest with three wands runs nothing, ran {work}", "wakes none of our threads, woke {ours}"). The scenario was re-run by the rule after the wording
  change — and the re-run found row 1270 (below). Taken twice over.
- **A3** — `lay` counts before the return of a failing block: `stepped` accumulates, and the `else { timed(work, stepped, began.elapsed()); return Laid::Failed }`
  branch (`wand_follow.rs`) hands the meter the frames the block stepped. t4827 first: red on the code as it stood — "the meter saw 30 of the 45" — and the commit
  says why the first scene it carried (Cut) was replaced: it was green on the old code (41 of 41 at 22:53). The hole scene: a source erring at one frame mid-file, the
  wand keyed at 30 — 15 frames walked before the hole and 30 laid whole; the loop waits `frames_read()` to 45 by `test_deadline()` (t1671's class held), the sleep of
  400 ms proves the span is not asked again. Green after: 45 of 45.
- **A4** — `remove(0)` with the comment saying what `clear()` did (rebuilt all eight every frame from the ninth wand on).
- **A5** — "3–17 %" in `kt-time/src/lib.rs` and in `audio_fx_cost.rs`'s header.
- **A6** — the usage says `[--track-wand|--wands]`.
- **The CI cures' words** (`7aef87a3`) — my A1–A3 of `docs/reviews/ci-runner-1351-1352.md`: "on one CPU neither binary was red — a stand that says nothing there";
  the margin's arithmetic named the stand's, with the runner's second-call numbers (4.40, 4.34, 26.01; chorus 18.06 at 0.3 % over); the runner's bounds 4.0/3.9/16/23
  recorded as "that review's proposal, NOT taken: the runner's first measurement with these bounds judges them (the orchestrator's word)". `BOUNDS_WINDOWS` stands at
  4.5/4.5/18/26.5, untouched.

## The rows

- **1261** — rows 1257–1259 carry five cells (the suffering cell folded into the Item, nothing lost); the row's state names the declined scripted shape (a six-column
  header shifts the 121 five-cell rows; dropping the third cell loses 253 rows' suffering text) with its numbers. My own cause-word in the s5 review ("the `|` of a
  closure") was wrong — the real sixth cell was "What a person suffers"; the row's earlier text said so, and the correction is recorded. Noted against my review, not
  against the row.
- **1267** — carries t4826's first run on a build: GREEN on the code as it stood — a reel at 24 fps in a project at 30, the wand keyed a quarter of the project's
  frame off its grid, the disc in the frame the reel shows there: the scene does not meet the defect (the orchestrator's word of 18:24, option A — a negative result,
  said as such). The row stays open, the cure ordered with a test first.
- **1270** — open: `idle_wands` red ONCE beside a neighbouring session's build (the 5-second rest carried one frame, `painted_late` 1, +331 bytes of trace), green
  alone; the first try kept, the second try green, so the run counts green by the protocol. The row's verdict cell names the class truly: the strict rest check judged
  the way INTO rest under a build, in true sentences — the old wording would have printed the same red as an "ok" line.

## Row 1270's open question — must a rest beside a build be quiet?

**My word: split the check — the program's own say-so strict always, the machine's signs under a named budget.** The check of the rest step mixes two things: (1) the
PROGRAM's own word — `rest []` (the actors', `busy()`), the three wand counters and the other work counters, `ours {}` (the threads'), `uncounted` — none of these
moves under external load, because they are the program's own statements about itself; (2) the MACHINE's signs — `ui_frames`, `painted_late`, the trace's bytes: under
CPU starvation the window paints a frame late and writes the trace without any counter of ours moving. Judging (2) as zero under a build judges the machine, not the
module — the lesson of rows 1352 and t1671.

- (а) — my recommendation — split in the scenario: after the strict `not work`, `not ours`, `not meter.uncounted(work)` (keep those as they are), judge the frames
  and the trace with a budget that says itself: `painted_late ≤ 2`, trace ≤ 1 KB — and the failure's message names the load ("the rest saw a late frame — the
  machine's, under a build; the program's own word was quiet"). The scenario stays in the parallel set of the finish run.
- (б) run `idle_wands` alone in the finish run (`KT_LIVE_WORKERS=1` for this scenario) and keep the strict check — costs the set's parallelism and hides nothing new.
- (в) keep as is; a red under external load is the second-try protocol's (row 1270 is its row) — costs one stop-and-rerun of the finish run whenever a neighbour
  builds.

A row for the cure is yours to open (1270 stays open either way until then); (а) can ride with the next touch of the scenario.

## Words

- **W1.** t4827's red stand names the run's time but not the tree it ran on ("RED on the code as it stands (2026-12-23 22:57)") — one word "on orch `794047e6`-less
  the cure" or the tree's sha in the report makes the red-to-green pair verbatim. The commit pair is honest as is; a word for the next time.

## Not verified — what a run would tell

- t4827's green run and t4826's first run are the author's numbers (as recorded); the next whole kt-engine run judges them again.
- Row 1270's split (if taken) under a real parallel build.
