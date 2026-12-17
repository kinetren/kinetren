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

The review's F2 on the first writing: the skip believed the child's words, and `kt-cli` wraps every error of making
the context and the engine in them (`src/apps/kt-cli/src/main.rs:884`, `:1134`, `:1236`, `:1256`) — a child that
has the device and failed for another reason took the test for a skip. `no_video_device` skips only when the child
refused and `kt_gpu::testkit::no_gpu(kt_plugins_builtin::install)` says, in the test's own process, that no engine
can be made; on a machine with the device the test fails with the child's words. t4900 says the three cases — the
words alone where an engine can be made fail; without the device they skip; under `KT_REQUIRE_GPU=1` without the
device they fail — and is red on the code before ("the words alone took the test for a skip on a machine that has
the device").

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

The review's A5 on the first writing: in ulps of 1.0 alone a periodic function lost the result's measure away from
the zeros — four ulps of a result near 0.5 would pass as two. The tally of `sin`, `cos` and `sincos` is the lesser
of the result's ulps and the ulps of 1.0 (`periodic` in `math.rs`): near a zero the second is small, away from them
the first. And the test is named for its classes, not for two ulps: `pow` of the wine stand's CRT is judged at 700.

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
2. a removal never asked the thread. `ReadAsk` is an enum; `ReadAsk::Forget { video, manifest, reply }` makes
   the thread drop the reader of that video, remove the two files when `manifest` is given, and answer `reply`
   when there is one. The thread takes no lock of the store, so nothing can circle. Two forms of the ask:
   - **the form that waits** — `DiskStore::forget`: the thread drops the reader and answers, and the caller
     removes the files itself right after. It belongs to those about to remove: `drop_segment`, `make_room`.
   - **the form that hands over** — `DiskStore::hand_over`: the thread drops the reader and removes the files
     itself, at its turn; the caller has gone on. It belongs to a lookup, which forgets the index and asks
     nothing more (`sync`).

   The first writing of the fix had the waiting form in `sync` too, and the review's F1 found whose thread
   `sync` runs on. After Delete, `cache clear` or a cycle the displayed frame's first lookup waited for the
   reader thread once per dropped segment — a queue a decode long — and removed two files there, against
   `may_hold`'s "the displayed frame asks nothing. No file is touched" and the checklist's item 12. t4901 is
   red on that code: a reader whose `Drop` stands on a latch held the answer for the test's whole deadline.

| Where a segment's files are removed | A reader may be open | Now |
|---|---|---|
| `get`: the frame did not read back → `drop_segment` | yes, the failed one | dropped by the thread first; then the waiting `Forget`, then the files |
| `find`: a frame of another salt → `drop_segment` | yes, read under its salt before | the waiting `Forget`, then the files |
| `make_room`: the least recently used segment | yes | the waiting `Forget`, then the files |
| the cache folder's cycle, or Delete (`kt-media`'s `drop_for`, `clear`): the folder removes the files itself | yes | `sync` takes the folder's list of the dropped, forgets the index and hands each segment over with its two paths; the thread lets the reader go and removes the files at its turn (t3689, t4901) |
| `commit`: a segment left empty, failed, or for want of room | no: a new name, never read | — |
| `open`: a manifest without its video, a video without its manifest, a layout of another format | no: the thread does not exist yet | — |
| `remove_former` | the former builds' folder | — |

**Who asks, and from which thread.** Every lookup hands over and waits for nothing; the waiting form stands
only where its caller removes the files itself.

| The way in | The thread | What it meets |
|---|---|---|
| `PreviewParts::restore_in_time` → `RenderCache::may_hold` → `DiskStore::indexed` → `sync` (`player.rs`, the frame's plan) | the displayed frame's thread | the hand-over only: no wait, no file |
| `Player::final_video_runs`, `disk_video_runs` → `disk_moments` → `RenderCache::holds` → `DiskStore::holds` → `sync` | the interface's thread (`app.rs`, the bars) | the hand-over only |
| `PreviewParts::restore` → `contains` → `sync`, then `find`; and `get` → `sync`, then `drop_segment` on a failed read | the reads' lane `render-cache-restore` (`read_within`) and the render-ahead producer (`render_ahead.rs`, `restore_from_disk`) | the hand-over in `sync`; where a frame of another salt or a failed read makes a segment go, the waiting form — on a lane that waits for its own read anyway |
| `Player::kept_picture_reader` → `kept_picture` → `store(…).get(…)` (`player.rs:2249`) | the poster's thread (`welcome.rs:297`, the job's `kept`, asked at its `:409`) | the hand-over in `sync` only for a segment the folder dropped — a miss, nothing to wait for; the waiting form where `get`'s own read fails (`drop_segment`) |
| `knows` → `RenderCache::holds`; the scan's, `offered`'s, the prerender's and the outcome's `contains`; `begin` → `room_for` and `commit` → `make_room` | the render-cache thread | the hand-over in `sync`; the waiting form before its own removals |
| `RenderCache::store` → `DiskStore::open` with a cap smaller than the store holds | whoever opens the store: the render-cache thread, the reads' lane, the render-ahead producer | `make_room`'s waiting form with nothing to wait for: no reader thread exists yet |

The last row of the walk was found by it, not by wine: on Linux the folder's removal succeeds with the reader
open, and the reader simply stayed until four newer ones pushed it out; on Windows the file would have stayed,
counted by nobody (the folder dropped its entry, the store forgot its index). t3689 is red on the code before
for the reader that stayed ("the reader of a segment the folder dropped is still open"), green with the fix.

A segment the folder dropped is handed over at the store's next ask and finished at the reader thread's next
turn: until then its reader stays among the four, and on Windows its files stay too. No asking thread is held
by it (t4901). Two windows stay on Windows, and the fix of found-defects 1197 closes both: before the store's
next ask the reader is open and the entry is in nobody's index; and after the hand-over, before the reader
thread's turn, the two files lie on the disk and in nobody's account — the index let their bytes go with the
segment (`render_cache.rs:187`), and the folder counted the entry dropped before its removal was refused
(`cache_folder.rs:871-879`, `:896-920`). t3689 takes the thread's turn — an ask of the waiting form, answered
after the hand-over — before it looks.

Shown red on the code before: t3687 ("the reader that failed is still open"), t3688 (both its halves: "the
segment's reader is still open"), t3689; and t4901 on the first writing of the fix ("the lookup waited for the
reader thread"). t2980 passes on Linux with and without the fix: Linux removes an open file just the same, so
its red was Windows's alone.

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

- wine itself: the nine under wine are the orchestrator's run — green on `9eb6c3a2` (12 of 12) and, with the review's
  fixes, on `6071a6ad` (16 of 16, `--success-output immediate`; the skip words as printed are in rows 1190–1195 and
  in tasks 3.1). What wine does not show either: a file left on disk. The reader's going is what the tests assert.
- Windows' file semantics: t2980's red is reproduced by the tests' assertions on the reader, not by a file left
  on disk.
- A real Windows' UCRT and its cost ratios (D2, D3) — found-defects 1196.
