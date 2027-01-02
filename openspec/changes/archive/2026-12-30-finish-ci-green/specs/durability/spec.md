# Spec Delta

## MODIFIED Requirements

### Requirement: Work ends with `finish.sh`, and the proof is a live scenario
Any work on the program SHALL end with `src/scripts/finish.sh` and the version `vYY.MM.DD-hash` in the report; the script's output MUST NOT be filtered, and the tree is not edited while it runs. The verdict of each verification stage MUST be taken from the command that does the checking (the cargo return code), not from the one that prints. For each point of the owner's complaint there SHALL be a live scenario on a virtual screen (the real binary, real gestures), and the test asserts the observable consequence from the point where a person acts. A failing test that depends on a pause or on the order of a background thread, and a `SIGBUS` without a single line of test on the first run after a rebuild, MUST be rerun separately before they are considered a regression.

**The script is the ONLY point of verification, and it names its own cost.** The workshop test run SHALL be a stage of this same script, not a separate command of the agent: otherwise the budget and the verdict split into two unrelated halves, and the kt-gpu stage duplicates what the workshop has already run, and therefore MUST be removed (the SIMD stages remain — they have their own environment). Each stage SHALL print its own time, and the script — a TOTAL; a total longer than **one hour, 3600 s** (the budget the owner raised on 2026-12-30 at the CI and tests review, "let's do everything": R.68's five minutes was every run's overrun — the suite grew threefold since, one stage cost 2803 s) SHALL be marked in the report together with the name of the stage that consumed it. The budget and the timing SHALL be held by a guard, not by the agent's memory.

**Live scenarios are run by several workers.** The run SHALL hand out scenarios to workers, each of which has its OWN virtual screen and its OWN user store; the number of workers SHALL be limited so that the load does not exceed the number of cores of the machine (one kt-app in software rendering takes about seven). A scenario that failed in the parallel run SHALL be automatically rerun ALONE; only a scenario that fails again counts as red, and the report SHALL name the scenarios that passed only on the second attempt. A run without parallelism SHALL remain available through one key.
Why: `cargo test` builds a separate binary and does not rebuild `target/debug/kt-app` — the owner twice ran the monthly build and counted the defects as alive ("you did not verify" ×3); `if cargo test | tail` was green on any failure; eleven "green" items of the round turned out to be broken in the window, because the harness checked the wiring rather than the consequence; `SIGBUS` is a swap of the binary under a mapped image on a separate partition, not a defect. R.68: a verification cycle cost 21 minutes (live scenarios 1012 s, workshop 259 s, build ~100 s), and a check that costs this much itself creates the temptation to skip it — that is, it works against the rule for which it was set up. The ban on "two threads" was lifted by the owner by direct decision ("Yes, with load limiting and automatic rerun of the red") together with the mechanism that removes its cause: a red under load of ~14 now differs from a defect by a repeated solo run. 2026-12-30: the budget moved from R.68's five minutes to the owner's hour (his "let's do everything" at the CI and tests review) — the mark had overrun every run and said nothing.

#### Scenario: Stage verdict from cargo
- **WHEN** the test stage of `finish.sh` fails
- **THEN** "WARNING: … red" is printed, along with the names of the failed tests and the path to the full log; replacing `cargo` with a failing one makes the stage red
- **TEST** `src/scripts/finish.sh` (workshop stage, log `target/finish-*-fail.log`)

#### Scenario: Live data-safety scenarios
- **WHEN** `src/scripts/live-check.sh` starts Xvfb with a separate `XDG_DATA_HOME` and `KT_AUTOSAVE_SECS`
- **THEN** `recover.py` (SIGKILL → offer to recover, twice) and `unsaved.py` (the close button asks, "Stay" holds, "Do not save" does not touch the file) are green; screenshots and the saved `.kt` files are in `target/live-out`
- **TEST** live `recover.py`, `unsaved.py` (`src/scripts/live/recover.py`, `src/scripts/live/unsaved.py`)

#### Scenario: The cost of each stage and the five-minute budget
- **WHEN** `finish.sh` finishes a run; separately — a run in which a stage artificially lasts longer than the budget
- **THEN** a table "stage — seconds" is printed with ALL the stages the script executed, and the total; with a total above 3600 s (the owner's hour of 2026-12-30, which replaced R.68's five minutes) the report carries a mark with the name of the most expensive stage; not one executed stage is left without a time line
- **TEST** t800 (`src/apps/kt-app/src/reach_tests.rs`, calls the timing guard `src/scripts/finish-budget.py --selftest` — the arithmetic against the original five minutes, the overrun's mark, and the skipped stage's line that names the stage and the run — and checks the script's list of stages against the list of measurements)

#### Scenario: A red in parallel is rerun alone
- **WHEN** in a parallel run a scenario fails the first time and passes the second; separately — it fails both times
- **THEN** in the first case the run is green, and the report says the scenario passed on the second attempt alone; in the second case it is red, with the scenario's name and the path to the screenshots; a solo run under one key reruns nothing
- **TEST** t801 (`src/apps/kt-app/src/reach_tests.rs`, calls `src/scripts/live-check.sh` on a substitute scenario directory; without Xvfb the test is skipped with the named reason)

#### Scenario: Workers do not see each other
- **WHEN** the run goes with several workers
- **THEN** each scenario has its own screen number and its own user-store directory; no scenario received a neighbour's store; and the number of simultaneously live kt-app instances did not exceed the declared worker limit
- **TEST** t802 (`src/apps/kt-app/src/reach_tests.rs`, a substitute scenario prints `DISPLAY`/`XDG_DATA_HOME`; without Xvfb it skips with the named reason)

## ADDED Requirements

### Requirement: A green CI run on the same sha stands in for the workshop suite
`finish.sh --ci-green <run id>` SHALL skip the workshop test stage when GitHub CI has run it green on the exact sha of this tree; every other stage, guard and live scenario SHALL run as without the flag, and without the flag the script SHALL behave exactly as before. The script SHALL ask the public runs API (`https://api.github.com/repos/kinetren/kinetren/actions/runs/<id>` — the fields `status`, `conclusion`, `head_sha`) ITSELF, and SHALL refuse before the first stage header, before anything is built and before the machine lock is taken, unless the run is `completed` with the conclusion `success` and its `head_sha` equals `git rev-parse HEAD` of this tree; the API unreachable or the run not found is a refusal too — the flag is not for offline work. The skipped stage SHALL keep its line in `target/finish-times.txt` at 0 s and the cost table SHALL name both the skipped stage and the run that stands for it — a stage MUST NOT vanish from the table in silence; `target/finish-status` SHALL say `workspace not-run` with the same run.
Why: the owner, 2026-12-30, asked whether `finish.sh` may not repeat the Linux suite when CI is green on the same sha — "yes, I agree with 1 and 4". One commit carried the suite four times (the executor's run, the merge rule's, `finish.sh`'s stage, CI's). A green run on another sha, or a red or unfinished one, proves nothing about this tree, so the gate asks the API itself and refuses before any cost is paid; a caller-supplied sha would let the report say "green" without anything green behind it.

#### Scenario: A run that proves nothing is refused before the first stage
- **WHEN** `finish.sh --ci-green` names a run whose `head_sha` differs from this tree's, or one not finished or not green, or the API cannot be asked (no network, no such run), or the flag is given without a run id
- **THEN** the script exits with the reason named (which run, which sha, which conclusion) BEFORE the first stage header: nothing is built, no measurement file is written, the machine lock is not taken
- **TEST** t5400 (`src/apps/kt-cli/tests/dist_guard.rs`, runs `src/scripts/finish.sh` itself on the refusals — through a stand-in runs API, so no network and no rate limit is spent)

#### Scenario: With the flag the table names the skipped stage and the run
- **WHEN** `finish.sh --ci-green <run id>` passes its gate and runs
- **THEN** the workshop stage's header and its line in `target/finish-times.txt` carry "(skipped: CI run <id> green on <sha>)" at 0 s, the cost table names the skipped stage and the run and stays green, `finish-status` says `workspace not-run` with the run; the build, the live scenarios, the container stages and the guards run exactly as without the flag
- **TEST** t5401 (`src/apps/kt-cli/tests/dist_guard.rs`), t800 (`src/apps/kt-app/src/reach_tests.rs`, the selftest's skipped-line case)

#### Scenario: Without the flag nothing changes
- **WHEN** `finish.sh` runs without `--ci-green`
- **THEN** the workshop suite runs in the script as before through the same timed stage wrapper, the gate stands only behind the flag's check, and an unknown key is refused as before
- **TEST** t5402 (`src/apps/kt-cli/tests/dist_guard.rs`)
