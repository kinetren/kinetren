# Tasks

## 1. The warnings

- [x] 1.1 The `mut` off `send_now`'s `sink` (733); `run`'s `mut sink` untouched — verify: `cargo check -p kt-app` and `--tests` lose the warning
- [x] 1.2 The four never-used (`REFUSED_SLOT`, `send_refused`, `send_refused_with`, `session_id`) carry `#[cfg_attr(not(test), allow(dead_code))]` with the lifting named in a comment — verify: both targets at zero warnings
- [x] 1.3 W-1: the sentence «the object is still installed; without the consent it has no thread and sends nothing» in `started_at_launch`'s doc — verify: the doc comment

## 2. The row

- [x] 2.1 Row 1376 in `docs/found-defects.md` — fixed by this change, no test (the behavior does not change); the orchestrator's «unreachable pattern» said as not found — verify: the row, five cells

## 3. The delivery

- [x] 3.1 Whole kt-app under Linux (`--no-fail-fast`, heavy.sh + the lock), the full dist_guard, validate strict, rows-check — the numbers into the report
- [ ] 3.2 The shas to the orchestrator → the reviewer → the merge; then D10 (the word is given): orch into `wand-states-d10`, rows from 1377
