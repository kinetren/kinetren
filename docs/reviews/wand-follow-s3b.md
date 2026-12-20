# Review: wand-follow 2.4 (S3b) with the fix of found-defects 1254 — f4047457f03ffa227c3b9db5ba7f9c465a973655 (features-slow's `wand-follow-s3b`) — 2026-12-20

Reviewer: spec. Scope: four commits — `545e71e4` (2.4: the code, the tests, task 2.4 ticked, the line for What's new), `3dc6b452` (orch `59e51cac` in),
`d885be5e` (the archives of `ffmpeg-download-keep-first` and `forgotten-cache-folder`), `f4047457` (the race of 1254; an amend of `00c27bbc` — the two differ
in documents only). Read against my design verdict `90b4964a` (`docs/reviews/wand-follow-s4-3.2-design.md`), the change's D9 and D9.9, the delta, the tasks, rows
1252 and 1254, and the owner's H23 (kkt-26.12.05: "нормальный magic wand который работает в реальном времени"). A review by reading: no build, no test, no GUI.
The author's turn ended without its report, so its facts were read where they stand — the logs `fs-w24-*.log` under `features-slow-2b18bc/src/target/` — and the
orchestrator's two wine logs. Orch's tip is `297836b2` now (`48b281ad` when the request came; one document more since, on no file of this branch). A trial merge into it
is clean (tree `902b6c3c`): in an export of that tree `openspec validate --all --strict` is 76 of 76, the four index guards rc 0, and found-defects holds 1204, 1205,
1250–1252 and 1254.

**Verdict: merge-ok f4047457f03ffa227c3b9db5ba7f9c465a973655.** No finding. The race of 1254 is cured in the pass's door by reading, in both stages, and no third stage
was found in it; F1 of the design review is closed by the delta's scenario and t4636; every new test's red is shown; the class walk is one walk for the pass, an export,
the overlay and the plan's reader; both archives are equal to their main specs; the counter of t125 stands where R.49 wants it. Eight advisories: A1 and A2 say where
words stand ahead of the code and of the product; A3–A8 are what stays owed and how it is to be named. None is a reason to stop a run. Tasks 3.2 and 3.3 stay open as the
tasks say; they are owed before the finish run of stage 29 and not before the merge into orch (point 5).

## Verified by reading

- **The race of 1254, the pass's door** (`src/libs/kt-engine/src/wand_follow.rs`). In `lay` every frame but a span's last is counted before the put (`:1058-1062`) and
  the last after `f.paths.put` (`:1069-1072`); a span's counts are `whole` either way. In `run` the count that would say done is kept and not said (`:1140-1147`);
  when `lay_found` answers true, a fresh look on the same build runs, its states and instances are published (`publish`, `:251-257`), and only then the count
  (`:1150-1157`); `content_moved()` follows as before (`:1159`). No third stage by reading: what a reader of the count can ask for is in place before it — the store
  (the put is first, and it moves the store's generation, `src/libs/kt-engine/src/wand_paths.rs:281`, which the overlay's memo is keyed on,
  `src/apps/kt-app/src/maskctl.rs:411`), `mask_state` and `instances` (published first), the idents (kept in every look, `:299`). A failed or stopped laying never
  reaches `done == of`, so nothing is kept back (`:433-436`) and its states come with the loop's next look, as before. One look more for each completed laying, inside
  the job, before the park (`:1115-1120`): no new wake, no new timer, the same parks.
- **The export's door**, `lay_for` (`:446-470`): one look for the range, published before the laying; the count said after each put with no look after; the pass woken at
  the end (`:468`). The first stage is cured here too (it is the same `lay`); the second stays in this door (A1).
- **The class walk is one walk.** `owners` and `reel` (`:550-585`): the root's events with a wand, then the clips of the compositions the root's instances show,
  recursively; with a range, the events it touches, and a composition's missing spans whole. Through it go the pass (`look`), an export (`lay_for`), the overlay's
  paths (`seed_paths`, `:166-209` — behind `wand_paths_of`, `src/apps/kt-app/src/maskctl.rs:409-433`) and the stop's keys (`wanted_keys`, `:228-247`). An instance is
  named by `composition_ident` (`known`, `:213-224`), a warp's window by `warped_range` (`window`, `:653-658`), an inner event's root ticks by `ToRoot` (`:754`).
  The plan's seeds read the store (`follow_seeds`, `src/libs/kt-engine/src/video.rs:2990`, `paths.instance` at `:3015`); the sub-plan's context takes the root's paths
  (`nest_plan`, `:2935`, `:2957`) — which is what makes an event inside a composition follow. One door for the composed picture: `VideoGpuExec::wand_picture`
  (`src/libs/kt-engine/src/video_plan.rs:472`, kt-gpu `src/libs/kt-gpu/src/engine.rs:2110`), one caller (`wand_follow.rs:989`). The engine is
  `kt_gpu::wand_engine()` (`src/libs/kt-gpu/src/lib.rs:219`), handed by kt-app (`src/apps/kt-app/src/copies_ui.rs:133`), kt-cli
  (`src/apps/kt-cli/src/main.rs:1685`) and t4625; parked at exit (`lib.rs:266-269`); asked by a look only when a composition's span is to be laid.
- **The tests.** The delta has fifteen scenarios (nine of master's, one of them split in two, five new); each names its test and each test is in the tree but t4626 (A3) —
  by `fn tNNN_`: t4620, t4620b (kt-fx); t4622, t4622b, t4623, t4624, t4624b, t4627, t4628, t4629, t4635, t4636, t4807 (`src/libs/kt-engine/tests/wand_follow.rs`); t4808
  (`src/libs/kt-engine/src/wand_paths.rs:376`); t4625 (`src/apps/kt-app/src/mask_tests.rs:780`); t4631 (`src/apps/kt-app/src/layout_tests.rs:24953`). The tests that
  compose skip with their reason through `kt_gpu::testkit::no_gpu`, which panics under `KT_REQUIRE_GPU=1` (t4627 `:590-594`, t4624b `:285-289`; kt-gpu
  `lib.rs:354-355`); t4625 through `no_device()` (`layout_tests.rs:21-29`, the same two lines). Every wait for what must happen is bounded by
  `kt_time::test_deadline()`. The fixed rests (`:861`, `:901`, `:1024`, `:1043`) stand before negative assertions; t4807's 400 ms is the delta's own number ("not one
  more in 400 ms"), and t1671's guard scans bounds, not rests (`src/apps/kt-cli/tests/dist_guard.rs:1386-1402`). t4628 is 1254's reader: right after `laid` it reads the
  store and `mask_state` (`:704-804`). The walked scenarios carry their PATH; t4625's names the instance ("collapse the event into a composition and make a wand on
  its instance", `mask_tests.rs:775-778`).
- **Red first, shown.** `fs-w24-red1.log`: six run, five failed, each with its message — t4627 "the pass never finished", t4629 "the pass read nothing", t4628
  "the pass looked at the wand", t4636 "the seed … is off the disc", t4807 "425 against 41"; t4635 red alone with the media identities out (`fs-w24-buildA.log`);
  green on a cold target, 12 of 12 (`fs-w24-c1.log`). The race, by the four logs: 6 of 900 on the old code (`fs-w24-race-old.log`), 14 of 1800 with the first stage
  alone (`fs-w24-race-new.log`), 0 of 2400 (`fs-w24-race-fix.log`), 0 of 2520 on `00c27bbc` (`fs-w24-race-fix2.log`, 09:23:19) — the tree of `f4047457` in code.
  By count: `tests/wand_follow.rs` holds 11 `#[test]`, 12 with t4808; kt-engine 730 − 3 and kt-gpu 161 − 4 make 884, the author's number, with 7 ignored; kt-app's
  six (t4625, t125 twice, t100, t128, t171) are six.
- **The two archives** (`d885be5e`), in an export of the tip: each archived delta EQUAL to its main spec — `ffmpeg-download-keep-first`: `media-index`
  "Downloading the pinned FFmpeg build from inside the program (Windows)" and `ui-reach` "The FFmpeg window tells what the download does, how fast, and where it went";
  `forgotten-cache-folder`: `media-index` "A folder the program removes is let go first". Neither touches `video-fx`, the one capability 2.4's delta has.
  `openspec validate --all --strict` is 76 of 76 in exports of the tip and of the merged tree; the four index guards rc 0 in full exports of both; the live coverage
  stands at 80 of 80.
- **The words.** `follow_off_executor` is new and `follow_off_composition` reworded in the five catalogs (en, ru, es, zh-Hans, ar: `src/apps/kt-app/i18n/en.toml:2307-2308`);
  `follow_off_warp` is in none and is named nowhere but as gone. The greyed switch carries its reason in its hover (`src/apps/kt-app/src/masks.rs:259-269`, rule 33).
  What's new's line (`docs/guide/whats-new.md:53`) is a person's words: no change's name, no test's number.
- **The counter of t125 (R.49).** `RESCANS` stands in the file's test module (`src/apps/kt-app/src/ffmpeg_setup.rs:1068`; the module at `:1058-1059`), its increment
  under an indented `#[cfg(test)]` (`:650-651`). The file's last catalog string is at `:815`, above its first column-0 `#[cfg(test)]`; t4802 reads the counter
  (`src/apps/kt-app/src/reach_tests.rs:6414`, `:6453`).

## The eight points of the brief

1. **The race of 1254.** The order is right by reading and there is no third stage in the pass's door (above). The one place where the count still comes before
   the rows say laid is the export's door, `lay_for`, where no reader meets it today — and three texts say the rule of any laying (A1). The extra look creates no
   expectation at rest: it runs inside the job, before the park the loop always took. The idle tests — t4615 and t1833, t3003, t3006, t3221, t3236, t3281 — hold no
   following wand (`src/apps/kt-app/src/idle_tests.rs` has no line that names one), so by reading they cannot catch a regression of the pass's own rest: their 9 of 9
   says the rest of the program did not move. The check of the pass at rest is 3.2's t4626 (A3). The delta's scenario (`openspec/changes/wand-follow/specs/video-fx/spec.md:35-38`)
   says what `run` does; D9.9 (`design.md:620-623`) says it too, of no door in particular (A1).
2. **F1 is closed.** The delta's "An event's wand follows inside a composition as on the root" (`spec.md:90-93`) with t4636 (`tests/wand_follow.rs:811-841`: no
   composite, no readback, the file's key, the plan through the instance at frames 0, 30 and 59, an unplaced composition not walked); in the code the sub-plan's
   context takes the root's paths (`video.rs:2957`).
3. **D9 against "As built".** (a) As designed, with one thing named in D9.9: the reader does not reach the door — the pass alone composes, and what names a
   composition is published to the store (`design.md:574-584`). (b) As designed. (c) Two divergences from D9.3, both named in D9.9: the keys stay on the animation
   ruler (`:599-603`), and the window is the warp's span as the plan's position has it, never below the file's first frame (`:604-611`; t4808's nine cases). (d) As
   designed — D9.5's readers go through the store, by reading (above). (e) "As built" says the first of the plan's three things; the other two are built and not
   restated, and neither has a test (A7). (f) As designed. The measurement is named as not made on the heavy showcase (`tasks.md:69-71`, `design.md:452-462`).
4. **The numbers of D9.4 — an advisory, for orch and for master both** (A5). For the merge into orch the code is whole without them, and the design keeps its own
   rule — "written here when it is measured and not before" (`design.md:448-451`). For master they are owed in two halves: the heavy showcase on llvmpipe can be
   measured on this host and 3.2's live run stands on it; a card's numbers cannot be measured here and are to be named, not promised.
5. **3.2 and 3.3: owed before the finish run of stage 29, not before the merge into orch** (A6). 3.3 is documents and costs no build: without it the owner has no
   row to check H23 by, and C20 (`docs/owner-checks.md:42`) asks him to judge a track's wand by the laps of a loop — what D8 made still. 3.2 is the rule that an
   item closes with a live scenario (`src/apps/kt-app/CLAUDE.md:402`), and 2.4 adds the one case that can ask work at rest (`design.md:467-468`). Stage 28 closed with
   both open and the gap named; if 3.2's live run cannot be made before the finish run, it slips the same way — named in the stage's report and in the H23 row.
   **What's new's line**
   (`docs/guide/whats-new.md:53`) says what a person can now do, and it is true: on an event and on a composition's instance the row has "Track its region"; a point on
   a moving object goes with it; under Slowed and Slowed+Reverb; the paths are computed in the background; a moment not tracked yet shows Loading while the row says
   its percent; a track's wand stands still. It is shorter than the line D9.7 promises (`design.md:519-528`), which 3.3 owes: nothing of "Lost at" and its click, of the
   switch off, of a restart, of the way from a track.
6. **The two archives**: each delta equal to its main spec, validate 76 of 76 strict in an export of the commit and of the merged tree, neither in `video-fx`
   (above).
7. **The rows and the counter.** Row 1252 (`docs/found-defects.md:474`): its first two symptoms are cured as it says — `Laid::Failed` puts the key in the set, the
   pass parks, a new build clears it (`wand_follow.rs:433-435`, `:1102-1105`); its third symptom stands (A2). Row 1254 (`:475`): both stages, and the numbers as
   the four logs hold them; one of them is from a tree no commit of the branch holds (A8). The counter of t125: by its places (above).
8. **Under wine**: three of the twenty passed by skip, not two; seventeen ran their bodies; the door composed nothing there (A4).

## Advisories

- **A1. The count's rule is the pass's alone; three places say it of any laying.** `lay_for` — an export's laying — publishes before it lays (`wand_follow.rs:459`) and
  says the count that completes it with no look after (`:461-464`); its rows say laid from the pass's next look, which `lay_for` wakes (`:468`). No reader meets it
  today: the export's callback reads the count alone, and the row's percentage needs `done < of` (`masks.rs:277`). But `src/libs/kt-engine/CLAUDE.md:584` says "a
  test that waits for `progress()` may read the store and `mask_state` at once"; D9.9 (`design.md:620-623`) and row 1254's fixed cell say "the count that completes a
  laying is said once a fresh look has published the rows' states". A test written to the note against an export's count is red a moment too soon — 1254's second
  stage, by the book. **Fix, in words:** "the pass's laying" in the note and in D9.9; in the row's fixed cell "of the pass — an export's `lay_for` publishes before it
  lays", as its lesson's last clause already says. **Or in code, when a test needs it:** the same eight lines after `drop(lane)` in `lay_for`. One clause more: the pass's
  completing count is said after the lane is let go (`:1149`, `:1156`) — an export that takes the lane in between has its count overwritten once, a blink of the row's
  percentage; said before the `drop`, it cannot be.
- **A2. A span the source cuts short: the pass parks, the row does not rest.** After `Laid::Failed` the key is in the set and the pass parks — 1252's first two
  symptoms, cured. The third stands: the count never reaches `of`, so the row keeps "Tracking its region: N %" and asks to be drawn again every 250 ms for as long as the
  build stands (`src/apps/kt-app/src/masks.rs:277-281`) — at rest, under a word that is not true and with no cause named (the owner's rule 35, `src/apps/kt-app/CLAUDE.md:436`).
  The lines are master's too (`master`, `masks.rs:277-280`): not of this change, and better than the spinning pass it replaces — but row 1252's symptom cell names that
  word and its fixed cell says "fixed". t4807 holds the state (not laid, no frame lost), not the word. **Fix:** in 1252's fixed cell the third symptom stays open, with
  a row from 1255 — what the row says when the pass gave a span up, and that it stops asking for repaints. The words are a decision to take with 3.2's idle check or
  after the stage.
- **A3. The idle tests hold no wand; the delta names a test that is not in the tree.** `src/apps/kt-app/src/idle_tests.rs` has no line that names one, and "Rest costs
  nothing" names `TEST t4626 (`src/apps/kt-app/src/idle_tests.rs`)` (`spec.md:58-62`) — `fn t4626` is nowhere in the tree (the scenario and the name are master's
  since stage 28, not of this sha). So "the idle tests … 9 of 9 with a device and 9 of 9 with Vulkan hidden" (row 1254) tells of the rest of the program. **Fix, in
  words now:** "the idle tests (no wand in them yet)" in that list; with 3.2: t4626 and the live `idle`.
- **A4. Under wine three passed by skip, not two.** `wf24-d885be5e.log`: 20 passed, 2 leaky (t4622, t100). t4627 and t4624b print their skip when run with
  `--no-capture` (`wf24-out-d885be5e.log`: "skipped: wgpu adapter unavailable … vulkan drivers/libraries could not be loaded", "t4627 skipped: no video device"). t4625
  returns at once through `no_device()` (`mask_tests.rs:781-783`; `layout_tests.rs:21-29` prints the same words and panics under `KT_REQUIRE_GPU=1`); the kt-app binary
  ran captured, so its line is not in the log — by reading. So 17 of 20 ran their bodies, and `wand_picture` composed nothing under wine. The design (`design.md:637-640`)
  and the tasks (`tasks.md:64-66`) name two tests. **Fix:** "t4625, t4627 and t4624b" in the two; and the stage's report says of 2.4 "under wine 17 of the
  filter's 20 ran; the instance's follow is unverified there". On `f4047457` nothing ran under wine: the fix's 33 added lines of `wand_follow.rs` are unrun on the
  Windows loader until the merged tree's run.
- **A5. The numbers of D9.4** (`design.md:448-462`, `tasks.md:69-71`): not a blocker. Owed before master in two halves. The heavy showcase on llvmpipe — measurable on this
  host; 3.2's live run stands on it, and its numbers go into D9.4 with it. A card's numbers — not measurable here: the owner's H23 row says "measured on llvmpipe; on a
  card not measured", so he knows what he checks. Whether the builder-cost guard counts the second renderer's build is the guard's own reading, where the guard runs.
- **A6. 3.2 and 3.3 before the finish run of stage 29** (point 5). What 3.3 owes by name: D9.7's line in What's new (`design.md:519-528` against `whats-new.md:53`); the
  H23 row in `docs/owner-checks.md`; C20 (`:42`) re-worded for a track's wand that stands still; F-MSK-010's verdict; the OTIO lost-list row. What 3.2 owes: t4626 and
  the live `idle` with the three wands.
- **A7. "As built (e)" says one of the plan's three things** (`tasks.md:55`; the plan at `:32-34`). Built, by reading: an inner span's order by the root ticks of the
  instance nearest the playhead (`Job.tl`, `wand_follow.rs:497`, made at `:355` through `ToRoot`, `:754`; `order`, `:833`) and an export's laying of a composition's
  missing spans whole (`owners` with a range, `:546-561`; `lay_for`, `:458`). Tested: neither — `lay_for`'s callers are the two export bodies (`src/libs/kt-engine/src/export.rs:492`,
  `:1185`) and t4624b exports a file's event. **Fix:** the two clauses in "As built (e)", and both under "Not verified" (`design.md:632-636`) until a case of 3.x
  reaches each — a render started right after a project with an instance's wand opens is the first thing a person meets there.
- **A8. One number of row 1254 is from a tree no commit holds.** "0 of 2400 on the tree with orch d5eb26c1 merged (`fs-w24-race-fix.log`)" (`docs/found-defects.md:475`):
  the branch holds orch `59e51cac` (`3dc6b452`), `d5eb26c1` is no ancestor of `f4047457`, and the fix came onto the branch by a cherry-pick (`00c27bbc`, the reflog).
  **Fix:** "a working tree with d5eb26c1 merged, not a commit" in the row; and the run that counts for orch is the one on the merged tree — `binary(wand_follow)`,
  t4808, t4625.

## Not verified — what a run alone tells

- The runs themselves: I ran none. The 12, the 884, the 9 and 9, the 2520 and the 2400 are the author's logs, read.
- Everything on a device that is not this host's llvmpipe: t4627's pixel and the agreement of the pass's picture with the live one; the pass's time on the heavy
  showcase and on a card; the cost of a `VideoRenderer` per build on the pass's thread; the builder-cost guard's count.
- Under wine: the fix, and the instance's follow (A4). On the Windows loader: the door's first run is the CI's `windows-picture` job at the owner's push of master.
- An export's laying of a composition's span; the order of an inner span by the nearest instance (A7); the pass at rest with a following wand (3.2); the row's word
  on a cut-short span as a person sees it (A2).
