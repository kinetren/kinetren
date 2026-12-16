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

**Verdict: НЕ merge-ok 9eb6c3a20649306814444bc3f76ccb5ab320268a — two blockers, both small to close (F1, F2); five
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
  each with its TEST line. `src/libs/kt-gpu/CLAUDE.md:234-241` has the writing rule. t4551 and t4552 are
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
