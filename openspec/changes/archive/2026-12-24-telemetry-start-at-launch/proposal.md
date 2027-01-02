# Proposal: telemetry-start-at-launch

## Why

The owner's Windows stand of 2026-12-24: three launches of the old build and six of the current one
DIED before the first frame (or ~50 s in), and PostHog held nothing — `telemetry-seq` stood at 2. The
owner's words (02:20): "in posthog you cannot see that I launched, i.e. telemetry fires too late and does
not cover our problem". `app_started` and `app_crashed` are both built after the first frame, so a
launch that never reached a frame was invisible (row 1369). The owner's word on question 2 (04:11):
**«2. a»** — the start event leaves at the process launch; a separate event when the first frame is
shown; the crash is sent by the supervisor at the moment of the editor's death.

## What Changes

- `app_started` leaves at the PROCESS LAUNCH, right after the telemetry is installed (before eframe,
  before the GPU): only the properties known without a window (the build, the OS, the arch, the
  language, `instance_seq`, `instances_running`, `$set`/`$set_once`). The screen properties
  (`pixels_per_point`, the first monitor's size — "from the first frame") and the GPU facts leave
  `app_started` for the new event.
- A new first-frame event `app_first_frame` — when the window is shown; it carries the screen
  properties and the GPU facts. A line in `SCHEMA` (the closed allow-list, t837). The time to the
  first frame is read as the difference of the two events.
- `app_crashed` is sent BY THE SUPERVISOR at the moment of the editor's death: a send function by the
  build key (`KINETREN_POSTHOG_KEY` — no key, no send, t842), time-limited by the exit budget, with
  `crashed_session_id` from the report. The next launch no longer sends the same crash: the report is
  renamed to its seen name by the supervisor (as `take_crash_report_at` already does), and the next
  launch's `Signal::CrashReport` finds nothing. One crash — one event.
- The consent stands: without the person's consent nothing leaves; the block and the first start are
  observed in the supervisor too — the choice is mirrored into the data directory (`telemetry-choice`)
  where both the pre-eframe start and the supervisor read it.
- Heartbeat and `app_closed` are unchanged. A session that started and showed no window is now
  visible: `app_started` without `app_first_frame` is exactly the owner's stand.
- The start event's properties declare a place for the GPU refusal (`gpu_refused`) that the
  bad-GPU refusal change (`bad-gpu-is-said`) fills — the key joins `app_started`'s row now so the
  closed allow-list admits it.

## Capabilities

### Modified

- `telemetry`: "Start, heartbeat and close, and a missing close is the unclean-exit signal" —
  `app_started` at the launch, `app_first_frame` at the window, and a session without a frame is
  visible as `app_started` without `app_first_frame`; "A crash is reported at the next start, by place
  only" — the supervisor sends `app_crashed` at the death and the next start no longer duplicates it;
  "The environment is described in coarse terms" — the probe's screen and GPU facts ride
  `app_first_frame`; "The payload is a closed allow-list per event, keyed by a random install" — the
  `app_first_frame` row and the `gpu_refused` key.

## Impact

- `src/apps/kt-app/src/telemetry.rs` (the launch start, the first-frame event, the SCHEMA rows, the
  supervisor's send), `src/apps/kt-app/src/main.rs` (the install and the start before `app::run`),
  `src/apps/kt-app/src/supervisor.rs` (the send at the death), `src/apps/kt-app/src/app.rs` (the
  choice's mirror into the data directory), the tests of `telemetry.rs` (t4835–t4838; t836, t837,
  t841, t842, t882 stand), `scripts/live/telemetry.py` (the events' order and the docstring), and
  `docs/found-defects.md` (row 1369). What's new to a person: nothing visible — the events are
  anonymous and the Preferences switch stands.
