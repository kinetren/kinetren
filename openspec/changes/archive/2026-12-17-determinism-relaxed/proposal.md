# Proposal: determinism-relaxed

> DESIGN ONLY (spec-engine, 2026-11-30, base orch `de970e81`). Registry `kkt-26.11.30-index.md` G17. Tests reserved:
> t4180–t4183.

## Why

The owner, 2026-11-30, on Q87: "we cancel the strictness of the \"byte for byte\" rule, I am tired of the burden of the strict interpretation of this
rule, it must be relaxed."

Invariant 11 today says: audio is byte for byte, always and everywhere; video is byte for byte between runs on one device,
and within tolerance across devices. Holding audio to the bit on every platform and through every optimisation has cost
the program real work:

- Our own transcendental math, at 221 call sites in 52 files.
- A scanner test that forbids `sin`, `powf` and their kin.
- A copy of rubato's sinc table.
- Byte-exact twins of every SIMD path.
- A fixed order for every float sum.
- A table of golden hashes per platform.
- ARM digests that must equal the x86 ones.

All of that only to keep last bits that nobody can hear.

## What Changes

The rule splits into three levels:

1. **Exact everywhere: inputs and decisions.**
   - The model, the file's text and undo.
   - Every key and hash computed from inputs.
   - Every count, and every structural decision: which frames and samples, in what order, which events, which program.
   - Integer kernels (composite, mirror, noise, tiling, the RGB→YUV formula, noise seeds).
   - The container's bytes.
   - No wall clock in offline paths.
2. **Repeatable: results on one machine and one build.** The same program on the same machine gives the same bytes from run
   to run. This holds for the kept mix and a live render, a kept composite and a fresh one, preview and export by one
   executor, pipelined and serial, incremental and fresh.
3. **Within tolerance: results across machines, operating systems, processors, devices, drivers and builds.**
   - Video keeps `FrameTol`.
   - Audio gains `AudioTol`: classes measured like the video ones, each threshold set at ×2 a measurement, and no ad-hoc
     epsilon.
   - Golden HASHES of results become stored references compared through these classes.
   - A durable store's path salt rises only when its reference leaves its class.

What becomes unnecessary goes:

- Frozen math becomes a forward to `std`, with FMA allowed.
- t1065, t1066 and t1067, and the bit-proofs t1982 and t2682.
- rubato's own interpolator replaces our sinc copy.
- The SIMD twin rule becomes a tolerance between paths.
- The per-platform golden table, `hash_holds` and the ARM "equal to x86" demand go.

## Capabilities

### Modified Capabilities

- `video-plan`: "Determinism — byte-for-byte on one device" becomes the three levels.
- `export`:
  - the golden references become stored streams held by tolerance;
  - the frozen-libm requirement is removed.
- `audio-render`: audio is held across machines and builds by `AudioTol` (added).
- `audio-fx`: "Making an audio effect cheaper keeps its bytes" becomes "keeps its sound within its class".
- `plugins`:
  - the `fast!` paths agree within the class, not to the bit;
  - "A cheaper form of a frozen function is that function to the bit" is removed.

## Impact

- **CLAUDE.md:**
  - invariant 11's line;
  - the caches rule ("the same bytes with and without it" becomes "on one machine and build");
  - the CLAUDE.md files of kt-plugin-api, kt-fx, kt-engine, kt-gpu, kt-text and kt-ffmpeg, where they repeat the rule.
- **Code:**
  - `kt-plugin-api/src/math.rs` forwards to `std`;
  - `kt-fx/src/audio/sinc.rs` is deleted, rubato's `SincFixedOut` is used;
  - `frozen_math.rs` (t1066) is deleted.
- **Tests:** about forty move from a hash to a reference compared through a class (design D5). None is weakened in what it
  guards on one machine, because run-to-run equality stays exact.
- **Other changes:**
  - `arm-build` D2/D4 are simplified;
  - `durable-history-and-mix`, `cached-final-render` and the disk prerender change their salt rule;
  - `speech-voiceover` keeps its takes for approval, no longer for bytes;
  - `cpu-second-executor` already assumed this (its D1).
- **Disk:** the stored audio references, about 4 MB, beside the 21 MB of `kt-gpu/references`.
- **Files and the model:** none.
- **Idle:** nothing runs.
