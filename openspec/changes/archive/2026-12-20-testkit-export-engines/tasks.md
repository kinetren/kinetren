# Tasks: testkit-export-engines

> fx-graph, 2026-12-20. The tests first, red on the old code; then the door; then the walk and the run set under the
> lock, through `scripts/heavy.sh`. The runs are on this host's lavapipe (llvmpipe, LLVM 20.1.2, Vulkan).

## 1. The tests, red on the old code

- [x] 1.1 t4644 (`src/libs/kt-gpu/tests/testkit_engine.rs`): the engine of `backends()` warmed through the trait — no
      shadow; the shared test engine beside it opens one on a software Vulkan adapter. Red on the old code: 1 against
      0 (2.7 s); green on the new (5.7 s, with the shared engine's shadow compiled beside)
- [x] 1.2 t4646: every engine of `backends_many(3)` warmed — none. Red on the old code: 3 against 0 (6.2 s); green
      (7.7 s)
- [x] 1.3 t4647 (`src/libs/kt-engine/tests/export_totals.rs`): an MP4 through the testkit's backends — the file holds
      its frames, no shadow. Red on the old code: 1 against 0 (10.4 s); green (2.3 s). Its first shape — the raw
      video stream through `testkit::render` — was green on the old code and was not kept (design.md, D5)
- [x] 1.4 The measuring's finding, in the documents: the raw video stream prewarms nothing and its frames take the
      settled form, so it opened no shadow on the old door either (two projects measured: the worker never ran); the
      MP4 door is the one that paid. And this host's old door: t3998 20.5 s (the row's 5 min 48 s is the stand's)

## 2. The door

- [x] 2.1 `backends()` and `backends_many()` open their engines through `kt_gpu::export_engine()` by a private helper
      with the tests' words (`src/libs/kt-gpu/src/testkit.rs`); `render`, `render_range`, `export_with` unchanged;
      the module's doc and `export_with`'s say the export's engine; one sentence in `src/libs/kt-gpu/CLAUDE.md`
- [x] 2.2 The three green on the new code: t3998 on the old door 20.5 s, on the new 13.1 s; kt-gpu whole — 159 run,
      159 passed (the four skipped are `#[ignore]` on orch: `compute_vhs_cost` ×3, `camera_isp` ×1); the shadow's own
      tests as before: t4551 5.5 s, t4552 3.2 s, t2515 3.9 s

## 3. The callers walk and the run set

- [x] 3.1 The nineteen files of kt-engine that take a door (design.md, D4: six on the MP4 door, thirteen on the raw
      video stream) and five more of the disk tier's reading (`persistent_cache`, `render_cache`,
      `render_cache_bytes`, `thread_priority`, `mix_durable`) under the lock: `export_totals` 2 of 2; the other 23
      binaries 208 run, 208 passed, 0 skipped (188 s). **No finding**: none leaned on the preview's engine; no row
      taken (rows from 1206 stay free)
- [x] 3.2 Under the lock, through `scripts/heavy.sh`: `cargo check --workspace --all-targets` rc 0; `cargo clippy -p
      kt-gpu --all-targets` and `-p kt-engine --test export_totals` rc 0, no warning on a changed line (kt-gpu's two
      are `compute.rs:124`, `engine.rs:979`); `live-coverage`, `specs-user-path`, `ktprompts-index`, `features-index`
      rc 0; `dist-check.py --check` rc 0; `openspec validate testkit-export-engines --strict` valid, `--all --strict`
      79 passed, 0 failed; no merge marker; `windows-test.sh --check` rc 0 (kt-app's warnings under `cfg(windows)`
      are the known ones, none of this change)

## 4. Documents

- [x] 4.1 Found-defects 1199: the defect half fixed, the price half open; where the price was paid — the MP4 door,
      the raw stream never — and the stream front said in the row
- [x] 4.2 After merge-ok (83d0a461 = orch `d5eb26c1`, 2026-12-20): the archive — `openspec archive --yes` after a
      dry run in a `mktemp -d` copy of `openspec/`; the requirement deployed into `openspec/specs/video-plan/spec.md`,
      the why appended to `openspec/specs/video-plan/design.md` by hand (the CLI writes no design)

## 5. Not verified here

- Under wine (the Windows loader's stand) and on a card: the three tests and the nineteen binaries ran on this
  host's lavapipe alone. On a card t4644's second half says so and returns: no shadow opens there at all.
- The time a whole run of the nineteen saves under the stand's conditions (the FFmpeg 9 container): one test was
  timed, t3998.
- Whether a raw-stream export with geometry shapes opens a shadow on a preview engine: by reading it does (a
  first-seen geometry shape still goes to the worker, `engine.rs:4847`); t301's `pan3d` was not measured.

## 6. The review's advisories (2026-12-20, `docs/reviews/testkit-export-engines.md`; each checked against the tree)

- [x] 6.1 A1: row 1199's count — the nineteen files hold 163 tests; 210 is the run of the nineteen and the five of
      the disk tier's reading (163 + 47, counted by script)
- [x] 6.2 A2: D2's sentence — none of the nineteen names the counter; t4647 of this change, outside them, reads it
      alone (`export_totals.rs:139`, `:146`)
- [x] 6.3 A3: D3 names the nine tests that hand the raw video stream a preview engine opened by hand — the review's
      eight and t184b (`gpu_render.rs:153–162`), by the tree — and the two that open the export engine by hand
      (t2298, t3820)
- [x] 6.4 A4: row 1199's last cell names the front's shadow for an export with stream stages in the program — not
      measured, not walked
- [x] 6.5 The row's and the Context's words made exact: the raw stream asked the worker nothing for its runs (two
      projects without geometry shapes measured); a first-seen geometry shape still goes to the worker
