# telemetry-warnings — the delta of `telemetry`

## ADDED Requirements

### Requirement: The module compiles clean of warnings

`cargo check -p kt-app` and `cargo check -p kt-app --tests` SHALL hold `telemetry.rs` at zero warnings. A function or
field that waits for its caller in another change MAY carry `#[cfg_attr(not(test), allow(dead_code))]` — the shape
`PERSON_KEYS` wears — and the allowance's comment SHALL name what lifts it. An item that is dead in the tests too SHALL
NOT hide behind the allowance (a plain comment and the orchestrator's word carry it instead).

Why: warnings a merge leaves read as the merge's own debt — the next reader pays for them in attention, and a clean
check is what makes a warning a signal again (row 1376).

#### Scenario: The check is clean and every allowance names its lifting
- **WHEN** both check targets run over the tree
- **THEN** each holds zero warnings, and every `allow(dead_code)` in `telemetry.rs` sits beside a comment naming the
  change or the use that lifts it
- **TEST** the check itself (`cargo check -p kt-app`, `cargo check -p kt-app --tests`; no test function — the
  behavior does not change, row 1376)
