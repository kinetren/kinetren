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

### Requirement: Family crates are leaves; the core never depends on a plugin
The built-in plugins SHALL live in family crates under `src/plugins/`, each depending only on
the plugin API crate (and, where declared, on a low crate from a closed list, e.g. the text
crate for the title). The plugin API crate SHALL depend only on the time crate and serde (its `math` forwards to std, determinism-relaxed). The
core crates (model, fx, engine, gpu, media, cache, otio) MUST NOT depend on a family crate or on
the built-in assembler; the assembler SHALL be depended on only by the two programs and by test
targets, and the registry SHALL be handed to the core at run time. Editing the source of one
family crate SHALL recompile that crate, the assembler and the programs, and no core crate.
Why: the owner's reason for doing plugins first is build time (R.68: a kt-model edit cascades
for 61 s through the workspace); a graph rule that no test checks is broken by the first
convenient `use`.

#### Scenario: The crate graph keeps plugins at the leaves
- **WHEN** the workspace manifests are read (normal, build and dev dependencies separately)
- **THEN** the plugin API crate's normal dependencies are exactly the time crate and serde (libm only a dev-dependency, t4181's yardstick); no
  core crate has a normal or build dependency on a family crate or the assembler; every family
  crate depends on the API crate and only on crates from the declared closed list; the assembler
  appears as a normal dependency only of kt-app and kt-cli
- **TEST** t975 (`src/apps/kt-cli/tests/plugin_graph.rs`)

#### Scenario: Editing one effect rebuilds only the leaves
- **WHEN** on a warm tree one line of the pilot plugin's kernel source is touched and the
  workspace is built (`cargo build -p kt-app -p kt-cli`, then `cargo test --workspace --no-run`),
  with the crates cargo recompiles and the wall time recorded
- **THEN** the recompiled workspace crates are exactly the family crate, the assembler, kt-app,
  kt-cli and test targets that depend on them; the recorded times are reported next to the R.68
  baseline (61 s cascade, 43 s kt-app + kt-cli) and the stage-1 measurement of the same edit made
  before the move
- **TEST** t977 (`src/scripts/plugin-rebuild-check.py`)

### Requirement: A generator kind may synthesize its sound; there is one sine text
A generator kernel SHALL either declare no sound, a level with an optional gate played by the
host's sine (`tone`/`gate`), or a synthesizer (`Synth`) that fills one interleaved stereo burst
of `AUDIO_BURST_FRAMES` frames from the event's values and the GLOBAL sample number of its first
frame; a synthesizing kind has no picture. The registry SHALL refuse, by id, a kind that declares
both a synthesizer and a tone. The sine and the dBFS-to-amplitude conversion SHALL live once, in
`kt_plugin_api::generator` (`sine`, `db_amp`), called by the host's tone and by every kernel that
plays a sine, through `kt_plugin_api::math`. The built-in set SHALL include the
`generators-audio` family after `generators-test`.
Why: a level and an on/off cannot express a frequency, a noise colour or a sweep; two sine texts
would drift in phase and in bytes (the rule of R.53).

#### Scenario: Two answers to "what does it sound like" are refused
- **WHEN** a generator kind declaring both a synthesizer and a tone is registered; then a kind with a synthesizer only
- **THEN** the first is refused with an error naming its id and the conflict, the second is registered and its kernel reports the synthesizer
- **TEST** t1162 (`src/libs/kt-plugin-api/tests/registry.rs`)

#### Scenario: The host's tone and the tone kind share the sine
- **WHEN** the SMPTE tone (host `tone_1k`) and the `tone` kind at 1 kHz read the same bursts at the same level
- **THEN** the bytes are equal
- **TEST** t1155 (`src/libs/kt-media/tests/gen_sound.rs`)

### Requirement: The shared audio codec allocates nothing per frame
`audio_codec`'s transforms (`dct4`, `mdct`, `imdct`) SHALL use stack scratch, the encoder and decoder
SHALL update their predictors without copying the prediction, and their callers SHALL decode a packet's
bits without cloning them unless they damage them (Datamosh's flips, into a buffer the caller keeps). The
decoded samples SHALL repeat their bytes and stay within SIGNAL of the stored references (determinism-relaxed).
Why: found-defects row 314: four vectors, a prediction clone and a payload clone per 1024-sample frame and
channel in Datamosh's sound and Camera ISP's microphone.

#### Scenario: A frame of the codec allocates nothing
- **WHEN** an encoder and a decoder, predicting and not, code 64 frames after a warm-up of 4, with a counting allocator on the thread
- **THEN** the 64 frames allocate nothing but each packet's payload, and the decoded samples repeat their bytes and are within SIGNAL of `t2317_predict_<bool>`
- **TEST** t2317 (`src/libs/kt-engine/tests/codec_alloc.rs`)

## REMOVED Requirements

### Requirement: A cheaper form of a frozen function is that function to the bit
**Reason**: the frozen math becomes forwards to `std` (change `determinism-relaxed`), so no function is frozen to the bit.
**Migration**:
- `powf_neg_half` and `exp10f` keep their cheaper forms without the fallback branches;
- t1982 and t2682 are deleted;
- the kinds that use them hold their references through t4180.
