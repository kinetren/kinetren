# Proposal: telemetry-gpu-refused-event

## Why

The reviewer's word on `telemetry-start-at-launch` (2026-12-24 07:45, via the orchestrator): the GPU
refusal CANNOT ride `app_started`. The refusal is discovered inside `app::run` (the change
`bad-gpu-is-said` marks it there), but the launch's start has already left by then — `started_at_launch()`
fires before eframe and before any adapter exists. A refusal key on the start's row would stay empty
always, and the three properties planned for it (`gpu`, `gpu_reason`, `gpu_adapter`) were not declared on
that row. The orchestrator's decision, by the model of the supervisor's `app_crashed` («словарь один,
«один отказ — одно событие»»): the refusal gets its OWN event. This small change supersedes the
intermediate commit `b70070de` (the 07:05 names on `app_started`'s row) — that row returns to its four
keys, and the refusal's facts move to the new event.

## What Changes

- A new event `app_refused` with its own closed row: `gpu_reason` (the refusal's words),
  `gpu_adapter` (the card's name) and `gpu_driver` (the driver version, `unknown` when not known).
  `app_started`'s row loses every GPU-refusal key — nothing about the refusal rides the start.
- A send function at the application level, `send_refused(reason, adapter, driver) -> bool`: the same
  build key (no key — no send, t842), the same consent (the data directory's `telemetry-choice` mirror),
  the same synchronous send bounded by the exit budget with the production sink — the shared body is
  generalized out of the supervisor's crash send into one `send_now`. The editor calls it at the refusal
  point, BEFORE the refusal dialog is shown (the dialog blocks until a click). One refusal — one event.
- `$session_id` of the refusal is THIS launch's session — taken from the installed telemetry, a fresh id
  when none is installed — so `app_started` and `app_refused` of one launch share a session and the pair
  is readable in PostHog.
- `bad-gpu-is-said` (mosh-sharp) replaces its `set_gpu_mark` call with this function after the merge;
  this change only declares the event and the function.

## Capabilities

### Modified

- `telemetry`: "The payload is a closed allow-list per event, keyed by a random install" — the
  `app_refused` row joins the table and `app_started`'s row returns to its four keys; "The environment is
  described in coarse terms" — the launch's start carries no GPU-refusal keys, the refusal is its own
  event.

### Added

- `telemetry`: "The GPU refusal is its own event" — the event, the send function, the session of this
  launch, once per process; t4839 holds it.

## Impact

- `src/apps/kt-app/src/telemetry.rs` (the SCHEMA rows, `send_now`, `send_refused`, the session accessor,
  the tests t4839 and t837's comment), `docs/found-defects.md` (row 1369's State — the refusal's
  visibility said anew). What's new to a person: nothing visible — the event is anonymous, sent once, and
  the Preferences switch stands.
