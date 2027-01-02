# Spec Delta

## MODIFIED Requirements

### Requirement: The GPU is the one executor; with no device there is no picture
All video SHALL be computed on a live adapter; llvmpipe counts. With no Vulkan, DX12 or Metal device
an export SHALL fail with `ExportError::NoDevice` ("no video device"), and the preview SHALL have no
picture and say so (`VideoBackendStatus::Missing`, the performance line "FX: no device"). `TooLarge`
on a preview plan SHALL give no picture for that plan, and in an export it SHALL be an error.
A frame that fails SHALL poison its executor, and the poison SHALL carry the failure's source ("A loss
is named by its source"); a warning SHALL be said once per loss. A poisoned executor SHALL NOT be kept
until the end of the session: the program replaces it without a restart of the program ("The video
device is restarted without the program", ui-timeline), and an executor that stands again composes as
ever. In export a GPU error SHALL be an export error.
Why: the owner, told that the render on a machine with no card would cost more, deleted the CPU
composite ("delete it", 2026-11-04). A silent substitute for the picture would look like a healthy
program. The poison kept to the end of the session (kkt-26.11.15 N1: a wgpu error never ends the
program) stood until the owner's kkt-26.12.20 M8 — "why not let the device be restarted?".

#### Scenario: An export renders 3D, and with no device it refuses
- **WHEN** a project with Pan3d is exported on a device; then a project is exported with no device
- **THEN** the frames actually carry the effect; the second export fails with "no video device"
- **TEST** t301 (`src/libs/kt-gpu/tests/gpu_render.rs`)

#### Scenario: Pan3d — identity at defaults and a check against the stored frames on every run
- **WHEN** Pan3d is executed with defaults, a shift, and a scale < 1
- **THEN** the defaults give a 1:1 frame, the shift moves the marker by exactly the given px, the scale opens transparent margins, and every frame is checked against its stored frame within the tolerance `GEOM`
- **TEST** t187 (`src/libs/kt-gpu/tests/pan3d.rs`)

#### Scenario: GPU loss — a warning once, then no picture
- **WHEN** the GPU preview engine fails with `DeviceLost`
- **THEN** the warning is shown exactly once for that loss and no picture comes from that executor — whatever the program does next (the restart, or the giving-up after the fifth attempt — ui-timeline, "Five attempts, then the button"); the executor itself is not asked again
- **TEST** t185 (`src/apps/kt-app/src/layout_tests.rs`), t3819 (`src/apps/kt-app/src/layout_tests.rs`: the warning's once)

#### Scenario: GPU loss — the program builds the executor again, and the picture returns
- **WHEN** the device under the lost executor is declared lost and the preview asks for a frame
- **THEN** the program builds the executor again by itself (at once, then with pauses — ui-timeline, "The video device is restarted without the program"), and when an executor stands the picture returns and the backend status is honest
- **TEST** t4666 and t4667 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: A test that reads the picture skips where no video device stands
- **WHEN** the interface's tests run where no video device stands — the Windows job under wine, the real `windows-latest` runner (WARP only, which the engine refuses)
- **THEN** every test that reads the picture, the poster, the reel strips, the render or the preview's stillness skips at once, each printing `skipped: no video device` (`layout_tests::no_device`, as the GPU tests do), and none of them waits for a picture that cannot come; `KT_REQUIRE_GPU=1` turns the skip into a failure, so a runner that has the device stays honest
- **PATH** there is no gesture: the Windows job runs where no video device stands → the tests that read a picture, a poster or a strip print "skipped: no video device" and end at once → the job's success output counts sixteen such lines → the same job started with `KT_REQUIRE_GPU=1` fails them instead of skipping
- **TEST** t1312, t3123, t3124, t3125, t3598, t3642, t4229, t4391, t4447, t4600, t4601, t600, t640 (`src/apps/kt-app/src/*_tests.rs`; thirteen tests red in stage 28's Windows job under wine, found-defects 949); t1832 (`src/apps/kt-app/src/idle_tests.rs`), t541, t905 (`src/apps/kt-app/src/layout_tests.rs`: green under wine only through found-defects 1188 — their scene took the incomplete frame the missing device answered; a whole run of the crate with no device on the host found them)

## ADDED Requirements

### Requirement: A loss is named by its source
`GpuExecError::DeviceLost` SHALL be answered only for a device that wgpu has declared lost — its
device-lost callback fired on it with a reason other than `Destroyed` (a reset by the driver, or an
error wgpu treats as a loss, out of memory among them). A frame that fails while the device is alive
SHALL be answered as what it is: `GpuExecError::Validation` with wgpu's words (a rule of the API was
broken by the frame), or `GpuExecError::Refused { what, text }` — a mapping of the readback that did
not stand, a read of a buffer that is not mapped, a wait that was refused — with the site's name and
wgpu's words. Every composing entry point of an engine SHALL read the device's flag first and answer
`DeviceLost` there without calling wgpu: on a device that is really lost wgpu's `poll` panics (wgpu
30.0.0: `PollError` has `Timeout` and `WrongSubmissionIndex` alone, and anything else is
`handle_error_fatal`), and one panic per frame is not a state of the program. The error's `Display`
SHALL say the source in words a person can read, and the reason a poison carries SHALL be those words,
never the one word of a debug print.
Why: one word named different things. On the screen "lost" covered a validation error of our own (the
device alive), a readback that did not stand (the device alive) and a real loss; the owner asked "why
is the video device lost? this is clearly our own screw-up" and the journal could not say which it was: the reason
was `format!("{e:?}")` — the one word — at nine sites whose source is not the device
(`src/libs/kt-gpu/src/engine.rs:2853`, `:2856`, `:2868-2875`, `:3176`, `:3181`, `:3408`, `:3415`,
`:3610`, `:3614`) and at five that cannot fire (`:2716`, `:2845`, `:3174`, `:3405`, `:3607`).

#### Scenario: A mapping that does not stand is a refused frame, not a lost device
- **WHEN** a slot's readback mapping is refused while the device is alive (a second map request on a slot whose mapping stands)
- **THEN** the engine answers `Refused { what: "map", text }` with wgpu's words, never `DeviceLost`, and the device's flag is not set
- **TEST** t4659 (`src/libs/kt-gpu/src/engine.rs`; needs a device — skips where none stands)

#### Scenario: A device that is lost is answered before wgpu is called
- **WHEN** the device of an engine has been declared lost and a frame is composed on it
- **THEN** every entry point answers `DeviceLost` with the callback's message and wgpu's `poll` is not reached — no panic
- **TEST** t4660 and t4661 (`src/libs/kt-gpu/src/errors.rs`: the flag by a test seam, the entry points by it)

#### Scenario: A rule broken by a frame
- **WHEN** a frame breaks a rule of wgpu's API inside its scopes
- **THEN** the frame is `Validation` with wgpu's words; the device is not declared lost, and the poison's reason names the rule
- **TEST** t2723 (`src/libs/kt-gpu/src/errors.rs`), t4670 (`src/apps/kt-app/src/idle_tests.rs`)

### Requirement: The engines of a process are built again
The engines a process keeps — the display's shared context, the preview's base on GL, the offline
engine, the side engine, the wand's follow engine — SHALL be held so that one of them can be built
again in the same process: when the device under one of them is declared lost, the next ask for it
SHALL open a new device and build the engine on it, its pipelines compiled as at the first time; an
engine already handed out SHALL live as long as its holders and SHALL NOT be touched. A base whose
device is alive SHALL be built once per process, as before.
Why: they are `OnceLock`s (`src/libs/kt-gpu/src/compute.rs:212`, `lib.rs:305`, `:199`, `:211`) — built
once so that no pipeline is compiled twice; the price is that a lost one stays lost until the program
is restarted, and with it the slow route, the effect cells, the reel strips and the posters.

#### Scenario: The offline engine is lost and asked again
- **WHEN** the offline engine's device is declared lost and the offline engine is asked for again
- **THEN** a new device is opened, a new engine stands under the same ask, and an `Arc` of the old one held elsewhere is left whole
- **TEST** t4662 (`src/libs/kt-gpu/src/lib.rs`; needs a device — skips where none stands)

#### Scenario: A base whose device is alive is built once
- **WHEN** no device under a base is declared lost and the base is asked for twice
- **THEN** one device was opened and the same engine answers both
- **TEST** t4662 (`src/libs/kt-gpu/src/lib.rs`, its second scene)
