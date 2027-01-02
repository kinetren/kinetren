# Review: wand-follow-s5 4b200441 — the live half of task 3.2: the pass's counters, `showcase --wands`, the cure of found-defects 1266, the scenario `idle_wands` (features-slow; twelve commits on orch `00276697`) — 2026-12-23, 19:12

Reviewer: spec. Scope: the order of 22:21 (its sixth item) and of 22:47 — delivered as `bd3a151a` at 23:58 and read that night; the tip `4b200441` = `bd3a151a` +
`17983edf` (row 1269 explained by number) + `a041ac88` (the orchestrator's W1: the three counters in words) + `4b200441` (`under_wine`'s doc). Twenty-five files,
+597/−52. A review by reading: every file of the twelve commits; the callers of `frame_tick`, `inner_tick`, `clip_inner_tick`, `own_tick`; the one reader of a path by a
moment; the class of row 1258 by grep; the wand's term in the five catalogues; D9.4's and row 1269's numbers by arithmetic. On a full export of the trial merge into orch
`c57a5a83` (clean, tree `0d6bd472`): the six guards rc 0, validate 79 of 79. Nothing was built or run.

**Verdict: merge-ok 4b200441.** The pass is made visible to the meter as D9.10 asks, and the meter's own code holds it by reading: `Meter.over` and `wait_quiet` diff
every key of the dump's `work` (`idle.py`), so the three counters and their `_ns` twins are in every hover check and every rest without a line of their own. The cure of
1266 is one rule for the pass and the plan, and by reading the two name a span by one tick on every path I walked — unwarped, warped, reversed, a reel with an fps of
its own; the class's second member is row 1267, open and ordered. W1 is taken in the tip. Six advisories, words and small moves.

## (1) What was checked

- **The counters** (`b7a9f8a9`, `d0707078`). Three kinds appended, `ALL` 21 long, `timed(w, n, d)` = `add` + nanoseconds (`work.rs:137-140`); nothing resets `TIMES`,
  nothing else writes it. `Compose::new` counts its renderer (`wand_follow.rs:946-951`); `lay` counts a block when it is laid (`:1056`, `:1084`). t4810 and t4812: no
  sleep, no clock but a `>=` — and their equalities on counters of the whole process hold one test a process (nextest), as the CI runs them. On the old tree both are
  compile-red — no such kind — and the reports say so.
- **`showcase --wands`** (`99522fea`): the event — the longest plain cut of a file on the root (`showcase.rs:780-785`); the instance — under the playhead at open, else
  the first (`:790-796`); the track's wand unkeyed (D8.2, `:804`). t4811 was red on the old rule with its final text — the commit quotes it.
- **kt-app** (`49244d73`): the dump's three `_ns` keys (`load_watch.rs:353-356`); the probe of the row's percentage only while it shows (`masks.rs:289-291`); row 1258 —
  the answer kept with its `Arc<Project>` and compared by identity (`fx_thumbs.rs:444-455`). **The class of 1258 walked by grep** (`as_ptr`, `as usize` of a pointer,
  `ptr::from_ref`, `addr_of`, `ptr::eq`): one other key by an address — `gen_ui.rs:276`, the address of a plugin's `Manifest`, a static of the process; and `graphs.rs:163`,
  an egui id. No other cache keyed by an address. Row 1259's memo is per wand (`maskctl.rs:504-513`).
- **The cure of 1266** (`8a5d2060`). `inner_tick` is `clip_inner_tick`'s rule for a model event: the continuous moment, floored to the reel's own grid when the reel has an
  fps (`video.rs:754-765`; `:680-691`). The plan's route — `own_tick`: the ruler's tick through `clip_timeline_at` (linear), then `clip_frame_keys`'s first
  (`video.rs:3081-3084`, `:824`); the pass's — the same `clip_timeline_at`, then `inner_tick` (`wand_follow.rs:644-649`). The reversed branch's `frame_step` is the
  timeline's grid on both sides; the warp is applied on both or on neither. **The callers:** `frame_tick` now serves events alone (`:647`) and `TickMap`'s nearest frame
  (`:748` — a row's time, not a path); the one reader of a path by a moment is the plan (`video.rs:3067`) — the overlay draws what the plan gave it (`maskctl.rs:903-904`).
  **The class's second member** — an event's wand inside a reel with an fps of its own — is row 1267, open, its cure ordered with a test first. t4825 was red on the old
  naming with its final text and green after, on the author's stand.
- **The scenario** (`1952bcc7`): in the set by `live-check.sh`'s rule; three steps, each with its check; the picture is held before the rest (`:88-91`, `:111`) — the
  lesson of g2 and g3; the pointer's loop has a limit (`:116`); `OURS` adds the pass's thread. The RED variant's red — by the program's own rest word — is in tasks 3.2.
- **The documents** (`ce250e53`, `bd3a151a`, `17983edf`): the delta — one requirement's text extended and one scenario added, with TEST; the scenario "Rest costs nothing"
  keeps its title, its THEN and PATH say the picture, its TEST line names `idle_wands`; no requirement or scenario removed. tasks 3.2 `[x]`, its "As built" tells the
  four runs. D9.11 carries the cure, its cost, who meets it, the class's other member. Rows 1258, 1259 (its first two things; the third is 1268, open), 1266 fixed;
  1267, 1268 open; 1269 explained. Tests t4810–t4812, t4825 are defined once and in no other change; t4817–t4824 (the C33 design's) stay free.
- **W1 taken** (`a041ac88`): three keys in the five catalogues, the three arms of `draw_load_section` (`app.rs:12816-12818`). The words use each catalogue's own term of
  the wand — «Волшебная палочка» (ru), «varita», «魔棒», «العصا» (by grep: no second term in any of the five). t125 and t128 are the commit's.
- **`under_wine`'s doc** (`4b200441`): a comment alone; its numbers are row 1351's.

## (2) The numbers

- **D9.4:** 873 ÷ 56 = 15.59 and 1105 ÷ 57 = 19.39 ms a frame; 70 ÷ 102 = 0.69 and 109 ÷ 102 = 1.07 — as written (15.6–19.4; 0.7–1.1).
- **Row 1269:** 228 960 ÷ 3 600 = 63.60 frames; [111600, 313200) = 201 600 ticks = 56.00 frames; [111600, 345600) = 234 000 = 65.00; 771 ÷ 56 = 13.8 ms; 682 ÷ 65 = 10.5 —
  as written. The count follows the time-stretch effect alone, and D9.4's cost a frame stands on it. Its probe was not kept, as the row says: the numbers are the author's.
- **A reading left as it stood, once:** the first run's 57 frames in 6005 ms — 105 ms a frame, on the INTRO instance at the program's opening; "not understood, not measured
  again" (D9.4). Named, not hidden; a run would tell (below).

## Advisories — words and small moves

- **A1. Two sentences were left stale by W1's cure.** `openspec/changes/wand-follow/design.md:719` (D9.10, "written before the code"): "In the Diagnostics window they
  stand by their own name, as the threads do beside them — no new word for a person while C33 waits." And `src/apps/kt-app/CLAUDE.md:17`: "in the Diagnostics window
  they stand by their own name, with no word of the catalogue." Since `a041ac88` both are false, and the second is in a crate's rules. → "they stand in three words of
  the catalogues (W1, 2026-12-23)". "While C33 waits" was never the owner's word: C33 (`docs/ktprompts/kkt-26.12.20.txt:33`) is of where a state is shown. In the same
  D9.10's "As built" (`design.md:728`): "beside each; In the Diagnostics window" → "in".
- **A2. Eleven messages of `idle_wands.py` are a failure's sentences, printed under "ok"** — the class the orchestrator cured in `00276697`. `kt_live.py`'s `expect`
  prints `ok   {what}` or `FAILURE {what}`; the template the file imports from writes assertions with the data (`idle.py:264-265`: "a pause runs nothing, ran {work}",
  "a pause records nothing in the trace"); the new file inverted them: `:90` "the preview shows no picture once the pass laid everything: the frame … is incomplete —
  "Loading…" over a black preview", `:95` "the pass followed nothing: …", `:106` "the instance's wand has no row with its switch", `:108` "the row shows a percentage
  under a pass that laid everything", `:111` "the preview lost its picture when the mask row opened", `:122`, `:124` "…caused {bad}", `:134` "a rest with three wands runs
  something, ran {work}", `:135` "…records something in the trace", `:143`, `:144`. The green log of g4 says, in eleven lines, the opposite of what happened — and a
  search of the log for "Loading…", "lost its picture" or "runs something" finds green lines. As the template: "the preview shows the frame under the playhead once the
  pass laid everything", "a rest with three wands runs nothing, ran {work}", … By the rule the scenario is re-run after the wording change.
- **A3. A block the pass fails is not counted.** `wand_follow.rs:1056-1084`: the block's frames are read (`:1057`) and stepped, and at the first frame the source does not
  give the function returns (`:1059`) before `timed` (`:1084`). For a span the source cuts short (rows 1252, 1255, 1265 — and a source that gives nothing at all) the
  pass reads and reads, and `wand_file_frames` stands at 0: the meter D9.10 was written for — "a meter that waits for 'nothing moves' would have called rest what was a
  pass mid-flight" — is blind on exactly that pass. Count before the return: `timed(work, the frames stepped, began.elapsed())`.
- **A4. The memo at the ninth wand.** `maskctl.rs:508-510`: at the ninth distinct key `clear()` drops the eight just built, and from then on every frame rebuilds them all —
  no better than before row 1259. One owner with nine wands on screen is rare; evict the oldest (`remove(0)`) instead of clearing, or say the limit in the comment.
- **A5.** `kt-time/src/lib.rs:36`: "the CI runner measured 3–15 % under the stand" — by the four pairs the commit gives, the stand is above the runner by 2.8–3.9 %
  (chorus), 12.3–14.6 % (tremolo) and 15.7–17.3 % (auto_pan): "3–17 %".
- **A6.** `showcase.rs:720` and `:802-804`: `--track-wand` gives the first video track a wand, and so does `--wands`; with both flags the track has two. Say in the
  usage that they are alternatives, or let `--wands` not add its track wand when `--track-wand` stands.
- Rows 1257–1259 still count six cells under five — the `|` of a closure inside their code (row 1261, open).

## Not verified — what a run would tell

- **t4825 judges where a video device stands** (`kt_gpu::testkit::no_gpu`): on the author's stand; under wine it skips, as t4627 does. Say in row 1266 where it ran.
- **The scenario under the finish run's load** — g4 was alone. The class of A2 is the one that made `render_cache` red at its first try under load.
- **The first run's 105 ms a frame** on the intro instance (D9.4): the opening's own work beside the pass, most likely; not measured.
- **An instance under a speed curve with a wand off its grid**: `refs_of` sends the key through the linear inverse and then the warp on both sides — consistent, and no
  test of the harness has a wand on a warped instance (t4825's is plain). Row 1267's test is the place to add it.
