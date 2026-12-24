# Tasks

## 1. The launch's start

- [ ] 1.1 `Telemetry::at_launch(data)` beside `for_process`: the consent from the data directory's `telemetry-choice` mirror; `Telemetry::started_at_launch()` enqueues `Msg::Start` and sets `started`; `start_body` at the launch runs `gather_env(None, None)` — verify: t4835 red before (the temporary patch of the launch call in main.rs), green after
- [ ] 1.2 The install and the launch call in `src/apps/kt-app/src/main.rs` before `app::run()`; the eframe-side install at `app.rs:13725` keeps the value updates only — verify: t4835
- [ ] 1.3 The choice's mirror: the save at `app.rs` (`set_string(STORAGE_KEY, …)`) writes the data directory's `telemetry-choice` — verify: the mirror file exists after a switch

## 2. The first-frame event

- [ ] 2.1 The SCHEMA row `app_first_frame` (the screen and GPU keys) and `gpu_refused` in `app_started`'s row — verify: t837 green, t4838 green
- [ ] 2.2 The first `Signal::Frame` enqueues `app_first_frame` with the screen and GPU facts as its own keys, once per process — verify: t4836

## 3. The supervisor's send

- [ ] 3.1 `telemetry::send_crash_from_report(report, data, budget)`: the key, the consent mirror, `crash_from_report`, the crashed session's `$session_id`, the bounded send, the rename to the seen name — verify: t4837 red before (the temporary patch of the rename and the send), green after
- [ ] 3.2 The supervisor calls it after `gather`, before the crash window — verify: t4837's once-only half

## 4. The registry and the delivery

- [ ] 4.1 Row 1369 → fixed in `docs/found-defects.md` (five cells; the design and the proof)
- [ ] 4.2 `scripts/live/telemetry.py`: the events' order and the docstring updated; the scenario re-run — verify: the live run green, the events' order holds
- [ ] 4.3 kt-app whole on the change's tree (heavy.sh + the lock) — the numbers into the report
- [ ] 4.4 `src/scripts/finish.sh` (rebuilds kt-app/kt-cli, version in the report)
