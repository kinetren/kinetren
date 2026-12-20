# Design: testkit-export-engines

See proposal.md — Why. The spec delta is `specs/video-plan/spec.md` (one requirement added; none moves).

## Context

- The product's export opens its engines by one door, `kt_gpu::export_engine()` (`src/libs/kt-gpu/src/lib.rs:189`):
  `GpuContext::new_headless_for_export()` and `GpuFxEngine::new_for_export(ctx)`. Its callers: `export_engines(w, h)`
  (the app's export, `apps/kt-app/src/app.rs:13564`), `save_frame.rs:758`, `kt-cli` (`main.rs:2257`, `2399`).
  `new_for_export` builds with `export = true`: `Compiled.shadow` is false whatever the adapter
  (`src/libs/kt-gpu/src/engine.rs:1628`: `info.software && !export && …`), the role is `EXPORT`, and the device keeps
  the uploads of its three last frames (`KEEP_UPLOAD_FRAMES`, `engine.rs:1772`).
- The testkit's export doors opened another engine: `crate::test_engine()` — `GpuContext::new_headless()` and
  `GpuFxEngine::new`, the preview's constructor — in `backends()` and `backends_many()`
  (`src/libs/kt-gpu/src/testkit.rs`); `render` → `render_range` and `export_with` take `backends()`.
- How the shadow is opened (pipeline-prewarm D2b; `src/libs/kt-gpu/src/compiled.rs`): on a software Vulkan adapter a
  preview engine's `Compiled` has `shadow = true`, and every job of its warm worker opens the shadow first
  (`jobs`, `compiled.rs:776–796` → `shadow_for` → `open_shadow`, `compiled.rs:497–505`: `SHADOW_OPENS` + 1, a device
  of its own, the core pipelines compiled on it), kept with the pipelines. What starts that worker:
  - *the MP4 export*: `export_mp4_with_backends` prewarms every device it composes on with the project's effects and
    run shapes and waits for the worker before its first frame (`export.rs:1034–1046`;
    `GpuFxEngine`'s `settle_prewarm` is `settle()`) — on the old door one shadow per engine;
  - *the player* (`player.rs:875`, `1636`, `1652`) and *the stream front* (`prewarm_stream_front`,
    `video_stream.rs:356`, on a thread of its own) — not export doors of the testkit;
  - *a frame's first-seen geometry shape* (`Compiled::shape`, `compiled.rs:560–571`) — a preview frame's and an
    export frame's alike (`engine.rs:4847`). A run shape is never asked by an export's frame: it takes the settled form
    (gpu-leftovers D3, `engine.rs:1085`, `2101`, `2488`), and `run_settled` compiles it in the frame
    (`compiled.rs:614–638`).
  So the raw video stream (`render_raw_video_range_with`, the pipelined renders), which prewarms nothing, asked the
  worker nothing for its runs and opened no shadow on the old door either — measured with two projects that carry no
  geometry shape (below). By reading, not measured: a raw-stream export whose frames carry a first-seen geometry shape
  still asks the worker, and on a preview engine that job opens the shadow — t301's `pan3d` may be one.
- Measured on the old door on this host (llvmpipe, LLVM 20.1.2, Vulkan), before `testkit.rs` changed:
  - the engine of `backends()`, warmed as the MP4 export warms it: one shadow — t4644 red, 2.7 s;
  - `backends_many(3)`: three — t4646 red, 6.2 s;
  - an MP4 of half a second through the door: one — t4647 red, 10.4 s;
  - the raw video stream of two projects (a clip with `glow`; a clip with `duotone` and `posterize`): the frames
    came, the forms revision moved in the frame, the worker was never running, no shadow — 1.8 s each. t4647's first
    shape was that export; it was green on the old code and is not a test of this change;
  - t4552 beside them: green, 1.85 s;
  - t3998: 20.5 s. The row's 5 min 48 s against 2 min 42 s is the FFmpeg 9 stand's number (beside 16 busy loops under
    gdb), not this host's.
- What else the two constructors differ by on one adapter, beyond the shadow: the role — a label in the messages of
  errors, holds and the trace (`"export device: …"` for `"headless device: …"`,
  `src/libs/kt-gpu/src/errors.rs:85–99`); the uploads kept (three against one on a CPU device — memory, not bytes);
  the adapter asked for — `HighPerformance` against `display_power_preference()`: the same adapter where there is
  one (`context.rs:218–227`), on a machine with two cards the one built for an export, as in the product.
- No requirement named the testkit's door. `openspec/specs/video-plan/spec.md` holds pipeline-prewarm (the shadow,
  the settle before the first frame) and the LLVM gate (t4551, t4552, t2515); the testkit is named in kt-gpu's
  `CLAUDE.md` ("one engine per test process").

## Goals / Non-Goals

**Goals:**
- A test's export composes on the engine the product's export opens: no shadow, by the product's own function.
- The skip and the failure keep their words: without an adapter a test skips in `no_gpu` (`KT_REQUIRE_GPU=1` makes
  it a failure); an adapter that is there and an engine that does not build is a failure (the rule of `test_engine`,
  a lesson of R.31).
- The shadow's defect cannot come back unread: tests red on the old code.
- Every caller of the doors is walked and run under the new door.

**Non-Goals:**
- The shadow itself, its price in the product's preview and its two separating arms: found-defects 1199's other half,
  row 1198, found-defects 1187 (OPEN).
- The product. The testkit's stream front (D3). What's new.

## Decisions

**D1. The door is the product's function.** `backends()` and `backends_many()` take their engines from a private
helper of the testkit that calls `kt_gpu::export_engine()`:

```rust
/// The engine a test's export composes on: the product's own door (`export_engine`) — no shadow device, the
/// export's role and frame state (found-defects 1199). A test that exports starts with `no_gpu`; an adapter that is
/// there and an engine that does not build is a failure.
fn export_engine() -> Arc<GpuFxEngine> { … }

pub fn backends() -> ExportBackends {
    ExportBackends { video_gpu: Some(export_engine() as Arc<dyn VideoGpuExec>), ..Default::default() }
}

pub fn backends_many(n: usize) -> ExportBackends {
    let more = (1..n).map(|_| export_engine() as Arc<dyn VideoGpuExec>);
    ExportBackends { video_gpu_more: more.collect(), ..backends() }
}
```

`render`, `render_range` and `export_with` do not change: they take `backends()`.
Alternatives, refused:
- *The two calls written out in the testkit* (`new_for_export(new_headless_for_export())`) — the same two today, but
  a second copy of the product's door, which a change of the product's would not carry into the tests.
- *`export_engines(w, h)` for `backends_many`* — there the count is the machine's (`memory::engines_for`: the cores
  and the memory; `KT_VIDEO_ENGINES` overrides it). A test names its count (3, 6) to walk the many-worker path on
  every machine; the engines are the same `export_engine()`, as `export_engines` opens its own.
- *A switch* (`KT_TESTKIT_EXPORT=1`) — the defect would stay the default of every test, and the tests' default
  would not be the product's.

What does not change: `no_gpu` still installs the plugins and the compute door and opens the shared engine; a
process opens as many devices as before — the shared one, and one own engine per `backends()` call. `backends_many`
opens its engines one after another on the test's thread, as it always did (the product opens the rest on threads,
each through the same `context::opening()`): "one device opening at a time" holds either way. On WARP `build`
refuses every engine, the export's too (`GpuInitError::Unsupported`), so `no_gpu` skips before the door, as before.
`KT_GPU_SHADOW` is no longer read by these doors: there is nothing to switch off on an export's engine.

**D2. What changes for a test that walked the doors — by door.**
- *The MP4 door* (`export_mp4_with_backends`, through `export_with` or by hand): the shadow is gone — one per
  engine before, none now — and with it the compile it paid before the first frame. The engine is the export's: the
  role's label, the three kept uploads, the adapter the product's export asks for.
- *The raw video stream* (`render_raw_video_range_with`, `render_pipelined`, `render_pipelined_budget`,
  `render_pipelined_checked`, `render_still`): no shadow before and none now (Context); what changes is the engine —
  the role's label, the kept uploads, on a machine with two cards the adapter. No gain in time is claimed for these.
- *With stream stages*: the front's executor is opened and prewarmed as before (`prewarm_stream_front`) — the
  preview's kind, with its shadow on a software Vulkan adapter (D3).
- *The numbers*: four things differ between the two constructors on one adapter — the shadow, the role's label,
  the uploads kept, the adapter asked for. No test of kt-engine reads the role's words (grep: none names `headless`,
  `export device` or the engine's type); none of the nineteen names `shadow_opens`, `prewarm_effects` or
  `KT_GPU_SHADOW` — t4647 of this change, outside the nineteen, reads the count alone (`export_totals.rs:139`,
  `:146`).

**D3. The doors that stay the preview's.**
- *The shared test engine*, `engine()` — `ENGINE`, opened by `no_gpu` through `crate::test_engine()`: `GpuFxEngine::new`
  on `new_headless()`, the constructor of the offline engine (`offline_engine`, `lib.rs:197`), where thumbnails,
  reel strips and posters compose in the product. `compose`, `compose_into`, `compose_measured`, `mix`, `chain`,
  `graph`, `stack`, `chain_measured` compose on it. These are a preview's composites: on a watched software rasterizer
  the shadow is the product's design for them (pipeline-prewarm D2b).
- *The stream front*, `front()` — `front_on_compute()`, else the shared engine's sibling. The product's own door is
  built the same way (`stream_front_engine`, `lib.rs:234`), of preview-kind engines: in the program, too, an export
  with stream stages on a software Vulkan adapter warms a shadow through the front. That is the product's door, not
  the testkit's; it belongs to row 1199's price half. It is said here so that a shadow still opened by an export
  with stream stages after this change is not read as the fix's failure.
- *The tests of the shadow device and of the warm worker*, which never take the testkit's export doors:
  `tests/llvm_gate.rs` t4551 and t4552 open `GpuFxEngine::new(GpuContext::new_headless())` by hand (t4552 asserts the
  shadow opens once and is kept); `tests/fused_runs.rs` takes `test_engine()` in `warm_engine()` (t2190, t2450,
  t2515, t2516); `tests/exit_begins.rs` t3604 opens `GpuFxEngine::new`; `tests/prewarm.rs` (t2120, t2121),
  `exit_while_warming.rs` (t2129), `prewarm_gl.rs` (t2128) warm the preview's engine; t2298
  (`tests/export_ring.rs:180–184`) opens `new_for_export` by hand for an export device beside a preview one, and
  kt-engine's t3820 (`tests/stream_stage.rs:927–928`) opens it on the compute host's device by hand. Nine tests hand
  the raw video stream the preview's engine by hand — `tests/export_ring.rs` t1457, t1573, t2901, t3314, t3318;
  `tests/gpu_render.rs` t184, t184b, t301/t1575 (preview and export on one engine on purpose); kt-engine's t3445
  (`tests/persistent_cache.rs:317`): none of them is a door of the testkit, and on the raw stream no prewarm pays the
  shadow — the engine's kind only; whether t301's geometry shapes ask the worker was not measured. t4552 and t2515
  stand in the delta as the scenario of this door.
- *Other crates* take the testkit only through `no_gpu`, `engine()` and the compose doors (kt-media's `gen_*` tests,
  the plugins' tests, kt-fx, kt-app's `fx_thumbs.rs`, kt-cli's `tests/cli.rs`): nothing changes for them.

**D4. The CALLERS walk.** Nineteen test files of kt-engine take an export door of the testkit: twelve call
`backends()` or `backends_many()` themselves, ten go through `render`, `render_range` or `export_with`, and three are
among both. By what receives the engines, six stand on the MP4 door and thirteen on the raw video stream. "preview
too" marks the eight that also compose on the shared engine in the same file.

| # | file | door | what receives the engines | preview too |
|---|------|------|---------------------------|-------------|
| 1 | `cached_render.rs` | MP4 | `export_mp4_with_backends` in `export` (:490) | |
| 2 | `decode_scale.rs` (t314) | raw | `render_raw_video_range_with`: a range at 128×72, the frames counted, the stats read | yes |
| 3 | `decode_sharpness.rs` | raw | `render_raw_video_range_with` in `first_frame`: one frame's bytes | |
| 4 | `export_options.rs` | MP4 | `export_with` ×5; `export_mp4_with_backends` ×10; `SurfaceRun` (:1083), an export into a surface; two decorators hold the engine as `inner` — `HalfDrawn` (t4131), `Refuses` — and stand between the export and it | |
| 5 | `export_pipeline.rs` | raw | `render_pipelined` in `pipelined` (:105); `render_pipelined_budget` with `backends_many(6)` (t1601) and around `Latent { inner }` (t2961); `render_range` ×3 | |
| 6 | `export_totals.rs` | MP4 | `export_mp4_with_backends` in `export` (:71): t3998, and t4647 of this change | |
| 7 | `moment_key.rs` | raw | `render_pipelined_budget` and `render_raw_video_range_with` in `write_audio` (:436): the audio of a range beside its video | yes |
| 8 | `picture_check.rs` | raw | `render_pipelined_checked` (:166) | |
| 9 | `render_settings.rs` | MP4 | `export_mp4_with_backends` ×2 (:93; :633, t4364) | |
| 10 | `still.rs` (t4350) | raw | `render_still` against `export_frame` on the same backends (:101) | |
| 11 | `stream_stage.rs` | raw | `render_pipelined_budget` (:778, t2707: one device against three workers; `render_range` in `export` (:233); `render_raw_video_range_with` (:954, t3820) — beside stream stages | yes |
| 12 | `wand_follow.rs` (t4624b) | raw | `render_pipelined_budget` and `render_raw_video_range_with`, with `b.wand = wand` (:329) | |
| 13 | `decode_storm.rs` (t2412) | raw | `render_range` | yes |
| 14 | `export_pause.rs` (t2261) | MP4 | `export_with` | |
| 15 | `frame_order.rs` | raw | `render` in `rendered_indices`, in t116 | |
| 16 | `gen_event.rs` (t670) | raw | `render` | yes |
| 17 | `golden_export.rs` | raw | `render` in `run_export_streams`, in t11, t67, t479, t715, t728b | yes |
| 18 | `stills.rs` (t796b) | MP4 | `export_with` | yes |
| 19 | `title_golden.rs` | raw | `render` in `run_frames` | yes |

Every one of them exports, or wraps the engine as `inner` of a decorator and lets the export run; none opens an
engine of its own through the doors. **The rule of the walk:** a test that fails under the new door is a finding to
report with its row; no assertion is bent and no test is sent back to the preview's engine to pass. The run's result
is in tasks.md (3.1).

**D5. The tests — red on the old code.** They are written through `Arc<dyn VideoGpuExec>` (`prewarm`,
`settle_prewarm`, `info`), so they compile on the old code, where they are red.
- *t4644* — `src/libs/kt-gpu/tests/testkit_engine.rs`. `backends().video_gpu` is warmed as the MP4 export warms its
  devices (the core and an effect's passes, then another effect's: two runs of the warm worker): the count of shadow
  devices does not move. Then the shared test engine, `testkit::engine()`, is warmed the same way and opens exactly
  one: the second half makes the first one read — without it, "no shadow" would be true on a machine where no
  shadow opens at all. Where none opens (`KT_GPU_SHADOW=0`, or an adapter that is not a software Vulkan one) the
  second half says so and returns after the first was asserted. On the old code the first half is red on lavapipe:
  1 against 0. The two tests of the file take one mutex, as `llvm_gate.rs` does — the shadow count and the shared
  engine are the process's.
- *t4646* — the same file. `backends_many(3)`: three engines, each warmed, no shadow. Red on the old code: 3.
- *t4647* — `src/libs/kt-engine/tests/export_totals.rs`, t3998's file: an MP4 through the testkit's backends (half a
  second at 30 fps, libx264 — the file's own `export`), the file holds its frames, no shadow. It stands in kt-engine
  because an MP4 needs an encoder and kt-gpu's tests need none; the MP4 export is the door that opened the shadow
  (Context). Red on the old code: 1 against 0.
  Its first shape — the raw video stream of a three-frame clip through `testkit::render` — was green on the old code
  (the settled form asks the worker nothing) and is not kept: a test green on the old code guards nothing here.
- t4644 is this change's own number from the start (the parked wip `bb0250f3` held a first shape of it); t4646 and
  t4647 are new.

## Risks / Trade-offs

- [A test of the nineteen leaned on the preview's engine through a door and fails under the export's] → a finding
  with its row (from 1206); the test stays as it is until the orchestrator decides.
- [On a machine with two cards the export's engine is the discrete one, and an export's bytes move against a
  composite of the shared engine] → the product's own pair differs the same way; the tolerances rule (`FrameTol`),
  and the finding is reported.
- [An export with stream stages still opens a shadow on a software adapter — through the front] → not this change's
  door (D3); row 1199's price half.
- [The gain is read larger than it is: the raw video stream never paid the shadow] → the documents say which door
  paid (D2); the time is measured on one MP4 test, t3998, before and after (tasks.md).
- [A door is called without `no_gpu`] → it panics with its words, as before; the skip stays in `no_gpu`.
- [t4644's second half costs a shadow's compile on lavapipe] → taken: it is what makes the first half read.

## Migration Plan

No product changes; nothing to migrate. For a new test: one that exports takes `backends()` or the three doors; one
that measures the preview's warm worker or its shadow takes `engine()` or `GpuFxEngine::new` by hand.
