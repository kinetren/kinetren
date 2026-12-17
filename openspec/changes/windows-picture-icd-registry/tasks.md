# Tasks: windows-picture-icd-registry

> fx-graph, 2026-12-17. The workflow and the documents come first (the orchestrator's order of 21:55); the guard's
> code and its cases when the orchestrator writes "builds allowed". The green run is the owner's push alone.

## 1. The workflow (`.github/workflows/ci.yml`, job `windows-picture`)

- [x] 1.1 `VK_DRIVER_FILES` is set no more — its line is gone and the download step's comment says why (found-defects
      855); the workflow parses and its bash steps pass `bash -n` (t4644's case `driver-by-variable`)
- [x] 1.2 The manifest is registered by a `shell: cmd` step: `reg add "HKLM\SOFTWARE\Khronos\Vulkan\Drivers" /v
      "%GITHUB_WORKSPACE%\vk\lvp_icd.x86_64.json" /t REG_DWORD /d 0 /f` (t4644's cases `no-registration`,
      `registration-not-cmd`)
- [x] 1.3 `vulkaninfo.exe` is taken from the pinned VulkanRT zip beside the loader, and a step before the tests runs
      it as `VK_LOADER_DEBUG=error,warn vk/vulkaninfo.exe --summary`, red unless `llvmpipe` is in its output;
      `vulkaninfo.log` is uploaded with the test log (t4644's cases `no-vulkaninfo`, `probes-after-the-tests`)
- [x] 1.4 A PowerShell step before the tests loads `vulkan-1.dll` by its bare name (`LoadLibraryExW(name, 0, 0)`)
      and is red unless the module is the job's `vk\vulkan-1.dll` (t4644's cases `no-bare-name`,
      `probes-after-the-tests`)

## 2. The guard

- [ ] 2.1 `check_windows_picture` in `src/scripts/dist-check.py`: the job exists, names no driver by `VK_DRIVER_FILES`,
      `VK_ICD_FILENAMES` or `VK_ADD_DRIVER_FILES`, registers the manifest in a `shell: cmd` step as a `REG_DWORD` 0,
      and has the two probe steps before its tests; `python3 -I src/scripts/dist-check.py --check` is green on the
      tree and red on a copy with the workflow of the first run (t4644's cases, and t834 on the tree)
- [ ] 2.2 The cases in `src/apps/kt-cli/tests/dist_guard.rs` (t4644): an unchanged copy passes; each break — the job
      renamed, the three variables, the registration gone or in another shell, either probe gone or after the tests —
      fails naming the job; red on the workflow of the first run; under nextest
      `-p kt-cli -E 'test(/::t4644_/)'`, then the whole `dist_guard.rs`

## 3. Documents

- [x] 3.1 Found-defects 855: fixed by this change, its green run owed on the owner's push; row 103 open until it
      (`continue-on-error`); row 1205: the job had no requirement of its own and no guard
- [ ] 3.2 After the first green run: the run's number and its three lines (the registry step, `vulkaninfo`'s
      `llvmpipe`, the loader's path) into row 855; row 103 closed

## 4. After the first green run

- [ ] 4.1 `continue-on-error` goes from the job in the commit after the green (row 103); `python3 -I
      src/scripts/dist-check.py --check` and t4644 green
- [ ] 4.2 The change archived: `openspec archive windows-picture-icd-registry --yes` after a dry run in a `mktemp -d`
      copy of `openspec/`; the requirement deployed into `openspec/specs/distribution/spec.md`, the "why" appended to
      `openspec/specs/distribution/design.md`
- [ ] 4.3 `src/scripts/finish.sh` on the merged tree is the orchestrator's, once per stage
