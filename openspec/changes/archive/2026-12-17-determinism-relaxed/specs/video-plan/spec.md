## MODIFIED Requirements

### Requirement: Determinism — byte-for-byte on one device
Determinism SHALL hold at three levels:

1. **Exact everywhere: inputs and decisions.**
   - The model, the file's text, undo, and every key and hash computed from inputs.
   - Every count, and every structural decision: which frames and samples, in what order, which events, which program.
   - Integer kernels and formulas, and noise seeds.
2. **Repeatable.** Video and audio SHALL be byte-for-byte identical between runs of one build on one machine and device.
   This means:
   - no atomics in reductions;
   - a fixed order of passes and sums;
   - zeroing load ops;
   - a shader ping-pong composite of two accumulators.

   The order SHALL be fixed, and a change MAY choose a new one.
3. **Within tolerance.** Across machines, devices, drivers, operating systems, processors and builds, results SHALL stay
   within the tolerance classes of the stored references:
   - `FrameTol` for video;
   - `AudioTol` for audio (capability `audio-render`).

A golden reference of a result SHALL be a stored frame or stream compared through its class, never a hash of the result.
Wall-clock time in offline paths MUST NOT be read.

Why: the owner, 2026-11-30 (Q87): "we cancel the strictness of the \"byte for byte\" rule … it must be relaxed". Inputs and decisions are
exact for free. Run-to-run equality is cheap and keeps the kept stores invisible, the trials comparable and the tests
reproducible. Last bits across machines and builds cost frozen math, SIMD twins and per-platform goldens, and nobody sees or
hears them.

#### Scenario: Two engines on one adapter and a "dirty" pool
- **WHEN** two independent GPU engines execute one plan, and the texture pool of the first is dirtied by other plans (a geometry series, a K×-barrier)
- **THEN** the frames are byte-for-byte equal; recomputation with a dirty pool and a plan-cache hit give the same bytes
- **TEST** t183 (`src/libs/kt-gpu/tests/parity.rs`), t187b (`src/libs/kt-gpu/tests/pan3d.rs`), t184b — GPU export is deterministic on the device (`src/libs/kt-gpu/tests/gpu_render.rs`)

#### Scenario: The export reference is stored, not hashed
- **WHEN** the reference project's raw streams are rendered on any shipped platform
- **THEN** the video frames are within `FrameTol` of the stored frames and the audio within `AudioTol` of the stored stream, with one reference for every platform; two runs on one machine give the same bytes
- **TEST** t11 (`src/libs/kt-engine/tests/golden_export.rs`), t4182 (`src/libs/kt-engine/tests/golden_export.rs`)
