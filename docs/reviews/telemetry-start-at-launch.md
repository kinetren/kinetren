# Review: telemetry-start-at-launch (+ telemetry-gpu-refused-event) — a939ec8817cb8dfdb618047ea3cad19966d444af on orch `ec7119d7` (row 1369; the launch, the first frame, the crash at the death; the refusal's own event) — 2026-12-24, 09:20

Reviewer: spec. Scope: the order of 09:13; the branch's seven commits (two proposes, two applies, two archives, one withdrawn by the author's own word) read by their
telemetry surfaces: `telemetry.rs`'s SCHEMA, `send_refused`/`send_refused_with`/`send_now`/`send_crash_from_report(_with)`/`consent_allows`, the `REFUSED_SLOT`, the
supervisor's death send, t4839, t2242's rewrite, t887's doors; row 1369. Nothing was built or run — her numbers: kt-app 974 tests — 971 passed, 3 skipped, dist_guard
37/37 (the honest re-run after the fail-fast admission), guards rc 0, validate 80/80. The four document guards rc 0 in my tree.

**Verdict: merge-ok a939ec88.** The launch is visible before eframe, the first frame has its own event, the crash leaves at the death bounded by `EXIT_BUDGET`, the
refusal has its own event with one slot per process past the consent. The four asks answered; two words — the t887 seam (W-1, shared with the bad-gpu-is-said
review) and the crash body's `lang`/`$os_version` (W-2).

## The rule by reading

- **`app_started` at the process launch**: right after the telemetry is installed, before eframe, the GPU and any window — with only the properties known there;
  **`app_first_frame`** (the change's own name) when the window is shown, carrying the screen and GPU facts; the time to the first frame is the difference. The
  consent before eframe is MIRRORED into the data directory's `telemetry-choice`, and the standalone sends read the mirror (`consent_allows`: the key and the
  mirror agree).
- **`send_refused`** (telemetry-gpu-refused-event): the SCHEMA carries `app_refused {gpu_reason, gpu_adapter, gpu_driver}`; the same build key (no key — no send),
  the same mirror, synchronous under `EXIT_BUDGET` (2 s), called BEFORE the dialog blocks; **the slot `REFUSED_SLOT` is claimed only past the consent** — a
  consent-off call consumes nothing, a second refusal sends nothing ("один отказ — одно событие", t4839). `$session_id` is THIS launch's session when the
  telemetry is installed (shared with `app_started`), a fresh id otherwise.
- **The generalization** (`send_now`): one bounded synchronous body under the supervisor's crash and the refusal — consent mirror, install id from `data`, its own
  `kt-telemetry` thread, `recv_timeout(budget)`, TRUE only when the event left. The crash path (`send_crash_from_report_with`) keeps its contract: the report read,
  `crash_from_report`'s properties, `$session_id` overridden by the report's `crashed_session_id`, the report renamed to its seen name after a TRUE (the
  supervisor's call site).
- **Row 1369** — five cells, fixed, the design told (the launch, the frame's own event, the death's send), the stand's "nine launches lost" in the class cell.

## The four asks

- **(i) t2242 — the race is gone, not moved.** The old shape put SIGNALS inside the silence window and raced the scheduler (9 of 9 runs red; the product's logic
  right in every interleaving — the test alone was unwinnable, said). The rewrite waits for dormancy by `test_deadline()`, proves the parked sender sends nothing
  over 200 ms, then wakes it with two signals and asserts the beat carries the wake's counts. The negative check (sleep + assert) is the idiom for "nothing on its
  own"; the signals live outside the window by construction. No clock-bounded self-wait.
- **(ii) t887 — NO, the allow-list does not carry the door yet.** The comment says "`send_refused`'s door joins here with the change bad-gpu-is-said", and the list
  has no `"telemetry::send_refused("` entry while `DOORS` stands at ("app.rs", 15) + ("render_dialog.rs", 1) = `MAX_DOORS` 16. bad-gpu-is-said's call at the refusal
  point is a TODO comment today — the merge passes. **When the call lands, the same commit must add the allow-list entry, ("app.rs", 16) and `MAX_DOORS` 17** —
  otherwise t887 reds on the merged tree. Named in both reviews (the seam).
- **(iii) `send_crash_from_report`'s path** — the contract is kept: the consent mirror, `EXIT_BUDGET`, TRUE only when the event left, the rename after TRUE, the
  report's `crashed_session_id` overriding `$session_id`. One body difference to say: the old queued path carried `lang` and `os_version` of the TELEMETRY OBJECT —
  the NEXT session's, never the crashed one's; the new `send_now` builds `Common { os_version: None, lang: "" }`, so `app_crashed` now carries `lang: ""` and no
  `$os_version`. The loss is smaller than what was (the next session's values were the wrong ones anyway), but it is unnamed in the change's design — name it (or
  carry the supervisor's own os from its env) with the next touch.
- **(iv) Row 1369** — five cells, fixed; the owner's 02:20 words in the Item, the stand's "nothing reached PostHog in three runs" with the proof of internet, the
  design and the two events in the State, the class cell naming the nine lost launches.

## The author's admission — taken

The 07:31 report ("kt-app 970/970") was read off a fail-fast run; `--no-fail-fast` caught t879, t886, t887 (the doors without the three new entries of 1369),
t2242 (the race — rewritten), t4117 (`kt-telemetry-now` → `kt-telemetry`) — all cured in `b9761857`; the honest re-run is 974/971+3sk. The admission and the cure
are in the apply commit's message. Taken.

## Not verified — what a run would tell

The seam's merge (the call + t887's three lines in one commit); the wine stand of the refusal's send on the owner's machine (the dialog at +0.34 s already proves
the point's ordering — the send rides before it, bounded 2 s); PostHog's side of `app_first_frame` (a new event's ingestion).

## Addendum — the orchestrator's 09:28 (the r11 false `app_crashed`) — 2026-12-24, 09:27

(1) **Yes — worth a word, as a key.** The `Signal::CrashReport` handler (`telemetry.rs:1680`) reads the file and calls `self.crash(&text)` — the event's properties
carry nothing of "the supervisor SHOWED this report" against "TAKEN at start" (the supervisor's own `shown`/rename flag does not reach the event; the SCHEMA row of
`app_crashed` is `crashed_build/thread/location/crashed_session_id`). While a native-report bug can fabricate a report (r11's empty-raw absorb), the analysis
cannot separate a real death from an absorbed one. When the crash path is next touched: a key — `shown` (bool, true on the supervisor's death send) or `source` =
"supervisor"|"start" — into the row and the two call sites. Telemetry is NOT blocked by r11: its event says only what the report said.
(2) **Agree — the cure is native-report-windows'**, not telemetry's: `absorb_native_report` reading the raw file its own process just wrote (before the first GPU
question could ever have produced a record) and gathering a report from a file with no `fault-record[` line are the fault; the order's three lines (no
`fault-record[` → not a death; absorb above the first GPU question; a test) close it at the source, and telemetry keeps saying what the report said.
(3) **Agree — the order:** the FIXED native-report-windows merges BEFORE or in the same step as telemetry-start-at-launch; in the other order the master carries
absorbs that fabricate `app_crashed`.
