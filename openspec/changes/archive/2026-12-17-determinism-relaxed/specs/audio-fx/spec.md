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

Why: the owner, 2026-11-07: "now we do not touch the vhs-es and various filters in essence, we are now working on the maximum
performance of everything". The sound must not change, but its last bits need not stay: "byte for byte" was relaxed on
2026-11-30 (Q87).

#### Scenario: The optimised kernels give the bytes they gave
- **WHEN** every audio kind renders half a second of the stimulus at its defaults and at its heavy settings, and VHS Tape's sound switches Hi-Fi → linear, mix → Hi-Fi and Hi-Fi → stereo mix halfway, on the AVX2 path and inside `cpu::with_baseline`
- **THEN** each path gives the same bytes on two runs, and both paths are within the kind's class of its stored reference
- **TEST** t1981 (`src/libs/kt-engine/tests/audio_fx_cost.rs`)

### Requirement: An audio kernel standing still takes its constant path, with the same bytes
An audio kernel SHALL NOT redo per-sample or per-block work whose inputs have not changed, where skipping
it is exact: the filter and the EQ re-tune their biquads only when the bits of the tune's inputs change;
distortion, bitcrusher, stereo width and the automated gain take one set of values for a block whose
smoothers stand still; the compressor below `below_threshold(thr)` (the threshold's level 0.0087 dB lower)
takes the make-up gain without its `log10` and `pow`; the camera microphone's resampler reads doubled
rings instead of shifting its histories. Every audio kind, at rest and moving, repeats its bytes on each of
the specialized, the general (`cpu::with_general`, the form before these variants) and the baseline path, the three are
within the kind's `AudioTol` class of each other and the specialized path of its stored reference (determinism-relaxed), and a variant that is taken costs measurably less
than the general path in the same run. Phaser's per-sample
filter stays (row 128, the owner's decision).
Why: the owner, 2026-11-09 (kkt-26.11.09 I9); engine-audit §3.2 "Audio DSP per sample"; found-defects
row 129 (the compressor's `log10` per sample).

#### Scenario: Every kind keeps its bytes at rest and moving
- **WHEN** every audio kind runs quiet material, material with silent gaps, its knobs moved to the middle and back halfway, a switch to its heavy settings, and the camera's two decimating codecs, specialized, general and baseline
- **THEN** each path gives the same bytes on two runs, the general and the baseline outputs are within the kind's class of the specialized one, and the specialized one (half a second a case) within the class of its stored reference `t2171_<kind>`
- **TEST** t2171 (`src/libs/kt-engine/tests/kernel_specialization.rs`)

#### Scenario: Below the safe level the compressor's gain is the make-up gain to the bit
- **WHEN** for 3 200 thresholds from −100 to +20 dB the 4 096 envelopes just under `below_threshold` and 4 096 spread below it go through the general formula
- **THEN** the overshoot is +0 and the gain equals the make-up gain's bits; `10^(−0)` is exactly 1
- **TEST** t2172 (`src/plugins/fx-audio-dynamics/tests/below_threshold.rs`)

#### Scenario: The variants pay
- **WHEN** the compressor on quiet material, the filter and the heavy EQ at rest are timed against the reference kernel on the specialized and the general path alternately
- **THEN** each specialized path costs at most 70 %, 80 % and 75 % of its general path (measured 40 %, 54 %, 44 %)
- **TEST** t2176 (`src/libs/kt-engine/tests/kernel_specialization.rs`)

### Requirement: An audio kernel computes a per-block constant once
An audio kernel SHALL NOT recompute per sample, per grain or per chunk a value that is constant over a
larger unit, nor allocate per unit, where computing it once is exact and measurably cheaper: the camera
microphone's µ-law denominator once and its 128 expansion
levels as a table, its noise suppressor's window as a table and its spectrum in kept buffers, its rows by
a map built once, its anti-alias filter only on the samples it keeps; the warp's sinc table once per
(length, oversampling, cutoff), not per seek; Pitch's WSOLA window as a table and its candidate offsets without a list per grain; VHS Tape's sound
designs its linear-track filter from a table of the design's cosines and keeps its dropout starts while
their law stands, stepping them a cell at a time. The limiter's per-sample `ceil/thr` stays: a memo of
it measured 3 % slower (the division is off the loop's critical path). Every audio kind repeats its bytes, at its defaults, at heavy settings, with curves on its rows, on the CPU's and
the baseline path, the two within its class of each other and of its stored reference (determinism-relaxed).
Why: found-defects rows 210, 211, 311, 312, 313 (kernel-specialization's and stream-layout-per-build's
class walks).

#### Scenario: The curved and switched forms keep their bytes
- **WHEN** the limiter with a moving threshold and ceiling, Pitch (WSOLA) with a curved shift, VHS Tape's sound with curves on gap, spacing, bias, dropouts and tracking, the camera microphone with each codec (AAC, 16 kHz linear, µ-law) and curves on its rows, and Datamosh's sound run 4 s, on the CPU's and the baseline path
- **THEN** each path repeats its bytes, the baseline path is within SIGNAL of the CPU's, and the CPU's middle half second within SIGNAL of its stored reference `t2315_<case>`
- **TEST** t2315 (`src/libs/kt-engine/tests/local_cost.rs`)

#### Scenario: The µ-law table is the formula
- **WHEN** every f64 sample on a 2²⁰-step grid of [−1.1, 1.1], the 128 level boundaries and ±0 go through the tabled µ-law and the formula
- **THEN** the results are equal to the bit
- **TEST** t2316 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: The fixes pay
- **WHEN** every audio kind is timed against the reference kernel at its defaults and heavy settings
- **THEN** each costs within its bound in t1980's units (the before/after figures of VHS Tape's curved head, the camera microphone and Pitch are in the change's design)
- **TEST** t1980 (`src/libs/kt-engine/tests/audio_fx_cost.rs`)

### Requirement: An audio kernel's inner loop does no work it can take once
An audio kernel SHALL NOT recompute per sample, per sub-sample or per channel a value that is the same
over a larger unit, nor wrap a ring by a division, nor copy its chunk per call, where the cheaper form
is exact: `10^x` through `math::exp10f` (Phaser's sweep, the compressor's gain, the distortion's drive);
one biquad tune per channel pair (EQ, filter); delay lines, combs, allpasses and pre-delays wrapping by
compare-and-reset; the warp's and a strength's chunk buffers kept; the camera microphone's anti-image
filter summing only its kept taps, its gusts once per cell, its rows renewed in place; VHS Tape's sound
asking its dropout once a frame and renewing its deck in place; the vocoder's window pre-scaled and its
overwritten frame not zeroed. Phaser's per-sample sweep stays per sample (the owner's sound decision).
Every audio kind repeats its bytes on the CPU's, the baseline and the general path, the three within its class of each
other and of its stored reference (determinism-relaxed).
Why: found-defects rows 128, 350, 351, 353–359 (per-sample-costs).

#### Scenario: The inner loops keep their bytes
- **WHEN** the warp under a moving speed (both resampler modes), a layer strength, the tail twin and loop laps of a pitched event (WSOLA and vocoder), Pitch's vocoder curved, a track stage keyed by another track, a nested reel, Phaser/Chorus/Flanger/Tremolo with curved rates, the filter, EQ, delay, compressor and Freeverb with curved rows render through the real renderer in odd slices
- **THEN** each path repeats its bytes, the baseline and the general path are within the case's class of the CPU's, and the CPU's middle half second within it of its stored reference `t2680_<case>`
- **TEST** t2680 (`src/libs/kt-engine/tests/per_sample_costs.rs`)

#### Scenario: exp10f is powf(10, ·) on every float
- **WHEN** a sweep of `y` in ±37 goes through `math::exp10f` and the former `powf(10, ·)` (determinism-relaxed: the bit-proof over 2³² floats and the fallback branches went)
- **THEN** the results are within two ulps of the result — this pair's class in t4181 (the periodic `sin`, `cos` and
  `sincos` take the lesser of the result's ulps and the ulps of 1.0, and `pow` 700 under wine's CRT; found-defects 1191)
- **TEST** t4181 (`src/libs/kt-plugin-api/tests/math.rs`)
