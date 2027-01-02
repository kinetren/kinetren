# Spec Delta

## MODIFIED Requirements

### Requirement: Start, heartbeat and close, and a missing close is the unclean-exit signal

The GUI SHALL send `app_started` once per process, AT THE PROCESS LAUNCH — right after the telemetry
is installed, before eframe, the GPU and any window — with only the properties known there: the
build, the OS, the arch, the language, `instance_seq`, `instances_running`, `$set` and `$set_once`.
The person's telemetry choice SHALL be read from the data directory's `telemetry-choice` mirror (the
same value the editor's storage holds), and the launch's start SHALL stand BEHIND THE SAME CONSENT
DOOR every `signal()` takes: when the consent is off — the person's stored "off", the environment's
`KINETREN_TELEMETRY=0` or `DO_NOT_TRACK=1`, or a build without a project key — the launch's start
SHALL set nothing and spawn no sender thread; the session stays unstarted, so its `app_closed` never
leaves (owner, 2026-10-22: consent «on by default, can be switched off»; found-defects 1375: the
start left past the door and a key-less build knocked on PostHog at every start).

The GUI SHALL send `app_first_frame` ONCE per process, when the window is shown (the first frame):
it SHALL carry the properties that are known only then — the screen (`screen_scale`, `screen_w`,
`screen_h`) and the GPU facts (`gpu_vendor`, `gpu_name`, `gpu_type`, `gpu_backend`,
`software_render`) — and nothing else. The time from the launch to the first frame SHALL be read as
the difference of the two events.

`app_closed` SHALL leave from `on_exit` with `duration_s` — whole seconds since process start
(`std::time::Instant`, not wall clock) — and the session's final activity counters. Between the start
and the close the sender thread SHALL send `app_heartbeat` every 5 minutes with the cumulative
counters and `uptime_s`, but ONLY when a counter changed since the previous heartbeat (an idle
program sends nothing). All events of one run SHALL carry the same `$session_id`. The program MUST
NOT write an "alive" marker for telemetry: a session whose `app_closed` never arrived did not close
cleanly (owner, 2026-10-22); its last heartbeat bounds how long it ran. A session that carries
`app_started` without `app_first_frame` DID run and never showed a window — exactly the stand of
2026-12-24 (row 1369). `kt-cli` SHALL send nothing.
A start the program refuses SHALL be its OWN dictionary event `app_refused` with the properties
`gpu_reason`, `gpu_adapter` and `gpu_driver` (e.g. `"no DirectX 12 or Vulkan"`, the card's name,
its driver's version or `"unknown"`) — the event's row and the send function `send_refused`
belong to `telemetry-start-at-launch`; the refusal's door in bad-gpu-is-said calls the function
at the refusal point, after the journal lines and before the dialog. A start that died before
its first frame SHALL still be visible in PostHog (the owner's stand words of 02:20: "in posthog
the launches that died before the window appeared are not visible"). The consent gate does not change:
without it nothing is sent.

Why: the owner asked for launches, time in the program and clean closes (2026-10-22), then for what
a session was spent on (2026-10-28), and on 2026-12-24 (word «2. a», 04:11) — for the launch to be
VISIBLE even when the program died before the first frame: his Windows stand lost three old-build
and six current-build launches with nothing in PostHog (row 1369). The 2026-10-22 decision —
`app_started` after the first frame, "no crash marker on disk" — is replaced by this word. The
visibility never outranked the consent: a launch that the person switched off is not invisible to
PostHog, it is NOT SENT (row 1375, the same day).

#### Scenario: The start leaves before the first frame
- **WHEN** a `Telemetry` built with a recording sink is started at the launch (the launch call,
  no frame reported), and nothing else happens
- **THEN** the sink holds exactly `app_started` as the first event, with the launch's own keys and
  no screen or GPU values inside `$set`
- **TEST** t4835 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The start stands behind the consent, all four shapes
- **WHEN** `started_at_launch()` is called on four telemetries built by the resolver's own table —
  a key and nothing stored (on); the key and the mirror's stored "off"; the key and
  `KINETREN_TELEMETRY=0`; no key at all — and then a frame is reported and `exit()` runs on each of
  the refused ones
- **THEN** only the consented one spawns the sender thread and sends `app_started`; the three
  refused ones hold no thread, no events, and the frame and the exit add nothing
- **TEST** t4840 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The first frame adds exactly one event after the start
- **WHEN** the launch's start is reported and then the first frame with the screen and the GPU facts
  (twice — the second frame changes nothing)
- **THEN** the sink holds `app_started`, then exactly one `app_first_frame` with the screen and the
  GPU facts, both with the same `$session_id`
- **TEST** t4836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: A killed launch without a frame is visible
- **WHEN** the launch's start is reported and the `Telemetry` value is dropped without `on_exit` and
  without a frame (the stand of 2026-12-24: the program died before the first frame)
- **THEN** the sink holds exactly `app_started` — the launch is visible without a window
- **TEST** t4835 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: One run produces exactly the pair, linked by the session id
- **WHEN** a `Telemetry` built with a recording sink is started at the launch, the first frame is
  reported twice, nothing is counted, and the app exits after a simulated 125.6 s
- **THEN** the sink holds `app_started`, `app_first_frame`, `app_closed` in that order, all with the
  same `$session_id`, `app_closed.duration_s == 125`, and a second `on_exit` call sends nothing
- **TEST** t836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: A killed session sends only the start
- **WHEN** the session is started and the `Telemetry` value is dropped without `on_exit`
  (the path of a panic unwind, `*self = app` on File → New, or a kill)
- **THEN** the sink holds only the start's events (`app_started`, `app_first_frame` if the frame was
  reported); `Drop` sends nothing
- **TEST** t836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The heartbeat speaks only after activity
- **WHEN** with a fake clock the session runs 17 minutes: one import at minute 1, playback of
  40 s at minute 7, nothing after minute 8; then it exits
- **THEN** exactly two `app_heartbeat` events arrive (minutes 5 and 10) with cumulative
  counters (`media_imported.video == 1`, then also `playback_s == 40`), none at minute 15,
  and `app_closed` carries the same final counters; the heartbeat timer lives on the sender
  thread and never requests a repaint
- **TEST** t879 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The start names the GPU's refusal, the card and the driver
- **WHEN** a refused start behind a recording sink
- **THEN** the `app_refused` event's payload carries `gpu_reason == "no DirectX 12 or Vulkan"`, `gpu_adapter == "Intel HD Graphics 4000"` and `gpu_driver == "10.18.10.4252"`, and nothing of the person's paths or machine
- **TEST** t4937 (`src/apps/kt-app/src/telemetry.rs`)


