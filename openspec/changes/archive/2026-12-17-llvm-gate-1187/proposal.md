# Proposal: llvm-gate-1187

> Found-defects 1187. Base orch `448016a7`; the analysis by spec-engine (`docs/reviews/found-defects-1187-analysis.md`,
> b95c4391). Tests t4551, t4552 (t2515 holds the shadow's rule). Executor mosh-sharp, 2026-12-15.

## Why

Stage 28's finish run in the FFmpeg 9 container (Ubuntu 22.04: Mesa 23.2, libLLVM 15, lavapipe) died by SIGSEGV in
the `pipeline-warm` thread — t3998 after 204 s, mid-test, and t4106 after its "test result: ok" — each time inside
LLVM's code generation (`ilist<MachineInstr>::addNodeToList`, a jump onto the thread's own stack): memory under a
compile was freed or overwritten. Not reproduced in 18 runs under gdb; not seen on the host's Mesa 25.

What the analysis left standing: on a software rasterizer the warm worker compiles in LLVM while other threads of
the same process compile, draw or drop devices on the same llvmpipe screen — every lavapipe device shares one
screen and one LLVM. Our design makes that concurrency on purpose: a shadow device opened, compiled for and
destroyed on every run of the worker, in-frame compiles of the settled form, engines built on threads, an export's
device per frame worker. A crash of that kind in LLVM 15's code generation under Vulkan llvmpipe on Mesa 23.2 is
reported (Launchpad 2072335) and gone with Mesa 24 / LLVM 18. Which of the concurrent users meets the warm
thread's compile is not known: the container's stands rank them (design.md, "The stands").

## What Changes

- **One re-entrant, process-wide LLVM gate on a CPU adapter** (`kt_gpu::llvm_gate`). It is passed by every pipeline
  creation (the engine's set, a run shape's, a geometry shape's, the compute host's, the held planes', the surface's
  planes'), by a whole engine's compile, by the warm worker's draws and by the drop of compiled pipelines, the warm
  worker's shadow device among them. At most one user is inside at once. A card has no gate: its compiler is not
  shared this way and Vulkan allows concurrent creation.
- **Its holder never waits for a frame** and never takes a lock a frame holds while the frame waits for the gate;
  no file is read under it.
- **The shadow device lives as long as its pipelines**: opened once, at the warm worker's first job, dropped with
  them inside the gate. Before: opened, compiled for and destroyed on every run of the worker.
- **A run shape the shadow compiles moves no run form**: the revision moves once for a shape, on the device a
  frame composes on.
- `KT_LLVM_GATE=0`, `KT_GPU_SHADOW=0` and `KT_GPU_SHADOW=run`: measurement switches of the container's stands,
  never settings (design.md).

## Capabilities

### Modified Capabilities

- `video-plan`: a requirement of its own — on a CPU adapter the process's LLVM has one user at a time; the warm
  worker's shadow opens once and moves no run form (t4551, t4552).

## Impact

- kt-gpu: `src/llvm_gate.rs` (new), `compiled.rs` (the gate around `Compiled::compile`, `render_pipe`, the warm
  draws and `Compiled::drop`; the shadow kept in `shadow_dev`; `cache_only`), `compute.rs` (`pipe`, `compile`),
  `engine.rs` (`GpuFxEngine::drop`, the held planes' pipeline, the shadow's condition), `lib.rs`; tests
  `tests/llvm_gate.rs` (new), `tests/fused_runs.rs` (t2515 asks its pair again while a shape compiles).
- Everything downstream opens engines through kt-gpu and needs no edit (kt-engine's `VideoGpuExec` executors,
  kt-app, kt-cli): the workspace's check is green.
- `docs/found-defects.md` row 1187; `src/libs/kt-gpu/CLAUDE.md` (the writing rule); this capability's `design.md`.
