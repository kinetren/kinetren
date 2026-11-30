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

#### Scenario: Every audio kind holds its reference within its class
- **WHEN** every audio kind renders its cases at its defaults and at its heavy settings
- **THEN** each result is within its row's class of its stored reference, and a kind without a row fails the test
- **TEST** t4180 (`src/libs/kt-engine/tests/plugin_sound.rs`)

#### Scenario: The math forwards are accurate
- **WHEN** every function of `kt_plugin_api::math` is swept over the ranges the kernels use
- **THEN** each result is within 2 ulp of the former frozen function; a platform library farther off fails
- **TEST** t4181 (`src/libs/kt-plugin-api/tests/math.rs`)

#### Scenario: A durable store's salt follows the references
- **WHEN** a kernel's source changes and its kind's reference still holds, and when a reference is re-stored
- **THEN** the disk prerender's, the durable mix's and the cached render's salts are unchanged in the first case and move in the second
- **TEST** t4183 (`src/libs/kt-engine/tests/moment_key.rs`)
