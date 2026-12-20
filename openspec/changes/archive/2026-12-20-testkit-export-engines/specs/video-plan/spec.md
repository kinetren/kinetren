## ADDED Requirements

### Requirement: A test's export composes on the engine the product's export opens

The testkit of kt-gpu SHALL open the engine a test's export composes on as the product's export opens its own —
through `kt_gpu::export_engine()` and `new_for_export`, which warms no shadow device — in `backends()`, in
`backends_many()` and in the doors built on them (`render`, `render_range`, `export_with`). A test that exports
SHALL start with `no_gpu`: without an adapter it skips (`KT_REQUIRE_GPU=1` makes that a failure), and an adapter that
is there with an engine that does not build is a failure. The tests of the shadow device and of the warm worker
SHALL keep the preview's engine — the shared test engine, or `GpuFxEngine::new` by hand — where the shadow opens as
it does in the program.
Why: found-defects 1199. The testkit opened `test_engine()`, the preview's engine, and on a software Vulkan adapter
every MP4 export through it opened a shadow device and paid its compile before its first frame, on a path the
product's export never walks: in the FFmpeg 9 container a run of t3998 took 5 min 48 s and 2 min 42 s with no
shadow, and the finish run's first fault of found-defects 1187 happened in such a process.

#### Scenario: The testkit's export engine opens no shadow

- **WHEN** on a software Vulkan adapter the engine of `backends()` is warmed as the MP4 export warms its devices
  before the first frame — the core and an effect's passes, then another effect's — and the shared test engine is
  warmed the same way beside it
- **THEN** the count of shadow devices did not move for the export's engine and moved by one for the shared engine;
  with the shadow switched off (`KT_GPU_SHADOW=0`) or on an adapter that is not a software Vulkan one the second
  half says so and is not read
- **TEST** t4644 (`src/libs/kt-gpu/tests/testkit_engine.rs`)

#### Scenario: Every engine of the many-worker path opens none

- **WHEN** `backends_many(3)` opens three engines on a software Vulkan adapter and each is warmed as the MP4 export
  warms its devices
- **THEN** no shadow device opened
- **TEST** t4646 (`src/libs/kt-gpu/tests/testkit_engine.rs`)

#### Scenario: An MP4 export through the testkit opens none

- **WHEN** a project is exported to an MP4 through the testkit's backends, as `export_with` hands them to the export
  — which prewarms every device before its first frame and waits for the worker, the step that opened the shadow on
  the preview's engine
- **THEN** the file holds its frames and no shadow device opened
- **TEST** t4647 (`src/libs/kt-engine/tests/export_totals.rs`)

#### Scenario: The shadow's own door stays the preview's

- **WHEN** the tests of the shadow device and of the warm worker warm an engine they opened by hand
  (`GpuFxEngine::new`) or through `test_engine()`
- **THEN** its shadow opens once for its pipelines and is kept with them, as before the change
- **TEST** t4552 (`src/libs/kt-gpu/tests/llvm_gate.rs`), t2515 (`src/libs/kt-gpu/tests/fused_runs.rs`)
