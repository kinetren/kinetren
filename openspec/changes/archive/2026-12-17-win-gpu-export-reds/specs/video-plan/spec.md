# Spec Delta

## ADDED Requirements

### Requirement: A segment that goes takes its open reader with it
The disk tier's reader thread SHALL let a segment's reader go before the segment's files are removed — a
segment evicted for room, an entry of another salt, a segment that does not read back — and a reader whose
frame did not read back SHALL NOT be kept. Where the cache folder removes a segment's files itself — its
cycle out of room, Delete — the disk tier SHALL forget the segment and hand it to the reader thread when it
takes the folder's list of the dropped, and the thread SHALL let the reader go and finish a removal the open
handle refused. A lookup — whether a moment is still held — SHALL wait for no reader and touch no file: it
runs on the displayed frame's thread, and the wait belongs to those about to remove the files themselves.
Windows removes no file a handle of the process still holds: a reader left open kept the segment on disk
while the index and the folder counted its bytes free.
Why: found-defects 1194 — under wine t2980 found the truncated segment still on disk; on Linux an open
file is removed just the same, so the red was Windows's alone.

#### Scenario: A reader that failed, a segment that goes
- **WHEN** a segment's reader fails its frame, and again a segment just read is evicted for room or asked under another salt
- **THEN** the failed reader is dropped before the miss is answered and its segment's files are gone; the evicted or refused segment's reader is let go before its files are removed
- **TEST** t3687, t3688 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: A segment the cache folder dropped
- **WHEN** a segment just read is dropped by the cache folder — Delete, or its cycle out of room — and the tier is asked again
- **THEN** the segment is a miss and is held no more; its reader is let go and its files are gone by the reader thread's next turn — on Windows too, where the folder's own removal met the open handle
- **TEST** t3689 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: A lookup waits for nobody
- **WHEN** the displayed frame's thread asks whether a moment the cache folder dropped is still held while the reader thread stands in a reader's drop
- **THEN** the answer comes while the reader still stands, and the asking thread removes no file; the reader is let go and the files are removed when the thread's turn comes
- **TEST** t4901 (`src/libs/kt-engine/src/render_cache.rs`)

## MODIFIED Requirements

### Requirement: Every device of the process opens from one instance, one at a time
Every headless device (export engines, the offline engine, kt-cli), the compute host and the
adapter list SHALL come from one `wgpu::Instance` per backend set, created at the first ask under one
process-wide opening lock and never dropped; devices SHALL be opened one at a time; the adapter list
SHALL be taken once per process, and in the editor before eframe opens its own instance. An export
run with no `DISPLAY` and no `WAYLAND_DISPLAY` SHALL finish. A device on the GL backend SHALL open
from an instance of its own (still under the opening lock, dropped with its device): wgpu's GL
adapters of one instance share its one EGL context, and two devices on it cannot run on two threads.
Why: found-defects 131 — `env -u DISPLAY kt-cli export … libx264` died by SIGSEGV every run:
`export_engines` opened two to four devices on threads at once on a software adapter, each creating
its own instance, and the Vulkan loader's instance-level calls raced (`vkEnumerateInstanceExtension
Properties` beside `vkCreateInstance`, gdb). The load watch re-created a whole instance — every ICD
loaded, every driver's configuration parsed — each five seconds of a hot spell, beside the preview.
Found-defects 132 — t985 died by SIGSEGV now and then under nextest: a generator's first shader
frame opened the compute host on a media worker while the poster's offline engine opened (the
native-crash report named `media-worker-46` in `vkEnumerateInstanceExtensionProperties` ←
`kt_gpu::compute::open_device`); on the old code 33 of 60 runs, and t1312, t986, t958 the same way.

#### Scenario: Export with no display, four devices
- **WHEN** kt-cli exports a short project to libx264 three times with `DISPLAY` and `WAYLAND_DISPLAY` removed and `KT_VIDEO_ENGINES=4`
- **THEN** each run exits 0 and writes a file (before: exit 139 at the first run); without a video device — under wine, a Windows runner with WARP alone — the test skips with the child's words where its own process makes no engine either (kt-cli wraps every error of the engine in those words, so where one can be made a child that refused fails the test), and `KT_REQUIRE_GPU=1` requires it
- **TEST** t2086 (`src/apps/kt-cli/tests/cli.rs`)

#### Scenario: Devices opened at once share the one instance
- **WHEN** four threads open an export device at once while two more open the compute host and list the adapters, three times
- **THEN** every device opens and the process created at most two instances (the headless devices' backend set and the compute host's primary one)
- **TEST** t2087 (`src/libs/kt-gpu/tests/one_instance.rs`)

#### Scenario: On GL the export opens its engines beside a live device
- **WHEN** under `WGPU_BACKEND=gl` the offline engine is open and `export_engines` opens four engines (`KT_VIDEO_ENGINES=4`), twice
- **THEN** every engine builds and the process lives (before: `GpuFxEngine::build` panicked on EGL_BAD_ACCESS — the shared instance's one EGL context was current on another thread — and the unwind aborted dropping the queue; every render from the editor in the live `render`, `renderregion`, `hwencode` scenarios died so)
- **TEST** t2088 (`src/libs/kt-gpu/tests/gl_devices.rs`)
