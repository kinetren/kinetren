## ADDED Requirements

### Requirement: Audio is held across machines and builds by tolerance classes
Audio SHALL be byte for byte between runs of one build on one machine. Across machines, operating systems, processors and
builds, it SHALL be held against stored references, only through `assert_audio_close` with an `AudioTol` class:

- **`EXACT`:** bytes. Unprocessed mix, gain, pan, the crossfade, silence.
- **`CLOSE`:** linear processing: the largest difference and the RMS of the difference.
- **`SIGNAL`:** processing where a last bit flips a decision (dynamics, quantisers, pitch, chaotic feedback): integrated
  loudness and a third-octave spectrum.

An ad-hoc epsilon MUST NOT appear. Every audio kind SHALL have a row of its class. The thresholds SHALL be set at ×2 the
largest difference measured across the shipped platforms and the processor's paths, and a failure "on the edge" is an
investigation, not a tweak.

Why: the owner relaxed "byte for byte" (2026-11-30, Q87). One threshold would be too loose for a mix or too tight for a
compressor. The video's tolerance methodology is the one that tells a broken path apart from a different rounding.

A durable store (the disk prerender, the kept mix, the cached render) SHALL be salted by the code that makes its result — the
files and Cargo.lock entries its path list names, and each kind's family source and WGSL, comments left out — and beside them
by the kind's stored references. The references MUST NOT stand in for the source: they cover the settings a test runs, not
every setting a person uses (the owner's caches rule, no key that can go stale silently).

#### Scenario: Every audio kind holds its reference within its class
- **WHEN** every audio kind renders its cases at its defaults and at its heavy settings
- **THEN** each result is within its row's class of its stored reference, and a kind without a row fails the test
- **TEST** t4180 (`src/libs/kt-engine/tests/plugin_sound.rs`)

#### Scenario: The warp's two sinc products agree
- **WHEN** the warp's portable product (every CPU without AVX2+FMA, and aarch64) and its AVX `fmadd` product run the same probe (sub-sincs 0, 17, 127 at offsets 0, 3, 500), twice each
- **THEN** each repeats its bits, and the two are within CLOSE's largest difference relative to the value
- **TEST** t1067 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: The math forwards are accurate
- **WHEN** every function of `kt_plugin_api::math` is swept over the ranges the kernels use
- **THEN** each result is within its class of the former frozen function — two ulps of the result; the periodic `sin`,
  `cos` and `sincos` in the lesser of the result's ulps and the ulps of 1.0; `pow` under wine's CRT at 700
  (found-defects 1191) — and a platform library farther off fails
- **TEST** t4181 (`src/libs/kt-plugin-api/tests/math.rs`)

#### Scenario: A kind's salt follows its source and its references
- **WHEN** a family crate's code changes, a comment in it changes, and a kind's stored reference is re-stored
- **THEN** the code edit moves the versions of that crate's kinds and of no other crate's, the comment moves nothing, and the re-store moves that kind's version and no other kind's
- **TEST** t4183 (`src/libs/kt-engine/tests/moment_key.rs`)

## MODIFIED Requirements

### Requirement: The mixdown weighs a constant run once
The mixdown of an event, with and without effects, SHALL split its frames into runs of one weight regime
— bounded by the fade windows, the overlaid windows, the lane's overlap boundaries and the FX tail edge —
and take a constant regime's weight (`fade_weight · overlap_at · gain`) once per run by the same
expression, keeping the per-frame expression in ramp runs. Each path SHALL repeat its bytes, and the paths SHALL be within `CLOSE` of each other and of the stored mix.
Why: engine-audit §3.2 "Mixdown weights": branches, a `sqrt` and a binary search per sample also where the
weight is exactly 1; invariant 11 (relaxed by determinism-relaxed to a class across paths and machines).

#### Scenario: The runs keep the mix's bytes
- **WHEN** an edit with gains, crossfades with handles in all four curves, a fade from and to nothing, two and three overlapping events, an overlaid transition, a reversed event, effects and a ringing tail renders in bursts and in slices of 777 frames, specialized, inside `cpu::with_general` and inside `cpu::with_baseline`
- **THEN** within a path the bursts and the slices are the same bytes and a second run repeats them; the general and the baseline mixes are within `CLOSE` of the specialized one, and the specialized one within `CLOSE` of its stored reference (`t2173_plain`, `t2173_with_effects`)
- **TEST** t2173 (`src/libs/kt-engine/tests/kernel_specialization.rs`)

### Requirement: The loudness meter runs at the CPU's level and keeps its bits
`LoudnessMeter::feed` SHALL run through `fast!`, its true peak SHALL read a doubled ring (no rotate of the
tail per sample) and fetch its interpolator table once per feed. LUFS, LRA and dBTP SHALL be the same bits whole, in
slices and on the baseline path, and within 2.5e-8 of the stored reference `t2174_meter` (determinism-relaxed: twice
what `std` against the former frozen math moved).
Why: engine-audit §3.2 "Analysis": the meter runs in every export and on every first opening of a file;
it took 50 ms per minute of audio, 25 after.

#### Scenario: The meter keeps its bits on both paths
- **WHEN** music-like material, a pause, a quiet stretch and an inter-sample-peak sine are measured whole and in slices of 1, 777 and 4 096 frames, and on the baseline path
- **THEN** the bits of LUFS, LRA and dBTP are the same in every slicing and on both paths, and within 2.5e-8 of the stored reference
- **TEST** t2174 (`src/libs/kt-fx/tests/kernel_specialization.rs`)
