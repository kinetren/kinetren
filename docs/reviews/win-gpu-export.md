# Review: win-gpu-export — the LLVM gate (found-defects 1187) and the Windows job's reds of GPU, export and math (1190–1195) — 370263b0229d5e5e0953d71e3b3dd5bf87013967 and 9eb6c3a20649306814444bc3f76ccb5ab320268a (mosh-sharp, on orch 448016a7)

Reviewer: spec. Scope: `git show 370263b0` (16 files, +668/−25) and `git show 9eb6c3a2` (21 files, +628/−31).
Read only; nothing built or run. The runs are mosh-sharp's and the orchestrator's (the host, lavapipe and no card:
kt-gpu 157 of 157; the class of the reader thread and the edited tests 193 of 193; the stand-in without a device: four
skips, four reds under `KT_REQUIRE_GPU=1`). Under wine and in the container: not run yet. From an export, no checkout:
`openspec validate --all --strict` is 93 of 93, and the three changes (`llvm-gate-1187`, `win-gpu-export-reds`,
`determinism-relaxed`) are valid one by one; each new requirement equals the main spec's text. Trial merges in memory:
with orch none, with `win-ui-reds` one line of `docs/guide/whats-new.md`. Line numbers are the tip's.

**Verdict: merge-ok 370263b0229d5e5e0953d71e3b3dd5bf87013967 — into orch now; into master after tasks 3.1–3.3 of
`llvm-gate-1187`.** No blocker; four advisories. The answer to (a) is below.

**Verdict: NOT merge-ok 9eb6c3a20649306814444bc3f76ccb5ab320268a — two blockers, both small to close (F1, F2); five
advisories (A5–A9).** The gate's commit is not held by them: it stands on its own. The wine run's result is not needed
for this verdict: both findings are by reading and hold on every system.

## Part 1 — 370263b0, the gate

### What holds

- **The gate** (`src/libs/kt-gpu/src/llvm_gate.rs:46-75`, its drop `:116-129`): one owner and a depth, a waiter
  re-checks after its wake, a panic lets the guard go. `gated` (`:34-38`) is true for a CPU adapter only: on a card
  nothing changes.
- **The lock order, by reading.** The gate is the last lock at every site: `KEPT` → the gate (`for_device` compiles
  under `KEPT`, `compiled.rs:325-343`, the pass at `:364`); the gl gate → the gate (`:857`, `engine.rs:2404-2413`);
  a compute slot → the gate (`compute.rs:404`); a frame's `inner` → the gate (`engine.rs:4182`, `compiled.rs:509`);
  `run_settled` drops its `runs` guard before `run_pipe` and takes it again after (`compiled.rs:614`). The holder
  takes none of ours: inside the gate there are wgpu calls and `holds` notes only.
- **No file under it**: `DiskCache::open` is before the pass, and `DiskCache` has no `Drop` that writes
  (`pipeline_cache.rs:79-89`).
- **The holder waits for no composing frame**: `wait_frames` before `warm_batch` (`compiled.rs:824-840`), after the
  compile in `compile_run` and `compile_shape` (`:889`, `:926`); `Compiled::compile` runs on a device nothing
  composes on yet.
- **`Compiled::drop`**: `drop_pass` is declared last (`compiled.rs:161-168`), so the pipelines and the shadow go
  inside it.
- **`cache_only`** (`compiled.rs:907`): a shadow moves no run form. t4552 holds it; t2515 asks its pair again while
  a shape compiles, bounded at sixteen pairs with the reason in the message (`tests/fused_runs.rs:371-379`).
- **The paper.** Row 1187 says the cause is a hypothesis and the stands are not run; the change stays active (3.1–3.3
  open); no What's new line before the stands (3.2). The delta is the main spec's new requirement, three scenarios,
  each with its TEST line. `src/libs/kt-gpu/AGENTS.md:234-241` has the writing rule. t4551 and t4552 are
  mosh-sharp's by its brief (the analysis proposed them), so they take nothing of mine.

### (a) May the gate be merged before the stands?

Not a blocker, for orch. The stands need the orch tree (the 24 GB target): the merge is how they run. On a card the
gate is off. On a CPU adapter it is a lock whose order I checked by reading, with a switch that takes it away. Row
1187 and the change already say what is not shown. Into master: after 3.1–3.3, and with the readings written before
the stands run (A1), so that "all green" is not read as "shown".

### Advisories

- A1. Write the stands' three readings into row 1187 before they run. (i) "as is" faults and "with the lock" does
  not: the gate holds. (ii) None faults (before the fix 16 runs of t4106 and 2 of t3998 under gdb were all green):
  the cause stays a hypothesis, the row says "not shown", and the gate stays as a protection with its cost named
  (A2). (iii) "With the lock" faults: the hypothesis is wrong, and the stack names the next user — a frame's first
  draw (the driver's variant compile, not gated by D7) or a device's drop. And say why t3998 and t4106 stand for
  the class: they are the two that faulted.
- A2. The gate's cost on a CPU adapter is not measured. Compiles that ran together now wait for one another: an
  export's engines (one a frame worker), three engines at a project's open; and a frame that needs a pipeline stands
  behind a compile (seconds on an empty cache). One number each, gate on and off (`KT_LLVM_GATE=0`), cold cache:
  the start of an export, the time to every engine at an open; and the longest "llvm gate" wait of a frame role from
  the trace. The stands are the place.
- A3. Two skips without the flag's teeth: `tests/llvm_gate.rs:21-24` and `:59-62` print "skipped: no wgpu adapter"
  and return, whatever `KT_REQUIRE_GPU` says (the class of 949 and of B2 in `win-ui-reds.md`). t4552's other two
  (`:64-67`, `:68-71`) are true reasons and may stay.
- A4. D3 says the holder may wait for "its own submission": `warm.rs:122` waits for all that stands before it on the
  queue. Say it as it is. And the gate has no queue (`llvm_gate.rs:57-63`): a frame may be passed over by a compile
  that comes later — rare, and the trace names the wait.

## Part 2 — 9eb6c3a2, the Windows reds

### What holds

- **1191, t4181 by class**: the periodic functions in ulps of 1.0 (`math.rs:39-45`), `pow` at 700 under wine and
  only there (`:49-53`), the rest two; the classes are asserted (`:162-164`). `kt_time::testing::under_wine()`
  (`src/libs/kt-time/src/lib.rs:36-54`): one read-only check, `false` on another system.
- **1192, t1980**: under wine every kind is printed and none is judged, and the test says so
  (`audio_fx_cost.rs:114`, `:131-134`).
- **1193, t3239**: the stand-ins on Linux, the rig's two texts everywhere (`dist_guard.rs:1434-1451`).
- **1195, t4622b**: it waits for the first player's store with `test_deadline()` (`wand_follow.rs:377-383`).
- **1194, mechanism (a)**: a reader whose frame failed is dropped before the miss is answered
  (`render_cache.rs:761-775`). The reader thread takes no lock of the store (`:712-780`). t3687, t3688, t3689
  (`:2454`, `:2500`, `:2533`) are red on the old code, and the walk of every place a segment's files are removed is
  in the design (D5).
- **The rows 1190–1195**: one mechanism each, and each says whose run it waits for.
- No interface is touched; the UI checklist does not apply, but for item 12, which F1 is about.

### F1 (blocks) — the callers walk of `sync` is missing, and the first caller is the displayed frame's thread

The design walks where a segment's files are removed and says of `sync`: "The wait is the reader thread's queue — a
decode long — and happens once per drop" (`openspec/changes/win-gpu-export-reds/design.md:101-103`). It does not say
who calls `sync`:

- `may_hold` (`src/libs/kt-engine/src/render_cache.rs:1236-1243`), on the displayed frame's thread
  (`src/libs/kt-engine/src/player.rs:2260-2272`, `restore_in_time`) — the function whose doc promises "the displayed
  frame asks nothing. No file is touched" (`render_cache.rs:1234-1235`);
- `contains` (`:453-456`) and `holds` (`:458-462`), `get` (`:488-489`, the reads lane), `make_room` (`:600`, the
  render-cache thread).

`sync` (`:412-434`) now does this for every segment in the folder's list: `forget`, a round trip to the reader thread
that waits for its answer with no bound (`:543-554`), and two `remove_file`. So after Delete, `cache clear` or the
cycle, the first lookup of a displayed frame waits on another thread once per dropped segment and removes two files
per segment. The doc of `indexed` was bent to fit ("no file is touched" became "no segment is opened", `:444-445`);
`may_hold`'s was left as it was.

- By the brief: "the class walk and the CALLERS walk are in the change's design, or it is a blocker".
- By the owner: checklist 12 — invalidation of caches is not done during playback.
- How big: `may_hold` returns before `sync` while a read stands (`:1238-1240`), so the reader thread is idle when a
  frame reaches it. The wait is short — a wake and a dropped handle a segment — plus the deletes, real on Windows for
  the files of the open readers (at most four, `READERS`, `:42`). It is bounded and rare, and it is on the one thread
  the whole design keeps off the disk (gpu-waits-named).

What to do:

1. A lookup forgets the index, as before, and hands the rest over without waiting: the reader thread drops the reader
   and removes the two files itself (a `Forget` that carries the paths and answers nobody). The waiting form stays
   where a thread removes the files itself right after (`drop_segment`, `make_room`). Or the heavy half goes to the
   render-cache thread.
2. `may_hold`'s "No file is touched" is true again, and `indexed`'s doc says what it did.
3. The callers walk in D5: a line per caller, with its thread.
4. A test: a reader whose `Drop` stands on a latch, one entry dropped by the folder; `may_hold` returns before the
   latch opens (red on this code by its deadline).

### F2 (blocks) — the skip believes the child's words alone

`no_video_device(stderr)` (`src/apps/kt-cli/tests/cli.rs:27-34`; used at `:249`, `:1731`, `:1767`) skips whenever the
child's stderr contains "no video device". kt-cli wraps EVERY error of making the context and the engine in those
words (`src/apps/kt-cli/src/main.rs:884`, `:1134`, `:1236`, `:1256`: `map_err(|e| format!("no video device: {e}"))`):
an adapter that is not there, and a device that is there and refuses a pipeline, an engine that fails for its own
reason. On a machine that has the device a defect behind those words is a skip — green — unless `KT_REQUIRE_GPU=1`
is set, which nobody sets on a developer's machine. The brief: "a skip that hides a defect on a machine that has the
device is a blocker".

What to do: skip only when the child refused AND the test's own process makes no engine —
`kt_gpu::testkit::no_gpu(kt_plugins_builtin::install)`, as t4624b does (`wand_follow.rs:320`, `testkit.rs:25-30`),
asked on the skip path only; kt-gpu is a dependency of kt-cli (`Cargo.toml:17`). Else fail with the child's words.

### (b) `determinism-relaxed`'s "two ulps"

Not a blocker of this branch. Nothing live says it: the main specs carry neither "two ulps" nor t4181 at the tip. The
old bound sits in that change's own files, untouched since 2026-12-01: `specs/audio-fx/spec.md:105` ("the results are
within two ulps"), `specs/export/spec.md:52`, `design.md:217`. They become the main spec at that change's archive, and
there they must read the classes (the periodic in ulps of 1.0; `pow` at 700 under wine) — or the main spec will promise
what t4181 no longer holds.

Who edits: the one who archives `determinism-relaxed`. That it is not forgotten: one unchecked task in its
`tasks.md` ("the deltas' 'two ulps' → t4181's classes, found-defects 1191") or a line in row 1191's verdict — added by
the orchestrator, or by this branch's fix commit if the orchestrator lets one branch write a line of another change's
tasks. This branch need not edit the deltas themselves.

### (c) The "found, not fixed" list

| Item | A row? | Whose |
|---|---|---|
| the UCRT of a real Windows (`pow` two ulps there by its documents) and the cost ratios of t1980 are not measured | **Yes, one open row.** Both rows 1191 and 1192 hold it as "not measured" inside "fixed". The CI's real `windows-latest` runner is not wine: there `under_wine()` is false and both tests judge | the job's (the stage): one run there answers both, and a red is the platform's truth |
| a segment the cache folder drops lets its reader go only at the store's next call | **Yes**: it is the rest of 1194 on Windows, and What's new says "at once" (A6) | this change's fix, with F1: the folder's drop tells the reader thread at once, or the row stays open with its window named |
| the gates do not cover a frame's first draw, the interface's pipeline, a device dropped without ours | No: named in row 1187 and in D2/D7 | 1187's stands: the next stack says |
| `window_frame::under_wine()` duplicates `kt_time::testing::under_wine()` | No: no person meets it | a cleanup owed to the next change that touches `window_frame.rs`; if the product is to call it, it moves out of `testing` in kt-time |
| the residual race in the pair t2515 | No: one recomposition after a shape's first ask is the design's (D5), and the test's retry is bounded and says why | — |

### Advisories

- A5. t4181's periodic unit loosens where it was not needed. An ulp of 1.0 is four ulps of a result in [0.5, 1) and
  eight in [0.25, 0.5): on glibc too, where two ulps of the result held. The smaller of the two measures
  (`min(ulps64(a, b), ulps_of_one(a, b))`) keeps the old floor where it was met and adds the absolute class near the
  zeros. And the test's name still says "two ulps" (`math.rs:90`).
- A6. What's new says "the file is gone at once". For a damaged segment and one evicted for room it is so; for
  Delete and the cycle the removal is finished at the store's next call (D5's own words). Make it true or say "by
  the program's next look at the cache".
- A7. The delta of `win-gpu-export-reds` holds the new requirement only. The five clauses written into the main
  specs' scenarios (export, ui-timeline, audio-fx, ui-reach, and video-plan's t2086) are not in it. At 3.2, the
  archive, carry them as MODIFIED requirements, as `win-ui-reds` did.
- A8. The merge: `docs/guide/whats-new.md` conflicts with `win-ui-reds` (two lines at the same place; the later
  branch keeps both, the newer first). Everything else auto-merges in memory. Rows: 1188 and 1189 are fx-graph's,
  1190–1195 mosh-sharp's, none twice.
- A9. t1980 under wine judges nothing and no flag makes it judge: right for a stand. Say in row 1192 what a real
  Windows runner does with it: there it is judged, and a red there is the platform's cost (the row of (c) takes the
  measurement).

## Not verified

- The host runs, check, clippy and `windows-test.sh --check`: mosh-sharp's. The wine run and the container's stands:
  not run.
- That the gate deadlocks nowhere a test does not reach (kt-app's preview on lavapipe with the gate on): by reading
  no; a whole-workspace run on the host would tell.
- Whether `DiskStore::open` at the next start indexes a segment whose files stayed (the folder's list is in memory,
  `src/libs/kt-media/src/cache_folder.rs:339`): not read.

## Re-check: 6071a6adcda331c58314f1d1f83a7e669852cbf2 — the fixes of F1 and F2, and the stands of 1187 (2026-12-17)

Scope: `git show 6071a6ad` (14 files, +311/−71), one commit on `2aff1a24`, the branch's merge of orch `8be2b311`.
Read only; nothing built or run. From an export: `openspec validate --all --strict` is 93 of 93; the delta of
`win-gpu-export-reds` in `video-plan` equals the main spec's text, its third scenario included. A trial merge with
orch in memory (orch is `246ac401` now): clean. Line numbers are 6071a6ad's.

On the branch, beyond the sha sent, are two commits I was not asked for: `7ce958fc` (03:28 — the stands read into
row 1187, the What's new line, rows 1198 and 1199, tasks 4.6 and 4.7, t4901's waits) and `80e81f65` (03:28 —
`llvm-gate-1187` archived). I read their rows, the What's new line, the tasks and the archive's shape on the way;
they are below under "The commits on the branch beyond the sha sent", as lines to change before they are merged —
not a verdict. A third came while this was written (`de592d49`): it is noted there too.

**Verdict: merge-ok 6071a6adcda331c58314f1d1f83a7e669852cbf2 — into orch now; the archive of `win-gpu-export-reds`
and master after the orchestrator's wine run on this sha.** F1 and F2 are closed by reading; no new blocker; three
advisories (A10–A12; A12 is already closed on the branch). The answers: (2) the table reads as (i) by its letter and
the gate may go to master — once the What's new line says what was shown, for the one on the branch says what no
file shows; (3) a row, yes — mosh-sharp's, 1199 as it is numbered — but its defect is the testkit's first: t3998's
shadow is made by the test, never by the product's export.

### F1 — closed

- `DiskStore::sync` (`src/libs/kt-engine/src/render_cache.rs:416-436`) takes the folder's list of the dropped
  (`:417`), removes each from the index under `ix` — let go at `:431` — and hands each over with its two paths
  (`:432-434`). No file is touched; nothing is waited for.
- `DiskStore::hand_over` (`:564-573`) takes `reader.lock()` to count the ask, hand it over and clone the sender
  (`:565-571`), then sends `ReadAsk::Forget { video, manifest: Some(manifest), reply: None }` (`:572`). `reply: None`:
  nothing to wait for. The thread (`:746-758`) drops the video's reader out of `open` (`:747`), removes the two
  files when `manifest` is given (`:750-753`), answers when `reply` is (`:754-756`).
- The waiting form `forget` (`:547-558`) has two callers, and both remove the files right after: `drop_segment`
  (`:575-584`, `forget` at `:578`) and `make_room` (`:588-621`, `forget` at `:609`). By grep: `self.forget(` at
  `:578` and `:609` only, `self.hand_over(` at `:433` only.
- The locks, by reading: no lock is taken that 9eb6c3a2 did not take, and the wait is gone from every lookup — `ix`
  is let go before `reader.lock()` is taken, `reader.lock()` is held for a clone only, the thread takes no lock of
  the store. A segment's name is never used twice (`begin`: a hash of the sequence, the process and the time,
  `:657-662`), so the thread's late removal cannot take a new segment's files.
- `may_hold` (`:1263-1270`) is "No file is touched" again (`:1261-1262`); `indexed` (`:446-452`).
- The callers walk is in the change's design: D5 (`openspec/changes/win-gpu-export-reds/design.md:87-130`) — the
  two forms (`:96-109`), the table of the removals (`:111-119`), and "Who asks, and from which thread"
  (`:124-130`): the displayed frame's thread (`:126`), the interface's (`:127`), the reads' lane and the
  render-ahead producer (`:128`), the render-cache thread (`:129`), whoever opens the store (`:130`).
- t4901 (`:2622-2670`): a reader whose `Drop` stands on a latch, the folder's `clear` (`:2641`), the two files
  rewritten as left (`:2642-2643`), the lookup on a thread of its own (`:2647-2651`). It asserts that the answer
  came while the reader stood (`:2661`), that nothing is held (`:2662`), that the reader was let go and the files
  were removed by the thread once the latch opened (`:2668-2669`). Red on the old code by its construction — the
  old `sync` waited once per dropped segment, so no answer could come before the latch — and seen red (task 4.1,
  row 1194). t3689 (`:2562`) asks the index first and then waits for the thread itself.
- The delta and the main spec carry the third scenario, "A lookup waits for nobody" (t4901), in the same words.

### F2 — closed

- `no_video_device` (`src/apps/kt-cli/tests/cli.rs:24-40`): the words alone are no skip — it asserts
  `kt_gpu::testkit::no_gpu(kt_plugins_builtin::install)` ("a defect hides behind the words", `:33-36`), asked on
  the skip path only, and `KT_REQUIRE_GPU=1` fails it (`:37`).
- t4900 (`:47-63`) holds the three cases: on a machine that has the device the words fail with both sentences
  (`:56-59`); without it they skip (`:60`); under the flag they fail (`:61`). Red on the first writing by its
  construction.
- A3's two skips fail under the flag now (`src/libs/kt-gpu/tests/llvm_gate.rs:23`, `:63`).

### The advisories of the first review

| | At 6071a6ad |
|---|---|
| A1 | The three readings are in row 1187, as written. The clock: the commit is 01:43:57, an hour into the stands (00:44–02:43) — the as-is arm had ended by then (01:38 at the latest), the arm that ships had not (02:05 at the earliest). The row's "written before they run" is "before they were read". |
| A2 | Measured on the branch (`7ce958fc`: row 1187, "THE GATE'S PRICE"; task 4.7): no price at an open within the noise, half a second at an export's start, the longest wait of a thread on a frame's path 1.61 s; one run each. The traces: not read by me. |
| A3, A4, A5, A6, A9 | Done: `llvm_gate.rs:23`, `:63`; the gate's D3; `periodic` (`src/libs/kt-plugin-api/tests/math.rs:50`) and t4181's name (`:98`); `docs/guide/whats-new.md:8` ("by the program's next look at the cache"); rows 1192 and 1196. |
| A7 | Stands for the archive (3.2): the five clauses as MODIFIED requirements. |
| A8 | Moot: `win-ui-reds` is in orch, and the trial merge is clean. |
| (b), (c) | `determinism-relaxed/tasks.md` 1.5 is added; rows 1196 and 1197 are written. |

### Advisories (new)

- A10. D5's table lacks one way into `get`: `Player::kept_picture` (`src/libs/kt-engine/src/player.rs:2227-2250`)
  calls `self.rc.store(display.info())?.get(..)` (`:2249`) on a poster job's thread — the reader is boxed by
  `kept_picture_reader` and `poster_picture_reader` (`:1062-1066`, `:1088-1092`; "to run OFF the UI thread",
  `:1058`) and the job holds it (`src/apps/kt-app/src/welcome.rs:297`). By the code it meets the hand-over only
  (`get` → `sync`, `render_cache.rs:491-492`) and the waiting form where its own read fails and the segment goes —
  a lane that waits for its read anyway. So the table's claim holds for it; add its line, that the walk be whole.
- A11. Name the second window on Windows, in D5 and in row 1197. After the hand-over, until the thread's turn, the
  two files are on the disk and in nobody's count: the index let their bytes go (`render_cache.rs:187`), and the
  folder did too — `remove_entry` lets a refused removal pass (`src/libs/kt-media/src/cache_folder.rs:896-920`)
  and `note_drop` forgets the entry (`:871-879`). The thread wakes on the ask (`render_cache.rs:539-540`), so the
  window is a queue of reads long; a `recount` inside it (`cache_folder.rs:962`) counts the entry again, and
  nothing tells the folder when the thread removes the files — the next recount does. Row 1197's own fix (the
  folder tells the store at once) closes both windows.
- A12. t4901's two waits were five seconds each (`:2652`, `:2664`). By the rule (`src/libs/kt-time/src/lib.rs:145-149`)
  they are hang guards: no number is promised to a lookup, and a longer wait makes the check stricter, never
  weaker — the old code's lookup never answers while the latch stands. The repo's own guard found it (t1671 red,
  `src/apps/kt-cli/tests/dist_guard.rs:1295`; task 4.6 on the branch), and `7ce958fc` makes both
  `kt_time::test_deadline()`: closed there.

### (2) The stands of 1187 — the table, and the gate's way to master

The table (`stands-1187/8be2b311-20261217-004358/summary.txt`; the folder nineteen seconds older counts no run — a
start that made nothing):

| arm | switches | t3998, ×4 | t4106, ×60 | wall |
|---|---|---|---|---|
| as is | `KT_LLVM_GATE=0 KT_GPU_SHADOW=run` | 0 faults, 5:48 a run | **2 faults** (runs 30, 39), 20 s | 43:21 |
| with the gate | neither — what the program runs | 0, 5:15 | 0, 17 s | 38:11 |
| no shadow | `KT_LLVM_GATE=0 KT_GPU_SHADOW=0` | 0, 2:42 | 0, 14 s | 25:48 |

It reads as (i) by its letter: the stand as is faults, the arm that ships does not. What the row and the What's new
line must keep straight:

1. **The user is named by the arms, not by a stack.** I read both fault files as the author did: 76 threads; the
   faulting one `pipeline-warm` (88) at `llvm::ilist_traits<llvm::MachineInstr>::addNodeToList`, the chain broken
   above frame 0; of the other 75 none has a frame in libLLVM, libvulkan, llvmpipe or wgpu; thread 1 in a syscall.
   By the design's own rule (`openspec/changes/llvm-gate-1187/design.md:146-148`: read the stacks for the second
   thread in these libraries) the stacks name nobody — the damage was done before the fault. The arms do: with the
   shadow's device per run two faults in 64 runs; with no shadow at all, none in 64.
2. **"The gate holds" is one half of what the shipped arm did.** Against "as is" it changed two things — the gate
   AND the shadow kept (`design.md:142-144`: "this change: the gate, the shadow kept") — and the arm without the
   gate is clean too. So the table shows that the configuration the program runs with did not fault in 64 runs;
   whether the gate or the kept shadow is what cures, it cannot say. Two arms would, each t4106 × 60, about twenty
   minutes of the lock: the gate with the shadow per run (which the author names in the row) and `KT_LLVM_GATE=0`
   alone — the kept shadow without the gate. Neither before master: the arm that ships is the one that stood.
3. **A ranking.** At the as-is rate (2 of 64) an arm with no cure is clean in 64 one time in eight ((62/64)^64 ≈
   0.13); the sixteen clean runs of t4106 before the fix are what that rate allows (0.60). The row says so at
   `7ce958fc`; its first words there say "FIXED, AND THE STANDS SHOWED IT" — let them carry the rank.
4. **Both faults are the finish run's second signature**, not its first: after `test result: ok` (17.33 s and
   16.84 s), in t4106, which has no export in it. t3998's mid-test fault (after 204 s) was not seen in twelve runs.

**To master: yes**, by a commit of documents — the arm the program runs with stood clean where as-is faulted; a
card pays nothing; the lock order was read in the first review; A2's price is in the row on the branch. On three
conditions, each a line of that commit:

- **The What's new line says only what was shown.** The line on the branch (`7ce958fc`, `docs/guide/whats-new.md:8`)
  says "the program could crash while closing after an export". No file shows an export: the two reproduced faults
  are at the close of a test of the persistent cache, and the first job's t3998 fault was mid-test. An export of
  the product has no shadow at all (`src/libs/kt-gpu/src/engine.rs:1506-1510`, `:1628`;
  `src/libs/kt-gpu/AGENTS.md:226`), so by the arms it is not where the fault was. A person on a machine without a
  card had the per-run shadow in the preview's engine (`src/apps/kt-app/src/app.rs:972`), the offline one
  (`src/libs/kt-gpu/src/lib.rs:197-198`) and kt-cli's (`src/apps/kt-cli/src/main.rs:1256`): "while closing" is the
  moment the files show. Task 3.2 in the archive repeats the same words.
- The row keeps "a ranking, not a proof" and its limit, as it does; its status says where it stands — "fixed as
  ranked, reopened by the next fault with its stack".
- The Why of the main spec's requirement (`openspec/specs/video-plan/spec.md:803-806`) reads as before the stands:
  "the shadow … was one of those users". The arms made it the one the fault needs — one clause there, at the
  archive. The delta is a pure move and equals the main spec's text.

### (3) The shadow's price — a row, and whose

Yes, a row: mosh-sharp's — the testkit and the shadow are kt-gpu's — and `7ce958fc` wrote it as 1199, in its
block. Its reading is off by one crate, and that is the row's real finding:

- t3998 has no player in it. It exports through `kt_engine::export_mp4_with_backends` with
  `kt_gpu::testkit::backends()` (`src/libs/kt-engine/tests/export_totals.rs:64-71`), and `backends()` opens "an
  engine of its own, as in the product" through `crate::test_engine()`
  (`src/libs/kt-gpu/src/testkit.rs:48-53`) — `GpuContext::new_headless()` and `GpuFxEngine::new`
  (`src/libs/kt-gpu/src/lib.rs:338-350`): an engine that is not an export's. The product's export engines are
  opened by `export_engine()` and `export_engines()` (`src/apps/kt-app/src/app.rs:13541`,
  `src/apps/kt-cli/src/main.rs:2257`, `:2399`; `lib.rs:190-191`, `:309`) — `new_for_export`, no shadow.
- So the 2.5 minutes are the test's: under the testkit an export's test opens engines with a shadow, which the
  product's export never has, and pays twice on lavapipe (t3998 2:42 → 5:15 kept, 5:48 per run; t4106 14 → 17 →
  20 s). The export tests measure a path the product does not take — and the first fault of 1187 (t3998,
  mid-test) was in a process the product never has: an export with shadows per run.
- The fix is the testkit's and small: `backends()` and `backends_many()` (`testkit.rs:50-59`) open as the product
  does, or the doc says why not. Its proof is the table's: with it t3998 on lavapipe returns toward 2:42.
- What stays open for the product, as the row says: on a machine without a card the preview's engine has the
  shadow (`new_kept`, `engine.rs:1515-1516`, `:1628`) and pays its compile at an open. A2 measured an open with
  the gate on and off; `KT_GPU_SHADOW=0` is a third switch of the same run, and would give the shadow's share of
  the 1.5 s. Whether the shadow is worth its compile where every compile is LLVM's work under the gate is the
  question of pipeline-prewarm D2b.

So row 1199: the defect first — the testkit's export engines are not the product's — and the cost second; not "a
process with the player in it".

### The commits on the branch beyond the sha sent (read on the way; not a verdict)

`7ce958fc`, `80e81f65` and — seen after this re-check was committed — `de592d49` are on `win-gpu-export` beyond
the sha sent. Of the first two I read rows 1187, 1198 and 1199, the What's new line, tasks 4.6 and 4.7 and the
archive's tasks, t4901's two waits, and the main spec's requirement. From an export of `80e81f65`:
`openspec validate --all --strict` is 92 of 92. To change before they are merged: the words of the What's new line
and of task 3.2 ("after an export"), of row 1199 and of row 1187's first words — (2) and (3) above. Two notes more:

- `7ce958fc` is not documents only: t4901's code changes (`render_cache.rs`, +4/−2). Task 4.6 names the class
  after it — the seven binaries 56 of 56, kt-plugin-api 1 of 1, kt-cli 74 of 74, `windows-test.sh --check` green —
  and not kt-engine's own lib tests, where t4901, t3689, t3688 and t3687 live (`render_cache.rs:2622`, `:2562`,
  `:2527`, `:2481`). Name that run: the test that changed is the one to see green.
- The archive of `llvm-gate-1187` (`80e81f65`) was committed before this answer; to accept it or hold it is the
  orchestrator's. Its shape is right: a pure move, the tasks ticked, the main spec as it was.
- `de592d49` archives `win-gpu-export-reds`, and its message reports the wine run this verdict waited for (the
  orchestrator's, 03:15, on 6071a6ad: 16 of 16). Its shape, by reading: from an export `openspec validate --all
  --strict` is 91 of 91; the six requirements of its deltas — the reader's, added; five modified — and the gate's
  equal the main specs' text; A7 is as asked (the five clauses as MODIFIED; the three skip clauses say F2's rule:
  `openspec/specs/export/spec.md`, `ui-timeline/spec.md`, `video-plan/spec.md`). For its own review, when sent:
  nextest marks t4900 and t2980 leaky under wine — a process that does not exit at once — and the message says
  what holds t4900's was not read. t4900 starts no child; read what holds its exit.

### Not verified

- The class of the reader thread and the edited tests, `windows-test.sh --check`, the wine run, A2's traces: the
  author's and the orchestrator's; by me none. The archive of `win-gpu-export-reds` waits for the wine run on
  6071a6ad, as the author says.
- That the two arms not run separate the two cures: not run.
- The rest of `7ce958fc`, `80e81f65` and `de592d49` — the gate's design D3 and D4 as rewritten, the canary, the
  build log, the wine run's own output: not read.

## The words of 1187 after the stage's finish run — 52fd41e1 (fx-graph, `job-without-shadow-1187`, on orch `ebf1fad8`), read with 22d87c66 (the orchestrator's lever) — 2026-12-17

Scope: documents only — row 1187 OPEN with its evidence (a)–(e) and the three things it names; row 1199's fix named
`testkit-export-engines`; the gate's What's new line removed; the Why of the gate's requirement
(`openspec/specs/video-plan/spec.md:803-813`) and the gate's bullet of `video-plan/design.md`. With it, the lever:
`src/scripts/ffmpeg-test.sh` passes `-e KT_GPU_SHADOW=0` (22d87c66), and the CI's `ffmpeg9` job runs the same script.
Read only. From an export: `openspec validate --all --strict` is 91 of 91; orch is an ancestor of the commit, so the
merge is a fast-forward.

**Verdict: merge-ok 52fd41e1126611f01e324ba886d56a534cacf50d — into orch.** No blocker; four advisories (A13–A16). With
it **22d87c66 merge-ok** — correcting a4fc66ec, which said the lever had no guard: it has one, and it is loud in the
other direction (A15).

### What holds

- **The evidence is the evidence.** (a) the job's two lines; (b) the kernel's two, verbatim — the same instruction
  (`0x122e6ca`, `48 89 46 18`: a write to `[rsi+0x18]` through `0x400000000`), the second signature twice; (c) the stands
  as a ranking; (d) the mechanism and the two tests' engines as I read them (`gen_event.rs:217-223`,
  `persistent_cache.rs:81-85`: both `test_engine()`); (e) the lever, with a literal place for the job's count.
- **The three things are named** as asked: what is left without a witness (a shadowed engine's closing on Mesa 23.2 /
  LLVM 15 — the container is `ubuntu:22.04` by digest, `src/packaging/Dockerfile:28-29`, so "the Ubuntu 22.04 stack"
  is right); the witness to come (a counted, non-gating stand of `kt-cli preview` closings after each finish); the size.
- **The size as numbers is better than my "sees nothing"**: at two per 1013 a stand of 300 expects 0.6 faults and sees
  none in 55 of 100 (e^−0.6 = 0.55), a stand of 1000 in 14 (e^−2 = 0.14); under 351 closings a clean stand is likelier
  than not. Checked.
- **What was written before the job is kept and marked**: the text of 01:43–02:46 stands below, with the three things it
  no longer holds named in front of it.
- The requirement itself is not touched; the archived change `llvm-gate-1187` is not edited (history); the What's new
  line is gone, not reworded.

### The three answers of 06:16, as they stand in the row

1. **The gate: kept through the stage, its promise gone.** The row and the Why say it did not cure; the removal is
   decided in a change of its own with the cure, by one job with `KT_LLVM_GATE=0` on a cured tree.
2. **The witness**: named (1)–(3).
3. **Two greens**: the orchestrator's (4) — the job on the lever's tree and the second finish run's. One correction,
   in A16.

### Advisories

- A13. **The Why of a requirement is not a place for a plan.** `spec.md:812-813`: "The gate stays until the end of the
  stage, and its removal is decided by a change of its own after the stage" is true this week and stale the next, in the
  one text meant to outlive the stage. Keep in the spec the finding — "with the gate merged the full job faulted twice:
  the gate did not cure 1187, and orders the compiles of a processor rasterizer until row 1187's cure keeps or removes
  it" — and let the row carry the dates and the plan. The design's bullet may keep them.
- A14. Row 1187 (d): "both `test_engine()`, the preview's engine with a shadow: the path the PRODUCT's preview has".
  The test engine is `GpuFxEngine::new` (`lib.rs:338-350`) — the OFFLINE engine's constructor; the preview's is
  `new_kept` (`engine.rs:1515-1516`). Say "an engine as the product's offline one, with a shadow; the preview's differs
  in its role only" — the reader who looks for `new_kept` in the testkit finds none.
- A15. **The lever's guard.** The row's (e) says "its missing guard is row 854", and I said at a4fc66ec that there was
  none. There is: t3686 (`src/apps/kt-cli/tests/dist_guard.rs:1845-1858`) reads every ` -e ` of `ffmpeg-test.sh` and
  `windows-test.sh` and fails on a variable its table does not name — which is how the first job on 22d87c66 went red,
  at its 55th test. So the lever's PRESENCE is held once `KT_GPU_SHADOW` is in the table; what then has no guard is the
  other direction (an entry whose variable no script sets any more). When row 854 is rewritten for that, rewrite the
  row 1187 (e) clause in the same commit: "held by t3686's table".
- A16. **Which two jobs are the two greens.** The job on 22d87c66 is red — by t3686, not by 1187. The row's literal
  place should say so in its own words (how many run, the one red and its reason, no SIGSEGV, none in the kernel's log
  since 06:28) and it is not the first green. The two are: the job after the entry is committed, and the second finish
  run's. Their trees differ by that entry (a test's table) and by documents; say it in the row, once, so "one tree" is
  not read more strictly than the fault cares.

### Not verified

- The job's own count and the kernel's log since 06:28: the orchestrator's; by me not read.
- Whether the fault needs the shadow: the job without it tells, and two jobs tell more.


## Re-check: 4a9618d4d86ab950e4805b84fa671c206aa48be0 (the orchestrator, on orch `d18cc1c6`) — A13–A16 done — 2026-12-17

**Verdict: merge-ok 4a9618d4d86ab950e4805b84fa671c206aa48be0 — it is in orch.** One residue (A17).

- A13 done: the Why of the requirement (`openspec/specs/video-plan/spec.md:803-812`) and the design's paragraph keep the
  conclusion — "with the gate merged the full job faulted twice — the gate did not cure 1187" — and name no date, sha
  or plan; "the row says" where the plan lives.
- A14 done: row 1187 (d) — `test_engine()` is the constructor of the product's offline engine (`GpuFxEngine::new`,
  `lib.rs:338-350`; the preview's is `new_kept`, `engine.rs:1515-1516`).
- A15 done: t3686's table names `KT_GPU_SHADOW` with its reason (`src/apps/kt-cli/tests/dist_guard.rs:1816`; the key
  is matched exactly, `:1824`); row 854 is rewritten — the lever is kept by the guard, the reverse check is what the
  table lacks, and the entry leaves with the lever; (e) of row 1187 says the same.
- A16 done and the count is in (e). **Verified by me this time:** the job's own log
  (`/tmp/kt-handover/ff9-job-noshadow-22d87c66.log`) — `Summary [1180.079s] 1013 tests run: 1012 passed (15 slow), 1
  failed, 5 skipped`, no line with SIGSEGV, its one `FAIL` t3686 at the 55th test (`dist_guard.rs:1857`); the kernel's
  log since 06:28 has no entry at all (the two of 05:09 and 05:14 are there); t3686 alone on that tree 1 of 1
  (`t3686-after-lever.log`). From an export: `openspec validate --all --strict` is 91 of 91.
- A17. One status word is left in the Why: "(found-defects: OPEN)". The row says OPEN; the spec need only name the row.
- The first of the two counted jobs was running when this was written (`ff9-job-noshadow-d18cc1c6.log`, on `d18cc1c6`):
  not read. It ended `1013 tests run: 1012 passed (15 slow), 1 failed, 5 skipped` in 1229 s — its one red t2151's
  SIGSEGV: the first "green" is not one (the section below).

## The lever is not a cure: the FFmpeg 9 test image on Ubuntu 24.04 — cae6abd7, with its fix 37901d32 (the orchestrator, on orch) — 2026-12-17

**Verdict: NOT merge-ok cae6abd7b13003d662af76045884597d68ffc366 — read with 37901d3239346ddcde1f12d05f2e5678ee02a0db, which is right and does not touch the blocker. One blocker: a number.**

**B1 — the test target does not compile.** `src/apps/kt-cli/tests/dist_guard.rs:295` declares `let cases: [(&str, Break,
&str); 7]` and the literal from `:296` to `:347` holds nine elements (stage, base-by-digest, noble-base-by-digest,
hash-check, headers-pin, make-target, ci-job, expected-major, shipped). **The job's log says it:** the image on
`37901d32` was built and named at 07:28, then `error[E0308]: mismatched types` at `apps/kt-cli/tests/dist_guard.rs:295:43`
— "expected an array with a size of 7, found one with a size of 9", rustc's own suggestion `; 9]`; `could not compile
kt-cli (test "dist_guard")`, `exit 101`, finished 07:28:51 (`ff9-job-noble-37901d32.log:5316-5341`). No test ran. Change
the `7` to `9`; the image is built and waits in Docker, so the next job goes straight to the compile.

**The finding the commit stands on, by my reading.** The second job without the shadow
(`ff9-job-noshadow-d18cc1c6.log:337`, `SIGSEGV [ 23.505s] ( 281/1013)` after the test's `ok`; the kernel at 07:01:30, comm
`t2151_t2705_the`, the instruction `0x122e6ca` of libLLVM-15, the address `400000018`): with the lever 0 and 1 in two jobs,
without it 2 and 2. The shadow is one user of LLVM among others. The comm is the test's name, fifteen characters: the
thread is the test's own or one it made without a name — not `pipeline-warm`; which one, only a stack says.

**Checked and fine**

- `src/scripts/ffmpeg-test.sh` is its text before the lever: `git diff 22d87c66^ orch-26-11-01 --
  src/scripts/ffmpeg-test.sh` prints nothing. No `KT_GPU_SHADOW` is left in `src/scripts`, kt-cli's tests, the workflows
  or the Makefile; t3686's entry is gone with it.
- `base`'s instruction lines are not touched (`src/packaging/Dockerfile:33-49`): the two diffs change the header's comment
  (`:18-19`), add one global ARG (`:30-32`), add the stage (`:84-102`) and change one FROM (`:104`). `linux` is still the
  last stage (`:139`).
- The three steps of `base-noble` (`:92-102`: the apt line, the ENV pair, rustup) are `base`'s (`:34-49`), character for
  character; both `ARG RUST_TOOLCHAIN` lines read 1.97.1 (`:34`, `:92`).
- `37901d32` is right about its cause: a FROM line can use only an ARG declared before the first FROM.
  `ff9-job-noble-cae6abd7.log` has `failed to parse stage name "ubuntu:24.04@"`.
- The versions, from the image's own build (`ff9-job-noble-37901d32.log:817`, `:804`, `:998`): `mesa-vulkan-drivers
  25.2.8-0ubuntu0.24.04.5`, `libllvm20 1:20.1.2-0ubuntu1~24.04.3`, `libc-bin 2.39-0ubuntu8.13` — the host's Mesa and LLVM,
  as the correction says. What I wrote at 07:2x of "Mesa 24.2 / LLVM 18" and of Launchpad 2072335 I withdraw: the premise
  of the image is the host's months on these versions, not a report of another function.
- dist-check (`src/scripts/dist-check.py:135-147`): the two FROM patterns (`:139`) and the two ARG patterns (`:141`) match
  the four lines; the first `ARG RUST_TOOLCHAIN` is `pinned` and each later one is compared with it (`:144-147`); the
  stage is read under the new FROM (`check_ffmpeg_test`). `--check` was green on the tree by the orchestrator's run.
- The three cases of t866 stand under the right test (`dist_guard.rs:296-317`); t835 and t860 need no change. The commit
  message and the message to me say "t835": the number is t866's.
- The digest: asked of Docker Hub at 07:1x — an OCI image index of Ubuntu 24.04, linux/amd64 among twelve; the tags
  `24.04` and `noble` return it.

**The cost, weighed (asked with `37901d32`).** The Dockerfile's hash is the key of four caches
(`.github/workflows/ci.yml:208`, `234`, `289`, `316`). Two — the `ffmpeg-test` image and its target — would build cold
anyway: the stage's base changed. The other two — the `windows-cross` image and its target — build cold for nothing, once,
at the first CI run after the merge; then the keys are stable. No cheaper key exists: a `restore-keys` fallback would hand
a stale image to a run whose Dockerfile did change. The price is accepted, and where the file's own comment puts such
changes (`Dockerfile:22-29`: a quiet window) — the stage's merge is that window, not a release's. That the Windows
stages' layers stay cached locally the orchestrator's trial then showed: `docker build --target windows` on the changed
file, every step CACHED (their run, by their word; I run no build). The instruction lines of `base`, `windows-cross` and
`windows` are unchanged, and a global ARG that no stage reads does not enter their cache keys.

**Advisories**

- **A18, the guard was green on a tree whose image did not build.** The two new checks look for the FROM line and the ARG
  line anywhere in the file (`dist-check.py:138-142`); that an ARG a FROM uses stands BEFORE the first FROM is not looked
  at — the one thing that went wrong today. One comparison (`df.index(f"ARG {arg}=") < df.index("\nFROM ")`) and a case
  in t866 (`noble-arg-after-first-from`: the ARG line moved below `FROM … AS base`). The build says it loudly, so an
  advisory.
- **A19, two branches of the new check have no copy.** `no `ARG …=sha256:<64 hex digits>`` (`:141-142`) and `ARG
  RUST_TOOLCHAIN differs between the bases` (`:144-147`) are reached by no case; the file's practice is one copy per
  class. Two more: `noble-digest-arg` (the ARG line deleted) and `toolchains-differ` (the second changed to 1.97.2).
- **A20, a sentence ahead of its job.** `Dockerfile:85`: the noble image "has not the fault of 22.04's" was written
  before a job on it ended. The host's months on the same versions are its support; a green job on the image is its
  proof — keep the sentence with the job's count in row 1187, or change the three together if the job faults.

**For the words' sha (`ffmpeg9-image-noble-1187`), what I will look for**

- A delta of `distribution`: `openspec/specs/distribution/spec.md:11-12` names "base Ubuntu 22.04, glibc 2.35" for the
  one file — the release stages' base, by digest, and `ffmpeg-test` alone on 24.04; `:236-246`, the `ffmpeg-test`
  requirement — its base and the Why (found-defects 1187); the lists of copies at `:34-44` (t835's) and `:264-267`
  (t866's: two copies more, the bases by digest).
- `openspec/specs/video-plan/design.md:435` says the FFmpeg 9 job runs without the shadow (`KT_GPU_SHADOW=0` in
  `ffmpeg-test.sh`): false from this commit. `video-plan/spec.md:803-812`: A17.
- Row 1187: the lever's two counts (0 and 1); the image by its versions; what the job on noble proves and does not; the
  thread's comm (above); "the 22.04 family" shown on Mesa 23.2 / LLVM 15 only (Debian 12's pair is Mesa 22.3 / LLVM 14,
  not run); the job on glibc 2.39 and not on 2.35; the image of every count by name
  (`kinetren-build:ffmpeg-test-22.04` = `7193c304daa7`, 2026-12-09 — the witness stand's); the two greens counted
  afresh on the new image; the target dir the two images share (`ffmpeg-test.sh:48`: the noble job's compile began
  with one crate, `kt-cli` — the rest was built in the 22.04 image); the four CI caches keyed by the Dockerfile
  (`.github/workflows/ci.yml:208`, `234`, `289`, `316`); and `README.md:157-162` — its oldest line, which the CI stops
  running: one sentence to the owner in the stage's report.
- `docs/reviews/found-defects-1187-analysis.md`, which the row cites by path, is in no tree of orch or master: it is on
  `claude/spec-engine-be18cf-r61` (b95c4391). Name the branch, or bring the file.

### Re-check: d349ed8f260ade8f61bea46952bd49a8a89166f2 — B1 closed — 2026-12-17

**merge-ok d349ed8f260ade8f61bea46952bd49a8a89166f2.** One line: `src/apps/kt-cli/tests/dist_guard.rs:295` reads `9` now,
as rustc counted (`expected an array with a size of 7, found one with a size of 9`), and the hunk sits in t866. Its
subject says "t835" again: the number is t866's — the words can say so once. With it the three commits stand as sent:
`37901d32` merge-ok on its own, `cae6abd7` merge-ok through `37901d32` and `d349ed8f`. A18–A20 are open.

**The job on the image, from `d349ed8f` (the orchestrator's run, 07:33–07:35) — read by me.**
`/tmp/kt-handover/ff9-job-noble-d349ed8f.log:1066`: `Summary [ 257.474s] 1013 tests run: 1013 passed, 5 skipped`, exit 0,
finished 07:35:07; no SIGSEGV and no FAIL line; `journalctl -k` since 07:29 has no segfault. Every step of the image is
CACHED (the image built from `37901d32`); only kt-cli compiled — the other binaries are the 22.04 image's, through the
target dir the two images share. So the first green on the new image says: the suite, built on 22.04 but for kt-cli, run
on Mesa 25.2.8 / LLVM 20.1.2 with the shadow — no fault in one job of 1013. The first of the two greens; the second is
the finish run's job. A ranking, as ever: one clean job.

### Re-check: 5aa85231d1ee523f86bed25c7a82822223c5a987 and 0a8b52889f9ac1aaec9f768da5e82f8309436be4 — A18 and A19 done; the documents — 2026-12-17

**merge-ok 5aa85231d1ee523f86bed25c7a82822223c5a987. merge-ok 0a8b52889f9ac1aaec9f768da5e82f8309436be4.**

- A18 done: `src/scripts/dist-check.py:139-147` finds the first line that starts with `FROM` (`^FROM\s`, `re.M`) and,
  for each of the two bases, the first `^ARG <name>=`; an ARG at or after it is an error with its message. The tree of
  `cae6abd7` fails it by reading: its ARG stood at `:88`, its first FROM at `:30` — and that tree's guard was green,
  which is the new case's red on the old code.
- A19 done, and one more besides: t866 has twelve cases (`src/apps/kt-cli/tests/dist_guard.rs:295`; the three new ones
  `:318-341`). Each breaks what its message names — the ARG line moved below `FROM … AS base`, the digest turned into
  `sha256:latest…`, the second toolchain turned to 1.97.2 — and each expected text is the guard's own, compared letter
  by letter. The run on that tree, read by me (`/tmp/kt-handover/t866-cases-run.log:8-14`): `4 tests run: 4 passed` —
  t3686, t834, t835, t866.
- A20 closed as it stood: the comment keeps its sentence; the job's count is the row's to carry.
- `0a8b5288`: the analysis file on orch is byte for byte `b95c4391`'s (9547 bytes; the two blobs differ in nothing).
  `docs/orchestrator.md`'s four rules are today's, each of which I saw happen; the stage's paragraph's numbers are the
  logs': the Windows job under wine `2815 tests run: 2815 passed (12 leaky), 20 skipped` (`win-job.log:3137`); the
  noble job 1013 of 1013 in 257 s; t2151 in 2.262 s against 23.5 s with its fault, t663 in 2.208 s against 22.109 s,
  t3444 in 2.302 s against 20.530 s (`ff9-job-noble-d349ed8f.log:323`, `:452`, `:610`;
  `ff9-job-noshadow-d18cc1c6.log:488`, `:649`); master `d83b48d6`.
- **A21, where the five container cases live.** They are the build container's — the requirement "One build container,
  described by a committed file", whose scenario lists t835's copies (`openspec/specs/distribution/spec.md:34-44`) —
  and they sit in t866, the FFmpeg 9 test, whose scenario lists its own (`:264-267`). Moving them now costs a run for
  nothing; so the delta of `distribution` names them where they are, in the list of t866's copies, with a clause saying
  that the container's bases are guarded there. The commit subjects say "t835" for the same reason: by the spec's
  division the classes are t835's.
- **A22, the kernel's log names a comm, not always a thread of ours.** The new rule in `docs/orchestrator.md` gives
  `pipeline-warm` as the thread; the third fault's line named `t2151_t2705_the` — fifteen characters of the test's
  name, the comm of a thread that has none of its own (the test's own, or one it made). One clause in the rule, so the
  next reader does not take the test's name for the main thread.

## The paper of the image — fx-graph's 634a3716 (branch `ffmpeg9-image-noble-1187`, on orch's `5aa85231` by two merges); A22 done on orch (`fefe4dfe`) — 2026-12-17

**Verdict: merge-ok 634a3716c7c7f0da530af1782ac81ee9f06733aa — into orch; then the second finish run.** No blocker; the
advisories below are words, none of them for the run.

**Checked and fine**

- The change `ffmpeg9-image-noble`, archived in the branch: its delta of `distribution` is word for word the main
  spec's (by my script, on an export of the tree: both requirements EQUAL); `openspec validate --all --strict` in the
  export: 91 of 91; a trial merge with orch's tip (`git merge-tree`) is clean.
- "One build container, described by a committed file" (`openspec/specs/distribution/spec.md:10-33`) says what the
  Dockerfile and the guard do: two bases, both by digest, each digest before the first FROM, one pin; t834's THEN
  (`:37-39`) lists the four things `check_container` checks (`src/scripts/dist-check.py:135-152`). No release image on
  the second base: the Windows stages' `FROM base` is `check_windows`'s (`:322-331`), the test stage's is t866's
  `shipped`.
- "FFmpeg 9 on Linux is proven against a pinned source build" (`:247-276`): the stage on `base-noble`; its Why carries
  the history and names the row.
- t866's scenario (`:283-286`) names the five copies by their tags — A21's first half; t835's list is untouched.
- Row 1187: the comm of the thread, as it reads ("the test's own or one it made without a name … not 'the main thread'
  either"); the family shown on Mesa 23.2 / LLVM 15 alone and Debian 12's pair named as never run; glibc 2.39; every
  count is of the 22.04 image by name; two greens anew, the first written in and a place left for the second; the job
  on `37901d32` counted as neither; the target directory the images share and the stand's own; the four caches; the
  cure after the stage. Its numbers are the logs' — 1180 s, 1229 s, 257 s, `281/1013`, the kernel's line of 07:01:30
  letter for letter.
- Rows 853 and 854: 853's guard is in, named by commit and by case, with A3 still open; 854 stays open for the reverse
  check and says that this time the entry left by care, not by a test — right.
- `openspec/specs/video-plan/spec.md:803-813`: A17 done, no status word in the Why; `design.md` — the lever's sentence
  is gone.
- The README is not touched, and the tasks say why. The citation kkt-26.12.09 K3 is the owner's rule that a stage green
  while the CI is red is a defect of the stage check (`docs/user-feedback.md:3214-3216`) — and from this tree the
  stage's job and the CI's run one image again.
- `fefe4dfe`: A22 done — the rule says a thread without a name of its own is printed under the process's.

**Advisories**

- **A21, the second half.** The five copies are listed in t866's scenario; that the container's bases are guarded THERE,
  and not in t835's list where the requirement's own scenario ("The guard catches each class of drift", `:45`) would
  put them, is said nowhere. One clause in t866's WHEN or in the first requirement: "…the build container's bases,
  guarded by t866 because the second base came with this stage".
- **A23, versions the recipe does not pin.** `spec.md:16`, "the 24.04 image carries Mesa 25.2.8 / LLVM 20.1.2", is true
  of the image built on 2026-12-17: the digest pins the base image, and apt takes noble-updates' version of the day —
  the next cold build may carry another pair, and a count in row 1187 would then be of another stack with no change
  in the tree. In the requirement keep "Ubuntu 24.04 by digest" and leave the pair to the row and the design; and make
  the job's first lines print the pair (`dpkg-query -W mesa-vulkan-drivers libllvm20` before `cargo nextest run`,
  `src/scripts/ffmpeg-test.sh:52`), so that every count names its stack.
- **A24, "without the fault".** `spec.md:249-250` ("a software Vulkan without the fault of 22.04's"), `:32` (the Why),
  `video-plan/spec.md:812` ("a stack without the fault"), the Dockerfile's comment (`:85`): the evidence is one job in
  the image and the host's months on the same versions — D4 says it right ("a fact, not a proof"). "Where no such
  fault was seen (found-defects 1187)" carries the same thing and stays true if one comes. In the same Why "07:01:"
  (`:811`) is a time without a date: "once" is enough, the row has the hour.
- **A25, two counts in the design do not agree.** `design.md:12-14` of the change: "faulted … three times in three
  full jobs — t663 and t3444 …, t2151" — the list is three faults in two jobs with the gate, and the run of 2026-12-09
  (t3998, t4106), where the row starts, is not in it; "the address `400000018` both times it was read" — on
  2026-12-17 it was read three times. The proposal's "red four times in five" counts the lever's first job, red by
  t3686 alone — that one is right. Proposed: "three times in two full jobs with the gate — … — at one instruction of
  libLLVM-15, the address `400000018` each time the kernel's log was read; the run of 2026-12-09, before the gate, is
  where row 1187 starts". And D5's last sentence (`:64`), "the keys are all the same key": "all four keys carry the
  Dockerfile's hash".
- **A26, how the kept image is built again.** Row 1187 (3) keeps `kinetren-build:ffmpeg-test-22.04` = `7193c304daa7`
  "on the orchestrator's machine only": a prune of Docker's images takes the witness with it, and nothing in the tree
  builds that image from now on. One clause in the row: "to build it again, the Dockerfile of the tree before the move —
  `git archive d18cc1c6 src/packaging | tar -x -C "$(mktemp -d)"`, then from that folder `docker build --network=host
  --target ffmpeg-test -t kinetren-build:ffmpeg-test-22.04 -f packaging/Dockerfile packaging`".
- **A27, the design's sentence that stayed.** `openspec/specs/distribution/design.md:23`, "the one build container
  (Ubuntu 22.04, glibc 2.35, …)": one file with two bases now — "(the release stages on Ubuntu 22.04, glibc 2.35; the
  FFmpeg 9 test stage alone on Ubuntu 24.04 — found-defects 1187; the Rust toolchain pinned by `ARG RUST_TOOLCHAIN`)".
  A delta moves requirements; a design moves by hand.

### Re-check: the advisories closed — e012f0a48b89d23cd08ce09b696afd2449e8fdea (the orchestrator's), ba80d4341232254f85e530cc4a24439bb97ce7c4 (fx-graph's), the merge 56984cccf0922734114354898e1174c6aa238c5c — 2026-12-17

**merge-ok e012f0a48b89d23cd08ce09b696afd2449e8fdea. merge-ok ba80d4341232254f85e530cc4a24439bb97ce7c4.** A21–A27
done; one advisory more, and it is mine to own (A28).

- **A23, the pair printed (`src/scripts/ffmpeg-test.sh:55`).** The container's command is `bash -c '…' bash` followed by
  the nextest arguments, so `"$@"` inside is what it was: `-p kt-ffmpeg … --no-fail-fast` and the caller's filter. The
  escapes are right: inside the single quotes `\$` reaches the inner shell, whose double quotes turn it into a literal
  `$` for dpkg-query's `${Depends}`, `${Package}`, `${Version}`. `heavy.sh` hands its arguments on as they came
  (`exec "$@"`, `-- "$@"`, `src/scripts/heavy.sh:123-148`). `|| true` keeps a missing package from failing the job.
  The two tests that read this script's text are not touched by the new line: t3685 looks at the first command and at
  the lines with `docker run` (`dist_guard.rs:1813-1837`), t3686 at every ` -e ` (`:1886-1894`) — the new line has
  none. The Dockerfile's comment (`src/packaging/Dockerfile:84-88`) says what was seen and that apt takes the day's
  pair — A24 there; a comment moves no layer, and the image stays as built.
- **ba80d434.** On an export of the merged tree: the archived delta is word for word the main spec's (my script: both
  requirements EQUAL); `openspec validate --all --strict` 91 of 91 and no WARN or ERROR line; no merge marker in the
  specs, the row, the scripts or the Dockerfile. A21: "The bases are guarded by t866 (…), not by the guard's general
  list: the second base came with the FFmpeg 9 stage" (`openspec/specs/distribution/spec.md:16`). A23: the pair is
  out of the requirement, "Ubuntu 24.04 by digest" and "glibc 2.39" stay. A24: "where no such fault was seen" in both
  requirements, in the Why, in `video-plan`'s spec and design, and "once" for "07:01". A25: the design's count — "three
  times in two full jobs with the gate … the address `400000018` each time the kernel's log was read that day (three
  times); the run of 2026-12-09, before the gate (t3998, t4106), is where row 1187 starts and is not in this count" —
  and D5's "all four keys carry the Dockerfile's hash". A26: row 1187 (3) says how the kept image is built again. A27:
  `openspec/specs/distribution/design.md:23`.
- **A28, the recipe in row 1187 (3) does not run as written — the flaw is in my A26, copied as it was.**
  `git archive d18cc1c6 src/packaging | tar -x -C "$(mktemp -d)"` gives the folder no name to use again, and the
  archive's root is not the folder the build is run from: the Dockerfile lands at `<folder>/src/packaging/Dockerfile`,
  so "from that folder" is its `src`. As three commands, with the folder kept:
  `d=$(mktemp -d); git archive d18cc1c6 src/packaging | tar -x -C "$d"`, then
  `docker build --network=host --target ffmpeg-test -t kinetren-build:ffmpeg-test-22.04 -f "$d/src/packaging/Dockerfile" "$d/src/packaging"`.
  The stage needs nothing of the context but the file. Documents only; after the run, with the C rows.
- One clause of form, for the next touch: the reflowed sentences of the first requirement (`spec.md:14`, `:16`,
  `:28`, `:244`) run to 200–300 characters in a file wrapped at a hundred.

### Re-check: 361e165207b4fed77c578b4e90d476eced3f8ee8 — the second green in row 1187, A28 — 2026-12-17

**merge-ok 361e165207b4fed77c578b4e90d476eced3f8ee8.**

- **The second green, read by me in the run's log** (`/tmp/kt-handover/finish-s28-final2.log`, the run on `56984ccc`,
  08:05:33–08:53:39): the FFmpeg 9 job's first lines are the pair — `libllvm20 1:20.1.2-0ubuntu1~24.04.3` (`:4118`),
  `mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5` (`:4119`); `Summary [ 246.582s] 1013 tests run: 1013 passed, 5 skipped`
  (`:5138`); no SIGSEGV line; `journalctl -k` since 08:05 has no segfault. The row says the same, with the times of its
  reading. Two greens on the image now, as the row counts them; a ranking still — e^−1 ≈ 0.37 for two clean jobs of a
  job that faults once in two.
- **A28 done:** the recipe keeps the folder's name — `d=$(mktemp -d); git archive d18cc1c6 src/packaging | tar -x -C
  "$d"`, then `docker build … -f "$d/src/packaging/Dockerfile" "$d/src/packaging"`.
- **A29, one number grew stale in an hour.** Row 1187 (e) cites `src/scripts/ffmpeg-test.sh:48` for
  `target/ffmpeg-test-container`; the three comment lines of `e012f0a4` moved it to `:51`. With the next touch of the row.
- The same run's Windows job is red by one — t4507 under wine (`:8282-8283`); its cause and fix are another change's
  (row 1204, fx-graph's `rest-wake-t4507`), read when its sha comes. By my reading of the test meanwhile
  (`src/apps/kt-app/src/program_tests.rs:329-372`): the rest loop (`:349-352`) ends at the first frame with nothing
  scheduled while the audio thread is still inside the device's open; the failure is posted on a later frame
  (`src/apps/kt-app/src/app.rs:3871-3874`), and `rest_wake` (`:3153-3160`) then asks for the line's end — 6003.79 ms is
  `STATUS_TTL_MS` less about a millisecond and the five of `plus`. The class is as fx-graph names it: of the tests that
  read `repaint_delay` (t1148, t3280, t4357, `canvas_view_tests`, the users of `next_repaint`) only t4507 plays first.
