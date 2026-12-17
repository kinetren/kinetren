# Spec Delta

## ADDED Requirements

### Requirement: On a CPU adapter the process's LLVM has one user at a time
On an adapter that rasterizes on the processor (lavapipe, llvmpipe: every device of it shares one screen and one
LLVM) the program SHALL pass every use of LLVM in the process through ONE gate of the process: the creation of a
pipeline (the engine's set, a run shape's, a geometry shape's, the compute host's, the held planes', the surface's
planes'), a whole engine's compile, the warm worker's draws and the drop of compiled pipelines, the warm worker's
shadow device among them. The gate SHALL be re-entrant on its thread and at most one user SHALL be inside it at
once. Its holder SHALL never wait for a frame (the warm worker waits for the frames composing on its device, then
passes) and SHALL never take a lock a frame holds while the frame waits for the gate. A card — an adapter that is
not the processor — SHALL have no gate. The warm worker's shadow device SHALL open once, at its first job, live as
long as the pipelines it warms and be dropped with them inside the gate. A run shape the shadow compiles SHALL
move no run form: the forms' revision moves once for a shape, on the device a frame composes on.
Why: found-defects 1187 — in the FFmpeg 9 container (Mesa 23.2, libLLVM 15) the warm worker faulted inside LLVM's
code generation while other threads compiled, drew or dropped devices of the same adapter; the shadow, opened and
destroyed on every run of the worker, was one of those users, and kept it moved the revision inside the frame that
asked a shape (t2515 red on lavapipe). The stands of 2026-12-17 named the shadow per run by their arms, not by
their stacks: with it the fault came twice in 64 runs, without it not, and in the arm that ships not — a ranking,
not a proof.

#### Scenario: A CPU adapter's LLVM has one user at a time
- **WHEN** on a CPU adapter (the gate stands on every adapter for the test, so a card's machine runs it) the warm worker is parked inside a pipeline's compile or draw, and a second device's engine is built meanwhile
- **THEN** the second build waits at the process's one LLVM gate until the worker goes on, and never two users are inside it at once
- **TEST** t4551 (`src/libs/kt-gpu/tests/llvm_gate.rs`)

#### Scenario: The shadow device opens once for its pipelines
- **WHEN** on a software adapter the warm worker runs, empties its queue and runs again
- **THEN** its shadow device was opened once and is kept with the watched device's pipelines, dropped with them inside the gate (before: opened, compiled for and destroyed on every run)
- **TEST** t4552 (`src/libs/kt-gpu/tests/llvm_gate.rs`)

#### Scenario: A shape the shadow compiles moves no run form
- **WHEN** on a software adapter the warm worker compiles a run shape no frame met: on its shadow device first, then on the watched device
- **THEN** the forms' revision moved once, for the watched device's compile; a plan asked twice while the worker compiles the shape it asked for is served from the readback memo on the second ask once nothing compiles
- **TEST** t4552 (`src/libs/kt-gpu/tests/llvm_gate.rs`), t2515 (`src/libs/kt-gpu/tests/fused_runs.rs`)
