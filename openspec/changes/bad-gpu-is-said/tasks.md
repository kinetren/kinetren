# Tasks: bad-gpu-is-said

## 0. The propose (done)

- [x] 0.1 The facts: the orchestrator's stand measurements of 2026-12-24 02:43–04:40 (found-defects 1366–1368, 1371); the owner's word of 05:06; winit/wgpu's paths by reading (`event_processor.rs`'s position handler, `wgpu_core.rs`'s uncaptured-error panic, `file_storage.rs:131`).
- [x] 0.2 The decisions D1–D10 (the refusal's place, the enumeration's answer, the pure decision, DXGI's name, the one dialog function, the exit code, the single attempt, the unbreakable crash window, one data folder, the start told and marked).
- [x] 0.3 The deltas: `durability` (four MODIFIED, one ADDED), `telemetry` (one MODIFIED).
- [x] 0.4 Nothing built, no row closed, no test number used; t4930–t4942 reserved here.
- [x] 0.5 The review's words of the order are the owner's word itself; no reviewer round is planned for the propose.

## 1. The pure core (Linux-tested first)

- [x] 1.1 `kt_gpu::refuse`: `AdapterAnswer` (backend, name, driver), `Refusal` (`NoAdapter`, `NoDirectX12`), `decision(os_windows, answers, door)` — the pure function; unit tests on Linux: Windows without DX12/Vulkan → refused; a DX12 card → the path is open; the door on a bad card → the path is open; Linux → never refused; WARP is not an answer.
- [x] 1.2 `KT_GPU_ENUM_EMPTY` seam in the Windows enumeration (empty answer list) and `KT_GPU_ALLOW_GL=1` door — both read in one place, named in the design.
- [x] 1.3 `EXIT_GPU_REFUSED = 3` in kt-app; `supervisor::classify` gains `Verdict::Refused`; `exit_code` passes it; the crash window does not open for it. The test of the classification and of the supervisor's path — red on the old lines (a child that exits 3 today opens the crash window).
- [x] 1.4 `kt_gpu::preview_device_refused()` + `DEVICE_ATTEMPTS` in the headless attempt; `init_video_gpu` warns once and never spawns after it. The test counts the attempts — red on the old lines.

## 2. The words (the dialog and the journal)

- [x] 2.1 The `[gpu]` catalogue table in five languages: `no_dx12` (the card, its driver, what is needed, where the journals are), `no_adapter`; no latin in the Russian catalogue (t933's rule); the width check like the neighbours'.
- [x] 2.2 The text's pure assembly (the card's name and driver into the sentence) — unit-tested on Linux; `MessageBoxW` FFI behind `#[cfg(windows)]` in `crate::app::no_gpu_dialog` with the `MB_OK | MB_ICONERROR | MB_SETFOREGROUND` flags; Linux: stderr.
- [x] 2.3 The start's journal: the enumeration's facts per backend, the decision, the stages (the window created, shown; the device opened; the preview engine opened or the reason) — into `kt-app.log` at `run`'s head and after each stage (row 1371).

## 3. The refusal in the product (Windows)

- [x] 3.1 The enumeration at `run`'s head (DX12 | VULKAN only, WARP excluded), `decision()`'s call, the refusal path: the dialog, the journal, the telemetry property, `exit(EXIT_GPU_REFUSED)` — no window, no GL. Linux: untouched.
- [x] 3.2 The DXGI name (CreateDXGIFactory1 → EnumAdapters1 → GetDesc1, `windows_sys` with `Win32_Graphics_Dxgi`) feeding the dialog and the journal; the wgpu answer's fallback when DXGI is silent.
- [x] 3.3 The telemetry properties `gpu`/`gpu_reason`/`gpu_adapter` on the start event, behind the consent gate as today; the names told to features-slow in the report.

## 4. The crash window (rows 1367, 1368)

- [x] 4.1 The crash window's device under `kt_gpu::errors::watch(&device, "crash-window")` in `show`'s creator; a surface error at resize becomes a journal line.
- [x] 4.2 `catch_unwind(AssertUnwindSafe(…))` around `eframe::run_native` in `show`; a caught panic or an `Err` leads to `no_gpu_dialog` with the death's words and the report's path.
- [x] 4.3 `persistence_path: Some(data_dir().join("crash-window.ron"))` with `persist_window: false`; no `com.kinetren.*` folder.

## 5. The tests, red on the old code first

- [x] 5.1 t4930 (kt-gpu, the pure decision): the four cases of 1.1 — red is not applicable (new function), the compile-red is said as such.
- [x] 5.2 t4931 (kt-app, the supervisor): a child that exits `EXIT_GPU_REFUSED` → `Verdict::Refused`, no crash window, the same code out — red on the old lines.
- [x] 5.3 t4932 (kt-app): the crash window opens in a child process with a temporary data dir → no `com.kinetren.*` folder — red on the old lines (the folder appears today).
- [x] 5.4 t4933 (kt-app): a panic inside the crash window's app (the child and the variable, like t1072) → `Choice::Close`, the report stands, the process does not die with 101 — red on the old lines.
- [x] 5.5 t4934 (kt-gpu): the second attempt at the off-display device does not happen (`DEVICE_ATTEMPTS` stays 1 after a second KtApp) — red on the old lines.
- [x] 5.6 t4935 (kt-app, the texts): the `[gpu]` keys exist in five languages, the placeholders match the English ones, no latin in the Russian, the width fits a MessageBox — red on the old catalogue.
- [x] 5.7 t4936 (kt-app, the journal): the start's journal names the adapters, the decision and the stages (the harness reads the log's lines) — red on the old lines.

## 6. The whole proofs

- [ ] 6.1 Whole kt-app and whole kt-gpu through `heavy.sh` under the lock.
- [ ] 6.2 The eight guards and `openspec validate --all --strict`, rc 0.
- [ ] 6.3 The UI checklist of `src/apps/kt-app/CLAUDE.md`, items 1–43, read against the change and named in the report.
- [ ] 6.4 The touched live scenarios re-run (the crash window's words are untouched; `live-coverage`'s untouched count — the new places get live steps or the count is moved in one line with the reason).
- [ ] 6.5 The orchestrator's wine stand after the report: the refusal with `KT_GPU_ENUM_EMPTY=1` — the journal names the refusal, the exit code is 3, the crash window is not opened, the dialog is shown through its seam.

## 7. The stand's death cured (2026-12-24, the DxgiDesc defect — rows 1400–1402)

- [x] 7.1 `DxgiDesc` is the full DXGI_ADAPTER_DESC: `adapter_luid: [u32; 2]` LAST; the struct with its const asserts (size 304; vendor_id 256; dedicated_video_mem 272; adapter_luid 296) at the module level, compiled by EVERY target; the LUID read into the journal's `card:` line. Test: t4942 — red on the old lines (source-reading: the last field was `shared_system_mem`, the struct nested in the cfg(windows) fn), green after.
- [x] 7.2 The refusal's exit flushes the queues first (`journal::flush`, `tele_journal::flush`, `kt_time::trace::flush` — the panic path's three, bounded the same 300 ms): lines queued before `exit` are not lost.
- [x] 7.3 `tele_journal::install()` above the refusal block (the reviewer's W-2): the refusal's RUN record lands; the allowed start changes only its moment (the trace and the tele RUN line come before `start_run` now).
- [x] 7.4 The FFI structures the change hands the system are listed in the report with their layout checks.
- [ ] 7.5 The orchestrator's stand r16n on the cured build (no key): the dialog shows, the code is 3, no death — the verdict of row 1400.
