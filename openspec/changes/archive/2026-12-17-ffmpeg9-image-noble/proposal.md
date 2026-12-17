# Proposal: ffmpeg9-image-noble

> fx-graph, 2026-12-17. The code is the orchestrator's and is on orch (`cae6abd7`, `37901d32`, `d349ed8f`, `5aa85231`); this change is
> its paper: the delta of `distribution`, deployed and archived in the branch that carries it. Found-defects 1187, 853.

## Why

The FFmpeg 9 test job of the CI ran on the build container's base, Ubuntu 22.04 (glibc 2.35; its software Vulkan is
lavapipe on Mesa 23.2 / LLVM 15). There the job's test processes faulted in LLVM at their exit — the thread
`pipeline-warm` at one instruction of libLLVM-15, or a thread of the test's own — with the LLVM gate and without it,
with the shadow device and without it (found-defects 1187): a job red four times in five cannot stand between a stage
and master (kkt-26.12.09 K3). The same tests are green for months on the machine the stage's tests run on, Mesa 25.2.8
/ LLVM 20.1.2. So the test image takes those versions: it stands on Ubuntu 24.04, and the release images stay on 22.04.

## What Changes

- `src/packaging/Dockerfile` holds two bases, each by digest: `base` (Ubuntu 22.04, glibc 2.35 — every release image)
  and `base-noble` (Ubuntu 24.04 by digest, `ARG UBUNTU_NOBLE_DIGEST` declared before the first FROM — the test-only
  `ffmpeg-test` stage alone). The toolchain pin is the same on both. (`cae6abd7`, `37901d32`)
- The lever of the shadow is gone: `ffmpeg-test.sh` passes no `KT_GPU_SHADOW`, and t3686's table has no entry for it.
  (`cae6abd7`)
- The guard reads both bases: `dist-check.py` keeps the two FROM lines and the two ARG lines by digest, keeps the two
  `ARG RUST_TOOLCHAIN` lines equal, wants each digest's ARG before the first FROM, and reads the stage under
  `FROM base-noble AS ffmpeg-test`; t866 has five copies more: `base-by-digest`, `noble-base-by-digest`,
  `noble-arg-after-first-from`, `noble-digest-not-a-hash`, `toolchain-differs-between-bases`. (`cae6abd7`, `d349ed8f`,
  `5aa85231`)
- `distribution`'s spec says it: "One build container, described by a committed file" names the two bases; "FFmpeg 9
  on Linux is proven against a pinned source build" says where the stage stands and why.

## Capabilities

### Modified Capabilities

- `distribution`: the two requirements above.

## Impact

- Code: `src/packaging/Dockerfile`, `src/scripts/dist-check.py`, `src/scripts/ffmpeg-test.sh`,
  `src/apps/kt-cli/tests/dist_guard.rs` (t866, t3686's table) — the orchestrator's commits, on orch already.
- The CI: the Dockerfile's hash moved, so its four caches (the FFmpeg 9 test image and its target, the Windows image
  and its target) build once more.
- What the CI no longer sees: the program's engines on the 22.04 stack — found-defects 1187 names what is left
  without a witness and the witness to come. The product's defect stays open.
- Not here: the cure of the product's defect.
