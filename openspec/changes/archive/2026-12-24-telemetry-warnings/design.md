# Design: telemetry-warnings

## Context

`telemetry-start-at-launch` and `telemetry-gpu-refused-event` landed the launch's start, the supervisor's crash send and
the refusal's send. The refusal's PRODUCTION caller belongs to another change (`bad-gpu-is-said`, not merged), so the
refusal's functions are dead on this tree; the launch's accessor and the shared send's parameter left small warnings.
The orchestrator ordered the hygiene change (2026-12-24 18:27): master must not go out with warnings.

## Decision 1 — the `mut` that says nothing

`send_now` moves `sink` into a `Mutex` and never mutates it through the binding: the `mut` is noise and both targets
warn about it. Removed. `run`'s `mut sink` (1781) STAYS — its `send` closure borrows the sink mutably; the orchestrator
named it as not-to-touch.

## Decision 2 — the never-used four, allowed by the house shape and named

`#[cfg_attr(not(test), allow(dead_code))]` — the exact shape `PERSON_KEYS` already wears: it allows precisely where the
deadness is (the bin) and stays inert where the use is (the tests). Each allowance's comment names what lifts it:

- `REFUSED_SLOT`, `send_refused`, `send_refused_with` — the call arrives with the change `bad-gpu-is-said` (the
  refusal point inside `app::run`); its name already stands in t887's allowed list as `telemetry::send_refused(`.
- `session_id` — the tests' read (t4839); the shape stays for good, as `PERSON_KEYS`' does.

The allowances are not a claim of future work left unproven: the arrival condition is named in the same comment, and
the reviewer reads it beside t887's list.

## Decision 3 — W-1: the doc says what the gate does NOT do

Row 1375's gate returns early, but the object is still installed — `install(t)` in `main.rs` goes on. The doc of
`started_at_launch` says it in the reviewer's words: «the object is still installed; without the consent it has no
thread and sends nothing». Documentation only.

## The warning that was not there

The orchestrator's reading named a second warning, «unreachable pattern» near line 2329. The check of 2026-12-24
18:33 — `cargo check -p kt-app` and `cargo check -p kt-app --tests` — shows no unreachable pattern anywhere; the bin's
other warnings are the four never-used above. Not guessed at, not fixed, said in the report and in row 1376.

## Risks

- None of the three edits changes behavior: a parameter binding, two attributes and a doc comment. The tests of the
  refusal (t4839) and the gate (t4840) stay green by construction.
