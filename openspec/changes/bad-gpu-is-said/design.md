# Design: bad-gpu-is-said

The owner's stand (Windows 10, Intel HD 4000 — OpenGL 4.0 of 2015, no DirectX 12, no Vulkan) and his word of 2026-12-24 05:06 set the shape: the program refuses such a card **before** eframe and before any OpenGL driver is loaded, says it in a dialog made by Windows, marks it in the journal and the telemetry, and leaves with its own code. The crash window stands on nothing GPU and keeps one data folder. The facts of the stand are the orchestrator's measurements of 2026-12-24 02:43–04:40 (found-defects 1366–1368, 1371).

The orchestrator's clarifications of 05:42, exact from the stand's journals: the off-display
loop made **21 attempts in 82 s** (the gaps 1.6–7.7 s, the median 2.8 s); the surface recreation
**24 in 82 s**. The access violation does not kill at once: in one run the driver threw twice
(between the 7th and 13th second, and at the 78th) and the process went on both times; in another
it threw at the 102nd, the last record. So «surviving N throws» is not a cure — the only cure is
to never reach that driver. And the verdict cannot come from DXGI's list alone: on the stand DXGI
**enumerates an adapter for DirectX 12 too** — the frames of the trap name
`wgpu_hal::dx12::instance::Instance::enumerate_adapters → Adapter::expose → DeviceFactory::create_device
→ D3D12CreateDevice → D3D12Core!D3D12GetInterface` throwing a C++ exception (`0xE06D7363`), caught
inside D3D12, eight times in 48–470 ms — all from the first `adapter_facts`. The card is listed;
the device is not there.

## Decisions

- **D1 — the refusal's place and order.** At the head of `app::run` (`app.rs:13626`), before eframe's options are built and before any GL driver loads: on Windows the program asks for adapters of **only** `Backends::DX12 | Backends::VULKAN` through a throwaway `wgpu::Instance` and never touches GL. One wgpu Instance beside eframe's is already proven safe at start (`adapter_facts()`, `context.rs:295` — "no instance is created beside eframe's at start" refers to GL devices; the enumeration here is adapter-level only, no device, no surface). Linux: the refusal never fires.
- **D2 — what counts as an answer.** An adapter is an answer if its info is not WARP (the description "Microsoft Basic Render Driver", vendor 0x1414): the engines refuse WARP themselves and the dialog must not offer it. The list of answers is the decision's input, nothing more is asked of wgpu. **The door:** `KT_GPU_ALLOW_GL=1` walks the GL path past the refusal (tests and development; nobody sets it in the product).
- **D3 — the decision is a pure function in kt-gpu.** `kt_gpu::refuse::decision(os_windows: bool, answers: &[AdapterAnswer], door: bool) -> Option<Refusal>` — `Refusal::NoAdapter` / `Refusal::NoDirectX12(answers)` (cards are present but none took DX12 or Vulkan). Unit-tested on Linux with hand-made answers; the Windows-only enumeration calls it.
- **D4 — the card's name comes from DXGI, not from a loaded GL driver.** `windows_sys` with `Win32_Graphics_Dxgi`: `CreateDXGIFactory1` → `EnumAdapters1` → `GetDesc1` — description and driver version, no device is created, no OpenGL DLL touched. The DXGI facts feed the dialog and the journal; wgpu's enumeration answers the *decision*, DXGI answers the *words*.
- **D5a — the view is decided by DXGI; the driver's version is told honestly.** DXGI named a card →
  the words say THIS card lacks DirectX 12 or Vulkan (its name and its driver); DXGI said nothing
  and the enumeration is empty → the words say no adapter was found. A WARP-only answer falls back
  to the wgpu adapter's own name and driver. The driver's version: the wgpu answers when they
  exist, else the device class's registry key (the DriverDesc matching the DXGI name →
  DriverVersion), else the catalogue's word «the driver: unknown» — no zeros and no garbage in the
  words (the review's point 4). The crash window's death uses its own kind — `CrashReport` — whose
  words are the editor's death and the report's path (the review's point 6).
- **D5 — the dialog is one function for every caller.** `crate::app::no_gpu_dialog(kind: DialogKind)` where `DialogKind` carries the card's name and driver (or `NoAdapter`). Windows: `MessageBoxW` through FFI behind `#[cfg(windows)]` — `MB_OK | MB_ICONERROR | MB_SETFOREGROUND`, topmost; the text is assembled by a pure function from the catalogue keys (unit-tested on Linux); the language comes from `supervisor::language()`'s logic — `KT_LANG`, else `app.ron` read as text, else the system. Linux: stderr, as the crash window's today. New catalogue table `[gpu]` in five languages: `no_dx12` (the card, its driver, what is needed, where the journals are), `no_adapter`. No error codes without words, no `what(): …`. **The door never waits for a hand in a test build (`cfg!(test)`):** under test the words go to stderr on every platform. The real Windows runner has no hand for the box — t4933 (the caught death: the crash window's EventLoop was built on the harness's worker thread, and winit 0.30.13 refuses any thread but the process's first one) held the `windows-test` job's box open to the job's timeout; the workflow's own WER step (`DontShowUI`) names the same class: "one can hold a dying process until a hand dismisses it, and the runner has none". A person's process keeps the box.
- **D6 — the exit code is the refusal's own.** `EXIT_GPU_REFUSED: i32 = 3` (0 is clean, 101 is a panic; 3 was nobody's). `supervisor::classify` gains `Verdict::Refused` for `(Some(EXIT_GPU_REFUSED), None)`: no crash window, the supervisor exits with the same code, the journal names it. `exit_code` passes `3` through.
- **D7 — the off-display device gets one attempt per process.** The device's answer is already cached (`PREVIEW_BASE.get_or_init` keeps `None` too, `lib.rs:296`); what repeated was the engine-build thread and the warning. `kt_gpu::preview_device_refused()` returns the cached reason (a new `static REFUSED: OnceLock<String>` set inside `new_headless_for_preview`'s failure, with an attempts counter `DEVICE_ATTEMPTS: AtomicU64` for the tests); `init_video_gpu` reads it and, when set, warns once (a flag on the app) and never spawns the thread. The test counts `DEVICE_ATTEMPTS` — red on the old lines where a second `KtApp` spawns a second thread. **(б)** the surface recreation count: measured on a good machine (the live rig's counters) and named in the report; what remains on good cards gets its own found-defects row.
- **D8 — the crash window stands on nothing GPU (row 1367).** In `show`'s app creator (`supervisor.rs:463`): the eframe render state's device goes under `kt_gpu::errors::watch(&device, "crash-window")` — the sink is already the journal (`app.rs:13622`), and the supervisor may write the journal (it never touches `app.ron`). `show` wraps `eframe::run_native` in `std::panic::catch_unwind(AssertUnwindSafe(…))`; a caught panic, or eframe's own `Err`, leads to the second line — `no_gpu_dialog` with the death's words and the report's path (D5's function; the crash texts exist, new keys only for the lead-in). The test: a child panics inside the crash window → the supervisor returns `Choice::Close`, the report stands, the process does not die with 101.
- **D9 — one data folder (row 1368).** The crash window's `persistence_path: Some(crate::journal::data_dir().join("crash-window.ron"))` with `persist_window: false` — eframe then makes no folder of its own (`FileStorage::from_app_id` only runs when `persistence_path` is `None`, `vendor/eframe/src/native/file_storage.rs:131`); the file itself never appears because nothing is persisted. The language keeps being read as text (`language()`), never through the store. The test: the crash window opens in a child process with a temporary data dir → no `com.kinetren.*` folder beside it — red on the old lines.
- **D10 — the start is told (row 1371) and marked (telemetry).** At `run`'s head: the enumeration's facts go into the journal per backend (name, backend, driver — `kt_gpu::trace_device`'s shape), then the decision («refused: no DirectX 12 or Vulkan» / «ok: <the chosen adapter>»), and the stages afterwards — the window created, the window shown, the display device opened, the preview engine opened or «no: <the reason>». The refusal is told to PostHog by the dictionary event `app_refused` (the keys `gpu_reason`, `gpu_adapter`, `gpu_driver`) — telemetry-start-at-launch adds the event's row and the send function `send_refused(reason, adapter, driver)`; this change calls it at the refusal point — after the journal lines, before the dialog — once orch carries that change (before it, the refusal is visible in the telemetry journal); nothing leaves without consent, as today.

- **D11 — the desc handed to DXGI is the full, asserted layout (the stand's r15, row 1400).**
  `DxgiDesc` is the memory image of DXGI_ADAPTER_DESC (dxgi.h, x64): 304 bytes, with
  `adapter_luid: [u32; 2]` LAST. The struct and its const asserts (`size_of == 304`; `vendor_id`
  256; `dedicated_video_mem` 272; `adapter_luid` 296) stand at the MODULE level, not behind
  cfg(windows) — a wrong size must break the Linux build too, whose eyes are the only ones a
  Linux-tested change has. `GetDesc` writes the whole DESC without asking the size: a missing tail
  field lands over the frame's own saved words (the stand's r15: the LUID over a saved register,
  the death in `Display::fmt` after the `card:` line). The LUID is read into the journal's `card:`
  line — the field GetDesc writes is a field the product reads. The refusal's exit flushes the
  three journals the panic path flushes (bounded the same 300 ms) before `exit(EXIT_GPU_REFUSED)`,
  and `tele_journal::install()` stands ABOVE the refusal block so the refusal's RUN record reaches
  the tele journal (the reviewer's W-2).

## The UI checklist at apply

- **16 — an impossibility is an error, not a faded hint:** the dialog is `MB_ICONERROR` with words, not a bare code.
- **R.19 — every new word is a catalogue key** in five languages; no latin text in the Russian catalogue (t933's rule); the width fits a MessageBox (the neighbours' width check is copied).
- **R.67 — every UI scenario carries a PATH:** the dialog's scenario carries the stand's PATH (Windows) and the wine seam's PATH.
- **R.40 — the test asserts the consequence from where the person acts:** the folder test reads the file system, the supervisor test reads the verdict and the exit code.

## Migration, risks

- Nothing stored changes; the crash window's storage file never existed (it was only the folder that did).
- The refusal enumerates adapters once; on a healthy Windows machine it adds one enumeration at start (measured: adapter-level, no device — microseconds).
- The wine proof belongs to the orchestrator's stand after the report; the seams it needs are `KT_GPU_ENUM_EMPTY=1` (the enumeration answers empty) and the dialog through a seam (the order's «dialog shown through a seam»).
