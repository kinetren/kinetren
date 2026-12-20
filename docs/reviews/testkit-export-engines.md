# Review: testkit-export-engines — 83d0a461f558ff04b5f8f60a7c22aab6a9deaec9 (fx-graph's branch, on orch `6e1eab66`) — 2026-12-20

Reviewer: spec. Scope: one commit, ten files, +512/−9 — `src/libs/kt-gpu/src/testkit.rs`, the new `src/libs/kt-gpu/tests/testkit_engine.rs`,
`src/libs/kt-engine/tests/export_totals.rs`, `src/libs/kt-gpu/CLAUDE.md`, `docs/found-defects.md` (row 1199), the change's four
documents and its delta. The branch's tip is the sha. Read by reading; by count and by script in an export of the tip
(`/tmp/spec-r62-tke-z98R0v`). A trial merge into orch `59e51cac` (the tip at the reading) is clean.

**Verdict: merge-ok 83d0a461f558ff04b5f8f60a7c22aab6a9deaec9.** The door is the product's own function, every caller of it is nineteen files
by grep and all are walked, and the three tests are red on the old door by construction. No finding. Four advisories, each a line of
words.

## Verified by reading

- **The door** (`src/libs/kt-gpu/src/testkit.rs:49-67`). A private helper calls `crate::export_engine()` (`lib.rs:188-191`:
  `new_headless_for_export()` and `new_for_export`) and panics with the test's words when it does not open. `backends()` takes one
  engine; `backends_many(n)` opens n − 1 and then the first, as before in order. `render` and `render_range` (`:104-123`) and
  `export_with` (`:127`) take `backends()`; no other line moved. The shadow is the engine's to carry or not, not the adapter's alone:
  `engine.rs:1628` — `info.software && !export && … Vulkan && KT_GPU_SHADOW != "0"`. An export's engine has none on every adapter, so
  there is no switch left to read on these doors.
- **What pays the shadow — the design's Context, read in the code.** The count moves in `open_shadow` (`compiled.rs:497-498`), called
  from `shadow_for` at each of the worker's three jobs (`:779`, `:786`, `:793`). What puts a job in the queue: `prewarm`,
  `prewarm_runs` (`:700-720`) and a preview frame's first-seen shape (`:603-607`) — never an export's frame: `engine.rs:3944-3949`,
  where `self.settled` takes `run_settled`, which compiles in the frame and returns. The MP4 export prewarms every executor of the
  backends and settles each one (`src/libs/kt-engine/src/export.rs:1034-1046`). So six files paid and the raw stream's thirteen did
  not: the proposal's sentence (`proposal.md:22-26`) is what the code says.
- **The stream front stays the preview's kind in the program**, as D3 says: `stream_front_engine()` (`lib.rs:234-238`) is
  `front_on_compute()` or the offline engine's sibling, and `offline_engine` is `GpuFxEngine::new` (`:197`); `prewarm_stream_front`
  warms it on a thread of its own (`src/libs/kt-engine/src/video_stream.rs:356-368`). The testkit's `front()` (`testkit.rs:35-43`) is
  built the same way.
- **The CALLERS walk is exact.** By grep at the commit: `testkit::backends`/`backends_many` are taken in twelve files of kt-engine's
  tests, `render`/`render_range`/`export_with` in ten, three files among both — 12 + 10 − 3 = 19, and they are D4's nineteen by name;
  six stand on the MP4 door and thirteen on the raw stream, as the table says. Every MP4 export in the tests goes through the
  testkit's doors (`export_options.rs`'s ten by hand included, `:269` … `:1503`, and its two decorators wrap
  `backends().video_gpu`, `:1405`, `:1655`) or through the product's own (kt-app's, kt-cli's) — so the door that paid has no caller
  left on the preview's engine. No line of the product calls a door. The other crates take the testkit through `no_gpu`, `engine()`
  and the compose doors alone (kt-app's `fx_thumbs.rs`, kt-cli's `tests/cli.rs`, kt-fx's four, kt-media's `gen_*`, two plugins).
- **The tests.** t4644 (`src/libs/kt-gpu/tests/testkit_engine.rs:37-73`): the engine of `backends()` is warmed as the export warms its
  devices (`:19-24`: the core with `glow`, settled; `radial_blur`, settled) and the count does not move (`:46-50`); then the shared
  engine is warmed the same way and opens exactly one (`:66-72`) — unless the shadow is switched off (`:53-58`) or the adapter is not
  a software Vulkan one (`:59-65`): said, and returned after the first half was asserted. t4646 (`:76-95`): `backends_many(3)`, three
  engines, each warmed, none. t4647 (`src/libs/kt-engine/tests/export_totals.rs:126-150`): an MP4 of half a second through the
   file's `export` (`:62-76`); without libx264 it skips with its reason (`:134-137`); the stats are whole, the packets are the frames,
  the count does not move. On the old door the three read +1, +3, +1 — red by construction; fx-graph's runs say the same (tasks
  1.1–1.3). The two tests of the new file hold one mutex (`:14`): the count and the shared engine are the process's. No sleep —
  the waits are `settle_prewarm`'s.
- **The documents.** The delta holds one ADDED requirement and four scenarios, each with its TEST and its path; its title is in no
  main spec; nothing is MODIFIED, so nothing has to equal main's text. The main `video-plan` (2291 lines) and its design (964) name no
  door of the testkit — "the testkit's one-frame chain" alone (`openspec/specs/video-plan/spec.md:2183`) — so no old fact is left
  there. The one sentence of `src/libs/kt-gpu/CLAUDE.md` (`:226-229`) says the rule. Row 1199 keeps its five cells and says where the
  price was paid. No test is weakened or removed, no word of the owner is touched, and What's new is right to hold nothing: no line
  of the product moved.

## Verified by count and by script, in an export of the tip

- `openspec validate --all --strict`: 79 passed, 0 failed (79 items) — fx-graph's number.
- The four guards, read-only: `features-index` (264 notes, 0 errors), `live-coverage`, `specs-user-path`, `ktprompts-index` — rc 0
  each.
- **The numbers of the report against the tree.** kt-gpu holds 163 `#[test]` (137 in `tests/`, 26 in `src/`) and four `#[ignore]`
  (`tests/camera_isp.rs:241`; `tests/compute_vhs_cost.rs:15`, `:78`, `:147`) — 159, as "159 run, 159 passed" says. The nineteen files
  with the five of the disk tier hold 210 `#[test]`, two of them in `export_totals` — 208, as "the other 23 binaries 208" says.
  `export_totals` has two tests (t3998 `:83`, t4647 `:130`) — "2 of 2". No number is used twice: t4644, t4646 and t4647 stand in
  their two files alone, and no row was taken (rows from 1206 are free).
- **nextest.** The change's documents name no filter, so none is of a wrong form. The new binary is found by itself (kt-gpu's
  Cargo.toml has no `autotests`, no `[[test]]`); its id is `kt-gpu::testkit_engine`, so a run of it alone is `-p kt-gpu --test
  testkit_engine` or `test(/^t4644_/)` — never `testkit_engine::`. `src/.config/nextest.toml` needs no line: it names binaries in
  the stretch profile's exemptions alone, and in no group the new file would fit.

## The four questions of the brief

1. **The delta's class against the design's walk.** The requirement's class is the testkit's doors, five by name (`backends`,
   `backends_many`, `render`, `render_range`, `export_with`): the two changed together, all the callers of the five are walked (D4),
   and every door that stays the preview's is named with its reason (D3). The wider class — a test's export on a preview engine
   opened by the test's own hand — is not the requirement's; it is seven tests on the raw stream alone, so none pays a shadow (A3).
   In the main `video-plan` and its design nothing old is left.
2. **My finding of 967d742f, points c and d: the line touches t3998 now and not the two night faults.** t3998 exports through
   `export()` → `testkit::backends()` (`export_totals.rs:64-71`): before, a second `test_engine()` beside the shared one — the
   preview's engine, with a shadow that the MP4 prewarm paid; now `export_engine()`, without one. The shared engine of `no_gpu`
   (`testkit.rs:30`) stays in the process and no export warms it, so t3998's process opens no shadow at all now (one before). t663
   (`src/libs/kt-engine/tests/gen_event.rs:216-266`) is a `Player` on `testkit::engine()` (`:235-237`) — the preview's engine on the
   preview's own path; untouched. t3444 (`src/libs/kt-engine/tests/persistent_cache.rs:545`) is `player()` → `gpu()` →
   `kt_gpu::test_engine()` by hand (`:81-92`): no door of the testkit; untouched. So "one test engine" was one constructor in three
   processes; two of the three keep the preview's engine and its shadow, as the product's player has it on a software adapter. The
   change is no cure of 1187 and does not say so (`proposal.md:60-61`: "found-defects 1187 — OPEN"; row 1187: the fault came again
   at 07:01 with no shadow, in t2151).
3. **Where the three findings live.** In row 1199 alone, as words in its second cell (`docs/found-defects.md:551`); no new row —
   task 3.1 says "no row taken", task 4.1 what went into the row. Row 1199 is mosh-sharp's by number (the block 1150–1199; written
   for the stands of 1187), edited by fx-graph with this change; its last cell says "half open". The front's shadow for an export
   with stream stages — a price of the product's own door — stands in that middle cell and in no cell of what is open (A4).
4. **The numbers.** As above: the three `fn tNNN_` are on place, 159, 208 and 2 hold by count, validate and the four guards are
   mine. One number of row 1199 is not what it names (A1).

## Advisories

- **A1. Row 1199's "(210 tests)"** (`docs/found-defects.md:551`): "the nineteen test files of kt-engine that take the testkit's
  doors are green under it (210 tests)". The nineteen hold 163; 210 is the run of the nineteen and the five of the disk tier (24
  files: 208 in 23 binaries and `export_totals` 2), as task 3.1 says it. **Fix:** "the nineteen test files … and five more of the
  disk tier's reading are green under it (210 tests)".
- **A2. D2's last sentence** (`openspec/changes/testkit-export-engines/design.md:112-114`): "none outside kt-gpu names
  `shadow_opens`, `prewarm_effects` or `KT_GPU_SHADOW`" — false at the commit: t4647, this change's own test, reads the count
  (`src/libs/kt-engine/tests/export_totals.rs:139`, `:146`). **Fix:** "none of the nineteen names …; t4647 of this change reads the
  count alone".
- **A3. The by-hand raw-stream doors are not in the walk's words.** D3 says of `export_ring.rs` that it opens `new_for_export` "by
  hand where they mean an export's engine" (`design.md:131-132`) — true of t2298 (`src/libs/kt-gpu/tests/export_ring.rs:184`).
  Seven tests hand the raw video stream the preview's engine: in that file t1457 (`:62`, `:77`), t1573 (`:125`, `:134-136`), t2901
  (`:149`, `:158-160`), t3314 (`:412`, `:434-436`) and t3318 (`:494`); t184 and t301/t1575 of `src/libs/kt-gpu/tests/gpu_render.rs`
  (`:113-150`, `:167-206` — preview and "export" on one engine on purpose); and kt-engine's t3445
  (`src/libs/kt-engine/tests/persistent_cache.rs:317`). No shadow by the Context above, so no price and no defect — the engine's
  kind only. **Fix:** one line in D3, or nothing.
- **A4. A price of the product's own door, found and not listed as open.** Row 1199's second cell says "the stream front, which
  stays the preview's kind in the program too (`stream_front_engine`), still warms one for an export with stream stages"; its last
  cell names only A2's third switch and 1187's two arms. What an export with stream stages pays on a machine without a card was
  neither measured nor walked, and from the last cell nobody would know it is owed. **Fix:** in the last cell, "; and the front's
  shadow for an export with stream stages in the program (`lib.rs:234-238`, `video_stream.rs:356-368`) — not measured, not
  walked" — or a row of its own, from 1206.

## Not verified — what a run alone tells

- The runs: red on the old door and green on the new, the nineteen's 208 and kt-gpu's 159 (fx-graph's, under the lock). By my
  reading each is as said.
- Under wine and on a card: there t4644's second half says so and returns, and its first half reads nothing; on a machine with two
  cards the nineteen's bytes against the shared engine's composites — the Risks name it (`design.md:194-195`).
- The FFmpeg 9 container's gain for t3998 under the stand's conditions: one test was timed on this host, 20.5 s against 13.1 s.
- That the raw stream never started the worker: fx-graph's two measurements; my reading of `engine.rs:3944-3949` agrees.

## Re-check: 0f56f3355701926f692be1740e233cc3c755de63 — the branch `testkit-export-engines-advisories`, A1–A4 closed and the change archived (on orch `d5eb26c1`) — 2026-12-20

**merge-ok 0f56f3355701926f692be1740e233cc3c755de63.** One commit, nine files, +111/−15, no line of code; the branch's tip is the sha;
a trial merge into orch `d5eb26c1` is clean.

- **A1 is closed** (`docs/found-defects.md:551`): "…and five more of the disk tier's reading are green under it (210 tests; the
  nineteen alone hold 163)" — 163 + 47 by my count too.
- **A2 is closed** (the archived `design.md:116-118`): "none of the nineteen names `shadow_opens`… — t4647 of this change, outside
  the nineteen, reads the count alone (`export_totals.rs:139`, `:146`)".
- **A3 is closed, and my list was short by one.** Nine tests, not the seven I wrote: my list held eight (t184 and t301 on one line)
  and missed `t184b` (`src/libs/kt-gpu/tests/gpu_render.rs:152-162` — a raw-stream export on `test_engine()`), because I looked for
  test functions with `fn t[0-9]*_`, which a letter after the number escapes. The archived `design.md:135-142` names the nine and
  the two that open the export engine by hand: t2298 (`tests/export_ring.rs:180-184`) and kt-engine's t3820
  (`tests/stream_stage.rs:917-928`, `new_for_export(host.context())` at `:928`) — both by my reading.
- **A4 is closed**: row 1199's last cell ends "…and the front's shadow for an export with stream stages in the program
  (`lib.rs:234-238`, `video_stream.rs:356-368`) — not measured, not walked", and its list of places names the requirement in the
  main spec.
- **One thing the author found while closing A3; it corrects my A3 too** (the archived `design.md:25-32`, row 1199, the main
  design). The raw stream asked the worker nothing *for its runs* — two projects measured, both without a geometry shape. A
  first-seen geometry shape is asked by an export's frame as by a preview's: `engine.rs:4847` calls `self.c.shape(u.h)` (unless
  `geom_interpret`), `compiled.rs:560-572` sends a shape seen for the first time to the worker (`:568`), and that job calls
  `shadow_for` (`:786`). So a raw-stream export with such shapes on a preview engine opens the shadow too — by reading, not
  measured; t301's `pan3d` may be one. My A3 said "no shadow" of them all; the archived design says it right.
- **The archive.** The change stands in `openspec/changes/archive/2026-12-20-testkit-export-engines/` (57 active changes left);
  its proposal and its delta are byte-equal to what was merged; its tasks have no open box (4.2 at `tasks.md:47`; section 6,
  `:60-72`, is the four advisories). The requirement stands in the main spec at `openspec/specs/video-plan/spec.md:2293-2336` and
  EQUALS its delta by my script, text equal ignoring wraps. The section written by hand, `openspec/specs/video-plan/design.md:966-988`,
  says what I verified at the first reading — what paid, what did not (with the geometry shape), the door, what stays the
  preview's, the evidence. `src/libs/kt-gpu/CLAUDE.md:226-229` names the change beside the row.

Verified by script, in two exports of the tip (`/tmp/spec-r62-tkea-pbmYIK` — `openspec/` alone; `/tmp/spec-r62-tkea-full-upqiGG` —
the whole tree): `openspec validate --all --strict` 78 of 78; the delta against main EQUAL; the four guards rc 0. The trial-merge
tree `97c9131b` is the commit's own tree — orch is its parent — so "on the merged tree" is the commit.

Not verified: no run — the archive moves no code, and the numbers are the first reading's.
