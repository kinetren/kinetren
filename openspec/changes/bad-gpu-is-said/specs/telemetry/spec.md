# Spec Delta

## MODIFIED Requirements

### Requirement: Start, heartbeat and close, and a missing close is the unclean-exit signal
The GUI SHALL send `app_started` once per process, after the first frame is drawn, and
`app_closed` from `on_exit` with `duration_s` — whole seconds since process start
(`std::time::Instant`, not wall clock) — and the session's final activity counters. Between
them the sender thread SHALL send `app_heartbeat` every 5 minutes with the cumulative
counters and `uptime_s`, but ONLY when a counter changed since the previous heartbeat (an
idle program sends nothing). All events of one run SHALL carry the same `$session_id`. The
program MUST NOT write an "alive" marker for telemetry: a session whose `app_closed` never
arrived did not close cleanly (owner, 2026-10-22); its last heartbeat bounds how long it ran.
`kt-cli` SHALL send nothing.
A start the program refuses SHALL be its OWN dictionary event `app_refused` with the properties
`gpu_reason`, `gpu_adapter` and `gpu_driver` (e.g. `"no DirectX 12 or Vulkan"`, the card's name,
its driver's version or `"unknown"`) — the event's row and the send function `send_refused`
belong to `telemetry-start-at-launch`; this change calls the function at the refusal point, after
the journal lines and before the dialog. A start that died before its first frame SHALL still be
visible in PostHog (bad-gpu-is-said; the owner's stand words of 02:20: «в posthog не видно
запусков, которые умерли до появления окна»). The consent gate does not change: without it
nothing is sent.
Why: the owner asked for launches, time in the program and clean closes (2026-10-22), then
for what a session was spent on (2026-10-28) and chose counters plus a heartbeat over an
event per action: the heartbeat answers "how long and how busy" even for sessions that later
crash, at about twelve events per active hour.

#### Scenario: One run produces exactly the pair, linked by the session id
- **WHEN** a `Telemetry` built with a recording sink is started, the first frame is reported
  twice, nothing is counted, and the app exits after a simulated 125.6 s
- **THEN** the sink holds exactly `app_started` then `app_closed`, both with the same
  `$session_id`, `app_closed.duration_s == 125`, and a second `on_exit` call sends nothing
- **TEST** t836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: A killed session sends only the start
- **WHEN** the session is started and the `Telemetry` value is dropped without `on_exit`
  (the path of a panic unwind, `*self = app` on File → New, or a kill)
- **THEN** the sink holds only `app_started`; `Drop` sends nothing
- **TEST** t836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The heartbeat speaks only after activity
- **WHEN** with a fake clock the session runs 17 minutes: one import at minute 1, playback of
  40 s at minute 7, nothing after minute 8; then it exits
- **THEN** exactly two `app_heartbeat` events arrive (minutes 5 and 10) with cumulative
  counters (`media_imported.video == 1`, then also `playback_s == 40`), none at minute 15,
  and `app_closed` carries the same final counters; the heartbeat timer lives on the sender
  thread and never requests a repaint
- **TEST** t879 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The start names the GPU's verdict and the card
- **WHEN** a refused start and a healthy start, each behind a recording sink
- **THEN** the refused `app_started` carries `gpu == "refused"`, a non-empty `gpu_reason` and the card's name in `gpu_adapter`; the healthy one carries `gpu == "ok"` and an empty reason
- **TEST** t4937 (`src/apps/kt-app/src/telemetry.rs`)

