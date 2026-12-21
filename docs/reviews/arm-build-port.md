# Review: arm-build-port — the design's revision 3, the instrument and the measurement under qemu; the tip 15de03801395831464076c56075afc83bd1156e9 (fx-graph's branch `arm-build-port`, five commits from orch `ec1929e5`; sent at `7c40d789`) — 2026-12-22, 02:21

Reviewer: spec. Scope: `cd858565` (the design's revision 3), `fc6f6be5` (the instrument made anew: `src/packaging/Dockerfile.aarch64`,
`src/scripts/aarch64-test.sh`) and `7c40d789` (the measurement under qemu, the instrument's doors, row 1214) — the sha of the order
of 00:58 — and the three commits after it, read as the tip moved: `c82a7801` (words: twelve names, fourteen functions), `3afc64b2`
(the watcher behind an EXIT trap; the summary's own column; row 1215) and `15de0380` (the door names 24 GB: the build and the
image). **The verdict is on the tip read, `15de0380`, at 02:19.** Read against the order
(`/tmp/kt-handover/order-fx-graph-d-list.md`, section 2; the word of 02:20), my audit (`docs/reviews/changes-audit.md` §4, list
D) and the code on the merged tree. A review by reading: no build, no test, no GUI, no cargo; what ran were read-only scripts in
`/tmp` — the instrument's own counting lines on copies of the author's logs, and a shell aid for the watcher. Numbers were not
taken. Line numbers are the tip's.

**Verdict: merge-ok `15de03801395831464076c56075afc83bd1156e9` — as a PROPOSE + INSTRUMENT + MEASUREMENT.** The documents stand as
they are. The design's revision 3 carries the five points of the order (section 1). The instrument is built as its model is, by
every line the order names (section 2). Two findings were in it at the sha sent — **F1** the watcher of the floor outlived its
script, **F2** three lines of the summary printed one value under three titles; the author found both by running the instrument's
paths before this review's word and cured them in `3afc64b2`; the shell aid and the counting lines confirm both cures (2.4). One
road of F1 stands at the tip, one line: the watcher exits when the floor is crossed before any container of the image runs, and the
run then begins below the floor with nobody watching — for the next commit of the script, with the door's remainder (A1). The
measurement's numbers are the author's log's, and its one line out of a class is written so, in the table and in row 1214
(section 3). Rows 1214 and 1215 have five cells each and were free (section 4). The trial merge into orch `3b7eee6e` conflicts in
`docs/found-defects.md` alone; resolved by rows: `/tmp/spec-r62-ab2-EUqI4k/fd-resolved-full.txt` (section 5). On a fresh export of
the merged tree: validate 76 of 76, six guards rc 0 (section 6).

## (1) The design's revision 3 — by the order's list

- **The pointers to the archive.** `design.md:16-21`: `determinism-relaxed`, archived 2026-12-17, its folder named
  (`openspec/changes/archive/2026-12-17-determinism-relaxed/`), "its text is history's and is not edited"; its D2's fifth platform —
  "aarch64 once `arm-build` runs" — "is this change's; its measurement lives here (D2), no longer in the archived table". The archive
  is not touched: none of the port's nine files stands under it.
- **The home of the measurement, with its date and tree.** `design.md:43-47` and the table `:49-52`: two rows, each with its date,
  its tree and its instrument — 2026-12-01 on orch `273c2ded` (5 of 373, as the archive has it) and 2026-12-22 00:43 on orch
  `ec1929e5`'s sources (10 of 495). "A row here is current when it was taken by the instrument of this change on the tree it names; a
  tree that moves the audio kernels, the math or the toolchain repeats it." The order's «повторить» is task 1.2's last sentence
  (`tasks.md:20`): the two measurements "are current numbers only for the trees they name".
- **nextest and the GPU doors in D3.** `design.md:90-91`: the ARM job runs the workspace tests "under nextest (R.68 — the speed of
  verification; never `cargo test`)". `:91-96`: found-defects 858 by its lesson — a test skips "only where no adapter stands or where
  the engine refuses the only one"; a software adapter the engine takes (lavapipe) is a device the tests run on; so `KT_REQUIRE_GPU=1`
  — "a missing device is a red, not a skip" — and the adapter's name printed in the job's first lines; which adapter GitHub's ARM
  runner has "is the first run's to say" (task 1.2 writes the name). One sentence of it is off (A4).
- **The Flatpak manifest in 1.4.** `tasks.md:22`: `src/packaging/flatpak/com.kinetren.Kinetren.yml`, "names no architecture today —
  read which arches Flathub builds from it and name aarch64 there if the builder needs it named (the shape's guards t966–t968)";
  `design.md:96-100` and `proposal.md:44-46` say the same. The manifest is on the merged tree; t966–t968 are in
  `dist_guard.rs`.
- **The bracket of 1.2 with its date.** `tasks.md:20`: "The measurements under qemu — 2026-12-01 on orch `273c2ded` and the one of
  task 0.6 — are the design's D2 table".
- Around them: the header `design.md:3-7` (revision 3, its date, its tree); D1 `:25-34` (the release stage is the apply's; before a
  runner exists the instrument measures, "the audio references alone"); D4's class walk `:102-111` (the audio kernels, video, FFmpeg
  dlopen, the crash handler, and from `3afc64b2` a field read on one architecture alone — each with its risk and its guard);
  Rejected `:112`. `tasks.md`: 0.1–0.7 `[x]`, 1.1–1.4 `[ ]`, "each by the orchestrator's word after the owner's word about the
  runner".

## (2) The instrument

### 2.1 The Dockerfile — its own, by the digest

`src/packaging/Dockerfile.aarch64` (40 lines): `ARG UBUNTU_DIGEST=sha256:b000e69a…` (`:15`) — equal to `src/packaging/Dockerfile:29`;
`FROM ubuntu:22.04@${UBUNTU_DIGEST}` (`:16`); `ARG RUST_TOOLCHAIN=1.97.1` (`:17`) — equal to `Dockerfile:34`; the Rust target (`:31`);
nextest 0.9.146 (`:34`) — the version the build container's stages pin (`Dockerfile:64`, `:137`); the cross gcc, the arm64 libc,
`qemu-user` (`:22-25`); `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="qemu-aarch64 -L /usr/aarch64-linux-gnu"` (`:39`). No arm64
FFmpeg (`:20-21`): the cases that decode skip under qemu.

- `src/packaging/Dockerfile` is not among the port's nine files and is the same on its base and on orch (`git diff ec1929e5
  orch-26-11-01 -- src/packaging/Dockerfile` is empty). The four CI caches are keyed by `hashFiles('src/packaging/Dockerfile')` alone
  (`ffmpeg-test-image`, `ffmpeg-test-target`, `windows-cross-image`, `windows-target`); `ci.yml` is not among the nine files. Nothing
  of the four keys moves.
- `dist-check.py`: `INSTRUMENTS` (`:45`) names the pair; "exactly one build container" keeps its rule and leaves the instruments out
  (`:134`); `check_instrument` (`:184-205`) holds four things — the digest equal, `FROM ubuntu:22.04@${UBUNTU_DIGEST}`, the toolchain
  equal, built by `-f packaging/Dockerfile.aarch64` — and a fifth: named by none of `release-build.sh`, the Makefile, `ci.yml`,
  `release.yml`. t834's `FILES` copies both (`dist_guard.rs:42-43`); t835 grew from ten cases to thirteen (`:182-196`): another digest,
  another toolchain, a release path naming it — the last plants a COMMENT line, so the rule reads comments (A5).

### 2.2 The script, against its model `windows-test.sh`

By hand, where the order names a thing:

- **The re-exec through `heavy.sh`.** `aarch64-test.sh:39` — the first line that is not a comment, the model's own sentence
  (`windows-test.sh:28`).
- **`CMAX` / `--memory`.** `:105-106` (`heavy.sh --container-size`); both runs are `heavy.sh --yield "$CMAX" docker run --rm
  --memory="$CMAX" --memory-swap="$CMAX"` (`:111`, `:124`). t3685's list of the docker-run lines holds the script
  (`dist_guard.rs:1857-1866`).
- **`-e CARGO_INCREMENTAL=0`.** `:112` (the check), `:125` (the run).
- **Exit 75 "not run".** heavy.sh's gate waits ten minutes and exits 75 (`heavy.sh:106-114`). The script passes it through in all
  three modes: in `--check` the line's 75 is the script's exit (errexit, `:109-117`); in the measurement `rc=${PIPESTATUS[0]}`
  (`:130`), the counting finds no line and says so (`:182`), the last words are "nextest rc=75" and the exit is 75 (`:184-185`); in
  `--judge` "nextest rc=75" and the exit 75 (`:131-133`).
- **t3686 knows its `-e`.** By the test's own split (on " -e "): the check passes `CARGO_BUILD_JOBS`, `CARGO_INCREMENTAL`,
  `CARGO_TARGET_DIR`, `RUSTFLAGS`, `HOME` (`:112-115`); the run the same five and `NEXTEST_TEST_THREADS`, `KT_PRINT_DIFF`
  (`:125-128`) — seven keys. Six were NAMED; `KT_PRINT_DIFF` is the new row (`dist_guard.rs:1888`). The script is in t3686's list
  (`:1916`). The port adds no line under a cfg predicate (walked by its diff: `git diff ec1929e5 15de0380 -- src | grep '^+.*cfg'`
  is empty).
- **The door for its own target and the floor.** `:43-55` and the watcher `:57-69` — below.

### 2.3 The door — is `NEED_GB` right

**The fact of the order, by the commits.** At `fc6f6be5` the door is `NEED_GB=6` and `FLOOR_GB=60` (that commit's script, `:32-33`):
66 asked, 78 free — passed; the cross build took 21 GB — 57 free, under the floor. The design says so itself (`design.md:54-58`: "the
cross build had taken 21 GB — against the 6 GB its door named — and the disk stood below its floor; the six SIGTERMs of its log are
that stop, not timeouts"). At `7c40d789`: `NEED_GB=21` — 81 asked. At the tip, by the orchestrator's word (`15de0380`): `NEED_GB=24`
(`:45`) — "what a first run takes — the cross build's 21 GB … and the image's 2.77 GB"; 84 asked. The door's message says "the build
with its image" (`:53`); the design's paragraph of the instrument says the same (`design.md:79-81`: "21 GB, 24 with the image
(2.77 GB, built once)").

**What remains of the question — three small things (A1).**

1. **The edge.** `df -BG` rounds the available size UP (`:47`): at 84 shown the run may begin with 83.0 GB, and 83.0 − 23.77 is
   59.2 — under the floor by less than one GB. One more GB in `NEED_GB` makes the fact hold at the edge; the header's own words are
   "an estimate is an estimate" (`:31`). A stopped build leaves what it wrote in `target/aarch64-check`: the floor stays crossed
   until a hand removes the folder, as yours did at 00:53.
2. **One number for two states.** A warm target needs no 24 GB — on 12-22 nextest found the binaries ("Finished … in 0.28s",
   `ab-measure2.log:54`) — yet the door asks 84: the two runs of 00:43 and 00:47 could not have started at 52 GB free without
   `KT_AARCH64_FLOOR_GB=40` (`ab-measure2.log:2`). The model tells the two states apart by the triple's folder
   (`windows-test.sh:32-37`).
3. **`--check` uses the full build's folder and door** (`:114`; 84 GB) for a check's metadata — 644 MB, by the author's check. The
   model keeps its check's metadata in a folder of its own, about 1 GB (`windows-test.sh:20`).

### 2.4 Two findings at the sha sent — cured at the tip; one road stands

**F1 — the watcher of the floor outlived its script.** As it stood at `7c40d789` and `c82a7801`: in `--check` the run stood under
`set -euo pipefail`, so heavy.sh's 75 after its ten-minute wait, or a failed check, ended the script AT the run line — before
`rc=$?` and `kill "$WATCH"`; a SIGTERM or a SIGINT to the script alone ended it in either mode (a background job of a script ignores
SIGINT), and nothing else ended the watcher. Shown by a shell aid (`/tmp/spec-r62-bashcheck2/`: a watcher that logs a line a second,
a main flow ended three ways — a command that fails under errexit, SIGTERM, SIGINT): in the script's form the watcher was alive five
seconds after the script on all three roads (rc 1, 143, 130); with `trap 'kill "$WATCH"' EXIT` it was gone on all three. What an
orphan does: reads `df` every 15 s for ever, and below the floor stops every container of `kinetren-build:aarch64` — a later run's.

- **Cured at `3afc64b2`:** one watcher for the whole script, started once the image exists (`:82`), ended by
  `trap 'kill "$WATCH" 2>/dev/null || true' EXIT` (`:83`); the check branch is the model's again (`:109-117`). The author found it
  by running the instrument's six paths on stand-ins before this review's word (the commit's message; task 0.7, `tasks.md:15`) and
  wrote the cure this review asks for.
- **What stands at the tip — the fourth road.** The watcher's `exit 2` (`:67`) is the subshell's alone — the script is not told. If
  the floor is crossed while no container of the image runs yet — now from the image's build to the end of heavy.sh's wait
  (`heavy.sh:106-119`; the fixtures in between) — nothing is stopped, the watcher is gone, and the run then begins below the floor
  with nobody watching. The fix is one line: the loop does not exit after its stop — it goes on until the trap ends it. A container
  that appears below the floor is stopped in its first fifteen seconds; one that was running ends by its own code.

**F2 — three lines of the summary printed one value under three titles.** As it stood at `7c40d789` and `c82a7801`: `show()` picked
the row by `key` and then formatted `rest` from its first field — the max|Δ| — whatever the title said. So `ab-measure2.log:753-755`
read "largest LU 0.000249568", "largest band 0.00308192 dB", "largest RMS 0.00308192 dBFS": the largest LU is 8.99e-4 (vocoder curved
— the row chosen, by luck), the largest band 4.70e-3 dB and the largest RMS −73.8 dBFS (twin and laps). The chosen ROW was right in
each line; the number under the title was not. The design's row and row 1214 took their numbers from the MOVED lines and are right.

- **Cured at `3afc64b2`:** `show()` takes what it prints by the title's own field, `pick` (`:157-162`, the five calls `:168-173`).
  Verified: the sent sha's counting lines on a copy of that log print the three wrong numbers; the tip's print "largest LU
  0.000898622", "largest band 0.00469883 dB", "largest RMS -73.8 dBFS" — the MOVED lines' own.

## (3) The measurement — what was measured, what was not

- **What ran.** The tests of three packages (`-p kt-engine -p kt-fx -p kt-media`, `:90`), twelve names — t11, t973c, t1981, t2171,
  t2173, t2315, t2680, t2317, t2174, t1019, t1048, t4180 (`:91`; D2's list, `design.md:38-41`) — fourteen functions, t11 being three.
  The port's commits touch none of the three packages, so `fc6f6be5`'s tree carries orch `ec1929e5`'s sources for them; that the
  binaries were built from that tree is the author's word (the cross build of 12-21 12:54: 170 crates, 9 min 04 s, 21 GB; nextest found
  them on 12-22, `ab-measure2.log:54`). Under `KT_PRINT_DIFF=only` (`:95`).
- **495 and 10, by the script's own regex** (the tip's counting lines on a copy of the author's `ab-measure2.log`): 495 audio
  comparisons, 10 with a non-zero max|Δ|, the same ten MOVED lines (`:757-766`), "tests PASS: 14".
- **Not measured: frames.** "frames 0 of 0 moved" (`:756`): no `KT_DIFF frame` line is printed under qemu — the image has no arm64
  FFmpeg and the host's qemu has no device. The design's row says so in its "Frames moved" cell ("the five CPU frame lines of
  2026-12-01 are no longer in these tests' reach without a device or a decoder"), the script's header too (`:8-11`).
- **«All within their classes» is not claimed — and could not be.** The words are the old branch's (`c7a0eeb6`: "5 of 373 audio cases
  moved, all within their classes"); the port holds them nowhere. The classes are determinism-relaxed's, as archived and as in code:
  `CLOSE` max|Δ| ≤ 1.9e-6, RMS ≤ −142 dBFS (the archived `design.md:111`; `testkit.rs:32`); `SIGNAL` ±1.1e-5 LU, ±5.5e-3 dB a band
  above −60 dBFS (`:113`; `testkit.rs:35`). By hand, each moved line against the class its numbers fit: the phasers and the warps are
  within CLOSE (max|Δ| from 4.9e-7 down to 8.9e-8, RMS −147.4 to −155.3 dBFS); pitch shift within SIGNAL (LU 5.87e-7, band 6.49e-6);
  the twin-and-laps vocoder within SIGNAL (LU 1.04e-6, band 4.70e-3 dB — 85 % of it); **the vocoder curved is OUT of SIGNAL by its
  loudness: 8.99e-4 LU against 1.1e-5** — row 1214. The judged run (`--judge`; `fx-notes/ab-judge.log`): 14 run, 13 passed, t2680
  failed — "vocoder curved against its reference: loudness −14.365 LUFS against −14.366 (allowed ±0.000011 LU)". So: 10 of 495 moved,
  nine within their classes, one out — which is what the commit's "13 of 14 tests hold" says.
- **The numbers of D2's row are the MOVED lines'** (`design.md:52` against `ab-measure2.log:758-766`): pitch shift 5.87e-7 LU,
  6.49e-6 dB a band, max|Δ| 1.96e-5 — the row of 2026-12-01 to three digits; the phasers 5.25e-7 with −148 dBFS and 4.92e-7 with
  −147.4; the warp 1.19e-7; twin and laps 3.08e-3, −73.8 dBFS, 1.04e-6 LU, 4.70e-3 dB; curved 2.50e-4, −77.4 dBFS, 8.99e-4 LU,
  6.47e-4 dB; the nested reel 3.17e-8. All as the log has them.
- **The tree column.** "orch `ec1929e5`'s sources of the three packages": right. "On the instrument's commit `fc6f6be5`": the
  instrument that ran had `KT_AARCH64_FLOOR_GB` ("the floor of this run is 40 GB", `ab-measure2.log:2`), which `fc6f6be5` does not
  hold — the run was made from the working tree between `fc6f6be5` and `7c40d789` (A6).

## (4) Rows 1214 and 1215

- **1214 — the judged run's one failure.** On aarch64 — the tests cross-built and run under `qemu-aarch64` — Pitch's vocoder stands
  out of its class against the stored reference in one of t2680's forms, "vocoder curved": loudness −14.365 LUFS against −14.366,
  8.99e-4 LU where SIGNAL allows 1.1e-5; the other thirteen tests hold. Where: `src/libs/kt-engine/tests/per_sample_costs.rs` (the
  form at `:184`, its list at `:265`; t2680 at `:278`) and `src/libs/kt-engine/src/testkit.rs:35`. State: OPEN — task 1.2's (the ARM
  job); by D2's rule a failure on a new platform is that platform's measurement and the class is set at twice it; read first whether
  rustfft's own path on aarch64 or a kernel of ours moves it; never a second reference. Verdict: nothing of x86 — its classes stand.
  Found and written 2026-12-22 (in `7c40d789`).
- **1215 — the instrument's own first find** (in `3afc64b2`). On aarch64 the field `WarpSinc.avx` is never read: it is set on every
  target (`avx_fma()`, false off x86-64) and read only under `#[cfg(target_arch = "x86_64")]` — the cross check of the three packages
  prints `warning: field `avx` is never read` (`dead_code`; their only warning); on x86-64 the field is read, so no check of this
  machine sees it. Where: `src/libs/kt-fx/src/audio/sinc.rs:19` (the field), `:32` (its initializer), `:80-81` (the read, under the
  cfg) — all three as the merged tree has them. State: OPEN — the apply's (task 1.2): a check of the ARM job that refuses warnings is
  red on this line; the cure is two attributes — the field and its initializer under the same cfg as the read — with kt-fx's check
  run for both targets. Verdict: seen by the instrument for the first time; D4 carries the class (`design.md:110`). A class the
  design's walk had not walked, found by the instrument and written as its row — as it should be. One time in it is wrong (A9).
- **Five cells each** — `#`, Item, Where, State, Verdict, the shape of the Internal table's header (`docs/found-defects.md:144`);
  1212 and 1213 have five too (1211 has six).
- **Free.** `git log --all -S'| 1214 |'` finds one commit, `7c40d789` (00:50); `-S'| 1215 |'` one, `3afc64b2` (01:18); orch's highest
  row is 1213 since `712b57c1`.
- 1214's "thirteen tests" are functions (the judged run: 14 run, 13 passed); `c82a7801` says in the script's header (`:14-16`) and in
  D2's table (`design.md:52`) why fourteen differ from the twelve names.

## (5) The trial merge into orch `3b7eee6e`

`git merge-tree --write-tree orch-26-11-01 7c40d789`: one conflict, `docs/found-defects.md` (tree `e7b0b443`). `c82a7801`: the
same one (tree `a1ff1d4c`). `3afc64b2`: the same one (tree `a411462b`). The tip `15de0380`: the same one (tree `689b932f`).
`dist_guard.rs` and `dist-check.py` merge by themselves in each — on the merged tree each is the port's plus orch's own additions
since the base.

Resolved by rows: orch's file whole (577 lines) and rows 1214, 1215 after 1213, in the port's order — the port adds two rows after
its 1211, orch added 1212 and 1213 after its own; the port changes no other line and removes none. The file:
`/tmp/spec-r62-ab2-EUqI4k/fd-resolved-full.txt` — 579 lines; `diff` against orch's: `577a578,579`; both rows byte-equal to the
tip's. The folder also holds `orch.md`, `port.md` (the tip's), `base.md`, `resolve2.py` and the guards' logs. (The first resolution,
of row 1214 alone at `c82a7801`, stands in `/tmp/spec-r62-ab-9mYesp/` beside `resolve.py`, which inserts one row at a time and
would have put a second above the first — `resolve2.py` is the one to use from two rows on.)

## (6) On the merged tree

Fresh exports (`git archive <tree> | tar -x`), each with the resolved file in place of the conflicted one:

- the sent sha `7c40d789`, tree `e7b0b443` (`/tmp/spec-r62-abx-fnu6T1`), and `c82a7801`, tree `a1ff1d4c` (`/tmp/spec-r62-aby-8X78Ih`),
  read before 01:30: validate 76 of 76, six guards rc 0;
- `3afc64b2`, tree `a411462b` (`/tmp/spec-r62-ab2x-bkMZHM`), and the tip `15de0380`, tree `689b932f` (`/tmp/spec-r62-ab2y-6L5kzj`):
  on both `openspec validate --all --strict` 76 of 76 (54 active and 22 specs); six guards rc 0 — `features-index` (264 notes, 0
  errors), `live-coverage`, `specs-user-path`, `ktprompts-index`, `capture-guard` (27 allowed) and `dist-check` (from the export's
  root, by the export's own script); `bash -n` on the instrument's script.

**Orch's tip `b8fd9935`, after the body above was written** (02:21: the owner's messages of 2026-12-22 — `docs/build-queue.md`,
`docs/ktprompts/kkt-26.12.22.txt` and its index, `docs/user-feedback.md`; none of the port's files, and `docs/found-defects.md` the
same blob as at `3b7eee6e`). The trial merge of the tip into it: the same one conflict (tree `cbe60c51`); the resolved file stands
as it is. On a fresh export of that tree with it (`/tmp/spec-r62-ab2z-rBettF`): validate 76 of 76, six guards rc 0.

## (7) The three commits after the sha sent — re-checks, by the order's «если он двинется»

- **`c82a7801`** (00:56, +4/−3): the script's header says "the twelve tests of design D2 (fourteen functions: t11 has three)" and
  "--judge: the same fourteen" (`:14-16`); one cell of D2's table (`design.md:52`). Words.
- **`3afc64b2`** (01:18, +26/−17): F1's cure, F2's cure, row 1215, D4's fifth row (`design.md:110`), task 0.7 (`tasks.md:15`), the
  instrument's paragraph in D2 (`:83-87`), and in task 1.2 the cure of 1215 (`tasks.md:20`). Its message says what was not re-run:
  the measurement and `--judge` ran on the previous revision of the script, "which differs in theirs by the two lines that started
  and killed the watcher in their branch" — as the diff shows.
- **`15de0380`** (02:16, +13/−10): `NEED_GB=24`, the header's and the door's words, one sentence of the design (`:79-81`). The
  orchestrator's word: "the size by fact, the image with the build" — taken.
- The author's validate and guards on these commits I read, not ran (75 of 75 on the branch's own tree — one active change fewer
  than orch's; eight guards in the author's words, six of them run here on the merged tree).

## Advisories — letters for the apply (tasks 1.1–1.4, after the owner's word about the runner) and for the next commit

- **A1 (the door, 2.3).** One more GB for the rounding (25); a warm target's need apart from a cold one's, by the triple's folder as
  the model tells a tree. `--check` into a folder of its own behind a small door, as `target/win-check` is.
- **A2 (the log).** `LOG="$PWD/target/aarch64-check.log"` (`:108`) is one name for both modes: the measurement's log is overwritten by
  the next `--judge` — the evidence of 00:43 stands in the author's notes alone (`fx-notes/ab-measure2.log`; the path the script
  printed at its last line, `:768`, holds the judge run of 00:47 now). A name by mode, or the time in the name.
- **A3 (t3685's first list).** `aarch64-test.sh` is in the list of the docker-run lines (`dist_guard.rs:1857`) and in t3686's
  (`:1916`), not in t3685's first — the scripts that must run themselves through `heavy.sh` before their first command (`:1832`). The
  script holds the rule; the guard does not hold the script. One word in the list.
- **A4 (D3's sentence).** "A test skips only where no adapter stands or where the engine refuses the only one" (`design.md:92`):
  under `KT_REQUIRE_GPU=1`, named two lines later, both are reds — the sentence is 858's lesson as it stood before the flag. One
  clause: "— and there, under `KT_REQUIRE_GPU=1`, both are reds".
- **A5 (dist-check's fifth rule reads comments).** `name in t` (`dist-check.py:204`) is true of a comment; t835's case plants one
  (`dist_guard.rs:194`). A false red is possible, a false green is not — which is the side the rule wants. A word in its comment.
- **A6 (the tree column).** "On the instrument's commit `fc6f6be5`" (`design.md:52`, `tasks.md:14`, row 1214): the sources, right;
  the instrument that ran is `7c40d789`'s. "The instrument as committed in `7c40d789`, run from the working tree before its commit"
  is the true sentence.
- **A7 (the class is qemu's).** `qemu-aarch64 -L /usr/aarch64-linux-gnu` (`Dockerfile.aarch64:39`) names no CPU: the emulated
  arithmetic is qemu's model of one. A class set from a qemu measurement (task 1.2's) is confirmed on the native runner before it
  replaces x86's — the design says qemu "is the measurement before an ARM runner exists, not the verdict" (`design.md:32-34`,
  `:115-116`); one sentence in task 1.2.
- **A8 (frames).** An arm64 FFmpeg in the image would bring the decode cases back under qemu; the frame comparisons on a device wait
  for the runner. Not a request — the row says what is not measured and why.
- **A9 (row 1215's time).** "2026-12-22 01:37" in the row and in the message of `3afc64b2`: the commit is of 01:18, and the check's
  log (`fx-notes/ab-check.log`: "Finished `dev` profile … in 1m 35s") was written between 01:13 and 01:15. "01:14".
- **Words.** (a) `Dockerfile.aarch64:33`, "the same nextest as the build container's stages and the host's finish.sh": `finish.sh:137`
  pins none (`command -v cargo-nextest`). (b) The delta, `specs/distribution/spec.md:5` — "the Flatpak SHALL list aarch64" — against
  D3 and task 1.4, "names aarch64 there if the builder needs it named": one of the two. (c) `KT_AARCH64_TARGET_NEW` keeps the model's
  name and not its meaning — there "a new target in a tree that has none" (`windows-test.sh:18-19`), here "run below the disk's door"
  (`:52`); a name of its own says what it does. (d) The four lines of `ci.yml` the design cites (208, 234, 289, 316) are the `key:`
  lines on the port's base; orch has added one line above them since (`ci.yml:209, 235, 290, 317` on the merged tree) — the keys by
  name keep it true.
- **For the next orders.** The vdr order (`/tmp/kt-handover/order-fx-graph-vdr-design.md:18`) says the apply's rows start from 1214,
  and the follow-up's brief is to add a row of its own: 1214 and 1215 are the port's now — from 1216.

## Not verified

No build and no run here. Not run again: the author's `cargo check` of the three packages for aarch64 (rc 0, one warning,
`fx-notes/ab-check.log`), the distribution guard on the port's tree (t3685, t3686, t834, t835 — 4 of 4), the instrument's six paths
on stand-ins, the cross build and the two runs under qemu. **t3685, t3686 and t835 on the MERGED tree** — the author's 4 of 4 were on
the port's, where orch's later lines of `dist_guard.rs` are absent. The instrument's next measurement with the tip's script: its
summary against the MOVED lines on a real run (verified here on a copy of the old log alone). The EXIT trap on the real script (shown
by the aid and by the author's stand-ins; not by a container run). A native ARM runner: the classes of D2 set from a qemu measurement,
the frames, the adapter's name. qemu's CPU model. The cross build's 21 GB on a tree that moved under it.
