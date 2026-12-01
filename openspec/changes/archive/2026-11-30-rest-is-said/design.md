# Design: rest-is-said

## Context: what each row shows (read, not run)

- **961, t2140 — the cause is in the code, not in the machine.** `trace::flush` (`trace.rs:1326`) waits `FLUSH_LIMIT`, 2 s, for
  the writer and then returns the same `()` as when it succeeded. The writer creates a directory, prunes and writes files
  (`Writer::open`); t2140 and t2142 ran in two processes of one run and both took ~9.8 s, so what they shared is the disk. A
  writer that stands 2 s in one file call leaves t2140 reading a file without its records, and it asserts 300 of them. Proof
  for the executor, no load needed: `testing::pause_writer` held 3 s around the flush makes the present t2140 red every run
  (not proved here that it WAS this: the message is lost).
- **966, t2044, fixed** in `durable-moment-key`: `BenchOptions.first_shown_by` plays on past `loop_for` until a frame was shown, up to the
  guard. It was M2: 600 display moments were handed out in the 10 s and none was complete.
- **293, 424, t2044's second assertion** ("every decoded frame is read before the cache drops it"): not explained by any shape.
  It stays open, with D5's evidence to read.
- **967, 950, 828 (b), 958 (`idle`), 961 (t2142)**: `closes` is counted inside the closing pass, the pump is idle by its processor
  share, a counter moves when a segment is committed, a job moves its counter when it ENDS. All M1. 967 is fixed in `durable-moment-key`: `audio_out.rs`'s `parked` settles first, so every test there has it. `settled` itself is
  "no pass over 100 ms", a threshold of the same race with a wider margin; D1's answer replaces it, and the tests do not change.
- **969 (t3842), fixed there too, is M1 in the PRODUCT**: the window took its height from the frame it opened in, and the list came a frame
  later. A person sees the same thing; the cure was the grace every opening gives its media. Nothing here replaces it.
- **958, `node_graph` and `datamosh`**: "not analysed" and the runs' dumps are gone. Their steps are gestures (Viewer, the FX window), so
  M3 is a guess. Nothing is designed for them; D1 and D5 make the next red readable.
- **825, 827**: cured by taking both durations in one window. The rule is in `distribution` already. 374 and 375 (device time
  of a software rasterizer) wait for the same cure and are not this change.

## D1. `kt_time::rest`: one statement of rest

`rest::Actor::new(name)` registers a thread or a service; it holds one atomic: `Working`, `Parked`, `Due(at)` (parked with a timed
wake that will do designed work, as the output thread's `PAUSE_CHECK`). A global `EPOCH` moves on every change to
`Working` and on every hand-over of work (`Wake::notify`, `Lane::post`/`kick`, a `DecodeRequest` submitted, `ring` push of the
trace). `Parked` is written by the actor as its last act before it blocks, after every flag and counter of the pass; a
hand-over that lands between the two moves `EPOCH`, so the rest is not believed.

- `rest::busy() -> Vec<Busy { name, state, since }>`; `rest::reached(deadline) -> Result<Rest, Vec<Busy>>`: no actor `Working` or
  `Due`, and `EPOCH` equal before and after the look. `Rest { epoch }`; `rest.still() -> Result<(), Vec<Woke { name, at }>>`: nothing
  moved since, or who did (each actor keeps the time and cause of its last wake).
- **A quiet window is `Rest` + a sleep + `still()`.** The sleep's length is then a claim about the program only ("nothing
  in 300 ms"), never about when the program got there. The sleep stays: a timer nobody registered is found by it.
- Actors: the scheduler (one, from `Stats`: running, waiting, pump due; its lanes `render-cache-restore`, `render-cache-close` with it), `source-copies`, `prefetch`, `engine-build`, `audio-render`, `audio-output`, each
  `MediaWorker`, the compose queue, `render-cache` and its reader, the compute host's walk, `pipeline-warm`, the trace
  writer (its own atomic, outside `EPOCH`: recording is not work), `geom-dump`, `load-watch` (excluded by name: its second is
  its design, and it records nothing at rest).
- Cost: one relaxed store and one fetch-add per park and wake, on threads that just took a lock or a syscall. The
  audio render thread parks as today; the cpal callback registers nothing.
- The kt-app dump gains `"rest": ["render-cache", …]` (empty: at rest). `idle.wait_quiet` asks it first, then keeps its
  counters and processor share as the check that nothing unregistered runs. `sound_paused`, `rc_settled`, `posters_busy`,
  `analysis` stay for the scenarios that ask one of them by name.

Rejected: *a longer quiet before every window* (moves the threshold of the same race); *reading the threads' state in
`/proc`* (t2142 does: Linux only, and a thread asleep in a disk call is `D` or `S` like a parked one); *a virtual clock for the whole
engine* (the decoder, the device and the disk do not run on it).

### D1, as reviewed (spec-engine, 666d2620)

- **A hand-over is addressed.** `handed()` (a global count) is gone: a receiver the system had not yet scheduled stayed
  parked, and `reached` returned with work pending. The producer marks the receiver working through its `Hand`, under the
  lock of the condition the receiver waits on, and the receiver says its park under the same lock (`park_wait`,
  `Wake::park_since`); the scheduler's queue is an actor of its own (`sched-queue`), working while a runnable lane waits
  for a worker; the render cache's reader counts the asks it has not taken (`park_unless`). Rejected: a hand count the
  park compares (a hand-over seen by the pass before its park left the actor working for good).
- **A test asks its own actors** (`reached_for`, a `Rest` holding slots, not names): two players' "audio-output" shared a
  name in one `cargo test` process.
- **The stretch never sleeps under a lock**: a park under a lock waits the stretch on its condvar with the lock released.
- **What the stretch shows, as run**: a reading that takes a flag for the thread's rest (it asks the rest right after the
  flag) is red every run. A window counted by passes from a flag is NOT: the pass after the flag begins at once and the
  stretch delays only the park after it (finding 4); such readings are cured by asking the rest, not shown by the
  stretch. t4120's former reading is the first kind.
- **The prerender's "answered without the frame" needs idle decoders**: a stream moment's history decodes frames its
  layers do not name, and its compose is short while they come (t3635).

## D2. A wait that gives up says it

`trace::flush() -> bool`, `#[must_use]`: `false` at `FLUSH_LIMIT` (the product's callers, the exit and a crash, print it into
their own line). `trace::testing::flush()` waits to `test_deadline()` and panics naming the writer's state and what is
unwritten; the seven test callers use it. `Lane::wait_idle` and `rest::reached` are `#[must_use]`. `preview_bench`'s "a start that never
sounds" exit sets `BenchReport.gave_up = Some(why)`; a test asserts it is `None`.

## D3. A bench that gives up says so

What was designed here (`End::Shown(n)`) is built in its smaller form, and the smaller form is enough: t2044 asks whether the loop comes to show,
`first_shown_by` waits for that, and the bounds on what the decoder did are counts. `loop_for` stays the length of a measurement. Left:
- `play_range` has an end that is neither: "a start that never sounds does not hold the bench forever" (60 s past the window). It sets
  `BenchReport.gave_up = Some(why)` with `rest::busy()`; every test that reads a report asserts `None` first. Without it a starved run reads as a played one.
- The other two users of `loop_for`, read: `player_dynamic.rs:667` (6 s) waits for the kept mix to replay BEFORE it swaps the
  source, then judges the last half second of the six: at a load where the swap comes late, the tail is not the new source's. Its
  wait becomes the condition of the bench's end: `stop_when: Option<Arc<AtomicBool>>`, raised by the swapping thread a second of PLAYED
  sound after the swap (the output clock's frames, not the wall). `mix_player.rs:120` (8 s) paces its edits by four sleeps of 400 ms
  and judges counts that "no lap after the second renders": a claim that holds for any length; what is asked of the
  length is one covered lap after the edits, the same `stop_when`.

## D4. The stretch: M1 found at once

`KT_REST_STRETCH_MS=n` (read once, 0 by default; any build): an actor sleeps `n` ms right before it writes `Parked` or `Due`, that is
after every flag of its pass. A test that opens its window at a flag then measures the stretched pass and is red every
run; one that asks `rest::reached` is green at any `n`. `scripts/finish.sh` does not run it; `make test-stretch` does (n = 400), and the
executor's report lists what it found. A test of a person-facing bound (t1671's list) is exempt by name.

## D5. A red keeps its evidence

- `.config/nextest.toml`: `[profile.default.junit] path = "junit.xml"` with failure output stored. nextest overwrites it every run,
  so `scripts/finish.sh` copies it to `target/reds/<date>-<commit>.xml` when the run is red and prints each failed test's last
  assertion in its summary; `scripts/red.sh` (one line) does the same copy after a hand run, and the executors'
  rule in `docs/orchestrator.md` names it: copy before the rerun.
- A test that gives up prints the load average, `rest::busy()` and the machine's available memory (one helper,
  `kt_time::testing::context()`, used by `test_deadline`'s waits in `rest`, D2 and D3).
- Live: a step that fails writes the dump's `rest` and the last 200 lines of the stand's log beside the screenshot.

## D6. Row 960: the near part waits for a frame

`prefetch_loop` (`player.rs`): while `stream_pending` a paused preview passes every 100 ms, whatever arrives. The far part has
the rule (`far_walk_again`); the near part gets it in the form that suits a pause, with a wake instead of a clock:
1. A paused pass that left the near part pending, walked no position and saw no frame inserted since the pass before is
   STALLED.
2. Before it parks it arms `cache.on_next_insert` (idle-cpu) with the loop's `wake`, then reads `video_inserted` again; moved:
   it passes at once (the insert fell before the arming).
3. It parks by `wake.wait_since(seen)`, no clock. The next frame wakes it; so do a play, a seek, an edit, a quality, a
   replaced source, as today.
`on_next_insert` holds ONE waiter and the app's paused preview uses it (`app.rs`): it becomes a list with a key
(`"preview"`, `"prefetch"`, `"prerender"`), each key replacing its own.
A decoder that is slow is not stalled for long: each frame it lands is a wake. A source that never answers costs the
passes until the requests are out, then none. While playing nothing changes (a pass every 100 ms).

## D9. Row 839, and the same shape in the product: a moment given up by a clock

t3833 took 239 s in a full run and 19 s in a small one. Nothing in the test is slow, and its waits are by condition (`test_deadline`). What load multiplies by SECONDS stands in the program it waits for:
`render_cache.rs` `one()` composes a moment once its layers are cached; with nothing inserted and no position walked for three seconds it answers `Incomplete`, and the third answer puts the moment into `done`
"for this state". Nine seconds a moment, for a source that answers late, and then the moment is never prepared until an edit, a quality or a replaced source. 239 − 19 s is twenty-four such moments. **Read, not proved that it was this**: the
trace of that run is gone; the proof asks no load (task 4.0): a source held ten seconds behind its gate gives an `ABANDON`/`INCOMPLETE` record and a moment that is never written, today.

The fix of row 980 read the same 239 s otherwise: the first player walks on to the project's end while the test lets it (it now rests the prerender before the drop). 4.0 tells the two apart; this decision does not hang on it.

It is M2 in the PRODUCT: a loaded machine, a NAS, a disk asleep answer late, not never, and the tier quietly keeps nothing of what they hold. The three seconds stand for "the source will not answer", which the worker knows:
1. `one()` asks the moment's keys ONCE, then waits while any of them is queued or in flight (`MediaWorker::outstanding(keys)`, over the queue and `in_flight`): no clock ends that wait; the check (input, Play, an export, the close) does.
   It parks on `on_next_insert("prerender")` and on `rc.wake` (`note_input` notifies while `busy` is up; at rest it stays the atomic it is), with a bound of 250 ms only as the check's own step: 4 a second while a request is out, where today's 4 ms sleep makes 250.
2. Nothing outstanding and the frame not there: the source ANSWERED without it. Asked once more; a second answer without it is `Incomplete` (three times → `done`, as today).
3. The same for a stream history: it waits while a position walked or a needed frame is outstanding.

## D7. The class walk: where else the program or a test is anchored to something else

| Place | Shape | Here |
|---|---|---|
| `trace::flush` in tests (7) | M2 | D2 |
| `preview_bench` ends (3 tests) | M2 | t2044 built; D3 for the other two and for the report |
| t3842's list and any window sized by an answer that comes a frame late (969) | M1 in the product | fixed where found (`media_grace`); the class walk of it is that fix's |
| live starts: an unmapped window that drew ten frames and rested (830, 954) | not this class: the program is at rest, its window is not on the screen | features-slow has it |
| live `close_busy`: 15 s with no processor work (831) | the program waits for something unnamed | D1 names it: `rest::busy()` in the close's trace would have said which actor; mosh-sharp has the row |
| `audio_out` tests (`parked`, 5 users) | M1 | D1 |
| kt-time `sched/tests.rs` t2230 (rows 373, 650) | M1: the order of two threads' pushes is asserted; kicks race the pump | D1's stretch shows it; the cure is the scheduler's own start order (`SchedStart` records), no rest |
| kt-engine `render_cache.rs` tests (14 sleeps), `render_ahead.rs` (9), `player_dynamic.rs` (18) | M1, M3 candidates | D4 says which |
| kt-app `layout_tests.rs` (46 sleeps) | harness frames, mostly; M3 candidates | D4; `h.run_steps` where the sleep is a wait |
| `decode_storm.rs` t2414, t2459 (row 772) | a cold start EXPECTED to be incomplete: on a loaded machine the history may be whole before the first look | t2459's guard asserts the scene, so a red is the scene, not the code; the source's gate (`Gate`, t2041) holds the decoder until the first composite: the test no longer races |
| live `wait_quiet` (idle, gpu_record, render_cache) | M1 | D1 |
| live gestures (M3: 783, 817, 254) | cured one by one by publishing `double_click_s`, input marks | unchanged |
| exit and close waits (`shutdown::WAIT`) | bounded on purpose, and they record `left_behind` | unchanged: they already say it |
| product waits that give up: `first_callback` (1 s), `close` (`recv_timeout` 2 s, `audio_out.rs`) | M2 in the product: a ring not handed back becomes `None` and the next Play reports it | unchanged, reported at the next Play |
| `render_cache.rs` `one()` (839): three seconds without a frame is "will not answer", three times is "never for this state" | M2 in the product | D9 |
| t3201, t3600 (975): the store's index before the record; 836 (t2144): a span in flight is no new request | M1 | cured where found; D1's `Parked` is written after both |
| `render-cache-restore` (gpu-waits-named): the displayed frame waits 250 ms / 2 s for the disk | M2 in the product, on purpose | unchanged: it records `FrameWait` DISK and goes on composing |
| `source-copies` (persistent-cache): parks with no clock, `settled` a flag | an actor | registered (D1); its tests read `Rest` |
| live `idle` red once, the sound library's own thread woke four times (900) | a thread that is not ours | `rest` says ours are at rest; the process share stays the check, and the red then names the library |
| `cargo test` of one process: records of neighbours (912) | not this class: a capture not selected by its player | its own row |
| `poster` waits, `offline-park`, the GPU arbiter's takes | read: each records its wait | unchanged |

## D8. The order

1. D2 and D5 (small, they change what the next red says). 2. D1's registry with the actors one by one. 3. D4's run and its list.
4. D3's remainder. 5. D6 and D9.

**t1671's rule is kept**: no wait here is bounded by a limit of the test's own. A quiet window (`Rest` + a sleep + `still()`) is a claim about
the PROGRAM ("nothing in 300 ms"), it opens from a state and can only be red if something ran; the stretch is a delay put into the
program, not a bound. A test that must see a wait give up does not wait for the guard: it hands the wait a deadline that has
passed (`testing::flush_until(now)`) or stops it from outside (`stop_when`).

## Risks

- **An actor forgotten.** Then `reached` says rest too early, as today. The stretch does not reach it either; the quiet window's
  sleep and `idle`'s processor share do. t4117 holds the list: every `thread::Builder::new().name(…)` of the workspace's
  product code is registered or named with its reason.
- **The stretch slows every park**, so `make test-stretch` is a run of its own.
