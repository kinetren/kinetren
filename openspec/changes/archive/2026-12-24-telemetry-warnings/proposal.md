# Proposal: telemetry-warnings

## Why

The merged telemetry change left compiler warnings. `cargo check -p kt-app` on orch `0d91cfd5` (2026-12-24 18:33): the bin
target — five, all in `telemetry.rs`: the unneeded `mut sink` of `send_now` (733; the sink moves into a `Mutex`, no
mutation); never-used `REFUSED_SLOT`, `send_refused` and `send_refused_with` — the refusal's send waits for the change
`bad-gpu-is-said` to wire its call; never-used `session_id` — the tests' read only; the test target — one (the same
`mut`). The orchestrator's reading named a second warning, «unreachable pattern» near 2329: NOT FOUND by the check of
2026-12-24 18:33 in either target, said as is, not guessed (her own stop-word). Master must not go out with warnings.

## What Changes

- The `mut` is removed from `send_now`'s `sink` (nothing else: `run`'s own `mut sink` stays — the closure borrows it
  mutably).
- The four never-used items carry the house shape `#[cfg_attr(not(test), allow(dead_code))]` — in the test build all
  four are used (t4839), in the bin none is — each with a comment naming what lifts it: the refusal's call arrives with
  `bad-gpu-is-said` (its name already stands in t887's allowed list as `telemetry::send_refused(`); `session_id` stays
  the tests' read (the `PERSON_KEYS` shape).
- The reviewer's W-1 sentence joins `started_at_launch`'s doc: «the object is still installed; without the consent it
  has no thread and sends nothing» — the gate of row 1375 returns early, but `install(t)` in `main.rs` goes on.
- Row 1376 in `docs/found-defects.md` — fixed by this change, NO test: the behavior does not change.

## Capabilities

### Added

- `telemetry`: "The module compiles clean of warnings" — the check of both targets holds at zero, and every
  never-used allowance names what lifts it.

## Impact

- `src/apps/kt-app/src/telemetry.rs` (the `mut`, the four allowances, the W-1 doc sentence), `docs/found-defects.md`
  (row 1376). What's new to a person: nothing — hygiene only.
