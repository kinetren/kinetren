# Tasks: llvm-gate-1187

> Found-defects 1187. Tests t4551, t4552 (t2515 keeps the shadow's rule). The container's stands run on the committed
> sha when the orchestrator says how (task 3.1); the change is archived after them.

## 1. The gate
- [x] 1.1 `llvm_gate.rs`: the re-entrant process gate, on a CPU adapter (`KT_LLVM_GATE=0` takes it away, for the stands), its wait named in the trace; t4551 (`src/libs/kt-gpu/tests/llvm_gate.rs`)
- [x] 1.2 every LLVM use passes it: `render_pipe` (its six callers), `Compiled::compile` (the disk tier's read before the pass), the compute host's `pipe` and `compile`, the held planes' and the surface's planes' callers, the warm draws, `Compiled::drop` and `GpuFxEngine::drop`; the walk and the lock order are in design.md
- [x] 1.3 the shadow device lives as long as its `Compiled` (`KT_GPU_SHADOW=0`, `KT_GPU_SHADOW=run`: the stands' switches) and moves no run form (`cache_only`); t4552, t2515 (`src/libs/kt-gpu/tests/fused_runs.rs`)

## 2. The host
- [x] 2.1 `cargo check --workspace --all-targets` green; clippy of kt-gpu clean on the touched files; kt-gpu under the machine's lock 157 of 157 (lavapipe: the host has no card)
- [x] 2.2 red on the code before: t4552 with `KT_GPU_SHADOW=run` ("the shadow opened again for the second run: 2 against 1"); t4552 without 1.3's rule ("a run shape moved the forms twice: 2 against 1"); t2515 without it 3 of 3; t4551 with the gate off does not pass

## 3. The container
- [ ] 3.1 the three stands in the FFmpeg 9 container on the committed sha (as is `KT_LLVM_GATE=0 KT_GPU_SHADOW=run` / no shadow `KT_LLVM_GATE=0 KT_GPU_SHADOW=0` / with the lock), t3998 and t4106 several times beside busy loops, under gdb; row 1187 gets what they showed
- [ ] 3.2 What's new line once the stands show the cause
- [ ] 3.3 archive the change; `src/scripts/finish.sh` is the orchestrator's (once per stage)
