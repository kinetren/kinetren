# kt-time

> The crate's contracts and mandatory tests — `openspec/specs/{time-model,telemetry}/spec.md`; the reasons for the decisions — `design.md` next to it.

The time model of the whole engine. Zero dependencies (except serde).

## Invariants
- A tick = 1/90000 s, `i64`. All internal time and the entire project format — ticks only. Milliseconds exist only at the UI boundary (`Tick::as_ms`).
- `AUDIO_BURST_TICKS = 1920` — an exact integer; the boundaries of audio bursts are converted one-to-one into sample numbers (test `audio_burst_step_is_exact`). Do not change 90000/48000/1024 separately — they are coordinated.
- `FpsGrid::new` panics on an fps that does not divide 90000 — the frame grid MUST be integer.
- **`test_deadline()` / `TEST_WAIT` are the bound of a test's wait, anywhere in the workspace** (test-stability, t1671). They live here because every crate that tests a wait depends on this one; nothing in a product path may use them.
- **`cost` is the walk meter of builders** (builder-cost-guard, t2061–t2067): a thread-local count of the elements a walk over a whole structure touched (`Cost` rows, append only). A pure function of the project, never a clock; it steers nothing. A new walk over something a project can make long (events, keys, sampled points, placements, reels) adds what it visited, so `kt-engine/tests/build_cost.rs` sees it.
- **`trace` is the structured trace of a run** (structured-telemetry, capability `telemetry`, t2140–t2143):
  typed 64-byte records (`Ev` documents each field), a lock-free ring a thread stores into without a
  lock or an allocation (after its first record, which names the thread), one writer that parks when a
  drain finds nothing, bounded ring files under the data directory. Rules: a new event is APPENDED to
  `Ev` (the numbers are in files) with its fields documented and its row in the change's class walk;
  the audio CALLBACK records nothing (the render thread may); a test's `testing::capture` takes the WHOLE process's records for its window (its lock only keeps
  two captures apart): a test that counts a kind or says "none" over it, or installs a process-wide test setting, starts
  with `own_process!` (kt-app's `alone.rs`, borrowed by `#[path]`) or filters to its own ids, causes or names — `cargo
  test` runs a binary's tests as threads of one process (found-defects 1022); a text record (`push_text`, `machine`,
  `journal`) locks and allocates — never from the render thread's loop; nothing records at rest (a
  hover UI frame must not); a thread that does work for a frame sets `with_cause(frame)`. The questions
  live in `kt-cli trace` (`apps/kt-cli/src/trace_query.rs`), not here.
- **`sched` is the one executor of background work** (one-scheduler, capabilities `media-index`,
  `telemetry`, t2230–t2234): classes in a fixed order, lanes (FIFO, one job at a time; one-shot or a
  pump), a pool of a quarter of the cores (3 to 6) that keeps one worker for `Answer`, pause votes
  (`Vote`, dropped with their owner), tokens, per-class counters, `SchedQueue/Run/Cancel/Pause`
  records. Workers and checkpoints wait on condvars: nothing here may wake on a clock. Std only. A thread
  of its own that looks at `paused()` and parks registers `when_down` (found-defects 915, t3261).
  A reason may pause some classes only: `why::CLOSING` pauses `Visible` (the close's poster runs on `Background`); a
  class asks `class_paused(c)` / `paused_under(c, mask)`, never `paused() != 0` (found-defects 1150, t3641).
- **`rest` is the one statement of rest** (rest-is-said D1, t4117, t4118): a background thread or service holds a
  `rest::Actor`, says `working(why)` when it takes work and its park as the LAST act of its pass. **The park and the
  hand-over are said under the lock of the condition it waits on**: it parks through `Actor::park_wait`/`due_wait` (the
  stretch then waits with the lock released) or kt-engine's `Wake::park_since`/`due_for`, and a producer calls the
  receiver's `Hand::hand(why)` under that lock before the notify (a channel's receiver uses `park_unless` over a count the
  sender raises first). A global "something was handed" let a receiver not yet scheduled read as parked (the review of
  666d2620). An actor is made before its thread is spawned and moved in (a thread not yet registered reads as rest);
  an actor a `Wake` hears (`heard_by`) parks only on that `Wake`, or a notify marks it busy until its next park there.
  A test asks `rest::reached_for` its own actors (a binary's tests share the process), never a flag of the
  program; a quiet window is a `Rest`, a sleep and `still()`.
- **`prio` is the question, not the answer** (deadline-thread-priority D1, D7): a thread that keeps a deadline asks
  `prio::ask(Want::Render)` (the render) or is asked for (`ask_for(Want::Device, tid)`, the sound callback's thread, by the
  thread that opened the device — never inside the callback); a thread with no deadline asks `Want::Background` at its
  start. With no host installed (every test, every offline path) nothing is asked and `Got::Off` comes back. Every answer
  is an `Ev::Priority` record. A new actor names its class in t4117's table, or the test is red.
- **`block` counts blocking calls on the threads that must not wait** (t2235): the UI and the audio
  render thread mark themselves; a call that can stand on the disk or a build opens `wait(kind)`.
- **`work::park_until_work`** parks a watcher until any counter moves; `add` pays one relaxed load
  while nobody is parked (t2241). `timed(w, n, d)` counts `n` of a kind and keeps their time (`times()`), for the kinds whose
  cost is asked as a number — the wand's pass's three (t4810); the other kinds keep none.
- **`shutdown` is every wait of a close** (close-while-busy, t2950): `join`/`wait_until` give up at a
  deadline (`WAIT` 2 s for an owner's drop), leave the thread behind, and write a `Shutdown` record (who,
  how long, left). A new drop that joins a thread or waits for a lane goes through it; never an unbounded
  `join()` on a close path. `left_behind()` is what a forced exit names.
- **The process ends before the native libraries' destructors** (found-defects 784/785, t3600):
  `shutdown::end_before_libraries` (glibc `on_exit`) runs the `before_exit` steps, flushes the trace
  and C's stdio and `_exit`s with the status `exit` was given. Code that loads a native library with
  destructors (a GPU device, FFmpeg, a libva driver, the sound server's client) calls it right after
  the load, once per library: the threads a bounded close leaves behind may still be inside it.
- **`mem` is the memory ledger** (memory-ledger, capability `media-index`, t2290, t2291): a keeper of
  pictures, mixes or device buffers opens an `Account` of its `Tenant` with its BASE (never cut) and
  reports `set(bytes)` (atomics: no lock, any thread). Growth above the bases is granted from ONE
  budget, half of (available + growth held), in `GROWING`'s order — the kept final mix
  (loop-keeps-its-lap), kept composites, stream history, decoded frames; unknown memory or a live `Claim` (an export) grants nothing. A grant that shrinks
  calls the kind's `on_shrink` hooks after the lock and never for the kind that asked: a keeper asks
  under its own lock, and its hook takes it. A sizing runs only when a want or a claim changes, and
  records `mem_budget`/`mem_grant` only when something moved. A new cache that holds pictures, mixes
  or device buffers opens an account; one that can use more than its base asks a want.
  `Ledger::sample` (frames-cache-growth, t2395) writes `mem_sample` (the process's resident memory by
  the host's `set_resident_probe`) and `mem_used` per tenant only for what moved by a MB; the caller
  samples once per BUSY second (the app's load watch, `kt-cli preview`), never at rest.
- **`fault` is the process's own record of a native death** (found-defects 860, t4676–t4678, t4680): behind
  `KT_FAULT_RECORD` — the CI job `windows-test` sets it — a vectored handler, first in the dispatcher's list, writes to
  stderr what it sees of a fatal exception (the code; the address in its module with the function's start; the kind of
  an access violation; the thread's name and its COM apartment; the job's limits; up to 64 frames from the faulting
  one; the names — a DLL's exports, the executable's functions from its own file's symbol table) and returns
  `EXCEPTION_CONTINUE_SEARCH`: nothing is swallowed. It allocates nothing and takes no lock of ours — a crashed thread
  may hold either; a watchdog ends the process if the handler stands for 20 s (its thread stands in t4117's
  `NOT_ACTORS`); at most 8 records a process. Without the variable: one read of it per process and one atomic load
  per actor (`Actor::new` calls `fault::ensure`; `Actor::rest` gives the thread its name at its first park). A
  thread's name does not wait for a park: **a thread that may end before its first park names itself at its start
  with `Actor::name_here`** (kt-app's `audio-output`, whose first life under wine was 27 ms; t4680) — the first name
  of a thread stands, and an actor made on a thread names nobody there (rest-is-said D1 makes most actors on the
  thread that spawns them). Its FFI half is Windows alone, the text is portable; a prototype of its
  FFI block is taken from mingw's `winnt.h` of the build container, never from memory (`RtlVirtualUnwind` has eight
  parameters).
- **`apartment` is the COM apartment of a thread of ours that calls cpal** (found-defects 1216, t4679, t4681;
  Windows alone — on the other systems not a line of it compiles): `apartment::join()` on kt-app's `audio-output`
  thread, before its first call to cpal, joins the multithreaded apartment and is paired with no `CoUninitialize`.
  cpal 0.16.0 asks a single-threaded apartment at its first call on a thread and tears it down at the thread's end,
  while its device enumerator — a static of the process — stays; after our join cpal gets `RPC_E_CHANGED_MODE`,
  an error it keeps, so nothing is torn down there, and each output thread has an apartment when it asks the
  static. **An anchor holds the apartment:** the first `join()` of the process starts one thread, `com-anchor` — an
  actor that parks at once, for the process's life — which joins before the first thread of ours does (the first
  `join()` waits for its answer, 2 s at most) and never leaves; `anchor()` says what its call answered, and the
  trace's `DEVICE_APARTMENT` carries it in `c`. The documentation of COM promises nothing about an apartment whose
  last thread ended without `CoUninitialize` (MS Learn, 2026-12-23: "Multithreaded Apartments", "Processes,
  Threads, and Apartments", `CoInitializeEx`, `CoUninitialize`), and the enumerator's apartment is made to live as
  long as the enumerator. The FFI is by hand (`ole32`), no dependency.
  The proof of the death's end is the CI's alone: under wine the same sequence is green with and without the join.
- Negative ticks are valid (floor semantics via `div_euclid`) — indexing down to zero relies on them.
- **Subtlety**: the 48 kHz frames ↔ ticks are mutually exact only for frames that are multiples of 8 (ticks that are multiples of 15): `from_audio_frames(f).to_audio_frames() == f` ⇔ `f % 8 == 0`. Clip boundaries live in ticks; the engine floors them into frames once (kt-engine::AudioRenderer). In tests that set clip boundaries in frames, use multiples of 8 — otherwise the seam would drift by 1 sample (see tests/audio_engine.rs).

## Must not
- Add float time to the public API (except explicit `*_secs_f64` for UI/debugging).
- Add dependencies.

## The Windows GNU `round` (windows-build)
- `src/libm_fix.rs` (only `cfg(all(windows, target_env = "gnu"))`) defines `round`/`roundf`:
  mingw's own return 1 for `round(0.49999999999999994)`, and every `.round()` of the CPU
  reference went through them. kt-time is in every binary, so the linker takes these first.
  Do not move the module to a crate that some binary does not link.
