---
id: F-EXT-004
title: Compute backends — write the math once, run it on whatever the machine has
status: researched
priority: B
cost: XL
category: plugins/kernels
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26, nuke-17, blender-5.2]
we_have: partial
crates: [kt-plugin-api, kt-fx, kt-gpu, kt-engine]
invariants: [7, 11]
ui_rules: []
round: null
point: null
tests: [t1502, t1503, t1504, t1505, t1570, t1571, t1572, t1573, t1574, t1575, t1640, t1641, t1642, t1645, t1650, t1651, t1652]
depends_on: [F-EXT-003]
trackers: []
services: []
checked: 2026-11-03
---

# F-EXT-004 — Compute backends — write the math once, run it on whatever the machine has

## Essence

The owner asked (C2 of `kkt-26.11.03`) for one mechanism that accelerates the program's math on
whatever the machine has — AVX, CUDA, OpenCL or Vulkan — "something like shaders that compile". Seen
from the editor's chair, it means three things: an effect renders as fast as the machine allows,
the result does not depend on which machine rendered it, and a new effect does not cost three texts.
The subject of this note is how other programs answer that, and what follows for us. It is
reconnaissance plus one measured prototype, not a migration.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026.0 | GPU acceleration of video processing (Preferences → Video) | one switch for the whole render: a GPU (OpenCL/CUDA through the vendor driver) or Off; the effects carry no per-API choice of their own [NOT VERIFIED] |
| Adobe Premiere | 26 | Mercury Playback Engine — GPU Acceleration (CUDA / OpenCL on Windows, Metal on macOS) | the renderer is a project setting; the CUDA/OpenCL selector appears only when both APIs are present. macOS dropped OpenCL and CUDA in 2021. **"Software Only" was removed in v25.2** (announced 2025-01-07): there is no CPU renderer any more |
| DaVinci Resolve | 21 | Preferences → Memory and GPU → GPU processing mode: Auto / CUDA / OpenCL / Metal | the guidance is NVIDIA → CUDA, AMD → OpenCL; without a usable GPU API it refuses to start ("Unsupported GPU Processing Mode"); a CPU path for image processing was not found [NOT VERIFIED as an official statement] |
| Final Cut Pro | 12 | Metal only | one API on one platform; nothing to choose [NOT VERIFIED] |
| After Effects | 26 | Mercury GPU Acceleration + Multi-Frame Rendering | two independent axes: GPU-accelerated effects run on the GPU, the rest on the CPU; MFR (2021) renders several FRAMES at once on CPU cores (up to half the cores, 8 in the first beta; in GPU mode also bounded by VRAM), effects not yet "MFR-safe" are excluded |

**Outside the core.** The core editors pick an API; the mechanism "one kernel text → several backends" exists only in compositing and rendering software and in compiler projects.

| Program | Version | What it is called | How it works |
|---|---|---|---|
| Nuke | 17 | BlinkScript (Foundry Blink) | a per-pixel C++-like kernel compiled at run time "into normal C++ or SIMD code for the CPU, or OpenCL for the GPU" (Metal on macOS); the CPU SIMD mode is experimental and "might fail for some valid kernels"; on GPU out-of-memory a frame falls back to the CPU |
| Blender | 5.2 | Cycles devices: CPU, CUDA, OptiX, HIP, oneAPI, Metal | ONE restricted C++ kernel with per-target macros (`ccl_device`, `ccl_global`…), a thin wrapper per device in `kernel/device/*`; two CPU builds (SSE4.2 and AVX2+FMA) picked at run time by `system_cpu_support_avx2()`; OpenCL removed in 2021 |
| OpenFX | 1.5 (`ofxGPURender.h`) | `kOfxImageEffectProp{Cuda,Metal,OpenCL}RenderSupported` / `…Enabled` | the plug-in and the host each declare which GPU APIs they support; the host decides PER RENDER call and hands device pointers plus a stream/queue, or CPU pointers — so a GPU plug-in keeps a CPU path; a GL failure code makes the host retry on the CPU |

Compiler and runtime projects (checked 2026-11-03; versions from their release pages):

| Project | Version | Reach | Determinism (can the CPU stay a byte reference?) | Cost in our build | Licence |
|---|---|---|---|---|---|
| Halide | 22.1.0 (2026-10-31) | x86 SSE…AVX-512, NEON/SVE; CUDA, OpenCL, Metal, D3D12, Vulkan; WebGPU "work-in-progress" | `strict_float` on LLVM targets only; GPU schedules promise nothing | a C++ generator at build time, a Halide/LLVM distribution (hundreds of MB), FFI; no Rust crate | MIT |
| ISPC | 1.32 (2026-10-13) | CPU only: SSE2…AVX-512, AVX10.2, NEON; multi-target object + dispatcher | FMA on by default (`--opt=disable-fma`), its own stdlib for transcendental functions | the `ispc` binary at build time or prebuilt objects (`ispc_rt` 2.0.4); a second language | BSD-3 |
| OpenCL / PoCL / SYCL | OpenCL 3.0; PoCL 7.x; AdaptiveCpp 25.10, DPC++ | NVIDIA (second-class), AMD, Intel, Mesa Rusticl; Apple deprecated (2018); PoCL = OpenCL on the CPU | strict by default, vendor ulp limits for built-ins; nothing bit-exact across devices | a C kernel language + driver ICDs; SYCL a clang-based C++ compiler | Khronos / various |
| CUDA (cudarc 0.19.10; Rust-CUDA; cuda-oxide 0.2) | CUDA 13 | NVIDIA only | nvcc contracts FMA by default | dynamic CUDA libraries; Rust kernels need a pinned nightly | proprietary SDK; crates MIT/Apache |
| CubeCL | 0.11.3 (2026-10-22) | WGSL/SPIR-V via wgpu, CUDA, HIP, MSL, CPU via a run-time LLVM 23 JIT | the CPU form is CubeCL's LLVM pipeline, not our f64 reference | many cubecl-* crates, `llvm-sys` + a fetched LLVM for the CPU; `cubecl-wgpu` depends on `wgpu ^30` (matches ours today); **compute shaders only** | MIT/Apache |
| rust-gpu | 0.11.0 (2026-10-13) | SPIR-V; `spirv-unknown-naga-wgsl` → WGSL (naga 30); fragment shaders supported | the same Rust compiles natively on stable — the CPU form can be ours | the shader crate on a PINNED nightly (nightly-2026-08-15), `cargo-gpu`, a slow codegen backend, pin churn per release | MIT/Apache |
| wgsl-rs | 0.1.0-beta.6 (2026-10-19) | a Rust subset run on the CPU and emitted as WGSL (validated by naga) — the idea of our prototype as a crate | CPU form is plain Rust | one young proc-macro crate | MIT |
| Slang | v2026.20 (2026-10-17) | HLSL, SPIR-V, CUDA, MSL, WGSL (experimental), CPU C++ (experimental, compute-only, via slang-llvm) | releases still change CPU float semantics | a C++ compiler library (tens of MB), an HLSL-like language, FFI | Apache-2.0 + LLVM exception |
| naga | 30.0.1 | back ends spv/msl/glsl/hlsl/wgsl — **no CPU or interpreter target**; no maintained WGSL interpreter found | — | already in our tree (inside wgpu) | MIT/Apache |

## The trick behind it

**First. Nobody keeps one RESULT — they keep one SOURCE.** Cycles, the strongest single-source
precedent, compiles its CPU kernels with `-ffp-contract=on -freciprocal-math` (and `/fp:fast` on
MSVC), so its own SSE4.2 and AVX2 builds can disagree in the last bit — a path tracer only needs
statistical equivalence. Blink's documentation once promised identical CPU/GPU output on NVIDIA
"with accuracy limitations"; the current page no longer says it. Premiere solved the disagreement by
deleting the CPU renderer. Our contract — the CPU is a byte reference, the GPU a declared tolerance
class — is stricter than every precedent found, and it decides the choice: a system whose CPU path is
generated by its own compiler pipeline (CubeCL's LLVM JIT, Halide, ISPC with its FMA default, Slang's
CPU target) cannot be our reference without an audit, while a Rust text compiled by rustc can,
because rustc never contracts `a·b + c` and never reassociates without an explicit intrinsic.

**Second. The API is not the axis; the CORE COUNT is.** The editors that "support CUDA, OpenCL and
Metal" expose a choice of driver API — the same GPUs, reached three ways. After Effects scales on a
second, independent axis: whole frames rendered in parallel on CPU cores (Multi-Frame Rendering).
On our machine, one text compiled for AVX2 and cut into bands of rows went from 31 ms to 3.1 ms per
4K frame from 1 to 32 threads, while the GPU (here llvmpipe, itself a 32-thread SIMD executor)
needed 5.3 ms for the pass alone and 13.5 ms with the upload and readback a CPU-side caller pays.
For a point-wise effect, the readback costs more than the math.

**Third. WGSL and Rust already share a subset.** `fn f(v: vec4f, n: f32) -> vec4f { let x = …;
return …; }` parses in both languages once the Rust side has `vec4f` as a type AND a constructor
function (types and functions live in different namespaces in Rust) and `f32` aliased to f64. So
one text gives the f64 CPU reference and the f32 GPU kernel with no compiler of our own and no new
toolchain — the trick behind wgsl-rs and our 330-line prototype.

## Pros

- One text per point-wise kernel: the two copies that drifted apart (the hand-written WGSL of Color Grade added `128 + br·255` as one term, the CPU in two) cannot drift, because there is nothing to mirror.
- The SIMD levels come free and keep the bytes: the same loop compiled for SSE4.1, AVX2, AVX-512 (and NEON on ARM) — no twin to write, no twin to test against the scalar one (t1500 holds all levels at once).
- The CPU path becomes a real backend, not only a fallback: 35× the shipped scalar Color Grade at 4K on 32 threads, faster than llvmpipe's GPU pass and well below a GPU round trip.
- No new dependency, no nightly, no C++/LLVM toolchain: the GPU side stays wgpu (fragment passes, llvmpipe works), the reach stays Vulkan/DX12/Metal/GL.

## Cons

- The subset is narrow: no `var`, no `if` (a `select` evaluates both sides), no loops, no arrays. Point-wise kinds fit; barriers with taps or neighbourhoods do not without a translator (a proc-macro that reads the Rust tree and prints WGSL — what CubeCL and rust-gpu do at much larger cost).
- f64 on the CPU halves the SIMD width against f32. An f32 reference would change ≈ 1 channel in 80 000 by 1 LSB — the goldens regenerate.
- ≈ 28 KB of machine code per kernel for four SIMD copies (≈ 1 MB for every video kind).
- CUDA/OpenCL stay out: no hardware we do not reach already, and a third text plus a third tolerance class per effect; OpenCL is deprecated on Apple and was dropped by Blender for driver bugs.

## What users say

> "driver bugs, and stalled OpenCL standard has made maintenance too difficult"
> — Brecht Van Lommel (Blender), on removing OpenCL from Cycles, 2021-04-23, https://code.blender.org/2021/04/cycles-x/

> "Software rendering can cause poor performance and rendering in 8-bit"
> — Adobe community manager, announcing the removal of Premiere's software renderer, 2025-01-07, https://community.adobe.com/announcements-732/now-released-software-rendering-option-removed-311771

> "when using the GPU, Premiere always blends in linear light"
> — Walter Soyka, quoted on the Adobe forum about GPU vs software renders differing, 2019-11-21, https://community.adobe.com/t5/premiere-pro-discussions/gpu-acceleration-vs-software-only-changes-with-opacity-quality/m-p/10754064

> "we still use fast math … the speedup we get here is too big to ignore"
> — comment in Blender's `intern/cycles/CMakeLists.txt` (MSVC branch), main as of 2026-11-03, https://projects.blender.org/blender/blender/raw/branch/main/intern/cycles/CMakeLists.txt

## How it fits Kinotrain

CAPABILITY: openspec/specs/plugins/

### What already exists

- **"Shaders that compile" are already here.** `src/libs/kt-gpu/src/engine.rs` compiles WGSL at run
  time through wgpu 30 onto Vulkan (Linux, Windows, Android), DX12 (Windows), Metal (macOS) and GL
  (fallback, incl. llvmpipe). Every picked video effect carries its WGSL in its manifest
  (`Gpu::Wgsl` for a point-wise tap, a pass graph for a barrier); `assembled_shaders` pastes them
  into one fused pass. NVIDIA, AMD, Intel and Apple GPUs are all reached through these four APIs —
  the same reach CUDA + OpenCL + Metal would give, from one text.
- **The CPU path is the byte reference** (invariant 11): an f64 scalar kernel per effect, no FMA, no
  reassociation, `kt_plugin_api::math` instead of the platform libm. The GPU is held to it by
  `FrameTol` classes (t181).
- **SIMD — only where a barrier was measured slow:** AVX2 twins in `src/plugins/fx-video-blur/src/simd.rs`
  (glow's finish), `src/plugins/fx-video-stylize/src/simd.rs` (edges), `src/plugins/fx-video-camera/src/simd.rs`,
  `src/libs/kt-fx/src/video_simd.rs` and `src/libs/kt-engine/src/video_simd.rs` (host resampling and
  composite); audio: one AVX+FMA sinc in `src/libs/kt-fx/src/audio/sinc.rs`. The switch
  (`src/libs/kt-fx/src/simd.rs`) knows Scalar and AVX2 only — no SSE4.1, no AVX-512, no NEON for an
  ARM machine. **The point-wise kinds (Color Grade, Posterize, Duotone, Vignette, …) are scalar
  only** — the brief "every effect has a SIMD twin" is wrong for them.
- **Cores:** `std::thread::scope` in two places (`src/plugins/fx-video-camera/src/cpu.rs`,
  `src/plugins/fx-video-tape/src/sim.rs`). Everything else in a frame runs on one thread.

### The prototype (change `compute-backends`, 2026-11-03)

`src/libs/kt-plugin-api/src/shade.rs`: `shared_kernel!` takes ONE text written in the common subset
of Rust and WGSL and gives three forms — `cpu` (the text's `f32` is f64: the byte reference),
`cpu_f32` (a real f32) and `WGSL` (the same tokens, `stringify!`). `run_pointwise` runs a point-wise
kernel over bands of rows on scoped threads, with one loop compiled for SSE2/SSE4.1/AVX2/AVX-512 and
picked at run time. Color Grade written once: `src/plugins/fx-video-color/src/single_source.rs` (30
lines replace `grade` + `color_grade.wgsl`). The shipped plugin is untouched.

Measured 2026-11-03 on the build machine: Intel i9-13900KF in a VM (32 threads, AVX2, **no
AVX-512**), release profile, a frame crossing every byte value, parameters (0.12, 0.35, 1.6, 60°),
best of 8–15 runs, the frame copy subtracted. The VM has **no real GPU** (QEMU VGA), so the "GPU" is
llvmpipe — Mesa's Vulkan on the CPU, itself a 32-thread SIMD executor; real-GPU numbers need the
owner's machine (the command is in the benchmark's doc line).

| Path (Color Grade, ms per frame) | 1080p | 4K |
|---|---|---|
| shipped scalar (`grade` through `frame_with`) — today | 26.7 | 108.4 |
| single text, baseline SSE2, 1 thread | 22.1 | 88.6 |
| single text, SSE4.1, 1 thread | 10.2 | 42.2 |
| single text, AVX2, 1 thread | 7.9 | 31.1 |
| single text, AVX2, 4 threads | 2.6 | 9.3 |
| single text, AVX2, 16 threads | 1.3 | 4.6 |
| single text, AVX2, 32 threads | 1.0 | 3.1 |
| llvmpipe, hand-written WGSL: pass only / upload+pass+readback | 1.51 / 3.81 | 5.27 / 13.46 |
| llvmpipe, single-text WGSL: pass only / upload+pass+readback | 1.57 / 4.14 | 5.69 / 14.56 |

Bytes: the single text's CPU form equals the shipped kernel **byte for byte** at every SIMD level
and band count (t1500, six parameter sets). Its real-f32 form differs from the reference on 104 of
8 294 400 channels at 1080p (396 of 33 177 600 at 4K), by 1 LSB. On the GPU both WGSL texts hold
`FrameTol::BILINEAR` (t1501): hand-written 140 / single text 175 channels of 8.3 M differ from the
CPU by 1 LSB at 1080p; the two GPU texts differ from each other on 65 channels by 1 — the
hand-written mirror added `128 + br·255` as one term, the CPU (and the single text) adds them in turn.

Cost: no dependency added; `fx-video-color` compiles in ≈ 0.5 s with or without the module (within
noise); its rlib grows 24 KB. Per effect the four SIMD copies of the loop are ≈ 28 KB of machine code
(SSE4.1 11.4 KB, AVX2 6.4 KB, AVX-512 5.0 KB, the dispatch 4.7 KB) against 0.9 KB of the scalar loop —
≈ 1 MB for every video kind. The shipped binaries do not contain the prototype (nothing calls it).

### What is missing

- A **shared CPU executor**: bands of rows on a pool for every point-wise and barrier kind, not
  `thread::scope` in two plugins. On this machine it is the larger half of the gain (AVX2 1 thread →
  32 threads: 31 → 3.1 ms at 4K).
- **One text per kernel.** Today a point-wise kind is two texts (f64 Rust + WGSL) kept equal by
  hand and by t181; a barrier with a twin is three.
- **SSE4.1 as a level.** `floor`/`round` are libm calls on the x86-64 baseline; SSE4.1 alone halves
  the scalar kernel (22 → 10 ms at 1080p) without touching a byte. Every x86-64 CPU since 2008
  (Penryn) / 2011 (Bulldozer) has it.
- **ARM.** No NEON level; an ARM Linux or Windows machine runs the scalar code. The single text
  compiled with NEON enabled would need no new kernel code.

### What hinders

- **The subset is narrow.** It fits point-wise kinds (no `var`, no `if`, no loops). A barrier
  (blur taps, edges' neighbourhood, the tape's filters) needs loops and array reads: either a bigger
  subset with a translator (a proc-macro reading the Rust syntax tree and printing WGSL — what
  CubeCL does), or barriers keep two texts.
- **The GPU is fragment passes, not compute** (`src/libs/kt-gpu/CLAUDE.md`): egui-wgpu on GL gives
  WebGL2 limits, so compute cannot run on THAT device. It is not a limit of the machine: llvmpipe on
  Vulkan runs compute (`src/libs/kt-gpu/src/compute.rs`), and the first version of this note
  was wrong to read it as one.
- **wgpu is pinned to eframe's major** — a library bringing its own wgpu (CubeCL) means two majors in
  one process, incompatible types, the preview unable to share the device.
- **f64 halves the SIMD width.** An f32 reference would double it but regenerates the goldens
  (t26/t11/t67) — a reference change only the owner orders.

### Which invariants it touches

7 (one composition path; CPU the byte reference, GPU within `FrameTol`) and 11 (determinism). The
prototype keeps both: the CPU bytes do not move, the GPU class does not move. CUDA or OpenCL as a
third backend would add a third text and a third tolerance class to hold against the CPU.

## Estimate

| What | Answer |
|---|---|
| Scope | XL — two rounds if the owner orders the full migration (see the memo) |
| Where the main work is | kt-plugin-api (subset, executor), every `src/plugins/fx-video-*` crate, kt-gpu (assembly unchanged) |
| Project format | does not touch |
| Tests that will have to be written | per kind: single text == the former CPU bytes at every level/thread count; WGSL within its class (t181 already loops over the registry) |
| Depends on | F-EXT-003 (the plugin contract) |
| Breaks compatibility | no (bytes kept); an f32 reference would regenerate goldens |

## Verdict

Take the mechanism, not a framework: (1) a shared multi-core CPU executor (bands of rows, byte-identical) and
SSE4.1/AVX2/AVX-512/NEON copies of ONE loop instead of hand twins; (2) one text per point-wise kernel in the
Rust∩WGSL subset (prototype `kt_plugin_api::shade`). Do NOT add CUDA or OpenCL: wgpu already reaches every
GPU vendor through Vulkan/DX12/Metal, and each extra API is a third text and a third tolerance class. Barriers
keep their two texts until a translator is worth its cost. The migration itself is the owner's decision (memo below).

## Sources

Read 2026-11-03; core-editor rows from vendor help and forums, not checked live; the outside-core and project rows from vendor documentation, release pages and source code.

- https://learn.foundry.com/nuke/Content/reference_guide/other_nodes/blinkscript.html ; https://learn.foundry.com/nuke/11.1/content/reference_guide/other_nodes/blinkscript.html
- https://code.blender.org/2021/04/cycles-x/ ; https://projects.blender.org/blender/blender/raw/branch/main/intern/cycles/CMakeLists.txt ; https://projects.blender.org/blender/blender/raw/branch/main/intern/cycles/device/cpu/kernel.cpp
- https://openfx.readthedocs.io/en/main/Reference/api/file/ofxGPURender_8h.html
- https://community.adobe.com/announcements-732/now-released-software-rendering-option-removed-311771 ; https://community.adobe.com/questions-534/multi-frame-rendering-is-here-aka-the-multithreading-you-ve-been-asking-for-314552
- https://forum.blackmagicdesign.com/viewtopic.php?p=1148722
- https://github.com/halide/Halide/releases ; https://halide-lang.org/docs/WebGPU.html
- https://phoronix.com/news/Intel-ISPC-1.32-Released ; https://crates.io/crates/ispc_rt
- https://www.phoronix.com/news/PoCL-7.0-Released ; https://github.com/AdaptiveCpp/AdaptiveCpp/releases
- https://crates.io/crates/cudarc ; https://rust-gpu.github.io/blog/2025/03/18/rust-cuda-update
- https://github.com/tracel-ai/cubecl/releases ; https://crates.io/api/v1/crates/cubecl-wgpu/0.11.3/dependencies ; https://crates.io/api/v1/crates/cubecl-llvm/0.11.3/dependencies
- https://github.com/Rust-GPU/rust-gpu/releases ; https://docs.rs/crate/wgsl-rs/latest
- https://docs.rs/naga/latest/naga/back/index.html
- https://shader-slang.org/slang/target-compatibility ; https://github.com/shader-slang/slang/releases
- Our measurements: `src/plugins/fx-video-color/tests/single_source.rs` (`bench_color_grade_cpu`), `src/libs/kt-gpu/tests/single_source.rs` (`bench_color_grade_gpu`), change `compute-backends`.

## Decision memo for the owner

Your request (C2, 03.11.2026): «we have "math" in each place of our own, and it is not accelerated … on
a machine there may be AVX, or cuda, or opencl, or vulkan … there is something like shaders that
can compile».

**What exists now.** "Shaders that compile" we already have: video effects on the video card
go through wgpu, and one WGSL source compiles at startup under Vulkan, DX12, Metal or GL. Through
them all video cards are available: NVIDIA, AMD, Intel, Apple. You are right about something else:
- on the CPU every effect is written separately (an f64 reference, and the heavy ones also have an AVX2 copy);
- the per-point effects (Color Correction, Posterize, Duotone, Vignette) have no AVX2 at all;
- a frame is computed on ONE core out of 32: threads exist only in "Camera" and "Film".

In total an effect is up to three sources, and the machine is loaded at 1/32.

**What was measured** (a prototype on "Color Correction", a 4K frame, i9-13900KF; there is no real
video card on the build machine):

| Variant | ms per 4K frame |
|---|---|
| now (scalar reference, one core) | 108 |
| the same single source, AVX2, 1 core | 31 |
| single source, AVX2, 32 threads | 3.1 |
| llvmpipe "video card": pass only / with upload and download | 5.3 / 13.5 |

The bytes are the same as today's reference, on any instruction set and with any number of threads (test
t1500). The WGSL form of the same source fits within the effect's tolerance on the video card (t1501).

**Recommendation.** Take a mechanism, not someone else's system: one kernel source plus a shared
multi-core executor. Do not add CUDA and OpenCL:
- they bring no new video cards, all are already available through Vulkan/DX12/Metal;
- each such API is a third source of every effect and a third tolerance;
- Apple dropped OpenCL, Blender threw it out over driver bugs.

Ready-made systems do not fit:
- CubeCL — compute shaders only (do not work on our fallback GL path) and a heavy LLVM for the CPU;
- Halide, ISPC, Slang — a second language and C++/LLVM in the build;
- rust-gpu — a nightly compiler build.

None of them keeps the CPU path byte-for-byte: each has its own compiler with its own rounding
rules.

**What the migration will cost** (an estimate of agent working time; effects now: 24 video, of them 6
per-point, 14 barrier, 4 geometric and 1 streaming, plus 32 transitions and 18 audio):

1. **Stage A — a multi-core executor and SSE4.1/AVX2/AVX-512 levels for ALL video effects without
   rewriting kernels.** About 1.5 weeks.
   - Bytes do not change by construction: a pixel does not depend on neighbouring bands.
   - Gives the main part of the speed-up: on this machine 10–35× for per-point effects.
   - Works both in preview and in the final render. This complements `export-throughput`, which
     parallelises the export stages, not the math.
   - Risk is low.
2. **Stage B — a single source for the 6 per-point effects and 32 transitions.** About 2 weeks. Transitions
   need the subset extended: `if`/`var` via a procedural macro.
   - Risk is medium: transitions must match byte-for-byte with the current CPU reference. Each
     keeps its own test.
3. **Stage C — barriers (blur, outlines, VHS…).** 4–6 weeks: a translator of loops and arrays
   Rust→WGSL is needed, and manual AVX2 copies are in places faster than automatic ones.
   - Risk is high. I propose deciding after A and B, by measurements.
4. Sound is not part of this mechanism: the audio chain is sequential in state (filters with memory).
   Accelerating it is a separate topic: parallel across tracks and events.

**Questions only you can decide:**

1. **Stage A — do it?** Not a single byte changes, the CPU speed-up is several-fold.
   - "Yes" — the next wave.
   - "No" — the CPU stays a single-core fallback path.
2. **Reference f64 or f32?** Now the reference is f64.
   - f32 doubles the SIMD width and is closer to the video card, but changes ≈ 1 channel in 80,000 by 1 unit. All
     golden reference frames are regenerated.
   - "Keep f64" — nothing breaks, speed is slightly lower.
3. **The language subset for the single source.** Branching is written as `select` (both branches
   are evaluated), without loops. Is such a "kernel language" good enough for stage B, or should a full
   translator be made at once (more expensive, see stage C)?
4. **CUDA/OpenCL — confirm "no"?** The exception is if you have a machine where Vulkan/DX12
   is unavailable but CUDA is. Then name it.
5. **ARM (Apple silicon, Linux/Windows on ARM) — a target platform?** If yes, the single source gets
   NEON without new code, but an ARM build and CI are needed.
6. **A measurement on your video card.** There is no real one here. The command (from the `src` directory):
   `cargo test --release -p kt-gpu --test single_source -- --ignored --nocapture`. It will show
   how much a pass and a frame download cost on your hardware against 3 ms on the CPU.

## Owner's answer and revision (04.11.2026)

Owner: «My request was not only about CPU rendering … I do not believe it is impossible to take
say opencl or better vulkan and not write on it all sorts of things where we for example use AVX»; «damn the
reference»; «"a limited kernel language" - do we really need to invent some language too?»; «yes ARM is needed».

**He is right, the memo above answered a too narrow question.** It was held back by the requirement of a
byte-exact reference on the CPU. Without it the common subset language and the CPU copy are not needed: a kernel is written as an ordinary
WGSL compute shader, with loops, arrays and `if`. The claim that "compute does not work on llvmpipe"
was a mistake: only the interface device on GL does not work.

A check (the coder probe entered the program as `src/plugins/fx-video-codec/src/wgsl/`; `compute_vhs_cost.rs`, release, 1080p, Vulkan via
llvmpipe, no real video card here, someone else's work was running on the machine, load ≈ 25; at load ≈ 48 the coder gave 78/70 ms):

| What | Now, CPU | Vulkan compute on emulation |
|---|---|---|
| Datamosh coder, P-frame | 67 ms (one thread) | 34 ms (with upload and download) |
| Coder quality, luma PSNR | 46.01 dB | 46.01 dB |
| VHS Tape | 95 ms (line bands) | 108 ms (the current graph of 14 fragment passes) |

Instead of stages A/B/C: a compute node in the plugin contract and our own Vulkan device; then Datamosh (it has
no GPU path at all); then the heavy effects and deletion of their CPU and AVX copies (816 lines, all
x86-64 only). The `shade`/`single_source` prototype is deleted with it.
Second owner's answer (04.11.2026): «and if we delete it - we will not be able to work even through llvm on
the current machine»; «both video and audio, the reference can be deleted/updated».

- **A machine without a video card works.** All measurements above were made exactly this way: Vulkan via LLVM (llvmpipe,
  the `mesa-vulkan-drivers` package). The earlier wording "heavy effects will not compute there" is true only
  where there is not a single Vulkan/DX12/Metal: Linux without this package and Windows without a driver (WARP on
  CI took minutes and crashed, so it is disabled). Shipping our own software Vulkan was not tested.
- **Video and audio references can be deleted or updated.** Sound stays on the CPU: removing
  the reference allows changing its bytes, it does not move it onto the video card.

Owner's decision: «yes, we delete» (04.11.2026). Stage 1 done in change `compute-kernels`: the compute door in
the plugin contract, a separate device, the Datamosh coder on shaders, its CPU source deleted.

The cost of deleting the CPU frame assembly, not shown to the owner at the decision: the showcase export on this
machine without a video card is 95.6 s on the CPU versus 133.9 s through llvmpipe, by the `export-throughput` measurement
(`openspec/specs/export/design.md`). The reason is there too: llvmpipe draws one frame per one queue.
The owner was shown this figure, his answer: «delete it» (04.11.2026). Stage 2 done in change
`compute-kernels-render`: the CPU frame assembly and all CPU and SIMD copies of video kernels deleted.

A measurement of the final path in the program (release, 1080p, the same picture, Vulkan via llvmpipe, load ≈ 20):
P-frame 46 ms versus 67 ms of the former coder. The probe had 34 ms: the final path re-creates buffers on
every frame and reads back the whole remainder, not only the restored frame. The first frame after startup
took 6.6 s (a one-off spike under load, see D1 in `compute-kernels-render`: repeated cold
starts give less than 0.7 s, and the second run is served by the Mesa cache): opening the device and compiling two shaders on llvmpipe; the probe did not see this,
because its timer started after the compilation.

The llvmpipe limitation "one frame per queue" is bypassed by a device per working thread (D4 of the same
change): final pairs in a row on 8 devices: showcase 144 s versus 115 s of the former CPU
assembly, 25 % slower, reproducible to within a second; the demo 41 s versus 31–49 s. Memory
17 GB versus 7 GB on showcase. The figure 133.9 s versus 95.6 s that the owner saw was for one
device and gave 40 %.

Update 06.11.2026 (`gpu-render-hardening`): the decoder threads of the renderer are limited to four, the device ceiling
is 4, and showcase became 130 s and 8.7 GB versus 100 s and 7.2 GB of the former CPU assembly on
a quiet machine (29 % slower), the demo 34 s versus 30 s (14 %). Seven generators moved to shaders, the rest are cheaper
than a compute frame and stayed.

Still without shaders: frame blending when stretching, `fit_into`, cheap generators, text.
Sound stays on the CPU for the reasons above.
