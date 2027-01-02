# Design: determinism-relaxed

> DESIGN ONLY, revision 1 (spec-engine, 2026-11-30, base orch `de970e81`). The owner's G17 (kkt-26.11.30 line 22).
> The class walk was read from the tree: specs, crate AGENTS.md files, `kt-plugin-api/src/math.rs`, the golden tests.

## Context

- **Invariant 11 today.**
  - Audio is byte for byte, always: across runs, platforms, processors and optimisations.
  - Video is byte for byte between runs on one device, and within `FrameTol` of the stored frames across devices.
  - No wall clock in offline paths.
  - No platform libm on a frozen path (`export`, "A frozen path never calls the platform's libm", t1066).
- **The owner's earlier steps the same way.**
  - 2026-11-04 (acceleration scope): "to hell with the reference"; video and audio references may be deleted or updated.
  - The 11-17 review: a second executor for the preview, "frames within tolerance instead of byte for byte".
- **G17 now relaxes the rule itself.** Until this change merges, the invariant stands as written, but no new design may pay
  a heavy cost only to keep bytes equal (`user-feedback.md` 2026-11-30 item 1).

## D1. Three levels, and why each item stands where it stands

### Level 1: exact everywhere (inputs and decisions)

| Item | Why it stays exact |
|---|---|
| The model, undo, the "no edit" rule | Values a person typed or a gesture set, never computed results. Undo restores them, and a batch that writes nothing must be no edit. Exact by construction, at no cost. |
| The file's text (`.kt`, recovery) | git diffs, two saves byte-equal (t811, t822, t144). It is serialisation of level-1 data. |
| Every key and hash from inputs: `fp()`, `content_hash`, `moment_key`, the scene hash, the `fx_chain_hash` | A key that moves by a last bit misses for ever, or hits wrong. They hash text and integers, never a float result, so they are exact at no cost. |
| Structural decisions | Which frames an export writes, which samples and in what order (t1451), which events a moment hears, which program a run takes, K of a barrier, the frame grid. A decision that differs is a different picture, not a rounding. They are computed from level-1 data in integers. |
| Integer kernels and formulas | Composite, mirror, noise, tiling (t182 `EXACT`), the RGB→YUV Q15 formula (t3312, t3313), noise seeds (`noise_seed`), the container's bytes (t2805). Integers are exact on every machine for free; loosening them buys nothing. |
| Exact-silence and identity rules | A gain at the floor is silence (audio-render), and a neutral effect does not touch the buffer (audio-fx "neutral"). These are correctness ("nothing changed" must mean nothing changed), not reproducibility. |
| No wall clock offline | An export must not depend on how fast the machine was (t954, t955). This is correctness. |
| `libm_fix` (mingw `round`) | A wrong `round(0.49999999999999994)` picks a wrong frame (t198). This is correctness, not determinism, so it stays. |

### Level 2: repeatable (one machine, one build)

The same program on the same machine gives the same bytes run to run. Keep it, because it costs little (no atomics in
reductions, a fixed order of passes and sums, zeroing load ops) and five things rest on it:

- **Kept stores are invisible.** The kept final mix replayed beside a live render (t1930, t2370), a kept composite beside a
  fresh one, a disk prerender. None flickers or clicks because both sides are the same bytes.
- **Trial comparisons.** The OpenFX trial renders a frame twice before the disk tier keeps a foreign node
  (`openfx-host` D13). A program that is not repeatable is caught there.
- **Two forms of one path are equal.** Pipelined = serial (t1451); several software devices = one (t1457, t1573);
  incremental = fresh (t2004); preview = export by one executor (t11_preview_equals_export_frame, t67, t479, t184);
  device decode = processor decode (t3307).
- **Tests are reproducible.** A red that does not repeat is noise to rerun, and AGENTS.md forbids rerunning a red.
- **A plugin's state handover.** `AudioState::fork` continues exactly (t1330).

The rule is a FIXED order, not a SPECIFIC one. A change may choose a new order of a sum (a tree, lanes, threads with a fixed
split) as long as every run takes it. Its reference then moves within the class (level 3).

A deliberate run-time choice between two programs (fused or unfused point-wise runs, the card or the processor, an AVX tier)
is allowed when both stay within the class of each other. The kept stores either carry the program in their key, or accept
the other's result as the same moment. The second is now allowed because the difference is under the class (rejected
before at `video-plan/design.md:437-440` for bytes alone).

### Level 3: within tolerance (across machines, devices, drivers, builds)

- **Video:** `FrameTol` as it is (EXACT / BILINEAR / THRESHOLD / GEOM / SIGNAL).
- **Audio:** `AudioTol` (D2).
- **The golden hashes of results become stored references** compared through the class (D5). The hash of the f32 stream
  BEFORE the encoder was the only reference of the whole export; it becomes a stored stream of a few seconds.
- **Across builds:** an optimisation may move bits. The reference test says whether it moved the SOUND or the PICTURE: within
  the class it passes and nothing is re-based; outside the class it is a behaviour change with its record (D4).

## D2. `AudioTol`: classes measured like the video ones

`kt_engine::testkit::assert_audio_close(got, reference, AudioTol::…)` is the only comparison. An ad-hoc epsilon MUST NOT
appear (the same rule as `FrameTol`).

| Class | For | Measure | Starting ceiling, before the measurement |
|---|---|---|---|
| `EXACT` | Unprocessed mix, gain, pan, the crossfade, silence, the source's samples through the warp at rate 1 | bytes | — |
| `CLOSE` | Linear processing: filters, EQ, the warp's resampler, delays, the reverb's linear part, mixdown sums in a new order | max \|Δ\| over the stream, and the RMS of Δ | max ≤ 2⁻¹⁶ (−96 dBFS), RMS ≤ −120 dBFS |
| `SIGNAL` | Processing where a last-bit change flips a decision: dynamics with a threshold, quantisers (the codec's and the tape's sound), pitch shift, chaotic feedback | integrated loudness and a third-octave spectrum | ±0.1 LU; ±0.5 dB a band above −60 dBFS |

Each audio kind gets a row of the class it belongs to. A kind with no row fails the test (t4180, the audio twin of t329). The
thresholds are set at ×2 the largest difference measured over:

- Linux x86-64 with glibc;
- Windows by mingw under wine (the CI job);
- `std` against the former frozen math;
- the AVX2 against the baseline path;
- aarch64 once `arm-build` runs.

A failure "on the edge" is an investigation, not a tweak (the video methodology, `video-plan` "The GPU is held to stored
frames").

Why classes and not one number: one number would be either too loose for a gain (it would hide a broken mix) or too tight
for a compressor (a threshold crossed a sample earlier moves the gain curve by more than a last bit, yet sounds the same).

### D2, revision 2 (2026-11-30): the measurement and the thresholds

The measuring run is `KT_PRINT_DIFF=only` over every test that holds a stored reference: each `assert_audio_close` and
`assert_frames_close` prints what lies between the run and the reference and judges nothing. The runs, each against the
references stored on glibc with the frozen math:

| Run | Audio cases moved | Largest | Frames moved | Other numbers |
|---|---|---|---|---|
| glibc, frozen math (the baseline) | 0 of 413 | — | 0 of 1794 | — |
| glibc, `std` forwards (2.1's form; `powf_neg_half` and `exp10f` without their fallbacks, 2.2's) | 28 of 413 | CLOSE kinds: phaser max\|Δ\| 4.17e-7, RMS −148.1 dBFS; SIGNAL kinds: pitch shift 5.1e-6 LU, 6.5e-6 dB a band (max\|Δ\| 1.18e-5) | 0 | meter 1.23e-8 (t2174); transitions 0 (t1019) |
| mingw under wine, `std` forwards | 3 of 373 (the GPU tests skip) | 7.1e-15 | 0 of 4 | transitions 1.9e-21 relative |
| the AVX2 against the baseline path (t1981, t2171, t2173, both libms) | 0 | — | — | — |
| the scalar path (`KT_SIMD=0`: the warp's portable product of D3 revision 2, the audio kernels' baseline), `std` | 33 of 428 | the EQ curved 9.5e-7 (CLOSE), RMS −148.8 dBFS; the rest as on AVX | 0 of 75 | — |
| rustfft's SSE path (`qemu-x86_64 -cpu Nehalem`, no AVX; spec-engine's third reading: `RealFftPlanner::new()` picks AVX, SSE or NEON itself, `cpu::with_baseline` does not reach it), `std` | t973c: 7 of 84; t2680: 4 of 15 | Pitch's vocoder 2.71e-3 dB a band, max\|Δ\| 3.7e-3 (t2680's laps); pitch WSOLA 1.96e-5, 1.3e-6 LU | — | — |

The worst cases by kind (`std` on glibc): Pitch's vocoder 2.8e-3 max\|Δ\| (SIGNAL, t2680); phaser 5.25e-7 (t2171's 2 s cases), 4.17e-7 (t2171's moving knobs), 3.28e-7 (t1981); filter 8.9e-8; EQ and
compressor 6.0e-8; slowed reverb 3.7e-9; the export (t11) 3.6e-12. The rest were the same bits.

Thresholds, ×2 the largest:
- `CLOSE`: max\|Δ\| ≤ 1.9e-6, RMS ≤ −142 dBFS (was 2⁻¹⁶ and −120): twice the EQ's 9.5e-7 with curved bands on the scalar
  path (`KT_SIMD=0`, t2680); on AVX the worst was phaser's 5.25e-7 in t2171's 2 s cases;
- `SIGNAL`: ±1.1e-5 LU, ±5.5e-3 dB a band above −60 dBFS (was ±0.1 LU and ±0.5 dB). The band is twice Pitch's vocoder in
  t2680's loop laps on rustfft's SSE path (2.71e-3 dB, max\|Δ\| 3.7e-3, `qemu-x86_64 -cpu Nehalem`: a CPU without AVX; on
  AVX with `std` it moved 8.8e-4 dB: its phase estimate moves with the last bits), measured in section 2's
  workspace run: t2315, t2680 and t2317 were still digests in 1.2's sweep and are references now, stored from the
  frozen math and measured against it. The rest of them stayed under the CLOSE and SIGNAL numbers above;
- the meter (t2174): 2.5e-8 LU/dB;
- the transitions' numbers (t1019): ×2 is below the type, so the floor is two f32 ulps relative (2⁻²²);
- `FrameTol`: unchanged. The math moved no frame; the video classes were measured on the devices (`video-plan`).

What this does not cover:
- **Wine is not Windows' libm.** Wine's msvcrt math is built from the same musl lineage as the `libm` crate, so mingw under
  wine moved almost nothing. Windows' own ucrt is measured by the windows-latest CI job; a red there is that platform's
  measurement, and the class is set at ×2 of it (an investigation, never a tweak).
- **aarch64** is measured when `arm-build` runs.
- **The run-time SIMD choices `cpu::with_baseline` does not reach** (spec-engine's class note): `kt_fx::simd` (a `OnceLock` of
  the CPU or `KT_SIMD=0`) and rustfft's planner. The warp's sinc is compared in one process by t1067; the other `kt_fx::simd`
  kernels and rustfft's paths were measured once (`KT_SIMD=0`, qemu without AVX) and have no test of their own.

- **2.3's warp** (rubato's interpolator for our sinc copy) changes the arithmetic, not the platform: its difference is
  written beside the one re-store of 2.4, and the thresholds are not moved for it.

## D3. What becomes unnecessary, and what it costs now

| Machinery | Where | Cost now | Under the new rule |
|---|---|---|---|
| Frozen transcendental math (`FrozenMath`) | `kt-plugin-api/src/math.rs` (250 lines); 221 call sites in 52 files | `pow` costs seven times `exp` (`math.rs:82`), which forced `exp10f`, `powf_neg_half` and `dsp::Memo` (`kt-plugin-api/AGENTS.md:94-96`). Every new kernel learns a second vocabulary. | The module stays as the one door, as `#[inline]` forwards to `std` (the platform's libm), with `mul_add` allowed. The call sites stay (no churn); new code may call `std` directly. The guard and the sweep go. |
| The scanner forbidding `std` functions | t1066 `kt-cli/tests/frozen_math.rs` (95 lines), over 7 crates and every plugin family | Every kernel author meets it. | Deleted. |
| The glibc sweep | t1065 (`kt-plugin-api/tests/math.rs`), 200 000 inputs × 10 functions | A test minute a run. | Deleted. |
| Bit-proofs of cheaper forms | t1982 (`powf_neg_half`), t2682 (`exp10f`), with their fallback branches near rounding boundaries | Every speedup of a `pow` needs an exhaustive proof, or is not taken. | Deleted. A cheaper form is held by `CLOSE` through its kind's reference; the fallback branches go. |
| rubato's sinc copy | `kt-fx/src/audio/sinc.rs` (172 lines), t1067 | A fork of a library to keep in step by hand. | Kept for its shared table, its bit rule and t1067 deleted (revision 2 below): rubato's own builds the table at every construction. |
| SIMD as a byte-exact twin | `plugins` "An audio kernel's block runs at the CPU's level, with the same bytes"; `kt-fx/AGENTS.md:100`; `video-plan/design.md:91` (no FMA, reassociation or rcp in SIMD) | An SSE tier was rejected ("a bit-exact second implementation kept forever", `video-plan/design.md:65`); hand SIMD was rejected (`plugins/design.md:169`); AVX2 of the fused geometry waits on the 1.3× rule (`video-plan/design.md:100`). | The tiers agree within the kind's class. FMA, reassociation, `rcp`/`rsqrt` with a refinement step, and `f32` where `f64` was are allowed. Each tier is repeatable on its machine (level 2). |
| A specific order of float sums | `overlap_weight` in ascending index (`audio-render/design.md:67`); track stages must not reorder; loop laps oldest first; lane splits in the original order (`audio-fx` "cheaper keeps its bytes") | Every optimisation reproduces the old arithmetic verbatim. Frozen oracles live inside tests (t603d, t643, t695b, t2060, t1910). | A FIXED order (level 2), any order a change chooses. The oracles become `CLOSE` comparisons where a change moves them; they stand as they are until then. |
| The per-platform golden table | t11 `golden_export.rs:314-328` (linux/x86_64, windows/x86_64); "a new platform's constant after its first green run" | A new platform is a re-based constant and a recorded machine. | One stored reference per stream, held by the class on every platform. |
| `hash_holds` (a video hash on a software adapter only) | `kt-gpu/src/testkit.rs:50`; GOLDEN_VIDEO, GOLDEN_TITLE_VIDEO | Two references for one picture (the hash and the stored frames). | The video hashes go; the stored frames under `FrameTol` remain the one reference. |
| One-constant hashes of results | GOLDEN_ALL t328, t544 (FX thumbs), t1269 (masks), t973c's table, t1019, t1048, t1105, t1155 | Any optimisation that moves a bit re-bases them "by a conscious decision with a record of the previous value". | Stored references through the class. |
| ARM equal to x86 | `arm-build` D2 ("never a second golden"), D4 t3980 | NEON's and aarch64 libm's last bits must match x86. This was the hardest part of the ARM build. | aarch64 is held by the same stored references within the classes. |
| Pinned shapers | `harfrust`, `ab_glyph` pinned `=x.y.z` (`kt-text/AGENTS.md:12-30`) | An update re-bases the title goldens. | Pins may move to `~x.y` (patch releases); the title is held by `GEOM` on its stored frame. A minor version that moves glyphs is a visible change and reviewed. The vendored font stays pinned. |
| HDR tables "no FMA, no libm" | `kt-ffmpeg/AGENTS.md:119` | Frozen `pow`/`exp` in table building. | `std` in the table building; `HDR_MAP_VERSION` rises only on a change outside the class (D4). |
| Re-synthesis rejected for bytes | `speech-voiceover/design.md:290` | — | The takes are still kept beside the project: the owner chose the folder (Q87 option 1) so the voice he approved travels with the project. The reason is now approval, not bytes. |

### D3, revision 2 (2026-12-01): the warp's sinc stays, without its bit rule

2.3 was to delete `kt-fx/src/audio/sinc.rs` for rubato's own interpolator. Doing it would bring a cost back onto the render
thread: rubato's `ScalarInterpolator`/`AvxInterpolator::new` build the 128 × 128 table (16 384 points, four trig calls
each) at every construction and take no shared table, and a warp is built at every seek, fresh entry and lap entry of a
warped event — the cost local-cost-queue removed (`audio-fx` "An audio kernel computes a per-block constant once": "the
warp's sinc table once per (length, oversampling, cutoff), not per seek"). So the copy stays as `WarpSinc`, for its shared
table only; what goes is the bit machinery: the frozen math under the table (2.1 made it `std`), the "AVX+FMA product is
THE rounding" rule, the portable path's `fmaf` per tap (a C-library call on the SSE2 build) and t1067. The AVX `fmadd`
product and the portable multiply-add agree within CLOSE, each repeatable on its machine.

## D4. Durable stores: the salt follows the code, and a re-store too

The disk prerender, the durable mix (`durable-history-and-mix`) and the cached final render (`cached-final-render`) are salted
by what makes their result: `COMPOSITE_PATH_VERSION`, `AUDIO_PATH_VERSION` (the files and `crate:` entries their lists name,
comments left out), and each kind's version.

- **Level 3 is between machines running ONE code**, never across a change of the code. A kept result was made by this code on
  this machine (level 2), or by this code elsewhere within the class (a project folder moved). A code edit moves the salt.
- **A kind's version is its family crate's source** (comments and blank lines left out, `kt_time::refver::source_version`),
  **its WGSL text, and beside them the stored references that hold the kind** (`kt_plugins_builtin::reference_version`: an
  audio kind's t973c, t1981 and t2171, a generator's t1048, a transition's t1019, and for what draws on the device kt-gpu's
  stored frames). A re-store moves it too; it never stands in for the source. t4183.
- **`crate:harfrust` and `crate:ab_glyph` are in `composite-path.txt`**: 3.3 lets them move on patch releases, and a new
  release is new code under the title (t3808).
- **The price:** an optimisation within the class empties once what it touched, and the prerender at rest fills it again. That
  is background work, never a wrong picture.

**Rejected (3.2's first build, 43d8d74a): the salts as the hash of the stored references alone.** The design said "the kernels'
source hashes become the kinds' reference versions", and that is what was built. It is a guess about coverage, and the owner's
caches rule forbids a key "that can go stale silently" (2026-11-01). A video effect has no reference of its own: its version
was the ~27 stored frames of kt-gpu, so a fix of the effect at any setting those frames do not run kept the disk prerender
playing the old picture while the export drew the new one, and nobody would say so. The audio kinds were held at their
defaults, heavy settings and t2171's movements only. `video_plan`, `conform`, `yuv`, the masks, kt-text and the shaders left
the composite's salt, and `audio.rs`, `mix.rs`, the warp, `source_impl.rs` and the rubato/realfft/rustfft entries left the
mix's (spec-engine's reading of 43d8d74a).

`cached-final-render` reuses encoded GOPs by the same salt: a GOP of another code is a miss.

## D5. The tests that change

| Test | Today | After |
|---|---|---|
| t11_streams_match_committed_golden, t859 | GOLDEN_AUDIO / GOLDEN_VIDEO hashes, per-platform table | Stored streams `golden/demo.f32` (audio, `CLOSE`/`SIGNAL` by the scene's worst kind) and the stored frames (video, `FrameTol`); one per stream, every platform |
| t11_streams_are_deterministic_across_runs | Two runs equal | Unchanged (level 2) |
| t485_*, t662 (title) | GOLDEN_TITLE_VIDEO hash | Stored frame, `GEOM` |
| t973c, t1019, t1048, t1105, t1155 | Per-kind hash tables | Per-kind stored references through the kind's class (t4180's table) |
| t328 GOLDEN_ALL, t544, t1269 | One constant | Stored frames through their classes |
| t1981, t2171, t2173 | Digests on AVX2 / baseline / specialised / general equal the printed ones | Each path repeatable; the paths within the kind's class of each other and of the reference |
| t1065, t1066, t1067, t1982, t2682 | Bit rules | Deleted (D3), replaced by t4181 (the forwards' accuracy) |
| t3980 (`arm-build`) | aarch64 digests equal x86 | aarch64 within the classes of the stored references |
| t603d, t643, t695b, t2060, t1910 | `to_bits` against a frozen oracle | Stand as they are; a change that moves one rewrites it to `CLOSE` |
| t183, t187b, t184b, t1451, t1457, t1573, t2004, t3307, t1930, t2370, t1330 | Run-to-run and two-forms equality | Unchanged (level 2) |
| t182, t3312, t3313, t2805, t954, t955, t198, the neutral and floor rules | Exact | Unchanged (level 1) |
| t11_preview_equals_export_frame, t67, t479, t184, t485_title_preview_equals_export | Preview = export | Unchanged when one executor composes both. Under `cpu-second-executor` (two executors) the frames are within `FrameTol`, as that change says. |

The references live in git, sized by what each test must catch (spec-engine's reading of ed471c61: 37.8 MB in the tree,
about 4.1 MB zlib in the history, a sound kind's re-store about 0.13 MB). A reference is re-stored one kind at a time,
except the single re-store of 2.4. Each `references/` folder keeps a `PROVENANCE` row per file (the machine and the day),
written by the tool under a lock (found-defects 995, t3637).

New:

- **t4180:** every audio kind has an `AudioTol` row, and its reference holds.
- **t4181:** the math forwards stay within their classes of the former frozen functions over the kernels' ranges: two
  ulps of the result; the periodic `sin`, `cos`, `sincos` in the lesser of the result's ulps and the ulps of 1.0 —
  near a zero of the function a last bit of the argument reduction is thousands of ulps of a result that is almost
  zero (found-defects 1191, the Windows job under wine); `pow` at 700 under wine's CRT and only there, twice what it
  measured. This is an accuracy floor, not a bit rule: a platform libm that is wrong is caught, one that rounds
  differently is not.
- **t4182:** a stored reference regenerated by the tool equals what it replaces when nothing changed (the tool is
  repeatable, level 2).
- **t4183:** a kind's salt is its crate's source beside its references: a code edit moves it and no other crate's, a comment
  moves nothing, a re-store moves it (D4).

## D6. Class walk: every place the rule acts

Walked over `openspec/specs/*` (about 320 byte-exact phrases), the crate AGENTS.md files and the code. By mechanism:

1. **Frozen math:** D3 (math.rs, t1065, t1066, the bit-proofs, the HDR tables, wasm-plugin-host's `kt.math_*` exports, which
   become forwards too).
2. **A library made deterministic by forking:** rubato's sinc goes back (D3). The pinned shapers loosen to patch releases
   (D3). rustfft's twiddles need nothing now.
3. **SIMD twins:** the `fast!` rule, the video SIMD bans, the rejected SSE tier and hand SIMD. All become tolerance between
   tiers (D3).
4. **The order of float sums:** fixed, not specific (D1 level 2, D3).
5. **The platform C runtime:** `libm_fix` stays (correctness, D1).
6. **Golden hashes:** stored references (D5).
7. **Tolerance against stored frames:** unchanged, now the model for audio too (D2). Not removed, and not loosened: no
   samplers, `Rgba8Uint`, no fixed-function blending. They keep video repeatable on one device and keep the classes tight.
   A new kernel may use a sampler, under a `BILINEAR` class of its own measurement.
8. **Preview = export:** level 2 by one executor (unchanged); `FrameTol` across two executors (`cpu-second-executor`).
9. **Caches "invisible to determinism":** the same bytes on one machine and build (level 2); within the class across builds
   (D4).
10. **Wall clock and randomness:** unchanged (level 1).
11. **The exact handover of FX state:** `AudioState::fork` stays exact (level 2). The kept-mix settle still re-renders rather
    than copying rubato's state: that choice was about a state that cannot be copied, not about bytes.
12. **Results that enter a key:** the audio-series analysis hashed into `src_rev` and the prerender key
    (`generators/design.md:388-394`). On one machine it is repeatable (level 2); on another machine the key may miss, which
    costs a re-render, never a wrong picture. It is written as the one known result-in-a-key, and no new one is added
    without the same sentence.
13. **Device decode's proof:** the card's samples must equal the processor's (device-decode-sources). This STAYS exact:
    HEVC and H.264 decoding is bit-exact by the standard, so a difference is a driver fault, and the proof is a fault
    detector, not a reproducibility cost.

## D7. Other changes this touches

- **`arm-build`:** D2 and D4 lose "equal to x86". Its hardest open point goes, so it becomes cheaper.
- **`cpu-second-executor`:** its D1 already wrote the rule this way. Nothing changes there.
- **`durable-history-and-mix`, `cached-final-render`, the disk prerender:** the salt rule of D4. Whichever merges second
  takes the reference versions.
- **`speech-voiceover`:** the reason in its rejected list changes (D3 last row).
- **`wasm-plugin-host`, `openfx-host`:** the math exports are forwards. The OpenFX trial stays (level 2).

## Rejected

- **Dropping run-to-run equality too.** It costs almost nothing, and without it the kept stores flicker, trials cannot
  compare and a red test does not repeat (D1 level 2).
- **One tolerance for all audio.** Too loose for a mix or too tight for a compressor (D2).
- **Keeping the frozen math as the default and letting `std` in "where it does not matter".** Every author would have to
  judge where bytes matter, which is the weight he asked to remove.
- **Loosening the integer kernels to a tolerance.** They are exact for free; a tolerance would only hide a broken composite.
- **Re-basing the goldens by hash once and keeping hashes.** The next optimisation would re-base them again; the friction he
  complained of is the hash itself.
