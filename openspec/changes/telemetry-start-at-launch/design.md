# Design: telemetry-start-at-launch

## Context

`app_started` and `app_crashed` are both built after the first frame (`Msg::Start` is enqueued from
the first `Signal::Frame`; the crash rides `Signal::CrashReport` at the next start). The owner's
Windows stand of 2026-12-24 lost nine launches invisibly (row 1369). The owner's word «2. а»
(2026-12-24 04:11) and his earlier words frame the change.

## Decision 1 — the launch's start, and the consent before eframe

The install moves to `main.rs` (before `app::run()`, after `journal::install_crash_handler()` and
`kt_prio::install()`): the editor's process installs the telemetry before eframe exists. The consent
at that moment reads THE MIRROR: `Telemetry::at_launch(&journal::data_dir())` — a constructor beside
`for_process` that takes the stored value from the data directory's `telemetry-choice` file instead
of eframe's storage. The mirror is written by the same save that writes the eframe storage
(`app.rs`'s `set_string(STORAGE_KEY, …)` site gains the mirror write) and is the pre-eframe truth.
The env block (`EnvView`) is read as before and blocks regardless. `started` is set at the launch
(`Telemetry::started_at_launch()` enqueues `Msg::Start`), so `app_closed` works for a session that
never showed a window, and the "said once" notice is unaffected.

The `$set` of the launch's start holds the probe's machine facts only: `gather_env(None, None)` —
the screen and GPU values are absent at the launch and their keys are omitted (the allow-list's
shape permits an absent optional key; t4835 holds it). The GPU facts land in `app_first_frame`.

## Decision 2 — the first-frame event is `app_first_frame`

The name: the session's own family (`app_`), the fact stated plainly; the SCHEMA row joins the
closed allow-list, so t837 admits it and nothing outside it. The first `Signal::Frame` stores the
screen as it already does, and the frame handler enqueues `app_first_frame` with the screen and GPU
facts as the event's OWN keys (`screen_scale`, `screen_w`, `screen_h`, `gpu_vendor`, `gpu_name`,
`gpu_type`, `gpu_backend`, `software_render`) — the keys that left `app_started`'s `$set`. Once per
process (the `started` flag already guards). The GPU refusal (`gpu_refused`) is DECLARED in
`app_started`'s row for the change `bad-gpu-is-said` to fill: the launch's start may carry it when
the refusal is known before the send builds (the sender thread builds late), otherwise the key is
absent — the allow-list's shape permits an absent optional key.

## Decision 3 — the supervisor's send (the reviewer's W-A class: the bound IS the check's guard)

`telemetry::send_crash_from_report(report, data, budget) -> bool`: a free function for the
supervisor's process, which holds no `Telemetry`. It checks the build key (`key()`; absent — no
send, t842), the consent mirror (the same file as the launch), reads the report, builds
`crash_from_report`, sets `$session_id` to the crashed session's id when the report holds one, sends
ONE event with `HttpSink::production()` on a thread bounded by `budget` (the exit budget's class),
and on success renames the report to its seen name (`take_crash_report_at`'s target) so the next
start hands over nothing. The supervisor calls it right after `gather`, before the crash window —
the death's moment, as the owner's word says.

## Decision 4 — the owner's two words, both named

- 2026-10-22: "no crash marker on disk", `app_started` after the first frame — the decision that
  made launches before the first frame invisible.
- 2026-12-24 04:11: the word «2. а» — the start at the process launch, the first frame as its own
  event, the crash from the supervisor at the death. The second word replaces the first; the design
  and the row name both with the dates.

## What's new to a person

Nothing visible: the events are anonymous, the Preferences switch and the consent stand, and the
bell's one entry is unaffected. The person's gain: a launch that died before the first frame is now
counted and its crash reported at once.

## The guards this change stands before

- t836 (the pair and the killed session — the start's events extend), t837 (the allow-list — the
  new row and `gpu_refused`), t841 (the exit budget — unchanged), t842 (no key — no send; the
  supervisor's function obeys), t879 (the heartbeat — unchanged), t882 (the crash's place — the
  supervisor's send adds the once-only). t4835 (the launch's start before the frame), t4836
  (`app_first_frame` once, after the start), t4837 (the supervisor's send once, the report renamed),
  t4838 (the allow-list holds with the new row). The live scenario `telemetry.py` counts events by
  names and its docstring says "on the first frame" — updated and re-run (the class of 1349).
- t4117 (the named threads): the supervisor's send spawns a bounded join thread — no new NAMED
  thread or actor; nothing to name.

## Open Questions

None — the owner's word «2. а» decides the shape; the margin and the names are settled here.
