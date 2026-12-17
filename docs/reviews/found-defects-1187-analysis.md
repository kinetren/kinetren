# Analysis: found-defects 1187 (SIGSEGV in `pipeline-warm`, FFmpeg 9 container, lavapipe/LLVM 15)

spec-engine, 2026-12-09. Read only, on orch c67921a3. Nothing was built or run.

**Short answer.**
- Hypothesis (a) is refuted by the code. Hypothesis (c) is refuted as a cause: the exit only happened to be
  where t4106 faulted.
- What stands is a generalized form of (b). On a software device, the warm thread compiles in LLVM while other
  threads of the same process compile, draw or destroy devices on the same llvmpipe screen. Our design does
  this on purpose: the shadow device, in-frame compiles and engines built on threads.
- The stack in the container (Ubuntu 22.04: Mesa 23.2, libLLVM-15) has a known crash in LLVM's code generation
  under llvmpipe. The same crash is gone with Mesa 24 and LLVM 18 ([Launchpad 2072335][lp]).
- This is not proven. Which of the concurrent users meets the warm thread's compile is not known. The next
  red's all-thread stack decides it.
- The fix sketch serializes LLVM work per process on a CPU adapter. The test that holds the warm thread
  mid-compile while the device drops is green on the current code, so it cannot be this defect's regression
  test. The tests below check the gate instead.

## (a) A device or pipeline cache dropped under the warm thread: refuted

- `Compiled::enqueue` spawns `pipeline-warm` with `me = self.clone()`, an `Arc<Compiled>`. `Compiled` owns
  `device: Arc<wgpu::Device>`, the queue, every pipeline and the `DiskCache`'s `wgpu::PipelineCache`. Dropping a
  test's `GpuExec` or `GpuFxEngine` drops only its own reference. The device lives until the warm run returns.
- kt-gpu never calls `Device::destroy()` (grep: no `.destroy()` in `src/libs/kt-gpu/src`).
- The Vulkan instance is process-static: `context::instance` `Box::leak`s it. The loader therefore never
  `dlclose`s the ICD, and libLLVM is never unloaded or re-initialized mid-process.
- `GpuFxEngine::drop` frees textures and buffers, not the device.

No owner can free memory that a compile on the warm thread reads, by our references. This holds for every owner
of the warm worker: kt-gpu `for_device` with or without KEPT, kt-engine tests' executors through
`kt_gpu::testkit`, kt-cli, and kt-app. All of them reach the worker only through `Arc<Compiled>`.

## (c) The exit hook racing a compile: refuted as a cause

- `context::instance` calls `exit::device_opened()` → `end_before_libraries()` after the drivers load.
  `on_exit` hooks run newest first, so `end` runs before libLLVM's `__cxa_atexit` destructors.
- `end` runs `wait_background`, which waits for `Busy` up to `EXIT_WAIT`, then calls `_exit`. `_exit` runs no
  destructor. Even when the 10 s wait expires, the compile still in flight is killed, not freed under.
- `pipeline-warm` holds `Busy` for its whole run.

So in t4106 the main thread was waiting in `wait_background` while the warm thread was still compiling, and the
compile faulted during that wait. The fault in t3998, mid-test and 204 s in, is the same event with no exit
nearby. Both are "the warm thread faults inside LLVM's codegen", and the exit is incidental.

## What stands: concurrent LLVM work in one process on lavapipe

**The warm thread is never the only LLVM user.** On a software adapter `Compiled.shadow` is true (spec
`video-plan`: "a software rasterizer whose frames a person watches SHALL warm a shadow device"). Then:

1. **The shadow device is opened and destroyed on every warm run.** `run()` opens it lazily
   (`open_shadow` → `GpuContext::new_headless()` → `Compiled::compile`, a full pipeline set) and drops it when
   the queue empties. That is a whole VkDevice created, compiled for and destroyed, again and again. It sits
   on the same static instance, so on the same lavapipe physical device and the same llvmpipe screen.
   Its pipelines and shader variants are freed at that drop, on the warm thread, while other threads compile.
2. **In-frame compiles on the same device.** `run_settled` → `run_pipe` → `render_pipe`, `plane_pipes`'
   `get_or_init`, and the compute host's in-frame creation run on frame threads beside the warm thread's
   `compile_run`/`compile_shape`. `gl_gate` serializes these only on GL. On Vulkan nothing does, by design:
   Vulkan allows concurrent pipeline creation.
3. **Draw-time variant compiles.** llvmpipe compiles fragment-shader variants when a draw executes. The warm
   thread's `kit.draw` submits; `wait_frames` only delays it and does not exclude a frame that starts after.
4. **Other tests in the same binary.** At the suite's 9 threads, each test opens its own device and warm
   worker. That means several warm threads, several shadows opened and destroyed, and engines compiled on
   threads, all in one process on one screen.

**Why this fits the evidence.**
- The faults show list corruption: a write through `0x400000018` in `ilist addNodeToList`, and a jump to an
  address on the thread's own stack. That is memory reused under LLVM, either a data race or a use-after-free.
  It is not a bad pointer of ours: none of our memory reaches LLVM.
- It happens only in the container. The host's Mesa and LLVM are newer, and the reported crash is gone there.
- It did not reproduce under gdb (18 runs). Under gdb the threads are serialized and slowed, so the timing of
  a race changes.
- [Launchpad 2072335][lp] reports a crash in LLVM codegen (`llvm::CmpInst::Create` in libLLVM-15) under Vulkan
  llvmpipe on Ubuntu 22.04 with Mesa 23.2.1. It is gone on Mesa 24.1 with LLVM 18. Upstream closed it as "not
  reproducible in latest Mesa". The page does not say whether threads are involved.

**What is not settled from here.**
- Lavapipe 23.2 may already serialize compiles within one VkDevice. If so, item 2 is safe and items 1, 3 and 4
  (several devices on one screen, a device destroyed while another compiles) are the suspects.
- The Mesa pages that would say this (MR 16331 "enqueue pipeline destruction", which per its search summary
  avoids "races in llvmpipe related to … global shader variant lists", and issue 8137) refused an automated
  read.

## Evidence to take next

1. **The next red's all-thread stack.** `nextest-gdb.toml` and `gdbwrap.sh` are already in the orchestrator's
   notes. Look for a second thread in `libLLVM`, `libvulkan_lvp` or `llvmpipe_*`/`lvp_DestroyDevice` at the
   fault. Another warm thread or the shadow's drop points at items 1 and 4. A frame thread in
   `create_render_pipeline` points at item 2.
2. **Three arms in the container, light and one at a time.** Run t3998 and t4106 with `--stress-count` under
   946's busy loops:
   - as is;
   - with no shadow (a measurement switch, `KT_GPU_SHADOW=0`, as `KT_BG_DURING_PLAY=0` was);
   - with the gate below.

   The fault is rare, so this ranks the arms and does not prove one. Arm 1 alone may settle it.

## Fix sketch

**One LLVM gate per process on a CPU adapter.** Today `Compiled::gl_gate` is a per-device mutex that exists on
GL only. Make it a `gate()` that returns:
- on GL, the device's mutex, as now;
- on a CPU adapter (`info.device_type == Cpu`, which covers lavapipe and llvmpipe), a **static** process-wide
  mutex, because all such devices share one screen and one LLVM;
- elsewhere, `None`.

Take it around:
- every pipeline creation (`render_pipe` and the compute host's creation);
- `Compiled::compile`;
- the warm draw (`warm_batch` already takes `gl_gate`);
- the drop of a `Compiled`, including the shadow at the end of a warm run, and `GpuFxEngine::drop`, which
  already takes `gl_gate`.

A frame on a software device already waits behind the warm draw on the single queue thread, so the cost is
small. The holds watcher names any wait.

**The shadow lives for the process.** Keep the shadow device open for the life of its `Compiled`, not one warm
run. Dropping it under the gate is the minimum; not reopening it removes the repeated device create and destroy
on the shared screen.

**Write down the reason.** It goes into kt-gpu's CLAUDE.md and `video-plan` design.md: "on a CPU adapter every
LLVM use in the process passes one gate: lavapipe on Mesa 23 / LLVM 15 corrupts codegen memory under
concurrent use (found-defects 1187)".

## Tests (spec-engine's block; t4551, t4552 proposed)

The crash itself cannot be reproduced deterministically: it is a data race inside the driver. The seam asked
for (hold the warm thread mid-compile while the device drops) would be green on c67921a3, because the warm
thread owns its device, so it would guard nothing. The deterministic tests check the gate:

- **t4551.** On a CPU adapter, a seam (`kt_gpu::testkit::park_in_gate_for_tests`) parks the warm thread inside
  the gate during a `compile_run`. A second device's engine build, and an in-frame `run_settled` on the first
  device, do not enter pipeline creation until the seam releases. A static counter of concurrent entries
  inside the gate stays at most 1, and the holds record names the wait. It is red on the current code, where
  the second creation enters at once.
- **t4552.** On a CPU adapter, a warm worker that runs, empties and runs again opens its shadow once, and the
  shadow's drop passes the gate. A counter of shadow opens equals 1 after two runs. It is red on the current
  code, which opens two.

Both need a software adapter: they run where the testkit's device is one (the container's lavapipe), and
elsewhere they skip, saying so. How the testkit picks lavapipe on the host is for the executor to check.

[lp]: https://bugs.launchpad.net/bugs/2072335
