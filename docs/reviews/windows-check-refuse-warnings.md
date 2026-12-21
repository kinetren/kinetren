# Review: the PROPOSE of `windows-check-refuse-warnings` — 99c2b2b1a8f5bc9ab749deeff51a14b89cb27d47 (fx-graph's, from orch `2d65d36f`) — 2026-12-21 07:55

Reviewer: spec. Scope: one commit over orch `2d65d36f`, five files, 492 lines — the proposal, the design, the delta of `distribution`, the tasks,
`.openspec.yaml`. The trial merge into orch `14b3a27d` is clean (tree `b26958a0`); on a full export of it `openspec validate --all --strict` 75 of 75
and the four index guards rc 0. A review by reading: no build, no container, no run of the check. The numbers the propose holds are free: t4653–t4655
are no `fn` of the tree, row 1208 stands in no file.

**Verdict: merge-ok 99c2b2b1a8f5bc9ab749deeff51a14b89cb27d47 — as a propose, to merge into orch.** No finding. Five advisories: four of words for the
apply, one the edge of a guard, written so the apply's review can read it against the code.

## What the propose is

`scripts/windows-test.sh --check` passes `RUSTFLAGS=-Dwarnings` where it passes an empty `RUSTFLAGS`; a rustc warning in any crate of the workspace
for `x86_64-pc-windows-gnu` makes the command red. The three builds that link — the run under wine, `--sh`, the CI's `windows-build` — keep the empty
value: each prints the linker's message as a warning in every unit it links (136 and 206 in the two logs the design names), which is found-defects
1208, to be written at the apply. `finish.sh` gets a stage "Windows type-check" after the build and before the workshop tests, with a line `win-check`
of its own in `target/finish-status`. Five guards keep it: `dist-check.py`'s check, t4653 (the script's own value given to the host's rustc), t4654
(the drift cases), t4655 (finish.sh's status block), t3686's table. Two requirements are added to `distribution`; no line of What's new.

## What was checked, each by its place

- **The script is as the design reads it** (`src/scripts/windows-test.sh`): the `--check` container `:61-70` with `-e RUSTFLAGS=` at `:66` and
  `cargo check --target x86_64-pc-windows-gnu --workspace --all-targets "$@"` at `:68`; `--sh` `:71-84` with its empty value at `:76`; the run under
  wine `:85-94` with its at `:88`. Exit 75 is "not run" by the header (`:25-27`). The script re-executes itself through `heavy.sh` (`:28`), so the
  stage needs no gate of its own.
- **The CI is as the class table reads it** (`.github/workflows/ci.yml`): `windows-build` runs on ubuntu and cross-builds the archive with
  `cargo nextest archive` under `-e RUSTFLAGS=` (`:326`); `windows-test` (`:356-399`) and `windows-picture` (`:410-518`) run on windows-latest, need
  `windows-build`, and run the archive — `--archive-file … --workspace-remap /d/kt/src`. No job calls `--check`.
- **The toolchain is one**: `src/packaging/Dockerfile` — `base` (rustc 1.97.1, `:34`) → `windows-cross` (`:51`, mingw, the target) → `windows`
  (`:70`, the same plus wine). The check's container and the CI's archive share rustc and the target; what the check refuses is what the archive
  build would print, less what only a link shows.
- **`finish.sh`'s shape is as D3 reads it**: `stage` `:88`, `stage_log` `:98`, the build `:112`, the containers `:176-199`, the status block `:231-257`
  ending `} > target/finish-status`, the WARNING lines `:264-265`; the block reads `$REBUILD` plainly (`:241`) and the rest with `:-` — hence
  t4655's `REBUILD=0`.
- **The guards' places exist**: `dist-check.py` — `check_windows` `:328`, `uncommented` `:466`, `main` `:993` calling `check_windows` at `:1010`;
  `dist_guard.rs` — `copy_tree` `:103`, `assert_each_is_caught` `:1090`, t3686 `:1856` with its `RUSTFLAGS` row at `:1859` ("empty: the runner and
  the containers have no mold…") — the one sentence for one value the design rewrites.
- **The cited lines held through orch's moves since the propose**: `CLAUDE.md:73-76` (the `--check` lines), `docs/orchestrator.md:47` (the list the
  merge reads), `:188` (an executor's proof in ZCode), `:229` (a new `-e VAR` is guarded), `src/Cargo.toml:155` (`eframe` from `vendor/eframe`).
- **The decision is recorded** where the proposal says: `docs/build-queue.md:462` and row 1253's last cell ("it is taken — the Windows type-check
  takes `-D warnings` after stage 29").
- **The delta**: two `ADDED` requirements, neither title in the main spec of `distribution`; nothing modified. Each scenario carries a TEST line:
  t4653, t4654, t3686, t4655, t800 — the last two exist.
- **The class is walked** in a table of twelve doors, each with what it compiles and what its log says; the linker's fact that keeps the token out
  of the three builds is read from two logs and sets the scope. The callers: a session's `--check` (D1: what a caller's arguments can and cannot
  do), `finish.sh` (D3), an executor's proof (D5, `docs/orchestrator.md:188`).
- **The requirement and the mechanism agree**: `RUSTFLAGS` reaches every rustc cargo starts in the container — the workspace's crates, all targets,
  build scripts and proc-macros; registry crates are compiled under `--cap-lints allow`, which caps even a `-D` given from outside; the build
  script's `cargo:warning=` notes are not lints and stay warnings. No cargo flag undoes a lint level given in the environment, so "the arguments
  narrow and turn nothing off" holds by reading.

## The real runner — the orchestrator's question

**Nothing is compiled there.** The two jobs of the windows-latest runner run the archive that `windows-build` cross-built on Linux; the workflow
says so in its fourth line. The token goes into a Linux container's type-check, of the same rustc (1.97.1) and the same target as that archive
build. So `-D warnings` cannot meet anything "visible only there": rows 858–860 are of the RUN — WARP as the runner's only adapter (858), UCRT's
`pow` (859), the native abort of t4455 (860) — none of them a line a compiler prints, and a type-check sees no run. What the check does not
refuse is what only a link prints: the linker's message, row 1208 — and that is the same on Linux and in the archive build. One sentence of this
belongs in the design, dated after the propose was written (A1).

The apply's order against the cures of 858–860 is free: they touch kt-gpu's tests' doors, `kt-plugin-api/tests/math.rs` and t4455's scene; this
change touches scripts, `dist_guard.rs` and documents. Once the token is in, the cures pass the type-check like everything else — row 859's, which
moves a condition from wine to Windows, first.

## What the apply needs first

1. The orchestrator's "builds allowed" — the tasks' own condition (their header).
2. Room and time for one cold check in the apply's tree: `target/win-check` is about 1 GB and the first check after the token is cold in every tree
   (about two minutes, D3); every heavy command through `heavy.sh`, under the lock.
3. The three reds shown before their lines, by the patch way the tasks name: t4653 on the old script (the empty value lets the warning line
   compile), t4654 with no error to meet, t4655 with no `win-check` line; and the container's red on the planted line (task 1.2), then its green.
4. Task 1.3's reading of `vendor/eframe` before the token is called safe — it is a path dependency, so its lints are not capped, and it turns on a
   warn lint of its own at its root (A4).
5. The numbers held are free today (checked above); row 1208 goes between 1207 and 1209 — 1209–1211 stand after 1207 now.
6. After the merge: the first `finish.sh` is the orchestrator's (task 5.1), and `docs/orchestrator.md:47` must already name `win-check` when it
   runs (task 4.3 is in the apply) — the merge's rule reads the line.

## Advisories

- **A1. One dated sentence on the real runner and the third caller.** The design was written on 12-20, before rows 858–860. In D6 or the class
  table: "The windows-latest jobs compile nothing (the workflow's fourth line; they run the archive of `windows-build`); the check's container and
  the archive's are one toolchain by the Dockerfile; rows 858–860 are of the run. No job of the CI calls `--check`: its callers are a desk,
  `finish.sh` from this change on, and nobody else — the archive build's warnings wait for 1208."
- **A2. The guard's slice has two ends.** `windows-test.sh` has two `exit $?` — `:69` (the end of `--check`) and `:83` (the end of `--sh`). D4's
  slice "to its `exit $?`" must end at the FIRST; a slice run to the second would pass a script whose `--check` compiles without the token while
  `--sh`'s container (`:76`) carries it. **Fix:** "to the first `exit $?` after it", and a fifth drift case of t4654: the token in `--sh`'s
  container alone — red, naming the script and the token.
- **A3. t4653's rustc.** `RUSTC` stands in cargo's documented list of what it sets for build scripts, not for a crate's compile; by that list
  `option_env!("RUSTC")` is `None` in `dist_guard.rs` and the PATH's `rustc` is always taken — the sentence "the toolchain that compiled the test"
  holds through the PATH alone (here the same 1.97.1 as the container's pin). And where no `rustc` is on the PATH the test is to skip with the
  reason printed, not fail: a guard that cannot run says so. **Fix, task 3.3:** say which branch is taken (the apply's first run shows it) and add
  the skip.
- **A4. The vendored crate's own lint.** `vendor/eframe/src/lib.rs:144` is `#![warn(missing_docs)]`. Under `-D warnings`, uncapped for a path
  dependency, a missing doc line in the vendored tree is an error of the check. The Risk and task 1.3 say "read for `--cap-lints allow`";
  **Fix:** name the lint there, so the reading knows what it looks for, and say where a fix would go (`vendor/eframe/KINETREN.md` is its patch's
  record).
- **A5. Words of the tasks.** Task 1.1's comment rule is right and worth its reason in one clause: t3686 reads comments too, so the comment above
  the line must not spell ` -e RUSTFLAGS=`; task 4.2's "after 1207" — the row goes between 1207 and 1209. Neither changes a line of code.

## Not verified — what a run would tell

- The first `--check` with the token on the apply's tree: that it is green there and what `vendor/eframe` prints uncapped (tasks 1.2 and 1.3).
- Which branch of t4653 is taken (A3).
- The stage's seconds and its `win-check ok` in the orchestrator's first `finish.sh` (task 5.1).
- The two counts of the linker's message (136 and 206) are the design's readings of the two logs; they are read again when row 1208 is written.
