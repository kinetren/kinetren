# infra-memory-ci 779fcd20 (F1 of 7459a888), and fx-graph-outputs 451a0349 (3.2 second part, D11, D12)

spec-engine, 2026-12-09. Read against `779fcd20` (mosh-sharp) and `451a0349` (fx-graph). I read the code only; nothing
was built or run.

## Verdicts

| Commit | Verdict |
|---|---|
| infra-memory-ci `779fcd20`, the whole branch re-checked | **merge-ok**; F2 and F3 should follow soon (the next finish meets them) |
| fx-graph-outputs `c399edd9` | merge-ok, given earlier (edges' map, glow's bloom) |
| fx-graph-outputs `451a0349` | **merge-ok** |
| D12's implementation | not received yet; reviewed when fx-graph sends it |

## infra-memory-ci 779fcd20

**F1 is closed: a finish's container tests are bounded now.**
- Each `docker run` of ffmpeg-test.sh and windows-test.sh carries `--memory` and `--memory-swap` of the session's
  size.
- It runs under `heavy.sh --yield <size>`, which lowers `kinetren-heavy.slice`'s ceiling by that size while the
  container runs, and sets it back on exit (a trap).
- t3685 checks both on every `docker run` line.
- The row says the system's Docker is rootful and outside the user slice.

**The defaults** are as asked:
- a 10 GB reserve (24 GB of slice on 34 GiB);
- 14 GB a session;
- `CARGO_BUILD_JOBS` and `NEXTEST_TEST_THREADS` from the session's bound (9 for 14 GB) when unset;
- the numbers in row 849.

**F2. A yield takes the room from sessions already running, by killing.**
- `--yield` sets the slice's `MemoryMax` down at once: 24 → 10 GB with a 14 GB container.
- If the other sessions' builds hold more than that at the moment (a workspace build often does), the kernel reclaims,
  and then the OOM killer kills inside the slice. Another session's rustc or test dies with a red that reads like a
  defect. And it happens at the end of every finish.sh, its container stage.
- **The fix.** Before lowering, wait (bounded, and said) until the slice's `MemoryCurrent` is under the target. Or start
  the container with a smaller `--memory`, the room there is now, if waiting is not wanted.

**F3. The container's own cargo has no job limit.**
- `CARGO_BUILD_JOBS` and `NEXTEST_TEST_THREADS` are exported by heavy.sh but not passed into the container: there is no
  `-e`.
- So the container's cargo runs one rustc per core under a 14 GB `--memory`, and its OOM killer kills inside the
  container: the same random reds the job limit exists to prevent.
- **The fix.** Pass `-e CARGO_BUILD_JOBS -e NEXTEST_TEST_THREADS` to both runs, and add the two to t3686's named list
  (with "the session's bound, as on the host").

**N1. Two yields at once do not stack.**
- Each lowers the slice to `heavy − size` and restores the full ceiling on its exit. So two containers (two
  `ffmpeg-test.sh` run by hand, or one beside a finish's) together take 28 GB beside a slice of 10, over the machine.
- The first one's exit restores 24 while the second still runs.
- finish.sh's machine-wide lock covers the case of two finishes, but not a hand run. A machine-wide `flock` around the
  yield (one container at a time) is the simplest cure.

**N2.** The root CLAUDE.md line ("every cargo build/test/clippy/nextest goes through `scripts/heavy.sh`") is with the
owner, as the orchestrator says. Until it lands, an agent's own `cargo test` is unbounded beside a bounded finish,
which is K1's case. That is accepted as stated.

## fx-graph-outputs 451a0349

**`vhs_tape`'s luma and chroma are right.**
- The frame pass gains a mode: 1 is the luma with no colour, 2 is the chroma on a mid grey.
- The chroma is kept (`Save(5)`) only when a wire reads a half.
- Mode 0 is the line as before, so the tape's stored frames in t1052 and t329 do not move.
- t4307g checks that the luma is grey and is the line's BT.601 luma within two codes where the line did not clip (with a
  guard that enough was compared), and that the chroma stands near 128 and carries colour.

**D11's reasons are sound.**
- `camera_isp`: a view changes the pipeline (a luma or chroma view turns YUV on upstream), so a stage is not a signal
  the line's run holds. Which stages to offer is the device's design question.
- `datamosh`: it is a stream stage that hands the executors one frame. A vectors output changes the stream contract (a
  second frame, the motion field it already computes).
- Each is its own change.

**D12, form B (decided by the orchestrator), is the form I asked for on c399edd9.**
- The barrier runs only when a wire reads an output (`barrier_for_outputs`). Unwired, the kind stays its tap, with the
  fused pass and no cost in any project.
- The stored-frame cycles leave such a kind as they leave `CHANNEL_ROUTING`.
- Its own test holds the barrier's line output to the tap's byte for byte (one `tap_vignette` text in both) and the mask
  to `1 − strength·ww` at known points.
- A rejected: a stored GPU frame would be the code under test as its own reference. C rejected: a second target in the
  fused pass is a change of the geometry series.
- **For the implementation, one check to add:** the planner's choice between the tap and the barrier is part of the
  plan's key (wired or not). Then a wire added or removed recomposes, and the kept composites of the tap form are not
  served for the barrier form.
