## MODIFIED Requirements

### Requirement: An audio kernel's block runs at the CPU's level, with the same bytes
An audio plugin state's `process` SHALL run its per-block body through `kt_plugin_api::fast!`. The body is compiled a second
time with AVX2 enabled and taken where the CPU reports AVX2. Otherwise the baseline x86-64 build runs, and on every other
architecture the body runs as built.

The two paths:

- SHALL each be repeatable on their machine;
- SHALL stay within the kind's `AudioTol` class of each other;
- MAY use FMA and a new order of sums.

`KT_SIMD=0` forces the baseline path for the process; `cpu::with_baseline` does so for one thread. A per-sample helper the
body calls is `#[inline]`, or it keeps the baseline code.

Why: SSE2 has no instruction for `floor`/`ceil`/`round`/`trunc`. On the shipped build each one on a per-sample path was a
call into the C library through the PLT, and the loops around them could not use wider registers. Holding the two paths to
the bit forbade FMA; "byte for byte" was relaxed on 2026-11-30 (Q87).

#### Scenario: Both paths give the same bytes
- **WHEN** every audio kind renders on the CPU's path and inside `cpu::with_baseline`, twice each
- **THEN** each path repeats its bytes, and the two are within the kind's class of each other and of its stored reference
- **TEST** t1981 (`src/libs/kt-engine/tests/audio_fx_cost.rs`)

## REMOVED Requirements

### Requirement: A cheaper form of a frozen function is that function to the bit
**Reason**: the frozen math becomes forwards to `std` (change `determinism-relaxed`), so no function is frozen to the bit.
**Migration**:
- `powf_neg_half` and `exp10f` keep their cheaper forms without the fallback branches;
- t1982 and t2682 are deleted;
- the kinds that use them hold their references through t4180.
