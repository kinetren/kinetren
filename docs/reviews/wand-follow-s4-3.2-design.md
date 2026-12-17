# Review: wand-follow 2.4 (S3b) — the three questions of the plan, answered before the design delta is written (features-slow, `follow-ups-s28` at 91ba89ada15b344959fccd92a176832f02735a09, on orch 7276dfa1)

Reviewer: spec. Scope: read only, nothing built or run. The change's files on the branch (design D3, D4, D7, D8; tasks;
the delta in `video-fx`), the pass (`src/libs/kt-engine/src/wand_follow.rs`), the store (`wand_paths.rs`), the engine's
doors (`src/libs/kt-gpu/src/engine.rs`, `lib.rs`), the warp (`src/libs/kt-model/src/warp.rs`), the owner's words
(kkt-26.12.05 line 27 = H23; `docs/user-feedback.md` of 2026-12-05), the checklist (10, 16, 33, 34), the catalogues, and
the test numbers in the tree. No design delta exists yet, so there is no verdict on a sha: below are the three choices,
each with its reason and what the design must say, then the class, the tests and the words of 3.3.

**The three answers, in one line each.**
1. The executor: a sibling of the offline engine of its own — yes, as the author proposes; six lines the design owes it.
2. `plan_key` in the path key is NOT kt-gpu's `plan_key()`: it is the composition's content identity —
   `instance_content` (`video.rs:512-523`) plus the identities of the media the composition reads — in the place of a
   file's identity; the path stays a function of the owner's own time, as a file's path is.
3. Time-warp: the second — material time, no readback — and it is right for the whole class as it exists; the delta's
   requirement and its scenario must be rewritten for it.

One idea carries all three: **a composition is a source.** D3 already says "the media identity … or the sub-plan key for
a composition". Its identity is its content; its frames are composed instead of decoded; everything else — the spans,
the key's shape, the reader, the warp's map — stays as it is for a file. The plan's text differs from this in three
places (a path per timeline frame; `plan_key`; the composed output for a time-warped event); each is corrected below.

## 1. Which executor composes for the pass

**A sibling of the offline engine of its own** — a fourth state on the offline device, beside `OFFLINE`, `SIDE` and
`FRONT` (`src/libs/kt-gpu/src/lib.rs:207-211`, `:234-241`): the same `Compiled` (the pipelines), its own frame state
and lock. Why not the others:

- not the display engine: its queue is the person's;
- not `SIDE` itself (cells, reel strips, posters): the pass's many small frames, each ending in a readback, would
  churn the memo the cells' scenes are kept in, and a cell would wait a pass frame while a poster made the pass wait
  its whole composite;
- not a device of its own: on a software adapter every engine that is not an export's compiles a shadow
  (`engine.rs:1628`; row 1199) — a fourth device would double the LLVM work of a machine without a card for nothing.

What the design must say:

1. **One door for the picture.** The live plan reads a sub-composite through `wand_read` (`engine.rs:3521-3560`:
   the sub-plan's jobs composed in a submission of their own, reduced to the analysis size by area means, read back and
   waited for; private to the engine today). The pass must read through the same construction — one function both
   call — so that the picture the path is laid on is the picture the region is found in.
2. **At which size, and why it agrees.** The plan says "in the analysis size". Then say: positions are carried in the
   owner's normalized space; the pass's picture may differ from the live one by resampling only, never by geometry;
   t4627's "within one analysis pixel" is the check that the two agree.
3. **What composes a sub-plan.** A renderer over the composition with sources of the pass's own (invariant 5): files
   through the opener, generators and titles built, a nested composition by its plan. Walk it; a source inside the
   composition that the pass cannot open is `unfollowed` with a reason (the row's greyed switch, rule 33), never a
   silent key.
4. **What yields.** The thread as today (`Class::Background`, `Want::Background`, `wand_follow.rs:555-559`), the vote of
   `background-during-play` when it lands (D4), and on the device: one composite and one readback, then a look at the
   stop and the build — per frame, not per block of 32 (`lay` checks `keep_going` per block today, `:503`).
5. **The exit.** `park_offline_engine` parks `SIDE`, `FRONT` and `OFFLINE` (`lib.rs:254-257`: a frame on the device at
   exit kills the process under llvmpipe). The pass's engine joins that list; `offline_warming` needs nothing (one
   `Compiled`).
6. **Who hands it.** kt-app and kt-cli through ONE function in kt-gpu, as they hand the opener today
   (`copies_ui.rs:125`, `kt-cli/src/main.rs:1126`, `:1250`). The plan keeps "no executor" for "CLI, tests": the CLI
   must not stay there — its file equals the app's (invariant 7), and it can hand the same engine. The reason stays
   for a test that hands none.

## 2. What `plan_key` means in the path key

**Not the `plan_key` of the code.** kt-gpu's `plan_key(plan)` (`engine.rs:4943-4947`) is the memo key of ONE moment:
`moment_key` (each layer's leaf — the frame's source key —, the masks and the geometry evaluated at this frame,
`moment_key.rs:10-16`, `:119-122`) mixed with the run forms' revision. Taken as the path key it fails three ways:
per frame it is another key, so no span has one; taken at the reference frame it sees the composition at that moment
only — a layer moved at the composition's second second leaves the key, and the path stays stale over the rest of
the span, silently; and the run forms' revision re-lays the whole span with no change of picture.

**What it is:** the composition's identity, where a file's identity stands in `path_key` (`wand_paths.rs:139-158`):

- `instance_content(project, seq, &instance.overrides)` (`video.rs:512-523`) over `content_hash` (`:525-538`,
  `hash_reel` `:581-622`): a hash of the reel's clips, tracks, transitions, morphers, cameras, published handles,
  raster and fps, a nested reel by its own revision; memoized inside a build (`revisions_scope`). It is what the
  nest's leaf keys and the GPU plans already stand on, it is durable (a function of the model's content, equal in the
  next process — t4628's "survives a restart"), and it over-keys a little, as those do (an audio clip moved inside the
  composition re-lays the path): the precedent is accepted; say so in a sentence.
- **plus the identities of the media the composition reads**, recursively. `hash_reel` hashes clips, not the media
  table: a file relinked inside the composition keeps the hash while the picture changes. The pass opens those
  sources (`idents`), so their identities are at hand.
- **plus nothing of the instance's timing.** The path is a function of the owner's own time: one sample per frame step
  of the instance's linear time (the animation axis, `clip_material_at` — the tick the reader already asks with,
  `video.rs:2657`, `:2959`), the reference at the seed's key on that axis. Two instances share one path as two
  events of one file do; an instance moved or retimed reads it through its time map. So D8.1's "the path is kept per
  timeline frame" becomes "per frame of the owner's own time", and the step is the project grid's, as today.
- not in the key, as today: the seed, the tolerance, the space, the step, `FOLLOW_REV` (they are `path_key`'s already),
  the moment, the run forms' revision.

**The test of the key** (one number, t4635 or t4802): an edit inside the composition re-lays (a layer moved; a file
relinked; a nested composition edited); an edit beside does not (another event on the root; the instance moved);
two instances read one path; the key is equal after the project is loaded again.

## 3. A time-warped event: the composed output, or material time

**Material time — the author's choice is right, and for the whole class as it exists.**

- What warps time today: two plugins of the Time stretch category, "Slowed" and "Slowed+Reverb"
  (`src/plugins/fx-audio-modulation/src/lib.rs:1482-1487`, `:1524-1526`), by a declaration (`TimeWarp { rate_row,
  frames_row }`, `kt-plugin-api/src/lib.rs:1049-1057`): the HOST's warp machinery reads the rate row and picks or
  blends the video frame; the plugin alters no pixel. So the output frame is the source's frame at the mapped time —
  exact with the frame row on "nearest", and with it on "blend" a mix of two adjacent source frames: the seed on the
  pair's first frame is within one source frame's motion of the second.
- It is the better tracker too: the path per source frame is a step of one source frame — smaller motion a step at
  speed above one, no repeated frames below — and it is the FILE's path: the same key as an unwarped event of that
  file, nothing new in the key.
- What it takes (four lines, all in the engine):
  1. **One mapping for three asks.** The seed's key at the click, the pass's spans and the reader's sample all use the
     frame's own material tick — by `clip_frame_keys` (`video.rs:796`), the function that picks the picture. Today the
     reader asks with the linear position (`video.rs:2649-2662` names the two questions itself: "which frame to
     show — the warp map; where we are on the animation axis — the ruler"; `:2959` asks `seed_at` with the ruler's),
     which is the frame's tick only without a warp.
  2. The material window of a warped event is the warp's span (`ClipWarp::span()`, min and max from `source_in`,
     `warp.rs:879-882`), not `material_range` (`wand_paths.rs:85-91`, linear).
  3. A frame's tick is floored to the grid, as `material_range` floors its ends.
  4. The rule the choice stands on, said in the design and in the `TimeWarp` declaration's doc: a plugin that declares
     a time warp hands its video to the host's map and alters no pixel. The day one warps time AND pixels, it goes by
     the composed picture, as a composition does.
- So: `Unfollowed::TimeWarp` goes; t4628's assertions change — no composite and no readback at all (the counter stays
  where it was), the path under the file's key, shared with an unwarped event of the file, alive after a restart; one
  case with the frame row on "blend".
- The delta must be rewritten with it: the requirement says "on an event whose effect chain warps time, in the event's
  own composed output at the timeline frames (one sub-composite and one readback per frame of the pass, the path keyed
  by the plan's key)" (`openspec/changes/wand-follow/specs/video-fx/spec.md:54-56`), and the scenario "A composition
  instance and a time-warped event follow" (`:63-66`) promises both through the composed output. Split it in two, each
  with its TEST line: the instance through its composed picture (t4627, the key test); the warped event in its
  source's frames (t4628). The delta is not in the main spec yet, so it can be edited freely.

## The class — who reads a composed picture, and who reads the path

By grep at the tip, every place the store is handed to (`set_wand_paths` or `wand: Some(paths)`) — the list of the
plan names seven; the tree has more:

| Reader | Where | In the plan's list |
|---|---|---|
| the preview's renderer | `kt-engine/src/player.rs:4342` | yes (the live plan) |
| the export's renderer, after `follow_wands` | `kt-engine/src/export.rs:493` | yes |
| effect cells | `kt-app/src/fx_thumbs.rs:832` | yes |
| the reel strip and a poster | `kt-app/src/reel_preview.rs:846` | yes |
| the welcome screen's posters | `kt-app/src/welcome.rs:1076` | yes (a poster) |
| the effect editor's preview | `kt-app/src/fx_editor.rs:451` | **no** |
| the key analysis window | `kt-app/src/key_analyze.rs:210` | **no** |
| the morpher editor's preview | `kt-app/src/morpher_editor.rs:335` | **no** |
| the transition editor's preview | `kt-app/src/transition_editor.rs:137` | **no** |
| the mask overlay's paused path | `kt-app/src/maskctl.rs:410-426` | **no** (a reader of paths) |
| Save frame and a frame hold: through the export body | `kt-app/src/save_frame.rs:744-760`, `frame_hold.rs:145` | yes, under export |
| kt-cli | `kt-cli/src/main.rs:1126`, `:1250` | yes |

All of them read the player's store and lay nothing; the four editors were added after D4's walk and are not in it.
Each is "reads the store, lays nothing; an unknown path is an incomplete frame" — add the four lines and the overlay's
to D4's list (and D8's), and say that each gets a composition's path as it gets a file's, with no change of its own.
The composed picture itself has one door: every executor that resolves a nest with a wand goes through
`resolve_chain` → `wand_read` (`engine.rs:3981-4003`), whatever engine it is.

**H23's bar** (kkt-26.12.05 line 27: "нормальный magic wand который работает в реальном времени… ты пользователю
предлагаешь каждый кадр выделять? или ты не доделал другой режим где маска автоматическая";
`docs/user-feedback.md:3161`): automatic, and following as the picture plays. The path is a cache laid behind the
play, so the person meets the first pass: the preview holds its last picture under Loading for a moment whose path
is not laid, and the row says how far the pass is. For a composition that pass is slower than for a file (a composite
and a readback a frame). The design owes the number (the heavy showcase: the pass's time a frame) and the sentence
of what the person sees when the playhead outruns it; the idle check (3.2) must take the instance's wand, the case
that can leak work at rest.

## The tests' plan

- **Numbers, by the tree at the tip.** t4627 and t4628 are free; t4629 exists — the author's own test of the unfollowed
  publication (`kt-engine/tests/wand_follow.rs`), to be rewritten; t4626 is promised to 3.2 and absent;
  t4630 and t4632 are other changes', t4631 and t4633 this change's; t4635–t4639 are free. So the key test is t4635
  (it keeps the change's engine tests together) or t4802 (the block given since 2026-12-16): one of them, by the
  orchestrator's book, never both.
- **Red first.** t4627 and t4628 are red on the code before by construction (today both owners are `unfollowed`:
  `followed_file`, `wand_follow.rs:402-412`); the tasks say it in a line, as 2.2 does.
- **What each holds.** t4627: the instance — the three frames within one analysis pixel, one readback a pass frame
  (a counter beside `wand_reads()`), the path under the composition's key. t4628: the warped event — the same three
  frames, no composite and no readback, under the file's key, shared with an unwarped event, alive after a restart;
  the blend case. t4629: unfollowed only without an executor (a test that hands none); a track's wand reads nothing.
  The key test: the four cases of §2. kt-app t4625: the composition case flips — the switch on, the progress and
  "Lost at" as for a file; its scenario has its PATH (`spec.md:45`).
- **The rules.** Waits by `kt_time::test_deadline()`; the tests that need a device skip with their reason and fail
  under `KT_REQUIRE_GPU=1` (t4627 composes, t4628 does not: it runs wherever a decoder does); each scenario its
  `TEST` line with the path; a UI scenario its `PATH` line — the third scenario's "(before 2.4 lands) … the instance's
  switch is greyed" (`spec.md:69-70`) goes with 2.4. "Rest costs nothing" (`:48-51`) gains the instance's wand.

## 3.3 — the words against the rules and the catalogues

What holds: the switch's name is the catalogue's ("Track its region", `en.toml:2301`); "Lost at {0}" (`:2304`) in the
error style with the click (rule 16); the track's sentence is `follow_track_still`'s (`:2308`); the last sentence is
D3's.

To change:

1. **"an event with a speed effect"** names nothing the person can find: the effects are "Slowed" and "Slowed+Reverb"
   of the Time stretch category. Write "an event with a time-stretch effect (Slowed, Slowed+Reverb)" — or the
   category's name alone.
2. **Rule 34, and the owner's class of kkt-26.12.05 ("a long job says its progress and what holds it")**: one clause
   for the first pass — the row says "Tracking its region: N %" while it works, and a moment not tracked yet holds
   Loading (H23's "in real time" is met by the cache after the first pass; the text must not promise the first one).
3. **The hint's words.** The text says "off, the region stays where you put it"; the hint says "off — every point
   stands where it was put" (`en.toml:2302`). One wording for one thing.
4. **Rule 10** is not touched: the line speaks of the row and the click, and of no second hint place. Keep it so.
5. **The card** (`docs/features/masks/shapes/wand-follows-the-picture.md`): `status: done` and `tests: […]` are
   right once 3.2 and 3.3 are in; its Cons line "On a track or composition it needs the sub-composite read back on
   every frame of the pass" is stale on both counts (a track never follows, D8; a time-warped event reads nothing
   back, §3) — rewrite it with the verdict.
6. **The owner's row.** `docs/owner-checks.md` numbers its rows C20, C22, C25… — there is no H-numbered row; C20
   (`:42`, 2026-12-01) is the wand's and asks of a TRACK's wand what D8 made still. The new row cites H23 in its text
   and asks what the person sees: the wand on an event, on a composition's instance, on a slowed event; the first
   play (Loading or not), the row's progress, the second lap; the trace folder.

## Read on the way, on this branch (not a verdict)

- **1047, keep-first: I do not disagree.** On Windows a file a process has loaded is mapped until the process ends,
  so a removal can only fail or half-fail; removing nothing and naming what is in the way is rule 16's form. Two
  questions for its review: what becomes of the copy just downloaded when the rename is refused (kept where, used by
  the next Download, or downloaded again), and which folder the next start takes — the one that appeared, so the
  fresh copy is never used; the window should say both.
- **The folder requirement now differs from its archived delta.** The branch rewrote "A folder the program removes is
  let go first" in the MAIN spec (`openspec/specs/media-index/spec.md`, A3 as the code is) and added a PATH line to
  its scenario; the archived delta of `win-paths-folders`
  (`openspec/changes/archive/2026-12-15-win-paths-folders/specs/media-index/spec.md`) kept the old words. "A synced
  delta must equal the main spec's text": make them equal — the same words in the archived delta, or the rewrite as a
  MODIFIED delta of a small change. From an export of the branch: `openspec validate --all --strict` is 91 of 91.

## Not verified

- Everything that only a run tells: the pass's time a frame on the heavy showcase, the idle check, t4627's pixel, the
  agreement of the pass's picture with the live one at the analysis size.
- How a sub-plan is built for the composition alone, at a tick and a size, without the preview's renderer and cache:
  the door exists for the nest inside the root's builder; whether it can be asked for the composition alone was not
  read. The design names it. (It does, at 545a6d26: D9.1, "How the sub-plan is built" — the nest's construction lifted
  out of `layer_src` into one function that `layer_src` and the pass call.)

## The design delta at 545a6d26 — features-slow, `follow-ups-s28` (2026-12-17)

Scope: `git diff 91ba89ad..545a6d26` on the branch: the design's revision 2 (D3, D4, D8 corrected in place; D9.1–D9.7
added), the delta of `video-fx` rewritten, tasks 2.4, 3.2 and 3.3, the card's Cons line; and the change
`ffmpeg-download-keep-first` (found-defects 1047) with its answers to the two questions. Read only; nothing built.
From an export: `openspec validate --all --strict` is 92 of 92. The archived delta of `win-paths-folders` equals the
main spec's text again (it did not at 91ba89ad). A trial merge with orch (`ebf1fad8`) conflicts in
`docs/found-defects.md` only: orch's row 854 beside the branch's rows 852 and 1049 — keep both.

**Verdict: НЕ merge-ok 545a6d26a34de0e37749dd36169048232c4aa44a — wand-follow 2.4 as a design; one finding, small
(F1); with it in the delta and the tasks, builds are allowed.** The design takes the three answers whole — the
sibling of the offline engine with its six lines (D9.1), the composition's identity for the key (D9.2), the source's
frames for a time-stretched event (D9.3), the eleven readers (D9.5), the tests and their numbers (D9.6), the words of
3.3 (D9.7) — and the delta says each. One thing is new in it beyond the answers, and it is put to this review: a wand
on an event INSIDE a composition follows there as on the root.

### F1 (blocks "builds allowed"; small) — the inner event's clause is promised and walked, but has no scenario and no test

- The delta's requirement says "an event inside a composition follows there as it does on the root"
  (`openspec/changes/wand-follow/specs/video-fx/spec.md:60`); D9.1 walks it ("The composition's own events are events":
  the pass walks the compositions' clips, recursively; the sub-plan reads the store); the class table has its row;
  task 2.4(b) has the code ("the sub-plan reads the store and the pass walks the composition's own clips").
- No scenario of the delta and no test of D9.6 or of the task's list holds it. It is new behaviour with code of its
  own: `for_spans` and `span_keys` (`wand_follow.rs:364-391`, `:453-459`) walk the root's clips only today, and the
  sub-plan's `PlanCtx` gets no paths (`video.rs:2798`; the doc of `set_wand_paths`, `:1823`: "until wand-follow S3b").
- **The line is right**, and I want it in 2.4: it is the class — "a wand follows wherever its masks have time: on every
  event, of every kind" (D8.1), and the owner's "a problem is a class". An event inside a composition is an event.
- **What to add**: a fifth scenario with its TEST line, and the test in the task's list under "Red first":
  - *An event's wand follows inside a composition as on the root.* WHEN the disc's file event lies inside a
    composition with a wand seeded on the disc at frame 30 of the event's own material time, and an instance of the
    composition stands on the root; the pass runs. THEN at the instance's frames 0, 30 and 59 the region covers the
    disc within one analysis pixel; the pass composes no sub-composite and reads nothing back; the path is the file's —
    the key an event of that file on the root has. TEST t4636 (`src/libs/kt-engine/tests/wand_follow.rs`; free — t4635
    is the key's). Red on the code before by construction: the sub-plan gets no paths today.

### Advisories

- A1. **An instance under a time-stretch effect.** The requirement's three clauses (`spec.md:55-60`) do not say which
  one holds for it. By D9 the answer is one sentence: its source is the composition, so D9.3's map applies to the
  composed picture — the path is sampled on the owner's own time grid, as a file's is, and the effect only changes
  which grid tick a root frame reads. Say it in the requirement and in D9.2–D9.3, and give it one case (in t4627).
- A2. **An inner span's place in the pass.** An inner event's grid is its composition's (`s.fps`, R.62), while the
  pass's step, the order's `Job.tl` (the loop region first, then nearest the playhead, `wand_follow.rs:463-470`) and
  `lay_for`'s range are the root's time. Say how an inner span gets its root ticks (through the instance's map; a
  composition used by two instances: the nearest) — or that inner spans are ordered after the root's and an export
  lays them all.
- A3. **The pass's renderer.** D9.1: "the pass holds a `VideoRenderer` of the project per build" — a second renderer
  per published build, under the Background class. The measurement of 2.4 names it ("the composites it adds" and the
  builds it adds), and says whether the builder-cost guard (row 364) counts it.
- A4. **The catalogues.** Two `Unfollowed` reasons remain and need their keys: `follow_off_composition` changes its
  words (a source inside the composition the pass cannot open), a key for "no executor", and `follow_off_warp` goes.
  Task 2.4 does not name i18n ×5; 3.1b's did.
- A5. **Laziness.** `wand_engine()` is `offline_engine()`'s sibling: where the offline engine was not opened yet, the
  ask opens it — its core's compile, and a shadow on a software adapter (what row 1187 is about). Ask for the executor
  at the first composition's wand to lay, not at every start; kt-cli's export of a project without such a wand opens
  nothing new. One sentence in D9.1's "Who hands it".
- A6. The What's new line's "00:12:05": copy the row's own format (with frames, if it shows them).

### What holds, checked

- D9.1: the sibling, the one door (`VideoGpuExec::wand_picture` → `resolve_plan` → `wand_read`), the nest's
  construction lifted out of `layer_src` into one function both call, sources of the pass's own, what yields per frame,
  `park_offline_engine`, kt-cli handing the same engine (invariant 7).
- D9.2: `instance_content` + the media identities; nothing of the instance's timing; the three ways kt-gpu's
  `plan_key` fails.
- D9.3: the four lines; the scenario's rate at −1; the blend case; `Unfollowed::TimeWarp` goes.
- D9.5, D9.6, D9.7: the eleven readers; the numbers (t4627, t4628, t4635 free by the tree; t4629 this change's;
  t4802 taken by keep-first); the What's new line as corrected; "Rest costs nothing" with the instance's wand.
- The first scenario's PATH lines are where a person walks; t4626 is promised and absent.

**Verdict: merge-ok 545a6d26a34de0e37749dd36169048232c4aa44a — `ffmpeg-download-keep-first` as a design (1047);
builds are allowed for it; two advisories.**

- The two questions are answered in D4 (`design.md:59-76`): the copy just downloaded goes with its archive — an
  attempt leaves no trace, and it is neither kept nor used; the next start takes the folder that appeared, whole.
  Before the fix the next start took the half-emptied one (five DLLs, no licence, no avdevice, avfilter, postproc).
- The deltas are additions only: by script, nothing of the main specs' text is removed; `media-index` gains two
  sentences and one scenario (t4802), `ui-reach` one sentence and one scenario with its PATH (t4802). The class walk
  found row 1250 (`remove_stale` takes a live download's files after ten minutes of network silence).
- The button's words are the catalogues': `rescan` is «Искать снова», «Buscar de nuevo», "重新查找", «إعادة البحث»
  (`ru.toml:1811`, the others at the same line). t4802 red first; the 160-character limit is kept (en 154, es 158).

- B1. Row 1250 is the same class left open: "the program removes what another copy of the program may hold". Its
  verdict names two ways (ask the system about the pid; an owner lock as the untitled cache folder's, 1044). If the
  owner lock of `Folder::release_owner` is reusable here, it is one fix for both members; if not, the row's first way
  is small. Either way it stays a row — not this change's blocker.
- B2. D2: the line says of the appeared folder "is used". The judge of that folder is the Rescan: say in one
  sentence that a folder of the pin's name which is not a whole download is the loader's answer after the press, as
  any other folder is.

### Read on the way: the orchestrator's 22d87c66 (`ffmpeg-test.sh` runs the job without the shadow)

merge-ok. The comment is true by reading: every engine of the job that is not an export's takes a shadow on the
image's software device (`engine.rs:1627-1628`); the stands saw no fault in 64 runs without it; the job then says
nothing of a shadowed engine's closing, and row 1187 is to name that. **The missing guard (row 854) is not a
blocker**: what it would guard is loud, not silent — a dropped line makes the job red again, and row 854 says so in
its own words. The guard with the cure, as the row plans it. One line for the comment: the switch is read by every
process of the job, so a test of the shadow itself skips with its reason (t4552).

### Not verified

- The job with the switch off: whether it is green, and whether the fault needs the shadow at all — the run tells.
- Everything of 2.4 that only a build and a run tell (the first section's list stands).
- keep-first on Windows: the refusal of a removal was never run (the change's own words, `design.md:104-105`).


## Re-check: 90b4964ad758a5dfc28362a1516517fbbd913fb5 — 2.4's design re-worked (features-slow, inside `23c44268`) — 2026-12-17

**merge-ok 90b4964ad758a5dfc28362a1516517fbbd913fb5 — wand-follow 2.4 as a design; builds are allowed for 2.4's code.**
Scope: `git diff 545a6d26..90b4964a` — the design's D9.1–D9.8, the delta of `video-fx`, tasks 2.4/3.2/3.3, keep-first's
design (B1, B2). From an export of `23c44268`: `openspec validate --all --strict` is 93 of 93.

- **F1 is closed as asked.** The delta's fifth scenario of the second requirement — "An event's wand follows inside a
  composition as on the root" — with its `TEST t4636 (`src/libs/kt-engine/tests/wand_follow.rs`)`
  (`openspec/changes/wand-follow/specs/video-fx/spec.md:80-83`). Task 2.4 has it under "Red first": t4627, t4628 and
  t4636 "are red on the code before by construction … shown so, then green", t4636's clause "no composite and no
  readback, the file's key". The number is free on the tree.
- **A1–A6 are taken, each where it belongs:** A1 — D9.2–D9.3: a composition is a source, so an instance under a
  time-stretch effect follows in its source's frames; the requirement has the scenario for the time-stretched event
  (t4628) and t4627 carries the case "the instance under Slowed reads the same path". A2 — D9.1 (`design.md:345-346`)
  and task 2.4(e): an inner span is keyed and laid on its composition's grid and ordered by the root ticks of the
  instance nearest the playhead; an export lays the missing spans. A3 — D9.4 (`:450`) and the task's measurement: the
  composites the pass adds and the builds the second renderer adds, and whether the builder-cost guard counts it. A4 —
  task 2.4(f): i18n ×5, `follow_off_composition` reworded, `follow_off_warp` gone, `follow_off_executor` new (D9.7).
  A5 — D9.1 (`:369`): `wand_engine()` is lazy, asked when a following wand on a composition is first to lay. A6 —
  D9.7: the row's own format with the frames, "00:12:05.200 F06" (`:513`, `:545`).
- D9.8 says what the revision rejected, in its place.

**What the code's review will look for**, by the task's own words: the red of t4627, t4628 and t4636 on the code before,
shown; the class walk in the code as in D9.1 and D9.5 — the eleven readers, and no fourth editor left; kt-app t4625's
composition case flipped with its PATH; t4627 skipping with its reason where there is no device and red under
`KT_REQUIRE_GPU=1`; the waits bounded by `kt_time::test_deadline()`; D9.4's numbers measured on the heavy showcase and
written into the row; What's new's line for the wand's follow — the gap named at the stage's close — in 3.3.

Not verified: everything of 2.4 that only a build and a run tell; the code is not written.
