# Design: video-device-recovery

> fx-graph, 2026-12-21. Propose only. Every fact below is read from the tree at orch `1a024cbd`, from the source
> of wgpu, wgpu-core, wgpu-hal, wgpu-types 30.0.0 and egui-wgpu and eframe 0.36.1 under `~/.cargo/registry/`, or
> from `docs/found-defects.md`; nothing is built or run. The seven points of the order are answered in order:
> 1 — Context and D1, 2 — D2, 3 — D4, 4 — D5 and "What the traces of the past could say", 5 — D7, 6 — "The
> tests", 7 — D11.

## Context: three things one word names (point 1)

The player poisons its executor inside a compose on any error other than `TooLarge` and `Unsupported` and keeps
one word as the reason (`src/libs/kt-engine/src/player.rs:2201-2204`: `poisoned = Some(format!("{e:?}"))`). The
word reaches the bell (`src/apps/kt-app/src/app.rs:2152-2160`), the Performance line (`:9677-9679`) and the
place (`:9102-9107`). Where it is born decides what really happened:

| # | What happened | Where the word is born | The device | What the journal has | What a person meets today |
|---|---|---|---|---|---|
| 1 | A frame broke a rule of wgpu's API — our bug | `errors::scoped` (`src/libs/kt-gpu/src/errors.rs:175-185`): thread-local Validation and Internal scopes → `Validation(text)` | alive | the rule's words, in full for the first twenty per role, then every hundredth (`errors.rs:96-98`) | the picture goes for the whole session; the bell says "GPU video renderer lost (Validation(\"…\")) — … until a restart" |
| 2 | A readback did not stand: a mapping refused at its request or aborted, a read of a buffer not mapped | `DeviceLost` at `engine.rs:2853`, `:2856`, `:2868-2875`, `:3176`, `:3181`, `:3408`, `:3415`, `:3610`, `:3614` | alive | **nothing**: a refused mapping goes to its callback and to no one else (wgpu-core `src/resource.rs:1040` hands `MapAborted` to the pending mapping alone) | the same as 1, and the bell says "(DeviceLost)" — a cause nobody can find |
| 3 | The device is really lost: a reset by the driver, or an error wgpu treats as a loss | wgpu's callback (`errors.rs:74-79`); every hal error — `OutOfMemory`, `Lost`, `Unexpected` — loses the device (wgpu-core `device/resource.rs:701-710`, `:5415-5420`) | dead | one line: "{role} device lost (Unknown): <the driver's message>" | not the words: the next `poll` **panics** (`wgpu-30.0.0/src/backend/wgpu_core.rs:1916-1927`: `PollError` is `Timeout` and `WrongSubmissionIndex` alone — `wgpu-types-30.0.0/src/lib.rs:243-248`; the rest is `handle_error_fatal`, `:344-350`); the compose thread takes it frame after frame (`src/libs/kt-engine/src/compose_queue.rs:257-278`: "a frame without a picture, … the thread answers on"), a panic report each; in a thread without the catch the thread dies; on the window's own device the crash window follows |
| 4 | Any of the three, while the program rests | the same places | — | the same lines | nothing, until the person's first click, edit or play (found-defects 1207) |

Five sites answer `DeviceLost` after a poll (`engine.rs:2716`, `:2845`, `:3174`, `:3405`, `:3607`): with
`timeout: None` the two errors of `PollError` cannot be returned there, and a lost device panics before — the
branches cannot fire. `crate::wait_for` (`src/libs/kt-gpu/src/lib.rs:63-65`) and `wait_all` (`:69-72`) are their
door.

Of kind 2: a mapping requested after its frame's `queue.submit` (`engine.rs:2616`, the request at `:2625-2629`)
waits for that frame's own submission alone — wgpu-core finds the newest active submission that used the buffer
(`device/life.rs:236-250`) — so another submitter on the device cannot make it fail. What does: a second map
request on a slot whose mapping still stands (`MapAlreadyPending`), an `unmap` between the request and the read
(`MapAborted`), a buffer destroyed under it. Each is a bug of ours in the ring's bookkeeping, and each is
curable once it is named: today it is "DeviceLost".

So to the owner's «z1" — "this is clearly our own screw-up": by the code, in two of the three kinds it is; the third is the
driver's or the device's memory. Which one he would meet, the program cannot say today.

## Why the program is restarted today, not the device

- The player needs no restart: `set_video_gpu` (`player.rs:1525-1541`) forgets the poison, moves the epoch, puts
  the new executor in, warms and wakes; the frame is asked anew by the epoch in the preview key (found-defects
  990), and t4650 holds "a device that stands again".
- The app can build the preview's executor at any frame: `init_video_gpu(&mut self, frame: &eframe::Frame)`
  (`app.rs:948-988`) starts the thread `engine-build`; `take_video_gpu` (`:991-1031`) gives the engine to the
  player and to the display when it stands. It runs once per `KtApp`, on the first frame of `ui()` (`:13336`),
  and "repeated for each new KtApp (opening a project recreates both the player and the engine)".
- What cannot come back in a process: the bases. `share_display` keeps the window's context in a `OnceLock`
  (`src/libs/kt-gpu/src/compute.rs:208-226`), `preview_engine_off_display` its base (`lib.rs:291-306`), the
  offline engine and the side engine theirs (`lib.rs:197-209`), the wand's follow engine its — each opened once
  so that nothing is compiled twice (`app.rs:960-962`). A lost one stays lost to the end of the process, and the
  slow route, the effect cells, the reel strips and the posters with it.
- The words made the restart of the program the promised way: "until a restart" in five catalogues.

It is not a bad architecture: it is one actor missing — nobody builds the engine a second time — and bases
that cannot be replaced.

## What is written today, and what it could not say

- The journal: `{role} device: {kind} error #{n}: {text}` with the cause chain on one line, cut at 600 signs
  (`errors.rs:85-135`); `{role} device lost ({reason:?}): {message}`; both through the sink kt-app sets to
  `journal::log("GPU", …)`.
- The trace, when on: each role's adapter, type, backend, driver, pci and the device's features and limits
  (`src/libs/kt-gpu/src/context.rs:111-142`) — written when the device opens, never next to an error.
- The crash report: the panic, the backtrace, the flight recorder and "--- GPU calls in flight ---"
  (`src/apps/kt-app/src/journal.rs:270-308`).

### What the traces of the past could say (the answer to «z1» by the rows)

Twenty-eight rows of `docs/found-defects.md` have a GPU error, a lost device or a missing adapter as their
subject. Read one by one:

- **Found from what the program wrote at the moment:** 159 and 160 (the crash report), 722 (wgpu's own assert
  named both submission indexes), 990 (the trace: a device opened in 31 s under load), 670–672 (the journal line
  of the uncaptured error: a refused `Surface::configure`), 855 (the Vulkan loader's words — after a
  reproduction, and only at the second reading: wgpu's words had misled the first).
- **Not found from them, for what the report did not keep:** 682 — who held the GL context in stage 15 is
  "inferred, not seen"; the holds were built afterwards. 934 and 994 — one thread's stack; the other threads'
  stacks were built afterwards. 600 — the faulting stack without the driver's symbols. 1187 — no stack at all,
  "a ranking, not a proof". 332 — never reproduced: a card with little memory was never at hand.
- **A lost device:** no row names a cause read from a trace. 332 is the only one that speaks of a real refusal
  that poisons ("a card's refusal outside the present memo still poisons"), and it was never met; 1188, 1207 and
  1209 were found by reading and on stands without a device. What the rows show is that the poison was never
  traced where it happened — the reason was the one word.

So: for crashes the traces suffice since 994 and the holds; for a lost device they did not and could not — the
block of D5 is what was missing.

## Goals / Non-Goals

- Goals: a loss is named by its source and written with its context; the device comes back without a restart of
  the program; the person has a button when it does not; a loss at rest is noticed; the words are true.
- Non-Goals: the window's own device lost (D11); an export restarted in the middle (D10); a second executor on
  the processor (`cpu-second-executor`, its own change); finding and curing the bugs of kind 1 and 2 that may
  exist — this change names them so that the next one is found.

## Decisions

### D1 — The source is named

- `GpuExecError::DeviceLost` stays a unit variant and means one thing: the device has been declared lost by
  wgpu. `errors::watch` sets a flag per device when the callback fires with a reason other than `Destroyed`
  and keeps the message and the time (`errors::lost(&device) -> Option<Loss>`; a device is known to `errors` as
  `held::on` knows it). A test seam sets the same flag — a real loss cannot be made in a test.
- A new variant for kind 2: `GpuExecError::Refused { what: &'static str, text: String }` — `what` is the site's
  name (`"map"`, `"read"`, `"wait"`), `text` wgpu's words or the state read. The nine sites of kind 2 answer it.
  `Validation(String)` stays for kind 1.
- The five sites after a poll answer `Refused { what: "wait", .. }` if ever reached — the branches cannot fire;
  they are kept as what they are and named so in a comment.
- Every composing entry point of `GpuFxEngine` (`execute_measured`, `execute_into`, `execute_once`,
  `execute_held`, `present`, `present_kept`, `submit`, `collect`) reads the device's flag first and answers
  `DeviceLost` with the callback's message in the error's `Display`; wgpu is not called on a lost device. The
  compose thread's `catch_unwind` stays: it is the last line for anything else.
- `Display for GpuExecError` says the source in words a person can read ("the device is lost: <message>",
  "the readback's mapping did not stand: <text>", "a rule of the API was broken by the frame: <text>"), and the
  player keeps that text as the reason (`player.rs:2203` reads `e.to_string()`), not `{:?}`.
- The poison is kept as it is for all three kinds (one contract, one cure): the frame is not trusted after it
  failed, and the executor is replaced. Nothing is retried on the same engine in this change.

### D2 — The program restarts the device by itself

A small machine in kt-app, `video_recovery.rs`: `VideoRecovery { cause: Option<Loss>, given_up: bool }`, stepped
once per UI frame from three facts — `player.video_backend()`, `gpu_building.is_some()` and
`player.video_gpu_epoch()`.

- **A loss is seen** (the backend turned `Poisoned` with a reason the machine has not seen, or the epoch moved
  since the last attempt): the block of D5 is written, the notice is said once with the button, and the first
  attempt runs **at once**.
- **An attempt**: the builder is asked for a new executor. In the program it is `init_video_gpu` — the thread
  `engine-build` and `take_video_gpu` as at the start; while it runs the place says Loading, the truth for a
  device on its way (ui-timeline "A device on its way").
- **The attempt failed** — the new executor is lost again, or the build answered no device: the next attempt
  runs after a pause. The pauses are **1 s, 2 s, 4 s, 8 s**; five attempts in all, about fifteen seconds. The
  pause is the only clock the place has while the machine runs: one `request_repaint_after`, no frame asked.
- **Given up** after the fifth: the words of the place and the notice say the picture is off, the button stands,
  and the program rests — no clock — until the button is pressed. A press starts the attempts anew, at once.
- **Up** — an executor stands and a frame lands: the machine forgets the loss; the picture is where the
  playhead stands, because the key asks the frame anew by the epoch (found-defects 990) and the disk tiers were
  never touched.
- **No builder — no attempts.** The harness has no window device (`egui_kittest` without its `wgpu` feature: the
  ui-timeline requirement says `gpu_building` cannot be set in a test), so the machine takes the builder through
  a seam — `KtApp::set_video_builder_for_tests(Box<dyn FnMut() -> Option<Arc<dyn VideoGpuExec>> + Send>)`. With
  no builder the machine gives up at once, and one journal line says that nobody can rebuild here. So the tests
  of lost-device-words keep their rest after the words (D8).
- Each attempt is a line in the journal: `GPU-RESTART attempt 2 of 5 on display: built in 312 ms` or `… failed:
  <why>`.

Why these numbers: five attempts in fifteen seconds cover a driver that needs a moment and a device that opens
slowly; longer pauses would keep a broken picture in front of the person while she waits, and the button is
there for the rest. They are the design's; the review may move them.

### D3 — The button: two doors, one body

- «Перезапустить видеоустройство» — the owner's own words; `preview.restart_device` in the five catalogues.
- One body: `KtApp::restart_video_device()` — the machine's `given_up` goes, the attempt counter to zero, the
  first attempt at once. Two doors: the button under the words of the preview's place (the docked one and the
  detached window — the same place) and the notice of the loss: `Notice` already carries an action
  (`app.rs:79-98`: `NoticeAction::PersistentCache`); `NoticeAction::RestartVideoDevice` is the second.
- While an attempt runs the button is disabled and its hint (`preview.restart_hint`) says the device is being
  restarted — "an impossible action is an error; there are no layers over the interface" (`openspec/specs/
  ui-reach/spec.md:182`); two doors, one body (`:207`).
- The keyboard reaches it: a plain `egui::Button`, Tab and Enter (ui-reach "A click is a click", `:57`).
- With no video device at all the button stands under the words too: a press looks for a device again as at the
  start — a device that stands brings the picture, none and the bell says why again. An extension of C29's
  letter by the owner's rules 33 and 34, as the words with no device were.

### D4 — What is rebuilt, in order (point 3)

| Device (role) | What stands on it | Who holds it | Kinds 1 and 2 — the device alive | Kind 3 — the device lost |
|---|---|---|---|---|
| the window's (`display`) | the project's preview engine (`GpuFxEngine::new_kept` on `share_display`'s context, `app.rs:977-980`), the compute host where it shares the device | `KtApp::preview_engine`, `KtApp::preview_display`, `player.video_gpu.exec` | a new `new_kept` on the same context — the pipelines are kept, nothing is compiled (`app.rs:960-962`); `take_video_gpu` gives it to the player and builds `PreviewDisplay` anew | impossible: the window cannot draw (D11) |
| the preview's own (`preview`, GL) | `PREVIEW_BASE` and a sibling per project (`lib.rs:291-303`) | the same three | a new sibling of the base | the base is opened again (D9), then a sibling of it; the bytes path is the preview's there as ever |
| headless (`headless`) | the offline engine (the slow route), the side engine (effect cells, reel strips, posters; render-ahead under `KT_RENDER_AHEAD_DEVICE=side`), the wand's follow engine (`lib.rs:197-209`) | `player`'s slow and ahead executors (`app.rs:1012-1027`), kt-fx's wand | nothing: their frames did not poison the preview's executor, and the executor stands whole | the base is opened again (D9); while it is built the slow route composes on the display's device, as before a slow device stands (`app.rs:1010-1011`), and the setters `slow_gpu_setter` and `ahead_gpu_setter` take the new ones |
| an export's (`export`) | the engines of one export (`export_engines`) | the export | — | not restarted: the export fails with its error as today (D10); the block is written as for any loss |

- **Device-bound caches** die with the engines: the texture pool, the upload cache, the present memo and the
  readback memo are fields of the engine (`src/libs/kt-gpu/src/pool.rs`), the old `Arc` goes when its last holder
  lets go, past its device's gate (`player.rs:1526-1533`: "its drop waits its device's gate"). The player's kept
  composites and the stream pictures held on a device are let go by the epoch's move. **The disk tiers are not
  touched**: what is kept on disk names the driver (`GpuBackendInfo::driver`, `src/libs/kt-engine/src/video_plan.rs:385-388`) and is
  read again or not by that name, as at any start.
- The order at an attempt: the preview's executor first (the person's frame), the display's registration with
  it, the headless pair only when their own device is the lost one.

### D5 — One block at the moment of a loss (point 4)

Built by one function of kt-app, `video_recovery::loss_block(&Loss) -> String`, from facts that need no lock of
the player or of the model (the panic hook's rule: `journal.rs:162-168`):

```
--- the video device ---
time: 2026-12-21 07:12:48.301
role: display
source: lost — wgpu: Unknown: "The GPU device has been lost" | refused — map: "…wgpu's words…" | validation — "…wgpu's words…"
adapter: NVIDIA GeForce RTX 3060 (DiscreteGpu, Vulkan, 10de:2503)
driver: 595.71.05 <driver_info>
program: kt26.12.20-ddbc7f7f; os: linux x86_64, kernel 7.0.0-44-generic
memory on device: Kept 1.2 GB, History 0, Frames 640 MB, Upload 210 MB, Readback 96 MB, Transient 18 MB, Compute 8 MB, Surfaces 0, Contours 0 — budget 4.0 GB, free 1.8 GB
in flight: preview-compose (working, frame asked 118 ms ago), offline-engine (idle), render-cache (working) …; the preview: playing at 00:12:05.200 | idle at …; an export: none; a wand pass: none
errors before: display 3, headless 0 — the last on display: validation error #3: In Buffer::map_async …
attempt: 1 of 5
```

- **Where it goes:** the journal as one record, `GPU-LOSS` (the lines under the first), then one line per
  attempt (`GPU-RESTART`); the crash report, under "--- the video device ---" after the flight recorder — the
  last block of the session and the number of losses before it (`journal.rs:286-308`, `crash_report_with` takes
  one argument more); the trace — one typed event for the loss, one per attempt and its result, with the role
  and the source as fields (`kt_time::trace`, telemetry "One structured trace of the run").
- **Where each fact comes from:** the role and the message from `errors` (the callback, or the site that
  answered `Refused`); the adapter and the driver from the context's `adapter_info` (`context.rs:100-106`) — the
  same words `trace_device` writes; the program and the OS from `kt_version::FULL`, `std::env::consts` and the
  kernel's release where `/proc` says it (`kt-time`'s trace reads it so, `trace.rs:1217`); the memory from the
  ledger's tenants (`kt_time::mem::Tenant`: Kept, History, Frames, Upload, Readback, Transient, Compute,
  Surfaces, Contours — `kt_time::mem::snapshot()`); the work in flight from `kt_time::rest::busy()` and
  `said()` (`src/libs/kt-time/src/rest.rs:207-231`: who works and why) plus three facts of kt-app — the preview plays or rests at a
  moment, an export runs with N engines, a wand pass runs; the errors before from `errors_seen(role)` and the
  last line per role.
- **When:** at the loss (the machine's first sight of a poison, D6's hook at rest) and at every attempt. The
  notice and the Performance line carry the source alone; the block is for the one who reads.

### D6 — What the device says reaches the player (found-defects 1207)

`errors::watch`'s callback does one thing more than its line: it keeps the loss in a queue of the process
(`errors::losses()`, a number to each) and calls a wake hook, `errors::on_wake(kt_app's wake::now)` — the door
`kt_media::cache_folder::on_notice` already has (`app.rs:1039`). Once per UI frame kt-app reads the losses past
the last number seen: for a loss on `display` or `preview` it tells the player
(`Player::note_device_lost(role, message)`: the poison is written under the video lock and nothing else), for
one on `headless` it takes the slow and the ahead executor away; the wake brings the next frame, and D2 begins
without a click, an edit or a play. The row's cure, as its verdict says: "what the device says must reach the
place, not only the journal".

### D7 — The words in five catalogues (point 5)

"Until a restart" goes from `preview.device_lost` and `msg.video_fx_gpu_lost` in all five files. The cause stands
before the dash, so an elided line keeps it; the Arabic carries no ASCII comma, semicolon or question mark — the
rules the review of lost-device-words set (its A7). English and Russian here; Spanish, Chinese and Arabic at
the apply, by script, with the build's check for a missing key and t125.

| Key | Today (en / ru) | After (en / ru) |
|---|---|---|
| `preview.device_lost` | "Video device lost — the picture is off until a restart" / «Видеоустройство потеряно — картинки не будет до перезапуска» | given up: "Video device lost — the picture is off" / «Видеоустройство потеряно — картинки нет» |
| `preview.device_refused` (new) | — | given up: "The video device refused a frame — the picture is off" / «Видеоустройство отказало на кадре — картинки нет» |
| `preview.restarting` (new) | — | an attempt runs: "Restarting the video device: attempt {0} of {1}" / «Перезапускаем видеоустройство: попытка {0} из {1}» |
| `preview.no_device` | "No video device — the picture and the render are off" | unchanged; the button stands under it |
| `preview.restart_device` (new) | — | "Restart the video device" / «Перезапустить видеоустройство» |
| `preview.restart_hint` (new) | — | the disabled button's hint: "The device is being restarted" / «Устройство перезапускается» |
| `msg.video_fx_gpu_lost` | "GPU video renderer lost ({0}) — the picture is off until a restart" / «GPU-рендер видео потерян ({0}) — картинки не будет до перезапуска» | at the loss, with the button: "GPU video renderer lost ({0}) — restarting it" / «GPU-рендер видео потерян ({0}) — перезапускаем» |
| `msg.video_fx_frame_refused` (new) | — | "The video device refused a frame ({0}) — restarting it" / «Видеоустройство отказало на кадре ({0}) — перезапускаем» |
| `msg.video_fx_given_up` (new) | — | "GPU video renderer lost ({0}) — the picture is off" / «GPU-рендер видео потерян ({0}) — картинки нет», with the button |
| `perf.video_fx_lost` | "FX: GPU lost: {0}" | unchanged — given up |
| `perf.video_fx_restarting` (new) | — | "FX: GPU restarting: attempt {0} of {1}" / «FX: GPU перезапускается: попытка {0} из {1}» |
| `perf.video_fx_refused` (new) | — | "FX: GPU refused a frame: {0}" / «FX: GPU отказал на кадре: {0}» |

`{0}` in the notice and the Performance line is the source in words (D1's `Display`), cut to one line. What's
new: one bullet for `docs/guide/whats-new.md`; `docs/owner-checks.md` C32 quotes the old words and is rewritten
at the apply by the orchestrator.

### D8 — The tests that stand, and the ones that move

- **Stand as they are:** t4648's handles (the picture and its rect are forgotten), t4649's no-device half, t4652
  (the words at any size — it reads `preview.no_device`), t185 and t3819 (the notice once), t4615's clocks for
  no device.
- **Move, and say why:** t4648 and t4651 read `preview.device_lost` — the text changes, and with no builder in
  the harness the words are the given-up ones at once (D2: no builder — no attempts); t4650's second half (a
  device that stands again after a loss) — the words of a loss stand as the given-up ones; t4615's third scene
  the same. Their assertions are not weakened: the words stand, nothing is asked, the program rests.
- **The six copies of the dead executor** (`idle_tests.rs:2321`, `:2443`, `:2518`, `layout_tests.rs:3308`,
  `:21652`, t3819's) become one in `kt_engine::testkit`: a `LostGpu` whose `execute_into` answers what it is
  told — the review's A3 of lost-device-words, owed to the next touch of these files.
- **New:** t4659–t4672, below.

### D9 — The bases of a process

The five `OnceLock`s become one small holder, `kt_gpu::base::Slot<T>`: a `RwLock<Option<Arc<T>>>` with the
device it was built on. A ask finds the base there and answers it; when `errors::lost` says the device under it
is gone, the ask opens a new device and builds a new base in its place, and the old `Arc` lives as long as its
holders. A base whose device is alive is built once, as before — nothing is compiled twice. `share_display`'s
context is the window's: when that device is lost the window is (D11).

### D10 — An export is not restarted

Its engines are its own (`export_engine`, `export_engines`): a lost device there is an export's error as the spec
says (`openspec/specs/export/spec.md:190`), the export window says so, and the next export builds new ones. The
block of D5 is written for it as for any loss — the one who reads sees what was in flight.

### D11 — What stays impossible, and why (point 7)

- **The window's own device lost.** The engine of the preview stands on eframe's device (`app.rs:977-980`) and
  so does the window: when the driver resets that device the window cannot draw. eframe 0.36.1 and egui-wgpu
  0.36.1 handle a lost surface (`egui-wgpu-0.36.1/src/winit.rs:513`, `:614-620`) and no lost device — nothing recreates
  the `RenderState`; the UI thread's paint panics, the crash window follows, and "Restore the project" (the
  child restarted with `KT_AFTER_CRASH=1`) stays the one way. What this change does for it: the loss is written
  before the panic — the callback fires first, D6 writes the block — and the report carries it (durability).
  On GL the preview is off the window's device and comes back whole (D4).
- **A bug that stays.** A frame that breaks a rule of the API will break it again on the new executor: five
  attempts, then the words and the button. The block names the site and wgpu's words; the cure is ours, and the
  person is asked for the trace folder (C31's words) — the words say what the program did, not that it helped.
- **A device that never comes back.** Five attempts and the button; each press is five more. The journal has
  every attempt.

### D12 — The stand-in for a live loss

The UI and the preview share the display's device: no real loss can be made live without losing the window. As
`KT_VIDEO_DEVICE=none` stands in for a machine without a device (read in one place, `init_video_gpu`), two more
values of the same variable stand in for a loss: `lost-after=N` — the executor answers `DeviceLost` once after N
composes and is whole after that (the picture returns by the first attempt); `lost-for=K` — K executors in a row
are lost (the program gives up; the button brings it back). One read, in `take_video_gpu`, where the executor is
handed out: the executor is wrapped, and the wrapper is the same `LostGpu` the tests use. Nothing of it stands
without the variable.

## Risks / trade-offs

- **The cost of an attempt.** On the display's device `new_kept` compiles nothing; on GL and for the headless
  base a lost device means a new open and a new compile — seconds on a software adapter. Bounded: five. The
  journal line of each attempt carries its time, and the apply's report reads it.
- **A storm of errors.** Each attempt ends in a new poison at worst: one block and five lines per loss, and the
  uncaptured errors are bounded as before. The compose thread asks no frame of a poisoned executor between
  attempts (`video_executor_ready()` is false and `gpu_building` is empty): nothing is composed in the pauses.
- **The notice with a button.** The bell's line is calm and short by design (`Notice::details`); the button is
  one, under the line, as `NoticeAction::PersistentCache` is.
- **The clock of the place.** t4615 and t4651 hold that the words ask for no frame; the pause of an attempt is a
  clock, and the requirement says so now. The tests read it: at most `request_repaint_after` of the next pause,
  and none after giving up.
- **The hook's thread.** wgpu's callback runs on a thread of the device's: the hook takes a short lock of the
  queue and wakes; the poison is written by the UI frame, under the video lock alone.
- **What is not measured here.** No number of this design was run; the pauses, the size of the block and the
  cost of an attempt are read at the apply, and the design moves if the numbers say so.

## The tests (point 6)

Red on the old code first — "the old code" is the product's old lines with the seams the tests need to compile
(the builder, the flag, the catalogue keys), as lost-device-words did. Numbers t4659–t4672: t4656–t4658 are
taken by the order of 2026-12-21 for the real runner of `windows-test`.

| Test | Where | What it holds |
|---|---|---|
| t4659 | `src/libs/kt-gpu/src/engine.rs` | a mapping refused with the device alive is `Refused { what: "map", .. }`, never `DeviceLost`, and the flag is not set — a real slot on a real device; skips where none stands |
| t4660 | `src/libs/kt-gpu/src/errors.rs` | the flag by the seam: `lost(&device)` gives the message and the time; a `Destroyed` reason sets nothing; two devices are two flags |
| t4661 | `src/libs/kt-gpu/src/errors.rs` | every entry point of an engine on a flagged device answers `DeviceLost` and wgpu's poll is not reached (the holds of `holds` are empty for "wait" and "poll") |
| t4662 | `src/libs/kt-gpu/src/lib.rs` | the offline engine's device flagged lost: the next ask opens a new device and a new engine stands; an `Arc` of the old one held by the test is left whole; skips where none stands |
| t4663 | `src/apps/kt-app/src/video_recovery.rs` | the block has every line for each source, and the memory and the work in flight come from the ledger and the actors |
| t4664 | `src/apps/kt-app/src/video_recovery.rs` | the journal's file holds one `GPU-LOSS` record and one line per attempt; with no loss — no record |
| t4665 | `src/apps/kt-app/src/journal.rs` | the crash report carries the last block and the number of losses; with no loss — no heading |
| t4666 | `src/apps/kt-app/src/idle_tests.rs` | the harness loses the executor → rebuilt twice, whole the third time → the picture stands; the words of the attempts counted; the notice once per loss |
| t4667 | `src/apps/kt-app/src/idle_tests.rs` | the clock: at once, 1, 2, 4, 8 s; after the fifth no clock (t4615's clocks read with the words on screen); the button pressed — at once again |
| t4668 | `src/apps/kt-app/src/idle_tests.rs` | the button: under the words and in the notice, one body; disabled with its hint while an attempt runs; Tab reaches it, Enter presses it |
| t4669 | `src/apps/kt-app/src/idle_tests.rs` | a loss at rest (found-defects 1207): the seam declares the device lost while the program rests → the picture goes, the words stand, the first attempt begins, no click |
| t4670 | `src/apps/kt-app/src/idle_tests.rs` | the notice and the Performance line name the source: lost, refused, validation — three texts; once per loss |
| t4671 | `src/apps/kt-app/src/layout_tests.rs` | the words and the button in five languages at the default size, at 640 × 640 and in the detached preview: inside the canvas, the cause before the dash, the button under the words |
| t4672 | `src/apps/kt-app/src/app.rs` (tests) | the stand-in: `lost-after=N` and `lost-for=K` parsed in one place; `none` as before; a wrong value says why in the bell |

- **The live scenario**, `scripts/live/device_recovery.py`, two scenes: `KT_VIDEO_DEVICE=lost-after=120` — the
  picture goes, the words of the restart stand, the notice says so, and the picture is back inside 5 s with the
  project whole; `KT_VIDEO_DEVICE=lost-for=5` — the words of giving up and the button, a rest past the attempts,
  a click on the button (xdotool) and the picture back. The journal of the run holds the block: the scenario
  reads it. **A live scenario cannot lose a device** — the stand-in of D12 stands in its place, as
  `no_device_words.py` stands for a machine without one.
- **Under wine and on the real runner**, where no device stands: t4659 and t4662 skip and say so (failing under
  `KT_REQUIRE_GPU=1`); the harness tests run whole — their executors are fakes and their builder is a seam.

## Migration

None: no project file, no cache format, no preset. The journal gains two record names; the trace one event type.

## The UI checklist at apply

The kt-app checklist (items 1–43) is walked in the apply's report; named here: the button's size and its place
under the words at the smallest window (7, the elided line keeps the cause; the button never leaves the canvas);
its hint (the disabled one says why); the keyboard (Tab, Enter, the focus visible); the detached preview says the
same and offers the same button; RTL — the Arabic button under the Arabic words; the notice's line stays one
line and calm; the five catalogues by script, t125 green; no string is doubled; the Performance line keeps its
width (the new text measured at the narrowest panel).
