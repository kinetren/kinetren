## ADDED Requirements

### Requirement: A live scenario cannot end green beside a failure it printed
A process whose rig printed a FAILURE SHALL end with a code that is not 0, whatever its last line does; the guard of the
scenarios SHALL refuse one that drops `main`'s code.
Why: found-defects 907 — `masks` printed a FAILURE and was counted among "10 of 10 green".

#### Scenario: A dropped verdict
- **WHEN** a scenario whose last line is `main(…)` is checked, and a process whose rig recorded a FAILURE ends with `sys.exit(0)`
- **THEN** the guard names the scenario's line; the process ends with 1
- **TEST** t3735 (`src/apps/kt-app/src/reach_tests.rs`)
