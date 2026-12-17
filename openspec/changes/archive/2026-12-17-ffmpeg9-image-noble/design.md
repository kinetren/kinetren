# Design: ffmpeg9-image-noble

> The code is the orchestrator's, on orch: `cae6abd7` (the FFmpeg 9 test image on Ubuntu 24.04; the lever of the shadow gone from
> `src/scripts/ffmpeg-test.sh` and from t3686's table), `37901d32` (the noble digest's ARG stands before the first FROM — the image's
> Dockerfile), `d349ed8f` (t866's array of nine — the tree the first green job ran on), `5aa85231` (a base's ARG stands before the first FROM; the three
copies t866 lacked — the review's A18 and A19). This design is the paper of that code and of
> its words (fx-graph, 2026-12-17); the delta of `distribution` is deployed and archived in the branch that carries it.

## What was true (found-defects 1187)

On the build container's base, Ubuntu 22.04 (glibc 2.35; software Vulkan: lavapipe on Mesa 23.2 / LLVM 15), the FFmpeg 9
test job's processes faulted in LLVM at their exit: three times in two full jobs with the gate — t663 and t3444 with the shadow and the gate (05:09, 05:14), t2151 with the gate and no shadow (07:01) — at one instruction of libLLVM-15, the address `400000018` each time the kernel's log was read that day (three times); the run of 2026-12-09, before the gate (t3998, t4106), is where row 1187 starts and is not in this count. The stands under gdb had ranked the arms, not proved one: as is
two faults in 64 runs, the gate none, no shadow none. The lever of the shadow (`22d87c66`) was tried for one job and
took the next off its guard: the fault came without the shadow too. The shadow is one user of LLVM among others.

## D1 — Two bases, one file

The one committed Dockerfile holds two bases, each by digest: `base` (Ubuntu 22.04 — `FROM ubuntu:22.04@${UBUNTU_DIGEST}
AS base`, glibc 2.35: every release image) and `base-noble` (Ubuntu 24.04 — `FROM ubuntu:24.04@${UBUNTU_NOBLE_DIGEST} AS
base-noble`, glibc 2.39: the test-only `ffmpeg-test` stage alone). The three steps of the toolchain's install stand
twice, character for character, and both `ARG RUST_TOOLCHAIN` lines read the same version. A digest's ARG must be
declared before the first FROM or a FROM line cannot use it — `37901d32` is that fix: declared inside the stage, the base
was empty and the image did not build ("failed to parse stage name ubuntu:24.04@").

Why two bases and not one newer: the release promise is glibc 2.35 (the README's "Install"), and `base`'s layers are the
release images' cache — its instruction lines are not touched. Why a second base at all: the test image must carry a software Vulkan where no such fault was seen, and the machine the stage's tests run on has shown for months that Mesa 25.2.8 / LLVM
20.1.2 is one — the premise is the host's months on these versions, not a report of another function.

## D2 — The stage on the second base

`FROM base-noble AS ffmpeg-test`: the stage is what it was — FFmpeg 9.0.2 built from the pinned source tarball, its
SHA-256 checked, registered with the linker, nextest — on another base. `linux` is still the last stage, so a plain
`docker build` produces the Linux build image as before; nothing of `ffmpeg-test` reaches a tarball, a zip or a release
(t866's `shipped` copy holds that). The lever of the shadow is gone with the stage's move: `ffmpeg-test.sh` is its text
from before `22d87c66`, and t3686's table lost its entry in the same commit.

## D3 — What the guard reads

`src/scripts/dist-check.py` (`check_container`): the two FROM patterns and the two ARG patterns (`sha256:` and 64 hex
digits) match their four lines; each digest's ARG stands BEFORE the first FROM (`5aa85231` — the one thing that went
wrong on 2026-12-17: declared inside the stage, the noble digest left the base empty and the image did not build; the
build says it loudly, and the guard reads it now too); the first `ARG RUST_TOOLCHAIN` is the pin and each later one is
compared with it; the stage is read under its new FROM (`check_ffmpeg_test`). t866 holds five copies more:
`base-by-digest` and `noble-base-by-digest` (a base taken by the tag), `noble-arg-after-first-from`,
`noble-digest-not-a-hash`, `toolchain-differs-between-bases`. On `5aa85231` the array is of twelve, and on that tree
t3686, t834, t835 and t866 are 4 of 4 (the orchestrator's run).

## D4 — What the job on 24.04 proves, and what it does not

It proves what it always proved — the FFmpeg 9 proof (`KT_EXPECT_FFMPEG_MAJOR=9`, the FFmpeg tests) — now on the host's
stack. The first job on it (the tree `d349ed8f`, 2026-12-17 07:30–07:35): `1013 tests run: 1013 passed, 5 skipped` in
257 s, no fault — against 1566 s with two faults, and 1229 s with one, on the image of 22.04. One job is a fact, not a
proof of a rate: found-defects 1187 counts two greens anew and keeps the size. It does not witness the program's engines on the stack of 22.04: from `d349ed8f` no job of the CI runs it, and
the product's defect stays open. Found-defects 1187 names what is left without a witness and the witness to come (a
counted stand in the kept 22.04 image after each finish, not blocking a stage).

## D5 — The price, once

- The Dockerfile's hash moved: the CI's four caches keyed by it build once more — the FFmpeg 9 test image
  (`.github/workflows/ci.yml:208`), its target (`:234`), the Windows image (`:289`) and its target (`:316`). The
  Windows stages' own layers are cached by their content; all four keys carry the Dockerfile's hash.
- The two images share one target directory (`src/scripts/ffmpeg-test.sh:48`: `target/ffmpeg-test-container`). The noble
  job's compilation began with one crate, `kt-cli`; the rest was built in the 22.04 image and ran on 24.04 — a cached
  rlib built on 22.04 runs on 24.04, not the other way. So a stand in the kept 22.04 image builds there itself, in a
  target directory of its own, or cargo hands it what the noble job built (fx-graph's reading of the job's log).

## D6 — Not done here

- A second CI job on the kept 22.04 image: it would be red four times in five until the product's defect is cured; the
  witness is a counted stand after each finish instead (found-defects 1187).
- The cure of the product's defect on the 22.04 stack — a change of its own after the stage, with the LLVM gate's
  removal decided in it (one job with `KT_LLVM_GATE=0` on a cured tree, in the 22.04 image).
- The Dockerfile's sentence that the 24.04 image "has not the fault of 22.04's" was written before a job on it ended
  (the review's A20): its support is the host's months on these versions, its proof the jobs counted in found-defects
  1187 — the first of them green; if one faults, the sentence and the counts change together.
