# Tasks: ffmpeg9-image-noble

> The code is the orchestrator's (`cae6abd7`, `37901d32`, `d349ed8f`, `5aa85231`), on orch already; the paper is fx-graph's. The change is
> archived in the branch that carries the paper.

## 1. The image (the orchestrator)

- [x] 1.1 `base-noble` — Ubuntu 24.04 by digest, `ARG UBUNTU_NOBLE_DIGEST` before the first FROM — and `FROM base-noble AS
      ffmpeg-test`; the release stages on `base` untouched (`cae6abd7`, `37901d32`)
- [x] 1.2 The lever gone: `ffmpeg-test.sh`'s line and t3686's entry in one commit (`cae6abd7`)
- [x] 1.3 `dist-check.py` keeps both bases by digest, each digest's ARG before the first FROM, and both toolchain pins
      equal; t866's five copies more, its array of twelve (`cae6abd7`, `d349ed8f`, `5aa85231`)

## 2. The paper (fx-graph)

- [x] 2.1 The delta of `distribution`: "One build container, described by a committed file" (two bases, both by digest,
      the pins equal — found-defects 853's line) and "FFmpeg 9 on Linux is proven against a pinned source build" (the
      stage's base and its Why — found-defects 1187)
- [x] 2.2 Found-defects 1187 (the third fault, the lever, the image, two greens anew, what is left without a witness),
      853 and 854, with the first green's count on the new image; the LLVM gate's Why in `video-plan`. The README is not
      touched: its "Install" is the owner's promise, and the line about the 22.04 stack is his to write (the stage's report)
- [x] 2.3 The archive: `openspec archive ffmpeg9-image-noble --yes`, after a dry run in a `mktemp -d` copy of `openspec/`
