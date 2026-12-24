# Review: telemetry-launch-consent-gate — f161a377 on orch `b5e53c44` (the launch's start behind the consent door; my 13:24 miss cured; row 1373) — 2026-12-24, 18:12

Reviewer: spec. Scope: the order's item 1; the three commits read whole (`b1e78d27` the change, `065514c1` the gate + t4840, `f161a377` the archive — the specs synced,
the main spec's telemetry carries the door). The launch path's every telemetry entry walked at the tip. Nothing was built or run — her numbers: kt-app whole
`--no-fail-fast` green with t4840 in it; the four states proven through `resolve_consent` and through the new door. The four document guards rc 0 in my tree.

**Verdict: merge-ok f161a377.** The gate is the same door `signal()` takes, placed BEFORE `started.swap(true)`, and t4840 is the four-consent-state test of the NEW
DOOR that my 13:24 ask wanted — thread_spawned false, no events, and a frame + a signal + `exit()` after the refusal shapes add nothing. The line-number move
(1373 → 1375 by fx-graph's `612617a4`) noted; the sha with the new number read by one line when it comes.

## The gate and the launch path's entries

- **The gate** (`telemetry.rs:1508-1512`): `if !s.on() { return; }` — `Shared::on()` is `consent.block.is_none() && choice.load(...)` (`:1380`), the same door every
  `signal()` takes — and it stands BEFORE `started.swap(true)`: on an opt-out nothing is set, the session stays unstarted, and `exit()` keeps silent for it (t4840's
  refusal shapes assert a frame, a signal and `exit()` after them add nothing — the started flag never went up).
- **The launch path walked entry by entry** (`main.rs:175-177` + the refusal path): `Telemetry::at_launch(&data_dir())` — construction only (resolve_consent →
  the object; no send); `started_at_launch()` — gated now; `telemetry::install(t)` — installs the object globally, spawns nothing on an opt-out (t4840's
  `thread_spawned == false`); the refusal path's `send_refused(...)` — its own door twice (`consent_allows` in `send_refused_with`, again in `send_now`: the key and
  the mirror must agree, the block none and on — the same semantic as `on()`), claimed only past it (`REFUSED_SLOT` after the door); `tele_journal::record(Run, …)`
  — the LOCAL journal (a file in the data dir, no key, no network), whose rules live in the telemetry-journal capability — and on a refused start it is a **no-op**
  (`current()` is None: `install()` never ran), so the refusal's line there is silently LOST — said as a word below, not a bypass of this door.
- **The four states** — on / stored off (`Some("off")`) / env off (`KINETREN_TELEMETRY=0` → block) / no key (`Block::NoKey`) — asserted through `resolve_consent`
  itself (the mapping) and through the door (the recording sink holds exactly one `app_started` on on; zero events, no thread, and a frame + a signal + an `exit()`
  after each refusal shape).

## Words

- **W-1.** t4840's refusal shapes build the object with `Telemetry::new(c, "install-id-t4840".into(), …)` and assert `thread_spawned == false` — the strongest form.
  One gap the test cannot cover by construction: on an opt-out `started_at_launch` returns BEFORE `install(t)` — but `install(t)` runs anyway in `main.rs:177` (the
  object goes global, the sender thread never spawned). Correct as built (a global without a thread sends nothing); one sentence in the method's doc ("the object is
  still installed; without consent it has no thread and receives no events") would spare the next reader the question.
- **W-2.** The tele_journal no-op on a refused start (above): the refusal is invisible in the TELE journal (visible in `kt-app.log`, `tele_journal`'s own file is
  never created, and PostHog's `app_refused`). Whether a refused launch owes the TELE journal a line is the design's call (the change telemetry-start-at-launch's
  decision 1 named the mirror for exactly this "readable where eframe's storage is not" reason) — name it or move `tele_journal::install()` above the refusal
  block, with the next touch.
- The opt-out machine still RUNS the editor: after the gate, `signal()`'s own door returns at every touch, `exit()` stays silent, and `app_closed`/heartbeat never
  leave — the runtime-enable question (a mid-session flip of the mirror) is unchanged by this commit and out of its scope.

## Not verified — what a run would tell

The stand (a real opt-out launch on Windows — the journal shows no `app_started` body, no 401) — the owner's machine is the proof; the wine cascade on the tip is
the orchestrator's.

## Re-check — the renumbering `72c7b7df` (merged as orch `0d91cfd5`) — 2026-12-24, 18:30

**merge-ok `72c7b7df`.** Verified by my own diff against its parent `f161a377`: six files, ten insertions/ten deletions, every changed line is 1373 → 1375 (the row,
the archived proposal/spec/tasks, the main spec, the doc comments in telemetry.rs), zero other changed lines — the pure renumbering, as the orchestrator's script
said. His correction of 18:27 taken into the stand plan: the stand build has NO key (stand-probe.sh passes `KT_VERSION_FULL` alone; the "401" line came from the
ungated launch with an empty key — his wine run without the key shows the same), so the gated tree on the stand runs with NO telemetry thread at all. The
discriminator when the stand returns: the gated build without a key — the refusal with no telemetry; and a build with a thrown-in key — the thread alive. If only
the second dies, the thread/fmt is the culprit and it is a defect of the RELEASE build too (the key and the thread exist there). The r13v frames remain decisive.
