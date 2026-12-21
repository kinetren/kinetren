# Design: windows-check-refuse-warnings

> fx-graph, 2026-12-20. Written by reading: no cargo, no container ran for it (the finish run of stage 29 held the
> machine). Every number below is read from a log that exists; the logs are named where they are.

## Context

- **The script.** `src/scripts/windows-test.sh` (94 lines) starts three containers, each with `-e RUSTFLAGS=`:
  the type-check (`:61-70` — `cargo check --target x86_64-pc-windows-gnu --workspace --all-targets "$@"`, into
  `target/win-check`, about 1 GB), `--sh` (`:71-84`) and the run under wine (`:85-94`, into `target/win-container`,
  49 GB). An empty `RUSTFLAGS` beats `src/.cargo/config.toml`'s mold link argument (R.68): a development
  accelerator must not become a condition for building.
- **What the type-check saw and sees.** 18 warnings of kt-app on 2026-12-20 (row 1253: the product build's 11 and
  the test build's 7); 0 after `a7e3e48f` — features-slow's `fs-w24-d1.log`: cargo's "Finished … in 3.77s" and
  the four `warning: kt-app@0.1.0: i18n …` lines, which are the build script's own `cargo:warning=` notes, not
  lints.
- **finish.sh.** Stages are timed by `stage` (the output as is) or `stage_log` (a file, four lines of tail); the
  CI's container jobs run at the end in a loop (found-defects 850 d); `target/finish-status` holds one line per job
  — workspace, live, rebuild, ffmpeg9, windows — which the master merge reads (docs/orchestrator.md). Stage 28's
  third run (`/tmp/kt-handover/finish-s28-final3.log`): build 36 s, workshop 652 s, live 1461 s, FFmpeg 9 256 s,
  Windows under wine 421 s (18.80 s of compile on a warm target, 279 s of tests); 2829 s in all.
- **The CI.** `windows-build` cross-builds the test archive in the `windows-cross` stage (10m 29s cold, run
  135374988666); `windows-test` and `windows-picture` run the archive and compile nothing.
- **The guards' ways.** `dist-check.py` reads files by line patterns, comments dropped (`uncommented`), and each
  of its errors is shown on a temporary copy (`dist_guard.rs`: `copy_tree`, `edit`, `assert_each_is_caught`);
  t3686 names every variable a container or the workflow sets; t800 keeps each stage header inside the wrapper; a
  repository guard that calls a tool skips on Windows with the reason printed.
- **A fact that decides the scope.** The full builds for Windows print a rustc warning in every unit they link:
  `linker stderr: corrupt .drectve at end of def file`, `#[warn(linker_messages)]` on by default — the linker's
  words (mingw's ld of the `windows-cross` stage), carried by rustc as a lint. The wine job of stage 28's third
  run, at 3e5c8f48: 136 units print "generated 1 warning" (six notes of the lint; the other lints in the log are
  kt-app's 7). The CI's `windows-build` of run 135374988666, master 0a17e0fc: 206 units (two notes). The release
  build's two exes did not (`release-s28.log`: none). The type-check links nothing and never sees it. With
  `-D warnings` each of those units fails; with it the wine run, `--sh` and the CI's job would be red at once.

## Goals / Non-Goals

**Goals:**

- A rustc warning in any crate of the workspace, for the Windows target, makes `--check` red, names itself, and
  cannot return unnoticed: a session meets it at its desk, the stage meets it at the finish run, under one line.
- What an executor proves is what the stage proves: one command, one flag, one target folder.

**Non-Goals:**

- The three full builds for Windows and the release builds: row 1208 — the linker's list first.
- clippy, on either target: its lints are its own. The Linux doors: another change, when their lists are read.

## Decisions

### D1. The token is the value of the variable the script already sets

`--check`'s container passes `-e RUSTFLAGS=-Dwarnings` where it passed `-e RUSTFLAGS=`. Cargo hands `RUSTFLAGS` to
every rustc it starts — the workspace's libraries, binaries, tests, examples and benches (`--all-targets`), and
its build scripts — and no `-e` is added: t3686 still names `RUSTFLAGS`. A non-empty value beats the mold setting
exactly as an empty one does. Crates that are not members of the workspace are compiled with `--cap-lints allow`
unless cargo counts a path dependency as local: `vendor/eframe` is one (`src/Cargo.toml:155`); the apply reads
it in a `-v` run (task 1.3) and writes the sentence as the output says — either way a warning of the vendored
tree is ours to fix, as its one patch is.

What it means for a caller: the arguments after `--check` (`-p kt-app`, a target) narrow what is checked and turn
nothing off — cargo has no flag that undoes a lint level given in `RUSTFLAGS`, and the script gives no key. On a
warning the command exits with cargo's code (101), each warning an `error:` with its file and line, and the build
stops at the first crate that has one: the next crate's are seen after it is fixed. The build script's i18n notes
stay `warning:` lines in a green run.

Rejected: `[target.x86_64-pc-windows-gnu] rustflags` in `.cargo/config.toml` (the script's variable beats every
config entry and must stay); a cargo flag (cargo has none for a lint level); a key to allow warnings, named by an
environment variable or by `--strict` (an opt-out is the old list under a new name, and an opt-in is what nobody
counts); `#![deny(warnings)]` in each crate (every build on every target — the Linux half, decided by nobody; and
R.49 reads the first line of an attribute).

### D2. One door: the type-check

The wine run's container (`:88`), `--sh`'s (`:76`) and the CI's `windows-build` (`ci.yml:326`) stay as they are.
By the class rule they belong to the same change; by the log they cannot take the token: 136 and 206 units print
the linker's message, and each would fail. The type-check refuses every lint a source line raises — rustc's lints
run in the analysis, which `cargo check` runs as a build does. The wine job of 3e5c8f48 printed the test build's
7 — the check's seven of that day — and one other kind, the linker's; and it did not compile the product: the
archive builds `kinetren` as a test target alone (`kt-app (bin "kinetren" test)`, and no `bin "kinetren"`, in
both logs), so the product's 11 of that day stood in the check and in the release build only. What stands
unrefused in a Windows build is row 1208's, with the two ways open in it: the cause cured in the image or the
import library (then the token goes into the three lines), or `-A linker_messages` by name with its reason — not
recommended: rustc made that lint warn by default to carry a linker's real warnings, and an allow hides them in
every Windows build.

Rejected: the token in the four doors at once — red at once in three (the Context's fact, found by reading the
logs of the wine job and the CI's job); the token with `-A linker_messages` in the four doors (the same allow).

### D3. finish.sh: a stage after the build, a line of its own

The stage "Windows type-check" runs `./scripts/windows-test.sh --check` right after `build of what the user runs`
(and the release tarball when it is asked), before the workshop tests. Why there: a red of the compile is read at
the sixth minute instead of after the half hour of tests and live scenarios (stage 28's third run: 1461 s and
652 s stood before the containers); and it is the second of the two builds. Why a stage and not the flag in the
wine job: the wine job cannot take the flag (D2); and it is the only door of the stage that compiles the PRODUCT
for Windows — the archive builds `kinetren` as a test target alone (D2), so the product's warnings for Windows
are seen by the type-check and by nobody else before a release; and R.55 — a red is named by its own name. Its
disk is about 1 GB of metadata against the wine target's 49 GB; its ask at the container's gate is the same
bound, so where the wine job is "not run" for want of room, it is too, and its line says so.
`stage`, not `stage_log`: the output goes to the person as is, and each refused warning is read whole.

```bash
if [ -z "${NO_CONTAINER_TESTS:-}" ] && command -v docker > /dev/null; then
    rc=0
    stage "Windows type-check" ./scripts/windows-test.sh --check || rc=$?
    case "$rc" in
        0) echo "Windows type-check: ok" ;;
        75) echo "Windows type-check: NOT RUN — no room beside the other sessions' work (see heavy.sh's line above)" >&2
            WIN_CHECK_NOT_RUN=1 ;;
        *) echo "WINDOWS TYPE-CHECK: FAILED (exit $rc; the errors are above — a rustc warning for the Windows target is refused as an error)" >&2
            WIN_CHECK_FAILED=1 ;;
    esac
else
    WIN_CHECK_WHY="no docker" ; [ -z "${NO_CONTAINER_TESTS:-}" ] || WIN_CHECK_WHY="asked off (NO_CONTAINER_TESTS)"
fi
```

In the block that writes `target/finish-status`, after `rebuild` and before the two container jobs (the order the
stages run in): `win-check\tred` with `WIN_CHECK_FAILED`, `win-check\tnot-run\tno room beside the other sessions'
work` with `WIN_CHECK_NOT_RUN`, `win-check\tnot-run\t<why>` with `WIN_CHECK_WHY`, else `win-check\tok`. Two
WARNING lines at the end: one for the red, one for "not run". The stage's header is printed by the wrapper only
(t800), and its seconds stand in the cost table under their own name.

Price: cold, about two minutes — the whole graph's metadata for the Windows target: 2m 02s on de876a45 in a fresh
folder (win-paths-folders, task 4.1). Warm, 4–24 s of cargo: 3.77 s with nothing to recheck (`fs-w24-d1.log`),
13.64 s after lost-device-words (`ldw-wincheck.log`), 23.97 s after a change in kt-app (`fs-w24-c6.log`); my
whole run was 16 s wall (10:21:32 to 10:21:48). Once more cold in every tree when the token lands: cargo keeps
each unit's rustflags in its fingerprint (read in orch's `target/win-check`: `"rustflags": []`). Disk: about 1 GB
in a tree that has not the folder; orch's tree has it.

What becomes red: the line `win-check red` when the check exits with any code but 0 and 75 — on a rustc warning
in any crate of the workspace for `x86_64-pc-windows-gnu`, and on a container that did not start; the line names
the exit code and points above, and does not say the cause (R.55). The master merge reads a red and waits.
`win-check not-run` is read like the other jobs': its reason is named to the owner (docs/orchestrator.md). The
wine job does not depend on the stage: each speaks for itself, as live and the workshop tests do.

Rejected: the stage with the other containers at the end (a red read 35 minutes later); the wine job held while
the type-check is red (a coupling nobody needs: the wine job runs its own compile and says its own word);
`stage_log` (four lines of tail would cut the errors).

### D4. The guards

- **`dist-check.py`**, `check_windows_warnings`: the `--check` container's own lines — from `if [ "${1:-}" =
  "--check" ]; then` to its `exit $?`, comments dropped — carry `-e RUSTFLAGS=-Dwarnings`; otherwise one error:
  `src/scripts/windows-test.sh: the type-check compiles without refusing rustc warnings (-e RUSTFLAGS=-Dwarnings)`.
  `src/scripts/windows-test.sh` is in the guard's copied files already (`FILES`).
- **t4653** (`src/apps/kt-cli/tests/dist_guard.rs`): the refusal itself, with no Windows, no container, no cargo.
  The value is read from the script's `--check` container, split as cargo splits it, and given to the host's
  rustc (`option_env!("RUSTC")`, else `rustc` of the PATH: the toolchain that compiled the test) on two files of
  one line each, `--emit=metadata`: `pub fn probe() { let unused = 1; }` — rustc fails and says "unused
  variable"; `pub fn probe() {}` — rustc succeeds. Red on the old script: an empty value lets the warning line
  compile. Skips on Windows with the reason printed, as the guards that call python3 and bash do. Two starts of
  rustc on a file with no dependencies: under a second.
- **t4654**: dist-check's drift, on temporary copies — an unchanged copy passes; the token out of the `--check`
  line; an empty `RUSTFLAGS=` in its place; the token in a comment only.
- **t4655**: finish.sh. The text names the stage (`stage "Windows type-check" ./scripts/windows-test.sh --check`)
  before the workshop tests. The block that writes `target/finish-status`, cut from the committed script by its
  first line and its last (`{` after the comment "THE STATUS OF EVERY JOB" to `} > target/finish-status`), is run
  by bash in a temporary folder with `REBUILD=0` and one flag at a time: `WIN_CHECK_FAILED=1` writes `red`,
  `WIN_CHECK_NOT_RUN=1` writes not-run with the room, `WIN_CHECK_WHY=no docker` writes it, nothing writes `ok`.
  Red on the old script: no `win-check` line.
- **t3686**: no new variable. The reason of `RUSTFLAGS` in its table is rewritten for two values: empty in the
  workflow's jobs and in the wine run's containers — no mold there; `-Dwarnings` in the type-check's container
  (this change). The test names variables, and this one was named; its reason was one sentence for one value.

### D5. The words

- Row 1253's last cell: the class closed for the type-check — this change, its sha; the three full builds and
  the release builds point to 1208.
- Row 1208 (new; fx-graph's block): the linker's warning in every linked unit of the Windows builds — what was
  seen and where (the two logs, their counts), why it matters (a real warning of the linker cannot be seen among
  them; it keeps the token out of the three builds), where to look (the `windows-cross` stage's
  `binutils-mingw-w64-x86-64` and `gcc-mingw-w64-x86-64` of Ubuntu 22.04; the test profile's links — the two
  exes of the release build print none), the two ways, open.
- `CLAUDE.md`, the `--check` lines (`:73-76`): it type-checks AND refuses any rustc warning; a red names each as
  an error; finish.sh runs it as a stage with the line `win-check`.
- `docs/orchestrator.md`: the list of the lines the merge reads (`:47`) gets `win-check`; "In ZCode" (`:188`) —
  an executor's proof is green with 0 warnings, which the check itself refuses; the `-e VAR` sentence (`:229`)
  says that the type-check's `RUSTFLAGS` is `-Dwarnings` and the wine run's is empty, both in t3686.
- What's new: no line. Nothing changes for a person — the program is not touched — and the rule says internal
  work a person cannot notice gets none.

### D6. What turns red at once, and what does not

Nothing turns red in the type-check: it says 0 warnings on orch after `a7e3e48f`. The stage `win-check` says `ok`
on its first run if the tree is orch's. The wine job and the CI are not touched and say what they said. clippy is
not rustc: `cargo clippy` reports rustc's lints and its own, and this change gives it no flag; its lists stand —
in the CI's Linux job, where the requirement says they are "reported, not fatal, until the existing ones are
fixed", and in a session's clippy. The 8 of row 1253 that the Linux clippy also said were rustc's lints, and (d)
took them out on both targets. Said as a reading: the apply's `--check` on its tree is the first run.

**Not a revision.** `openspec/specs/distribution/design.md` rejects "`clippy -D warnings` in CI — about 25
existing warnings; making them fatal is a separate clean-up". That is clippy's lints in the Linux job; this change
gives clippy no flag. It refuses rustc's warnings in one container, where the list is empty.

## The class, walked

"A problem is a CLASS, examined in every subsystem" (owner, R.8 item 17). The mechanism: an exit code that does
not depend on a list the compiler prints. Every door where rustc or clippy compiles, as it stands after (d):

| Door | What it compiles | A warning there, by the logs | Refused after this change |
|---|---|---|---|
| `windows-test.sh --check` | the workspace for Windows, every target, metadata only | 0 (`fs-w24-d1.log`) | **yes** |
| `windows-test.sh` (wine; finish.sh's `windows`; the CI reproduces it) | the test archive for Windows; not the product's exe | the linker's message, 136 units (3e5c8f48); the test build's 7 | no — row 1208 |
| `windows-test.sh --sh` | what its command compiles | as the wine run | no — row 1208 |
| CI `windows-build` | the archive, in `windows-cross`; not the product's exe | the linker's message, 206 units (run 135374988666); the test build's 7 | no — row 1208 |
| CI `windows-test`, `windows-picture` | nothing (the archive runs) | — | nothing to refuse |
| `release-build.sh --target windows` (`make windows`, the release workflow) | the two exes, profile `dist` | none of the linker's (`release-s28.log`); kt-app's 11 at 0a17e0fc, out with (d) | no — row 1208; the first candidate once a run shows 0 |
| `release-build.sh` (Linux), the release workflow | the two exes, `dist` | kt-app's 1 at 0a17e0fc, out with (d) | no — the Linux half |
| finish.sh's build and workshop tests; CI `test` (build, nextest) | Linux, dev and test | kt-app's 8 rustc lints before (d), out with it; the other crates' lines in that log are clippy's own (`ldw-check-clippy.log`) | no — the Linux half |
| clippy: CI `test`, a session's | — | kt-app 9 and 27 before (d), 8 and 20 after (the review of win-check-warnings); kt-plugin-api 1, kt-model 1, kt-cache 1, kt-otio 1, kt-engine 2, kt-gpu 2 (`ldw-check-clippy.log`, before (d)) | no — clippy is not rustc |
| `ffmpeg-test.sh`; CI `ffmpeg9` | Linux tests against FFmpeg 9 | as the workshop tests | no — the Linux half |
| CI `flatpak`, `flatpak-build.sh` | the release in the sandbox | not read | no — a release build |
| `cargo doc` | — | no door builds it | — |

The Linux half is one change when the clippy list is cleaned, as the CI's requirement says; the rustc half of it
is 0 by the logs at hand. The orchestrator's to order.

## Risks / Trade-offs

- [A path dependency's warning is refused as ours] → read at the apply in a `-v` run (task 1.3); the vendored tree
  is in the repository, with its patch documented.
- [A newer toolchain brings a warn-by-default lint] → red where the pin moves, in the change that moves it: that is
  what the gate is for.
- [The first check after the token is cold in every tree] → two minutes once; the finish run's table shows it.
- [`not-run` for want of memory hides a red at the stage] → the line says so and the merge names the gap to the
  owner, as for the other container jobs; the executor's own `--check` ran on the sha before.
- [A session's `--check` on a branch cut before (d)] → red by the 18: merge orch, the standing answer.
- [The stage's red is read after the build only, not before the run] → the session proves its sha first; the
  stage confirms it.

## Migration Plan

The apply, when the orchestrator writes "builds allowed": the script (1.1), red first on a planted unused import
in a Windows-only file (1.2), the `-v` reading (1.3), finish.sh (2.1), the guards (3.x), the words (4.x); then
`--check` rc 0 on the apply's tree, the whole `dist_guard.rs`, clippy of kt-cli's tests, the eight guards,
`openspec validate`. The first finish run that carries it is the orchestrator's: the stage's seconds (cold once)
and its line are read there (5.1). To undo: revert the commit; nothing migrates and no folder changes shape.

## Open Questions

None that would change the specs, the approach or the tasks. The linker's cause (row 1208) is a finding's own
way: it changes what a second change does, not this one.
