# Proposal: video-device-recovery

> fx-graph, 2026-12-21. The owner's kkt-26.12.20 M8, two of his orders, verbatim: «z1. C32 why is the
> video device lost? this is clearly our own screw-up. we need either to understand now why it is lost, or for the future
> place traces for understanding, or were the current trace files enough to understand past problems?» and «z2.
> why after C32 must we restart the whole program? what nonsense.. why not let the
> device be restarted? is our architecture bad?». Propose only: the design and the specs, the apply after a review. By
> reading the tree at orch `1a024cbd`, the source of wgpu 30.0.0 and the past rows of `docs/found-defects.md`;
> no build, no test run, no row taken.

## Why

The words of lost-device-words stand: the place says "Video device lost — the picture is off until a restart".
The owner read them (his check C32) and asked two things: why the device is lost at all, and why the whole
program has to be restarted for a device.

How it is today, by reading:

- **One word names different things.** The player poisons its executor on any error other than `TooLarge` and
  `Unsupported` and keeps the reason as the one word — `format!("{e:?}")` (`src/libs/kt-engine/src/player.rs:2203`).
  The word is born at three kinds of place in kt-gpu:
  1. a rule of wgpu's API broken by a frame: `Validation` with wgpu's words (`src/libs/kt-gpu/src/errors.rs:175-185`) —
     our own bug, the device alive;
  2. a readback that did not stand — a mapping refused or aborted, a read of a buffer not mapped: `DeviceLost`
     at nine sites (`src/libs/kt-gpu/src/engine.rs:2853`, `:2856`, `:2868-2875`, `:3176`, `:3181`, `:3408`,
     `:3415`, `:3610`, `:3614`) — the device alive, and no line in the journal: wgpu hands a refused mapping to
     its callback and to nobody else;
  3. the device really lost: a reset by the driver, or an error wgpu treats as a loss — out of memory among them
     (wgpu-core 30.0.0 `device/resource.rs:701-710`). The callback writes one line (`errors.rs:74-79`). The
     poison is never written on this path: the next `poll` on the lost device **panics** (`wgpu-30.0.0/src/backend/
     wgpu_core.rs:1916-1927`: `PollError` has `Timeout` and `WrongSubmissionIndex` alone, anything else goes to
     `handle_error_fatal`), the compose thread catches it frame after frame (`src/libs/kt-engine/src/compose_queue.rs:257-278`),
     and on the window's own device the crash window follows.
  Five more sites answer `DeviceLost` after a poll that cannot return an error at all (`engine.rs:2716`, `:2845`,
  `:3174`, `:3405`, `:3607`).
- **The poison is kept to the end of the session.** The words say so in five catalogues (`src/apps/kt-app/i18n/
  en.toml:1127`, `:2651`), the spec says so (`openspec/specs/video-plan/spec.md:52-53`, `openspec/specs/
  ui-timeline/spec.md:665-666`), and the rule books of three crates say so.
- **A restart of the program is not needed by the architecture.** The player takes a new executor at any moment:
  `Player::set_video_gpu` forgets the poison and moves the epoch, and the frame is asked anew (t4650 holds it).
  `KtApp::init_video_gpu` (`src/apps/kt-app/src/app.rs:948`) can run at any frame — it needs eframe's `Frame`,
  which lives as long as the process — and gives the player a whole engine through `take_video_gpu` (`:991-1031`).
  Nobody calls it a second time. What cannot be built again today is the engines a process keeps in `OnceLock`s:
  the display's shared context, the preview's base on GL, the offline engine, the side engine, the wand's
  follow engine (`src/libs/kt-gpu/src/compute.rs:212`, `lib.rs:305`, `:199`, `:211`) — built once so that no
  pipeline is compiled twice, and lost for good when their device is.
- **What is written at a loss cannot say which of the three it was.** Each uncaptured error is a journal line
  with its kind and its cause chain (`errors.rs:85-99`: the first twenty per role in full, then every hundredth),
  the callback's line names the driver's message, and the trace carries each role's adapter and driver when the
  trace is on (`context.rs:111-142`). No line says the site, the work in flight or the memory on the device; the
  second kind leaves nothing; and a device lost while the program rests reaches nobody until a frame asks
  (found-defects 1207).
- **Did the traces of the past suffice?** By the rows: for crashes partly — the crash report and the trace found
  159, 160, 722, 990; six stayed without a cause for what the report did not keep (682: who held the GL context,
  "inferred, not seen"; 934 and 994: one thread's stack; 600: no symbols of the driver; 1187: "a ranking, not a
  proof"). For a lost device there is no row at all that names a cause read from a trace: no device was ever
  lost on a machine with a trace to read; the word on the screen came from the two kinds where the device is
  alive, or from a stand without one (design.md, "What the traces of the past could say").

## What Changes

- **The source is named** (design D1): `DeviceLost` is answered only for a device wgpu has declared lost; a frame
  that fails with the device alive is `Validation` or the new `Refused { what, text }` with the site and wgpu's
  words; every entry point of an engine reads the device's flag first, so a lost device is answered and never
  polled — no panic per frame.
- **The program restarts the device by itself** (D2): five attempts — at once, then after 1, 2, 4 and 8 s — each a
  new preview's executor for the player; a device that stands brings the picture back where the playhead stands,
  and nothing of the project, the edit or the caches on disk is touched. After the fifth failure it gives up.
- **The button** «Перезапустить видеоустройство» (D3): in the notice of the loss and under the words of the place,
  also with no device at all; two doors, one body; reached by the keyboard.
- **One block at the moment of a loss** (D5): into the journal (`GPU-LOSS`, and a line per attempt), into the
  crash report under "--- the video device ---", and one typed event of the trace — the source, the adapter, the
  driver, the program and the OS, the bytes on the device by tenant, the work in flight, the errors before.
- **A device lost at rest is noticed at once** (D6): what the device says reaches the player; found-defects
  1207 is cured here.
- **The engines of a process can be built again** (D9): a base whose device is declared lost is opened anew at
  its next ask; one whose device is alive is built once, as before.
- **The words in five catalogues** (D7): "until a restart" goes; the place says what happens — restarting,
  attempt N of 5; lost; refused a frame — and the notice and the Performance line say the source.
- Tests from **t4659** (t4656–t4658 are taken by the order of 2026-12-21 for the real runner of `windows-test`),
  red on the old code first; one live scenario, `scripts/live/device_recovery.py`, by a stand-in environment,
  `KT_VIDEO_DEVICE=lost-after=N` and `lost-for=K` (D12): the UI and the preview share the display's device, so no
  real loss can be made live. The six copies of the test's dead executor become one (the review's A3 of
  lost-device-words): the files are touched here.
- Rows at the apply, from 1213: 1207 (fixed by D6); 332 (a card's refusal no longer stays) noted. No row now.

## Capabilities

### Modified Capabilities

- `video-plan`: "The GPU is the one executor; with no device there is no picture" — the poison is no longer kept
  to the end of the session; its scenario "GPU loss" says the executor is replaced.
- `ui-timeline`: "The GPU backend is honest; device loss is announced once" — announced once per loss, and the
  line says what happens; "The preview's place says in words when no picture can come" — the words without
  "until a restart", the button, the restart's clock.

### Added Capabilities

- `video-plan`: "A loss is named by its source", "The engines of a process are built again".
- `ui-timeline`: "The video device is restarted without the program".
- `durability`: "The crash report names the video device's last loss".
- `telemetry`: "A loss of a video device is one block in the journal and one event of the trace".

## Impact

- Files at the apply: `src/libs/kt-gpu/src/{engine,errors,lib,compute}.rs` (the source of an error, the flag,
  the slot of a base), `src/libs/kt-engine/src/{player,video_plan,testkit}.rs` (the poison carries the source; the
  hook; one dead executor for the tests), `src/apps/kt-app/src/{app,journal,layout_tests,idle_tests}.rs` (the
  restart, the two buttons, the block, the journal record, the crash report, the tests), a module of its own for
  the restart and the block (`src/apps/kt-app/src/video_recovery.rs`, new), `src/apps/kt-app/i18n/
  {ar,en,es,ru,zh-Hans}.toml` (ten keys), `src/scripts/live/device_recovery.py` (new) and the coverage guard,
  `kt-time` (one typed event of the trace), `docs/guide/whats-new.md`, `docs/owner-checks.md` (C32's words),
  `docs/found-defects.md`, the rule books of kt-gpu, kt-engine and kt-app, `openspec/specs/
  {video-plan,ui-timeline}/{spec,design}.md` at the archive.
- The export is not touched: a lost device in an export is an export's error as today (D10).
- Not here: the window's own device lost — eframe 0.36.1 and egui-wgpu 0.36.1 handle a lost surface and no lost
  device; the window cannot draw, and the crash window's "Restore the project" stays its only way (D11).
