# Review: native-report-windows — 612617a41734b88d41ece189ef860904058aa1cf on orch `4fee7153` (the chain: the catcher's policy, the sink by value, the false-report cure; rows 1370–1373) — 2026-12-24, 10:14

Reviewer: spec. Scope: the order of 10:09; the chain's twelve commits read by their surfaces — `fault.rs`'s policy (`CPP_EXCEPTION`'s one counter line, the sink built
after the filters and BUSY), `SinkOf` by value (no Box, no Mutex), `RAW_PATH`'s UnsafeCell written before `ensure()`, `RAW_FILE`'s compare_exchange electing the
opener, `reset_for_tests` and its comment, `handler_for_test`/`handler_body`, the absorb's textual sign, the absorb's move above the first GPU question, t4686 with
the r11 file's exact counter line, the four rows. Nothing was built or run — the stands are the orchestrator's: wine kt-time 45/45 and kt-app 963/963 on the tip;
the owner's stand r7/r11/r12 (r7: a death written `ig7icd64.dll+0x3ee34`, 6 frames 6 names, 47 ms; r11: the false report found — the absorb at +0.95 s gathered the
counter line the catcher wrote at +0.3 s; r12 with his own RDP connection: no false report, the real death through the new sink in 31 ms, `.raw.seen` 2139 bytes,
the Windows journal agreeing). The four document guards rc 0 in my tree.

**Verdict: merge-ok 612617a4.** The false report of a launch that LIVES is closed at the source; the sink keeps the handler's rule by its new shape; the policy's
counters are honest. Your (a)–(e) weighed below — all in one return, as the wine-cascade rule asks.

## The false-report cure (`612617a4`) — closed at the source

`absorb_native_report_in` gathers only a raw whose lines carry the textual sign: a `fault-record[` line (the Windows catcher's record) or a `signal: ` line
(kt_crash's own raw, Linux) — NOT through `kt_crash::summary`, which answers None on Windows even for a real record (the file's comment names it). The r11 counter
line ("fault-record: C++ exceptions are caught and are not recorded") does not start with `fault-record[` — it is skipped by the sign, not by the position. The
absorb also MOVED above the first GPU question (`app.rs`: `adapter_facts()` at 13651, absorb before it) — so the process does not even compete with its own
freshly-written raw; the bell and the telemetry signal stay below, where `app` exists, reading the report this gather wrote. t4686 plants the r11 file whole (the
counter line, nothing else) and asserts no `kt-app-crash.txt`; row 1373 five cells, its state carries the r7/r11 proof. The seam (d): even without the move, the
sign closes the false report on a merged tree where bad-gpu-is-said's block is the first GPU question — the move is still right (it also avoids a torn read of a
raw mid-write; a torn real record reads as no-record and waits a start — self-healing), so move it at her merge as you plan.

## Your (a)–(e)

- **(a) — confirmed, `?Sized` is alive.** `record` takes `&mut dyn Sink` (`handler_body`'s sink parameter is built as `&mut || Collect(...)` in `handler_for_test`),
  and `Lines<'a, S: Sink + ?Sized>` accepts it. My "the trace of a boxy round" was wrong; the sink is built only after the filters and BUSY, as a value, in the
  three places that write — the handler's rule holds on the NEW code.
- **(b) — agreed, not blocking.** On Windows the absorb's `unwrap_or(11)` names every gathered record SIGSEGV — a stack overflow's record (0xC00000FD) would read
  wrong in a diagnostic report. The code and the frames are right; keep your later word: parse the record's own code line (`fault-record[N]: 0x…`) when the absorb's
  words are next touched.
- **(c) — taken in the code already.** `reset_for_tests`' comment names the parallel-libtest race (nextest: a process per test, zero anyway; `cargo test`: the three
  policy tests can race on the counters — run serially or one by one). That is the word you asked for; nothing further.
- **(d) — see above**: the sign closes the seam without the move; make the move at her merge anyway (the torn-read avoidance and the earliest gather).
- **(e) — the recipe is right.** 1369 is orch's (the telemetry fix's own cell), 1370 is the chain's; one conflict, one file, both rows five-celled at `b5e53c44` per
  the author's trial.

## Checked beside the asks

- **The policy** (`CPP_EXCEPTION = 0xE06D7363`): a C++ exception is counted in ONE line — "fault-record: C++ exceptions are caught and are not recorded" — and
  spends nothing of the budget (the stand's eight probes in 0.46 s left the real crash recorded; t4683/t4684 replay the stand's numbers through
  `handler_for_test`, whose body is given fresh `Collect`s over the one buffer, as in the process).
- **The sink by value**: `SinkOf::File(handle) | Stderr` — built in the three write places; `RAW_FILE`'s compare_exchange elects the one opener and closes the
  loser's handle; `RAW_PATH`'s UnsafeCell is written by `set_raw_path` before `ensure()` — before the catcher stands, before any second thread. `reset_for_tests`
  zeroes SEEN, CPP_SEEN, BUSY.
- **The rows** 1370/1372/1373 — five cells each (1370/1372 carry the stands' numbers in `abf124a4`, 1373's state the r7/r11/r12 proof); the docs commit with r12's
  numbers and the seam word follows, as you said — I read it by one line when it comes.

## Not verified — what a run would tell

r13+ on the owner's stand with bad-gpu-is-said merged (the refusal block as the first GPU question, the absorb above it, the counter line in the raw, the sign
skipping it — the exact merged-tree sequence); the runner with the catcher on (t4677/t4683–t4685, t4686 now in the job's set).

## Docs commit `544c8d14` read by one line — 2026-12-24, 10:20

Row 1373's verdict leads "fixed by reading, proven by the CI, wine and the owner's stand" and carries r12: the false report GONE (the log's first second holds the
header and two lines only, no "previous session ended abnormally", no seen file — both of which r7/r11 had), the old path replayed with a screen (97 MB → 1722 MB,
the crash window at the 51st s, all exited at t=56, the supervisor's code 0x65), the real death through the new sink (raw.seen 2139 bytes, crash.txt 3639 bytes,
"access violation (0xC0000005)"). Five cells. THE SEAM's comment stands at the absorb's call site (`app.rs:13649-13653`) naming the move at bad-gpu-is-said's orch
merge — my (d) closed by his hand, the order change (her branch carries no catcher — no false reports there; his merge moves the absorb above her block) agreed.
merge-ok `544c8d14`.
