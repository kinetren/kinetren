# Design: win-gpu-export-reds

> Found-defects 1190–1195. Base orch `448016a7` with `llvm-gate-1187` (`370263b0`) merged. Executor
> mosh-sharp, 2026-12-15. The evidence: the orchestrator's `finish-s28d.log` (stage 28's Windows job under
> wine) and my runs on the host, which has no card (lavapipe).

## The rule of the step

A test is never weakened without its reason written. Each red got one of three answers:

- **an honest skip** where a device is needed and nothing is measured: the test prints why and returns, and
  `KT_REQUIRE_GPU=1` turns the skip into a failure — the mechanism `layout_tests::no_device()` uses;
- **a bound that measures the machine it runs on** where the number is a cost;
- **a tolerance by class** where the number is a library's rounding.

And where the mechanism was the product's, the product changed.

## D1 — a test that needs a video device says so (1190)

t2086, t2808 and the timed half of t290 start `kt-cli`; without an adapter the program refuses "no video device:
no wgpu adapter" and the test saw a failed child. `no_video_device(stderr)` in `kt-cli/tests/cli.rs` takes the
child's words as the skip's reason (`skipped: <the child's stderr>`) and fails under `KT_REQUIRE_GPU=1`. t290's
first half (what layers changed) runs everywhere; only `--time` composes frames. t4624b exports: it starts with
`kt_gpu::testkit::no_gpu(kt_plugins_builtin::install)`, as every test that exports does (the testkit's own rule).

Why a skip and not a bound: nothing is measured — the program cannot compose a frame without an adapter, and a
stand without one cannot answer the question the test asks.

Walked: the other kt-cli tests that start the program and were green under wine in the same run (t151, t3621,
t3640, t3660, t3722 after 1045, t3810, t3821, t387, t389, t4130, t4355, t4368, t740b): none met the refusal.
1045's walk stands: the commands that compose (`preview`, `firstframe`, `passcost`, `fusecost`) refuse with the
same words, and their tests were green under wine.

## D2 — the math is judged by class (1191)

t4181 compares `kt_plugin_api::math` with the former frozen functions (the `libm` crate). Its unit was the ulp
of the result for every function. For a periodic function that unit is wrong near its zeros: the error of `sin`
is absolute (a rounding of the argument reduction, a fraction of an ulp of 1.0), and at 25 249 rad the result is
1.6e-5 — wine's and the frozen `sin` differ by 3.25e-17, a seventh of an ulp of 1.0 and 9594 ulps of that
result. `sin`, `cos` and `sincos` are judged in ulps of 1.0 now (`ulps_of_one`), the size of their range.

Wine's `pow` is another matter: its own C's, 350 ulps from the frozen `libm` at the worst of a 20 000-point sweep
and on 98.95 % of the points — not a rounding of a last bit but another implementation. Under wine, and only
there, `pow` is given 700: twice what the stand showed, so a worse `pow` still fails. Every other forward keeps
two ulps (the `f32` ones showed 0 under wine). The test asserts its classes (`(2, 2, 700)`) so the rule itself
is tested.

Not measured: a real Windows' UCRT. The bound names wine, not Windows: a UCRT farther than two ulps from the
frozen functions would fail there, and that red would be true.

`kt_time::testing::under_wine()` is the one place that knows: wine's `ntdll` exports `wine_get_version`
(the check kt-app's `window_frame` makes; that copy is another branch's and can use this one when it merges).
The workspace is edition 2024: its `extern` block is `unsafe extern "system"` — `scripts/windows-test.sh --check`
caught the first writing.

## D3 — a cost is judged where the cost is the kernels' (1192)

t1980's unit is a reference kernel of plain arithmetic (`kt_fx::audio::cost`: eight biquads, no libm), measured
in the same run. The kinds with an oscillator — tremolo, autopan, vibrato, chorus, flanger, phaser — call the
platform's `sin` once a sample (`FrozenMath::fsin`). Under wine that call is the stand's own and costs more than
glibc's: the ratio of a kind moves with the call, not with the kernel (tremolo 2.92 against 2, auto_pan 2.94
against 2, chorus 11.82 against 11 and 17.31 against 16).

A bound for wine would be a bound on the stand's libm. So under wine every kind's ratio is printed and none is
judged; the bounds stand on every platform the program runs on. The scenario's WHEN says it.

## D4 — the live rig's stand-ins are Linux's (1193)

t3239 runs a `python3` stand-in and an `sh` one and asks the X display. The live rig is Linux's (the same rule
as t834). Under another system the test reads the rig's two texts (`worker.py`, `kt_live.py`) — the half that is
a guard — prints its reason and returns.

## D5 — an open reader (1194): the walk

Windows removes no file a handle of the process holds. The disk tier's reader thread keeps up to four readers
open by path (`READERS`), and t2980 found the truncated segment's file still on disk after the store removed it.

Two mechanisms:

1. the thread pushed a reader whose frame had failed back among the open ones. It kept the handle and served
   nothing. It is dropped now, before the miss is answered (t3687);
2. a removal never asked the thread. `ReadAsk` is an enum; `ReadAsk::Forget(path, reply)` makes the thread drop
   the reader of that path and answer. `DiskStore::forget` sends it and waits for the answer, holding no lock of
   the index while it waits. The thread takes no lock of the store, so nothing can circle.

| Where a segment's files are removed | A reader may be open | Now |
|---|---|---|
| `get`: the frame did not read back → `drop_segment` | yes, the failed one | dropped by the thread first; then `Forget`, then the files |
| `find`: a frame of another salt → `drop_segment` | yes, read under its salt before | `Forget`, then the files |
| `make_room`: the least recently used segment | yes | `Forget`, then the files |
| the cache folder's cycle, or Delete (`kt-media`'s `drop_for`, `clear`): the folder removes the files itself | yes | `sync` takes the folder's list of the dropped, lets each reader go and removes the files again (t3689) |
| `commit`: a segment left empty, failed, or for want of room | no: a new name, never read | — |
| `open`: a manifest without its video, a video without its manifest, a layout of another format | no: the thread does not exist yet | — |
| `remove_former` | the former builds' folder | — |

The last row of the walk was found by it, not by wine: on Linux the folder's removal succeeds with the reader
open, and the reader simply stayed until four newer ones pushed it out; on Windows the file would have stayed,
counted by nobody (the folder dropped its entry, the store forgot its index). t3689 is red on the code before
for the reader that stayed ("the reader of a segment the folder dropped is still open"), green with the fix.

The wait in `sync` is the reader thread's queue — a decode long — and happens once per drop: `take_dropped`
empties the list. A segment dropped by the folder is finished at the store's next ask; until then the reader
stays, as any of the four would.

Shown red on the code before: t3687 ("the reader that failed is still open"), t3688 (both its halves: "the
segment's reader is still open"), t3689. t2980 passes on Linux with and without the fix: Linux removes an open
file just the same, so its red was Windows's alone.

## D6 — a test waits for what it reads (1195)

t4622b compares the path the first player laid with what the second restored from disk. Under wine `left` (the
first player's store) held `None` for the frames of the last span: `laid()` returns when the pass counts its
frames done (`done == of`), and the count comes before `paths.put` writes them to the folder, so the test read
the store inside that gap — milliseconds under wine, unmet on the host. The test waits until the store holds the
whole path, as it already waited for the second player. The product is right: the path is written before the
player ends.

## D7 — what a job sets

Nothing new. `KT_REQUIRE_GPU=1` was the CI's before this step (row 1184's run sets it), and a test that skips
for want of a device fails under it there — which is what the CI's machine, with a device, should see. `t3686`
names what the workflow sets and needs no line; the workflow file is not touched.

## What the host cannot show

- wine itself: the nine under wine are the orchestrator's run.
- Windows' file semantics: t2980's red is reproduced by the tests' assertions on the reader, not by a file left
  on disk.
- A real Windows' UCRT and its cost ratios (D2, D3).
