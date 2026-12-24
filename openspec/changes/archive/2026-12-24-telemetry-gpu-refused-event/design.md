# Design: telemetry-gpu-refused-event

## Context

`telemetry-start-at-launch` moved `app_started` to the process launch — before eframe and before any
adapter. The refusal of a bad GPU is discovered much later, inside `app::run`, where `bad-gpu-is-said`
marks it. The reviewer (2026-12-24 07:45): a refusal key on the start's row stays empty always. The
owner's shape for such facts is already in the code: the supervisor's `app_crashed` — one event, sent by
a standalone function with the key, the consent mirror and a bounded synchronous send. The refusal takes
the same shape.

## Decision 1 — one event, its own row

`app_refused` joins `SCHEMA` with exactly three own keys: `gpu_reason` (the refusal's words, as the
refusal code phrases them), `gpu_adapter` (the card's name as found) and `gpu_driver` (the driver
version; `unknown` when the refusal path has none). `app_started`'s row returns to
`$set`, `$set_once`, `instance_seq`, `instances_running` — the intermediate commit `b70070de` (the three
keys of the 07:05 word on the start's row) is superseded by the same argument the reviewer named: the
start leaves before any GPU exists, so those keys would stay empty always. The OK case needs no event:
`app_first_frame` already carries the GPU facts when the adapter is good.

## Decision 2 — one bounded synchronous send, shared

The body of `send_crash_from_report_with` (consent mirror → install id → `event_json` → own thread →
`recv_timeout(budget)`) is generalized into `send_now(event, props, session, data, budget, key, sink)`;
the crash send and the refusal send both call it. `send_refused(reason, adapter, driver) -> bool` is the
production form: `key()` first (no key — no send, t842), the production sink, the exit budget.
`send_refused_with(...)` is the tests' form with the session, the budget, the key and the sink given.
The editor calls `send_refused` at the refusal point, BEFORE the dialog is shown — the dialog blocks
until a click, and the send must not wait for it. `bad-gpu-is-said` replaces its `set_gpu_mark` call
with this function (mosh-sharp, after the merge of orch).

## Decision 3 — the session of THIS launch

`$session_id` of the refusal is the installed telemetry's session (`global()`'s `session_id()`), so
`app_started` and `app_refused` of one launch share a session and PostHog shows the pair. When no
telemetry is installed (a bare send before or beside the editor), the function makes a fresh UUID v7 —
the same fallback the crash send uses when the report names no session.

## Decision 4 — one refusal, one event, the slot past the consent

A per-process slot (an `AtomicBool`) is claimed only AFTER the consent check passes, before the send —
a second call sends nothing (the owner's «один отказ — одно событие»). The slot sits past the consent
so a call with the consent off consumes nothing: the person switching telemetry on mid-session keeps a
working refusal send. The slot is claimed at the call, not on the send's success — the same shape as the
supervisor's rename-once: a timed-out send does not produce a second event.

## The owner's words

- 2026-12-24 07:45 (via the orchestrator, the reviewer's word): the refusal cannot ride `app_started`;
  the new event with the three keys; the session of this launch; the call before the dialog; «один
  отказ — одно событие».
- 2026-12-24 07:05 (the same day): the names `gpu`/`gpu_reason`/`gpu_adapter` — `gpu_reason` and
  `gpu_adapter` survive on the new event; `gpu` (`ok`/`refused`) has no place: the event exists only for
  the refusal, the OK case is `app_first_frame`'s GPU facts.

## Risks

- The editor's call site is mosh-sharp's change (`bad-gpu-is-said`); until it merges, the event has no
  caller and that is fine — the function and the row are declared, t4839 holds them.
- The once-slot is process-wide: a second refusal in one process (the editor retrying with another
  backend) sends nothing. Accepted — the first refusal is the signal the owner asked for; the dialog
  that follows names the reason to the person regardless.
