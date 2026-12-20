# Review: wand-follow 3.3 and the harness's half of 3.2 (wand-follow-s4) — 36cb19536543e50cbb3c7971ed41ae67745adf6f (features-slow's) — 2026-12-20

Reviewer: spec. Scope: two working commits, `d3d213cf` (the words of 3.3 and the advisories of the 2.4 review) and `153c84f5` (t4626,
t4626b, row 1256), on `02208dbc`, and their merge `36cb1953` of orch `a7e3e48f` — against that orch the net is 19 files, +476/−52. A review by
reading: no build, no test; the author's logs under `features-slow-2b18bc/src/target/fs-w24-{i1..i5,k1..k3,m1}.log` were read.

**Verdict: merge-ok 36cb19536543e50cbb3c7971ed41ae67745adf6f.** No finding. A span the pass gave up is published by the pass's own look,
the row rests and still names nothing (the owner's C33), an OTIO file with a switched-off seed is refused by an old build instead of losing
the choice; two tests red first, one a guard. Five advisories: two things found and not fixed are not in the tree, a cache keyed by an
address, three stale sentences, a promise kept for the building alone, and t4626's one red.

## What holds, by place

- **The state.** `st.given_up |= skip.contains(&key)` stands in the pass's `look` (`src/libs/kt-engine/src/wand_follow.rs:342`), under the
  arm where the span is not held — the same set `lay_found` fills, so nothing can be published given up before the laying says so, and the
  look is what publishes the rows' states (the review of 2.4, A1).
- **The row.** The percentage and its 250 ms re-arm stand only under `!laid && !given_up` (`src/apps/kt-app/src/masks.rs:289-293`): a
  gave-up wand asks no frame. The lost mark is as it was (`:294-300`). The row says nothing of WHY — rule 35 — and the words are the owner's
  (C33); the row 1255 says so and the design says it (`openspec/changes/wand-follow/design.md:637-639`).
- **The envelope.** `Project::any_wand_seed` (`src/libs/kt-model/src/project.rs:7349`) walks the events' picture and slots, the tracks' masks,
  the root and the sequences; `a_wand_switched_off` (`:7364`) is asked first in the by-content chain (`src/libs/kt-otio/src/convert.rs:461-465`),
  before the outputs' v21; `KT_META_VERSION` is 22 (`src/libs/kt-otio/src/meta.rs:18`, `:113`) and the reader refuses a newer envelope
  (`:525`, `KtMetaTooNew`). A following seed is still written under v14 with no `follow` key (t4809's first half), so nothing is asked of an
  old build there. The lost list's row says what a person meets (`docs/ktprompts/v26.10-index.md`).
- **The tests.**
  - t4809 (`src/libs/kt-otio/tests/masks.rs:105`): red first — `fs-w24-i1.log`, "left: Some(14), right: Some(22)".
  - t4626b (`src/apps/kt-app/src/idle_tests.rs:2651`): red first — `fs-w24-i2.log`, "a wand the pass gave up: the program never came to
    rest — a frame is asked in 250ms". Its scene is `wands_scene(Some(5))`, a source that gives no frame from the cut (`CutSource`,
    `src/apps/kt-app/src/mask_tests.rs:766`).
  - t4626 (`idle_tests.rs:2609`): a guard, with its `PATH` line. Its one red (`fs-w24-i2.log`, "a frame is asked in 30.005s") was the autosave's
    clock of its own scene, not a product line: the test now marks the project saved before it measures (`:2619-2621`).
  - Both need a device and return through `no_device()` (`:2611-2613`, `:2653-2655`): under the wine container they skip. `step_until` and
    `settled` (`:2576-2600`) are bounded by `test_deadline`; the 750 steps of `settled` are a diagnosis that names the repaint causes, not
    the bound.
  - No old test is touched; by count kt-app has 970 `#[test]` and 3 `#[ignore]` (968 and 3 before — t4626 and t4626b), kt-otio 92 and 2
    (91 and 2 before — t4809): the author's "90 of 90, 2 skipped" is the count.
- **The words of 3.3** (the 2.4 review's A1, A3, A4, A7, A8, taken where each was asked): rows 1252–1256 (`docs/found-defects.md:474-478`),
  the kt-engine's `CLAUDE.md` (the count's rule and the export's own order), the design `:628-639` and its "Not verified" (`:648-664`),
  What's new's second bullet (`docs/guide/whats-new.md:54`, D9.7's line), the card F-MSK-010 (`status: done`; its verdict names the live
  `idle` as open, `:106-107`), the lost list's row, the delta's cut-span scenario. Task 3.2 is open and says what is owed
  (`openspec/changes/wand-follow/tasks.md:94-102`); 3.3 is ticked (`:103-116`). Three sentences there are stale since — A3.

## The numbers, by the author's logs

- `fs-w24-i3.log`: kt-otio's masks t1265, t4809 and t1336, 3 of 3; `fs-w24-k1.log`: the crate, 90 of 90, 2 skipped; `fs-w24-k2.log`:
  kt-engine's `wand_follow` filter, 12 of 12; `fs-w24-k3.log`: kt-model's masks, 8 of 8.
- `fs-w24-i4.log`: the 16 chosen of kt-app, 16 of 16 (954 skipped — 970 by nextest's own count); `fs-w24-i5.log`: the idle, layout and
  mask modules, 76 of 76.
- `fs-w24-m1.log`: t4626 30 runs, 0 red; t4626b 30 runs, 0 red.
- In an export of the merged tree (orch `a2b9bb73`, tree `6a79043d`): `openspec validate --all --strict` 76 of 76; the four index guards
  rc 0; live coverage 623 places, 543 touched, 80 never touched. A trial merge into orch `26a33d3b` is clean (tree `5bdf4b3a`).

## The orchestrator's second question: before the finish run or after the stage

**After the stage.** The harness's two tests hold what the letter of 3.2 asks of a program at rest — on this host the pass composes real
pictures through its door for the instance's wand, and the row, the overlay and the cells are the product's — so nothing of code is missing
before the finish run of stage 29. What is missing before it is three sentences, because the owner reads the checks and not the trees:
C31 does not say that the rest with three wands is held by the harness alone and that the live `idle` with three wands is not written and not
run (it says of the heavy showcase only that it is not measured); the two things found and not fixed are in no list of the tree (A1); and
the runs on the merged tree that the author did not repeat are the finish run's own — the whole workspace under nextest, the live scenarios,
the windows job under wine, where t4626 and t4626b skip. The live `idle` with the three wands and D9.4's numbers on the heavy showcase go
first after the stage and before the archive: the task stays open, the card says so, and a change with an open task is not archived.

## The author's question to the owner (C33)

Nothing of the sentence is decided without him. Two of the three offers are taken off the table by his own rules, not by mine: (2) "nothing"
is what rules 35 and 34 refuse — a state that stands still names its cause; (3) as offered wears the look of a region lost in the picture,
which is another thing (rule 18: a name says what happens) — a time in the row would need other words. So (1) is the class, as the
orchestrator recommends; whether a click leads to the first unreadable frame is his too, and needs the pass to publish that tick
(`MaskState::given_up` is a flag alone today, `src/libs/kt-engine/src/wand_follow.rs:110-112` — no tick). Decided without him: only that the two found things go into the one list (A1) — they are
not a question of C33.

## Advisories

- **A1. Two things found and not fixed are in the author's report alone.** (a) The rest of the cells' key: in a project where a wand follows,
  a path laid for event A re-keys the cells of every open effect window, event B's too, while the pass lays — the generation is the store's,
  not the event's (`src/apps/kt-app/src/fx_thumbs.rs:448-449`). (b) The price of the reserved width: for as long as the wand follows the row is
  wider than it was, and in a narrow mask panel it takes a second line (`src/apps/kt-app/src/masks.rs:277-304`); `design.md:640-642` says
  that the place is taken, not what it costs, and the author's words name a narrow panel and not the default width. Neither is in
  `docs/found-defects.md` (the rows end at 1256), nor under the task's "Owed" (`tasks.md:101-102`). **Fix:** a row from 1257 with both — the
  first as work asked while the pass lays, the second as a look to see at the default width of the panel in the live run after the stage.
- **A2. The cache of "does this project follow a wand" is keyed by an address** (`src/apps/kt-app/src/fx_thumbs.rs:441-447`): the key is
  `Arc::as_ptr(&scene.project)` and the revision. An `Arc` freed and a new project placed at the same address with the same revision inherits
  the old answer; the harmful direction is a `false` inherited by a project where a wand follows — its cells do not take the generation and
  stand stale while the paths land, until the first edit. Rare, and it heals by itself; not a reason to stop the run, a three-line fix after
  the stage: hold the `Arc<Project>` in the cache and compare by `Arc::ptr_eq` (its price: one old project stays in memory until the next
  ask), or give the project an id that is never reused.
- **A3. Three sentences are stale since `153c84f5`.** `tasks.md:114` — "A3 (the idle tests hold no wand yet)": t4626 and t4626b hold three.
  `docs/found-defects.md:476`, row 1254 — "the idle tests t4615, t1833, … — no wand in them yet (the review, A3)": the same. And
  `tasks.md:110` — the card's `tests` "with the change's tests but t4626 — it joins with 3.2": the card carries t4626 and t4626b now.
  **Fix:** "A3 closed by t4626 and t4626b"; "…t3281, and t4626 and t4626b hold three wands"; "with all the change's tests, t4626 and
  t4626b included".
- **A4. "No allocation per repaint" is kept for the building alone.** The shapes are built once per revision, generation, frame and view
  (`src/apps/kt-app/src/maskctl.rs:485-510`), but at every draw they are cloned into the painter (`:900` — the `Vec` and each path's points
  again), while the comment says the opposite is promised (`:483-484`, "D5 promises no allocation in the draw paths"); the memo is one slot
  for a whole frame (`app.rs`'s `wand_draw_memo`), so two followed wands on one event rebuild each every frame; and the row lays out its two
  longest strings every frame it is drawn (`src/apps/kt-app/src/masks.rs:282-284`). None of it is work at rest — nothing is drawn there, and
  t4626 holds. **Fix, words or code, after the stage:** the comment and `tasks.md:91-98` say "built once, cloned at each draw", or the
  shapes reach the painter without a clone (a callback over the shared `Arc`, or a memo per mask).
- **A5. t4626 is called a red-first test by its place.** The tasks name it beside t4626b's "red first" (`tasks.md:96-98`) and say nothing of
  its own one red — the autosave's clock of its own scene (`fs-w24-i2.log`), cured by marking the project saved. It is a guard: I see no
  old line it would have caught, and it was not run on one. **Fix:** one clause — "a guard; its one red was its scene's autosave clock".

## Not verified

- Everything that only a run tells on the merged tree: the author's runs were made on the branch's tree or the chosen tests; the finish run
  makes the whole workspace, the live scenarios and the wine job. Under wine nothing of this branch ran, and t4626, t4626b skip there.
- The live `idle` with the three wands on the heavy showcase and D9.4's numbers on it — not written, not measured (`design.md:650-651`);
  the processor time of t4626's forty frames is not printed in the author's logs.
- The row at the default width of the mask panel (A1 b); the two followed wands on one event (A4) — by reading.
- The branch's tip moved on while this was read: `3beb47ce`, two files — row 1253's words and one blank line, what the review of
  `win-check-warnings` asked (A1, A2). It is read below.

## Re-check: the tip `3beb47ce` — the (d) advisories, one commit over `36cb1953` (2026-12-20 12:10)

**Verdict: merge-ok 3beb47cebb4641c5aa34067266d55b23f6ee35bb.** No finding; A1–A5 above stand. The commit is two files, +1/−2, and no line of
behaviour: row 1253 of `docs/found-defects.md` by the counts of the review of `win-check-warnings`, and one blank line where two stood.

- **The row** (`docs/found-defects.md:475`), read whole: 18 warnings are the product build's 11 (the ten, and one naming `renders`, `failure`,
  `pending` and `cancel_all`) and the test build's 7 (three unused imports, `arm`, `end_now`, `cancel_all` and the `drop`); the Linux clippy said
  8 of them (the product build's one and the test build's seven); twenty items — 10, 6 and 4 — for eighteen warnings, one naming four methods and
  `cancel_all` counted in both builds. Each figure is the review's, from `fs-w24-c6.log` and `fs-w24-c4.log`. The fix cell names orch `a7e3e48f`
  and the review's two advisories as closed by this commit; the last cell carries the class's decision — the Windows type-check takes
  `-D warnings` after stage 29 — where `docs/build-queue.md` has it too (the entries of 09:50 and 11:30). Six cells, as its neighbours.
- **The blank line** (`src/apps/kt-app/src/reel_preview.rs:299-300`): one.
- **The author's runs for this commit** (`fs-w24-chain.log`, 11:40): `i7` — `windows-test.sh --check`, exit 0, no rustc warning line (its four
  warnings are the build script's i18n notes, as before); `n1` — `cargo check -p kt-app --all-targets`, exit 0, none.
- **By script.** Orch moved while the first verdict was written: `0fbd0606` (12:07) holds `36cb1953` and this review's `cda851cc`. The tip's
  trial merge into it is clean (tree `bcb356d1`) and brings those two files and nothing else. In a full export of that tree:
  `openspec validate --all --strict` 76 of 76; the four guards rc 0.

- **A6. One figure of the row's history is wrong** (`docs/found-defects.md:475`): "the first text said 7 under the second heading and 7 of the
  18 for the Linux clippy". The first text (`36cb1953`) said **5** under the second heading, naming six — "5 that no build uses where it compiles
  them", then six names; its "7 of the 18" is what the second half says. **Fix:** "the first text said 5 under the second heading, naming six, and
  7 of the 18 for the Linux clippy".

Not verified: nothing here needed a run — no line of behaviour changed. `-D warnings` in the Windows check is a change to come after stage 29;
it is not in this tree.
