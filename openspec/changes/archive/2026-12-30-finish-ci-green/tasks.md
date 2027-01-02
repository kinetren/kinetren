# Tasks: finish-ci-green

> Two owner decisions of 2026-12-30, one change. Tests: t5400–t5402 (block t5400–t5409). No crate
> in the diff. The refusals of the flag are runnable on the real `finish.sh` (they must happen
> before the first stage); the full finish run with the flag is the orchestrator's.

## 0. Propose

- [x] 0.1 the proposal, the design (D0–D7, the class walk), the delta of `durability` (MODIFIED
  cost requirement with the hour budget, ADDED `--ci-green` requirement with three scenarios);
  `openspec validate finish-ci-green --strict` green

## 1. The flag and its gate (decision B)

- [x] 1.1 `src/scripts/finish.sh`: the `--ci-green <run id>` key parsed before everything (a value
  taken; a missing or non-numeric value refused with the usage); the gate before the machine lock
  and the first stage — run id numeric, HEAD readable, the runs API asked
  (`KT_FINISH_RUNS_API` stand-in for the catchers), `status`/`conclusion`/`head_sha` checked, each
  failure its own refusal line (exit 2, before any header, before `target/finish-times.txt` exists)
- [x] 1.2 the skipped stage through the same wrapper: `stage "workshop tests (skipped: CI run <id>
  green on <sha>)" true` + the "skipped" verdict line; the `finish-status` line
  `workspace not-run` with the run; every other stage, guard and live scenario as without the flag
- [x] 1.3 the refusals run on the real script: no value; a non-numeric id; a stand-in API with a
  foreign sha / a red conclusion / an unfinished status / an unreachable answer — each exits before
  the first stage header and touches no measurement file

## 2. The budget words and the selftest (decision A)

- [x] 2.1 `src/scripts/finish-budget.py`: the selftest's case of a skipped stage's line — the table
  names the stage and the run, stays green, no WARNING
- [x] 2.2 the spec delta's MODIFIED requirement (the hour in the body and the scenario's THEN; the
  scenario's HEADER held by the tool — design D8) — done in the propose; `BUDGET = 3600` and the
  selftest's budget=300 arithmetic already master's, not touched

## 3. The catchers

- [x] 3.1 t5400 (`src/apps/kt-cli/tests/dist_guard.rs`): the refusals run on the real script
  (`KT_HEAVY_INSIDE=1`, the stand-in API) — exit before the first stage header, the reason named,
  no measurement file touched; the gate stands before the lock in the script's text
- [x] 3.2 t5401: with the flag the suite stage is not run — the skip branch stands before the
  `WS_CMD`/`stage_log` suite call and names the run and the sha in header, measurement and
  `finish-status`; the table line costs 0 s
- [x] 3.3 t5402: without the flag the suite runs through `stage_log` with `WS_CMD` as before; the
  gate stands only behind the flag's check; an unknown key refused as before

## 4. Documents

- [x] 4.1 root `CLAUDE.md`: the finish bullet's sentences — when the flag is lawful, where it runs
  (a worktree on the sha, not the main checkout), what it does not cover
- [x] 4.2 `docs/orchestrator.md`: one bullet in "Stages and finish.sh" — the same rule for the
  finish run and what the merge reads in `finish-status`
- [x] 4.3 `docs/user-feedback.md`: the question and "yes, I agree with 1 and 4" appended to the 2026-12-30
  review section

## 5. The checks

- [x] 5.1 `openspec validate --all --strict` green
- [x] 5.2 kt-cli whole (t5400–t5402 among the catchers), kt-app's `reach_tests` (t800's selftest
  case), clippy — through `src/scripts/merge-rule.sh` on the tip (no crate in the diff, so this is
  the whole required set); the full finish run with the flag NOT run here — the orchestrator's
