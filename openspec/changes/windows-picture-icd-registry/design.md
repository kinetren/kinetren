# Design: windows-picture-icd-registry

See proposal.md — Why. The spec delta is `specs/distribution/spec.md`.

## Context

- The job (`.github/workflows/ci.yml`, `windows-picture`) downloads Mesa's lavapipe 26.2.6 and LunarG's VulkanRT
  1.4.335.0, both checked by SHA-256, keeps `vulkan_lvp.dll`, `lvp_icd.x86_64.json` and `vulkan-1.dll` in `vk\`, puts
  that folder on PATH and ran the cross-built nextest archive with `WGPU_BACKEND=vulkan`, `KT_REQUIRE_GPU=1`.
- The cause of the first run (found-defects 855): `VK_DRIVER_FILES` named the manifest. The loader of the pin reads it
  by `loader_secure_getenv` (`loader/loader_environment.c` of tag v1.4.335, lines 150–160: `is_high_integrity()` →
  the variable is not read, and INFO says so), and `loader/loader.c:3545–3550` reads `VK_DRIVER_FILES`,
  `VK_ICD_FILENAMES` and `VK_ADD_DRIVER_FILES` through it. GitHub's hosted runner runs the job with an administrator's
  token, as wine does by default: under wine, with the same archives and manifest, the loader said "Loader is running
  with elevated permissions. Environment variable VK_DRIVER_FILES will be ignored", then "vkCreateInstance: Found no
  drivers!" (`loader-X1-VK_DRIVER_FILES-under-wine.log`, lines 190–192, in the orchestrator's notes).
- wgpu's words — "vulkan drivers/libraries could not be loaded" — say only that the backend was requested and did not
  start (`wgpu-types-30.0.0/src/adapter.rs:287–306`): the same for a loader not found and for a driver not found.
- The job had no requirement of its own (the archived design of `gpu-render-hardening`, D4) and no guard read it.
- The second cause of the first run (the review's F1 on found-defects 855): 32 tests failed with
  `Decode("FFmpeg not found…")` in `kt-media::ffmpeg_conformance`. The job's filter takes `package(kt-media)`, whose
  tests load FFmpeg; the `windows-test` job fetches the pinned build for Windows and names its folder to its tests by
  `KT_FFMPEG_WIN_DIR` and `KINETREN_FFMPEG_DIR`, and `windows-picture` did neither. A first reading of the run had taken
  all 187 for one cause.

## Goals / Non-Goals

**Goals:**
- lavapipe named to the loader by a door that an administrator's process can read.
- FFmpeg for Windows in the job, as the `windows-test` job takes it.
- A red of this job names itself, before the tests: what the loader found, and which loader the tests will load.
- The defect cannot come back unread: a guard with cases.

**Non-Goals:**
- The green itself: only the owner's push runs the CI. The design names what the stand could not show.
- The product, `windows-test`, What's new, the release workflow.
- `continue-on-error`: it stays until the first green (row 103).

## Decisions

**D1. The registry, not a variable.** A `REG_DWORD` 0 in `HKLM\SOFTWARE\Khronos\Vulkan\Drivers` whose name is the
manifest's path. The registry is read whatever the process's integrity is: `windows_get_registry_files` (the same
tag), after `CreateDXGIFactory1` opens — a real runner has DXGI; a manifest that is not one of the four known
vendors' is "assumed to be active".
Alternatives, refused: `VK_ICD_FILENAMES` or `VK_ADD_DRIVER_FILES` — the same door, all three are read through
`loader_secure_getenv`; a job run without the administrator's token — the hosted runner gives none; a manifest under
a name of a known vendor — it is taken only with that vendor's adapter present.

**D2. The value's shape.** The name is the manifest's absolute path,
`%GITHUB_WORKSPACE%\vk\lvp_icd.x86_64.json`; the 64-bit view of HKLM (the tests are x86_64). The manifest's
`library_path` is `.\vulkan_lvp.dll`, read beside the manifest. Nothing is undone at the end: the runner is a fresh
VM for each job.

**D3. `shell: cmd`.** In bash Git's MSYS rewrites an argument that begins with `/` (`/v` would become a path), as the
junction's step of the same job says. One line, with `%GITHUB_WORKSPACE%`, as that step.

**D4. The loader stays in `vk\` and is found through PATH.** The tests' way to it: ash loads `vulkan-1.dll` by its
bare name, libloading calling `LoadLibraryExW(name, 0, 0)` — the application's folder is searched, then the system
folders, then PATH; `GITHUB_PATH` carries `vk\` for the steps after the download.
Alternative — the loader copied into `C:\Windows\System32`, where every search finds it first (the runner is an
administrator): not taken first. It puts a file of ours into the system folder, and nothing shadows PATH there: the
image's list names no Vulkan loader, no Mesa, no GPU driver (actions/runner-images, `Windows2025-Readme.md`, image
20261207.357.1, read on 2026-12-17). It is the next step if the probe below shows another loader found first.

**D5. Two steps before the tests, each red by itself.**
- *The loader's own words.* `vulkaninfo.exe` comes from the same VulkanRT zip
  (`VulkanRT-X64-1.4.335.0-Components/x64/vulkaninfo.exe`, beside `x64/vulkan-1.dll` — the archive's listing), beside
  the loader in `vk\`: it opens the loader with flags that ignore PATH, so the loader must be beside it. Run as
  `VK_LOADER_DEBUG=error,warn vk/vulkaninfo.exe --summary`, its output (CR stripped) in the log and in
  `vulkaninfo.log`, uploaded with the test log. The step has no working directory, so it runs in the workflow's root
  and writes its log there — where `actions/upload-artifact` reads; a step of another working directory writes
  `../x.log` one above the workspace. The first text wrote `../vulkaninfo.log`, and the artifact would have held the
  test log alone (the review's A1); the tests' step, in `src`, writes `../nextest-picture.log`, which is the root.
  Red unless `llvmpipe` is in it (`deviceName = llvmpipe (LLVM …)`),
  and red if vulkaninfo exits non-zero (`pipefail`). Of the first run it would have said what the loader said under
  wine with the variable set: "windows_read_data_files_in_registry: Registry lookup failed to get ICD manifest
  files. Possibly missing Vulkan driver?" and "vkCreateInstance: Found no drivers!". At `error,warn` the loader's
  notice that a variable was ignored is not printed (it is INFO): the errors name the red.
- *The loader the tests will load.* Windows PowerShell, the OS's own: `LoadLibraryExW('vulkan-1.dll', 0, 0)` by
  P/Invoke — the call the tests make — then the module's path from the process's module list; red unless it is
  `%GITHUB_WORKSPACE%\vk\vulkan-1.dll`. Of the first run it would have said whether the loader was found at all —
  the question wgpu's words cannot answer.
Alternative, refused: let the tests' step say it — 187 tests said the same words and none more.
Not verified before the owner's push: these steps' text is checked here by reading (the host has no PowerShell; the
bash lines pass `bash -n`).

**D6. The guard.** `check_windows_picture` in `src/scripts/dist-check.py`, in the family of t834, t860 and t866 (line
patterns over the job's text, comments not read): no `windows-picture` job; no step running the tests; a driver named
by one of the three variables; the registration missing, after the tests, not a `REG_DWORD` 0 of
`lvp_icd.x86_64.json`'s path, or not in a `shell: cmd` step; the `vulkaninfo` step missing, without
`VK_LOADER_DEBUG=error,warn`, without the `llvmpipe` check, or after the tests; the `LoadLibraryExW('vulkan-1.dll', …, 0)`
step missing, without its comparison with the job's loader, or after the tests; the FFmpeg step missing or after the
tests, unpacked into another folder than its version's, or its folder not named to the tests by the two variables;
a log a step writes that the upload step does not take, or takes and no step writes — each `tee` is read against
its step's working directory, the root when it has none — and a `vulkaninfo` step that is there but writes no log;
no upload step — and `check_windows_pin` reads the job's copy of the pin (D8). Why comments are not read: the first
draft took `shell: cmd` and `LoadLibraryExW` as words, and two of its cases stayed green — a step's comment quotes
the key it explains, and the loader step's messages name the call. Its cases are t4645
(`src/apps/kt-cli/tests/dist_guard.rs`), thirty-three; on the guard's files of commit `0a17e0fc`, the first run's,
the guard is red with six violations — the variable, the registration, the two probes, the FFmpeg step, its folder.

**D7. `continue-on-error` stays until the green.** Row 103. It goes in the commit after the first green run; the
archive of this change waits for the same run.

**D8. FFmpeg as the `windows-test` job takes it.** The same step — the pinned archive from gyan.dev, its SHA-256
checked, unpacked by `7z e` into `src/target/ffmpeg-win/9.0.2` — and the same two variables in the test step's `env:`.
Not one step shared by the two jobs: a workflow has no shared steps, and the guard keeps the copies equal
(`check_windows_pin` reads this one too: t860, and t4645's `ffmpeg-pin`, `ffmpeg-hash`). The step's last line lists the
DLLs it unpacked (`ls src/target/ffmpeg-win/9.0.2/bin`), so that a missing FFmpeg names itself in the log before 32
tests say `FFmpeg not found`; of the first run it would have said that the folder was never there.

## The stand, and what it could not show

The orchestrator's stand of 2026-12-17 (orch's worktree, `src/target/lvp-probe/`, `probe.sh`): the job's downloads
under wine, the manifest registered in wine's `HKLM\SOFTWARE\Khronos\Vulkan\Drivers`, `vulkaninfo.exe` beside the
loader, and three tests that need the adapter with the loader through PATH only. It shows the rule: with
`VK_DRIVER_FILES` the loader says the variable is ignored and finds no driver. It could not show:
1. the green — the headless wine container has no DXGI (`CreateDXGIFactory1` does not open), and the loader reads the
   registry only after it does ("windows_get_registry_files: Failed to create dxgi factory for ICD registry
   verification. No ICDs will be added from legacy registry locations"). So there the manifest was never read from the
   registry: the registration's effect on the real runner rests on the loader's source until the CI run;
2. whether PATH alone brings the tests to `vulkan-1.dll` — under wine the builtin `vulkan-1` and
   `WINEDLLOVERRIDES=vulkan-1=n` stand in for the search; the PowerShell step answers it on the runner;
3. whether lavapipe 26.2.6 runs on the runner's Windows Server 2025.

## Risks / Trade-offs

- [The image gains a Vulkan loader in a system folder] → the PowerShell step is red before the tests, naming both
  paths; the loader then goes to System32 (D4).
- [Lavapipe does not run on the runner] → the vulkaninfo step or the tests say it; the job stays `continue-on-error`
  (row 103 open) and the two logs say where it stopped.
- [A later edit names the driver by a variable again] → the guard is red: t4645, `dist-check.py --check` in t834 and
  in `finish.sh`.
- [The FFmpeg pin moves in the program and in `windows-test` but not here] → the guard is red: `check_windows_pin`
  reads this job's copy too (t4645's `ffmpeg-pin`, `ffmpeg-hash`).
- [A DLL of the pinned build is not unpacked] → the step's last line lists what was, before the tests say
  `FFmpeg not found`.
- [A step's log is written outside the workspace, or left out of the upload] → the guard is red: it reads each
  step's `tee` against the step's working directory and the upload step's list (t4645's `log-outside-the-workspace`,
  `log-not-uploaded`, `test-log-not-uploaded`, `log-of-another-folder`, `log-not-written`, `no-upload-step`).
- [gyan.dev answers 503, as it did on the 17th (found-defects 856)] → this job stops at its FFmpeg step too, before
  its tests, at a step whose name says what it was; `curl`'s words are in the log, and the job stays
  `continue-on-error`.
- [The two probes cost a moment of each run] → taken: they are what makes a red legible.

## Migration Plan

No product changes; the change lands by the orchestrator's merge and the CI runs on the owner's push. On the first
green: row 103 closes and `continue-on-error` goes in the commit after. On a red: the two logs and the FFmpeg listing
say which of the unknowns it is, and the job is as it was — `continue-on-error`.
