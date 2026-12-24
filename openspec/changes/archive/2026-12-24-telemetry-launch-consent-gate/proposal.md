# Proposal: telemetry-launch-consent-gate

## Why

The launch's start of `telemetry-start-at-launch` left WITHOUT the consent check (found on orch `500549cb`, 2026-12-24
13:19, by the orchestrator's temporary test on the product's API, proven on Linux): `started_at_launch()` enqueued
`Msg::Start` past the door — `signal()` begins with `if !self.shared.on() { return; }`, but the new launch call does not,
and neither `enqueue()` nor the sender thread ever looks at the consent. So at the person's stored "off", at
`KINETREN_TELEMETRY=0`/`DO_NOT_TRACK=1`, and in a build without a project key, the sender thread spawned and the start's
body left with the build's key. The owner's stand saw it in the child's journal: «telemetry: not sent (http status: 401)» —
a key-less build knocking on PostHog at every start (r13/r13p). The owner's word (2026-10-22, `docs/user-feedback.md`):
consent — **«on by default, can be switched off» (opt-out)**; and the change's own words say the same: proposal — «The
consent stands: without the person's consent nothing leaves», spec — «the launch's start honours "off" exactly as the
editor does». No word of the owner or of the design demands the start at any consent.

## What Changes

- `Telemetry::started_at_launch()` returns at once when the consent is off — `!self.shared.on()`, the same door every
  `signal()` takes — BEFORE `started.swap(true)`: nothing is set, no sender thread spawns, the session stays unstarted
  and `exit()` keeps silent for it (it already looks at `started`). Nothing else in the path changes.
- A test, t4840: the four shapes of `resolve_consent` — on; the stored "off" of the mirror; the environment off
  (`KINETREN_TELEMETRY=0`); no key — only the consented one spawns the sender and sends `app_started`; the others hold
  no thread and no events, and a frame and `exit()` after them send nothing either.
- Row 1373 in `docs/found-defects.md` carries the defect and the proof.

## Capabilities

### Modified

- `telemetry`: "Start, heartbeat and close, and a missing close is the unclean-exit signal" — the launch's start is
  behind the consent gate explicitly: at off, no key or the environment's off nothing is set and no thread spawns.

## Impact

- `src/apps/kt-app/src/telemetry.rs` (the gate in `started_at_launch`, the test t4840), `docs/found-defects.md` (row
  1373). What's new to a person: the switch off now holds from the first event a process would ever send — before, the
  launch's start leaked it.
