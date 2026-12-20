# Proposal: testkit-export-engines

> fx-graph, 2026-12-20. A change of the tests' door: kt-gpu's testkit opens an export test's engine the way the
> product's export opens its own. No line of the product, nothing in What's new. Found-defects 1199, its defect half.

## Why

The tests of other crates compose and export through kt-gpu's testkit (`src/libs/kt-gpu/src/testkit.rs`). Its
export doors — `backends()`, `backends_many()`, and `render`, `render_range`, `export_with`, built on them — opened
`test_engine()`: the preview's engine (`GpuFxEngine::new`), which on a software Vulkan adapter warms a shadow device
before its own draws (pipeline-prewarm D2b). The product's export never opens that engine: it opens `export_engine()`
— `new_for_export` — which has no shadow and settles before its first frame.

The MP4 export (`export_mp4_with_backends`) prewarms every device it composes on and waits for the worker before its
first frame. So on the old door every MP4 export test on such an adapter opened a shadow and paid its compile, on a
path the product's export never walks: six test files of kt-engine take that door (design.md, D4). In the FFmpeg 9
container a run of t3998 took 5 min 48 s as the door was and 2 min 42 s with no shadow (found-defects 1199), and the
finish run's first fault of found-defects 1187 (t3998, mid-test) happened in a process the product never has. On this
host's lavapipe the old door opens one shadow for an MP4 of half a second (t4647 red on the old code: 1 against 0),
one for the engine of `backends()` (t4644: 1 against 0) and three for `backends_many(3)` (t4646: 3 against 0).

The raw video stream — `render`, `render_range` and the pipelined renders, thirteen test files — prewarms nothing, and
an export's frame takes the settled form (gpu-leftovers D3: its runs compile in the frame), so it asked the worker
nothing and opened no shadow on the old door either (measured on the old door with two projects: design.md, D2). For
those thirteen the change brings the product's engine — its role, its kept uploads — and no gain in time; the gain is
the MP4 door's. The stream front stays the preview's kind, in the program too (design.md, D3).

## What Changes

- `backends()` and `backends_many()` open their engines through the product's `export_engine()`: no shadow device,
  the export's role and frame state. A test that exports still starts with `no_gpu` — without an adapter it skips
  (`KT_REQUIRE_GPU=1` makes that a failure) — and an adapter that is there with an engine that does not build is a
  failure, as before.
- The doors that stay the preview's are named: the shared test engine (`engine()`, `compose*`, `chain`, `graph`,
  `stack`, `mix`), the stream front, and the tests of the shadow device and of the warm worker, which open the
  preview's engine by their own hand (t4551, t4552, t2515, t3604).
- Tests, red on the old code: t4644 (the engine of `backends` opens no shadow; the shared test engine beside it
  opens one), t4646 (every engine of `backends_many`), t4647 (an MP4 export through the testkit, in kt-engine's
  `export_totals.rs` — t3998's file, where the encoder is).
- The callers walk: the nineteen files under the doors — six on the MP4 door, thirteen on the raw video stream — run
  under the new door: green, or a finding with its row.
- Found-defects 1199: its defect half is fixed; the price half — the shadow's cost in the product's preview, its
  two separating arms — stays open.

## Capabilities

### Modified Capabilities

- `video-plan`: a requirement is added — "A test's export composes on the engine the product's export opens". None
  moves: no requirement named the testkit's door before.

## Impact

- Files: `src/libs/kt-gpu/src/testkit.rs`, `src/libs/kt-gpu/tests/testkit_engine.rs` (new),
  `src/libs/kt-engine/tests/export_totals.rs` (t4647), `src/libs/kt-gpu/CLAUDE.md` (one sentence),
  `docs/found-defects.md` (row 1199; a row for each finding of the walk), and at the archive
  `openspec/specs/video-plan/spec.md`.
- The tests that walked the doors change their engine, not their assertions. A test that leaned on the preview's
  engine and fails under the export's is reported as a finding; none is bent.
- Not here: the shadow itself and its price (row 1199's other half, row 1198, found-defects 1187 — OPEN); the
  testkit's stream front, which is the product's own kind of door (design.md, D3); the product.
