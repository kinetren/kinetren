# Tasks: llvm-gate-1187

> Found-defects 1187. Tests t4551, t4552 (t2515 keeps the shadow's rule). The container's stands were run by the
> orchestrator on orch's tip (task 3.1, 2026-12-17); the change is archived after them.

## 1. The gate
- [x] 1.1 `llvm_gate.rs`: the re-entrant process gate, on a CPU adapter (`KT_LLVM_GATE=0` takes it away, for the stands), its wait named in the trace; t4551 (`src/libs/kt-gpu/tests/llvm_gate.rs`)
- [x] 1.2 every LLVM use passes it: `render_pipe` (its six callers), `Compiled::compile` (the disk tier's read before the pass), the compute host's `pipe` and `compile`, the held planes' and the surface's planes' callers, the warm draws, `Compiled::drop` and `GpuFxEngine::drop`; the walk and the lock order are in design.md
- [x] 1.3 the shadow device lives as long as its `Compiled` (`KT_GPU_SHADOW=0`, `KT_GPU_SHADOW=run`: the stands' switches) and moves no run form (`cache_only`); t4552, t2515 (`src/libs/kt-gpu/tests/fused_runs.rs`)

## 2. The host
- [x] 2.1 `cargo check --workspace --all-targets` green; clippy of kt-gpu clean on the touched files; kt-gpu under the machine's lock 157 of 157 (lavapipe: the host has no card)
- [x] 2.2 red on the code before: t4552 with `KT_GPU_SHADOW=run` ("the shadow opened again for the second run: 2 against 1"); t4552 without 1.3's rule ("a run shape moved the forms twice: 2 against 1"); t2515 without it 3 of 3; t4551 with the gate off does not pass
- [x] 2.3 the gate's price on the host's lavapipe (the review's A2), with and without `KT_LLVM_GATE=0`, a cold cache: none at an open within the noise, half a second at an export's start (design.md, "The gate's price"); found-defects 1198

## 3. The container
- [x] 3.1 (2026-12-17, 00:44–02:43, the orchestrator's run of `stands-1187.sh` on orch's tip `8be2b311`, 119 min; the canary caught, the build 10 min 48 s) the three stands in the FFmpeg 9 container (as is `KT_LLVM_GATE=0 KT_GPU_SHADOW=run` / no shadow `KT_LLVM_GATE=0 KT_GPU_SHADOW=0` / with the gate), t3998 ×4 and t4106 ×60 beside 16 busy loops, under gdb: as is, t4106 faulted twice (runs 30 and 39) — the finish run's signature; with the gate, no fault in 64 runs; with no shadow, no fault in 64 runs. The user is named by the arms, not by the stacks — the shadow's device per run — and as a ranking only: of the 75 other threads none stands in LLVM, lavapipe or llvmpipe at a fault; both faults are the second of the finish run's two signatures (after `test result: ok`, in t4106, where there is no export), and the first did not repeat in 12 runs; the gate's arm changed two things at once, the gate and the kept shadow, and the arm without the gate is clean too, so what exactly cures the three arms do not say — the two separating arms (the gate with the shadow per run; `KT_LLVM_GATE=0` with the kept shadow; 20 minutes each) were not run and are the next small branch's to ask the orchestrator for, after the stage. A ranking, not a proof. Row 1187 has the numbers, the files and the limit; row 1199 the side of the table (a run of t3998 about 2.5 minutes shorter with no shadow — a test's process, its engines opened by the testkit with a shadow)
- [x] 3.2 What's new line, of only what the stands showed: the crash while closing on a computer without a graphics card — seen in the FFmpeg 9 job, twice in 64 runs under the stand's conditions, in none of 64 with the change; the work on graphics pipelines there goes one step at a time now. (The first writing said "at the end of an export": no file shows an export — both faults came in t4106, which has none, and the product's export opens no shadow at all; set right by the review's condition 1)
- [x] 3.3 archive the change; stage 28's finish run (the orchestrator's; the version is in the stage's row of `docs/owner-checks.md`)
