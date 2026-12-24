# Design: telemetry-launch-consent-gate

## Context

`telemetry-start-at-launch` moved `app_started` to the process launch and gave it its own path: `main.rs` installs the
telemetry and calls `started_at_launch()` before eframe. Every OLD path goes through `telemetry::signal()`, whose first
line is the consent door: `if !self.shared.on() { return; }`. The launch's start bypassed the door — it enqueued
`Msg::Start` directly — and nothing behind it (`enqueue()`, the sender thread) checks the consent: the door was assumed
to stand before every enqueuer. The orchestrator's temporary test on the product's API (2026-12-24 13:19, Linux) showed
the start leaving at the stored off, at the environment off and without a key; the owner's stand (r13/r13p) showed the
same in the child's journal — the 401 of a key-less build knocking on PostHog.

## Decision 1 — the gate is the same door, taken before anything is set

`started_at_launch()` begins with `if !self.shared.on() { return; }` — the same `on()` every signal takes (the live
choice behind a lock-free read plus the block: the person's stored off, `KINETREN_TELEMETRY=0`, `DO_NOT_TRACK=1`, a
build without a key, or the switch flipped mid-session). The return happens BEFORE `started.swap(true)`: at off the
session never counts as started, so `exit()` keeps silent for it — it already returns on `!s.started` — and a later
`frame()` through `signal()` finds the same closed door. Nothing else in the path changes: the pending-milestones flush
and the language set stay inside the started branch, which off never enters.

## Decision 2 — the four shapes are named by the resolver, not by hand

The test builds the consents through `resolve_consent` — the one table the product uses: a key and nothing stored (on),
the key and the stored "off" (the mirror's word, `stored != Some("off")`), the key and `KINETREN_TELEMETRY=0` (the
environment's block), no key (`Block::NoKey`). Hand-built `Consent` values would let a resolver change slip past the
test. The no-key telemetry is built without `with_key` — the production's empty `api_key` — so the assertion says what
the stand saw: no thread, no body.

## The owner's words

- 2026-10-22 (`docs/user-feedback.md`): consent — «on by default, can be switched off» (opt-out). A switch that does
  not hold at the first event a process sends is not switched off.
- The stop-condition of the order (the orchestrator, 2026-12-24 13:24): if a word of the owner or of the design demands
  `app_started` at ANY consent — stop and ask. None found: the change's own proposal says «without the person's consent
  nothing leaves», its spec says «the launch's start honours "off" exactly as the editor does».

## Risks

- A first-start notice is not affected: the notice is the editor's (the harness app's) path, behind the same `on()`.
- A build without a key now spawns no sender thread at the launch; the editor's path already did not (the checkbox's
  disabled state), so nothing changes for the person.
