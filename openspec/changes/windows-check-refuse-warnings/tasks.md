# Tasks: windows-check-refuse-warnings

> fx-graph, 2026-12-20. The propose only until the orchestrator writes "builds allowed": no cargo, no container
> while the finish run of stage 29 holds the machine. The apply's order is design.md's "Migration Plan": the
> guards' red is shown before each line they guard is written (the patch way: the diff kept, reversed, run, put
> back). Every heavy command of the apply goes through `src/scripts/heavy.sh`; a whole file's run under the lock.
> Numbers held: tests t4653–t4655 (`src/apps/kt-cli/tests/dist_guard.rs`), row 1208; t3686 and t800 exist.

## 1. The script (`src/scripts/windows-test.sh`)

- [ ] 1.1 The `--check` container passes `-e RUSTFLAGS=-Dwarnings` — `-e CARGO_TARGET_DIR=/kt/src/target/win-check
      -e RUSTFLAGS=-Dwarnings`; a comment above says why (found-defects 1253) and that the build stops at the first
      crate with a warning — the variable named in it without ` -e ` before it (t3686 reads comments too). The
      header and the usage line say that `--check` type-checks AND refuses any rustc warning, with no key to
      allow one, and that the run under wine and `--sh` refuse nothing yet (found-defects 1208). Verify: `bash -n
      scripts/windows-test.sh`; `python3 -I scripts/dist-check.py --check` green (3.1 before it); t4654's
      unchanged copy passes.
- [ ] 1.2 Red first, on the container: one line planted at the top of `src/apps/kt-app/src/journal.rs` —
      `#[cfg(target_os = "windows")] use std::fs;`: on Linux it compiles to nothing, so the Linux check stays
      green; for Windows it is an unused import. `scripts/windows-test.sh --check` under the lock through heavy.sh
      exits 101 with `error: unused import` and the file and line; the line out: exit 0, the four i18n notes still
      `warning:` lines (design D1). Logs: `target/fx-notes/wcr-red.log`, `wcr-green.log`. The first of the two
      runs is cold in a tree: about two minutes (D3).
- [ ] 1.3 `scripts/windows-test.sh --check -v` once: the rustc lines of a registry crate and of `vendor/eframe`
      are read for `--cap-lints allow`, and design D1's sentence is written as the output says. Log:
      `target/fx-notes/wcr-v.log`.

## 2. finish.sh (`src/scripts/finish.sh`)

- [ ] 2.1 The stage "Windows type-check" after `build of what the user runs` (and the release tarball) and before
      the workshop tests, as design D3's block: 0, 75 and any other code → ok, `WIN_CHECK_NOT_RUN`,
      `WIN_CHECK_FAILED`; no Docker or `NO_CONTAINER_TESTS=1` → `WIN_CHECK_WHY`. In the block that writes
      `target/finish-status`, after `rebuild` and before the two container jobs: the `win-check` line in its four
      cases. Two WARNING lines at the end. A comment above the stage says why the stage exists (the product for
      Windows is compiled here alone; R.55). Verify: `bash -n scripts/finish.sh`; `python3
      scripts/finish-budget.py --check-script scripts/finish.sh` green; t4655 green, and red on the script before
      the block was added (the patch way); t800 green.

## 3. The guards

- [ ] 3.1 `check_windows_warnings` in `src/scripts/dist-check.py`: the `--check` container's own lines — from
      `if [ "${1:-}" = "--check" ]; then` to its `exit $?`, comments dropped (`uncommented`) — carry
      `-e RUSTFLAGS=-Dwarnings`, else one error naming the script and the token; called from `main` after
      `check_windows`; the module's docstring names the change. Verify: `python3 -I scripts/dist-check.py --check`
      green on the tree; red with that one violation on a copy of the guard's files where the script is orch
      `2d65d36f`'s (`git show 2d65d36f:src/scripts/windows-test.sh`).
- [ ] 3.2 t3686's table: the reason of `RUSTFLAGS` names both values — empty in the workflow's jobs and in the
      wine run's containers (no mold there), `-Dwarnings` in the type-check's container (this change). Verify:
      t3686 green.
- [ ] 3.3 t4653 `t4653_the_windows_type_check_refuses_a_rustc_warning` in `src/apps/kt-cli/tests/dist_guard.rs`:
      the value read from the `--check` container, split on whitespace, given to the host's rustc
      (`option_env!("RUSTC")`, else `rustc`) with `--edition=2024 --crate-type=lib --emit=metadata` on
      `pub fn probe() { let unused = 1; }` — fails, says "unused variable" — and on `pub fn probe() {}` — passes;
      skips on Windows with the reason printed. Verify: green on the new script; red on the old one, shown before
      1.1 is applied (the empty value lets the warning line compile).
- [ ] 3.4 t4654 `t4654_the_type_check_keeps_its_token`: `assert_each_is_caught` — an unchanged copy passes; the
      token out of the line; `-e RUSTFLAGS=` in its place; the token in a comment alone — each red naming the
      script and the token. Verify: t4654 green, and its first case red on the tree before 3.1 (no error to
      meet).
- [ ] 3.5 t4655 `t4655_finish_names_the_windows_type_check`: the stage line before the workshop tests; the status
      block, cut from the committed script (its first `{` after "THE STATUS OF EVERY JOB" to `} >
      target/finish-status`), run by bash in a temporary folder with `REBUILD=0`: `WIN_CHECK_FAILED=1` →
      `win-check<TAB>red`; `WIN_CHECK_NOT_RUN=1` → not-run with the room; `WIN_CHECK_WHY=no docker` → not-run
      with it; nothing → `ok`. Verify: green on the new finish.sh; red on the old (no `win-check` line).
- [ ] 3.6 The runs, under the lock through `src/scripts/heavy.sh`: the whole `dist_guard.rs` (`cargo nextest run
      -p kt-cli -E 'test(/::dist_guard::/)'`) — every test green, the three new ones by name; `cargo check -p
      kt-cli --tests`; clippy of kt-cli with no new warning in the touched lines; `scripts/windows-test.sh
      --check` exit 0 on the apply's tree; the eight guards rc 0; `openspec validate --all --strict`; `git diff
      --check`.

## 4. The words

- [ ] 4.1 Found-defects 1253, its last cell: the class closed for the type-check by this change, orch's sha; the
      builds that link point to 1208. Verify: the row reads so, and its six cells stand.
- [ ] 4.2 Found-defects 1208, after 1207 (fx-graph's block): the linker's message in every linked unit of the
      Windows builds — `linker stderr: corrupt .drectve at end of def file`, rustc's `linker_messages`; 136 units
      in the wine job of stage 28's third run (`/tmp/kt-handover/finish-s28-final3.log`, 3e5c8f48), 206 in the
      CI's `windows-build` of run 135374988666 (master `0a17e0fc`); none in the release build's two exes
      (`release-s28.log`); why it matters — a real warning of the linker cannot be seen among them, and it keeps
      `-D warnings` out of the three builds; where to look — the `windows-cross` stage's mingw packages, the test
      profile's links; the two ways (the cause cured, then the token in `windows-test.sh:76,88` and
      `ci.yml:326`; or `-A linker_messages` by name, not recommended); open. Verify: the row stands after 1207;
      its counts are the two logs'.
- [ ] 4.3 `CLAUDE.md`, the `--check` lines: it refuses any rustc warning and finish.sh runs it as the stage with
      the line `win-check`; `docs/orchestrator.md`: the list of the lines the merge reads (`:47`) gets `win-check`;
      "In ZCode" (`:188`) — an executor's proof is green with 0 warnings, which the check refuses; the `-e VAR`
      sentence (`:229`) names the type-check's `-Dwarnings` beside the wine run's empty value. Verify: the places
      say what design D5 says; `grep -n "win-check" CLAUDE.md docs/orchestrator.md` names them.
- [ ] 4.4 What's new: no line — nothing changes for a person (the rule of `CLAUDE.md`). Verify: `git diff --stat`
      names no file under `docs/guide/`.

## 5. After the merge (the orchestrator's run, then this chat's archive)

- [ ] 5.1 The first finish run that carries the stage: `win-check<TAB>ok` in `target/finish-status`, the stage's
      seconds in the cost table under its own name (cold once: about two minutes), no WARNING of it. Read by the
      orchestrator; the seconds come back into this file.
- [ ] 5.2 The archive, by the orchestrator's word: a dry run in a fresh `mktemp -d` copy, then `openspec archive
      windows-check-refuse-warnings --yes` — the two requirements at the end of
      `openspec/specs/distribution/spec.md`; the "why" in `openspec/specs/distribution/design.md` (the class's
      table and D2's fact: the linker's list); `openspec validate --specs --strict`.
