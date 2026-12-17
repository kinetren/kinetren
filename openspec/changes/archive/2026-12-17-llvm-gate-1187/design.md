# Design: llvm-gate-1187

## Context

- The defect and the analysis that stands: proposal.md, "Why"; `docs/reviews/found-defects-1187-analysis.md`.
  Hypothesis (a) — a device or a pipeline cache dropped under the warm thread — is refuted by the code (the worker
  owns an `Arc<Compiled>`, the instance is leaked, kt-gpu never calls `Device::destroy`). Hypothesis (c) — the exit
  hook racing a compile — is refuted as a cause (`exit::busy`, `end_before_libraries` `_exit`s before libLLVM's
  destructors; the exit is only where t4106 happened to fault). What stands: concurrent LLVM work in one process on
  one llvmpipe screen, which our design makes on purpose.
- Where LLVM is used on such an adapter (`grep` over `src/` for `create_render_pipeline`,
  `create_compute_pipeline`, `create_shader_module`, `create_pipeline_layout`, `create_sampler`,
  `ShaderSource::`): six sites, all in kt-gpu (the walk is below). llvmpipe also compiles a shader's variant at
  its first DRAW, on the device's queue thread.
- Constraints that shaped it: kt-gpu's rules — a warm draw never stands in front of a frame (pipeline-prewarm D2b),
  a lock a frame holds is named (`holds`) and no file sits under one (found-defects 835), the gl gate is taken
  before anything else on a GL device (gl-context-holder), an export's software devices compose in parallel
  (gpu-render-hardening D1), every background GPU thread holds the exit (`exit::busy`).

## Goals / Non-Goals

**Goals:**
- On a CPU adapter, one user of LLVM in the process at a time, for every use our code makes.
- No new deadlock and no new wait for a frame: the holder of the gate waits for nothing a frame must do.
- A test of the gate that runs on every machine (a card's too), and a test that a shadow is opened once.
- Switches to measure the cause in the container (as is / no shadow / with the lock), never settings.

**Non-Goals:**
- Proving which concurrent user met the warm thread's compile: the container's stands rank the arms, on the
  committed sha (below).
- A gate around every frame, or around a device's opening and its drop when no pipeline of ours was made on it
  (Decisions, D7).
- Anything on a card: no gate there.

## Decisions

**D1. One static, re-entrant gate, keyed by the adapter's type** (`llvm_gate.rs`). `gated(device_type)` is true for
`wgpu::DeviceType::Cpu` — lavapipe and llvmpipe, on Vulkan and on GL (wgpu-hal types a GL renderer holding "llvmpipe"
as CPU) — and false for a card. `pass(gated, role)` returns a guard: a `Mutex<State { owner, depth }>` and a
condvar; the owner re-enters by depth, another thread waits. The wait is named in the trace (`holds::note_wait`,
"llvm gate"). `KT_LLVM_GATE=0` takes the gate away (read once): a measurement switch.
*Why not the per-device `gl_gate` made process-wide*, as the analysis sketched: the GL gate exists for a device's
one EGL context and is taken by every call of ours into a GL device; the LLVM gate is taken by six kinds of places
only, on Vulkan as well. Two gates with two rules are read more easily than one with two.

**D2. Who passes it** — the walk over `src/`:

| LLVM use | Where | How it passes |
|---|---|---|
| the engine's pipelines (the fixed pipes, the plugin pipes, display, `geom_fused`) | `compiled.rs` `render_pipe`, called four times from `Compiled::compile` | `render_pipe` passes it itself; `Compiled::compile` holds one pass for the whole set |
| a run shape's pass (`point_run`), a geometry shape's (`geom_shape`) | `render_pipe` from `run_pipe` (`compile_run`, `run_settled`) and `compile_shape` | the same, with the device's `llvm_gated` |
| the compute host's pipelines | `compute.rs` `ComputeDevice::pipe`, `compute::compile` (t1651, fx-video-codec's tests) | a pass each; `compile`'s pipeline goes inside its pass |
| the held planes' pipeline | `engine.rs` `held_pipeline`, one caller `Inner::convert_held` | the caller takes `Compiled::llvm()` around the creation |
| the surface's planes | `surface.rs` `pipes`, one caller `Compiled::plane_pipes` | the pass inside `get_or_init` |
| the warm worker's draws | `warm_batch`, `compile_run`, `compile_shape` | a pass over the submit and the wait for its own submission, so the driver's compile of that draw on the queue thread is under it too |
| a `Compiled` dropped | `Compiled::drop`: `drop_pass`, declared LAST, taken in `drop` | the pipelines, layouts, the kit, the disk cache and the shadow `Compiled` go inside it; the device dies with its last resource, there |
| an engine's frame state dropped | `GpuFxEngine::drop` | `Compiled::llvm()` after the gl gate, around `inner` (the held planes' pipeline) |
| the eframe/egui-wgpu pipeline of the interface | `vendor/eframe/src/native/wgpu_integration.rs` | not ours and not gated: the painter is made (line 231) before the app's creator runs (line 340), so before any engine of ours; it is made again only for a new surface format or a lost device |
| a device dropped with no pipeline of ours on it (a refused `build`, `open_shadow`'s other adapter, `new_d3d12`, `adapter_facts`) | `context.rs` | not gated (D7) |
| a frame's first draw of a pipeline (the driver's variant compile on the queue thread) | every frame path | not gated (D7) |

`Compiled::compile` is the one door to an engine's pipelines: `for_device` (the display's `new_kept`, a headless
engine, an export's, the preview's off the display, a side engine's, a sibling's — a sibling shares its `Compiled`)
and `open_shadow`. `compute_check` (`compile_check`) goes through it as well.

**D3. The holder's rules — no deadlock.** The gate is always the LAST lock a thread takes:
- `KEPT` → the gate (`for_device` compiles under `KEPT`); the gl gate → the gate (every site on a GL device takes
  the gl gate first); a compute `slot` → the gate (`ComputeDevice::pipe`); a frame's `inner` → the gate
  (`convert_held`, `run_settled` from `bind_runs`, `plane_pipes` from the surface path); `exit::busy` → the gate.
- The holder takes none of `inner`, `runs`, `shapes`, `KEPT`, `opening`, the gl gate or a compute slot:
  `run_settled` drops its `runs` guard before `run_pipe` and takes it again after; `compile_run` and `compile_shape`
  take `runs`/`shapes` after their pass has gone; `open_shadow` opens the device before `Compiled::compile` passes.
- The holder never waits for a frame: `warm_slots` calls `wait_frames` before `warm_batch`; `compile_run` and
  `compile_shape` compile their pipeline, call `wait_frames`, then pass (a frame that starts after the wait waits
  for one warm draw behind it, which ends by itself); `Compiled::compile` runs on a device nothing composes on yet.
  What the holder may wait for: the warm worker's submission — and with it everything the device's queue holds
  before it, for the wait of a submission returns when the queue has run down to it (`warm.rs`, `warm wait`:
  `crate::wait_for(device, sub)`), so the holder stands as long as the draws ahead of it; the error scopes of
  what it created; the ring's room (a waiter completes the oldest piece on that piece's device — gpu-arbiter,
  row 662); another user's compile.
- No file under it: `DiskCache::open`'s read is before the pass in `Compiled::compile`; `DiskCache::save` is the
  worker's last act of a run, outside any pass (found-defects 835).

**D4. The shadow lives with its pipelines.** `Compiled.shadow_dev: OnceLock<Option<Box<Compiled>>>`: opened by the
warm worker at its first job that wants it (`shadow_for`), kept while these pipelines live, dropped inside
`Compiled::drop`'s pass. Before, `run()` opened it for a run and dropped it at the run's end: a device made,
compiled for and destroyed on the shared screen again and again — one of the concurrent users the analysis names.
The worker's `run` is split in two: `jobs` (the queue, until it is empty) and then `drop(self)`, `drop(busy)`: the
pipelines and the shadow still go before the exit's guard is released (pipeline-prewarm D10).
*Revision: pipeline-prewarm D2b — "opened at the first job of a run that wants it, dropped with the run" — is
replaced by "opened at the first job, dropped with its pipelines"; reason: found-defects 1187.* `KT_GPU_SHADOW=run`
gives the old form back to a stand, `KT_GPU_SHADOW=0` no shadow at all.
A device that does not open (another adapter answers) is remembered as `None` for these pipelines: no reopen on
every run, which was the mechanism.

**D5. The shadow moves no run form.** Kept, the shadow compiles a run shape at once — before, the run began with
its opening (1–2 s), and the frames that asked the shape were over. The shadow's `compile_run` ended in
`forms_moved()`, and nothing made it wait for the WATCHED device's frames (its own `frames` is always 0): the
process-wide revision moved inside the first frame, that frame was not kept, and the second ask was composed again —
t2515 red 3 of 3 on lavapipe, green 3 of 3 on the code before. No frame composes on a shadow: its shapes are the
driver's cache, nobody's form. `Compiled.cache_only` (true from `open_shadow`) and `compile_run` moves the revision
only on a device frames compose on. t4552 holds it: a run shape moves the revision ONCE (twice without D5).
t2515 asks its pair again while the worker compiles the shape the first ask brought (the half it always had — "after
the shape compiled the plan is composed again" — now lands between the two asks when the watched device's compile
wins the race); once nothing compiles, the second ask must be the memo's, at most sixteen pairs.

**D6. The seam and the counters (tests).** `llvm_gate` counts the threads waiting and the most ever inside;
`park_warm_for_tests` makes the next `pipeline-warm` thread to pass park inside the gate until released;
`set_every_adapter_for_tests` stands the gate on every adapter, so t4551 runs on a card's machine where no CPU
adapter exists. Both tests are one binary, serialized by a mutex: the counters are the process's.

**D7. Rejected.**
- *A gate around every frame*: an export's devices per frame worker exist to compose in parallel on llvmpipe
  (gpu-render-hardening D1); the frame's variant compile on the queue thread is the frame's own.
- *Gating a device's opening and its drop when no pipeline of ours is on it*: not in the analysis; the stack of the
  next red (the stand's gdb) says whether one stands there. Named in D2 so the walk does not lose it.
- *A bound on the wait at the gate*: a holder is a compile; on a software device a compile is seconds on an empty
  cache and the wait is named in the trace (`gpu_wait`, "llvm gate"). The GL gate has no bound either.

## Risks / Trade-offs

- [A frame that compiles inside itself on a software device (`run_settled`, the surface's planes, the held planes'
  pipeline) waits behind another device's compile] → it holds `inner` and waits for the gate; the holder never
  takes `inner` and never waits for a frame (D3); the wait is a trace record.
- [A shadow kept is a device more alive for the engine's life: its pipelines and kit on the adapter's memory] → one
  per watched software engine, what every run opened before and for longer in sum; an export's engines have none.
- [The watched device's compile of a shape follows the asking frame at once, where the shadow's opening used to
  delay the revision's move by a second] → one recomposition, as before, at another moment; tests that ask a plan
  twice compose it once more when the move lands between (t2515 asks again).
- [The cause is a hypothesis: the gate may not be the whole of it] → the stands (below) ranked the arms on orch's tip:
  the stand as is faults, the arm that ships does not; which of its two cures did it, the arms do not say.

## The stands (the FFmpeg 9 container, 2026-12-17)

Run by the orchestrator on orch's tip `8be2b311` (this change's merge), 00:44–02:43, 119 min, with `stands-1187.sh`
(the executor's runner; the files are in the orchestrator's notes folder, `stands-1187/8be2b311-20261217-004358/`).
The canary was caught and the build took 10 min 48 s; no assertion, no timeout, no run that did not run. A stand:
t3998 (`export_totals`) ×4 and t4106 (`persistent_cache`) ×60, one process at a time under gdb beside 16 busy loops.

| stand | switches | t3998 | t4106 | wall |
|---|---|---|---|---|
| `asis` | `KT_LLVM_GATE=0 KT_GPU_SHADOW=run` | 4 runs, no fault (5 min 48 s a run) | 60 runs, **2 faults** (runs 30 and 39; 20 s a run) | 43 min 21 s |
| `gate` | neither | 4 runs, no fault (5 min 15 s) | 60 runs, no fault (17 s) | 38 min 11 s |
| `noshadow` | `KT_LLVM_GATE=0 KT_GPU_SHADOW=0` | 4 runs, no fault (2 min 42 s) | 60 runs, no fault (14 s) | 25 min 48 s |

Both faults are the second of the finish run's two signatures: `SIGSEGV in thread "pipeline-warm"` at
`llvm::ilist_traits<llvm::MachineInstr>::addNodeToList`, after `test result: ok`, in t4106, where there is no export;
the main thread in `exit::wait_background`, the frame chain broken (a jump onto the thread's own stack). The finish run's
other signature, the fault mid-test in t3998, did not repeat in 12 runs. At both faults the 75 other threads of the process
all wait in libc or a syscall — the llvmpipe workers, the test's threads, the other warm worker — and none stands inside
libLLVM, lavapipe or llvmpipe at that moment: the damage is done before the fault, and the user is named by the arms, not
by the stacks. They name the shadow's device per run: with it the fault comes (2 of 64), without any shadow it does not,
and in the arm that ships it does not. This reading was written at 01:43, before any of their lines was read (the first
arm had ended by then, the second had not): the gate holds under the same conditions. That is half of it: the gate's arm
changed two things at once, the gate and the kept shadow (the table above), and the arm without the gate is clean too —
what exactly cures, the three arms do not say. Two arms would separate them, the gate with the shadow per run and
`KT_LLVM_GATE=0` with the kept shadow, 20 minutes each; they were not run and are not needed before master — the next
small branch asks the orchestrator for them, after the stage. A ranking, not a proof: two faults in 64 against none in
64; with no cure at all, 64 clean runs come about by chance roughly once in eight. The FFmpeg 9 job of every finish run
stays the standing witness.

The side of the table: a run of t3998 is about 2.5 minutes shorter with no shadow at all (found-defects 1199) — and that
process is one the product's export never has: t3998's engines come from the testkit's `test_engine()`, opened with a
shadow, where the product's export opens its engines without one.

## What the host showed (2026-12-15)

The host has no video card (`card0` is the VM's bochs display): every run is lavapipe ("llvmpipe (LLVM 20.1.2,
256 bits)", Mesa 25.2.8), the gate on and the shadow kept — the path of the container on a newer LLVM.
- `cargo check --workspace --all-targets`: green.
- t4551, t4552: green. t4552 red with the shadow per run (`KT_GPU_SHADOW=run`, the code before): "the shadow opened
  again for the second run: 2 against 1". t4552's third assertion red without D5: "a run shape moved the forms
  twice: 2 against 1".
- t2515: red 3 of 3 with the shadow kept and no D5; green 5 of 5 with it.
- The whole crate under the machine's lock: in `docs/found-defects.md` row 1187 and the executor's report.

## The gate's price (2026-12-17, the review's A2)

On the host, 02:44–02:46, the stands just ended and nothing else heavy on the machine; a cold cache a run; one run
each. Without the program's window, which an executor never starts: `kt-cli preview` of the demo project for an
open (`--cold`, with one device as the editor shares its window's, and with two), and `kt-cli export … libx264
--range 0 2` for an export of 60 frames on 4 engines. The traces were read through `kt_time::trace::load`: a
`GpuWait` named "llvm gate" carries the role and the thread.

| | with the gate | `KT_LLVM_GATE=0` |
|---|---|---|
| an open, one device: the engines made by, the first frame | 1.48 s, 1.52 s | 1.52 s, 1.56 s |
| an open, two devices | 1.51 s, 1.55 s | 1.47 s, 1.54 s |
| the export: the engines made by, the first frame, the run | 3.26 s, 13.74 s, 14.71 s | 1.93 s, 13.19 s, 14.17 s |
| the longest wait at the gate on a frame's path (open, open, export) | 0.69 s, 0.59 s, 1.61 s | — |
| the longest wait at the gate of a warm worker (open, open, export) | 7.46 s, 7.72 s, 10.13 s | — |
| the export's run: processor seconds | 23.2 s | 57.3 s |

The price: at an open none within the noise (0.04 s between the engines and the first frame in all four runs); in an
export four engines compile one after the other, and the first frame comes half a second later than with four
compiles at once — which burn 2.5 times the processor seconds for it. A thread on a frame's path stood at the gate
at most 1.6 s, a warm worker at most 10 s. What the price is not: the export's first frame waits about 10 s after
its engines are made in both arms — four warm workers, 72 spans, 41–44 s of compiles in all, and no frame draws a
pipeline cold (found-defects 1198).

Limits: one run each, so differences under 0.1 s are noise; the host's LLVM 20, not the container's 15; the demo
project. The stands' own lines say the same of the shipping arm against the code before it with the shadow per run
(5 min 15 s against 5 min 48 s a run of t3998, 17 s against 20 s a run of t4106).
