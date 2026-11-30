## MODIFIED Requirements

### Requirement: Making an audio effect cheaper keeps its bytes
An optimisation of an audio kernel's cost SHALL keep its output within its kind's `AudioTol` class of its stored reference
(capability `audio-render`). These are allowed:

- a new order of sums;
- FMA;
- a lane split;
- a table;
- a cheaper form of a function;
- a cache keyed by everything its answer depends on.

The optimised path SHALL be repeatable on its machine. A change that leaves the class is a change of the sound, recorded
with the reason and the re-stored reference. The kind's digests are held at its defaults and at its heavy settings, and so
is VHS Tape's output switched mid-stream, on the CPU's path and on the baseline path.

Why: the owner, 2026-11-07: "сейчас мы не трогаем vhs-и всякие фильтры по существу, мы сейчас работаем над максимальной
производительностью всего". The sound must not change, but its last bits need not stay: "byte for byte" was relaxed on
2026-11-30 (Q87).

#### Scenario: The optimised kernels give the bytes they gave
- **WHEN** every audio kind renders two seconds of the stimulus at its defaults and at its heavy settings, and VHS Tape's sound switches Hi-Fi → linear, mix → Hi-Fi and Hi-Fi → stereo mix halfway, on the AVX2 path and inside `cpu::with_baseline`
- **THEN** each path gives the same bytes on two runs, and both paths are within the kind's class of its stored reference
- **TEST** t1981 (`src/libs/kt-engine/tests/audio_fx_cost.rs`)
