# Proposal: bad-gpu-is-said — the program refuses a card without DirectX 12 or Vulkan, before anything can break

The owner's word of 2026-12-24 05:06, on his stand (Windows 10 LTSC 19044, Intel HD Graphics 4000 — OpenGL 4.0 of 2015, no DirectX 12, no Vulkan): **"Yes. Let us forget that old crap for short: make it at least fall and signal to the user in a comprehensible way that he has crap."** — OpenGL on a card without DirectX 12 and Vulkan is not supported; the program says so plainly, before anything loads.

## Why

On that stand the editor takes 3.46 GB in seven seconds, its window is created and never shown, one core burns for 55 s, and the OpenGL driver kills the process itself (an access violation on the driver's pool thread — `ig7icd64.dll`, the same offset in every run; rows 1366). Nothing of ours is in that stack and nothing of ours can catch it: the only cure is to never reach that driver. The crash window that should report the death stands on the same GPU and dies with it (row 1367), and its birth makes a second, empty data folder (`com.kinetren.Kinetren\data`, row 1368). The journal of such a start says one line in 55 seconds (row 1371). The compute engines of the preview, the effects and the export need compute shaders; this card's OpenGL 4.0 has none — the program cannot work on it in principle.

## What changes

- **The refusal before everything (row 1366).** On Windows, at the head of `app::run` — before eframe and before any OpenGL driver is loaded — the program asks only for DirectX 12 and Vulkan adapters (WARP is not an answer). None: no window, no GL — a dialog made by Windows names the card and its driver, the journal tells the decision, the telemetry marks the start, the process exits with its own code. The supervisor knows the code: the verdict «refused», no crash window, the same code out. Linux is unchanged. A variable lets a developer walk the GL path past the refusal; nobody sets it in the product.
- **The no-GPU dialog — one function for every caller (rows 1366, 1367).** On Windows `MessageBoxW` (FFI behind `#[cfg(windows)]`; the text assembled by a pure function with a Linux test); on Linux — stderr, as today. The language is the interface's (`KT_LANG`, else `app.ron` as text, else the system). The texts are catalogue keys in five languages: the card is there but without DirectX 12 or Vulkan — its name and its driver are named; no adapter at all — its own words. One button, «Close», on top.
- **The loops stop (row 1366).** The off-display preview device gets ONE attempt per process: the answer — «no compute device: why» — is remembered, the journal says it once, the thread is not started again. The window surface's recreation count (`resumed → set_window`) is measured on a good machine and named in the report; what remains after the refusal is closed, what remains on good cards gets a found-defects row.
- **The crash window stands on nothing GPU (rows 1367, 1368).** Its device goes under `kt_gpu::errors::watch`; a panic inside it is caught (`catch_unwind` around `eframe::run_native`) and answered by the same no-GPU dialog, not only by stderr; its storage file moves into the program's data folder — no `com.kinetren.*` folder is made.
- **The start is visible (row 1371, telemetry).** `kt-app.log` names the adapters of every backend, the decision, and the start's stages. The start's telemetry event carries the GPU's verdict and the card's name — one property set, declared by `telemetry-start-at-launch` (features-slow), filled here; nothing leaves without the person's consent, as today.

## What does not change

Linux paths and texts; the editor's own devices and their error handling (`kt_gpu::errors::watch` is already theirs); the crash window's texts and its report file; the consent gate of the telemetry; WARP's existing refusal by the engines.

## Impact

- Capability `durability` gets the refusal, the dialog, the single-attempt device, the unbreakable crash window and the start's journal as requirements.
- New catalogue keys in five languages (a `[gpu]` table); a new Windows FFI surface (`MessageBoxW`, DXGI's adapter name) behind `#[cfg(windows)]`.
- The supervisor's verdicts gain one member; one exit code is reserved.
- The proof lives on Linux (the pure decision, the texts, the supervisor's classification, the counters) and under wine on the orchestrator's stand (the refusal with an empty adapter seam, the exit code, the dialog through a seam).
