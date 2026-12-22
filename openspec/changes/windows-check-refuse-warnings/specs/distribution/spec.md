# Spec Delta: windows-check-refuse-warnings

> fx-graph, 2026-12-20. Capability `distribution`: two requirements are added and none is modified. The tests are
> named by the numbers held for them (t4653–t4655, `src/apps/kt-cli/tests/dist_guard.rs`); t3686 exists.

## ADDED Requirements

### Requirement: The Windows type-check refuses a rustc warning

`scripts/windows-test.sh --check` — the type-check of the workspace and its tests for the Windows target — SHALL
be red on any warning rustc raises for a crate of the workspace: a library, a binary, a test, an example, a bench
or a build script. The refusal SHALL be one token given to every rustc cargo starts, `-D warnings`, carried by the
variable that already keeps the host's linker setting out of the container. On a warning the command SHALL exit
with cargo's code and print each warning as an error with its file and line; on a clean tree it SHALL exit 0. The
arguments a caller adds SHALL narrow what is checked and SHALL NOT turn the refusal off, and the script SHALL NOT
offer a key that allows warnings. A build script's own notes are not lints and stay warnings in a green run.
clippy's lints are not rustc's: nothing here is given to clippy, and its warnings are reported as before. The
Windows builds that link — the run under wine, `--sh`, the CI's cross-build — are not this requirement's: the
linker's message they print in every unit is found-defects 1208, and the token waits for its cure.
Why: found-defects 1253 — the check said 18 warnings and nothing counted them; the list was emptied by hand, and
the mechanism stayed: an exit code that does not depend on a list is not a check.

#### Scenario: Red on a warning line, green on a clean one
- **WHEN** `scripts/windows-test.sh --check` runs on a tree where a crate of the workspace has a rustc warning for
  the Windows target; then on the tree with that line clean
- **THEN** the first exits with cargo's code and names the line as an error with its file; the second exits 0
- **TEST** t4653 (`src/apps/kt-cli/tests/dist_guard.rs`: the script's own value, read from its `--check` container,
  given to rustc on the host — a file with an unused variable fails, a clean file passes; red on the script without
  the token). The container itself: task 1.2 of the change, its two logs.

#### Scenario: The token cannot leave the script quietly
- **WHEN** `src/scripts/dist-check.py --check` runs on the repository; then on temporary copies where, one at a
  time, the `--check` container compiles without `-e RUSTFLAGS=-Dwarnings`, with an empty `RUSTFLAGS`, or with the
  token in a comment alone
- **THEN** the repository passes; each copy fails, naming the script and the token
- **TEST** t4654 (`src/apps/kt-cli/tests/dist_guard.rs`)

#### Scenario: A variable of a container is still named
- **WHEN** `t3686` reads the workflow and the container scripts
- **THEN** every variable they set stands in its table with a reason; `RUSTFLAGS` stands with both of its values —
  empty where no mold is, `-Dwarnings` in the type-check's container
- **TEST** t3686 (`src/apps/kt-cli/tests/dist_guard.rs`)

### Requirement: finish.sh names the Windows type-check among its jobs

When `src/scripts/finish.sh` runs with Docker and is not asked off by `NO_CONTAINER_TESTS`, a stage "Windows
type-check" SHALL run `scripts/windows-test.sh --check` after the build of what the user runs and before the
workshop tests, timed by the same wrapper as every stage, its output shown as is. `target/finish-status` SHALL
hold a line for it, `win-check`, in one of three states: `ok` when the check exits 0; `red` when it exits with any
other code but 75 — on a rustc warning the errors stand above the stage's last line; `not-run` with its reason when
heavy.sh found no room for the container (exit 75), when there is no Docker, or when the stage was asked off. The
summary SHALL print a WARNING that names the stage when it is red and one when it did not run. The stage SHALL NOT
hold back the tests under wine: each job speaks for itself. The master merge reads the line as it reads the
others: no `red`, and no `not-run` whose reason is not named to the owner.
Why: the stage is the only door of finish.sh that compiles the product for Windows — the test archive builds
`kinetren` as a test target alone — and a red is named by its own name (R.55): "the Windows type-check: a warning
refused", not "Windows tests red".

#### Scenario: The stage runs after the build and writes its line
- **WHEN** the text of `src/scripts/finish.sh` is read; then the block that writes `target/finish-status`, cut from
  the committed script, is run by bash in a temporary folder with one flag at a time — the stage's red, its "no
  room", its reason for not running, and nothing
- **THEN** the text names the stage before the workshop tests; the block writes `win-check red`, `win-check
  not-run` with the room, `win-check not-run` with the reason, and `win-check ok`; on the script without the
  stage there is no `win-check` line and the test is red
- **TEST** t4655 (`src/apps/kt-cli/tests/dist_guard.rs`)

#### Scenario: Every stage header stays inside the wrapper
- **WHEN** `src/scripts/finish-budget.py --check-script src/scripts/finish.sh` runs
- **THEN** it passes: the new stage's header is printed by the wrapper alone, and its seconds stand in the cost
  table
- **TEST** t800 (`src/apps/kt-app/src/reach_tests.rs`)
