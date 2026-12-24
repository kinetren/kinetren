# Tasks

## 1. The event and its row

- [ ] 1.1 The SCHEMA row `("app_refused", &["gpu_reason", "gpu_adapter", "gpu_driver"])`; `app_started`'s row returns to `$set`, `$set_once`, `instance_seq`, `instances_running` (the intermediate commit `b70070de` superseded) — verify: t837 green with `real_props("app_refused")`
- [ ] 1.2 The delta synced into `openspec/specs/telemetry/spec.md` at the archive; validate strict green

## 2. The send function

- [ ] 2.1 `send_now(event, props, session, data, budget, key, sink)` — the generalization of `send_crash_from_report_with`'s body; the crash send calls it — verify: t4837 stays green
- [ ] 2.2 `pub fn send_refused(reason, adapter, driver) -> bool`: the build key, the consent mirror, the production sink, the exit budget, the session from the installed telemetry (a fresh UUID v7 when none) — verify: t4839 red before (compile-red: the functions and the accessor did not exist), green after
- [ ] 2.3 The once-slot past the consent: a second call in one process sends nothing — verify: t4839's second call

## 3. The proof

- [ ] 3.1 t4839: the refusal leaves exactly once; its own keys are exactly `gpu_reason`/`gpu_adapter`/`gpu_driver`; `$session_id` equals the installed telemetry's session; without the consent or without the key — nothing — verify: red before, green after
- [ ] 3.2 t837's comment: one sentence on why the check is a subset, not an equality — verify: the comment in the test
- [ ] 3.3 Row 1369's State: the bad-card refusal is visible as the `app_refused` event sent by `bad-gpu-is-said`; kt-app whole anew — verify: the row, the numbers in the report

## 4. The delivery

- [ ] 4.1 Guards (kt-cli dist_guard) and validate — separate commands, rc=0
- [ ] 4.2 The shas to the orchestrator → the reviewer → the merge; then `bad-gpu-is-said` replaces `set_gpu_mark` with `send_refused`
