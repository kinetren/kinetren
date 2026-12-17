# Proposal: windows-picture-icd-registry

> fx-graph, 2026-12-17. A change of the CI alone: `.github/workflows/ci.yml`, the repository guard and its cases,
> two rows of found-defects. No product code, no line in What's new. Found-defects 855 (the owner, kkt-26.12.17 M1).

## Why

The `windows-picture` job — the picture tests on Mesa's lavapipe — fell in its first run on the real runner (CI run
135374988666 on master `0a17e0fc`, 2026-12-17): 187 of 426 red, every one "KT_REQUIRE_GPU=1, but no wgpu adapter: …
vulkan drivers/libraries could not be loaded". The job names lavapipe to the Vulkan loader by `VK_DRIVER_FILES`; the
loader of the pin (VulkanRT 1.4.335.0) reads that variable through `loader_secure_getenv`, which gives a process of
high integrity nothing — its own words: "Loader is running with elevated permissions. Environment variable
VK_DRIVER_FILES will be ignored" — and GitHub's hosted runner runs its job with an administrator's token. So the
loader found no driver ("vkCreateInstance: Found no drivers!"), and wgpu's words say the same of a loader not found
and of a driver not found: the log could not tell which it was. The owner saw the two jobs fall ("а вот picture - там
что-то случилось", kkt-26.12.17 M1).

## What Changes

- The manifest is registered where the loader looks for an administrator too: `HKLM\SOFTWARE\Khronos\Vulkan\Drivers`,
  a `REG_DWORD` 0 whose name is the manifest's path, by a `shell: cmd` step. `VK_DRIVER_FILES` goes, with its reason
  in the step's comment. (found-defects 855)
- Two steps before the tests make the next red name itself. `vulkaninfo.exe --summary` beside the job's loader, with
  `VK_LOADER_DEBUG=error,warn`: its output in the log, red unless a lavapipe device is listed. A PowerShell load of
  `vulkan-1.dll` by its bare name, the tests' way (`LoadLibraryExW(name, 0, 0)`), printing the module's path: red
  unless it is the job's own. `vulkaninfo.log` goes with the test log.
- A guard, so it cannot come back: `src/scripts/dist-check.py` reads the job — the registration present, no driver
  named by `VK_DRIVER_FILES`, `VK_ICD_FILENAMES` or `VK_ADD_DRIVER_FILES` (the three the loader reads through the same
  door), the two steps before the tests — and its cases stand in `src/apps/kt-cli/tests/dist_guard.rs` (t4644).
- Found-defects 855 is fixed by this change; its green run is owed — only the owner's push runs the CI. Row 103 stays
  open until that run: `continue-on-error` leaves the job in the commit after it.

## Capabilities

### Modified Capabilities

- `distribution`: a requirement is added — "The Windows picture job names its driver where an administrator's process
  reads it". The job had none of its own: it lived in the archived design of `gpu-render-hardening` (D4), and no
  guard read it (found-defects 1205).

## Impact

- Files: `.github/workflows/ci.yml` (the job `windows-picture`), `src/scripts/dist-check.py`,
  `src/apps/kt-cli/tests/dist_guard.rs` (t4644), `docs/found-defects.md` (rows 855, 103, 1205), and at the archive
  `openspec/specs/distribution/spec.md`.
- What no run on this machine can verify, and why the change carries its own stand: whether the tests found
  `vulkan-1.dll` through PATH on the runner at all, and whether lavapipe 26.2.6 runs on its Windows Server 2025. The
  first CI run after the merge answers both — the two steps before the tests say which it is (design.md).
- Not here: the product (it found no adapter and said so, by design); `windows-test`, whose red of the same run is
  found-defects 856 (the site's 503), closed by the owner's word.
