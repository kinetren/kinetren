# Design: arm-build

> Revision 3 (2026-12-21, on orch `ec1929e5`; fx-graph, by reading, after the audit's list D —
> `docs/reviews/changes-audit.md` §4): the pointers to what is archived, the measurement's home (D2), nextest and the
> GPU doors in D3, the Flatpak manifest (D3, task 1.4). Revision 2 (2026-12-01, on orch `273c2ded`, the branch that
> never merged): determinism-relaxed's D7 folded in — aarch64 is held by the stored references within the classes, not
> by x86's bytes. Revision 1 (2026-11-22), base `3d66d630`. Q1 decided 2026-11-23 (D5): Linux aarch64 first.

## Context

- Releases: Linux x86-64 tarball (Ubuntu 22.04 container, glibc ≥ 2.35, no libav in `ldd`) and the Windows zip
  (mingw cross-build), Flatpak (spec `distribution`).
- The audio fast path: `kt_plugin_api::fast!` compiles a block twice on x86-64 (baseline and AVX2 with a runtime
  choice); since determinism-relaxed the two are within the kind's class of each other (t1981). `KT_SIMD=0` forces the
  baseline.
- Determinism — `determinism-relaxed`, archived 2026-12-17 (`openspec/changes/archive/2026-12-17-determinism-relaxed/`;
  its text is history's and is not edited): the same bytes run to run on one machine; across machines within the kind's
  class of ONE stored reference (`AudioTol`, `FrameTol`); `kt_plugin_api::math` forwards to std (t4181). Its D2 sets
  every threshold at twice the largest difference measured over five platforms — Linux x86-64 with glibc, Windows by
  mingw under wine, `std` against the former frozen math, the AVX2 path against the baseline, and "aarch64 once
  `arm-build` runs". The fifth is this change's; its measurement lives here (D2), no longer in the archived table.
- The owner's G17 (`docs/ktprompts/kkt-26.11.30-index.md`, row G17 — the answer to Q87): "the strictness of 'byte for
  byte' is cancelled: the rule must be relaxed".

## D1. The build

An aarch64 stage in `packaging/Dockerfile` (Ubuntu 22.04 arm64 base, the same packages), `release-build.sh --target
linux-aarch64` → `kinetren-<version>-linux-aarch64.tar.gz`; the same `ldd` and GLIBC checks. Built natively on an ARM
runner (no QEMU: too slow for a full build). The stage is the apply's: the base is taken by a digest there, and an arm64
base needs a manifest-list digest or a second `ARG` (task 1.1).

Before a runner exists the references are measured here by an instrument of this one task (D2): `src/packaging/
Dockerfile.aarch64` and `src/scripts/aarch64-test.sh` — the tests cross-built for `aarch64-unknown-linux-gnu` and run
under `qemu-aarch64`, the audio references alone.

## D2. aarch64 is held by the stored references (revision 2)

On aarch64 `fast!` emits one path (NEON is in the baseline target features). The ARM job runs the same reference tests as
x86 — t11, t973c, t1981, t2171, t2173, t2315, t2680, t2317, t2174, t1019, t1048, t4180 — against the SAME stored files,
within each kind's class; and each path repeats its bytes there (level 2). A failure on the edge is that platform's
measurement: the class is set at twice it (determinism-relaxed D2), never a second reference.

**The measurement's home is this table (revision 3).** The archived design's D2 table holds the first aarch64 row as it
was written on 2026-12-01; a table in an archive is not edited, and the number there is a fact of one tree. A row here is
current when it was taken by the instrument of this change on the tree it names; a tree that moves the audio kernels, the
math or the toolchain repeats it. The run is `KT_PRINT_DIFF=only` (each comparison prints what lies between the run and
the reference and judges nothing); the script counts the lines and prints the row.

| Date | Tree | Instrument | Audio cases moved | Largest | Frames moved | Other numbers |
|---|---|---|---|---|---|---|
| 2026-12-01 | orch `273c2ded` | the `aarch64-cross` stage of `packaging/Dockerfile` and `scripts/aarch64-test.sh` of the branch `arm-build` (never merged): cross-built, run under `qemu-aarch64`; NEON baseline, aarch64 glibc's libm; `KT_PRINT_DIFF=only` | 5 of 373 | pitch shift 5.9e-7 LU, 6.5e-6 dB a band (SIGNAL), max\|Δ\| 1.96e-5; phaser 5.25e-7, RMS −147.4 dBFS (CLOSE) | 0 of 5 (CPU frames only: no adapter under qemu) | — |
| 2026-12-22 00:43 | orch `ec1929e5`'s sources of the three packages, on the instrument's commit `fc6f6be5` | `src/packaging/Dockerfile.aarch64`, `src/scripts/aarch64-test.sh`: cross-built (170 crates, 9 min 04 s, 21 GB), run under `qemu-aarch64`; NEON baseline, aarch64 glibc's libm; `KT_PRINT_DIFF=only`; 14 tests (the twelve names of the list above — t11 has three functions), all ended, the longest 82.5 s | 10 of 495 | pitch shift 5.87e-7 LU, 6.49e-6 dB a band (SIGNAL), max\|Δ\| 1.96e-5 — the row of 2026-12-01 to three digits; the phaser 5.25e-7, RMS −148 dBFS (t2171's specialized path) and 4.92e-7, RMS −147.4 dBFS (t1981's two paths); the warp 1.19e-7; Pitch's vocoder of t2315: twin and laps max\|Δ\| 3.08e-3, RMS −73.8 dBFS, 1.04e-6 LU, 4.70e-3 dB a band — and curved max\|Δ\| 2.50e-4, RMS −77.4 dBFS, 8.99e-4 LU, 6.47e-4 dB a band; a nested reel 3.17e-8 | not measured: no `KT_DIFF frame` line is printed under qemu (0 of 0) — the five CPU frame lines of 2026-12-01 are no longer in these tests' reach without a device or a decoder | the same fourteen with the comparisons judging (`--judge`): 13 hold, t2680 does not — "vocoder curved against its reference" is out of SIGNAL by its loudness, 8.99e-4 LU against 1.1e-5 (row 1214); t1019's 33 transition numbers 0; t2174's meter 0 |

**Two runs, and what each says.** The first (2026-12-21, 12:54) was cut 4.2 s into its tests by the instrument's author:
the cross build had taken 21 GB — against the 6 GB its door named — and the disk stood below its floor; the six
SIGTERMs of its log are that stop, not timeouts. The second (2026-12-22, 00:43) ran on the same binaries: all fourteen
end in 83 s under emulation, the slowest (t2680, 82.5 s; t2171, 76.9 s) is slow, not hung — a test's wait is bounded
by its own guard (`kt_time::test_deadline()`, t1671), and none reached it.

**What the judging says (row 1214).** On aarch64 Pitch's vocoder stands out of its class in one of t2680's forms: its
loudness moves by 8.99e-4 LU where SIGNAL allows 1.1e-5; its third-octave band stands (6.47e-4 of 5.5e-3 dB), and the
twin-and-laps form stands at 85 % of that band (4.70e-3 dB) with a loudness of 1.04e-6 LU. By D2's rule it is that
platform's measurement, and the class is set at twice it — which here means SIGNAL's loudness for every kind (the
pitch shift moves 5.9e-7 there) or a class of the vocoder's own. That is task 1.2's, after a reading: rustfft picks
its own path on aarch64 (NEON), as its SSE path moved the vocoder on x86 by 3.7e-3 (the archived table's row); whether
the loudness moves with the FFT's last bits or with a kernel of ours is what the reading is for. The measurement's
numbers are the row above either way.

Rejected (revision 1): "the aarch64 digests equal x86's byte for byte". NEON and aarch64's libm round some last bits their
own way; holding them to x86's bits was this design's hardest point, and the owner's G17 relaxed it.

**The instrument (revision 3) — a file of its own, not a stage.** The four caches of the CI are keyed by the whole of
`packaging/Dockerfile` (`.github/workflows/ci.yml`, lines 208, 234, 289 and 316), so a line there costs the next run two
images and two cold cross-builds. `src/packaging/Dockerfile.aarch64` takes the base by the same digest and the same pinned
toolchain as the build container, and no release path names it — the distribution guard holds all three (task 0.5); it
adds what the one measurement needs: the C cross compiler and the arm64 libc, the Rust target, nextest, `qemu-user`.
Nothing is shipped from it. `scripts/aarch64-test.sh` is made as `windows-test.sh` is (2026-12-21): it runs itself again
through `heavy.sh` (found-defects 849: inside the machine's memory bound; exit 75 is "not run"), bounds its container by
the session's `CMAX`, passes `CARGO_INCREMENTAL=0`, builds into `target/aarch64-check` — 21 GB, 24 with the image
(2.77 GB, built once) — behind two doors: before a run the disk must have them and its floor free, and while a container
runs the free space is read four times a minute
and below the floor the container is stopped (the first run crossed the floor: its door named 6 GB) — and names every
variable it passes in t3686's table. With no arguments it is the measurement (`KT_PRINT_DIFF=only`, the lines counted at
the end); `--judge` runs the same fourteen with the comparisons judging, as the stage does; `--check` type-checks
the three packages and their tests for aarch64 without a link or a run (2026-12-22: `Finished` in 1 min 35 s, 644 MB
left in `target/aarch64-check`, one warning — row 1215, the class walk's last row). The watcher of the floor is one for
the whole script, ended by the `EXIT` trap: a path that fails leaves no loop behind.

## D3. CI and release

`ci.yml`: an `ubuntu-24.04-arm` job runs the workspace tests under nextest (R.68 — the speed of verification; never
`cargo test`): the synthetic and the audio goldens. **The GPU tests' door (found-defects 858, 2026-12-21):** a test
skips only where no adapter stands or where the engine refuses the only one (WARP on a Windows runner without a card);
a software adapter the engine takes — lavapipe — is a device the tests run on, as in the x86 Linux job. So the ARM job
sets `KT_REQUIRE_GPU=1` (a missing device is a red, not a skip), and prints in its first lines the adapter it found;
task 1.2 writes that name here. A software adapter is not named in advance: whether GitHub's ARM runner has one is the
first run's to say. `release.yml`: the aarch64 tarball beside the x86 one. The Flatpak: the manifest
`src/packaging/flatpak/com.kinetren.Kinetren.yml` (in the tree since stage 28; its shape is guarded by t966–t968) names
no architecture today — which arches Flathub builds from it is its own default; task 1.4 reads it and names aarch64
there if the builder needs it named.

## D4. Class walk — "what differs on another architecture"

| Thing | Risk | Guard |
|---|---|---|
| audio kernels | FMA, libm, sum order | t3980: the stored references within the classes |
| video | GPU driver differences | `FrameTol` (as across x86 devices) |
| FFmpeg dlopen | SONAMEs | the same search plan; t3981 on the ARM runner |
| the crash handler (kt-crash) | stack unwinding per arch | t3982 symbolizes a test crash on aarch64 |
| a field read on one architecture alone | `dead_code` where it is not read: a check that refuses warnings is red on the ARM job | the instrument's `--check` (2026-12-22: one warning, row 1215 — `WarpSinc.avx` of kt-fx; cured at the apply, task 1.2), and from task 1.2 the job's own check |

## Rejected

- **A NEON intrinsics path** — the baseline already has NEON; an intrinsics path would be a second text to keep equal.
- **QEMU cross-builds for a release** — hours per build; native ARM runners exist. (For the measurement of the audio
  references alone qemu is the instrument: three packages' tests, not the workspace — D2.)
- **An `aarch64-cross` stage of `packaging/Dockerfile` as the measuring instrument (revision 2's)** — a line in that
  file rebuilds the CI's two images and two cross-builds (D2). The release stage of task 1.1 is another matter: it is
  what the CI is for.
