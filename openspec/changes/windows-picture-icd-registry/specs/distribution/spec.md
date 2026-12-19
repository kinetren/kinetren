## ADDED Requirements

### Requirement: The Windows picture job names its driver where an administrator's process reads it

The `windows-picture` job of the CI workflow SHALL register lavapipe's manifest in
`HKLM\SOFTWARE\Khronos\Vulkan\Drivers` — a `REG_DWORD` 0 whose name is the manifest's path — and MUST NOT name a
Vulkan driver to the loader by `VK_DRIVER_FILES`, `VK_ICD_FILENAMES` or `VK_ADD_DRIVER_FILES`: GitHub's runner runs
the job with an administrator's token, the loader gives a process of high integrity none of these variables, and the
registry is read whatever the process's integrity is. Before its tests the job SHALL make the loader say what it
found — `vulkaninfo --summary` beside the job's loader, the loader's warnings and errors in the log, red unless a
lavapipe device is listed — and SHALL load `vulkan-1.dll` the way the tests do, by its bare name, red unless the
module is the job's own. Until the job's first green run on the real runner it stays `continue-on-error`.
Why: its first run (CI run 135374988666, 2026-12-17) named lavapipe by `VK_DRIVER_FILES`, and 155 of its 426 tests
failed on the adapter — 124 of them with wgpu's "vulkan drivers/libraries could not be loaded", words that say the
same of a loader not found and of a driver not found, so the log could not tell which it was (found-defects 855; 32
more failed for want of FFmpeg: the next requirement). The two steps before the tests make the next red name itself.

#### Scenario: The manifest is in the registry and no variable names the driver

- **WHEN** `dist-check.py --check` reads `ci.yml`
- **THEN** the `windows-picture` job has a `shell: cmd` step that runs `reg add "HKLM\SOFTWARE\Khronos\Vulkan\Drivers"`
  with `/t REG_DWORD /d 0` and the name of `lvp_icd.x86_64.json`, and sets none of `VK_DRIVER_FILES`,
  `VK_ICD_FILENAMES` and `VK_ADD_DRIVER_FILES`; a copy where the registration is missing, stands after the tests,
  is not a `REG_DWORD` 0 of that manifest's path, stands in a step of another shell, or sets one of the three fails
  naming the job. What a comment says is not read: the key and the command are
- **TEST** t4645 (`src/apps/kt-cli/tests/dist_guard.rs`)

#### Scenario: The loader says what it found before the tests

- **WHEN** `dist-check.py --check` reads `ci.yml`
- **THEN** the `windows-picture` job has, before the step that runs its tests, a step that runs `vulkaninfo.exe
  --summary` with `VK_LOADER_DEBUG=error,warn` and looks for `llvmpipe` in its output, and a step that calls
  `LoadLibraryExW('vulkan-1.dll', 0, 0)` and is red unless the module it loaded is the job's `vk\vulkan-1.dll`; a
  copy where either step is missing, weakened, or stands after the tests fails naming the job
- **TEST** t4645 (`src/apps/kt-cli/tests/dist_guard.rs`)

### Requirement: The Windows picture job takes FFmpeg for Windows as the windows-test job does

The `windows-picture` job of the CI workflow SHALL, before its tests, download the pinned FFmpeg build for Windows —
the archive and the SHA-256 of the `windows-test` job, the program's Download button and the tests' fetch script,
which are one — check its hash and unpack it into `src/target/ffmpeg-win/<its version>`, and SHALL name that folder
to its tests by `KT_FFMPEG_WIN_DIR` and `KINETREN_FFMPEG_DIR`, as that job does.
Why: its filter takes `package(kt-media)`, whose tests load FFmpeg, and its first run fetched none — 32 of its 426
tests failed with `Decode("FFmpeg not found…")`, the second of its two causes, found by the review of found-defects 855
after a first reading had taken all 187 for one.

#### Scenario: The tests find the FFmpeg the job unpacked

- **WHEN** `dist-check.py --check` reads `ci.yml`
- **THEN** before the step that runs its tests the `windows-picture` job has a step that takes the pinned FFmpeg build
  for Windows and unpacks it into `src/target/ffmpeg-win/<the version it names>`, the job's copy of the pin equals the
  others', and the tests' step names that folder by `KT_FFMPEG_WIN_DIR` and `KINETREN_FFMPEG_DIR`; a copy where the
  step is missing, stands after the tests, unpacks another folder, carries another version or hash, or lacks either
  variable fails naming the job
- **TEST** t4645 (`src/apps/kt-cli/tests/dist_guard.rs`)
