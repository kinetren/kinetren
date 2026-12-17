# Proposal: win-gpu-export-reds

> Found-defects 1190–1195: the nine reds of GPU, export and math in stage 28's Windows job (under wine, on a
> stand with no video adapter; the orchestrator's `finish-s28d.log`). The orchestrator's order of 2026-12-15.
> Tests t3687, t3688, t3689 new; t2086, t2808, t290, t3239, t1980, t2980, t4622b, t4624b and t4181 changed.
> Executor mosh-sharp, 2026-12-15.

## Why

Stage 28's Windows job under wine left nine tests of GPU, export and math red, and they keep the stage open. The
wine stand is not a Windows machine: it has no video adapter ("vulkan drivers/libraries could not be loaded,
dx12 drivers could not be loaded, gl drivers could not be loaded"), its C library is the stand's own, and it has
no `python3`. The nine are six mechanisms:

- **A device that is not there (1190).** t2086, t2808 and the timed half of t290 start `kt-cli`, which exits "no
  video device: no wgpu adapter"; t4624b exports and the testkit refuses it. None of the four said it needs a
  device, while their neighbours skip (`layout_tests::no_device()`; 1045).
- **The stand's libm (1191).** t4181 judges `kt_plugin_api::math` against the former frozen functions in ulps of
  the result. Near a zero of `sin` a last bit of the argument reduction is thousands of ulps of a result that is
  almost zero (wine: 9594 at 25 249 rad, 3.25e-17), and wine's `pow` is its own C's: 350 ulps at the worst, on
  98.95 % of the points.
- **The stand's audio math (1192).** t1980 measures each audio kind against a reference kernel of plain arithmetic.
  The kinds with an oscillator call the platform's libm a sample; under wine that call costs more than glibc's:
  tremolo 2.92 against a bound of 2, auto_pan 2.94 against 2, chorus 11.82 against 11 and 17.31 against 16.
- **The live rig is Linux's (1193).** t3239 runs its `python3` and `sh` stand-ins; under wine "python3: program
  not found".
- **An open handle (1194).** t2980 removes a truncated segment and found its file still on disk: the reader thread
  pushed the reader that failed back among the open ones, and Windows removes no file a handle of the process
  holds. Walked: every removal of a segment's files while its reader may be open.
- **A test's race (1195).** t4622b read the first player's store before its last span was written to it: `laid()`
  returns when the pass counts its frames done, before the folder's write. Under wine the gap is milliseconds.

## What Changes

- **Four tests say they need a video device.** Without one they skip with the child's words; `KT_REQUIRE_GPU=1`
  fails instead (the mechanism `layout_tests::no_device()` uses). t4624b starts with the testkit's `no_gpu`, as
  every test that exports does. The scenarios of t2086, t2808 and t290 say it.
- **t4181 judges by class**: the periodic `sin`, `cos` and `sincos` in ulps of 1.0 (the size of their range); `pow`
  under wine at 700, twice what the stand showed; everything else two ulps, as before. A libm worse than its class
  still fails.
- **t1980 under wine prints every kind's ratio and judges none**; the bound stands on every platform the program
  runs on.
- **t3239 runs its stand-ins on Linux** and reads the rig's two texts everywhere.
- **The disk tier's reader thread lets a segment's reader go before the segment's files are removed** (`video-plan`,
  a new requirement): a reader whose frame failed is dropped, and a segment that goes — removed as a miss, evicted
  for room, dropped by the cache folder's cycle or by Delete — takes its open reader with it.
- **t4622b waits for the store** before it reads the first player's path.
- `kt_time::testing::under_wine()`: one place that knows whether a test runs under wine.

No variable is added to a job: `t3686` names what the CI sets, and it sets nothing new.

## Capabilities

### Modified Capabilities

The scenarios' new clauses are written in the main specs' scenarios themselves, as `win-paths-folders` wrote
1045's; the delta holds the one new requirement.

- `video-plan`: a requirement of its own — a segment that goes takes its open reader with it (t3687, t3688,
  t3689); "Export with no display, four devices" (t2086) says that without a video device the test skips with
  the child's words and `KT_REQUIRE_GPU=1` requires it.
- `export`: the scenario of t2808 says the same.
- `ui-timeline`: "Tempo is measured by the tool, not by eye" (t290) — its timed half skips without a video
  device; `KT_REQUIRE_GPU=1` requires it.
- `audio-fx`: "Every kind costs within its bound" (t1980) — not under wine, whose libm calls are the stand's;
  there every kind is printed and none is judged.
- `ui-reach`: "A dead program and a dead editor are named and end the wait" (t3239) — the stand-ins are the
  live rig's and run on Linux.

## Impact

- kt-engine: `src/render_cache.rs` (`ReadAsk` is an enum; `DiskStore::forget`; `sync`, `drop_segment` and
  `make_room` let the reader go before they remove; a failed reader is dropped), tests t3687, t3688, t3689 in
  its `tests` module; `tests/wand_follow.rs` (t4622b, t4624b); `tests/audio_fx_cost.rs` (t1980);
  `CLAUDE.md` (the rule, one sentence).
- kt-cli: `tests/cli.rs` (`no_video_device`; t2086, t2808, t290), `tests/dist_guard.rs` (t3239).
- kt-plugin-api: `tests/math.rs` (t4181, its classes).
- kt-time: `src/lib.rs` (`testing::under_wine`).
- The specs: `video-plan` (the requirement; design D6), `export`, `ui-timeline`, `audio-fx`, `ui-reach`.
- `docs/found-defects.md` rows 1190–1195 (1188 and 1189 are another branch's).
