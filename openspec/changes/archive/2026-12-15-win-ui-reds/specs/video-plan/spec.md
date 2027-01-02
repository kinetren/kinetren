## MODIFIED Requirements

### Requirement: The GPU is the one executor; with no device there is no picture
All video SHALL be computed on a live adapter; llvmpipe counts. With no Vulkan, DX12 or Metal device
an export SHALL fail with `ExportError::NoDevice` ("no video device"), and the preview SHALL have no
picture and say so (`VideoBackendStatus::Missing`, the performance line "FX: no device"). `TooLarge`
on a preview plan SHALL give no picture for that plan, and in an export it SHALL be an error.
`DeviceLost`/`Validation` SHALL "poison" the device until the end of the session: no picture, a
warning exactly once. In export a GPU error SHALL be an export error.
Why: the owner, told that the render on a machine with no card would cost more, deleted the CPU
composite ("delete it", 2026-11-04). A silent substitute for the picture would look like a healthy
program.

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
- **THEN** the warning is shown exactly once, the preview has no picture until the end of the session, and the backend status is honest
- **TEST** t185 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A test that reads the picture skips where no video device stands
- **WHEN** the interface's tests run where no video device stands — the Windows job under wine, the real `windows-latest` runner (WARP only, which the engine refuses)
- **THEN** every test that reads the picture, the poster, the reel strips, the render or the preview's stillness skips at once, each printing `skipped: no video device` (`layout_tests::no_device`, as the GPU tests do), and none of them waits for a picture that cannot come; `KT_REQUIRE_GPU=1` turns the skip into a failure, so a runner that has the device stays honest
- **PATH** there is no gesture: the Windows job runs where no video device stands → the tests that read a picture, a poster or a strip print "skipped: no video device" and end at once → the job's success output counts sixteen such lines → the same job started with `KT_REQUIRE_GPU=1` fails them instead of skipping
- **TEST** t1312, t3123, t3124, t3125, t3598, t3642, t4229, t4391, t4447, t4600, t4601, t600, t640 (`src/apps/kt-app/src/*_tests.rs`; thirteen tests red in stage 28's Windows job under wine, found-defects 949); t1832 (`src/apps/kt-app/src/idle_tests.rs`), t541, t905 (`src/apps/kt-app/src/layout_tests.rs`: green under wine only through found-defects 1188 — their scene took the incomplete frame the missing device answered; a whole run of the crate with no device on the host found them)

### Requirement: The preview's executor on GL is off the window's device
Where the window's device is the UI thread's alone (GL), the preview's executor SHALL be an engine on a
headless GL device of the process (`preview_engine_off_display`: the device and its pipelines made
once, a `sibling` engine per project) and the preview SHALL take the bytes path; the geometry dump SHALL
say so (`compose.ui_only`). Elsewhere the display path stays.
Why: on GL every wgpu call holds the adapter's one context lock, and the display engine's compose,
build and warm work on the window's device made egui's paint wait for it (gl-context-holder).

#### Scenario: A kept moment is read back, not composed
- **WHEN** the preview's engine off the window's device composes a moment, then is asked the same moment again
- **THEN** the first is kept (the coverage bars see it), the second is a replay with nothing composed, and both carry the same bytes
- **TEST** t2746 (`src/libs/kt-gpu/tests/gl_context_holder.rs`)

#### Scenario: Video FX on GL show their bytes
- **PATH** open two flat light-gray clips, the second with Edges → click the first: the preview is light → click the second: the preview is black → the dump says the preview composed off the window's device on GL (on another backend: the picture stays on the device)
- **TEST** t2744 live scenario `src/scripts/live/gpufx.py`

#### Scenario: The device stands late, and the picture comes with no click
- **WHEN** the preview's executor is set long after the opening (found-defects 990)
- **THEN** the frame is asked at once and shown: the executor's epoch (`Player::video_gpu_epoch`) is part of the preview's key, as the project and the content are. While a device is on its way (`KtApp::gpu_building`) frames are asked as ever: a compose asks the frames' decodes before it looks for an executor, so they are decoded by the time the device stands, and the place under Loading is the truth until then
- **PATH** a project opens on a slow software device → the preview stays empty under Loading while the device is prepared → the device stands → the picture appears with no click
- **TEST** t3634 (`src/apps/kt-app/src/ui_wait_tests.rs`); live t2743 `src/scripts/live/gl_stall.py`

#### Scenario: With no video device, or a lost one, the preview loads nothing and rests
- **WHEN** no video device stands (`VideoBackendStatus::Missing`) and none is on its way, or the one that stood is lost (poisoned)
- **THEN** no frame is asked (`preview_asked` stays empty), nothing is loading (`incomplete_since` stays empty: no scrim, no retry clock), the program rests, and the panel's line and the notice say why; an executor that stands asks the picture anew
- **PATH** a machine with no video device: the program starts → the preview's place is empty, no "Loading" in it, the Performance line says "FX: no device" → an edit → nothing loads, the program rests → on another machine the device is lost: one notice says so, the place is empty, nothing loads
- **TEST** t4615 (`src/apps/kt-app/src/idle_tests.rs`; its scene removes the executor itself, red on the old code on any machine), t1833, t3003, t3006, t3221, t3236, t3281 (`src/apps/kt-app/src/idle_tests.rs`: green where no device stands; each asked a frame within 131–176 ms under wine in stage 28's Windows job)

